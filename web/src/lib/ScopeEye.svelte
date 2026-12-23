<script>
  // Eye diagram as a sampling-scope screen: graticule, scale readouts, colour grade or grey
  // persistence, hover readout, X/Y markers, zoom and pan (recomputed by the engine at full
  // resolution), Run / Stop / Single / Clear acquisition from the simulated waveform, a
  // results table and a fullscreen mode. View math: scope.js.
  import { untrack } from 'svelte';
  import { EYE_GRAY, EYE_LUT, eyeIndex } from './colormap.js';
  import { DIV_X, DIV_Y, atFrac, boxView, chunkSize, clampView, fracOf, fullView, hitAt, isFull, panBy, scales, siu, srcRect, zoomAt } from './scope.js';

  /**
   * @type {{ engine: any, nodeId: string, report: any, counts: Uint32Array,
   *          tdecqs?: { id: string, db: number | null }[] }}
   * `report`: the eye_diagram node's report summary (no counts); `counts`: its eye from the run.
   */
  let { engine, nodeId, report, counts, tdecqs = [], full = $bindable(false) } = $props(); // full: fullscreen scope
  let view = $state(fullView(report));
  let shown = $state.raw(null); // { counts, w, h, view, traces }
  let mode = $state('color'); // 'color' | 'gray'
  let annotate = $state(true);
  let markers = $state(false);
  let mk = $state({ x1: -0.25, x2: 0.25, y1: 0, y2: 0 });
  let hover = $state(null); // { t, v, hits }
  let acq = $state('stopped'); // 'stopped' | 'run' | 'single'
  // Persistence in Run: the last `persist` symbols stay on screen while the acquisition slides
  // through the pattern (a live, wobbling eye like a sampling scope with short persistence);
  // 0 = infinite (the whole pattern fills the screen, then restarts).
  let persist = $state(200);
  let error = $state('');
  let canvas = $state();
  let wrap = $state();
  let closeBtn = $state();
  let cssW = $state(600); // displayed width of the canvas [CSS px]
  let opener = null;

  const PAD = { left: 70, right: 14, top: 12, bottom: 30 };
  // Resolution of the scope image: 600 × 400, doubled in fullscreen. The run's eye is used
  // directly when it has this size (the node default); otherwise the engine draws it.
  const W = $derived(full ? 1200 : 600);
  const H = $derived(full ? 800 : 400);
  const total = $derived(report.traces ?? report.symbols ?? 0);
  const sc = $derived(scales(view, report.baud));
  const psUI = $derived(report.baud ? 1e12 / report.baud : null);
  const ps = (ui) => (psUI ? `${(ui * psUI).toFixed(2)} ps` : '');

  function defaultMarkers() {
    const l = report.levels ?? [];
    const y1 = l.length >= 3 ? l[1] : report.v_min + 0.4 * (report.v_max - report.v_min);
    const y2 = l.length >= 3 ? l[2] : report.v_min + 0.6 * (report.v_max - report.v_min);
    mk = { x1: -0.25, x2: 0.25, y1, y2 };
  }

  // ---- data: the run's eye, zoomed windows, acquisition -----------------------------------
  let fetchTok = 0;
  let acqTok = 0;
  let fetchTimer = null;

  const runImage = () => ({ counts, w: report.width, h: report.height, view: fullView(report), traces: total });

  // A new run (graph changed): show it. A zoom is kept (clamped to the new range); the
  // whole eye stays the whole eye. A running acquisition starts again.
  let prevReport = null;
  $effect(() => {
    counts; report;
    untrack(() => {
      const wasFull = !prevReport || isFull(view, prevReport);
      if (!prevReport) defaultMarkers();
      prevReport = report;
      view = wasFull ? fullView(report) : clampView(view, report);
      // The run's eye at once (scaled if needed), then the sharp image from the engine.
      if (counts?.length) shown = runImage();
      if (acq !== 'stopped') acquire(acq === 'single');
      else refresh(0);
    });
  });

  /** Show the current view: the run's eye if nothing is zoomed, else ask the engine. */
  function refresh(delay = 120) {
    clearTimeout(fetchTimer);
    if (isFull(view, report) && W === report.width && H === report.height) {
      fetchTok++;
      shown = runImage();
      return;
    }
    fetchTimer = setTimeout(fetchView, delay);
  }

  async function fetchView() {
    const tok = ++fetchTok;
    const v = { ...view };
    const [w, h] = [W, H];
    try {
      const m = await engine.eyeWindow({ node: nodeId, width: w, height: h, t0: v.t0, t1: v.t1, vLo: v.vLo, vHi: v.vHi, first: 0, count: total });
      if (!m || tok !== fetchTok) return;
      shown = { counts: m.counts, w, h, view: v, traces: total };
      error = '';
    } catch (e) {
      if (tok === fetchTok) error = String(e.message ?? e);
    }
  }

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  // Acquisition pace: pause after each of the ~48 steps, and between patterns in Run.
  const ACQ_STEP_MS = 40;
  const ACQ_PAUSE_MS = 700;

  // Rolling persistence: about 25 frames per persistence time, a frame every ~33 ms.
  const ROLL_FRAME_MS = 33;

  /** Run with finite persistence: add `step` symbols per frame, drop the oldest beyond `persist`. */
  async function roll(tok) {
    const v = { ...view };
    const [w, h] = [W, H];
    const n = Math.min(persist, total);
    const step = Math.max(2, Math.round(n / 25));
    const acc = new Uint32Array(w * h);
    const ring = []; // [{ counts, count }] oldest first
    let held = 0;
    let pos = Math.floor(Math.random() * Math.max(1, total)); // a scope starts anywhere
    shown = { counts: acc, w, h, view: v, traces: 0, rolling: true };
    while (tok === acqTok) {
      const t0 = performance.now();
      let m;
      try {
        m = await engine.eyeWindow({ node: nodeId, width: w, height: h, t0: v.t0, t1: v.t1, vLo: v.vLo, vHi: v.vHi, first: pos, count: step });
      } catch (e) {
        error = String(e.message ?? e);
        if (tok === acqTok) acq = 'stopped';
        return;
      }
      if (tok !== acqTok) return;
      if (!m) continue;
      for (let i = 0; i < acc.length; i++) acc[i] += m.counts[i];
      ring.push({ counts: m.counts, count: step });
      held += step;
      while (held - ring[0].count >= n) {
        const old = ring.shift();
        for (let i = 0; i < acc.length; i++) acc[i] -= old.counts[i];
        held -= old.count;
      }
      pos = (pos + step) % total;
      shown = { counts: acc, w, h, view: v, traces: held, rolling: true, at: pos };
      await sleep(Math.max(0, ROLL_FRAME_MS - (performance.now() - t0)));
    }
  }

  /** Acquire the pattern chunk by chunk, like a scope filling its persistence display. */
  async function acquire(single) {
    const tok = ++acqTok;
    fetchTok++;
    clearTimeout(fetchTimer);
    acq = single ? 'single' : 'run';
    if (!single && persist > 0 && persist < total) {
      await roll(tok);
      if (tok === acqTok) acq = 'stopped';
      return;
    }
    do {
      const v = { ...view };
      const [w, h] = [W, H];
      const acc = new Uint32Array(w * h);
      let done = 0;
      shown = { counts: acc, w, h, view: v, traces: 0 };
      const step = chunkSize(total);
      while (done < total) {
        let m;
        try {
          m = await engine.eyeWindow({ node: nodeId, width: w, height: h, t0: v.t0, t1: v.t1, vLo: v.vLo, vHi: v.vHi, first: done, count: Math.min(step, total - done) });
        } catch (e) {
          error = String(e.message ?? e);
          if (tok === acqTok) acq = 'stopped';
          return;
        }
        if (tok !== acqTok) return;
        if (!m) continue;
        for (let i = 0; i < acc.length; i++) acc[i] += m.counts[i];
        done += Math.min(step, total - done);
        shown = { counts: acc, w, h, view: v, traces: done };
        await sleep(ACQ_STEP_MS);
        if (tok !== acqTok) return;
      }
      if (single) break;
      await sleep(ACQ_PAUSE_MS);
    } while (tok === acqTok);
    if (tok === acqTok) acq = 'stopped';
  }

  function stop() {
    acqTok++;
    acq = 'stopped';
  }
  function runStop() {
    if (acq === 'run') stop();
    else acquire(false);
  }
  function clear() {
    stop();
    fetchTok++;
    shown = { counts: new Uint32Array(W * H), w: W, h: H, view: { ...view }, traces: 0 };
  }

  /** A new view: re-acquire if running, else show it. */
  function setView(v) {
    view = v;
    if (acq !== 'stopped') acquire(acq === 'single');
    else refresh();
  }
  const autoScale = () => setView(fullView(report));

  // ---- drawing --------------------------------------------------------------------------
  let layer = null; // offscreen canvas with the image of `shown`
  let layerOf = null;
  let layerMode = null;

  function buildLayer() {
    const s = shown;
    if (layerOf === s && layerMode === mode && layer) return;
    layer ??= document.createElement('canvas');
    layer.width = s.w;
    layer.height = s.h;
    const ctx = layer.getContext('2d');
    const img = ctx.createImageData(s.w, s.h);
    let maxc = 0;
    for (let i = 0; i < s.counts.length; i++) if (s.counts[i] > maxc) maxc = s.counts[i];
    const lut = mode === 'gray' ? EYE_GRAY : EYE_LUT;
    for (let i = 0; i < s.counts.length; i++) {
      const c = s.counts[i];
      if (!c) continue;
      const t = eyeIndex(c, maxc);
      const o = i * 4;
      img.data[o] = lut[t * 3];
      img.data[o + 1] = lut[t * 3 + 1];
      img.data[o + 2] = lut[t * 3 + 2];
      img.data[o + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
    layerOf = s;
    layerMode = mode;
  }

  $effect(() => {
    if (!canvas || !shown) return;
    // Dependencies: shown, view, mode, annotate, markers, mk, hover, W, H.
    const v = view, s = shown, m = { ...mk }, hv = hover, ann = annotate, mon = markers;
    mode;
    buildLayer();
    const w = W, h = H;
    const k = scaleK(); // canvas px per CSS px: text and lines keep their size on screen
    canvas.width = Math.round(w + (PAD.left + PAD.right) * k);
    canvas.height = Math.round(h + (PAD.top + PAD.bottom) * k);
    const ctx = canvas.getContext('2d');
    const L = PAD.left * k, T = PAD.top * k;
    const X = (t) => L + fracOf(v, t, 0).fx * w;
    const Y = (val) => T + fracOf(v, 0, val).fy * h;
    ctx.fillStyle = '#05070a';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = '#000';
    ctx.fillRect(L, T, w, h);
    // Traces: the image of `shown`, mapped into the current view (instant zoom feedback).
    ctx.save();
    ctx.beginPath();
    ctx.rect(L, T, w, h);
    ctx.clip();
    ctx.imageSmoothingEnabled = false;
    const r = srcRect(s, v);
    if (r.sw > 0 && r.sh > 0) ctx.drawImage(layer, r.sx, r.sy, r.sw, r.sh, L, T, w, h);
    // Graticule: dotted divisions, centre axes with minor ticks.
    ctx.strokeStyle = 'rgba(170, 170, 170, 0.28)';
    ctx.lineWidth = k;
    ctx.setLineDash([k, 3 * k]);
    for (let i = 1; i < DIV_X; i++) line(ctx, L + (i / DIV_X) * w, T, L + (i / DIV_X) * w, T + h);
    for (let i = 1; i < DIV_Y; i++) line(ctx, L, T + (i / DIV_Y) * h, L + w, T + (i / DIV_Y) * h);
    ctx.setLineDash([]);
    ctx.strokeStyle = 'rgba(190, 190, 190, 0.45)';
    for (let i = 0; i <= DIV_X * 5; i++) {
      const x = L + (i / (DIV_X * 5)) * w, len = (i % 5 ? 3 : 6) * k;
      line(ctx, x, T + h / 2 - len, x, T + h / 2 + len);
    }
    for (let i = 0; i <= DIV_Y * 5; i++) {
      const y = T + (i / (DIV_Y * 5)) * h, len = (i % 5 ? 3 : 6) * k;
      line(ctx, L + w / 2 - len, y, L + w / 2 + len, y);
    }
    // Annotations: decision thresholds and the sampling instant.
    if (ann) {
      ctx.strokeStyle = 'rgba(110, 200, 255, 0.75)';
      ctx.setLineDash([5 * k, 4 * k]);
      for (const th of report.thresholds ?? []) line(ctx, L, Y(th), L + w, Y(th));
      ctx.setLineDash([]);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.4)';
      line(ctx, X(0), T, X(0), T + h);
    }
    // Markers.
    if (mon) {
      ctx.lineWidth = 1.5 * k;
      ctx.strokeStyle = '#ffd84d';
      line(ctx, X(m.x1), T, X(m.x1), T + h);
      line(ctx, X(m.x2), T, X(m.x2), T + h);
      ctx.strokeStyle = '#5ce1ff';
      line(ctx, L, Y(m.y1), L + w, Y(m.y1));
      line(ctx, L, Y(m.y2), L + w, Y(m.y2));
      ctx.font = `${11 * k}px system-ui, sans-serif`;
      ctx.fillStyle = '#ffd84d';
      ctx.fillText('X1', X(m.x1) + 3 * k, T + 12 * k);
      ctx.fillText('X2', X(m.x2) + 3 * k, T + 12 * k);
      ctx.fillStyle = '#5ce1ff';
      ctx.fillText('Y1', L + 4 * k, Y(m.y1) - 3 * k);
      ctx.fillText('Y2', L + 4 * k, Y(m.y2) - 3 * k);
    }
    // Hover crosshair and readout.
    if (hv) {
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.55)';
      ctx.lineWidth = k;
      line(ctx, X(hv.t), T, X(hv.t), T + h);
      line(ctx, L, Y(hv.v), L + w, Y(hv.v));
      const txt = `${hv.t.toFixed(3)} UI${psUI ? ` (${(hv.t * psUI).toFixed(2)} ps)` : ''}   ${siu(hv.v, 'V', 4)}   ${hv.hits ?? 0} hits`;
      ctx.font = `${12 * k}px ui-monospace, monospace`;
      const tw = ctx.measureText(txt).width + 12 * k;
      ctx.fillStyle = 'rgba(10, 14, 20, 0.85)';
      ctx.fillRect(L + w - tw - 6 * k, T + 6 * k, tw, 20 * k);
      ctx.fillStyle = '#e6ebf5';
      ctx.fillText(txt, L + w - tw, T + 20 * k);
    }
    ctx.restore();
    // Frame and axis labels (every second division).
    ctx.strokeStyle = '#5b6378';
    ctx.lineWidth = k;
    ctx.strokeRect(L + 0.5, T + 0.5, w - 1, h - 1);
    ctx.fillStyle = '#aab3c5';
    ctx.font = `${11 * k}px system-ui, sans-serif`;
    ctx.textAlign = 'center';
    for (let i = 0; i <= DIV_X; i += 2) {
      const t = v.t0 + (i / DIV_X) * (v.t1 - v.t0);
      ctx.textAlign = i === 0 ? 'left' : i === DIV_X ? 'right' : 'center';
      ctx.fillText(`${+t.toFixed(3)} UI`, L + (i / DIV_X) * w, T + h + 18 * k);
    }
    ctx.textAlign = 'right';
    for (let i = 0; i <= DIV_Y; i += 2) {
      const val = v.vHi - (i / DIV_Y) * (v.vHi - v.vLo);
      ctx.fillText(siu(val, 'V'), L - 6 * k, T + (i / DIV_Y) * h + 4 * k);
    }
    ctx.textAlign = 'left';
  });

  /** Canvas pixels per CSS pixel for a displayed width `cssW` (padding is in CSS px). */
  function scaleK() {
    const P = PAD.left + PAD.right;
    return Math.max(0.5, W / Math.max(P + 50, cssW - P));
  }

  // Track the displayed width, so labels stay readable at any size.
  $effect(() => {
    if (!wrap) return;
    const ro = new ResizeObserver(([e]) => (cssW = e.contentRect.width || 600));
    ro.observe(wrap);
    return () => ro.disconnect();
  });

  function line(ctx, x0, y0, x1, y1) {
    ctx.beginPath();
    ctx.moveTo(Math.round(x0) + 0.5, Math.round(y0) + 0.5);
    ctx.lineTo(Math.round(x1) + 0.5, Math.round(y1) + 0.5);
    ctx.stroke();
  }

  // ---- pointer interaction ----------------------------------------------------------------
  /** Plot fractions and canvas pixels of a pointer event. */
  function locate(e) {
    const b = canvas.getBoundingClientRect();
    const k = canvas.width / b.width;
    const s = scaleK();
    const px = (e.clientX - b.left) * k, py = (e.clientY - b.top) * k;
    const fx = (px - PAD.left * s) / W, fy = (py - PAD.top * s) / H;
    return { fx, fy, px, py, inside: fx >= 0 && fx <= 1 && fy >= 0 && fy <= 1, k };
  }

  const pointers = new Map();
  let drag = null; // { kind: 'marker', key } | { kind: 'pan', start, view } | { kind: 'box', a } | { kind: 'pinch', d0, view, mid }

  function nearMarker(p) {
    if (!markers) return null;
    const tol = 9 * p.k;
    const xs = [['x1', fracOf(view, mk.x1, 0).fx * W], ['x2', fracOf(view, mk.x2, 0).fx * W]];
    const ys = [['y1', fracOf(view, 0, mk.y1).fy * H], ['y2', fracOf(view, 0, mk.y2).fy * H]];
    const s = scaleK();
    for (const [key, x] of xs) if (Math.abs(p.px - PAD.left * s - x) < tol) return key;
    for (const [key, y] of ys) if (Math.abs(p.py - PAD.top * s - y) < tol) return key;
    return null;
  }

  function onDown(e) {
    const p = locate(e);
    if (!p.inside) return;
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      drag = { kind: 'pinch', d0: Math.hypot(a.x - b.x, a.y - b.y), view: { ...view }, mid: atFrac(view, p.fx, p.fy) };
      return;
    }
    const key = nearMarker(p);
    if (key) drag = { kind: 'marker', key };
    else if (e.shiftKey) drag = { kind: 'box', a: atFrac(view, p.fx, p.fy), b: atFrac(view, p.fx, p.fy) };
    else drag = { kind: 'pan', start: p, view: { ...view } };
  }

  function onMove(e) {
    const p = locate(e);
    if (pointers.has(e.pointerId)) pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (drag?.kind === 'pinch' && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const f = drag.d0 / Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
      view = zoomAt(drag.view, report, f, f, drag.mid.t, drag.mid.v);
      return;
    }
    if (drag?.kind === 'marker') {
      const q = atFrac(view, Math.min(1, Math.max(0, p.fx)), Math.min(1, Math.max(0, p.fy)));
      mk = { ...mk, [drag.key]: drag.key[0] === 'x' ? q.t : q.v };
    } else if (drag?.kind === 'pan') {
      const dfx = p.fx - drag.start.fx, dfy = p.fy - drag.start.fy;
      view = panBy(drag.view, report, -dfx * (drag.view.t1 - drag.view.t0), dfy * (drag.view.vHi - drag.view.vLo));
    } else if (drag?.kind === 'box') {
      drag = { ...drag, b: atFrac(view, Math.min(1, Math.max(0, p.fx)), Math.min(1, Math.max(0, p.fy))) };
    }
    if (p.inside) {
      const q = atFrac(view, p.fx, p.fy);
      hover = { ...q, hits: hitAt(shown, q.t, q.v) };
    } else hover = null;
    canvas.style.cursor = nearMarker(p) ? 'grab' : p.inside ? 'crosshair' : 'default';
  }

  function onUp(e) {
    pointers.delete(e.pointerId);
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.kind === 'box') setView(boxView(report, d.a.t, d.a.v, d.b.t, d.b.v));
    else if (d.kind === 'pan' || d.kind === 'pinch') setView(view);
  }

  function onWheel(e) {
    // In the inspector the wheel scrolls the page; Ctrl/⌘ + wheel zooms. Fullscreen: wheel zooms.
    if (!full && !e.ctrlKey && !e.metaKey) return;
    const p = locate(e);
    if (!p.inside) return;
    e.preventDefault();
    const f = Math.exp(Math.max(-0.5, Math.min(0.5, e.deltaY * 0.0015)));
    const q = atFrac(view, p.fx, p.fy);
    setView(zoomAt(view, report, e.altKey ? 1 : f, e.shiftKey ? 1 : f, q.t, q.v));
  }

  function zoomButton(f) {
    setView(zoomAt(view, report, f, f, (view.t0 + view.t1) / 2, (view.vLo + view.vHi) / 2));
  }

  function onKey(e) {
    const st = (view.t1 - view.t0) * 0.1, sv = (view.vHi - view.vLo) * 0.1;
    const keys = {
      ArrowLeft: () => setView(panBy(view, report, -st, 0)), ArrowRight: () => setView(panBy(view, report, st, 0)),
      ArrowUp: () => setView(panBy(view, report, 0, sv)), ArrowDown: () => setView(panBy(view, report, 0, -sv)),
      '+': () => zoomButton(0.7), '=': () => zoomButton(0.7), '-': () => zoomButton(1 / 0.7), '0': autoScale,
    };
    if (keys[e.key]) {
      e.preventDefault();
      keys[e.key]();
    }
  }

  // Wheel needs a non-passive listener to prevent page scrolling while zooming.
  $effect(() => {
    if (!canvas) return;
    canvas.addEventListener('wheel', onWheel, { passive: false });
    return () => canvas.removeEventListener('wheel', onWheel);
  });

  // ---- fullscreen ---------------------------------------------------------------------------
  const openFull = () => (full = true);
  const closeFull = () => (full = false);
  // Focus the close button when fullscreen opens (also from the node's button), and give
  // the focus back when it closes.
  let wasFull = false;
  $effect(() => {
    const f = full;
    untrack(() => {
      if (f && !wasFull) {
        opener = document.activeElement;
        requestAnimationFrame(() => closeBtn?.focus());
      } else if (!f && wasFull) requestAnimationFrame(() => opener?.isConnected && opener.focus());
      wasFull = f;
    });
  });
  $effect(() => {
    W; H;
    untrack(() => (acq !== 'stopped' ? acquire(acq === 'single') : refresh(0)));
  });
  $effect(() => () => {
    acqTok++;
    fetchTok++;
    clearTimeout(fetchTimer);
  });

  // ---- results table --------------------------------------------------------------------
  const pct = (x) => (x === null || x === undefined || !isFinite(x) ? '—' : `${(100 * x).toFixed(2)} %`);
  const list = (xs, f) => (xs?.length ? xs.map(f).join(' / ') : '—');
  const expo = (x) => (x === null || x === undefined ? '—' : x === 0 ? '0' : x.toExponential(2));
  const amp = $derived(report.amplitude ?? null);
  const rows = $derived([
    ['Levels (low → high)', list(report.levels, (x) => siu(x, 'V'))],
    ['Outer amplitude', siu(amp?.outer_amplitude, 'V')],
    ['Eye heights (low → high)', list(report.eye_height, (x) => siu(x, 'V'))],
    ['Eye widths (low → high)', list(report.eye_width, (x) => `${x.toFixed(3)} UI`)],
    ...(amp?.rlm != null ? [['R_LM (802.3 Cl. 94)', amp.rlm.toFixed(3)]] : []),
    ...(amp?.hit_ratios ?? []).flatMap((h, i) => [
      [`Overshoot (${h.toExponential(0)})`, pct(amp.overshoot[i])],
      [`Undershoot (${h.toExponential(0)})`, pct(amp.undershoot[i])],
    ]),
    ['SER (pre-FEC)', expo(report.ser)],
    ...tdecqs.map((t) => [`TDECQ (${t.id})`, t.db == null ? '—' : `${t.db.toFixed(2)} dB`]),
  ]);
  const acqText = $derived(shown?.rolling ? `last ${shown.traces} UI · at symbol ${shown.at ?? 0}` : `${shown?.traces ?? 0} / ${total} UI`);
  const busy = $derived(acq !== 'stopped');
