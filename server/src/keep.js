// The keep banner's countdown (html::KEEP_SCRIPT, served as /keep.js).
// The banner's own paragraph ends "N s left"; it counts down quietly, in an
// <aside> with no live region, so a screen reader is not told the number
// every second. Once, at the seconds `#keep-warning` names (data-at), that
// polite live region says what is about to happen (UI-30, WCAG 2.2.1). At
// zero the page reloads at its title (#main) to show the undo.
// The aside says the window's whole length (data-of): each second the
// script sets --keep-left (what is left of it, 0 to 1) through the CSSOM,
// which the content security policy allows, and the stylesheet draws a bar
// that empties (UX-39). Without the script the banner reads whole, no bar.
document.addEventListener('DOMContentLoaded', function () {
  var p = [].slice.call(document.querySelectorAll('aside.banners p')).filter(function (e) { return /\? \d+ s left$/.test(e.textContent); })[0];
  if (!p) { return; }
  var n = parseInt(p.textContent.match(/(\d+) s left$/)[1], 10);
  var w = document.getElementById('keep-warning'), said = false;
  var aside = p.closest('aside'), of = aside && +aside.dataset.of;
  var show = function () {
    if (!of) { return; }
    aside.style.setProperty('--keep-left', Math.min(1, n / of));
    if (w && n <= +w.dataset.at) { aside.dataset.late = ''; }
  };
  // The bar appears at what is left, then moves: it starts running a frame later.
  show();
  if (of) { requestAnimationFrame(function () { requestAnimationFrame(function () { aside.dataset.running = ''; }); }); }
  setInterval(function () {
    n = Math.max(0, n - 1);
    p.textContent = p.textContent.replace(/\d+ s left$/, n + ' s left');
    show();
    if (w && !said && n <= +w.dataset.at) { said = true; w.textContent = w.dataset.say; }
    if (n === 0) { setTimeout(function () { history.replaceState(null, '', '#main'); location.reload(); }, 1500); }
  }, 1000);
});
