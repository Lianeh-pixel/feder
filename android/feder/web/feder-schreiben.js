// Feder Text auf dem Handy: Schreibmodus. Statt auf der gezeichneten Seite schreibt man in normalen
// Android-Eingabefeldern (ein Feld je Absatz), mit Tastatur, Autokorrektur, Markieren und Kopieren
// wie in jeder anderen App. Jede Änderung geht über window.wordcraft (Befehle des Programms) ins
// Dokument; „Lesen“ oben zeigt wieder die Seiten.
(function () {
  var canvas = document.getElementById('wordcraft_canvas');
  if (!canvas) return;

  var enc = new TextEncoder();
  function bytes(s) { return enc.encode(s).length; }
  function pos(i, off) { return { story: 'body', path: [i], off: off }; }

  var css = document.createElement('style');
  css.textContent = [
    '#feder-write{position:fixed;left:0;right:0;bottom:0;top:0;display:none;flex-direction:column;background:#fff;z-index:20;font-family:Carlito,Inter,system-ui,sans-serif;color:#1c2a2c}',
    '#feder-write .head{flex:none;height:56px;display:flex;align-items:center;background:linear-gradient(#1d8f94,#146f74);color:#fff;padding:0 2px}',
    '#feder-write .head button{flex:none;width:46px;height:46px;border:0;background:transparent;color:#fff;border-radius:23px;display:flex;align-items:center;justify-content:center;padding:0}',
    '#feder-write .head button:disabled{opacity:.4}',
    '#feder-write .head button:active{background:rgba(255,255,255,.18)}',
    '#feder-write .head .name{flex:1;min-width:0;width:auto;height:52px;border-radius:10px;display:block;text-align:left;padding:0 6px}',
    '#feder-write .name b{display:block;font-size:19px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}',
    '#feder-write .name span{display:block;font-size:13px;opacity:.85;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}',
    '#feder-write .list{flex:1;overflow-y:auto;padding:20px 20px 60px;-webkit-overflow-scrolling:touch}',
    '#feder-write .row{display:flex;align-items:flex-start}',
    '#feder-write .dot{flex:none;width:18px;color:#17797e;padding-top:5px}',
    '#feder-write textarea{display:block;flex:1;min-width:0;border:0;outline:0;resize:none;overflow:hidden;font:inherit;font-size:16px;line-height:1.5;color:#1c2a2c;background:transparent;padding:4px 8px;margin:0 -8px 6px;border-radius:8px;box-sizing:border-box}',
    '#feder-write textarea:focus{background:#f2f5f5}',
    '#feder-write .obj{border:1px dashed #b8c6c7;border-radius:8px;color:#5d6f71;font-size:13px;padding:10px 12px;margin:4px 0 10px;background:#f6f8f8}',
    '#feder-write .bar{flex:none;display:flex;justify-content:space-around;align-items:center;gap:2px;overflow-x:auto;height:56px;padding:0 4px;border-top:1px solid #d5dfdf;background:#eff3f3}',
    '#feder-write .chip{flex:none;height:44px;min-width:44px;padding:0 8px;border:0;border-radius:12px;background:transparent;color:#1c2a2c;font:inherit;font-size:18px;display:flex;align-items:center;justify-content:center}',
    '#feder-write .chip:active{background:#dfe7e7}',
    '#feder-write .chip.on{background:#17797e;color:#fff}',
  ].join('\n');
  document.head.appendChild(css);

  var root = document.createElement('div');
  root.id = 'feder-write';
  var list = document.createElement('div');
  list.className = 'list';
  var bar = document.createElement('div');
  bar.className = 'bar';
  var ICON = {
    back: '<path d="M15 5l-7 7 7 7"/>',
    read: '<path d="M3 5.5c3-1.2 6-1.2 9 1v13c-3-2.2-6-2.2-9-1z"/><path d="M21 5.5c-3-1.2-6-1.2-9 1v13c3-2.2 6-2.2 9-1z"/>',
    save: '<path d="M5 4h11l3 3v13H5z"/><path d="M8 4v5h7V4"/><path d="M8 20v-6h8v6"/>',
    undo: '<path d="M9 14L4 9l5-5"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/>',
    redo: '<path d="M15 14l5-5-5-5"/><path d="M20 9H10a6 6 0 0 0 0 12h3"/>',
  };
  function iconButton(name, label, fn) {
    var b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('aria-label', label);
    b.innerHTML = '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + ICON[name] + '</svg>';
    b.addEventListener('mousedown', function (e) { e.preventDefault(); });
    b.addEventListener('click', fn);
    return b;
  }
  var head = document.createElement('div');
  head.className = 'head';
  var nameBtn = document.createElement('button');
  nameBtn.type = 'button';
  nameBtn.className = 'name';
  nameBtn.innerHTML = '<b></b><span></span>';
  head.appendChild(iconButton('back', 'Zurück', function () { flushAll(); window.dispatchEvent(new Event('feder:back')); }));
  head.appendChild(nameBtn);
  head.appendChild(iconButton('read', 'Lesen', function () { flushAll(); later(function () { return api().request('ui.phoneWrite', { value: false }); }); }));
  head.appendChild(iconButton('save', 'Speichern', function () { flushAll(); window.dispatchEvent(new Event('feder:save')); later(function () { return run('file.save'); }); }));
  var undoBtn = iconButton('undo', 'Rückgängig', function () { flushAll(); later(function () { return run('edit.undo').then(function () { return refresh(); }); }); });
  var redoBtn = iconButton('redo', 'Wiederholen', function () { flushAll(); later(function () { return run('edit.redo').then(function () { return refresh(); }); }); });
  head.appendChild(undoBtn);
  head.appendChild(redoBtn);
  nameBtn.addEventListener('click', function () { flushAll(); later(function () { return api().request('ui.phoneFile', {}); }); });
  root.appendChild(head);
  root.appendChild(list);
  root.appendChild(bar);
  document.body.appendChild(root);

  var blocks = [];      // was das Programm zuletzt gemeldet hat (nur Absätze im Haupttext)
  var fields = [];      // Eingabefeld je Block (null bei Tabellen usw.)
  var active = -1;      // Absatz mit dem Cursor
  var shown = false, lastDoc = null;
  var queue = Promise.resolve();
  var timers = {};

  function api() { return window.wordcraft; }
  function run(cmd, params) { return api().execute(cmd, params || {}); }
  function later(fn) { queue = queue.then(fn).catch(function (e) { console.log('feder-schreiben', e); }); return queue; }

  // ---------- Anzeige ----------
  function look(b) {
    var st = b.style || 'Normal';
    var s = '';
    if (st === 'Title') s = "font-family:'Playfair Display',Georgia,serif;font-size:26px;line-height:1.25;font-weight:700;";
    else if (st === 'Heading1') s = 'font-size:21px;line-height:1.3;font-weight:700;color:#14666a;margin-top:8px;';
    else if (st === 'Heading2') s = 'font-size:18px;line-height:1.35;font-weight:700;color:#14666a;margin-top:6px;';
    else if (/^Heading/.test(st)) s = 'font-size:16px;font-weight:700;color:#14666a;';
    else if (st === 'Subtitle') s = 'font-size:17px;color:#5d6f71;';
    var runs = b.runs || [], len = b.len || 0;
    var all = function (k) { return len > 0 && runs.length === 1 && runs[0].start === 0 && runs[0].end >= len && runs[0].props && runs[0].props[k]; };
    if (all('bold')) s += 'font-weight:700;';
    if (all('italic')) s += 'font-style:italic;';
    return s;
  }

  function grow(t) { t.style.height = 'auto'; t.style.height = t.scrollHeight + 'px'; }

  function render(focusIndex, caretChar) {
    list.textContent = '';
    fields = [];
    blocks.forEach(function (b, i) {
      if (b.type !== 'paragraph') {
        var o = document.createElement('div');
        o.className = 'obj';
        o.textContent = (b.type === 'table' ? 'Tabelle' : 'Objekt') + ' – zum Bearbeiten oben auf „Lesen“ tippen';
        list.appendChild(o);
        fields.push(null);
        return;
      }
      var row = document.createElement('div');
      row.className = 'row';
      if (b.list) {
        var d = document.createElement('span');
        d.className = 'dot';
        d.textContent = '•';
        row.appendChild(d);
      }
      var t = document.createElement('textarea');
      t.rows = 1;
      t.value = b.text || '';
      t.setAttribute('aria-label', 'Absatz ' + (i + 1));
      t.style.cssText = look(b);
      t.addEventListener('input', function () { grow(t); typed(i); });
      t.addEventListener('focus', function () { active = i; chips(); });
      t.addEventListener('beforeinput', function (e) { beforeInput(i, t, e); });
      t.addEventListener('keydown', function (e) { keyDown(i, t, e); });
      row.appendChild(t);
      list.appendChild(row);
      fields.push(t);
    });
    fields.forEach(function (t) { if (t) grow(t); });
    if (focusIndex != null && fields[focusIndex]) {
      var t = fields[focusIndex];
      var c = caretChar == null ? t.value.length : Math.min(caretChar, t.value.length);
      t.focus({ preventScroll: false });
      t.setSelectionRange(c, c);
      active = focusIndex;
    }
    chips();
  }

  function refresh(focusIndex, caretChar) {
    return api().docInspect().then(function (d) {
      blocks = (d && d.blocks) || [];
      if (focusIndex === undefined && document.activeElement && fields.indexOf(document.activeElement) >= 0) {
        focusIndex = fields.indexOf(document.activeElement);
        caretChar = document.activeElement.selectionStart;
      }
      render(focusIndex, caretChar);
    });
  }

  // ---------- Tippen: nur den geänderten Teil ins Dokument ----------
  function typed(i) {
    clearTimeout(timers[i]);
    timers[i] = setTimeout(function () { later(function () { return sync(i); }); }, 300);
  }

  function flushAll() { Object.keys(timers).forEach(function (k) { flush(+k); }); }
  // Vor dem sofortigen Speichern (Zurück, App verlassen): offene Eingaben ins Dokument schreiben.
  window.federSchreibenFlush = function () { flushAll(); return queue; };
  window.federSchreibenPending = function () { return Object.keys(timers).length > 0; };

  function flush(i) {
    if (timers[i] != null) { clearTimeout(timers[i]); delete timers[i]; }
    return later(function () { return sync(i); });
  }

  function sync(i) {
    var b = blocks[i], t = fields[i];
    if (!b || !t) return;
    var now = t.value, was = b.text || '';
    if (now === was) return;
    var a = 0;
    while (a < now.length && a < was.length && now[a] === was[a]) a++;
    var z = 0;
    while (z < now.length - a && z < was.length - a && now[now.length - 1 - z] === was[was.length - 1 - z]) z++;
    var from = bytes(was.slice(0, a)), to = bytes(was.slice(0, was.length - z));
    var middle = now.slice(a, now.length - z);
    b.text = now;
    var p = run('select.range', { anchor: pos(i, from), focus: pos(i, to) });
    if (middle === '') return p.then(function () { return run('text.delete'); }).then(function () { b.len = bytes(now); });
    if (middle.indexOf('\n') >= 0) {
      // Eingefügter Text mit Zeilen: jede Zeile ein Absatz, dann alles neu einlesen.
      return p.then(function () { return run('text.insert', { text: middle, paragraphs: true }); }).then(function () { return refresh(); });
    }
    return p.then(function () { return run('text.insert', { text: middle }); }).then(function () { b.len = bytes(now); });
  }

  // ---------- Enter und Rücktaste zwischen Absätzen ----------
  var splitting = false;
  function split(i, t) {
    if (splitting) return;
    splitting = true;
    var c = t.selectionStart;
    flush(i);
    later(function () {
      return run('caret.set', { pos: pos(i, bytes(t.value.slice(0, c))) })
        .then(function () { return run('text.newParagraph'); })
        .then(function () { return refresh(i + 1, 0); });
    }).then(function () { splitting = false; });
  }

  function join(i) {
    var prev = fields[i - 1];
    if (!prev) return;
    var keep = prev.value.length;
    flush(i - 1);
    flush(i);
    later(function () {
      return run('caret.set', { pos: pos(i, 0) })
        .then(function () { return run('text.backspace'); })
        .then(function () { return refresh(i - 1, keep); });
    });
  }

  function beforeInput(i, t, e) {
    if (e.inputType === 'insertParagraph' || e.inputType === 'insertLineBreak') {
      e.preventDefault();
      split(i, t);
    } else if (e.inputType === 'deleteContentBackward' && t.selectionStart === 0 && t.selectionEnd === 0 && i > 0 && fields[i - 1]) {
      e.preventDefault();
      join(i);
    }
  }

  function keyDown(i, t, e) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      split(i, t);
    } else if (e.key === 'Backspace' && t.selectionStart === 0 && t.selectionEnd === 0 && i > 0 && fields[i - 1]) {
      e.preventDefault();
      join(i);
    }
  }

  // ---------- Leiste unten ----------
  var CHIPS = [
    { label: 'Überschrift', style: 'Heading1' },
    { label: 'Text', style: 'Normal' },
    { label: 'Liste', cmd: 'para.bullets' },
    { label: 'F', cmd: 'format.bold', css: 'font-weight:700;font-size:21px' },
    { label: 'K', cmd: 'format.italic', css: 'font-style:italic;font-size:21px' },
    { label: 'Mehr', more: true, icon: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 15l6-6 6 6"/></svg>' },
  ];
  var chipEls = CHIPS.map(function (c) {
    var b = document.createElement('button');
    b.type = 'button';
    b.className = 'chip';
    if (c.icon) { b.innerHTML = c.icon; b.setAttribute('aria-label', c.label); } else b.textContent = c.label;
    if (c.css) b.style.cssText = c.css;
    // Den Cursor im Eingabefeld behalten (die Tastatur bleibt offen).
    b.addEventListener('mousedown', function (e) { e.preventDefault(); });
    b.addEventListener('click', function () { chip(c); });
    bar.appendChild(b);
    return b;
  });

  function chips() {
    var b = blocks[active];
    CHIPS.forEach(function (c, k) {
      var on = false;
      if (b && c.style) on = (b.style || 'Normal') === c.style || (c.style === 'Normal' && !/^(Title|Heading)/.test(b.style || 'Normal') && !b.list);
      if (b && c.cmd === 'para.bullets') on = !!b.list;
      chipEls[k].classList.toggle('on', on);
    });
  }

  function chip(c) {
    if (c.more) {
      later(function () { return api().request('ui.phoneSheet', { value: true }); });
      return;
    }
    var i = active, t = fields[i];
    if (!t) return;
    var s = t.selectionStart, e = t.selectionEnd;
    flush(i);
    later(function () {
      var bs = bytes(t.value.slice(0, s)), be = bytes(t.value.slice(0, e));
      var sel;
      if (c.cmd === 'format.bold' || c.cmd === 'format.italic') {
        // Ohne Markierung gilt Fett/Kursiv für den ganzen Absatz.
        sel = s === e ? run('select.range', { anchor: pos(i, 0), focus: pos(i, bytes(t.value)) })
                      : run('select.range', { anchor: pos(i, bs), focus: pos(i, be) });
      } else {
        sel = run('caret.set', { pos: pos(i, bs) });
      }
      return sel
        .then(function () { return c.style ? run('para.style', { style: c.style }) : run(c.cmd); })
        .then(function () { return refresh(i, s); })
        .then(function () { var f = fields[i]; if (f && e !== s) f.setSelectionRange(s, e); });
    });
  }

  // Tipp unter den letzten Absatz: dort weiterschreiben.
  list.addEventListener('click', function (e) {
    if (e.target !== list) return;
    for (var k = fields.length - 1; k >= 0; k--) if (fields[k]) { fields[k].focus(); fields[k].setSelectionRange(fields[k].value.length, fields[k].value.length); break; }
  });

  // ---------- Ein- und Ausblenden (das Programm meldet es mit feder:write) ----------
  function whenReady(fn) {
    if (api()) fn(); else setTimeout(function () { whenReady(fn); }, 100);
  }

  window.addEventListener('feder:write', function (e) {
    var s = {};
    try { s = JSON.parse(e.detail || '{}'); } catch (err) {}
    nameBtn.firstChild.textContent = s.title || '';
    nameBtn.lastChild.textContent = s.saved || '';
    undoBtn.disabled = !s.undo;
    redoBtn.disabled = !s.redo;
    if (s.write) {
      var fresh = !shown || s.doc !== lastDoc;
      shown = true;
      lastDoc = s.doc;
      root.style.display = 'flex';
      if (fresh) whenReady(function () { later(function () { return refresh(null); }); });
    } else if (shown) {
      shown = false;
      var t = fields[active], c = t ? t.selectionStart : 0, txt = t ? t.value : '', i = active;
      if (document.activeElement && document.activeElement.tagName === 'TEXTAREA') document.activeElement.blur();
      root.style.display = 'none';
      if (i >= 0) flush(i);
      // Beim Lesen dort weitermachen, wo zuletzt geschrieben wurde.
      if (i >= 0 && t) later(function () { return run('caret.set', { pos: pos(i, bytes(txt.slice(0, c))) }); });
    }
  });

  window.addEventListener('feder:changed', function () {
    if (shown) whenReady(function () { later(function () { return refresh(); }); });
  });
})();
