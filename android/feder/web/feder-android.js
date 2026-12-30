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
  // Schneller Weg: die App stellt die Datei unter einer eigenen Adresse bereit.
  window.federOpenUrl = function (name, url) {
    fetch(url).then(function (r) { if (!r.ok) throw new Error(r.status); return r.arrayBuffer(); })
      .then(function (buf) { canvas.dispatchEvent(new CustomEvent(app + ':open', { detail: { name: name, bytes: buf } })); })
      .catch(function (e) { console.log('federOpenUrl', e); });
  };


  // ---- Finger-Bedienung -------------------------------------------------------------------------
  // Der Browser meldet einen Fingertipp zweimal (als Berührung und als Zeiger). Das Programm sah
  // darin einen Doppeltipp und markierte ganze Wörter. Die Zeiger-Meldungen von Fingern bleiben
  // deshalb draußen; das Programm bekommt nur die Berührungen.
  ['pointerdown', 'pointerup', 'pointermove', 'pointercancel'].forEach(function (t) {
    window.addEventListener(t, function (e) {
      if (e.pointerType === 'touch') e.stopImmediatePropagation();
    }, true);
  });

  // Zwischenablage über die App (der Browser in der App darf sie nicht selbst benutzen).
  if (A.setClipboard) {
    try {
      var orig = navigator.clipboard;
      var clip = {
        writeText: function (t) { A.setClipboard(String(t)); return Promise.resolve(); },
        readText: function () { return Promise.resolve(A.clipboardText ? String(A.clipboardText() || '') : ''); },
        write: function (items) {
          // Nur den reinen Text übernehmen.
          try {
            var it = items && items[0];
            if (it && it.types && it.types.indexOf('text/plain') >= 0) {
              return it.getType('text/plain').then(function (b) { return b.text(); }).then(function (t) { A.setClipboard(t); });
            }
          } catch (err) {}
          return orig && orig.write ? orig.write(items) : Promise.resolve();
        },
        read: function () { return orig && orig.read ? orig.read() : Promise.reject(new Error('no clipboard')); },
      };
      Object.defineProperty(navigator, 'clipboard', { value: clip, configurable: true });
    } catch (err) {}
  }

  // Tastatur: Ein Tipp, solange getippt wird, lässt sie nicht kurz zu- und wieder aufgehen.
  function agentInput() {
    var a = document.activeElement;
    return a && a.tagName === 'INPUT' && a !== canvas ? a : null;
  }
  window.addEventListener('touchend', function () {
    var input = agentInput();
    if (!input) return;
    input.blur = function () {};
    setTimeout(function () { delete input.blur; }, 0);
  }, true);

  // Text und Tabelle: mit dem Finger ziehen scrollt das Dokument (wie in anderen Handy-Apps).
  // Kurz tippen setzt den Cursor bzw. wählt die Zelle; gedrückt halten und dann ziehen markiert.
  // Leser: genauso, solange gelesen wird (das Programm setzt window.federPan); beim Markieren,
  // Ausfüllen und in Fenstern (Unterschrift zeichnen) bekommt das Programm den Finger direkt.
  if (app === 'wordcraft' || app === 'gridcraft' || app === 'pdfcraft' || app === 'deckcraft') {
    var HOLD = 450, SLOP = 10;
    var g = null, fling = 0;
    function fire(type, touch, list) {
      var t = new Touch({ identifier: touch.identifier, target: canvas, clientX: touch.clientX, clientY: touch.clientY,
        pageX: touch.pageX, pageY: touch.pageY, screenX: touch.screenX, screenY: touch.screenY });
      var ev = new TouchEvent(type, { touches: list ? [t] : [], targetTouches: list ? [t] : [], changedTouches: [t],
        bubbles: true, cancelable: true, composed: true });
      canvas.dispatchEvent(ev);
    }
    function hover(x, y) {
      canvas.dispatchEvent(new MouseEvent('mousemove', { clientX: x, clientY: y, bubbles: true, cancelable: true }));
    }
    function wheel(x, y, dx, dy) {
      canvas.dispatchEvent(new WheelEvent('wheel', { clientX: x, clientY: y, deltaX: -dx, deltaY: -dy, deltaMode: 0,
        bubbles: true, cancelable: true }));
    }
    function stopFling() { if (fling) { cancelAnimationFrame(fling); fling = 0; } }
    function pass() { g = null; }
    // Alle Programme: mit zwei Fingern zoomen. Das Programm bekommt dafür Strg+Mausrad an der Mitte zwischen den Fingern.
    var pinch = null;
    function spread(ts) { return Math.hypot(ts[0].clientX - ts[1].clientX, ts[0].clientY - ts[1].clientY); }
    function mid(ts) { return { x: (ts[0].clientX + ts[1].clientX) / 2, y: (ts[0].clientY + ts[1].clientY) / 2 }; }
    {
      canvas.addEventListener('touchstart', function (e) {
        if (!e.isTrusted) return;
        if (pinch) { e.stopImmediatePropagation(); e.preventDefault(); return; }
        if (e.touches.length !== 2) return;
        if (g && g.timer) clearTimeout(g.timer);
        g = null;
        stopFling();
        pinch = { d: Math.max(1, spread(e.touches)) };
        e.stopImmediatePropagation();
        e.preventDefault();
      }, true);
      window.addEventListener('touchmove', function (e) {
        if (!e.isTrusted || !pinch) return;
        e.stopImmediatePropagation();
        e.preventDefault();
        if (e.touches.length < 2) return;
        var d = Math.max(1, spread(e.touches)), m = mid(e.touches);
        function zoomWheel(dy) {
          hover(m.x, m.y);
          canvas.dispatchEvent(new WheelEvent('wheel', { clientX: m.x, clientY: m.y, deltaY: dy, deltaMode: 0, ctrlKey: true,
            bubbles: true, cancelable: true }));
        }
        if (app === 'pdfcraft') {
          // Der Leser zoomt stufenlos mit der Fingerbewegung.
          var dy = -100 * Math.log(d / pinch.d);
          if (Math.abs(dy) < 0.5) return;
          pinch.d = d;
          zoomWheel(dy);
          return;
        }
        // Text, Tabelle und Präsentation zoomen in Stufen (jedes Rad-Ereignis ist eine Stufe):
        // eine Stufe je 15 % Fingerabstand (Tabelle hat größere Stufen: je 35 %).
        var R = app === 'gridcraft' ? 1.35 : 1.15, STEP = Math.log(R), acc = Math.log(d / pinch.d);
        while (acc >= STEP) { zoomWheel(-10); acc -= STEP; pinch.d *= R; }
        while (acc <= -STEP) { zoomWheel(10); acc += STEP; pinch.d /= R; }
      }, true);
      function pinchEnd(e) {
        if (!e.isTrusted || !pinch) return;
        e.stopImmediatePropagation();
        e.preventDefault();
        // Erst wenn alle Finger oben sind, ist das Zoomen vorbei (der letzte Finger scrollt nicht nach).
        if (e.touches.length === 0) pinch = null;
      }
      window.addEventListener('touchend', pinchEnd, true);
      window.addEventListener('touchcancel', pinchEnd, true);
    }
    canvas.addEventListener('touchstart', function (e) {
      if (!e.isTrusted) return;
      stopFling();
      if (app === 'pdfcraft' && !window.federPan) { g = null; return; }
      if (e.touches.length !== 1) {
        // Zwei Finger: an das Programm (z. B. Zoomen). Ein noch zurückgehaltener Tipp verfällt.
        if (g && g.timer) clearTimeout(g.timer);
        g = null;
        return;
      }
      var t = e.touches[0];
      e.stopImmediatePropagation();
      e.preventDefault();
      g = { id: t.identifier, start: t, x: t.clientX, y: t.clientY, lx: t.clientX, ly: t.clientY, mode: 'wait',
        moves: [{ x: t.clientX, y: t.clientY, t: performance.now() }] };
      g.timer = setTimeout(function () {
        // Gedrückt gehalten: jetzt bekommt das Programm den Finger (Markieren, Ziehen).
        if (g && g.mode === 'wait') {
          g.mode = 'pass';
          var st = g.start;
          if (app === 'wordcraft') {
            // Text: gedrückt halten markiert das Wort (wie ein Doppeltipp); weiterziehen markiert mehr.
            fire('touchstart', st, true);
            fire('touchend', st, false);
          }
          fire('touchstart', st, true);
          if (navigator.vibrate) try { navigator.vibrate(15); } catch (err) {}
        }
      }, HOLD);
    }, true);
    window.addEventListener('touchmove', function (e) {
      if (!e.isTrusted || !g || g.mode === 'pass') return;
      var t = null;
      for (var i = 0; i < e.changedTouches.length; i++) if (e.changedTouches[i].identifier === g.id) t = e.changedTouches[i];
      if (!t) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      if (g.mode === 'wait') {
        if (Math.abs(t.clientX - g.x) < SLOP && Math.abs(t.clientY - g.y) < SLOP) return;
        clearTimeout(g.timer);
        g.mode = 'scroll';
        hover(g.x, g.y);
      }
      wheel(g.x, g.y, t.clientX - g.lx, t.clientY - g.ly);
      g.lx = t.clientX; g.ly = t.clientY;
      g.moves.push({ x: t.clientX, y: t.clientY, t: performance.now() });
      if (g.moves.length > 6) g.moves.shift();
    }, true);
    function end(e) {
      if (!e.isTrusted || !g || g.mode === 'pass') { if (e.isTrusted && g && g.mode === 'pass' && e.touches.length === 0) pass(); return; }
      var t = null;
      for (var i = 0; i < e.changedTouches.length; i++) if (e.changedTouches[i].identifier === g.id) t = e.changedTouches[i];
      if (!t) return;
      clearTimeout(g.timer);
      e.stopImmediatePropagation();
      e.preventDefault();
      var done = g;
      g = null;
      if (done.mode === 'wait') {
        if (e.type === 'touchcancel') return;
        // Kurzer Tipp: dem Programm als Antippen an der Stelle, wo der Finger aufkam.
        fire('touchstart', done.start, true);
        fire('touchend', done.start, false);
        return;
      }
      // Nach dem Wischen läuft das Dokument noch etwas weiter.
      var a = done.moves[0], b = done.moves[done.moves.length - 1], dt = Math.max(16, b.t - a.t);
      var vx = (b.x - a.x) / dt * 16, vy = (b.y - a.y) / dt * 16;
      if (performance.now() - b.t > 80) return;
      function step() {
        vx *= 0.94; vy *= 0.94;
        if (Math.abs(vx) < 0.4 && Math.abs(vy) < 0.4) { fling = 0; return; }
        wheel(done.x, done.y, vx, vy);
        fling = requestAnimationFrame(step);
      }
      fling = requestAnimationFrame(step);
    }
    window.addEventListener('touchend', end, true);
    window.addEventListener('touchcancel', end, true);
  }

  // AutoSpeichern für Tabelle, Folie und Leser: wenn das Dokument eine Datei auf dem Handy hat und
  // seit 2,5 Sekunden nichts getippt wurde, „Strg+S“ drücken. Feder Text speichert selbst (?autosave).
  // Sofort speichern (Zurück-Knopf, App verlassen): nicht auf die Pause des AutoSpeicherns warten.
  window.federSaveNow = function () {
    var typing = !!(window.federSchreibenPending && window.federSchreibenPending());
    if ((!dirty && !typing) || !A.hasFile()) return false;
    if (app === 'wordcraft') {
      var w = window.federSchreibenFlush ? window.federSchreibenFlush() : Promise.resolve();
      w.then(function () { return window.wordcraft && window.wordcraft.execute('file.save', {}); })
        .catch(function (e) { console.log('federSaveNow', e); });
    } else {
      var init = { key: 's', code: 'KeyS', keyCode: 83, which: 83, ctrlKey: true, bubbles: true, cancelable: true };
      var t = document.activeElement || document.body;
      t.dispatchEvent(new KeyboardEvent('keydown', init));
      t.dispatchEvent(new KeyboardEvent('keyup', init));
    }
    return true;
  };
  if (app === 'wordcraft') return;
  var lastInput = 0, lastSave = 0, pressing = false;
  function touched() { if (!pressing) lastInput = Date.now(); }
  ['keydown', 'touchstart', 'pointerdown', 'input', 'compositionupdate'].forEach(function (t) {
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
