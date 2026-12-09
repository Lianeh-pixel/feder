// Verbindet die Web-Fassung von Feder Text (Host-Modus data-host="page") mit der Android-App.
// Die App stellt window.FederAndroid bereit (MainActivity.Bridge).
(function () {
  var canvas = document.getElementById('wordcraft_canvas');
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

  // Handy: kein Lineal; hochkant der Fließtext („Weblayout“), der sich der Bildschirmbreite anpasst.
  function phoneView() {
    var api = window.wordcraft;
    if (!api || !api.execute) return;
    api.execute('view.ruler', { value: false }).catch(function () {});
    if (window.innerHeight > window.innerWidth) {
      api.execute('view.webLayout', {}).catch(function () {});
      // Die Oberfläche ist hochkant verkleinert (wie ?phone in Feder Text); der Text soll trotzdem
      // so groß sein wie am PC bei 100 %.
      var scale = Math.min(Math.max(Math.min(window.innerWidth / 720, window.innerHeight / 560), 0.5), 1.15);
      api.execute('view.zoom', { value: Math.round(100 / scale) }).catch(function () {});
    }
  }

  canvas.addEventListener('wordcraft:ready', function () {
    A.ready();
    setTimeout(phoneView, 300);
  });
  canvas.addEventListener('wordcraft:save', function (e) {
    var d = e.detail || {};
    A.save(String(d.name || 'Dokument.docx'), toBase64(d.bytes), !!d.saveAs);
  });
  canvas.addEventListener('wordcraft:dirty', function (e) { A.dirty(!!(e.detail && e.detail.dirty)); });
  canvas.addEventListener('wordcraft:failed', function (e) { A.failed(String((e.detail && e.detail.error) || '')); });

  // Die App öffnet eine Datei vom Gerät.
  window.federOpen = function (name, base64) {
    canvas.dispatchEvent(new CustomEvent('wordcraft:open', { detail: { name: name, bytes: fromBase64(base64) } }));
    setTimeout(phoneView, 800);
  };
})();
