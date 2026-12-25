<script>
  /**
   * Constellation diagram of a coherent receiver (coherent_receiver report), in the style of the
   * eye-diagram scope: the received symbols after the DSP as a colour-graded density (how often
   * each point of the I/Q plane is hit), the ideal constellation points as crosses, a dotted
   * graticule. Compact: node miniature; otherwise the inspector screen with results, fullscreen.
   */
  import { EYE_LUT, eyeIndex } from '../colormap.js';

  let { report, compact = false, nodeId = '', full = $bindable(false), onopen = null } = $props();
  let canvas = $state();
  let closeBtn = $state();
  let convCanvas = $state();
  // Dual polarization: which polarization the screen shows.
  let pol = $state('x');
  const dual = $derived(!!report?.density_y);
  let cssW = $state(compact ? 200 : 380);
  $effect(() => {
    if (!canvas) return;
    const ro = new ResizeObserver(([e]) => (cssW = Math.max(80, e.contentRect.width)));
    ro.observe(canvas);
    return () => ro.disconnect();
  });
  $effect(() => {
    if (full) requestAnimationFrame(() => closeBtn?.focus());
  });

  function draw() {
    if (!canvas || !report?.density) return;
    const nb = report.density_bins, ext = report.density_extent;
    const dpr = (window.devicePixelRatio || 1) * (compact ? 2 : 1);
    const w = Math.round(cssW);
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(w * dpr);
    const g = canvas.getContext('2d');
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.fillStyle = '#000';
    g.fillRect(0, 0, canvas.width, canvas.height);
    // Density: nb × nb cells, colour table of the eye scope, scaled to the 99.5 % quantile.
    const d = dual && pol === 'y' ? report.density_y : report.density;
    const nz = d.filter((x) => x > 0).sort((a, b) => a - b);
    const top = nz.length ? nz[Math.min(nz.length - 1, Math.floor(0.995 * nz.length))] : 1;
    const off = document.createElement('canvas');
    off.width = nb;
    off.height = nb;
    const og = off.getContext('2d');
    const img = og.createImageData(nb, nb);
    for (let k = 0; k < nb * nb; k++) {
      if (!d[k]) continue;
      const ci = eyeIndex((1000 * Math.min(d[k], top)) / top, 1000);
      img.data[4 * k] = EYE_LUT[ci * 3];
      img.data[4 * k + 1] = EYE_LUT[ci * 3 + 1];
      img.data[4 * k + 2] = EYE_LUT[ci * 3 + 2];
      img.data[4 * k + 3] = 255;
    }
    og.putImageData(img, 0, 0);
    g.imageSmoothingEnabled = !compact;
    g.drawImage(off, 0, 0, canvas.width, canvas.height);
    // Graticule: axes and a dotted grid every 0.5 (unit mean symbol energy).
    const S = canvas.width;
    const px = (v) => ((v + ext) / (2 * ext)) * S;
    const py = (v) => ((ext - v) / (2 * ext)) * S;
    const lw = Math.max(1, S / 400);
    g.lineWidth = lw;
    g.strokeStyle = 'rgba(170,170,170,0.28)';
    g.setLineDash([lw, 3 * lw]);
    for (let v = -1.5; v <= 1.5 + 1e-9; v += 0.5) {
      g.beginPath(); g.moveTo(px(v), 0); g.lineTo(px(v), S); g.stroke();
      g.beginPath(); g.moveTo(0, py(v)); g.lineTo(S, py(v)); g.stroke();
    }
    g.setLineDash([]);
    g.strokeStyle = 'rgba(190,190,190,0.55)';
    g.beginPath(); g.moveTo(px(0), 0); g.lineTo(px(0), S); g.moveTo(0, py(0)); g.lineTo(S, py(0)); g.stroke();
    // Ideal points.
    const k = Math.max(3, S / 70);
    g.strokeStyle = 'rgba(92, 225, 255, 0.9)';
    g.lineWidth = 1.2 * lw;
    for (const [x, y] of report.constellation ?? []) {
      g.beginPath();
      g.moveTo(px(x) - k, py(y)); g.lineTo(px(x) + k, py(y));
      g.moveTo(px(x), py(y) - k); g.lineTo(px(x), py(y) + k);
      g.stroke();
    }
    if (!compact) {
      g.fillStyle = '#aab3c5';
      g.font = `${Math.round(Math.max(10, S / 45))}px ui-monospace, monospace`;
      g.fillText('I', S - 2.5 * k, py(0) - k);
      g.fillText('Q', px(0) + k, 2.5 * k);
    }
  }
  $effect(() => {
    void report; void cssW; void full; void pol;
    draw();
  });

  /** MIMO convergence (dual polarization): the CMA/RDE error per block of symbols, in dB. */
  function drawConv() {
    const c = report?.mimo?.convergence_db;
    if (!convCanvas || !c?.length) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(convCanvas.clientWidth * dpr), h = Math.round(convCanvas.clientHeight * dpr);
    if (!w || !h) return;
    convCanvas.width = w;
    convCanvas.height = h;
    const g = convCanvas.getContext('2d');
    g.fillStyle = '#05070a';
    g.fillRect(0, 0, w, h);
    const lo = Math.min(...c), hi = Math.max(...c);
    const span = Math.max(1, hi - lo);
    const pad = 6 * dpr;
    g.strokeStyle = 'rgba(170,170,170,0.25)';
    g.lineWidth = dpr;
    for (let k = 0; k <= 4; k++) {
      const y = pad + ((h - 2 * pad) * k) / 4;
      g.beginPath(); g.moveTo(pad, y); g.lineTo(w - pad, y); g.stroke();
    }
    // Pass boundaries.
    const perPass = c.length / (report.mimo.passes * (report.mimo.singularity_fixed ? 2 : 1));
    g.strokeStyle = 'rgba(246,160,58,0.35)';
    for (let k = perPass; k < c.length - 0.5; k += perPass) {
      const x = pad + ((w - 2 * pad) * k) / c.length;
      g.beginPath(); g.moveTo(x, pad); g.lineTo(x, h - pad); g.stroke();
    }
    g.strokeStyle = '#5ce1ff';
    g.lineWidth = 1.5 * dpr;
    g.beginPath();
    c.forEach((v, i) => {
      const x = pad + ((w - 2 * pad) * (i + 0.5)) / c.length;
      const y = pad + ((h - 2 * pad) * (hi - v)) / span;
      if (i) g.lineTo(x, y); else g.moveTo(x, y);
    });
    g.stroke();
  }
  $effect(() => {
    void report; void full;
    requestAnimationFrame(drawConv);
  });

  const sci = (x) => (x === null || x === undefined ? '—' : x === 0 ? '0' : x.toExponential(1));
  const f2 = (x, d = 2) => (x === null || x === undefined || !isFinite(x) ? '—' : x.toFixed(d));
  const desc = $derived(report ? `Constellation of ${nodeId}: ${report.format}, BER ${sci(report.ber)}, SNR ${f2(report.snr_db, 1)} dB` : 'no result yet');
