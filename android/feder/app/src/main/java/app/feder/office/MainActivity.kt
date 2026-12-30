package app.feder.office

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.util.Base64
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.webkit.WebViewAssetLoader
import org.json.JSONObject
import java.io.IOException
import java.util.concurrent.Executors

/**
 * Feder für Android: eine App mit Feder Text, Tabelle, Folie und Leser.
 *
 * Die Startseite (`assets/start`) und die Web-Fassungen der vier Programme (WASM, aus
 * `<app>/apps/<app>-web`, in `assets/text`, `tabelle`, `folie`, `leser`) laufen in einer WebView.
 * Die Programme laufen im Host-Modus (`data-host="page"`): jede Speicherung kommt als
 * `<app>:save` an, `feder-android.js` reicht sie an [Bridge] weiter, und diese App schreibt die
 * Datei zurück in die Datei auf dem Gerät, aus der das Dokument stammt.
 */
class MainActivity : Activity() {

    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /**
     * Eine geladene Seite: die Startseite oder ein Programm. Programme bleiben geladen, wenn man zur
     * Startseite zurückgeht, damit sie beim nächsten Mal sofort da sind (höchstens [KEEP_APPS]).
     */
    private inner class Page(val folder: String?) {
        val web: WebView = makeWebView(this)

        /** Das Programm auf der Seite läuft und hört auf geöffnete Dateien. */
        var ready = false
        var dirty = false

        /** Der Name des Dokuments, das hier bearbeitet wird und eine Datei auf dem Gerät hat. */
        @Volatile
        var currentName: String? = null

        /** Eine Datei, die geöffnet wird, sobald das Programm bereit ist. */
        var pendingOpen: Pair<String, ByteArray>? = null
        var used = 0L
    }

    private lateinit var box: android.widget.FrameLayout
    private lateinit var loader: WebViewAssetLoader
    private val pages = LinkedHashMap<String, Page>()
    private lateinit var page: Page
    private val web: WebView get() = page.web

    /** Das Programm, das gerade angezeigt wird (Ordner in assets), oder null für die Startseite. */
    private var current: String? = null

    private var pendingOpen: Pair<String, ByteArray>?
        get() = page.pendingOpen
        set(v) { page.pendingOpen = v }

    /** Die Dateien auf dem Gerät, nach dem Namen, unter dem das Programm sie speichert. */
    private val files = HashMap<String, Uri>()

    /** Der Name des Dokuments, das gerade bearbeitet wird und eine Datei auf dem Gerät hat. */
    private var currentName: String?
        get() = page.currentName
        set(v) { page.currentName = v }

    /** Namen, bei denen der Speicherort-Dialog abgebrochen wurde. */
    private val declined = HashSet<String>()

    private var dirty: Boolean
        get() = page.dirty
        set(v) { page.dirty = v }

    /** „Speichern unter“ auf der Datei-Seite: die nächste Speicherung fragt nach einem neuen Ort. */
    private var askNext = false

    /** Zurück gedrückt: nach der nächsten Speicherung zur Startseite. */
    private var leaving = false

    /** Eine Speicherung, die auf die Wahl des Speicherorts wartet. */
    private var pendingSave: PendingSave? = null

    /** Der Dateidialog der Seite (Bilder, Schriften …), solange er offen ist. */
    private var fileCallback: ValueCallback<Array<Uri>>? = null

    private class PendingSave(val name: String, var bytes: ByteArray, val becomesDocument: Boolean)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        loader = WebViewAssetLoader.Builder()
            .setDomain(HOST)
            .addPathHandler("/", WebAssets())
            .build()
        box = android.widget.FrameLayout(this)
        setContentView(box)
        page = Page(null).also { pages[START] = it; box.addView(it.web) }

