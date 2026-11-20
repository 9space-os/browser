// Servo study S6 P3b: stages of a requestAnimationFrame workload; each stage runs STAGE_MS,
// its frame times (rAF timestamps) give fps, p50, p95, max; console lines "p3b: ...",
// "p3b: done" at the end (servoshot SERVOSHOT_DONE). Query: ?n=100,1000&ms=5000
const P3B = (() => {
  const q = new URLSearchParams(location.search);
  const ms = +(q.get('ms') || 5000);
  return {
    stages(def) { return (q.get('n') || def).split(',').map(Number); },
    run(name, stages, setup, frame) {
      let si = 0, times = [], last = 0, t0 = 0, state = null;
      const out = document.getElementById('out');
      function report() {
        const d = times.slice(1).sort((a, b) => a - b);
        const q = p => d[Math.min(d.length - 1, Math.floor(p * (d.length - 1)))] || 0;
        const total = times.slice(1).reduce((a, b) => a + b, 0);
        const fps = d.length ? 1000 * d.length / total : 0;
        const line = `p3b: ${name} n=${stages[si]} frames ${d.length} fps ${fps.toFixed(1)} p50 ${q(0.5).toFixed(1)} p95 ${q(0.95).toFixed(1)} max ${q(1).toFixed(1)} ms`;
        console.log(line);
        if (out) out.textContent += line + '\n';
      }
      function tick(ts) {
        if (last) times.push(ts - last);
        last = ts;
        if (ts - t0 >= ms) {
          report();
          si++;
          if (si >= stages.length) { console.log('p3b: done'); return; }
          start(); // the next stage's own chain; this one ends here
          return;
        }
        frame(state, ts);
        requestAnimationFrame(tick);
      }
      function start() {
        times = []; last = 0;
        state = setup(stages[si]);
        requestAnimationFrame(ts => { t0 = ts; tick(ts); });
      }
      start();
    },
  };
})();
