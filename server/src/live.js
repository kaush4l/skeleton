// The live page's updates (live.rs, served as /live.js).
// Every few seconds (the page's data-every) it asks /api/live and writes
// each value into the place marked data-live="<part>.<name>", by
// textContent only: nothing from the answer is ever read as HTML. The
// device rows are made again from the list. While the tab is hidden it
// asks nothing; shown again, it asks at once. Without this script the page
// is the snapshot the server drew, and says so.
document.addEventListener('DOMContentLoaded', function () {
  var main = document.querySelector('main.live');
  if (!main || !window.fetch) { return; }
  var every = Math.max(1, +main.dataset.every || 2) * 1000;
  var note = document.getElementById('live-note');
  var rows = document.getElementById('live-rows');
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
  var show = function (live) {
    [].forEach.call(main.querySelectorAll('[data-live]'), function (el) {
      var path = el.dataset.live;
      var value = path === 'more'
        ? (live.more > 0 ? live.more + ' more, quieter, on the Devices page.' : '')
        : pick(live, path);
      el.textContent = value == null ? dash : String(value);
    });
    var state = main.querySelector('[data-good]');
    if (state) {
      var good = pick(live, state.dataset.good);
      state.classList.toggle('good', good === true);
      state.classList.toggle('bad', good === false);
      state.classList.toggle('unknown', good == null);
    }
    var waiting = main.querySelector('.live-waiting');
    if (waiting) { waiting.classList.toggle('waits', live.waiting.count > 0); }
    var top = document.getElementById('live-top');
    if (top && live.shield && live.shield.top) {
      top.replaceChildren.apply(top, live.shield.top.map(function (t) {
        var li = document.createElement('li');
        li.appendChild(span('live-name', t[0]));
        li.appendChild(document.createTextNode(' '));
        li.appendChild(span('live-meta', t[1]));
        return li;
      }));
    }
    if (rows) {
      rows.replaceChildren.apply(rows, live.devices.map(row));
      var empty = document.getElementById('live-empty');
      if (empty) { empty.hidden = live.devices.length > 0; }
    }
    say('Live: read at ' + live.at + ', again every ' + live.every + ' s.');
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
          return null;
        }
        if (!answer.ok) { throw new Error(String(answer.status)); }
        return answer.json();
      })
      .then(function (live) { if (live) { show(live); } })
      .catch(function () { delete main.dataset.on; say('Could not update just now; trying again in ' + every / 1000 + ' s. The numbers below are the last ones read.'); })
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