        if (!handleIntent(intent)) showStart()
    }

    /** Alle Seiten weg und mit der Startseite neu beginnen. */
    private fun restartPages() {
        for (p in pages.values) {
            box.removeView(p.web)
            try { p.web.destroy() } catch (_: Exception) {}
        }
        pages.clear()
        page = Page(null).also { pages[START] = it; box.addView(it.web) }
        current = null
        showStart()
        toast("Office hat die Programme neu geladen.")
    }

    /** Die Seite für `folder` (null = Startseite) holen oder anlegen und zeigen. Gibt zurück, ob sie neu ist. */
    private fun activate(folder: String?): Boolean {
        val key = folder ?: START
        var fresh = false
        val p = pages[key] ?: Page(folder).also {
            fresh = true
            // Höchstens KEEP_APPS Programme geladen halten: das am längsten unbenutzte weg.
            val apps = pages.filterKeys { k -> k != START }
            if (folder != null && apps.size >= KEEP_APPS) {
                val old = apps.values.filter { o -> o !== page }.minByOrNull { o -> o.used }
                if (old != null) {
                    box.removeView(old.web)
                    pages.remove(old.folder ?: START)
                    try { old.web.destroy() } catch (_: Exception) {}
                }
            }
            pages[key] = it
            box.addView(it.web)
        }
        p.used = System.currentTimeMillis()
        for (o in pages.values) o.web.visibility = if (o === p) View.VISIBLE else View.GONE
        page = p
        current = folder
        p.web.requestFocus()
        return fresh
    }

    /** Eine WebView für eine Seite, mit Brücke und Dateizugriff. */
    private fun makeWebView(owner: Page): WebView {
        val web = WebView(this)
        web.overScrollMode = View.OVER_SCROLL_NEVER
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            textZoom = 100
            setSupportZoom(false)
            builtInZoomControls = false
            displayZoomControls = false
        }
        web.addJavascriptInterface(Bridge(owner), "FederAndroid")
        web.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                loader.shouldInterceptRequest(request.url)

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (request.url.host == HOST) return false
                // Links (z. B. Hilfe-Seiten) öffnen im Browser.
                try {
                    startActivity(Intent(Intent.ACTION_VIEW, request.url))
                } catch (_: Exception) {
                }
                return true
            }

            override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
                owner.ready = false
                owner.dirty = false
            }

            /** Der Teil, der die Seiten zeigt, ist abgestürzt (z. B. zu wenig Speicher): neu anfangen. */
            override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
                main.post { restartPages() }
                return true
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                view: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams,
            ): Boolean {
                fileCallback?.onReceiveValue(null)
                fileCallback = null
                val accept = params.acceptTypes.joinToString(",").lowercase()
                if (DOCUMENT_ACCEPTS.any { accept.contains(it) }) {
                    // Datei › Öffnen: Android wählt die Datei selbst aus, damit das Programm später
                    // genau in diese Datei zurückspeichern kann.
                    callback.onReceiveValue(null)
                    openDocumentPicker()
                    return true
                }
                fileCallback = callback
                val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = if (accept.contains("image") || accept.contains(".png")) "image/*" else "*/*"
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.mode == FileChooserParams.MODE_OPEN_MULTIPLE)
                }
                return try {
                    startActivityForResult(intent, REQ_OTHER_FILE)
                    true
                } catch (_: Exception) {
                    fileCallback = null
                    false
                }
            }
        }
        return web
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    override fun onDestroy() {
        for (p in pages.values) p.web.destroy()
        io.shutdown()
        super.onDestroy()
    }

    /** App verlassen (Startbildschirm, andere App, Bildschirm aus): Änderungen sofort speichern. */
    override fun onPause() {
        // Ob es Änderungen gibt, prüft die Seite selbst (eben Getipptes kennt die App noch nicht).
        if (current != null && currentName?.let { files[it] } != null) {
            web.evaluateJavascript("window.federSaveNow && window.federSaveNow()", null)
        }
        super.onPause()
    }

    @Deprecated("Zurück-Taste")
    override fun onBackPressed() {
        if (current == null) {
            @Suppress("DEPRECATION")
            super.onBackPressed()
            return
        }
        if (leaving) return
        // Die Datei liegt auf dem Gerät: erst speichern (auch eben Getipptes), dann zur Startseite.
        if (currentName?.let { files[it] } != null) {
            web.evaluateJavascript("!!(window.federSaveNow && window.federSaveNow())") { saving ->
                if (saving != "true") {
                    if (dirty) askLeave() else showStart()
                    return@evaluateJavascript
                }
                leaving = true
                main.postDelayed({
                    if (leaving) {
                        // Keine Speicherung angekommen: wie bisher fragen.
                        leaving = false
                        askLeave()
                    }
                }, 5000)
            }
            return
        }
        if (!dirty) {
            showStart()
            return
        }
        askLeave()
    }

    /** Zurück mit ungespeicherten Änderungen ohne Datei auf dem Gerät. */
    private fun askLeave() {
        AlertDialog.Builder(this)
            .setMessage("Es gibt Änderungen, die noch nicht gespeichert sind. Trotzdem schließen?")
            .setPositiveButton("Schließen") { _, _ -> showStart() }
            .setNegativeButton("Weiter bearbeiten", null)
            .show()
    }

    /** Startseite: der Schimmer reicht bis unter die Statusleiste; in den Programmen die App-Farbe dort. */
    @Suppress("DEPRECATION")
    private fun underStatusBar(on: Boolean, color: Int = 0xFF146F74.toInt(), below: Int = 0xFFF3F7F7.toInt()) {
        window.decorView.systemUiVisibility =
            if (on) android.view.View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or android.view.View.SYSTEM_UI_FLAG_LAYOUT_STABLE else 0
        window.statusBarColor = if (on) android.graphics.Color.TRANSPARENT else color
        // Startseite dunkel (Anthrazit wie Files), in den Programmen wie deren untere Leiste.
        window.navigationBarColor = if (on) 0xFF1F2B2D.toInt() else below
    }

    private fun appBars(folder: String) = underStatusBar(
        false,
        APP_COLORS[folder] ?: 0xFF146F74.toInt(),
        // Der Leser ist ganz in Anthrazit, die anderen Programme sind unten hell.
        if (folder == "leser") 0xFF2A383B.toInt() else 0xFFF3F7F7.toInt(),
    )

    private fun showStart() {
        underStatusBar(true)
        activate(null)
        // Neu laden: die Liste „Zuletzt geöffnet“ ist dann aktuell.
        web.loadUrl("https://$HOST/start/index.html")
    }

    /** Ein Programm zeigen (Ordner in assets: text, tabelle, folie, leser). */
    private fun showApp(folder: String, template: String? = null) {
        appBars(folder)
        activate(folder)
        currentName = null
        pendingOpen = null
        // Die Seite lädt neu: erst wieder Dateien schicken, wenn sie bereit ist.
        page.ready = false
        val extra = template?.let { "&vorlage=" + Uri.encode(it) } ?: ""
        web.loadUrl("https://$HOST/$folder/index.html?autosave&phone$extra")
    }

    /** Das Programm zeigen, ohne es neu zu laden, wenn es schon geladen ist (zum Öffnen einer Datei). */
    private fun showLoaded(folder: String) {
        appBars(folder)
        if (activate(folder)) web.loadUrl("https://$HOST/$folder/index.html?autosave&phone")
    }

    /** „Öffnen mit Feder“ aus einer anderen App. Gibt zurück, ob eine Datei kam. */
    private fun handleIntent(intent: Intent?): Boolean {
        val uri: Uri = when (intent?.action) {
            Intent.ACTION_VIEW, Intent.ACTION_EDIT -> intent.data
            Intent.ACTION_SEND ->
                if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
            else -> null
        } ?: return false
        keepPermission(uri)
        openUri(uri)
        return true
    }

    /** Startseite: für welches Programm der nächste Dateiauswahl-Dialog filtert. */
    private var pickFor: String? = null

    /** Die Dateiauswahl kam von der Startseite, das Programm lädt schon im Hintergrund. */
    private var pickedFromStart = false

    private fun openDocumentPicker() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            val mimes = APP_MIMES[pickFor ?: current] ?: ALL_MIMES
            pickFor = null
            putExtra(Intent.EXTRA_MIME_TYPES, mimes)
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
            )
        }
        try {
            startActivityForResult(intent, REQ_OPEN)
        } catch (_: Exception) {
            toast("Auf diesem Gerät gibt es keine Dateiauswahl.")
        }
    }

    @Deprecated("Activity-Ergebnis")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            REQ_OPEN -> {
                val uri = data?.data
                val fromStart = pickedFromStart
                pickedFromStart = false
                if (resultCode == RESULT_OK && uri != null) {
                    keepPermission(uri)
                    openUri(uri)
                } else if (fromStart) {
                    // Abgebrochen: zurück zur Startseite, wo die Auswahl begann.
                    showStart()
                }
            }
            REQ_CREATE -> {
                val save = pendingSave ?: return
                pendingSave = null
                val uri = data?.data
                if (resultCode != RESULT_OK || uri == null) {
                    if (save.becomesDocument) {
                        declined.add(save.name)
                        toast("Nicht gespeichert. Zum Speichern „Speichern unter“ wählen.")
                    }
                    return
                }
                keepPermission(uri)
                declined.remove(save.name)
                if (save.becomesDocument) {
                    files[save.name] = uri
                    currentName = save.name
                    current?.let { remember(save.name, uri, it) }
                }
                write(uri, save.name, save.bytes, quiet = false)
            }
            REQ_OTHER_FILE -> {
                val callback = fileCallback ?: return
                fileCallback = null
                val picked = when {
                    resultCode != RESULT_OK || data == null -> null
                    data.clipData != null -> {
                        val clip = data.clipData!!
                        Array(clip.itemCount) { clip.getItemAt(it).uri }
                    }
                    data.data != null -> arrayOf(data.data!!)
                    else -> null
                }
                callback.onReceiveValue(picked)
            }
        }
    }

    /** Lese- und Schreibrecht für die Datei auch nach einem Neustart behalten, wo Android es erlaubt. */
    private fun keepPermission(uri: Uri) {
        try {
            contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
        } catch (_: Exception) {
            try {
                contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (_: Exception) {
            }
        }
    }

    /** Eine Datei lesen und im passenden Programm öffnen. */
    private fun openUri(uri: Uri) {
        io.execute {
            try {
                val name = displayName(uri) ?: "Dokument"
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: throw IOException("Datei nicht lesbar")
                val folder = appFor(name, contentResolver.getType(uri))
                main.post {
                    if (folder == null) {
                        toast("Diese Datei kann Office nicht öffnen: $name")
                        showStartIfBlank()
                        return@post
                    }
                    files[name] = uri
                    declined.remove(name)
                    remember(name, uri, folder)
                    if (current != folder) showLoaded(folder)
                    sendOpen(name, bytes)
                    currentName = name
                }
            } catch (e: Exception) {
                main.post {
                    toast("Öffnen fehlgeschlagen: ${e.message}")
                    showStartIfBlank()
                }
            }
        }
    }

    private fun showStartIfBlank() {
        if (web.url == null) showStart()
    }

    private fun sendOpen(name: String, bytes: ByteArray, target: Page = page) {
        if (!target.ready) {
            target.pendingOpen = name to bytes
            return
        }
        // Die Datei holt sich die Seite selbst (schneller als ein langer Text mit Base64).
        openSerial += 1
        openBytes = bytes
        val url = "/__datei/$openSerial"
        target.web.evaluateJavascript("window.federOpenUrl(${JSONObject.quote(name)}, '$url')", null)
    }

    /** Die gerade geöffnete Datei für die Seite (einmal abholbar über /__datei/<Nummer>). */
    @Volatile private var openBytes: ByteArray? = null
    @Volatile private var openSerial = 0

    /** Das Programm hat gespeichert: in die Datei des Dokuments schreiben oder nach dem Ort fragen. */
    private fun onSave(name: String, bytes: ByteArray, saveAsAsked: Boolean) {
        val saveAs = saveAsAsked || askNext
        askNext = false
        val target = if (saveAs) null else files[name]
        if (target != null) {
            currentName = name
            write(target, name, bytes, quiet = true)
            if (leaving) {
                leaving = false
                dirty = false
                showStart()
            }
            return
        }
        val document = KEEPS_EVERYTHING.any { name.lowercase().endsWith(it) }
        if (!saveAs && document && declined.contains(name)) return
        val waiting = pendingSave
        if (waiting != null) {
            // Der Speicherort-Dialog ist schon offen: den neuesten Stand nehmen.
            if (waiting.name == name) waiting.bytes = bytes
            return
        }
        pendingSave = PendingSave(name, bytes, document)
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = mimeFor(name)
            putExtra(Intent.EXTRA_TITLE, name)
        }
        try {
            startActivityForResult(intent, REQ_CREATE)
        } catch (_: Exception) {
            pendingSave = null
            toast("Auf diesem Gerät gibt es keinen Speichern-Dialog.")
        }
    }

    private fun write(uri: Uri, name: String, bytes: ByteArray, quiet: Boolean) {
        io.execute {
            try {
                val out = try {
                    contentResolver.openOutputStream(uri, "wt")
                } catch (_: Exception) {
                    contentResolver.openOutputStream(uri, "w")
                } ?: throw IOException("Datei nicht beschreibbar")
                out.use { it.write(bytes) }
                if (!quiet) main.post { toast("Gespeichert") }
            } catch (e: Exception) {
                main.post {
                    // Beim nächsten Speichern nach einem neuen Ort fragen (z. B. schreibgeschützte Datei).
                    if (files[name] == uri) files.remove(name)
                    if (currentName == name) currentName = null
                    toast("Speichern fehlgeschlagen: ${e.message}")
                }
            }
        }
    }

    private fun displayName(uri: Uri): String? {
        try {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst() && !c.isNull(0)) return c.getString(0)
            }
        } catch (_: Exception) {
        }
        return uri.lastPathSegment?.substringAfterLast('/')
    }

    /** Ein kurzer Name für den Ort einer Datei: die App oder der Speicher, der sie hält. */
    private fun placeOf(uri: Uri): String {
        val auth = uri.authority ?: return ""
        val label = when {
            auth == "com.android.externalstorage.documents" -> "Handy"
            auth.contains("downloads") -> "Downloads"
            auth.startsWith("app.schiefer.files") -> "Files"
            auth.contains("google.android.apps.docs") -> "Google Drive"
            else -> try {
                val info = packageManager.resolveContentProvider(auth, 0)
                info?.loadLabel(packageManager)?.toString() ?: ""
            } catch (_: Exception) {
                ""
            }
        }
        // Der Ordner, soweit die Adresse ihn verrät (Handy: "primary:Documents/Briefe").
        val folder = try {
            android.provider.DocumentsContract.getDocumentId(uri).substringAfter(':', "").substringBeforeLast('/', "")
        } catch (_: Exception) {
            ""
        }
        return if (folder.isNotEmpty() && !folder.contains("%")) "$label › ${folder.replace("/", " › ")}" else label
    }

    private fun askRename() {
        val name = currentName
        val uri = name?.let { files[it] }
        if (name == null || uri == null) {
            toast("Erst speichern, dann umbenennen.")
            return
        }
        val stem = name.substringBeforeLast('.')
        val ext = name.substringAfterLast('.', "")
        val input = android.widget.EditText(this).apply {
            setText(stem)
            setSelection(stem.length)
            isSingleLine = true
        }
        val box = android.widget.FrameLayout(this).apply {
            val pad = (20 * resources.displayMetrics.density).toInt()
            setPadding(pad, pad / 2, pad, 0)
            addView(input)
        }
        AlertDialog.Builder(this)
            .setTitle("Umbenennen")
            .setView(box)
            .setPositiveButton("OK") { _, _ ->
                val wanted = input.text.toString().trim()
                if (wanted.isEmpty() || wanted == stem) return@setPositiveButton
                val newName = if (ext.isEmpty()) wanted else "$wanted.$ext"
                val renamed = try {
                    android.provider.DocumentsContract.renameDocument(contentResolver, uri, newName)
                } catch (_: Exception) {
                    null
                }
                if (renamed == null) {
                    toast("Hier lässt sich nicht umbenennen. Nimm „Speichern unter“.")
                } else {
                    keepPermission(renamed)
                    files.remove(name)
                    forget(uri)
                    // Neu laden, damit der neue Name überall steht.
                    current?.let { showApp(it) }
                    openUri(renamed)
                }
            }
            .setNegativeButton("Abbrechen", null)
            .show()
    }

    private fun shareCurrent() {
        val name = currentName
        val uri = name?.let { files[it] }
        if (name == null || uri == null) {
            toast("Erst speichern, dann teilen.")
            return
        }
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mimeFor(name)
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        try {
            startActivity(Intent.createChooser(send, "Teilen"))
        } catch (_: Exception) {
            toast("Keine App zum Teilen gefunden.")
        }
    }

    private fun printBytes(name: String, bytes: ByteArray) {
        val manager = getSystemService(PRINT_SERVICE) as? android.print.PrintManager ?: return
        val job = name.ifEmpty { "Office" }
        manager.print(job, object : android.print.PrintDocumentAdapter() {
            override fun onLayout(
                old: android.print.PrintAttributes?,
                new: android.print.PrintAttributes?,
                cancel: android.os.CancellationSignal?,
                callback: LayoutResultCallback,
                extras: Bundle?,
            ) {
                if (cancel?.isCanceled == true) {
                    callback.onLayoutCancelled()
                    return
                }
                val info = android.print.PrintDocumentInfo.Builder(if (job.endsWith(".pdf")) job else "$job.pdf")
                    .setContentType(android.print.PrintDocumentInfo.CONTENT_TYPE_DOCUMENT)
                    .build()
                callback.onLayoutFinished(info, true)
            }

            override fun onWrite(
                pages: Array<out android.print.PageRange>?,
                destination: android.os.ParcelFileDescriptor,
                cancel: android.os.CancellationSignal?,
                callback: WriteResultCallback,
            ) {
                try {
                    java.io.FileOutputStream(destination.fileDescriptor).use { it.write(bytes) }
                    callback.onWriteFinished(arrayOf(android.print.PageRange.ALL_PAGES))
                } catch (e: Exception) {
                    callback.onWriteFailed(e.message)
                }
            }
        }, null)
    }

    // ---- Zuletzt geöffnet ------------------------------------------------------------------------

    private val recentPrefs by lazy { getSharedPreferences("zuletzt", MODE_PRIVATE) }

    private fun recentList(): org.json.JSONArray =
        try { org.json.JSONArray(recentPrefs.getString("liste", "[]")) } catch (_: Exception) { org.json.JSONArray() }

    /** Eine Datei vorne in die Liste „Zuletzt geöffnet“ (höchstens 8). */
    private fun remember(name: String, uri: Uri, folder: String) {
        val old = recentList()
        val list = org.json.JSONArray()
        list.put(JSONObject().put("name", name).put("folder", folder).put("uri", uri.toString()).put("time", System.currentTimeMillis()))
        for (i in 0 until old.length()) {
            val o = old.optJSONObject(i) ?: continue
            if (o.optString("uri") == uri.toString()) continue
            if (list.length() >= 8) break
            list.put(o)
        }
        recentPrefs.edit().putString("liste", list.toString()).apply()
    }

    private fun forget(uri: Uri) {
        val old = recentList()
        val list = org.json.JSONArray()
        for (i in 0 until old.length()) {
            val o = old.optJSONObject(i) ?: continue
            if (o.optString("uri") != uri.toString()) list.put(o)
        }
        recentPrefs.edit().putString("liste", list.toString()).apply()
    }

    private fun recentJson(): String = recentList().toString()

    /** Eine Datei aus „Zuletzt geöffnet“: noch lesbar? Dann öffnen, sonst aus der Liste nehmen. */
    private fun openRecentUri(uri: Uri) {
        val readable = try {
            contentResolver.openInputStream(uri)?.close()
            true
        } catch (_: Exception) {
            false
        }
        if (!readable) {
            forget(uri)
            toast("Die Datei ist nicht mehr da oder Office darf sie nicht mehr öffnen.")
            web.evaluateJavascript("window.federRecent && window.federRecent()", null)
            return
        }
        openUri(uri)
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    /** Die Seiten rufen diese Funktionen über `feder-android.js` und die Startseite auf (nicht im Hauptthread). */
    private inner class Bridge(private val owner: Page) {
        /** Höhe der Statusleiste in CSS-Pixeln (für den Kopf der Startseite). */
        @JavascriptInterface
        fun statusTop(): Float {
            val id = resources.getIdentifier("status_bar_height", "dimen", "android")
            return if (id > 0) resources.getDimensionPixelSize(id) / resources.displayMetrics.density else 0f
        }

        @JavascriptInterface
        fun ready() {
            main.post {
                owner.ready = true
                val open = owner.pendingOpen
                owner.pendingOpen = null
                if (open != null) sendOpen(open.first, open.second, owner)
            }
        }

        @JavascriptInterface
        fun save(name: String, b64: String, saveAs: Boolean) {
            val bytes = Base64.decode(b64, Base64.DEFAULT)
            main.post { onSave(name, bytes, saveAs) }
        }

        /** Der Speichern-Knopf wurde gedrückt: ein abgebrochener Speicherort wird wieder erfragt. */
        @JavascriptInterface
        fun saveClicked() {
            main.post { declined.clear() }
        }

        /** Zwischenablage: Text hineinlegen (Kopieren, Ausschneiden). */
        @JavascriptInterface
        fun setClipboard(text: String) {
            main.post {
                val cm = getSystemService(android.content.ClipboardManager::class.java)
                cm?.setPrimaryClip(android.content.ClipData.newPlainText("Office", text))
            }
        }

        /** Zwischenablage: Text herausholen (Einfügen); leer, wenn keiner da ist. */
        @JavascriptInterface
        fun clipboardText(): String {
            val cm = getSystemService(android.content.ClipboardManager::class.java) ?: return ""
            val clip = cm.primaryClip ?: return ""
            if (clip.itemCount == 0) return ""
            return clip.getItemAt(0).coerceToText(this@MainActivity)?.toString() ?: ""
        }

        /** Datei-Seite: wo das Dokument liegt, kurz („HiDrive“, „Handy“ …), oder leer ohne Datei. */
        @JavascriptInterface
        fun fileInfo(): String {
            val uri = currentName?.let { files[it] } ?: return ""
            return placeOf(uri)
        }

        /** Datei-Seite „Speichern unter“: die nächste Speicherung fragt nach Ort und Namen. */
        @JavascriptInterface
        fun saveAsNext() {
            main.post {
                askNext = true
                declined.clear()
            }
        }

        /** Datei-Seite „Umbenennen“. */
        @JavascriptInterface
        fun rename() {
            main.post { askRename() }
        }

        /** Datei-Seite „Teilen“: die Datei des Dokuments an eine andere App geben. */
        @JavascriptInterface
        fun share() {
            main.post { shareCurrent() }
        }

        /** Leser: die geöffnete PDF-Datei drucken. */
        @JavascriptInterface
        fun printFile() {
            main.postDelayed({
                val name = currentName
                val uri = name?.let { files[it] }
                if (name == null || uri == null) {
                    toast("Erst speichern, dann drucken.")
                    return@postDelayed
                }
                io.execute {
                    val bytes = try {
                        contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    } catch (_: Exception) {
                        null
                    }
                    main.post { if (bytes != null) printBytes(name, bytes) else toast("Die Datei lässt sich nicht lesen.") }
                }
            }, 600)
        }

        /** Drucken: ein PDF an den Android-Druckdialog geben. */
        @JavascriptInterface
        fun printPdf(name: String, b64: String) {
            val bytes = Base64.decode(b64, Base64.DEFAULT)
            main.post { printBytes(name, bytes) }
        }

        @JavascriptInterface
        fun dirty(value: Boolean) {
            main.post { owner.dirty = value }
        }

        /** Ob das Dokument eine Datei auf dem Gerät hat (dann speichert AutoSpeichern dorthin). */
        @JavascriptInterface
        fun hasFile(): Boolean = owner.currentName != null

        /** Startseite: die zuletzt geöffneten Dateien (JSON-Liste mit name, folder, uri). */
        @JavascriptInterface
        fun recentFiles(): String = recentJson()

        /** Startseite: eine zuletzt geöffnete Datei wieder öffnen. */
        @JavascriptInterface
        fun openRecent(uri: String) {
            main.post { openRecentUri(Uri.parse(uri)) }
        }

        @JavascriptInterface
        fun failed(error: String) {
            main.post { toast("Das Programm konnte nicht starten: $error") }
        }

        /** Zurück-Knopf in der Leiste des Programms: wie die Zurück-Taste. */
        @JavascriptInterface
        fun back() {
            main.post {
                @Suppress("DEPRECATION")
                onBackPressed()
            }
        }

        /** Startseite: ein Programm öffnen. */
        @JavascriptInterface
        fun openApp(folder: String) {
            main.post { if (folder in APP_MIMES.keys) showApp(folder) }
        }

        /** Startseite: eine Datei auswählen und im passenden Programm öffnen. */
        @JavascriptInterface
        fun openFile() {
            main.post { openDocumentPicker() }
        }

        /** Startseite: eine Datei für ein bestimmtes Programm auswählen. */
        @JavascriptInterface
        fun openFileFor(folder: String) {
            main.post {
                pickFor = folder.takeIf { it in APP_MIMES.keys }
                // Das Programm schon laden, während die Dateiauswahl offen ist: danach geht das Öffnen schneller.
                if (pickFor != null && current != folder) {
                    showLoaded(folder)
                    pickedFromStart = true
                }
                openDocumentPicker()
            }
        }

        /** Startseite: ein neues Dokument aus einer Vorlage. */
        @JavascriptInterface
        fun openTemplate(folder: String, template: String) {
            main.post { if (folder in APP_MIMES.keys) showApp(folder, template) }
        }
    }

    /** Die Dateien aus `assets/`, mit dem richtigen Dateityp (WASM!). */
    private inner class WebAssets : WebViewAssetLoader.PathHandler {
        override fun handle(path: String): WebResourceResponse? {
            if (path.startsWith("__datei/")) {
                val bytes = openBytes ?: return null
                openBytes = null
                return WebResourceResponse("application/octet-stream", null, java.io.ByteArrayInputStream(bytes))
            }
            val file = if (path.isEmpty() || path.endsWith("/")) path + "index.html" else path
            return try {
                val mime = mimeFor(file)
                val encoding = if (mime.startsWith("text/") || mime == "application/javascript") "utf-8" else null
                WebResourceResponse(mime, encoding, assets.open(file))
            } catch (_: IOException) {
                null
            }
        }
    }

    companion object {
        private const val START = "start"

        /** So viele Programme bleiben höchstens gleichzeitig geladen (Arbeitsspeicher). */
        private const val KEEP_APPS = 2
        private const val REQ_OPEN = 1
        private const val REQ_CREATE = 2
        private const val REQ_OTHER_FILE = 3
        private const val HOST = "appassets.androidplatform.net"

        /** Was die Dateidialoge der Programme beim Öffnen eines Dokuments anbieten. */
        private val DOCUMENT_ACCEPTS = listOf(".docx", "wordprocessingml", ".xlsx", "spreadsheetml", ".pptx", "presentationml", ".pdf", "application/pdf")

        /** Formate, die alles behalten: nur solche werden zur Datei des Dokuments. */
        private val KEEPS_EVERYTHING = listOf(
            ".docx", ".docm", ".dotx", ".dotm", ".odt", ".ott", ".rtf",
            ".xlsx", ".xlsm", ".ods",
            ".pptx", ".odp",
            ".pdf",
        )

        private val TEXT_MIMES = arrayOf(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
            "application/vnd.ms-word.document.macroEnabled.12",
            "application/msword",
            "application/vnd.oasis.opendocument.text",
            "application/rtf",
            "text/rtf",
            "text/markdown",
            "text/plain",
        )
        private val SHEET_MIMES = arrayOf(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/vnd.ms-excel.sheet.macroEnabled.12",
            "application/vnd.ms-excel",
            "application/vnd.oasis.opendocument.spreadsheet",
            "text/csv",
            "text/comma-separated-values",
        )
        private val SLIDE_MIMES = arrayOf(
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/vnd.ms-powerpoint",
            "application/vnd.oasis.opendocument.presentation",
        )
        private val PDF_MIMES = arrayOf("application/pdf")
        private val ALL_MIMES = TEXT_MIMES + SHEET_MIMES + SLIDE_MIMES + PDF_MIMES + arrayOf("application/octet-stream")

        private val APP_MIMES = mapOf(
            "text" to TEXT_MIMES + arrayOf("application/octet-stream"),
            "tabelle" to SHEET_MIMES + arrayOf("application/octet-stream"),
            "folie" to SLIDE_MIMES + arrayOf("application/octet-stream"),
            "leser" to PDF_MIMES,
        )

        /** Die dunkle Farbe jedes Programms für die Statusleiste. */
        private val APP_COLORS = mapOf(
            "text" to 0xFF146F74.toInt(),
            "tabelle" to 0xFF18765A.toInt(),
            "folie" to 0xFF9C2F4A.toInt(),
            "leser" to 0xFF1F2B2D.toInt(),
        )

        /** Das Programm für eine Datei, nach Endung oder Dateityp. */
        private fun appFor(name: String, mime: String?): String? {
            when (name.substringAfterLast('.', "").lowercase()) {
                "docx", "docm", "dotx", "dotm", "doc", "dot", "odt", "ott", "rtf", "md", "markdown", "txt" -> return "text"
                "xlsx", "xlsm", "xltx", "xls", "ods", "csv", "tsv" -> return "tabelle"
                "pptx", "pptm", "potx", "ppt", "odp" -> return "folie"
                "pdf" -> return "leser"
            }
            return when {
                mime == null -> null
                mime in TEXT_MIMES -> "text"
                mime in SHEET_MIMES -> "tabelle"
                mime in SLIDE_MIMES -> "folie"
                mime in PDF_MIMES -> "leser"
                else -> null
            }
        }

        private fun mimeFor(name: String): String = when (name.substringAfterLast('.', "").lowercase()) {
            "html", "htm" -> "text/html"
            "js", "mjs" -> "application/javascript"
            "wasm" -> "application/wasm"
            "css" -> "text/css"
            "json" -> "application/json"
            "png" -> "image/png"
            "ico" -> "image/x-icon"
            "svg" -> "image/svg+xml"
            "ttf" -> "font/ttf"
            "otf" -> "font/otf"
            "woff2" -> "font/woff2"
            "docx" -> "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            "dotx" -> "application/vnd.openxmlformats-officedocument.wordprocessingml.template"
            "docm" -> "application/vnd.ms-word.document.macroEnabled.12"
            "doc" -> "application/msword"
            "odt" -> "application/vnd.oasis.opendocument.text"
            "rtf" -> "application/rtf"
            "xlsx" -> "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            "ods" -> "application/vnd.oasis.opendocument.spreadsheet"
            "csv" -> "text/csv"
            "pptx" -> "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            "odp" -> "application/vnd.oasis.opendocument.presentation"
            "pdf" -> "application/pdf"
            "md" -> "text/markdown"
            "txt" -> "text/plain"
            else -> "application/octet-stream"
        }
    }
}
