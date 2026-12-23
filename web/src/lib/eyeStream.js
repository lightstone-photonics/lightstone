// Rolling eye acquisition (a live eye with short persistence): the last `persist` symbols of
// an eye_diagram node's waveform, sliding through the pattern; used by the 3D bench's scope
// screens. The editor's scope (ScopeEye.svelte) does the same with its zoomed view.

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Start streaming the eye of node `node` from the editor's last run.
 * - `engine.eyeWindow` gives the counts of a chunk of symbols (row-major, row 0 = top).
 * - `view`: { t0, t1, vLo, vHi }, `width` × `height` pixels, `total` symbols in the pattern.
 * - `onframe(counts, { held, at })` gets the accumulated counts of the last `persist` symbols.
 * Returns { stop() }.
 */
export function eyeStream({ engine, node, width, height, view, total, persist = 200, frameMs = 50, onframe }) {
  let alive = true;
  (async () => {
    const n = Math.max(1, Math.min(persist, total));
    // About 25 steps per persistence time at `frameMs`; on a slow machine a step covers the
    // time a frame really took, so the eye moves at the same pace (at most half the window).
    const base = Math.max(2, Math.round(n / 25));
    let step = base;
    let last = performance.now();
    const acc = new Uint32Array(width * height);
    const ring = [];
    let held = 0;
    let pos = Math.floor(Math.random() * Math.max(1, total));
    let misses = 0;
    while (alive) {
      const t0 = performance.now();
      let m = null;
      try {
        m = await engine.eyeWindow({ node, width, height, t0: view.t0, t1: view.t1, vLo: view.vLo, vHi: view.vHi, first: pos, count: step });
      } catch {
        return; // the node has no eye (any more)
      }
      if (!alive) return;
      if (!m) {
        // Superseded by another eye request (the editor's scope): try again a little later.
        if (++misses > 50) return;
        await sleep(frameMs);
        continue;
      }
      misses = 0;
      for (let i = 0; i < acc.length; i++) acc[i] += m.counts[i];
      ring.push({ counts: m.counts, count: step });
      held += step;
      while (held - ring[0].count >= n) {
        const old = ring.shift();
        for (let i = 0; i < acc.length; i++) acc[i] -= old.counts[i];
        held -= old.count;
      }
      pos = (pos + step) % total;
      onframe(acc, { held, at: pos });
      await sleep(Math.max(0, frameMs - (performance.now() - t0)));
      const now = performance.now();
      step = Math.max(2, Math.min(Math.ceil(n / 2), Math.round((base * (now - last)) / frameMs)));
      last = now;
    }
  })();
  return { stop: () => (alive = false) };
}
