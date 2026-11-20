// Servo study S6 P3b: frame times of a page that animates by requestAnimationFrame, without
// changing the page: rAF is wrapped, the frames' timestamps after WARMUP s for MEASURE s give
// "game: NAME frames F fps X p50 p95 max ms" and "game: done" (servoshot SERVOSHOT_DONE).
// ?measure=S (default 20), ?warmup=S (default 10: models load), ?autoplay: a click every 250 ms
// (three.js games_fps: throw spheres).
(() => {
  const q = new URLSearchParams(location.search);
  const name = q.get('name') || location.pathname.split('/').pop().replace(/\.html$/, '');
  const warmup = +(q.get('warmup') || 10) * 1000, measure = +(q.get('measure') || 20) * 1000;
  const orig = window.requestAnimationFrame.bind(window);
  let t0 = null, last = null, times = [], done = false;
  // when the page's first animation frame comes (three.js examples start their loop once the
  // model is loaded), and whether WebAssembly exists (DRACOLoader falls back to asm.js-style JS)
  console.log(`game: ${name} WebAssembly ${typeof WebAssembly}`);
  addEventListener('error', e => console.log(`game: ${name} error ${e.message}`));
  addEventListener('unhandledrejection', e => console.log(`game: ${name} rejection ${e.reason}`));
  function note(ts) {
    if (done) return;
    if (t0 === null) { t0 = ts; console.log(`game: ${name} first frame at ${performance.now().toFixed(0)} ms`); }
    if (ts - t0 < warmup) { last = ts; return; }
    if (last !== null) times.push(ts - last);
    last = ts;
    if (ts - t0 >= warmup + measure) {
      done = true;
      const d = times.slice().sort((a, b) => a - b), p = x => d[Math.floor(x * (d.length - 1))] || 0;
      const tot = times.reduce((a, b) => a + b, 0);
      console.log(`game: ${name} frames ${d.length} fps ${(1000 * d.length / tot).toFixed(1)} p50 ${p(0.5).toFixed(1)} p95 ${p(0.95).toFixed(1)} max ${p(1).toFixed(1)} ms`);
      console.log('game: done');
    }
  }
  let seen = -1;
  window.requestAnimationFrame = cb => orig(ts => { if (ts !== seen) { seen = ts; note(ts); } cb(ts); });
  // three.js' renderer.setAnimationLoop uses rAF through the window too
  if (q.has('autoplay')) {
    // Servo has no Pointer Lock: games_fps' mousedown calls requestPointerLock first and would
    // throw before throwing its sphere (logged once)
    if (!Element.prototype.requestPointerLock) {
      console.log('game: requestPointerLock missing, stubbed');
      Element.prototype.requestPointerLock = function () {};
    }
    const key = (type, code) => document.dispatchEvent(new KeyboardEvent(type, { code, key: code, bubbles: true }));
    addEventListener('load', () => {
      setTimeout(() => {
        // throw a sphere every 250 ms (physics, collisions, more to draw); no walking: without
        // Pointer Lock the view cannot turn and a walk leaves the world
        setInterval(() => {
          const c = document.getElementById('container') || document.body;
          c.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
          document.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
        }, 250);
      }, 1000);
    });
  }
  setTimeout(() => { if (!done) { console.log(`game: ${name} no frames measured (${times.length} frames)`); console.log('game: done'); } }, q.has("limit") ? +q.get("limit") * 1000 : warmup + measure + 30000);
})();
