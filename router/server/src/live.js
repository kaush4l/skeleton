// The live page's updates (live.rs, served as /live.js).
// Every few seconds (the page's data-every) it asks /api/live and writes
// each value into the place marked data-live="<part>.<name>", and each
// card's state, line and level into the card marked data-tile="<tile>", by
// textContent and data attributes only: nothing from the answer is ever
// read as HTML. A card the page did not draw is not added, so nothing
// moves. The device rows are made again from the list. While the tab is hidden it
// asks nothing; shown again, it asks at once. Without this script the page
// is the snapshot the server drew, and says so.
document.addEventListener('DOMContentLoaded', function () {
  var main = document.querySelector('main.live');
  if (!main || !window.fetch) { return; }
  var every = Math.max(1, +main.dataset.every || 2) * 1000;
  var note = document.getElementById('live-note');
  // The visible note is rewritten at every update, so it is not a live
  // region: a screen reader would read it every few seconds. This quiet
  // one is spoken only when the page's state changes (updating, could not
  // update, log in again), never for the same state twice.
  var announcer = document.getElementById('live-state');
  var spoken = '';
  var announce = function (state, words) {
    if (!announcer || state === spoken) { return; }
    spoken = state;
    announcer.textContent = words;
  };
  var rows = document.getElementById('live-rows');
  // The verdict line is the page's one polite live region: it is rewritten
  // only when its words change, so a screen reader hears a change, not a tick.
  var verdict = document.getElementById('verdict-line');
  var incidents = document.getElementById('incidents');
  var words = { on: 'OK', warn: 'Needs a look', fault: 'Problem', off: 'Off or not known' };
  // A time the server wrote in UTC, shown in the reader's own time.
  var local = function (el) {
    var at = new Date(el.getAttribute('datetime').replace(' ', 'T').replace(/(Z)?$/, 'Z'));
    if (!isNaN(at)) { el.textContent = at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); }
  };
  [].forEach.call(main.querySelectorAll('time[data-local]'), local);
  var chip = function (tag, lit, text, href) {
    var c = document.createElement(tag);
    c.className = 'chip';
    c.dataset.lit = lit;
    c.title = words[lit] || '';
    c.textContent = text;
    if (href) { c.href = href; }
    return c;
  };
  var stamp = function (unix) {
    var t = document.createElement('time');
    t.setAttribute('datetime', new Date(unix * 1000).toISOString());
    t.textContent = new Date(unix * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    return t;
  };
  var incident = function (i) {
    var li = document.createElement('li');
    var going = i.ended == null;
    li.dataset.lit = going ? 'fault' : 'warn';
    li.appendChild(chip('span', li.dataset.lit, going ? 'Going on' : 'Over'));
    var text = document.createElement('span');
    text.append(i.kind + ' of ' + i.what + (going ? ' since ' : ' from '), stamp(i.started));
    if (!going) { text.append(' to ', stamp(i.ended)); }
    text.append(': ' + i.says);
    li.append(' ', text);
    return li;
  };
  // The server drew the parts as links when this login may open them.
  var linked = !!(verdict && verdict.querySelector('a'));
  var showVerdict = function (v, list) {
    if (verdict && v && verdict.dataset.line !== v.line) {
      verdict.dataset.line = v.line;
      verdict.closest('.verdict').dataset.lit = v.lit;
      verdict.replaceChildren.apply(verdict, v.parts.map(function (p) {
        return chip(linked ? 'a' : 'span', p.lit, p.words, linked ? p.href : null);
      }));
    }
    if (incidents && list) { incidents.replaceChildren.apply(incidents, list.slice(0, 5).map(incident)); }
  };
  var timer = null, busy = false;
  var dash = '–';

  var pick = function (live, path) {
    return path.split('.').reduce(function (at, key) { return at == null ? at : at[key]; }, live);
  };
  var say = function (words) { if (note) { note.textContent = words; } };
  var span = function (cls, text) {
    var s = document.createElement('span');
    s.className = cls;
    s.textContent = text;
    return s;
  };
  var row = function (d) {
    var li = document.createElement('li');
    var speed = d.down != null && d.up != null ? '↓ ' + d.down + ' ↑ ' + d.up
      : d.cable ? 'on a cable: its speed is on Usage' : 'speed from the next update';
    var rest = [];
    if (d.got != null && d.sent != null) { rest.push('got ' + d.got + ', sent ' + d.sent); }
    if (d.signal != null) { rest.push(d.signal); }
    if (d.joined != null) { rest.push('joined ' + d.joined); }
    if (d.address != null) { rest.push(d.address); }
    li.appendChild(span('live-name', d.name));
    li.appendChild(span('live-speed', speed));
    li.appendChild(span('live-meta', rest.join(' · ')));
    return li;
  };
  // An opened card's lines, as the server draws them (draw_details).
  var terms = function (more) {
    if (!more.length) { more = [['Nothing more', 'known yet']]; }
    var out = [];
    more.forEach(function (d) {
      var dt = document.createElement('dt'), dd = document.createElement('dd');
      dt.textContent = d[0];
      dd.textContent = d[1];
      out.push(dt, dd);
    });
    return out;
  };
  // Cards open in place, one at a time: a card's button opens or closes
  // it, Esc closes the open one and puts the focus back on its button.
  // The server draws each face as plain text (a button with no script
  // would do nothing); here it becomes the real button, its contents moved.
  var faces = [].map.call(main.querySelectorAll('.tile-face[data-controls]'), function (plain) {
    var face = document.createElement('button');
    face.type = 'button';
    face.className = 'tile-face';
    face.setAttribute('aria-controls', plain.dataset.controls);
    face.append.apply(face, [].slice.call(plain.childNodes));
    plain.replaceWith(face);
    return face;
  });
  var fold = function (face, open) {
    var tile = face.closest('.tile');
    var more = document.getElementById(face.getAttribute('aria-controls'));
    face.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (more) { more.hidden = !open; }
    if (open) { tile.dataset.open = ''; } else { delete tile.dataset.open; }
  };
  faces.forEach(function (face) {
    fold(face, false);
    face.addEventListener('click', function () {
      var open = face.getAttribute('aria-expanded') !== 'true';
      faces.forEach(function (other) { if (other !== face) { fold(other, false); } });
      fold(face, open);
    });
  });
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Escape') { return; }
    var face = main.querySelector('.tile-face[aria-expanded="true"]');
    if (face) { fold(face, false); face.focus(); }
  });

  var show = function (live) {
    [].forEach.call(main.querySelectorAll('[data-live]'), function (el) {
      var path = el.dataset.live;
      var value = path === 'more'
        ? (live.more > 0 ? live.more + ' more, quieter, on the Devices page.' : '')
        : pick(live, path);
      el.textContent = value == null ? dash : String(value);
    });
    (live.cards || []).forEach(function (c) {
      var card = main.querySelector('[data-tile="' + c.tile + '"]');
      if (!card) { return; }
      card.dataset.lit = c.lit;
      card.dataset.level = c.level == null ? '' : String(c.level);
      var line = card.querySelector('.tile-line');
      if (line) { line.textContent = c.line; }
      var state = card.querySelector('.tile-state');
      if (state) { state.textContent = ' (' + (words[c.lit] || '') + ')'; }
      var dl = card.querySelector('.tile-dl');
      if (dl && c.tile !== 'devices') { dl.replaceChildren.apply(dl, terms(c.more || [])); }
    });
    if (rows) {
      rows.replaceChildren.apply(rows, live.devices.map(row));
      var empty = document.getElementById('live-empty');
      if (empty) { empty.hidden = live.devices.length > 0; }
    }
    showVerdict(live.verdict, live.incidents);
    say('Live: read at ' + new Date().toLocaleTimeString() + ', again every ' + live.every + ' s.');
    spoken = 'on';
    main.dataset.on = '';
  };
  var tick = function () {
    if (busy || document.hidden) { return; }
    busy = true;
    fetch('/api/live', { cache: 'no-store', credentials: 'same-origin', headers: { accept: 'application/json' } })
      .then(function (answer) {
        if (answer.status === 401 || answer.status === 403 || answer.redirected) {
          stop();
          delete main.dataset.on;
          say('Not updating: log in again (reload the page).');
          announce('login', 'The dashboard stopped updating: log in again.');
          return null;
        }
        if (!answer.ok) { throw new Error(String(answer.status)); }
        return answer.json();
      })
      .then(function (live) { if (live) { show(live); } })
      .catch(function () { delete main.dataset.on; say('Could not update just now; trying again in ' + every / 1000 + ' s. The numbers below are the last ones read.'); announce('failed', 'The dashboard could not update; showing the last numbers read.'); })
      .then(function () { busy = false; });
  };
  var start = function () { if (!timer) { timer = setInterval(tick, every); } };
  var stop = function () { clearInterval(timer); timer = null; };
  document.addEventListener('visibilitychange', function () {
    if (document.hidden) { stop(); } else { tick(); start(); }
  });
  say('Live: updates every ' + every / 1000 + ' s.');
  start();
});
