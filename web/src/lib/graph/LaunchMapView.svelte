<script>
  /**
   * Alignment map of a fiber launch system (docs/model/fiber-launch.md): the fraction of the
   * focused beam coupled into the fiber over two stage axes, computed by the engine from the
   * last run (coupling of the focused Gaussian beam into the fiber's modes), with the stage's
   * current position marked. The spans follow the spot: ±3 w₀ across, ±4 z_R along, ±2 θ_div
   * in tilt.
   */
  import { LUT } from '../colormap.js';

  let { engine, fiber, params, report, runs = 0 } = $props();

  const PAIRS = [
    ['x', 'y', 'X – Y (across the beam)'],
    ['x', 'z', 'X – Z (focus)'],
    ['x', 'tilt_x', 'X – tilt X'],
  ];
  let pair = $state(1);
  let map = $state(null); // { a, b, spanA, spanB, n, data }
  let busy = $state(false);
  let error = $state('');
  let canvas = $state();

  const w0 = $derived(report?.sources?.[0]?.waist ?? 5e-6);
  const zr = $derived(report?.sources?.[0]?.rayleigh_range ?? 50e-6);
  const lam = $derived(report?.sources?.[0]?.wavelength ?? 1.55e-6);
  const span = (ax) => (ax === 'z' ? 4 * zr : ax.startsWith('tilt') ? (2 * lam) / (Math.PI * w0) : 3 * w0);
  const unit = (ax) => (ax.startsWith('tilt') ? ['mrad', 1e3] : ['µm', 1e6]);
  const valueOf = (ax) => params?.[ax] ?? 0;

  let tok = 0;
  let timer;
  async function compute() {
    const t = ++tok;
    const [a, b] = PAIRS[pair];
    const sa = span(a), sb = span(b);
    busy = true;
    error = '';
    try {
      const r = await engine.launchMap({ fiber, a, spanA: sa, b, spanB: sb, n: 15 });
      if (t !== tok || !r) return;
      map = { a, b, spanA: sa, spanB: sb, n: 15, data: r.map };
    } catch (e) {
      if (t === tok) error = String(e.message ?? e);
    } finally {
      if (t === tok) busy = false;
    }
  }
  // Recompute after a run (the map belongs to the run's launch) or a new axis pair.
  $effect(() => {
    runs;
    pair;
    fiber;
    clearTimeout(timer);
    timer = setTimeout(compute, 250);
    return () => clearTimeout(timer);
  });

  const W = 300, H = 240;
  $effect(() => {
    if (!canvas || !map) return;
    const g = canvas.getContext('2d');
    const { n, data } = map;
    // Bilinear upsampling of the n × n map, colour = coupled fraction (0 … max) on the LUT.
    const max = Math.max(1e-12, ...data);
    const img = g.createImageData(W, H);
    for (let py = 0; py < H; py++) {
      const fy = (py / (H - 1)) * (n - 1), j = Math.min(n - 2, Math.floor(fy)), v = fy - j;
      for (let px = 0; px < W; px++) {
        const fx = (px / (W - 1)) * (n - 1), i = Math.min(n - 2, Math.floor(fx)), u = fx - i;
        const val = (1 - v) * ((1 - u) * data[j * n + i] + u * data[j * n + i + 1]) + v * ((1 - u) * data[(j + 1) * n + i] + u * data[(j + 1) * n + i + 1]);
        const k = Math.max(0, Math.min(255, Math.round((255 * val) / max))) * 3, o = (py * W + px) * 4;
        img.data[o] = LUT[k]; img.data[o + 1] = LUT[k + 1]; img.data[o + 2] = LUT[k + 2]; img.data[o + 3] = 255;
      }
    }
    g.putImageData(img, 0, 0);
    // Contours at 90 %, 50 % and 10 % of the best.
    g.strokeStyle = 'rgba(255,255,255,0.55)';
    g.lineWidth = 1;
    for (const lev of [0.9, 0.5, 0.1]) {
      for (let j = 0; j < n - 1; j++) for (let i = 0; i < n - 1; i++) {
        const c = [data[j * n + i], data[j * n + i + 1], data[(j + 1) * n + i + 1], data[(j + 1) * n + i]].map((x) => x / max - lev);
        const pts = [];
        const P = [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]];
        for (let e = 0; e < 4; e++) {
          const a = c[e], b = c[(e + 1) % 4];
          if ((a > 0) !== (b > 0)) {
            const t = a / (a - b);
            pts.push([P[e][0] + t * (P[(e + 1) % 4][0] - P[e][0]), P[e][1] + t * (P[(e + 1) % 4][1] - P[e][1])]);
          }
        }
        if (pts.length >= 2) {
          const sx = (x) => (x / (n - 1)) * (W - 1), sy = (y) => (y / (n - 1)) * (H - 1);
          g.beginPath(); g.moveTo(sx(pts[0][0]), sy(pts[0][1])); g.lineTo(sx(pts[1][0]), sy(pts[1][1])); g.stroke();
        }
      }
    }
    // The stage's current position.
    const cx = ((valueOf(map.a) / map.spanA + 1) / 2) * (W - 1);
    const cy = ((1 - valueOf(map.b) / map.spanB) / 2) * (H - 1);
    g.strokeStyle = '#5ce1ff';
    g.lineWidth = 2;
    g.beginPath(); g.moveTo(cx - 8, cy); g.lineTo(cx + 8, cy); g.moveTo(cx, cy - 8); g.lineTo(cx, cy + 8); g.stroke();
  });

  const best = $derived.by(() => {
    if (!map) return null;
    let k = 0;
    map.data.forEach((v, i) => { if (v > map.data[k]) k = i; });
    const n = map.n, i = k % n, j = Math.floor(k / n);
    return { eta: map.data[k], a: map.spanA * (-1 + (2 * i) / (n - 1)), b: map.spanB * (1 - (2 * j) / (n - 1)) };
  });
  const f = (ax, v) => `${(v * unit(ax)[1]).toFixed(ax === 'z' ? 0 : 2)} ${unit(ax)[0]}`;
  const NAME = { x: 'X', y: 'Y', z: 'Z', tilt_x: 'tilt X', tilt_y: 'tilt Y' };
