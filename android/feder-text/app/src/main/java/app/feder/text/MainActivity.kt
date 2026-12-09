package app.feder.text

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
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
 * Feder Text für Android (Testfassung).
 *
 * Die App zeigt die Web-Fassung von Feder Text (WASM, aus wordcraft/apps/wordcraft-web) in einer
 * WebView. Die Seite läuft im Host-Modus (`data-host="page"`): Feder Text schickt jede Speicherung
 * als `wordcraft:save` an die Seite, `feder-android.js` reicht sie an [Bridge] weiter, und diese
 * App schreibt die Datei zurück in die Datei auf dem Gerät, aus der das Dokument stammt. Mit
 * `?autosave` ist AutoSpeichern in Feder Text an, wie in der Windows- und Linux-Fassung.
 */
class MainActivity : Activity() {

    private lateinit var web: WebView
    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** Feder Text läuft und hört auf geöffnete Dateien. */
    private var ready = false

    /** Eine Datei, die vor dem Start von Feder Text geöffnet wurde. */
    private var pendingOpen: Pair<String, ByteArray>? = null

    /** Die Dateien auf dem Gerät, nach dem Namen, unter dem Feder Text sie speichert. */
    private val files = HashMap<String, Uri>()

    /** Namen, bei denen der Speicherort-Dialog abgebrochen wurde. */
    private val declined = HashSet<String>()

    private var dirty = false

    /** Eine Speicherung, die auf die Wahl des Speicherorts wartet. */
    private var pendingSave: PendingSave? = null

    /** Der Dateidialog der Seite (Bilder, Schriften …), solange er offen ist. */
    private var fileCallback: ValueCallback<Array<Uri>>? = null

    private class PendingSave(val name: String, var bytes: ByteArray, val becomesDocument: Boolean)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val loader = WebViewAssetLoader.Builder()
            .setDomain(HOST)
            .addPathHandler("/web/", WebAssets())
            .build()

        web = WebView(this)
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
        web.addJavascriptInterface(Bridge(), "FederAndroid")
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
                if (accept.contains(".docx") || accept.contains("wordprocessingml")) {
                    // Datei › Öffnen: Android wählt die Datei selbst aus, damit Feder Text später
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
        setContentView(web)

        handleIntent(intent)
        web.loadUrl(START)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    override fun onDestroy() {
        web.destroy()
        io.shutdown()
        super.onDestroy()
    }

    @Deprecated("Zurück-Taste")
    override fun onBackPressed() {
        if (!dirty) {
            @Suppress("DEPRECATION")
            super.onBackPressed()
            return
        }
        AlertDialog.Builder(this)
            .setMessage("Es gibt Änderungen, die noch nicht gespeichert sind. Trotzdem schließen?")
            .setPositiveButton("Schließen") { _, _ -> finish() }
            .setNegativeButton("Weiter bearbeiten", null)
            .show()
    }

    /** „Öffnen mit Feder Text“ aus einer anderen App. */
    private fun handleIntent(intent: Intent?) {
        val uri: Uri? = when (intent?.action) {
            Intent.ACTION_VIEW, Intent.ACTION_EDIT -> intent.data
            Intent.ACTION_SEND ->
                if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
            else -> null
        }
        if (uri != null) {
            keepPermission(uri)
            openUri(uri)
        }
    }

    private fun openDocumentPicker() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_MIME_TYPES, DOC_MIMES)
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
                if (resultCode == RESULT_OK && uri != null) {
                    keepPermission(uri)
                    openUri(uri)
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
                if (save.becomesDocument) files[save.name] = uri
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

    private fun openUri(uri: Uri) {
        io.execute {
            try {
                val name = displayName(uri) ?: "Dokument.docx"
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: throw IOException("Datei nicht lesbar")
                main.post {
                    files[name] = uri
                    declined.remove(name)
                    sendOpen(name, bytes)
                }
            } catch (e: Exception) {
                main.post { toast("Öffnen fehlgeschlagen: ${e.message}") }
            }
        }
    }

    private fun sendOpen(name: String, bytes: ByteArray) {
        if (!ready) {
            pendingOpen = name to bytes
            return
        }
        val b64 = Base64.encodeToString(bytes, Base64.NO_WRAP)
        web.evaluateJavascript("window.federOpen(${JSONObject.quote(name)}, '$b64')", null)
    }

    /** Feder Text hat gespeichert: in die Datei des Dokuments schreiben oder nach dem Ort fragen. */
    private fun onSave(name: String, bytes: ByteArray, saveAs: Boolean) {
        val target = if (saveAs) null else files[name]
        if (target != null) {
            write(target, name, bytes, quiet = true)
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

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    /** Die Seite ruft diese Funktionen über `feder-android.js` auf (nicht im Hauptthread). */
    private inner class Bridge {
        @JavascriptInterface
        fun ready() {
            main.post {
                ready = true
                pendingOpen?.let { (name, bytes) -> sendOpen(name, bytes) }
                pendingOpen = null
            }
        }

        @JavascriptInterface
        fun save(name: String, b64: String, saveAs: Boolean) {
            val bytes = Base64.decode(b64, Base64.DEFAULT)
            main.post { onSave(name, bytes, saveAs) }
        }

        @JavascriptInterface
        fun dirty(value: Boolean) {
            main.post { dirty = value }
        }

        @JavascriptInterface
        fun failed(error: String) {
            main.post { toast("Feder Text konnte nicht starten: $error") }
        }
    }

    /** Die Dateien der Web-Fassung aus `assets/web/`, mit dem richtigen Dateityp (WASM!). */
    private inner class WebAssets : WebViewAssetLoader.PathHandler {
        override fun handle(path: String): WebResourceResponse? {
            val file = path.ifEmpty { "index.html" }
            return try {
                val mime = mimeFor(file)
                val encoding = if (mime.startsWith("text/") || mime == "application/javascript") "utf-8" else null
                WebResourceResponse(mime, encoding, assets.open("web/$file"))
            } catch (_: IOException) {
                null
            }
        }
    }

    companion object {
        private const val REQ_OPEN = 1
        private const val REQ_CREATE = 2
        private const val REQ_OTHER_FILE = 3
        private const val HOST = "appassets.androidplatform.net"
        private const val START = "https://$HOST/web/index.html?autosave&phone"

        /** Formate, die alles behalten: nur solche werden zur Datei des Dokuments. */
        private val KEEPS_EVERYTHING = listOf(".docx", ".docm", ".dotx", ".dotm", ".odt", ".ott", ".rtf")

        private val DOC_MIMES = arrayOf(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
            "application/vnd.ms-word.document.macroEnabled.12",
            "application/msword",
            "application/vnd.oasis.opendocument.text",
            "application/rtf",
            "text/rtf",
            "text/markdown",
            "text/plain",
            "application/octet-stream",
        )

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
            "pdf" -> "application/pdf"
            "md" -> "text/markdown"
            "txt" -> "text/plain"
            else -> "application/octet-stream"
        }
    }
}
