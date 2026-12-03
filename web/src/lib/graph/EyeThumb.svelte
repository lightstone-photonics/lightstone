<script>
  import { EYE_LUT, eyeIndex } from '../colormap.js';
  import { DIV_X, DIV_Y, scales, siu } from '../scope.js';

  /**
   * Small eye diagram on an `eye_diagram` node, drawn as a miniature of the scope screen
   * (ScopeEye.svelte): black screen, 10 × 8 graticule, thresholds, sampling instant, scale
   * line. `counts`: density from the last run (row-major, row 0 = top), `meta`: the report.
   * `onopen()` opens the fullscreen scope (button or double-click).
   */
  let { counts, meta, label, onopen = null } = $props();
  let canvas = $state();
  const sc = $derived(meta ? scales({ t0: -1, t1: 1, vLo: meta.v_min, vHi: meta.v_max }, meta.baud) : null);

  $effect(() => {
    if (!canvas || !counts?.length || !meta) return;
    const { width: w, height: h, max_count: maxc } = meta;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    const img = ctx.createImageData(w, h);
    for (let i = 0; i < w * h; i++) {
      const c = counts[i];
      const o = i * 4;
      img.data[o + 3] = 255;
      if (!c) continue; // black screen
      const t = eyeIndex(c, maxc);
      img.data[o] = EYE_LUT[t * 3];
      img.data[o + 1] = EYE_LUT[t * 3 + 1];
      img.data[o + 2] = EYE_LUT[t * 3 + 2];
    }
    ctx.putImageData(img, 0, 0);
    const lw = Math.max(1, w / 300);
    const line = (x0, y0, x1, y1) => {
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
    };
    // Graticule, as on the scope screen: dotted divisions, centre axes with ticks.
    ctx.lineWidth = lw;
    ctx.strokeStyle = 'rgba(170, 170, 170, 0.3)';
    ctx.setLineDash([lw, 3 * lw]);
    for (let i = 1; i < DIV_X; i++) line((i / DIV_X) * w, 0, (i / DIV_X) * w, h);
    for (let i = 1; i < DIV_Y; i++) line(0, (i / DIV_Y) * h, w, (i / DIV_Y) * h);
    ctx.setLineDash([]);
    ctx.strokeStyle = 'rgba(190, 190, 190, 0.45)';
    for (let i = 0; i <= DIV_X; i++) line((i / DIV_X) * w, h / 2 - 4 * lw, (i / DIV_X) * w, h / 2 + 4 * lw);
    for (let i = 0; i <= DIV_Y; i++) line(w / 2 - 4 * lw, (i / DIV_Y) * h, w / 2 + 4 * lw, (i / DIV_Y) * h);
    // Decision thresholds and the sampling instant (window centre).
    ctx.strokeStyle = 'rgba(110, 200, 255, 0.6)';
    ctx.setLineDash([4 * lw, 3 * lw]);
    for (const th of meta.thresholds ?? []) {
      const y = ((meta.v_max - th) / (meta.v_max - meta.v_min)) * h;
      line(0, y, w, y);
    }
    ctx.setLineDash([]);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.35)';
    line(w / 2, 0, w / 2, h);
  });
</script>

<div class="thumb">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="screen" role="img" aria-label={label} ondblclick={(e) => { if (onopen) { e.stopPropagation(); onopen(); } }}>
    <canvas bind:this={canvas} aria-hidden="true"></canvas>
  </div>
  <div class="cap">
    {#if sc}<span class="sc">{siu(sc.vdiv, 'V')}/div · {+sc.tdiv.toFixed(3)} UI/div</span>{/if}
    {#if onopen}
      <button type="button" class="open nodrag" onclick={(e) => { e.stopPropagation(); onopen(); }}
        title="Open the scope view (or double-click the eye)">↗ Scope</button>
    {/if}
  </div>
</div>

<style>
  .thumb { margin-top: 0.35rem; }
  .screen { padding: 3px; background: #05070a; border: 1px solid #3a4256; border-radius: 4px; }
  canvas { display: block; width: 100%; height: auto; aspect-ratio: 3 / 2; background: #000; }
  .cap { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; margin-top: 0.2rem; font-size: 0.62rem; color: #8a93a8; font-variant-numeric: tabular-nums; }
  .sc { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .open { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.35rem; font-size: 0.62rem; cursor: pointer; flex: none; }
  .open:hover { border-color: #f6a03a; }
  .open:focus-visible { outline: 2px solid #f6a03a; }
</style>
