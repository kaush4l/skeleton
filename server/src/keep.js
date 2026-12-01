// The keep banner's countdown (html::KEEP_SCRIPT, served as /keep.js).
// The banner's own paragraph ends "N s left"; it counts down quietly, in an
// <aside> with no live region, so a screen reader is not told the number
// every second. Once, at the seconds `#keep-warning` names (data-at), that
// polite live region says what is about to happen (UI-30, WCAG 2.2.1). At
// zero the page reloads at its title (#main) to show the undo.
document.addEventListener('DOMContentLoaded', function () {
  var p = [].slice.call(document.querySelectorAll('aside.banners p')).filter(function (e) { return /\? \d+ s left$/.test(e.textContent); })[0];
  if (!p) { return; }
  var n = parseInt(p.textContent.match(/(\d+) s left$/)[1], 10);
  var w = document.getElementById('keep-warning'), said = false;
  setInterval(function () {
    n = Math.max(0, n - 1);
    p.textContent = p.textContent.replace(/\d+ s left$/, n + ' s left');
    if (w && !said && n <= +w.dataset.at) { said = true; w.textContent = w.dataset.say; }
    if (n === 0) { setTimeout(function () { history.replaceState(null, '', '#main'); location.reload(); }, 1500); }
  }, 1000);
});
