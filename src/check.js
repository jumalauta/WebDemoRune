// Injected by --check (desktop) and the check extra (Android) before the demo's own scripts:
// posts the page's state to the player every half second as `status:<json>`.
(() => {
  const errors = [];
  const add = (m) => { if (errors.length < 20) errors.push(String(m).slice(0, 300)); };
  window.addEventListener('error', (e) => {
    const t = e.target;
    if (t && t !== window && (t.src || t.href)) add('failed to load ' + (t.src || t.href));
    else add(e.message || e);
  }, true);
  window.addEventListener('unhandledrejection', (e) => add('unhandled rejection: ' + (e.reason && e.reason.stack || e.reason)));
  const origError = console.error.bind(console);
  console.error = (...a) => { add(a.map(String).join(' ')); origError(...a); };
  let frames = 0;
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => raf((t) => { frames++; cb(t); });
  setInterval(() => {
    // The renderer's canvas is the one that already holds a WebGL context; others (stats
    // panels, loading bars) hold 2D ones, for which these calls return null.
    let canvas = null, webgl = false;
    for (const c of document.querySelectorAll('canvas')) {
      let gl = null;
      try { gl = c.getContext('webgl2') || c.getContext('webgl'); } catch (_) {}
      if (gl) { canvas = c; webgl = true; break; }
      if (!canvas) canvas = c;
    }
    window.ipc.postMessage('status:' + JSON.stringify({
      ready: document.readyState, title: document.title, frames,
      resources: performance.getEntriesByType('resource').length,
      canvas: canvas ? [canvas.width, canvas.height] : null, webgl, errors,
    }));
  }, 500);
})();
