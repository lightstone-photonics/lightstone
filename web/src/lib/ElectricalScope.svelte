<script>
  // Electrical analyzer as a scope screen (node kind electrical_spectrum_analyzer, 1–4
  // channels): Spectrum, Time and Transfer (CHk/CH1 gain, phase, group delay) tabs, each with
  // a graticule, hover readout, X markers, zoom and pan; Run / Stop / Single scrolls the time
  // view through the pattern; fullscreen; a results table per channel. View math: view2d.js.
  import { untrack } from 'svelte';
  import { atBox, clampBox, dbRange, fracBox, nearest, niceDiv, panBox, rangeOf, rectBox, sameBox, zoomBox } from './view2d.js';
  import { siu } from './scope.js';
  import { CH_COLORS } from './colormap.js';

  /** @type {{ engine: any, nodeId: string, report: any, full?: boolean }} */
  let { engine, nodeId, report, full = $bindable(false) } = $props();

  const DIVX = 10, DIVY = 8;
  const PAD = { left: 64, right: 14, top: 12, bottom: 30 };
  const W = $derived(full ? 1200 : 600);
  // The transfer tab stacks three screens, so it is taller.
  const H = $derived(tab === 'transfer' ? (full ? 780 : 480) : full ? 680 : 340);

  // ---- report → channels (older single-channel reports have no `channels`) ----------------
  const chans = $derived(report.channels ?? [{ port: 'in', signal_db: report.signal_db, noise_db: report.noise_db, unit: report.unit, dc: report.dc, signal_rms: report.signal_rms, noise_rms: report.noise_rms, snr_db: report.snr_db }]);
  const transfers = $derived(report.transfer ?? []);
  const freqs = $derived(report.frequency ?? []);
  const unitOf = (u) => (u === '1' ? '' : u);
  const label = (i) => `CH${i + 1}`;
  const psUI = $derived(report.baud ? 1e12 / report.baud : null);

  let tab = $state('spectrum'); // 'spectrum' | 'time' | 'transfer'
  let showNoise = $state(true);
  let common = $state(true); // time: one vertical scale for all channels (same unit only)
  let span = $state(32); // time window [symbols]
  let first = $state(100); // first symbol of the time window
  let markers = $state(false);
  let mk = $state({ x1: null, x2: null });
  let hover = $state(null);
  let acq = $state('stopped');
  let waves = $state.raw(null); // { first, count, sps, data: [{ clean, noisy }] }
  let error = $state('');
  let canvas = $state();
  let wrap = $state();
  let closeBtn = $state();
  let cssW = $state(600);
  let opener = null;

  // ---- per-tab bounds and views -----------------------------------------------------------
  const sameUnit = $derived(chans.every((c) => c.unit === chans[0].unit));
  const useCommon = $derived(common && sameUnit);
  /** Vertical scale of the time view per channel: [lo, hi] in the channel's unit. */
  const tRanges = $derived.by(() => {
    const r = chans.map((c, i) => {
      const d = waves?.data?.[i];
      return d ? rangeOf([d.noisy], 0.08) : [c.min ?? -1, c.max ?? 1];
    });
    if (!useCommon) return r;
    const lo = Math.min(...r.map((x) => x[0])), hi = Math.max(...r.map((x) => x[1]));
    return r.map(() => [lo, hi]);
  });
  /** Transfer tab: three stacked screens sharing the frequency axis. */
  const TPANES = [
    { key: 'gain_db', scale: 1, title: 'Gain |H| [dB]', short: '|H|', fmt: (v) => `${v.toFixed(2)} dB`, tick: (v) => `${+v.toFixed(1)} dB`, unit: 'dB', minSpan: 1 },
    { key: 'phase_deg', scale: 1, title: 'Phase [°] (delay τ₀ removed)', short: 'phase', fmt: (v) => `${v.toFixed(1)}°`, tick: (v) => `${+v.toFixed(0)}°`, unit: '°', minSpan: 5 },
    { key: 'group_delay', scale: 1e12, title: 'Group delay [ps]', short: 'τg', fmt: (v) => `${v.toFixed(2)} ps`, tick: (v) => `${+v.toFixed(1)} ps`, unit: 'ps', minSpan: 1 },
  ];
  const ys = (t, pn) => (t[pn.key] ?? []).map((v) => (v === null || v === undefined ? null : v * pn.scale));
  const bounds = $derived.by(() => {
    if (tab === 'spectrum') {
      const [lo, hi] = dbRange(chans.flatMap((c) => [c.signal_db, showNoise ? c.noise_db : []]), 100);
      return { x0: 0, x1: freqs.at(-1) ?? 1, y0: lo, y1: hi };
    }
    if (tab === 'time') return { x0: 0, x1: waves?.count ?? span, y0: -DIVY / 2, y1: DIVY / 2 };
    return { x0: 0, x1: freqs.at(-1) ?? 1, y0: 0, y1: 1 };
  });
  let views = $state({ spectrum: null, time: null, transfer: null });
  const view = $derived(views[tab] ? clampBox(views[tab], bounds) : bounds);
  // Transfer: zoom and pan in frequency only; each screen scales its own y axis.
  const setView = (v) => (views = { ...views, [tab]: tab === 'transfer' ? { ...v, y0: 0, y1: 1 } : v });
  const autoScale = () => (views = { ...views, [tab]: null });
  const zoomed = $derived(!sameBox(view, bounds));

  // ---- formatting per tab ---------------------------------------------------------------
  const fmtX = (x) => (tab === 'time' ? `${+x.toFixed(2)} UI` : siu(x, 'Hz'));
  const fmtTick = (y) => (tab === 'spectrum' ? `${+y.toFixed(1)} dB` : '');

  // ---- traces of the current tab: [{ xs, ys, color, alpha, dash, name, unitY }] -------------
  const tVal = (i, v) => { const [lo, hi] = tRanges[i]; return ((v - lo) / (hi - lo)) * DIVY - DIVY / 2; };
  const traces = $derived.by(() => {
    if (tab === 'spectrum') {
      return chans.flatMap((c, i) => [
        { xs: freqs, ys: c.signal_db, color: CH_COLORS[i], alpha: 1, name: `${label(i)} signal`, fmt: (v) => `${v.toFixed(1)} dB` },
        ...(showNoise ? [{ xs: freqs, ys: c.noise_db, color: CH_COLORS[i], alpha: 0.45, dash: [4, 3], name: `${label(i)} noise`, fmt: (v) => `${v.toFixed(1)} dB` }] : []),
      ]);
    }
    if (tab === 'time') {
      if (!waves) return [];
      const xs = Array.from({ length: waves.data[0]?.clean.length ?? 0 }, (_, k) => k / waves.sps);
      return waves.data.flatMap((d, i) => [
        { xs, ys: Array.from(d.noisy, (v) => tVal(i, v)), raw: d.noisy, color: CH_COLORS[i], alpha: 0.35, name: `${label(i)} noisy`, fmt: (_, k) => siu(d.noisy[k], unitOf(chans[i].unit), 4) },
        { xs, ys: Array.from(d.clean, (v) => tVal(i, v)), raw: d.clean, color: CH_COLORS[i], alpha: 1, width: 1.6, name: `${label(i)}`, fmt: (_, k) => siu(d.clean[k], unitOf(chans[i].unit), 4) },
      ]);
    }
    return TPANES.flatMap((pn, p) => transfers.map((t, j) => ({ xs: freqs, ys: ys(t, pn), color: CH_COLORS[j + 1], alpha: 1, width: 1.6, pane: p, name: `${label(j + 1)}/CH1 ${pn.short}`, fmt: pn.fmt })));
  });

  /** Y range of each transfer screen from the data visible in the frequency window. */
  const paneRanges = $derived.by(() => {
    if (tab !== 'transfer') return [];
    const v = view;
    return TPANES.map((pn, p) => {
      const vis = traces.filter((t) => t.pane === p).map((t) => t.ys.filter((_, i) => t.xs[i] >= v.x0 && t.xs[i] <= v.x1));
      let [lo, hi] = rangeOf(vis, 0.1);
      if (hi - lo < pn.minSpan) { const c = (lo + hi) / 2; [lo, hi] = [c - pn.minSpan / 2, c + pn.minSpan / 2]; }
      return [lo, hi];
    });
  });

  // ---- time view data ---------------------------------------------------------------------
  let tok = 0;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const STEP_MS = 160; // Run: pause between windows
  async function fetchWaves(f0 = first) {
    const t = ++tok;
    try {
      const m = await engine.traces({ node: nodeId, ports: chans.map((c) => c.port), first: f0, count: span });
      if (!m || t !== tok) return false;
      const data = m.traces.map((a) => ({ clean: a.subarray(0, a.length / 2), noisy: a.subarray(a.length / 2) }));
      waves = { first: f0, count: span, sps: Math.round(data[0].clean.length / span), data };
      error = '';
      return true;
    } catch (e) {
      if (t === tok) error = String(e.message ?? e);
      return false;
    }
  }
  let runTok = 0;
  async function run(single) {
    const t = ++runTok;
    acq = single ? 'single' : 'run';
    do {
      first = (first + span) % 8191;
      await fetchWaves(first);
      if (single || t !== runTok) break;
      await sleep(STEP_MS);
    } while (t === runTok);
    if (t === runTok) acq = 'stopped';
  }
  const stop = () => { runTok++; acq = 'stopped'; };
  const runStop = () => (acq === 'run' ? stop() : run(false));

  // New run results or a changed window: refetch the time traces (only when the tab is open).
  $effect(() => {
    report; span; tab;
    if (tab !== 'time') return;
    untrack(() => fetchWaves(first));
  });
  $effect(() => () => { tok++; runTok++; });

  // ---- drawing --------------------------------------------------------------------------
  function scaleK() {
    const P = PAD.left + PAD.right;
    return Math.max(0.5, W / Math.max(P + 50, cssW - P));
  }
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

  $effect(() => {
    if (!canvas) return;
    const v = view, tr = traces, hv = hover, m = { ...mk }, mon = markers, w = W, h = H;
    const pr = paneRanges, multi = tab === 'transfer';
    const k = scaleK();
    canvas.width = Math.round(w + (PAD.left + PAD.right) * k);
    canvas.height = Math.round(h + (PAD.top + PAD.bottom) * k);
    const ctx = canvas.getContext('2d');
    const L = PAD.left * k, T = PAD.top * k;
    const X = (x) => L + fracBox(v, x, 0).fx * w;
    // Screens: one, or three stacked (transfer) with their own y range and PDIV divisions.
    const np = multi ? TPANES.length : 1, gap = multi ? 14 * k : 0, PDIV = multi ? 4 : DIVY;
    const ph = (h - gap * (np - 1)) / np;
    const top = (p) => T + p * (ph + gap);
    const Y = (y, p = 0) => (multi ? top(p) + (1 - (y - pr[p][0]) / (pr[p][1] - pr[p][0])) * ph : T + fracBox(v, 0, y).fy * h);
    ctx.fillStyle = '#05070a';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    for (let p = 0; p < np; p++) {
      ctx.fillStyle = '#000';
      ctx.fillRect(L, top(p), w, ph);
      ctx.lineWidth = k;
      ctx.strokeStyle = 'rgba(170, 170, 170, 0.28)';
      ctx.setLineDash([k, 3 * k]);
      for (let i = 1; i < DIVX; i++) line(ctx, L + (i / DIVX) * w, top(p), L + (i / DIVX) * w, top(p) + ph);
      for (let i = 1; i < PDIV; i++) line(ctx, L, top(p) + (i / PDIV) * ph, L + w, top(p) + (i / PDIV) * ph);
      ctx.setLineDash([]);
    }
    ctx.save();
    ctx.beginPath();
    for (let p = 0; p < np; p++) ctx.rect(L, top(p), w, ph);
    ctx.clip();
    if (!multi) {
      ctx.strokeStyle = 'rgba(190, 190, 190, 0.45)';
      for (let i = 0; i <= DIVX * 5; i++) { const x = L + (i / (DIVX * 5)) * w, len = (i % 5 ? 3 : 6) * k; line(ctx, x, T + h / 2 - len, x, T + h / 2 + len); }
      for (let i = 0; i <= DIVY * 5; i++) { const y = T + (i / (DIVY * 5)) * h, len = (i % 5 ? 3 : 6) * k; line(ctx, L + w / 2 - len, y, L + w / 2 + len, y); }
    }
    // Traces (noise first, so signals are on top). Gaps (null) break the line.
    for (const t of tr) {
      ctx.strokeStyle = t.color;
      ctx.globalAlpha = t.alpha;
      ctx.lineWidth = (t.width ?? 1.2) * k;
      ctx.setLineDash(t.dash ? t.dash.map((d) => d * k) : []);
      ctx.beginPath();
      let pen = false;
      const n = t.ys.length;
      // Decimate to about 2 points per pixel column.
      const step = Math.max(1, Math.floor(n / (2 * w)));
      for (let i = 0; i < n; i += step) {
        const y = t.ys[i];
        if (y === null || y === undefined || !isFinite(y)) { pen = false; continue; }
        const px = X(t.xs[i]), py = Y(y, t.pane ?? 0);
        if (pen) ctx.lineTo(px, py);
        else ctx.moveTo(px, py);
        pen = true;
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.setLineDash([]);
    // Markers.
    if (mon) {
      ctx.lineWidth = 1.5 * k;
      ctx.strokeStyle = '#ffffff';
      ctx.font = `${11 * k}px system-ui, sans-serif`;
      ctx.fillStyle = '#ffffff';
      for (const [key, x] of [['X1', m.x1], ['X2', m.x2]]) {
        if (x === null) continue;
        line(ctx, X(x), T, X(x), T + h);
        ctx.fillText(key, X(x) + 3 * k, T + h - 4 * k);
      }
    }
    // Hover crosshair.
    if (hv) {
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.5)';
      ctx.lineWidth = k;
      line(ctx, X(hv.x), T, X(hv.x), T + h);
      if (!multi) line(ctx, L, Y(hv.y), L + w, Y(hv.y));
    }
    // Screen titles (transfer).
    if (multi) {
      ctx.font = `${11 * k}px system-ui, sans-serif`;
      ctx.fillStyle = '#aab3c5';
      TPANES.forEach((pn, p) => ctx.fillText(pn.title, L + 6 * k, top(p) + 14 * k));
    }
    ctx.restore();
    ctx.strokeStyle = '#5b6378';
    ctx.lineWidth = k;
    for (let p = 0; p < np; p++) ctx.strokeRect(L + 0.5, top(p) + 0.5, w - 1, ph - 1);
    // Axis labels.
    ctx.fillStyle = '#aab3c5';
    ctx.font = `${11 * k}px system-ui, sans-serif`;
    // Fewer labels when the screen is shown small (inspector), so they never overlap.
    const lstep = cssW < 520 ? 5 : 2;
    for (let i = 0; i <= DIVX; i += lstep) {
      ctx.textAlign = i === 0 ? 'left' : i === DIVX ? 'right' : 'center';
      ctx.fillText(fmtX(v.x0 + (i / DIVX) * (v.x1 - v.x0)), L + (i / DIVX) * w, T + h + 18 * k);
    }
    ctx.textAlign = 'right';
    if (multi) {
      TPANES.forEach((pn, p) => {
        // Inner divisions only, so labels of neighbouring screens never touch.
        for (let i = 1; i < PDIV; i += 1) ctx.fillText(pn.tick(pr[p][1] - (i / PDIV) * (pr[p][1] - pr[p][0])), L - 6 * k, top(p) + (i / PDIV) * ph + 4 * k);
      });
    } else if (tab !== 'time') {
      for (let i = 0; i <= DIVY; i += 2) ctx.fillText(fmtTick(v.y1 - (i / DIVY) * (v.y1 - v.y0)), L - 6 * k, T + (i / DIVY) * h + 4 * k);
    } else {
      // Ground marker per channel at its offset (like a scope's channel marker).
      chans.forEach((c, i) => {
        const [lo, hi] = tRanges[i];
        const yz = Y(tVal(i, (lo + hi) / 2));
        if (yz < T || yz > T + h) return;
        ctx.fillStyle = CH_COLORS[i];
        ctx.fillText(`${i + 1}▸`, L - 4 * k, yz + 4 * k);
      });
    }
    ctx.textAlign = 'left';
  });

  // ---- pointer interaction ----------------------------------------------------------------
  function locate(e) {
    const b = canvas.getBoundingClientRect();
    const k = canvas.width / b.width, s = scaleK();
    const px = (e.clientX - b.left) * k, py = (e.clientY - b.top) * k;
    const fx = (px - PAD.left * s) / W, fy = (py - PAD.top * s) / H;
    return { fx, fy, px, inside: fx >= 0 && fx <= 1 && fy >= 0 && fy <= 1, k, s };
  }
  const pointers = new Map();
  let drag = null;
  function nearMarker(p) {
    if (!markers) return null;
    for (const key of ['x1', 'x2']) {
      if (mk[key] === null) continue;
      const x = PAD.left * p.s + fracBox(view, mk[key], 0).fx * W;
      if (Math.abs(p.px - x) < 9 * p.k) return key;
    }
    return null;
  }
  function onDown(e) {
    const p = locate(e);
    if (!p.inside) return;
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      drag = { kind: 'pinch', d0: Math.hypot(a.x - b.x, a.y - b.y), view: { ...view }, mid: atBox(view, p.fx, p.fy) };
      return;
    }
    const key = nearMarker(p);
    if (key) drag = { kind: 'marker', key };
    else if (e.shiftKey) drag = { kind: 'box', a: atBox(view, p.fx, p.fy) };
    else drag = { kind: 'pan', start: p, view: { ...view } };
  }
  function onMove(e) {
    const p = locate(e);
    if (pointers.has(e.pointerId)) pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const cl = (x) => Math.min(1, Math.max(0, x));
    if (drag?.kind === 'pinch' && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const f = drag.d0 / Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
      setView(zoomBox(drag.view, bounds, f, f, drag.mid.x, drag.mid.y));
      return;
    }
    if (drag?.kind === 'marker') mk = { ...mk, [drag.key]: atBox(view, cl(p.fx), 0).x };
    else if (drag?.kind === 'pan') {
      const v0 = drag.view;
      setView(panBox(v0, bounds, -(p.fx - drag.start.fx) * (v0.x1 - v0.x0), (p.fy - drag.start.fy) * (v0.y1 - v0.y0)));
    }
    if (p.inside) {
      const q = atBox(view, p.fx, p.fy);
      hover = q;
    } else hover = null;
    canvas.style.cursor = nearMarker(p) ? 'grab' : p.inside ? 'crosshair' : 'default';
  }
  function onUp(e) {
    pointers.delete(e.pointerId);
    const d = drag;
    drag = null;
    if (d?.kind === 'box') {
      const p = locate(e), b = atBox(view, Math.min(1, Math.max(0, p.fx)), Math.min(1, Math.max(0, p.fy)));
      setView(rectBox(bounds, d.a.x, d.a.y, b.x, b.y));
    }
  }
  function onWheel(e) {
    if (!full && !e.ctrlKey && !e.metaKey) return;
    const p = locate(e);
    if (!p.inside) return;
    e.preventDefault();
    const f = Math.exp(Math.max(-0.5, Math.min(0.5, e.deltaY * 0.0015)));
    const q = atBox(view, p.fx, p.fy);
    setView(zoomBox(view, bounds, e.altKey ? 1 : f, e.shiftKey ? 1 : f, q.x, q.y));
  }
  $effect(() => {
    if (!canvas) return;
    canvas.addEventListener('wheel', onWheel, { passive: false });
    return () => canvas.removeEventListener('wheel', onWheel);
  });
  const zoomButton = (f) => setView(zoomBox(view, bounds, f, f, (view.x0 + view.x1) / 2, (view.y0 + view.y1) / 2));
  function onKey(e) {
    const sx = (view.x1 - view.x0) * 0.1, sy = (view.y1 - view.y0) * 0.1;
    const keys = {
      ArrowLeft: () => setView(panBox(view, bounds, -sx, 0)), ArrowRight: () => setView(panBox(view, bounds, sx, 0)),
      ArrowUp: () => setView(panBox(view, bounds, 0, sy)), ArrowDown: () => setView(panBox(view, bounds, 0, -sy)),
      '+': () => zoomButton(0.7), '=': () => zoomButton(0.7), '-': () => zoomButton(1 / 0.7), '0': autoScale,
    };
    if (keys[e.key]) { e.preventDefault(); keys[e.key](); }
  }
  function toggleMarkers() {
    if (markers && (mk.x1 === null || mk.x1 < view.x0 || mk.x1 > view.x1)) {
      mk = { x1: view.x0 + 0.25 * (view.x1 - view.x0), x2: view.x0 + 0.75 * (view.x1 - view.x0) };
    }
  }
  $effect(() => { tab; untrack(() => { mk = { x1: null, x2: null }; if (markers) toggleMarkers(); }); });

  // ---- fullscreen -------------------------------------------------------------------------
  let wasFull = false;
  $effect(() => {
    const f = full;
    untrack(() => {
      if (f && !wasFull) { opener = document.activeElement; requestAnimationFrame(() => closeBtn?.focus()); }
      else if (!f && wasFull) requestAnimationFrame(() => opener?.isConnected && opener.focus());
      wasFull = f;
    });
  });

  // ---- readouts ---------------------------------------------------------------------------
  /** Value of each trace at x (nearest sample): [{ name, color, text }]. */
  function valuesAt(x) {
    return traces.filter((t) => t.alpha === 1).map((t) => {
      const k = nearest(t.xs, x);
      const y = k >= 0 ? t.ys[k] : null;
      return { name: t.name, color: t.color, text: y === null || y === undefined || !isFinite(y) ? '—' : t.fmt(y, k) };
    });
  }
  const hoverText = $derived(hover ? `${fmtX(hover.x)}${tab === 'time' && psUI ? ` (${(hover.x * psUI).toFixed(1)} ps)` : ''} · ${valuesAt(hover.x).map((v) => `${v.name} ${v.text}`).join(' · ')}` : '');
  const scaleBoxes = $derived.by(() => {
    const dx = (view.x1 - view.x0) / DIVX, dy = (view.y1 - view.y0) / DIVY;
    if (tab === 'time') {
      const z = (bounds.y1 - bounds.y0) / (view.y1 - view.y0);
      return [
        ...chans.map((c, i) => {
          const [lo, hi] = tRanges[i];
          const off = lo + ((view.y0 + view.y1) / 2 + DIVY / 2) / DIVY * (hi - lo);
          return { k: label(i), color: CH_COLORS[i], a: `${siu((hi - lo) / DIVY / z, unitOf(c.unit))}/div`, b: `offset ${siu(off, unitOf(c.unit))}` };
        }),
        { k: 'Timebase', a: `${+dx.toFixed(3)} UI/div${psUI ? ` · ${(dx * psUI).toFixed(1)} ps/div` : ''}`, b: `symbols ${waves?.first ?? first} … ${(waves?.first ?? first) + (waves?.count ?? span)}` },
      ];
    }
    const xb = { k: 'Frequency', a: `${siu(dx, 'Hz')}/div`, b: `${siu(view.x0, 'Hz')} … ${siu(view.x1, 'Hz')}` };
    if (tab === 'spectrum') return [xb, { k: 'Vertical', a: `${+dy.toFixed(2)} dB/div`, b: `top ${view.y1.toFixed(1)} dB (${chans[0].density_unit ?? 'unit²/Hz'})` }, { k: 'RBW', a: siu(report.rbw, 'Hz'), b: `${chans.length} channel${chans.length > 1 ? 's' : ''}` }];
    return [xb, ...TPANES.map((pn, p) => ({ k: ['Gain', 'Phase', 'Group delay'][p], a: `${+((paneRanges[p][1] - paneRanges[p][0]) / 4).toPrecision(3)} ${pn.unit}/div`, b: p === 1 ? 'delay τ₀ removed' : '' }))];
  });

  const dB = (x) => (x === null || x === undefined ? '—' : `${x.toFixed(2)} dB`);
  const rows = $derived([
    ['Unit', chans.map((c) => (c.unit === '1' ? 'drive' : c.unit))],
    ['Mean (DC)', chans.map((c) => siu(c.dc, unitOf(c.unit)))],
    ...(chans[0].min !== undefined ? [['Min / max (noiseless)', chans.map((c) => `${siu(c.min, unitOf(c.unit))} / ${siu(c.max, unitOf(c.unit))}`)]] : []),
    ['Signal (AC) rms', chans.map((c) => siu(c.signal_rms, unitOf(c.unit)))],
    ['Noise rms', chans.map((c) => siu(c.noise_rms, unitOf(c.unit)))],
    ['SNR', chans.map((c) => `${c.snr_db?.toFixed(1)} dB`)],
    ...(transfers.length ? [
      ['Gain vs CH1 (low f)', ['—', ...transfers.map((t) => dB(t.gain_lf_db))]],
      ['−3 dB frequency vs CH1', ['—', ...transfers.map((t) => (t.f3db ? siu(t.f3db, 'Hz') : '> span'))]],
      ['Delay vs CH1', ['—', ...transfers.map((t) => `${(t.delay * 1e12).toFixed(2)} ps`)]],
    ] : []),
  ]);
  const busy = $derived(acq !== 'stopped');
