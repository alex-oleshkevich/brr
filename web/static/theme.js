// Runs before first paint so a dark theme never flashes light; a file, not inline, so a strict script-src allows it.
(function () {
  var pref = 'system';
  try {
    pref = localStorage.getItem('brr.theme') || 'system';
  } catch (e) {}
  var dark = pref === 'dark' || (pref === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
})();
