// Verbindet die Web-Fassungen der Feder-Programme (Host-Modus data-host="page") mit der
// Android-App. Die App stellt window.FederAndroid bereit (MainActivity.Bridge).
(function () {
  var APPS = [
    ['wordcraft_canvas', 'wordcraft'],
    ['gridcraft_canvas', 'gridcraft'],
    ['deckcraft_canvas', 'deckcraft'],
    ['pdfcraft', 'pdfcraft'],
  ];
  var canvas = null, app = null;
  for (var i = 0; i < APPS.length; i++) {
    canvas = document.getElementById(APPS[i][0]);
    if (canvas) { app = APPS[i][1]; break; }
  }
  var A = window.FederAndroid;
  if (!canvas || !A) return;

  function toBase64(buffer) {
    var bytes = new Uint8Array(buffer);
    var parts = [];
    for (var i = 0; i < bytes.length; i += 0x8000) {
      parts.push(String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000)));
    }
    return btoa(parts.join(''));
  }

  function fromBase64(text) {
    var bin = atob(text);
    var bytes = new Uint8Array(bin.length);
    for (var i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    return bytes.buffer;
  }

  var dirty = false;
  canvas.addEventListener(app + ':ready', function () { A.ready(); });
  canvas.addEventListener(app + ':save', function (e) {
    var d = e.detail || {};
    A.save(String(d.name || 'Dokument'), toBase64(d.bytes), !!d.saveAs);
  });
  canvas.addEventListener(app + ':dirty', function (e) {
    dirty = !!(e.detail && e.detail.dirty);
    A.dirty(dirty);
  });
  // Zurück-Knopf der Handy-Leiste: zur Startseite der App.
  window.addEventListener('feder:back', function () { if (A.back) A.back(); });
  // Speichern-Knopf der Handy-Leiste: auch nach einem abgebrochenen Speichern-Fenster wieder fragen.
  window.addEventListener('feder:save', function () { if (A.saveClicked) A.saveClicked(); });
  canvas.addEventListener(app + ':failed', function (e) { A.failed(String((e.detail && e.detail.error) || '')); });

  // Bytes aus dem Programm an die App (Drucken: printPdf, Exportieren: save mit „Speichern unter“).
  window.federAndroidBytes = function (method, name, bytes) {
    var b64 = toBase64(bytes.buffer ? bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) : bytes);
    if (method === 'save') A.save(String(name), b64, true);
    else if (A[method]) A[method](String(name), b64);
    return true;
  };

  // Die App öffnet eine Datei vom Gerät.
  window.federOpen = function (name, base64) {
    canvas.dispatchEvent(new CustomEvent(app + ':open', { detail: { name: name, bytes: fromBase64(base64) } }));
  };

  // AutoSpeichern für Tabelle, Folie und Leser: wenn das Dokument eine Datei auf dem Handy hat und
  // seit 2,5 Sekunden nichts getippt wurde, „Strg+S“ drücken. Feder Text speichert selbst (?autosave).
  if (app === 'wordcraft') return;
  var lastInput = 0, lastSave = 0, pressing = false;
  function touched() { if (!pressing) lastInput = Date.now(); }
  ['keydown', 'pointerdown', 'input', 'compositionupdate'].forEach(function (t) {
    document.addEventListener(t, touched, true);
  });
  function press(type) {
    var init = { key: 's', code: 'KeyS', keyCode: 83, which: 83, ctrlKey: true, bubbles: true, cancelable: true };
    (document.activeElement || document.body).dispatchEvent(new KeyboardEvent(type, init));
  }
  setInterval(function () {
    var now = Date.now();
    if (!dirty || !A.hasFile() || now - lastInput < 2500 || now - lastSave < 4000) return;
    lastSave = now;
    pressing = true;
    press('keydown');
    press('keyup');
    pressing = false;
  }, 1000);
})();