</script>

<svelte:window onkeydown={(e) => full && e.key === 'Escape' && (full = false)} />

<div class="scope" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined} aria-label={full ? `Scope view of electrical analyzer ${nodeId}` : undefined}>
  <div class="bar" role="toolbar" aria-label="Analyzer controls">
    {#if full}<span class="title">Electrical analyzer “{nodeId}”</span>{/if}
    <div class="tabs" role="tablist" aria-label="View">
      {#each [['spectrum', 'Spectrum'], ['time', 'Time'], ['transfer', 'Transfer']] as [id, lab]}
        <button type="button" role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (tab = id)}>{lab}</button>
      {/each}
    </div>
    <span class="sep" aria-hidden="true"></span>
    {#if tab === 'time'}
      <button type="button" class="runstop" class:running={acq === 'run'} aria-pressed={acq === 'run'} onclick={runStop} title="Scroll through the pattern">{acq === 'run' ? '■ Stop' : '▶ Run'}</button>
      <button type="button" onclick={() => run(true)} title="Next window of the pattern">Single</button>
      <select bind:value={span} aria-label="Time window">
        {#each [8, 16, 32, 64, 128] as n}<option value={n}>{n} symbols</option>{/each}
      </select>
      {#if sameUnit && chans.length > 1}<label><input type="checkbox" bind:checked={common} /> Common scale</label>{/if}
    {:else if tab === 'spectrum'}
      <label><input type="checkbox" bind:checked={showNoise} /> Noise</label>
    {/if}
    <span class="sep" aria-hidden="true"></span>
    <button type="button" onclick={() => zoomButton(0.7)} aria-label="Zoom in" title="Zoom in (Ctrl + wheel, pinch, Shift-drag a box)">+</button>
    <button type="button" onclick={() => zoomButton(1 / 0.7)} aria-label="Zoom out" title="Zoom out">−</button>
    <button type="button" onclick={autoScale} title="Whole view (double-click)">Auto scale</button>
    <label><input type="checkbox" bind:checked={markers} onchange={toggleMarkers} /> Markers</label>
    {#if full}
      <button type="button" class="close" bind:this={closeBtn} onclick={() => (full = false)} aria-label="Close the scope view">✕</button>
    {:else}
      <button type="button" class="fs" onclick={() => (full = true)} title="Fullscreen scope view">Fullscreen</button>
    {/if}
  </div>

  <div class="body">
    <div class="screen">
      {#if tab === 'transfer' && !transfers.length}
        <p class="empty">The transfer view compares channels: set <b>Channels</b> to 2 or more in the node’s parameters and wire CH2 (<code>in2</code>) after the block you want to measure, CH1 (<code>in</code>) before it.</p>
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="canvaswrap" bind:this={wrap} tabindex="0" role="application" data-hover={hoverText}
          aria-label="{tab} view of {nodeId}. Arrow keys pan, plus and minus zoom, 0 shows the whole view." onkeydown={onKey}>
          <canvas bind:this={canvas} style={full ? `max-width: calc((100vh - 14rem) * ${W / H})` : ''}
            onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={onUp}
            onpointerleave={() => { if (!drag) hover = null; }} ondblclick={autoScale}></canvas>
        </div>
        <p class="hover" aria-live="off">{hoverText || ' '}</p>
      {/if}
      <div class="scales">
        {#each scaleBoxes as s}
          <div class="box" style={s.color ? `border-color: ${s.color}66` : ''}><span class="k" style={s.color ? `color: ${s.color}` : ''}>{s.k}</span><span>{s.a}</span><span>{s.b}</span></div>
        {/each}
        {#if tab === 'time'}<div class="box" class:busy><span class="k">Acquisition</span><span class="acq">{busy ? 'scrolling' : 'stopped'}</span><span>noiseless bright · noisy dim</span></div>{/if}
        <div class="box"><span class="k">Display</span><span>{zoomed ? 'zoomed' : 'whole view'}</span><span>{tab === 'transfer' ? `${transfers.length} × CHk/CH1` : `${chans.length} ch`}</span></div>
      </div>
      <div class="legend">
        {#each chans as c, i}<span style="color: {CH_COLORS[i]}">■ {label(i)} <code>{c.port}</code></span>{/each}
      </div>
      {#if markers && mk.x1 !== null}
        <table class="mread" aria-label="Marker readout">
          <thead><tr><th scope="col"></th><th scope="col">X1 {fmtX(mk.x1)}</th><th scope="col">X2 {fmtX(mk.x2)}</th></tr></thead>
          <tbody>
            {#each valuesAt(mk.x1) as v, i}<tr><td style="color: {v.color}">{v.name}</td><td>{v.text}</td><td>{valuesAt(mk.x2)[i]?.text}</td></tr>{/each}
            <tr><td>ΔX</td><td colspan="2">{tab === 'time' ? `${(mk.x2 - mk.x1).toFixed(3)} UI${psUI ? ` = ${((mk.x2 - mk.x1) * psUI).toFixed(2)} ps` : ''}` : siu(mk.x2 - mk.x1, 'Hz')}</td></tr>
          </tbody>
        </table>
      {/if}
      {#if error}<p class="err" role="alert">{error}</p>{/if}
      <p class="hint">{full ? 'Wheel' : 'Ctrl + wheel'} or pinch to zoom, drag to pan, Shift-drag a box, double-click for the whole view.{tab === 'transfer' ? ' Transfer = CHk/CH1 from the noiseless spectra; the phase has the delay τ₀ removed.' : ''}</p>
    </div>

    <table class="results" aria-label="Channel measurements">
      <thead><tr><th scope="col">Measurement</th>{#each chans as _, i}<th scope="col" style="color: {CH_COLORS[i]}">{label(i)}</th>{/each}</tr></thead>
      <tbody>
        {#each rows as [k, vals]}<tr><td>{k}</td>{#each vals as v}<td class="num">{v}</td>{/each}</tr>{/each}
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
  .tabs { display: inline-flex; }
  .tabs button { border-radius: 0; margin-left: -1px; }
  .tabs button:first-child { border-radius: 4px 0 0 4px; margin-left: 0; }
  .tabs button:last-child { border-radius: 0 4px 4px 0; }
  .tabs button.on { background: #2b3550; border-color: #f6a03a; color: #f6c56b; position: relative; }
  .runstop { background: #2d4a2a !important; border-color: #4f7d48 !important; font-weight: 600; min-width: 4.6rem; }
  .runstop.running { background: #5a2226 !important; border-color: #a0434b !important; }
  .bar .close, .bar .fs { margin-left: auto; }
  .bar .close { font-size: 1rem; padding: 0.1rem 0.6rem; }
  .bar label { display: inline-flex; align-items: center; gap: 0.2rem; }
  .sep { width: 1px; height: 1.1rem; background: #39425a; margin: 0 0.2rem; }
  .body { display: flex; flex-direction: column; gap: 0.5rem; }
  .full .body { display: grid; grid-template-columns: minmax(0, 1fr) 22rem; align-items: start; }
  @media (max-width: 900px) { .full .body { grid-template-columns: minmax(0, 1fr); } }
  .canvaswrap { line-height: 0; border-radius: 4px; }
  canvas { width: 100%; height: auto; display: block; border-radius: 4px; touch-action: pan-y; }
  .full canvas { touch-action: none; margin: 0 auto; }
  .hover { margin: 0.15rem 0 0; min-height: 1.1em; font-size: 0.74rem; color: #d6dceb; font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { margin: 0; padding: 1.2rem; background: #000; border: 1px solid #2c3446; border-radius: 4px; color: #aab3c5; font-size: 0.85rem; }
  .scales { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); gap: 0.3rem; }
  .box { display: flex; flex-direction: column; background: #141925; border: 1px solid #2c3446; border-radius: 4px; padding: 0.2rem 0.4rem; font-size: 0.74rem; color: #d6dceb; font-variant-numeric: tabular-nums; min-width: 0; }
  .box .k { font-style: italic; font-weight: 600; color: #8a93a8; }
  .box.busy { border-color: #4f7d48; }
  .legend { display: flex; flex-wrap: wrap; gap: 0.2rem 0.9rem; font-size: 0.76rem; }
  .legend code { color: #aab3c5; }
  .mread { border-collapse: collapse; font-size: 0.76rem; font-variant-numeric: tabular-nums; }
  .mread th, .mread td { padding: 0.1rem 0.5rem; text-align: right; color: #d6dceb; border-bottom: 1px solid #1a1f2c; }
  .mread td:first-child { text-align: left; }
  .hint { font-size: 0.74rem; color: #8a93a8; margin: 0; }
  .err { color: #ffb4ab; font-size: 0.8rem; margin: 0; }
  .results { border-collapse: collapse; font-size: 0.8rem; width: 100%; background: #10131c; border: 1px solid #262c3d; border-radius: 4px; }
  .results th { text-align: left; color: #8a93a8; font-weight: 600; padding: 0.25rem 0.5rem; border-bottom: 1px solid #262c3d; }
  .results td { padding: 0.18rem 0.5rem; border-bottom: 1px solid #1a1f2c; color: #d6dceb; }
  .results td.num { text-align: right; color: #8cc8ff; font-variant-numeric: tabular-nums; }
</style>