</script>

<svelte:window onkeydown={(e) => full && e.key === 'Escape' && (full = false)} />

{#if compact}
  <div class="thumb">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="screen" ondblclick={(e) => { if (onopen) { e.stopPropagation(); onopen(); } }}>
      <canvas bind:this={canvas} class="iq small" role="img" aria-label={desc}></canvas>
    </div>
    <div class="cap">
      <span>{report?.format ?? ''} · EVM {f2(report?.evm_percent, 1)} %</span>
      {#if onopen}<button type="button" class="open nodrag" onclick={(e) => { e.stopPropagation(); onopen(); }} title="Open the constellation fullscreen (or double-click it)">↗ Scope</button>{/if}
    </div>
  </div>
{:else if report}
  <div class="cons" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined} aria-label={full ? `Constellation ${nodeId}` : undefined}>
    <div class="bar">
      <span class="title">Constellation{nodeId ? ` “${nodeId}”` : ''}</span>
      <span class="hint">{report.format} after the DSP · {report.symbols} symbols{dual ? ' per polarization' : ''} · crosses: ideal points</span>
      {#if dual}
        <span class="pols" role="group" aria-label="Polarization">
          <button type="button" class="pol" class:on={pol === 'x'} onclick={() => (pol = 'x')}>X</button>
          <button type="button" class="pol" class:on={pol === 'y'} onclick={() => (pol = 'y')}>Y</button>
        </span>
      {/if}
      {#if full}
        <button type="button" class="close" bind:this={closeBtn} onclick={() => (full = false)} aria-label="Close the fullscreen view">✕</button>
      {:else}
        <button type="button" class="open2" onclick={() => (full = true)}>Fullscreen</button>
      {/if}
    </div>
    <div class="body">
      <div class="screen big"><canvas bind:this={canvas} class="iq" role="img" aria-label={desc}></canvas></div>
      <table class="results">
        <tbody>
          <tr><td>BER (counted)</td><td class="num">{sci(report.ber)} <span class="dim">({report.bit_errors} errors)</span></td></tr>
          {#if dual}
            {#each report.per_polarization as pp, i}
              <tr><td>Polarization {i === 0 ? 'X' : 'Y'}: BER · SNR</td><td class="num">{sci(pp.ber)} · {f2(pp.snr_db)} dB</td></tr>
            {/each}
          {/if}
          <tr><td>BER from SNR (Gaussian)</td><td class="num">{sci(report.ber_from_snr)}</td></tr>
          <tr><td>SER</td><td class="num">{sci(report.ser)}</td></tr>
          <tr><td>SNR (from EVM)</td><td class="num">{f2(report.snr_db)} dB</td></tr>
          <tr><td>EVM</td><td class="num">{f2(report.evm_percent)} %</td></tr>
          <tr><td>SNR of the noise alone (ASE, shot, thermal)</td><td class="num">{f2(report.snr_noise_db)} dB</td></tr>
          <tr><td>OSNR (0.1 nm)</td><td class="num">{f2(report.osnr_db)} dB</td></tr>
          <tr><td>Received power</td><td class="num">{f2(report.received_power_dbm)} dBm</td></tr>
          <tr><td>CD compensated</td><td class="num">{f2(report.cd_compensated_ps_nm, 0)} ps/nm</td></tr>
          <tr><td>Frequency offset (estimated)</td><td class="num">{f2(report.frequency_offset_estimate / 1e6, 1)} MHz</td></tr>
        </tbody>
      </table>
      {#if report.mimo}
        <figure class="conv">
          <canvas bind:this={convCanvas} class="convplot" role="img" aria-label="MIMO convergence: error per block of {report.mimo.block} symbols, from {f2(report.mimo.convergence_db[0], 1)} to {f2(report.mimo.convergence_db.at(-1), 1)} dB"></canvas>
          <figcaption>2×2 MIMO ({report.mimo.taps} taps, {report.format === 'DP-16-QAM' ? 'CMA then RDE' : 'CMA'}): error per {report.mimo.block} symbols, {f2(report.mimo.convergence_db[0], 1)} → {f2(report.mimo.convergence_db.at(-1), 1)} dB over {report.mimo.passes} passes{report.mimo.swapped ? ' · outputs swapped (X↔Y)' : ''}{report.mimo.singularity_fixed ? ' · singularity fixed' : ''}</figcaption>
        </figure>
      {/if}
    </div>
  </div>
{/if}

<style>
  .thumb { margin-top: 0.35rem; }
  .screen { padding: 3px; background: #05070a; border: 1px solid #3a4256; border-radius: 4px; line-height: 0; }
  canvas.iq { display: block; width: 100%; aspect-ratio: 1; height: auto; background: #000; border-radius: 2px; }
  .cap { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; margin-top: 0.2rem; font-size: 0.62rem; color: #8a93a8; }
  .open { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.35rem; font-size: 0.62rem; cursor: pointer; }
  .cons { display: flex; flex-direction: column; gap: 0.45rem; }
  .cons.full { position: fixed; inset: 0; z-index: 1000; padding: 0.6rem 0.9rem; background: #07090d; overflow: auto; }
  .full .body { display: grid; grid-template-columns: minmax(0, calc(100vh - 6rem)) 26rem; gap: 0.8rem; align-items: start; }
  .body { display: flex; flex-direction: column; gap: 0.45rem; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; font-size: 0.8rem; color: #c9d1e0; }
  .title { font-weight: 600; font-size: 0.95rem; }
  .hint, .dim { color: #8a93a8; font-size: 0.74rem; }
  .bar button { margin-left: auto; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.5rem; font-size: 0.8rem; cursor: pointer; }
  .bar .close { font-size: 1rem; padding: 0.1rem 0.6rem; }
  .pols { display: inline-flex; gap: 0.2rem; }
  .bar .pol { margin-left: 0; padding: 0.05rem 0.45rem; }
  .bar .pol.on { border-color: #f6a03a; color: #f6a03a; }
  .conv { margin: 0.3rem 0 0; }
  canvas.convplot { width: 100%; height: 7rem; display: block; border: 1px solid #262c3d; border-radius: 4px; }
  .conv figcaption { font-size: 0.74rem; color: #8a93a8; margin-top: 0.2rem; }
  .results { border-collapse: collapse; font-size: 0.8rem; width: 100%; background: #10131c; border: 1px solid #262c3d; }
  .results td { padding: 0.18rem 0.5rem; border-bottom: 1px solid #1a1f2c; color: #d6dceb; }
  .results td.num { text-align: right; color: #8cc8ff; font-variant-numeric: tabular-nums; white-space: nowrap; }
</style>
