<script>
  /**
   * Poincaré sphere as an instrument screen, in the style of the eye-diagram scope
   * (ScopeEye.svelte, EyeThumb.svelte): black screen with a dotted graticule globe, the total
   * polarization over time colour-graded by how often it is hit (the scope's colour grade),
   * marker rings for the sources and a cross for the average; labels H/V, ±45°, R/L at the axis
   * ends. docs/model/poincare-analyzer.md.
   * report: the poincare_analyzer report { contributions, stokes, dop, trajectory }.
   * compact: node miniature (caption line, no readout boxes); otherwise the inspector panel
   * with readouts, a source table and drag/arrow-key rotation.
   */
  import { EYE_LUT, eyeIndex } from '../colormap.js';
  import PolarPanels from './PolarPanels.svelte';
  import { ellipse } from './polar.js';

  let { report, compact = false, label = 'Poincaré sphere', nodeId = '', full = $bindable(false), onopen = null } = $props();
  let canvas = $state();
  let closeBtn = $state();
  // Displayed canvas size [CSS px]: follows the node (resized nodes) and the fullscreen window.
  let cssW = $state(compact ? 220 : 400);
  let cssH = $state(compact ? 150 : 320);
  // Time cursor (scope view): sample index into the trajectory, `null` = none; playback.
  let cursor = $state(null);
  let playing = $state(false);
  let strip = $state();
  let stripW = $state(400);
  const traj = $derived(report?.trajectory);
  const nT = $derived(traj?.s1?.length ?? 0);
  const sps = $derived(traj?.sps ?? 8);
  $effect(() => {
    if (!playing || !nT) return;
    let raf = 0;
    let last = performance.now();
    // About 4 symbols per second: slow enough to follow each PAM-4 transition.
    const step = (now) => {
      const dt = (now - last) / 1000;
      last = now;
      cursor = ((cursor ?? 0) + dt * 4 * sps) % nT;
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  });
  $effect(() => {
    if (!strip) return;
    const ro = new ResizeObserver(([e]) => (stripW = Math.max(200, e.contentRect.width)));
    ro.observe(strip);
    return () => ro.disconnect();
  });
  /** Point of the trajectory at (fractional) sample i. */
  const at = (i) => {
    const k = Math.floor(i), u = i - k, k2 = Math.min(nT - 1, k + 1);
    const f = (a) => a[k] + u * (a[k2] - a[k]);
    return [f(traj.s1), f(traj.s2), f(traj.s3), f(traj.s0)];
  };
  let yaw = $state(-0.55); // rotation about s₃ [rad]
  let pitch = $state(0.32); // tilt toward the viewer [rad]
  // Marker colours as the scope's X/Y markers, then the palette of the plots.
  const COLORS = ['#ffd84d', '#5ce1ff', '#9bd94a', '#e86bd1', '#f6a03a', '#c9a0ff'];

  $effect(() => {
    if (!canvas) return;
    const ro = new ResizeObserver(([e]) => {
      cssW = Math.max(80, e.contentRect.width);
      cssH = Math.max(60, e.contentRect.height);
    });
    ro.observe(canvas);
    return () => ro.disconnect();
  });
  // Fullscreen: focus the close button, give the focus back when closing; Escape closes.
  let opener = null;
  let wasFull = false;
  $effect(() => {
    const f = full;
    if (f && !wasFull) {
      opener = document.activeElement;
      requestAnimationFrame(() => closeBtn?.focus());
    } else if (!f && wasFull) requestAnimationFrame(() => opener?.isConnected && opener.focus());
    wasFull = f;
  });

  /** Screen position of (s₁, s₂, s₃) and depth (> 0 = front half). */
  function project(p, r, cx, cy) {
    const [x, y, z] = p;
    const c = Math.cos(yaw), s = Math.sin(yaw);
    const x1 = x * c - y * s;
    const y1 = x * s + y * c;
    const cp = Math.cos(pitch), sp = Math.sin(pitch);
    return [cx + r * x1, cy - r * (z * cp - y1 * sp), -(y1 * cp + z * sp)];
  }

  function draw() {
    if (!canvas) return;
    // Oversampled on nodes: the canvas zoom of the graph magnifies them.
    const dpr = (window.devicePixelRatio || 1) * (compact ? 2 : 1);
    const w = Math.round(cssW), h = Math.round(cssH);
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const g = canvas.getContext('2d');
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.fillStyle = '#000';
    g.fillRect(0, 0, w, h);
    const r = 0.4 * Math.min(w, h), cx = w / 2, cy = h / 2;
    const lw = Math.max(1, Math.min(w, h) / 320);

    // Globe body: a faint limb so the sphere reads as a solid.
    const grad = g.createRadialGradient(cx - 0.35 * r, cy - 0.35 * r, 0.1 * r, cx, cy, r);
    grad.addColorStop(0, 'rgba(60, 72, 100, 0.22)');
    grad.addColorStop(1, 'rgba(20, 26, 40, 0.10)');
    g.fillStyle = grad;
    g.beginPath();
    g.arc(cx, cy, r, 0, 2 * Math.PI);
    g.fill();

    // Graticule: latitudes and longitudes every 30°, dotted as the scope's divisions; the
    // three principal great circles a little brighter; the back half dimmer.
    const path = (pts, front, back, dash, width = lw) => {
      g.lineWidth = width;
      g.setLineDash(dash);
      for (let i = 1; i < pts.length; i++) {
        const a = project(pts[i - 1], r, cx, cy), b = project(pts[i], r, cx, cy);
        g.strokeStyle = a[2] + b[2] > 0 ? front : back;
        g.beginPath();
        g.moveTo(a[0], a[1]);
        g.lineTo(b[0], b[1]);
        g.stroke();
      }
      g.setLineDash([]);
    };
    const ring = (f) => Array.from({ length: 97 }, (_, i) => f((i / 96) * 2 * Math.PI));
    const dot = [lw, 3 * lw];
    for (const lat of [-60, -30, 30, 60]) {
      const z = Math.sin((lat * Math.PI) / 180), q = Math.cos((lat * Math.PI) / 180);
      path(ring((t) => [q * Math.cos(t), q * Math.sin(t), z]), 'rgba(170,170,170,0.30)', 'rgba(170,170,170,0.10)', dot);
    }
    for (const lon of [30, 60, 120, 150]) {
      const a = (lon * Math.PI) / 180;
      path(ring((t) => [Math.cos(a) * Math.cos(t), Math.sin(a) * Math.cos(t), Math.sin(t)]), 'rgba(170,170,170,0.30)', 'rgba(170,170,170,0.10)', dot);
    }
    path(ring((t) => [Math.cos(t), Math.sin(t), 0]), 'rgba(190,190,190,0.55)', 'rgba(190,190,190,0.18)', []);
    path(ring((t) => [Math.cos(t), 0, Math.sin(t)]), 'rgba(190,190,190,0.40)', 'rgba(190,190,190,0.14)', []);
    path(ring((t) => [0, Math.cos(t), Math.sin(t)]), 'rgba(190,190,190,0.40)', 'rgba(190,190,190,0.14)', []);
    // Outline (limb).
    g.strokeStyle = 'rgba(190,190,190,0.55)';
    g.lineWidth = lw;
    g.beginPath();
    g.arc(cx, cy, r, 0, 2 * Math.PI);
    g.stroke();

    // Axes through the centre with tick labels at the poles of each axis.
    const axes = [[[1, 0, 0], 'H', 'V'], [[0, 1, 0], '+45°', '−45°'], [[0, 0, 1], 'R', 'L']];
    g.font = `${Math.min(14, Math.max(9, Math.round(Math.min(w, h) / 40)))}px ui-monospace, SFMono-Regular, Menlo, monospace`;
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    for (const [a, plus, minus] of axes) {
      path([a.map((v) => -v), a], 'rgba(255,255,255,0.35)', 'rgba(255,255,255,0.12)', [3 * lw, 3 * lw]);
      for (const [sgn, lab] of [[1, plus], [-1, minus]]) {
        const [x, y, d] = project(a.map((v) => v * sgn * 1.13), r, cx, cy);
        g.fillStyle = d > 0 ? '#aab3c5' : '#5b6478';
        g.fillText(lab, x, y);
      }
    }

    if (!report) return;

    // Total polarization over time as a persistence trace, colour-graded like the eye diagram:
    // the path through consecutive samples is rasterized into a hit histogram (each segment
    // drawn with a soft 1-px brush, so time spent at a state counts and transitions show as
    // paths), then mapped through the scope's colour table. The back half is dimmed.
    const t = report.trajectory;
    if (t?.s1?.length > 1) {
      const W = Math.round(w * dpr), H = Math.round(h * dpr);
      const hist = new Float32Array(W * H);
      const front = new Float32Array(W * H);
      const R = Math.max(1, 1.7 * dpr * lw); // brush radius [device px]
      const ri = Math.ceil(R + 1);
      const splat = (x, y, f, wgt) => {
        const x0 = Math.floor(x), y0 = Math.floor(y);
        for (let dy = -ri; dy <= ri; dy++) {
          const Y = y0 + dy;
          if (Y < 0 || Y >= H) continue;
          for (let dx = -ri; dx <= ri; dx++) {
            const X = x0 + dx;
            if (X < 0 || X >= W) continue;
            const d2 = (X + 0.5 - x) ** 2 + (Y + 0.5 - y) ** 2;
            if (d2 > R * R) continue;
            const a = wgt * (1 - Math.sqrt(d2) / (R + 0.5));
            const k = Y * W + X;
            hist[k] += a;
            if (f) front[k] += a;
          }
        }
      };
      let prev = null;
      for (let i = 0; i < t.s1.length; i++) {
        const p = project([t.s1[i], t.s2[i], t.s3[i]], r, cx, cy);
        const q = [p[0] * dpr, p[1] * dpr, p[2]];
        if (prev) {
          // Equal weight per unit time: a segment's weight is spread over its length, so fast
          // transitions are faint and dwell states bright, as on a scope.
          const len = Math.hypot(q[0] - prev[0], q[1] - prev[1]);
          const steps = Math.max(1, Math.ceil(len / (0.6 * R)));
          for (let k = 0; k < steps; k++) {
            const u = (k + 0.5) / steps;
            splat(prev[0] + u * (q[0] - prev[0]), prev[1] + u * (q[1] - prev[1]), prev[2] + u * (q[2] - prev[2]) > 0, 1 / steps);
          }
        }
        prev = q;
      }
      // Display gain: the brightest 0.5 % of hit pixels saturate (a scope's persistence scale).
      const vals = [];
      for (let k = 0; k < hist.length; k++) if (hist[k] > 0) vals.push(hist[k]);
      vals.sort((a, b) => a - b);
      const top = vals.length ? vals[Math.min(vals.length - 1, Math.floor(0.995 * vals.length))] : 1;
      const off = document.createElement('canvas');
      off.width = W;
      off.height = H;
      const og = off.getContext('2d');
      const img = og.createImageData(W, H);
      for (let k = 0; k < W * H; k++) {
        const v = hist[k];
        if (!v) continue;
        const ci = eyeIndex((1000 * Math.min(v, top)) / top, 1000);
        const o = k * 4;
        img.data[o] = EYE_LUT[ci * 3];
        img.data[o + 1] = EYE_LUT[ci * 3 + 1];
        img.data[o + 2] = EYE_LUT[ci * 3 + 2];
        // Opacity rises with the hits; points on the back half are dimmed.
        const a = Math.min(1, 0.35 + 0.65 * Math.sqrt(v / top));
        img.data[o + 3] = Math.round(255 * a * (front[k] >= 0.5 * v ? 1 : 0.35));
      }
      og.putImageData(img, 0, 0);
      g.setTransform(1, 0, 0, 1, 0, 0);
      // Phosphor glow under the crisp trace.
      g.save();
      g.filter = `blur(${Math.max(2, Math.round(3 * dpr * lw))}px)`;
      g.globalAlpha = 0.7;
      g.globalCompositeOperation = 'lighter';
      g.drawImage(off, 0, 0);
      g.restore();
      g.drawImage(off, 0, 0);
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
    }

    // PMD: the output state across the signal band (blue = −baud/2 … red = +baud/2 around the
    // carrier) and the principal-state axis it turns around.
    (report.contributions ?? []).forEach((c, i) => {
      const sw = c.pmd_sweep;
      if (!sw?.stokes?.length) return;
      if (c.psp) {
        const a = project(c.psp, r, cx, cy), b = project(c.psp.map((v) => -v), r, cx, cy);
        g.save();
        g.strokeStyle = 'rgba(155, 217, 74, 0.85)';
        g.lineWidth = 1.4 * lw;
        g.setLineDash([5 * lw, 3 * lw]);
        g.beginPath();
        g.moveTo(b[0], b[1]);
        g.lineTo(a[0], a[1]);
        g.stroke();
        g.restore();
        if (!compact) {
          g.fillStyle = '#9bd94a';
          g.textAlign = 'center';
          g.fillText(i === 0 ? 'PSP' : `PSP ${c.source}`, a[0] + 14 * Math.sign(a[0] - cx || 1), a[1] - 10);
        }
      }
      const n = sw.stokes.length;
      for (let k = 1; k < n; k++) {
        const p0 = project(sw.stokes[k - 1], r, cx, cy), p1 = project(sw.stokes[k], r, cx, cy);
        const u = k / (n - 1);
        g.strokeStyle = `hsla(${240 - 240 * u}, 90%, 60%, ${p0[2] + p1[2] > 0 ? 1 : 0.45})`;
        g.lineWidth = (compact ? 1.6 : 2.6) * lw;
        g.beginPath();
        g.moveTo(p0[0], p0[1]);
        g.lineTo(p1[0], p1[1]);
        g.stroke();
      }
    });

    // Time cursor: the state now (white dot) and the last symbol (fading comet tail).
    if (cursor !== null && nT > 1) {
      const tail = Math.min(nT - 1, sps);
      for (let j = tail; j >= 0; j -= 0.5) {
        const i = cursor - j;
        if (i < 0) continue;
        const p = at(i);
        const [x, y, d] = project(p, r, cx, cy);
        const a = 1 - j / (tail + 1);
        g.fillStyle = `rgba(255, 255, 255, ${(d > 0 ? 0.9 : 0.4) * a * a})`;
        g.beginPath();
        g.arc(x, y, (j === 0 ? 5 : 2.2) * Math.max(1, lw), 0, 2 * Math.PI);
        g.fill();
      }
    }

    // Sources: marker rings with their node id; the average of all light: a white cross.
    g.textAlign = 'left';
    (report.contributions ?? []).forEach((c, i) => {
      const [x, y, d] = project(c.stokes, r, cx, cy);
      const col = COLORS[i % COLORS.length];
      g.globalAlpha = d > 0 ? 1 : 0.5;
      g.strokeStyle = col;
      g.lineWidth = 1.6 * lw;
      g.beginPath();
      g.arc(x, y, compact ? 4 : Math.min(11, Math.max(6, 0.025 * r)), 0, 2 * Math.PI);
      g.stroke();
      if (!compact) {
        // Label toward the centre of the screen, so it does not cover the axis labels outside.
        const dx = cx - x, dy = cy - y, n = Math.hypot(dx, dy) || 1;
        g.fillStyle = col;
        g.textAlign = dx >= 0 ? 'left' : 'right';
        g.fillText(c.source, x + (dx / n) * 16 + (dx >= 0 ? 3 : -3), y + (dy / n) * 16 - 10);
      }
      g.globalAlpha = 1;
    });
    if (report.stokes) {
      const [x, y] = project(report.stokes, r, cx, cy);
      const k = compact ? 4 : Math.min(10, Math.max(6, 0.02 * r));
      g.strokeStyle = '#ffffff';
      g.lineWidth = 1.4 * lw;
      g.beginPath();
      g.moveTo(x - k, y);
      g.lineTo(x + k, y);
      g.moveTo(x, y - k);
      g.lineTo(x, y + k);
      g.stroke();
    }

    // Fullscreen: polarization-ellipse inset (bottom left), the field's path in the x–y plane for
    // every source (solid) and for the polarized part of all light (white dashed, size = DOP).
    if (full && (report.contributions ?? []).length) {
      const S = Math.min(0.26 * Math.min(w, h), 220), pad = 10;
      const x0 = pad, y0 = h - S - pad, ecx = x0 + S / 2, ecy = y0 + S / 2 + 6, er = 0.36 * S;
      g.fillStyle = 'rgba(5, 7, 10, 0.92)';
      g.strokeStyle = '#3a4256';
      g.lineWidth = 1;
      g.fillRect(x0, y0, S, S);
      g.strokeRect(x0 + 0.5, y0 + 0.5, S - 1, S - 1);
      g.strokeStyle = 'rgba(190,190,190,0.35)';
      g.setLineDash([lw, 3 * lw]);
      g.beginPath();
      g.moveTo(ecx - 1.1 * er, ecy); g.lineTo(ecx + 1.1 * er, ecy);
      g.moveTo(ecx, ecy - 1.1 * er); g.lineTo(ecx, ecy + 1.1 * er);
      g.stroke();
      g.setLineDash([]);
      const fs = Math.max(9, Math.min(12, Math.round(S / 18)));
      g.font = `${fs}px ui-monospace, SFMono-Regular, Menlo, monospace`;
      g.fillStyle = '#c9d1e0';
      g.textAlign = 'left';
      g.textBaseline = 'top';
      g.fillText('Polarization ellipse', x0 + 6, y0 + 5);
      g.fillStyle = '#8a93a8';
      g.textBaseline = 'middle';
      g.fillText('H', ecx + 1.12 * er, ecy);
      g.textAlign = 'center';
      g.fillText('V', ecx, ecy - 1.2 * er);
      const drawEll = (s, size, col, dash) => {
        const { psi, chi } = ellipse(s);
        g.strokeStyle = col;
        g.lineWidth = 1.6 * lw;
        g.setLineDash(dash);
        g.beginPath();
        for (let k = 0; k <= 96; k++) {
          const p = (k / 96) * 2 * Math.PI;
          const u = size * Math.cos(chi) * Math.cos(p), v = size * Math.sin(chi) * Math.sin(p);
          const X = ecx + er * (u * Math.cos(psi) - v * Math.sin(psi)), Y = ecy - er * (u * Math.sin(psi) + v * Math.cos(psi));
          k ? g.lineTo(X, Y) : g.moveTo(X, Y);
        }
        g.stroke();
        g.setLineDash([]);
      };
      report.contributions.forEach((c, i) => drawEll(c.stokes, 1, COLORS[i % COLORS.length], []));
      if (report.stokes && report.dop > 0.02) drawEll(report.stokes, report.dop, '#ffffff', [4, 3]);
    }
  }

  $effect(() => {
    void report; void yaw; void pitch; void cssW; void cssH; void full; void cursor;
    draw();
  });

  let drag = null;
  function down(e) {
    if (compact) return;
    drag = { x: e.clientX, y: e.clientY, yaw, pitch };
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }
  function move(e) {
    if (!drag) return;
    yaw = drag.yaw + (e.clientX - drag.x) * 0.01;
    pitch = Math.max(-1.5, Math.min(1.5, drag.pitch + (e.clientY - drag.y) * 0.01));
  }
  function key(e) {
    if (compact) return;
    const d = { ArrowLeft: [-0.1, 0], ArrowRight: [0.1, 0], ArrowUp: [0, -0.1], ArrowDown: [0, 0.1] }[e.key];
    if (!d) return;
    e.preventDefault();
    yaw += d[0];
    pitch = Math.max(-1.5, Math.min(1.5, pitch + d[1]));
  }
  const f3 = (v) => (v === undefined || v === null ? '—' : (Math.abs(v) < 5e-4 ? 0 : v).toFixed(3));
  const dbm = (w) => (w > 0 ? `${(10 * Math.log10(w / 1e-3)).toFixed(2)} dBm` : '—');
  const hasDgd = $derived((report?.contributions ?? []).some((c) => typeof c.dgd === 'number'));
  const desc = $derived(report
    ? `${label}: DOP ${f3(report.dop)}, average s = (${(report.stokes ?? []).map(f3).join(', ')}); ${(report.contributions ?? []).length} source(s)`
    : `${label}: no result yet`);
</script>

<svelte:window onkeydown={(e) => full && e.key === 'Escape' && (full = false)} />

{#if compact}
  <div class="thumb">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="screen" ondblclick={(e) => { if (onopen) { e.stopPropagation(); onopen(); } }}>
      <canvas bind:this={canvas} class="sphere small" role="img" aria-label={desc}></canvas>
    </div>
    <div class="cap">
      <span>DOP {f3(report?.dop)} · s ({(report?.stokes ?? []).map((v) => f3(v)).join(' ')})</span>
      {#if onopen}
        <button type="button" class="open nodrag" onclick={(e) => { e.stopPropagation(); onopen(); }}
          title="Open the Poincaré sphere fullscreen (or double-click it)">↗ Scope</button>
      {/if}
    </div>
  </div>
{:else}
  <div class="scope" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined}
    aria-label={full ? `Poincaré sphere ${nodeId}` : undefined}>
    <div class="bar">
      <span class="title">Poincaré sphere{full && nodeId ? ` “${nodeId}”` : ''}</span><span class="hint">drag or arrow keys to rotate</span>
      <button type="button" class="push runstop" class:running={playing} onclick={() => { playing = !playing; if (playing && cursor === null) cursor = 0; }}
        title="Play the polarization over time: a dot runs along the trajectory, linked to the time strip">{playing ? '■ Stop' : '▶ Play'}</button>
      <button type="button" onclick={() => { yaw = -0.55; pitch = 0.32; }}>Reset view</button>
      {#if full}
        <button type="button" class="close" bind:this={closeBtn} onclick={() => (full = false)} aria-label="Close the fullscreen view">✕</button>
      {:else}
        <button type="button" onclick={() => (full = true)} title="Fullscreen Poincaré sphere">Fullscreen</button>
      {/if}
    </div>
    <div class="body">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="screen big">
        <canvas bind:this={canvas} class="sphere interactive" role="img" aria-label={desc} tabindex="0"
          onpointerdown={down} onpointermove={move} onpointerup={() => (drag = null)} onkeydown={key}></canvas>
      </div>
      {#if nT > 1}
        {@const W = stripW}
        {@const H = full ? 190 : 140}
        {@const x = (i) => 34 + ((W - 44) * i) / (nT - 1)}
        {@const y = (v) => 10 + ((H - 34) * (1 - v)) / 2}
        {@const pmax = Math.max(...traj.s0)}
        {@const stepS = [1, 2, 4, 8, 16, 32, 64, 128].find((q) => ((W - 44) * q * sps) / (nT - 1) >= 40) ?? 256}
        {@const line = (arr, f = (v) => v) => arr.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(f(v)).toFixed(1)}`).join('')}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="strip" bind:this={strip}
          onpointermove={(e) => { if (playing) return; const b = e.currentTarget.getBoundingClientRect(); const i = ((e.clientX - b.left - 34) / (W - 44)) * (nT - 1); cursor = Math.max(0, Math.min(nT - 1, i)); }}
          onpointerleave={() => { if (!playing) cursor = null; }}>
          <svg width={W} height={H} role="img" aria-label="Stokes parameters s1, s2, s3 and the total power over time">
            <rect x="34" y="10" width={W - 44} height={H - 34} class="scr" />
            {#each [-1, -0.5, 0, 0.5, 1] as v}
              <line x1="34" x2={W - 10} y1={y(v)} y2={y(v)} class={v === 0 ? 'ax' : 'gr'} />
              <text x="30" y={y(v) + 3} class="tl" text-anchor="end">{v}</text>
            {/each}
            {#each Array.from({ length: Math.floor((nT - 1) / sps / stepS) + 1 }, (_, k) => k * stepS).filter((q) => x(q * sps) < W - 60) as sym}
              <line x1={x(sym * sps)} x2={x(sym * sps)} y1="10" y2={H - 24} class="gr" />
              <text x={x(sym * sps)} y={H - 10} class="tl" text-anchor="middle">{sym}</text>
            {/each}
            <path d={line(traj.s0, (v) => 2 * v / pmax - 1)} class="p0" />
            <path d={line(traj.s1)} class="c1" /><path d={line(traj.s2)} class="c2" /><path d={line(traj.s3)} class="c3" />
            {#if cursor !== null}<line x1={x(cursor)} x2={x(cursor)} y1="10" y2={H - 24} class="cur" />{/if}
            <text x={W - 10} y={H - 10} class="tl" text-anchor="end">symbols</text>
          </svg>
          <div class="legend">
            <span class="c1">s₁ (H − V)</span><span class="c2">s₂ (+45° − −45°)</span><span class="c3">s₃ (R − L)</span><span class="p0">total power (relative)</span>
            {#if cursor !== null}{@const p = at(cursor)}<span class="now">symbol {(cursor / sps).toFixed(1)}: s = ({p[0].toFixed(2)}, {p[1].toFixed(2)}, {p[2].toFixed(2)})</span>{/if}
          </div>
        </div>
      {/if}
      <div class="side">
        <div class="scales">
          <div class="box"><span class="k">DOP</span>{f3(report?.dop)}</div>
          <div class="box"><span class="k">s₁</span>{f3(report?.stokes?.[0])}</div>
          <div class="box"><span class="k">s₂</span>{f3(report?.stokes?.[1])}</div>
          <div class="box"><span class="k">s₃</span>{f3(report?.stokes?.[2])}</div>
          {#if hasDgd}{@const d = report.contributions.find((c) => typeof c.dgd === 'number')}<div class="box dgdbox"><span class="k">DGD (PMD)</span>{(d.dgd * 1e12).toFixed(2)} ps</div>{/if}
        </div>
        <table class="results">
          <thead><tr><th>Source</th><th>Power</th><th>s₁</th><th>s₂</th><th>s₃</th><th>DOP</th>{#if hasDgd}<th>DGD</th>{/if}</tr></thead>
          <tbody>
            {#each report?.contributions ?? [] as c, i}
              <tr><td><span class="sw" style="border-color: {COLORS[i % COLORS.length]}"></span>{c.source}</td><td class="num">{dbm(c.average_power)}</td>{#each c.stokes as v}<td class="num">{f3(v)}</td>{/each}<td class="num">{f3(c.dop)}</td>{#if hasDgd}<td class="num dgd">{c.dgd === null || c.dgd === undefined ? '—' : `${(c.dgd * 1e12).toFixed(2)} ps`}</td>{/if}</tr>
            {/each}
            <tr class="tot"><td>× all light</td><td class="num">{dbm(report?.average_power)}</td>{#each report?.stokes ?? [] as v}<td class="num">{f3(v)}</td>{/each}<td class="num">{f3(report?.dop)}</td>{#if hasDgd}<td></td>{/if}</tr>
          </tbody>
        </table>
        {#if full}<PolarPanels {report} colors={COLORS} />{/if}
        <div class="explain">
          <p><b>What the trace means.</b> Each point is the polarization of <i>all</i> light at one instant. With several sources it is their power-weighted mix: two lasers on H and V give s₁ = (P<sub>H</sub> − P<sub>V</sub>)/(P<sub>H</sub> + P<sub>V</sub>), so the state slides along the line between them as the two PAM-4 streams change level (bright spots: the level combinations; faint lines: the transitions). A slow polarimeter averages this to the × (here the centre: DOP 0). ▶ Play runs a dot along it; move over the time strip to see a moment.</p>
          <p><b>Sphere:</b> rings = the sources, × = the average of all light. Linear states lie on the equator (H/V, ±45°), circular ones at the poles (R/L); partially polarized light inside, at the distance DOP.</p>
          {#if full}<p><b>Ellipse</b> (bottom left): the path of the field in the plane across the fiber — a line for linear, a circle for circular light. <b>Angle sweep:</b> how much of each source an ideal PBS placed here passes with its axis at θ; the gap between the curves is the crosstalk, the orange line the best angle. <b>Random fiber rotation:</b> the same crosstalk when the fiber turns the polarization at random and the demux does not follow — why polmux receivers need polarization tracking.</p>{/if}
          {#if hasDgd}<p><b>PMD</b> (polarization-mode dispersion): the coloured arc is the output polarization across the signal's spectrum, from blue (−½ symbol rate) to red (+½ symbol rate). It turns around the green dashed axis, the principal states of polarization (PSP), by DGD × 2π × frequency: the longer the arc, the larger the DGD. Light launched on a PSP does not move and sees no PMD; light halfway between them splits into two copies that arrive DGD apart.</p>{/if}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .thumb { margin-top: 0.35rem; }
  .screen { padding: 3px; background: #05070a; border: 1px solid #3a4256; border-radius: 4px; line-height: 0; }
  canvas { display: block; width: 100%; background: #000; border-radius: 2px; }
  canvas.small { aspect-ratio: 3 / 2; height: auto; }
  canvas.interactive { aspect-ratio: 5 / 4; height: auto; }
  .open { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.35rem; font-size: 0.62rem; cursor: pointer; flex: none; }
  .open:hover { border-color: #f6a03a; }
  .open:focus-visible { outline: 2px solid #f6a03a; }
  .body, .side { display: flex; flex-direction: column; gap: 0.45rem; }
  .scope.full { position: fixed; inset: 0; z-index: 1000; border-radius: 0; border: none; padding: 0.6rem 0.9rem; overflow: auto; background: #07090d; }
  .full .body { display: grid; grid-template-columns: minmax(0, 1fr) 24rem; align-items: start; }
  @media (max-width: 900px) { .full .body { grid-template-columns: minmax(0, 1fr); } }
  .full canvas.interactive { aspect-ratio: auto; height: calc(100vh - 19rem); min-height: 320px; }
  .full .body > .screen, .full .body > .strip { grid-column: 1; }
  .full .side { grid-column: 2; grid-row: 1 / span 2; }
  @media (max-width: 900px) { .full canvas.interactive { height: 70vh; } }
  .full .scales { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .cap { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; margin-top: 0.2rem; font-size: 0.62rem; color: #8a93a8; font-variant-numeric: tabular-nums; }
  .scope { background: #0b0e14; border: 1px solid #262c3d; border-radius: 8px; padding: 0.5rem; display: flex; flex-direction: column; gap: 0.45rem; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; font-size: 0.8rem; color: #c9d1e0; }
  .bar .title { font-weight: 600; font-size: 0.95rem; }
  .bar .push { margin-left: auto; }
  .bar .close { font-size: 1rem; padding: 0.1rem 0.6rem; }
  .bar button { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.5rem; font-size: 0.8rem; cursor: pointer; }
  .bar button:focus-visible, .sphere:focus-visible { outline: 2px solid #f6a03a; outline-offset: 1px; }
  .interactive { cursor: grab; touch-action: none; }
  .scales { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.3rem; }
  .box { display: flex; flex-direction: column; background: #141925; border: 1px solid #2c3446; border-radius: 4px; padding: 0.2rem 0.4rem; font-size: 0.74rem; color: #d6dceb; font-variant-numeric: tabular-nums; min-width: 0; }
  .box .k { font-style: italic; font-weight: 600; color: #8a93a8; }
  .hint { font-size: 0.74rem; color: #8a93a8; margin: 0; }
  .results { border-collapse: collapse; font-size: 0.8rem; width: 100%; background: #10131c; border: 1px solid #262c3d; border-radius: 4px; }
  .results th { text-align: left; color: #8a93a8; font-weight: 600; padding: 0.25rem 0.35rem; border-bottom: 1px solid #262c3d; }
  .results td { padding: 0.18rem 0.35rem; border-bottom: 1px solid #1a1f2c; color: #d6dceb; }
  .results td.num { white-space: nowrap; }
  .side { min-width: 0; overflow-x: auto; }
  .results td.num { text-align: right; color: #8cc8ff; font-variant-numeric: tabular-nums; }
  .results tr.tot td { font-weight: 600; }
  .strip { background: #05070a; border: 1px solid #3a4256; border-radius: 4px; padding: 2px; }
  .strip svg { display: block; }
  .strip .scr { fill: #000; }
  .strip .gr { stroke: rgba(170,170,170,0.25); stroke-dasharray: 1 3; }
  .strip .ax { stroke: rgba(190,190,190,0.45); }
  .strip .tl { fill: #8a93a8; font: 10px ui-monospace, monospace; }
  .strip path { fill: none; stroke-width: 1.3; }
  .strip path.c1, .legend .c1 { stroke: #ffd84d; color: #ffd84d; }
  .strip path.c2, .legend .c2 { stroke: #5ce1ff; color: #5ce1ff; }
  .strip path.c3, .legend .c3 { stroke: #e86bd1; color: #e86bd1; }
  .strip path.p0, .legend .p0 { stroke: #5b6478; color: #8a93a8; stroke-dasharray: 3 2; }
  .strip .cur { stroke: #fff; stroke-width: 1.2; }
  .legend { display: flex; flex-wrap: wrap; gap: 0.2rem 0.9rem; font-size: 0.72rem; padding: 0.15rem 0.3rem; }
  .legend .now { color: #e6ebf5; margin-left: auto; font-variant-numeric: tabular-nums; }
  .explain { font-size: 0.76rem; color: #aab3c5; display: flex; flex-direction: column; gap: 0.3rem; }
  .explain p { margin: 0; }
  .explain b { color: #d6dceb; }
  .runstop { background: #2d4a2a !important; border-color: #4f7d48 !important; font-weight: 600; }
  .runstop.running { background: #5a2226 !important; border-color: #a0434b !important; }
  .sw { display: inline-block; width: 0.55rem; height: 0.55rem; border: 2px solid; border-radius: 50%; margin-right: 0.35rem; vertical-align: -1px; }
</style>
