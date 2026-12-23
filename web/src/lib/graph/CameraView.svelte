<script>
  /**
   * Camera image (camera report, docs/model/camera.md): the sensor's grey levels of the fiber's
   * imaged end face, in false colour or grey, with a scale bar; in the inspector also the
   * readouts (power, D4σ, centroid, encircled flux, speckle contrast, exposure, saturation).
   * Fullscreen (from the node or the inspector): the image as large as the window, with the
   * readouts and the line profiles through the centroid, like beam-profiler software.
   */
  import { LUT } from '../colormap.js';
  import { drawCamera } from './cameraImage.js';

  let { report, compact = false, nodeId = '', mode = $bindable('color'), full = $bindable(false), onopen = null } = $props();
  let canvas = $state();
  let profile = $state();
  let closeBtn = $state();
  // Speckle movie (`movie`: the frames after the first, eq:camera-drift): played in a loop.
  const frames = $derived(report?.image ? [report.image, ...(report.movie ?? [])] : []);
  let frame = $state(0);
  let playing = $state(true);
  $effect(() => {
    void report;
    frame = 0;
  });
  $effect(() => {
    if (frames.length < 2 || !playing) return;
    const id = setInterval(() => (frame = (frame + 1) % frames.length), 1000 / (report.movie_fps || 8));
    return () => clearInterval(id);
  });
  const current = $derived(frames.length ? { ...report, image: frames[Math.min(frame, frames.length - 1)] } : report);

  $effect(() => {
    if (!canvas || !current?.image) return;
    drawCamera(canvas, current, { mode, lut: LUT, scaleBar: !compact });
  });
  $effect(() => {
    if (full) requestAnimationFrame(() => closeBtn?.focus());
  });

  /** Grey levels along the row and the column through the centroid, drawn as two curves. */
  function drawProfiles() {
    if (!profile || !current?.image) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(profile.clientWidth * dpr), h = Math.round(profile.clientHeight * dpr);
    if (!w || !h) return;
    profile.width = w;
    profile.height = h;
    const g = profile.getContext('2d');
    g.fillStyle = '#05070a';
    g.fillRect(0, 0, w, h);
    const n = report.pixels, half = report.half_field, max = report.max_dn || 1;
    const idx = (v) => Math.max(0, Math.min(n - 1, Math.floor(((v + half) / (2 * half)) * n)));
    const col = idx(report.centroid[0]);
    const row = idx(-report.centroid[1]);
    const pad = 6 * dpr;
    g.strokeStyle = 'rgba(170,170,170,0.25)';
    g.lineWidth = dpr;
    for (let k = 0; k <= 4; k++) {
      const y = pad + ((h - 2 * pad) * k) / 4;
      g.beginPath(); g.moveTo(pad, y); g.lineTo(w - pad, y); g.stroke();
    }
    const curve = (at, colour) => {
      g.strokeStyle = colour;
      g.lineWidth = 1.5 * dpr;
      g.beginPath();
      for (let i = 0; i < n; i++) {
        const x = pad + ((w - 2 * pad) * (i + 0.5)) / n;
        const y = h - pad - ((h - 2 * pad) * Math.min(1, at(i) / max));
        if (i) g.lineTo(x, y); else g.moveTo(x, y);
      }
      g.stroke();
    };
    curve((i) => current.image[row * n + i], '#ffb347');
    curve((i) => current.image[i * n + col], '#5ce1ff');
  }
  $effect(() => {
    void current; void full;
    if (!full) return;
    requestAnimationFrame(drawProfiles);
  });

  const um = (v) => (v * 1e6).toFixed(1);
  const efAt = (r) => {
    const i = report.ef_radius.findIndex((x) => x >= r);
    return i < 0 ? 1 : report.encircled_flux[i];
  };
  const open = (e) => { e.stopPropagation(); if (onopen) onopen(); else full = true; };
</script>

<svelte:window onkeydown={(e) => full && e.key === 'Escape' && (full = false)} onresize={() => full && drawProfiles()} />