</script>

<svelte:window onkeydown={(e) => full && e.key === 'Escape' && closeFull()} />

<div class="scope" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined} aria-label={full ? `Scope view of eye diagram ${nodeId}` : undefined}>
  <div class="bar" role="toolbar" aria-label="Scope controls">
    {#if full}<span class="title">Eye “{nodeId}”</span>{/if}
    <button type="button" class="runstop" class:running={acq === 'run'} onclick={runStop} aria-pressed={acq === 'run'}
      title="Acquire continuously: the last symbols of the persistence stay on screen">{acq === 'run' ? '■ Stop' : '▶ Run'}</button>
    <select class="persist" value={persist} aria-label="Persistence in Run" title="Persistence: how many of the latest symbols stay on screen in Run"
      onchange={(e) => { persist = Number(e.currentTarget.value); if (acq === 'run') acquire(false); }}>
      <option value={50}>50 UI</option>
      <option value={200}>200 UI</option>
      <option value={1000}>1000 UI</option>
      <option value={0}>∞ (pattern)</option>
    </select>
    <button type="button" onclick={() => acquire(true)} title="Acquire the pattern once, symbol by symbol">Single</button>
    <button type="button" onclick={clear} title="Clear the display">Clear</button>
    <span class="sep" aria-hidden="true"></span>
    <button type="button" onclick={() => zoomButton(0.7)} aria-label="Zoom in" title="Zoom in (Ctrl + wheel, pinch, Shift-drag a box)">+</button>
    <button type="button" onclick={() => zoomButton(1 / 0.7)} aria-label="Zoom out" title="Zoom out">−</button>
    <button type="button" class="auto" onclick={autoScale} title="Whole eye (double-click)">Auto scale</button>
    <span class="sep" aria-hidden="true"></span>
    <label><input type="checkbox" bind:checked={markers} /> Markers</label>
    <label><input type="checkbox" bind:checked={annotate} /> Annotations</label>
    <select bind:value={mode} aria-label="Persistence display">
      <option value="color">Colour grade</option>
      <option value="gray">Grey</option>
    </select>
    {#if full}
      <button type="button" class="close" bind:this={closeBtn} onclick={closeFull} aria-label="Close the scope view">✕</button>
    {:else}
      <button type="button" class="fs" onclick={openFull} title="Fullscreen scope view">Fullscreen</button>
    {/if}
  </div>

  <div class="body">
    <div class="screen">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="canvaswrap" bind:this={wrap} tabindex="0" role="application"
        data-hover={hover ? `${hover.t.toFixed(3)} UI ${siu(hover.v, 'V', 4)} ${hover.hits ?? 0} hits` : ''}
        aria-label="Eye diagram {nodeId}: {sc.tdiv.toFixed(3)} UI per division, {siu(sc.vdiv, 'V')} per division. Arrow keys pan, plus and minus zoom, 0 shows the whole eye."
        onkeydown={onKey}>
        <canvas bind:this={canvas} style={full ? `max-width: calc((100vh - 13rem) * ${W / H})` : ''}
          onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={onUp}
          onpointerleave={() => { if (!drag) hover = null; }} ondblclick={autoScale}></canvas>
      </div>
      <div class="scales" aria-live="off">
        <div class="box"><span class="k">Vertical</span><span>{siu(sc.vdiv, 'V')}/div</span><span>offset {siu(sc.offset, 'V')}</span></div>
        <div class="box"><span class="k">Timebase</span><span>{+sc.tdiv.toFixed(4)} UI/div{sc.psdiv ? ` · ${sc.psdiv.toFixed(2)} ps/div` : ''}</span><span>pos {sc.position.toFixed(3)} UI</span></div>
        <div class="box acqbox" class:busy><span class="k">Acquisition</span><span class="acq" data-traces={shown?.traces ?? 0}>{acqText}</span><span>{report.baud ? `${+(report.baud / 1e9).toFixed(5)} GBd` : ''}{busy ? ' · acquiring' : ''}</span></div>
        <div class="box"><span class="k">Display</span><span>{mode === 'gray' ? 'Grey' : 'Colour grade'}</span><span>{isFull(view, report) ? 'whole eye' : 'zoomed'}</span></div>
      </div>
      {#if markers}
        <p class="mread" aria-live="polite">
          <span class="x">X1 {mk.x1.toFixed(3)} UI · X2 {mk.x2.toFixed(3)} UI · ΔX {(mk.x2 - mk.x1).toFixed(3)} UI{psUI ? ` = ${ps(mk.x2 - mk.x1)}` : ''}</span>
          <span class="y">Y1 {siu(mk.y1, 'V', 4)} · Y2 {siu(mk.y2, 'V', 4)} · ΔY {siu(mk.y2 - mk.y1, 'V', 4)}</span>
        </p>
      {/if}
      {#if error}<p class="err" role="alert">{error}</p>{/if}
      <p class="hint">{full ? 'Wheel' : 'Ctrl + wheel'} or pinch to zoom, drag to pan, Shift-drag a box to zoom into it, double-click for the whole eye. Zoomed views are recomputed from the waveform at full resolution.</p>
    </div>

    <table class="results" aria-label="Eye measurements">
      <thead><tr><th scope="col">Measurement</th><th scope="col">Value</th></tr></thead>
      <tbody>
        {#each rows as [k, v]}<tr><td>{k}</td><td class="num">{v}</td></tr>{/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .scope { background: #0b0e14; border: 1px solid #262c3d; border-radius: 8px; padding: 0.5rem; display: flex; flex-direction: column; gap: 0.45rem; }
  .scope.full { position: fixed; inset: 0; z-index: 1000; border-radius: 0; border: none; padding: 0.6rem 0.9rem; overflow: auto; background: #07090d; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem; font-size: 0.8rem; color: #c9d1e0; }
  .bar .title { font-weight: 600; margin-right: 0.5rem; font-size: 0.95rem; }
  .bar button, .bar select { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.5rem; font-size: 0.8rem; cursor: pointer; }
  .bar button:focus-visible, .bar select:focus-visible, .canvaswrap:focus-visible { outline: 2px solid #f6a03a; outline-offset: 1px; }
  .runstop { background: #2d4a2a !important; border-color: #4f7d48 !important; font-weight: 600; min-width: 4.6rem; }
  .runstop.running { background: #5a2226 !important; border-color: #a0434b !important; }
  .bar .close { margin-left: auto; font-size: 1rem; padding: 0.1rem 0.6rem; }
  .bar .fs { margin-left: auto; }
  .bar label { display: inline-flex; align-items: center; gap: 0.2rem; }
  .sep { width: 1px; height: 1.1rem; background: #39425a; margin: 0 0.2rem; }
  .body { display: flex; flex-direction: column; gap: 0.5rem; }
  .full .body { display: grid; grid-template-columns: minmax(0, 1fr) 21rem; align-items: start; }
  @media (max-width: 900px) { .full .body { grid-template-columns: minmax(0, 1fr); } }
  .canvaswrap { line-height: 0; border-radius: 4px; }
  canvas { width: 100%; height: auto; display: block; border-radius: 4px; touch-action: pan-y; }
  .full canvas { touch-action: none; margin: 0 auto; }
  .scales { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.3rem; }
  @media (max-width: 520px) { .scales { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .box { display: flex; flex-direction: column; background: #141925; border: 1px solid #2c3446; border-radius: 4px; padding: 0.2rem 0.4rem; font-size: 0.74rem; color: #d6dceb; font-variant-numeric: tabular-nums; min-width: 0; }
  .box .k { font-style: italic; font-weight: 600; color: #8a93a8; }
  .box.busy { border-color: #4f7d48; }
  .mread { margin: 0; display: flex; flex-wrap: wrap; gap: 0.2rem 1rem; font-size: 0.78rem; font-variant-numeric: tabular-nums; }
  .mread .x { color: #ffd84d; } .mread .y { color: #5ce1ff; }
  .hint { font-size: 0.74rem; color: #8a93a8; margin: 0; }
  .err { color: #ffb4ab; font-size: 0.8rem; margin: 0; }
  .results { border-collapse: collapse; font-size: 0.8rem; width: 100%; background: #10131c; border: 1px solid #262c3d; border-radius: 4px; }
  .results th { text-align: left; color: #8a93a8; font-weight: 600; padding: 0.25rem 0.5rem; border-bottom: 1px solid #262c3d; }
  .results td { padding: 0.18rem 0.5rem; border-bottom: 1px solid #1a1f2c; color: #d6dceb; }
  .results td.num { text-align: right; color: #8cc8ff; font-variant-numeric: tabular-nums; }
</style>