</script>

<div class="lmap">
  <h2>Alignment map</h2>
  <label class="row">Axes
    <select class="mapaxes" bind:value={pair}>
      {#each PAIRS as p, i}<option value={i}>{p[2]}</option>{/each}
    </select>
  </label>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="plot">
    <span class="ylab">{map ? `${NAME[map.b]} ±${f(map.b, map.spanB)}` : ''}</span>
    <canvas bind:this={canvas} width={W} height={H} class="map" aria-label="Coupled fraction over two stage axes; the cross marks the current stage position. The text below gives the values."></canvas>
    <span class="xlab">{map ? `${NAME[map.a]} ±${f(map.a, map.spanA)}` : ''}</span>
  </div>
  <p class="hint">{busy ? 'Computing…' : ''}
    {#if best}Best on the map: {(100 * best.eta).toFixed(1)} % coupled at {NAME[map.a]} {f(map.a, best.a)}, {NAME[map.b]} {f(map.b, best.b)}. Contours: 90, 50 and 10 % of the best; cross: the stage now.{/if}
  </p>
  <p class="hint">Fraction of the focused beam coupled into the fiber's guided modes (overlap integral; without the lens loss and clipping).</p>
</div>

<style>
  .lmap h2 { font-size: 1rem; margin: 0 0 0.4rem; }
  .row { display: grid; grid-template-columns: 9.5rem 1fr; gap: 0.4rem; align-items: center; font-size: 0.85rem; margin: 0.3rem 0; }
  .row select { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; }
  .plot { display: grid; grid-template-columns: auto 1fr; grid-template-rows: 1fr auto; gap: 0.2rem; align-items: center; }
  .ylab { writing-mode: vertical-rl; transform: rotate(180deg); font-size: 0.72rem; color: #8a93a8; }
  .xlab { grid-column: 2; text-align: center; font-size: 0.72rem; color: #8a93a8; }
  canvas.map { width: 100%; max-width: 300px; image-rendering: auto; border: 1px solid #262c3d; border-radius: 4px; }
  .hint { font-size: 0.78rem; color: #aab3c5; margin: 0.3rem 0; }
  .err { color: #ffb4ab; font-size: 0.8rem; }
</style>
