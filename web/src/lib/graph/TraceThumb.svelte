<script>
  /**
   * Small trace screen on a spectrum-analyzer node, styled like the scope views: black
   * screen, 10 × 8 dotted graticule, traces over a common x axis, y in dB. `traces`:
   * [{ y, color, dim? }]; `range`: [ymin, ymax] (dB); `xlabel`: scale text. `onopen()` opens
   * the fullscreen scope (button or double-click), if given.
   */
  let { x, traces, range, xlabel, label, onopen = null } = $props();
  const W = 200;
  const H = 80;
  const path = (y) => {
    const [lo, hi] = range;
    const n = y.length;
    return y
      .map((v, i) => {
        const px = (i / Math.max(1, n - 1)) * W;
        const py = H - ((Math.min(hi, Math.max(lo, v)) - lo) / (hi - lo)) * H;
        return `${i ? 'L' : 'M'}${px.toFixed(1)},${py.toFixed(1)}`;
      })
      .join('');
  };
  const open = (e) => { if (onopen) { e.stopPropagation(); onopen(); } };
</script>

<figure class="trace" aria-label={label}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="screen" ondblclick={open}>
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label={label}>
      {#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as i}<line y1="0" y2={H} x1={(i / 10) * W} x2={(i / 10) * W} class="grid" />{/each}
      {#each [1, 2, 3, 4, 5, 6, 7] as i}<line x1="0" x2={W} y1={(i / 8) * H} y2={(i / 8) * H} class="grid" />{/each}
      <line x1="0" x2={W} y1={H / 2} y2={H / 2} class="axis" /><line y1="0" y2={H} x1={W / 2} x2={W / 2} class="axis" />
      {#each traces as t}<path d={path(t.y)} style="stroke: {t.color}; opacity: {t.dim ? 0.5 : 1}" class="tr" />{/each}
    </svg>
  </div>
  <figcaption>
    <span class="sc">{xlabel}</span>
    {#if onopen}<button type="button" class="open nodrag" onclick={open} title="Open the scope view (or double-click the screen)">↗ Scope</button>{/if}
  </figcaption>
</figure>

<style>
  .trace { margin: 4px 0 0; display: flex; flex-direction: column; }
  .screen { padding: 3px; background: #05070a; border: 1px solid #3a4256; border-radius: 4px; flex: 1; min-height: 0; display: flex; }
  svg { width: 100%; height: 80px; display: block; background: #000; flex: 1; }
  .grid { stroke: rgba(170, 170, 170, 0.3); stroke-width: 0.6; stroke-dasharray: 1 3; vector-effect: non-scaling-stroke; }
  .axis { stroke: rgba(190, 190, 190, 0.35); stroke-width: 0.6; vector-effect: non-scaling-stroke; }
  .tr { fill: none; stroke-width: 1.2; vector-effect: non-scaling-stroke; }
  figcaption { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; margin-top: 0.2rem; font-size: 9px; color: #8b94a7; font-variant-numeric: tabular-nums; }
  .sc { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .open { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.35rem; font-size: 0.62rem; cursor: pointer; flex: none; }
  .open:hover { border-color: #f6a03a; }
  .open:focus-visible { outline: 2px solid #f6a03a; }
</style>