{#if compact}
  <div class="cam compact">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <canvas bind:this={canvas} class="camimg" width={report?.pixels ?? 128} height={report?.pixels ?? 128} ondblclick={open}
      aria-label="Camera image of the fiber end face: {report ? `D4σ ${um(report.d4sigma[0])} × ${um(report.d4sigma[1])} µm, speckle contrast ${report.speckle_contrast.toFixed(2)}` : 'no result'}"></canvas>
    {#if onopen}
      <div class="cap"><button type="button" class="open nodrag" onclick={open} title="Open the camera image fullscreen (or double-click it)">↗ Fullscreen</button></div>
    {/if}
  </div>
{:else}
  <div class="cam" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined} aria-label={full ? `Camera ${nodeId}` : undefined}>
    {#if full}
      <div class="top">
        <span class="title">Camera{nodeId ? ` “${nodeId}”` : ''}</span>
        <span class="dim">{report ? `${report.sensor === 'ingaas' ? 'InGaAs' : 'CMOS'} · ${(report.wavelength * 1e9).toFixed(0)} nm · field of view ${um(2 * report.half_field)} µm` : ''}</span>
        <button type="button" class="close" bind:this={closeBtn} onclick={() => (full = false)} aria-label="Close the fullscreen view">✕</button>
      </div>
    {/if}
    <div class="body">
      <div class="imgcol">
        <canvas bind:this={canvas} class="camimg" width={report?.pixels ?? 128} height={report?.pixels ?? 128}
          aria-label="Camera image of the fiber end face: {report ? `D4σ ${um(report.d4sigma[0])} × ${um(report.d4sigma[1])} µm, speckle contrast ${report.speckle_contrast.toFixed(2)}` : 'no result'}"></canvas>
      </div>
      {#if report}
        <div class="side">
          <div class="bar">
            <select bind:value={mode} aria-label="Colour map">
              <option value="color">False colour</option>
              <option value="gray">Grey</option>
            </select>
            <span class="exp">{report.auto_exposure ? 'auto ' : ''}{report.exposure >= 1e-3 ? `${(report.exposure * 1e3).toFixed(2)} ms` : `${(report.exposure * 1e6).toFixed(1)} µs`}{report.saturated_pixels ? ` · ${report.saturated_pixels} px saturated` : ''}</span>
            {#if !full}<button type="button" class="open2" onclick={() => (full = true)}>Fullscreen</button>{/if}
          </div>
          {#if frames.length > 1}
            <div class="bar movie">
              <button type="button" class="play" onclick={() => (playing = !playing)} aria-label={playing ? 'Pause the speckle movie' : 'Play the speckle movie'}>{playing ? '❚❚' : '▶'}</button>
              <input type="range" class="frame" min="0" max={frames.length - 1} step="1" bind:value={frame} oninput={() => (playing = false)} aria-label="Movie frame" />
              <span class="exp">frame {frame + 1} / {frames.length}</span>
            </div>
          {/if}
          <table class="results">
            <tbody>
              <tr><td>Power in the field of view</td><td>{(10 * Math.log10(report.power / 1e-3)).toFixed(2)} dBm</td></tr>
              <tr><td>Beam diameter D4σ (x × y)</td><td>{um(report.d4sigma[0])} × {um(report.d4sigma[1])} µm</td></tr>
              <tr><td>Centroid (x, y)</td><td>{um(report.centroid[0])}, {um(report.centroid[1])} µm</td></tr>
              <tr><td>Encircled flux at 4.5 / 19 µm</td><td>{(100 * efAt(4.5e-6)).toFixed(1)} / {(100 * efAt(19e-6)).toFixed(1)} %</td></tr>
              <tr><td>Speckle contrast</td><td>{report.speckle_contrast.toFixed(2)}</td></tr>
              {#if frames.length > 1}<tr><td>Pattern correlation (first vs. middle frame)</td><td>{report.frame_correlation.toFixed(2)}</td></tr>{/if}
              <tr><td>Spectral samples · modal delay spread</td><td>{report.spectral_samples} · {(report.modal_delay_spread * 1e12).toFixed(2)} ps</td></tr>
              <tr><td>Sensor ({report.sensor === 'ingaas' ? 'InGaAs' : 'CMOS'}) QE at {(report.wavelength * 1e9).toFixed(0)} nm</td><td>{(100 * report.quantum_efficiency).toFixed(0)} %</td></tr>
            </tbody>
          </table>
          {#if full}
            <figure class="prof">
              <canvas bind:this={profile} class="profile" role="img" aria-label="Line profiles through the centroid"></canvas>
              <figcaption><span class="px">━ x</span> <span class="py">━ y</span> grey levels through the centroid (full scale: {report.max_dn} DN)</figcaption>
            </figure>
          {/if}
          <p class="hint">Field of view {um(2 * report.half_field)} µm at the end face. The speckle is one realization: the fiber's mode phases are random (a real fiber's change with bends and temperature).</p>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .cam canvas.camimg { width: 100%; aspect-ratio: 1; image-rendering: pixelated; background: #000; border: 1px solid #262c3d; border-radius: 4px; display: block; }
  .cam.compact canvas.camimg { width: 132px; border-radius: 3px; cursor: zoom-in; }
  .cap { margin-top: 0.2rem; }
  .open { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.35rem; font-size: 0.62rem; cursor: pointer; }
  .bar { display: flex; gap: 0.6rem; align-items: center; margin: 0.4rem 0; font-size: 0.8rem; }
  .bar select, .open2 { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; }
  .open2 { margin-left: auto; padding: 0.1rem 0.5rem; font-size: 0.8rem; cursor: pointer; }
  .exp { color: #8a93a8; }
  .movie .play { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; width: 2rem; cursor: pointer; }
  .movie .frame { flex: 1; }
  table.results { width: 100%; border-collapse: collapse; font-size: 0.78rem; }
  table.results td { padding: 0.1rem 0.2rem; border-bottom: 1px solid #2a3145; }
  table.results td:last-child { text-align: right; font-variant-numeric: tabular-nums; color: #b9d7ff; }
  .hint { font-size: 0.78rem; color: #8a93a8; margin: 0.4rem 0; }
  .cam.full { position: fixed; inset: 0; z-index: 1000; padding: 0.6rem 0.9rem; background: #07090d; overflow: auto; display: flex; flex-direction: column; gap: 0.5rem; }
  .top { display: flex; align-items: center; gap: 0.6rem; color: #c9d1e0; }
  .title { font-weight: 600; font-size: 0.95rem; }
  .dim { color: #8a93a8; font-size: 0.78rem; }
  .close { margin-left: auto; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; font-size: 1rem; padding: 0.1rem 0.6rem; cursor: pointer; }
  .full .body { display: grid; grid-template-columns: minmax(0, calc(100vh - 4.5rem)) minmax(18rem, 26rem); gap: 0.9rem; align-items: start; }
  .full .bar { margin-top: 0; }
  .full table.results { font-size: 0.85rem; }
  .prof { margin: 0.6rem 0 0; }
  canvas.profile { width: 100%; height: 9rem; display: block; border: 1px solid #262c3d; border-radius: 4px; }
  .prof figcaption { font-size: 0.75rem; color: #8a93a8; margin-top: 0.2rem; }
  .px { color: #ffb347; }
  .py { color: #5ce1ff; }
</style>
