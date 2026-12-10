// Feder Tabelle auf dem Handy: das Eingabefeld unten ist ein echtes Android-Feld (wie der
// Schreibmodus in Text). So bleibt die Tastatur beim Wechsel der Zelle offen, und Cursor, Markieren
// und Autokorrektur funktionieren wie in anderen Apps. Das Programm sagt mit feder:cell, wo das Feld
// hin soll und was in der aktiven Zelle steht; eingetragen wird mit window.gridcraft (cell.set).
(function () {
  var canvas = document.getElementById('gridcraft_canvas');
  if (!canvas) return;

  var css = document.createElement('style');
  css.textContent = [
    '#feder-cell{position:fixed;left:0;right:0;display:none;align-items:center;gap:8px;padding:0 10px;background:#fff;border-top:1px solid #d5dfdf;box-sizing:border-box;z-index:20;font-family:system-ui,sans-serif}',
    '#feder-cell .addr{flex:none;min-width:44px;height:34px;padding:0 12px;border-radius:17px;background:#1d7a5f;color:#fff;font-size:14px;font-weight:700;display:flex;align-items:center;justify-content:center;box-sizing:border-box}',
    '#feder-cell input{flex:1;min-width:0;height:44px;border:1px solid #d5dfdf;border-radius:22px;background:#f2f5f5;padding:0 16px;font:inherit;font-size:16px;color:#1c2a2c;outline:0;box-sizing:border-box}',
    '#feder-cell input:focus{border-color:#1d7a5f;background:#fff}',
    '#feder-cell button{flex:none;width:44px;height:44px;border:0;border-radius:22px;background:#1d7a5f;color:#fff;display:flex;align-items:center;justify-content:center;padding:0}',
    '#feder-cell button:active{background:#176350}',
  ].join('\n');
  document.head.appendChild(css);

  var bar = document.createElement('div');
  bar.id = 'feder-cell';
  var addr = document.createElement('span');
  addr.className = 'addr';
  var input = document.createElement('input');
  input.type = 'text';
  input.setAttribute('enterkeyhint', 'next');
  input.setAttribute('aria-label', 'Inhalt der Zelle');
  input.setAttribute('autocomplete', 'off');
  input.placeholder = 'Zahl, Text oder =Formel';
  var send = document.createElement('button');
  send.type = 'button';
  send.setAttribute('aria-label', 'Eintragen');
  send.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5"/><path d="M5 12l7-7 7 7"/></svg>';
  bar.appendChild(addr);
  bar.appendChild(input);
  bar.appendChild(send);
  document.body.appendChild(bar);

  var state = { addr: '', text: '' };
  var typed = false;           // seit dem letzten Stand des Programms selbst getippt
  var queue = Promise.resolve();
  function api() { return window.gridcraft; }
  function later(fn) { queue = queue.then(fn).catch(function (e) { console.log('feder-tabelle', e); }); return queue; }

  // Solange das Feld die Tastatur hat, darf das Programm die Leinwand nicht fokussieren (sonst geht
  // die Tastatur bei jedem Tipp auf eine Zelle zu und wieder auf).
  var canvasFocus = canvas.focus.bind(canvas);
  canvas.focus = function (o) { if (document.activeElement === input) return; return canvasFocus(o); };

  function commit(move) {
    var cell = state.addr, value = input.value;
    var changed = typed;
    typed = false;
    return later(function () {
      if (!api()) return;
      var p = changed ? api().execute('cell.set', { cell: cell, input: value }) : Promise.resolve();
      return move ? p.then(function () { return api().execute('selection.move', { dr: 1, dc: 0 }); }) : p;
    });
  }

  input.addEventListener('input', function () { typed = true; });
  input.addEventListener('keydown', function (e) {
    if (e.key === 'Enter') { e.preventDefault(); commit(true); }
  });
  input.addEventListener('beforeinput', function (e) {
    if (e.inputType === 'insertLineBreak' || e.inputType === 'insertParagraph') { e.preventDefault(); commit(true); }
  });
  // Den Pfeil antippen, ohne dass das Feld die Tastatur verliert.
  send.addEventListener('mousedown', function (e) { e.preventDefault(); });
  send.addEventListener('click', function () { commit(true); });

  window.addEventListener('feder:cell', function (e) {
    var s = {};
    try { s = JSON.parse(e.detail || '{}'); } catch (err) {}
    if (!s.show) {
      if (document.activeElement === input) input.blur();
      bar.style.display = 'none';
      return;
    }
    bar.style.top = (s.top || 0) + 'px';
    bar.style.height = (s.height || 64) + 'px';
    bar.style.display = 'flex';
    if (s.addr !== state.addr && typed) {
      // Eine andere Zelle angetippt, bevor eingetragen wurde: wie in Excel erst eintragen.
      var cell = state.addr, value = input.value;
      typed = false;
      later(function () { return api() && api().execute('cell.set', { cell: cell, input: value }); });
    }
    state = s;
    addr.textContent = s.addr || '';
    if (!typed) input.value = s.text || '';
  });
})();
