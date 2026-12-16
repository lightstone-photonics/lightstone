<script>
  /**
   * Two analysis panels of the Poincaré scope view (fullscreen), in the time strip's style:
   * - Demux angle sweep: the fraction of each source passed by an ideal PBS port placed at the
   *   analyzer with its axis at θ (Malus's law in Stokes form), the crosstalk into that port at θ
   *   and the best angle. θ is set by clicking/dragging on the plot or with the arrow keys.
   * - Random fiber rotation: the distribution (CDF) of that crosstalk when the fiber in front
   *   adds a uniformly random polarization rotation (the SMF `rotation` model) and the demux
   *   stays fixed at θ, i.e. a receiver without polarization tracking.
   * report: poincare_analyzer report; colors: the source colours of the sphere.
   */
  import { passFraction, crosstalk, wantedAt, bestAngle, rotationCrosstalk } from './polar.js';

  let { report, colors = [] } = $props();
  let theta = $state(0); // PBS axis [rad], 0 = H
  let wrap = $state();
  let W = $state(360);
  $effect(() => {
    if (!wrap) return;
    const ro = new ResizeObserver(([e]) => (W = Math.max(220, e.contentRect.width - 4)));
    ro.observe(wrap);
    return () => ro.disconnect();
  });

  const src = $derived(report?.contributions ?? []);
  const stokes = $derived(src.map((c) => c.stokes));
  const pw = $derived(src.map((c) => c.average_power ?? 0));
  const wanted = $derived(src.length ? wantedAt(stokes, theta) : 0);
  const xt = $derived(src.length > 1 ? crosstalk(stokes, pw, theta, wanted) : null);
  const best = $derived(src.length > 1 ? bestAngle(stokes, pw, wanted) : null);
  const xtBest = $derived(best === null ? null : crosstalk(stokes, pw, best, wanted));
  const dist = $derived(src.length > 1 ? rotationCrosstalk(stokes, pw, theta, 2000, 1) : []);
  const db = (x) => 10 * Math.log10(Math.max(x, 1e-12));
  const fmtDb = (x) => (x === null ? '—' : x < 1e-6 ? '< −60 dB' : `${db(x).toFixed(1).replace('-', '−')} dB`);
  const deg = (t) => ((t * 180) / Math.PI).toFixed(1);

  // Plot geometry shared by both panels.
  const H = 150;
  const L = 34, Rm = 10, T = 10, B = 24;
  const px = (u) => L + (W - L - Rm) * u; // u ∈ [0, 1]
  const py = (v) => T + (H - T - B) * (1 - v); // v ∈ [0, 1]

  const sweepPath = (s) => Array.from({ length: 181 }, (_, k) => `${k ? 'L' : 'M'}${px(k / 180).toFixed(1)},${py(passFraction(s, (k * Math.PI) / 180)).toFixed(1)}`).join('');
  // CDF over crosstalk in dB, −40 … +10 dB.
  const X0 = -40, X1 = 10;
  const ux = (d) => (Math.max(X0, Math.min(X1, d)) - X0) / (X1 - X0);
  const cdfPath = $derived(dist.length
    ? dist.map((x, i) => `${i ? 'L' : 'M'}${px(ux(db(x))).toFixed(1)},${py((i + 1) / dist.length).toFixed(1)}`).join('')
    : '');
  const pAbove = (lim) => (dist.length ? dist.filter((x) => db(x) > lim).length / dist.length : 0);
  const median = $derived(dist.length ? dist[Math.floor(dist.length / 2)] : null);

  function setFromPointer(e) {
    if (e.type === 'pointermove' && !e.buttons) return;
    const b = e.currentTarget.getBoundingClientRect();
    const u = (e.clientX - b.left - L) / (W - L - Rm);
    theta = (Math.max(0, Math.min(1, u)) * Math.PI) % Math.PI;
  }
  function key(e) {
    const d = { ArrowLeft: -1, ArrowRight: 1, ArrowDown: -1, ArrowUp: 1 }[e.key];
    if (!d) return;
    e.preventDefault();
    theta = (((theta * 180) / Math.PI + d * (e.shiftKey ? 10 : 1) + 180) % 180) * (Math.PI / 180);
  }
</script>

{#if src.length}
  <div class="panel sweep" bind:this={wrap}>
    <div class="ptitle">Demux angle sweep <span>· ideal PBS here, axis at θ (click, drag or ←/→)</span></div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <svg width={W} height={H} role="slider" tabindex="0" aria-label="PBS axis angle θ" aria-valuemin="0" aria-valuemax="180" aria-valuenow={Number(deg(theta))}
      onpointerdown={setFromPointer} onpointermove={setFromPointer} onkeydown={key}>
      <rect x={L} y={T} width={W - L - Rm} height={H - T - B} class="scr" />
      {#each [0, 0.5, 1] as v}
        <line x1={L} x2={W - Rm} y1={py(v)} y2={py(v)} class="gr" /><text x={L - 4} y={py(v) + 3} class="tl" text-anchor="end">{v}</text>
      {/each}
      {#each [0, 45, 90, 135, 180] as a}
        <line x1={px(a / 180)} x2={px(a / 180)} y1={T} y2={H - B} class="gr" /><text x={px(a / 180)} y={H - 10} class="tl" text-anchor="middle">{a}°</text>
      {/each}
      {#each src as c, i}<path d={sweepPath(c.stokes)} style="stroke: {colors[i % colors.length]}" />{/each}
      {#if best !== null}<line x1={px(best / Math.PI)} x2={px(best / Math.PI)} y1={T} y2={H - B} class="best" />{/if}
      <line x1={px(theta / Math.PI)} x2={px(theta / Math.PI)} y1={T} y2={H - B} class="cur" />
    </svg>
    <div class="read">
      <span>θ = {deg(theta)}°: port → <b style="color: {colors[wanted % colors.length]}">{src[wanted]?.source}</b>, crosstalk <b class="xt">{fmtDb(xt)}</b></span>
      {#if best !== null}<span class="dim">best {deg(best)}° ({fmtDb(xtBest)})</span>{/if}
    </div>
  </div>
  {#if src.length > 1}
    <div class="panel stats">
      <div class="ptitle">Random fiber rotation <span>· fixed demux at θ, no tracking (2000 draws)</span></div>
      <svg width={W} height={H} role="img" aria-label="Distribution of the crosstalk under a random fiber rotation">
        <rect x={L} y={T} width={W - L - Rm} height={H - T - B} class="scr" />
        {#each [0, 0.5, 1] as v}
          <line x1={L} x2={W - Rm} y1={py(v)} y2={py(v)} class="gr" /><text x={L - 4} y={py(v) + 3} class="tl" text-anchor="end">{v}</text>
        {/each}
        {#each [-40, -30, -20, -10, 0, 10] as d}
          <line x1={px(ux(d))} x2={px(ux(d))} y1={T} y2={H - B} class={d === -20 ? 'lim' : 'gr'} /><text x={px(ux(d))} y={H - 10} class="tl" text-anchor="middle">{d}</text>
        {/each}
        <path d={cdfPath} class="cdf" />
        {#if xt !== null}<line x1={px(ux(db(xt)))} x2={px(ux(db(xt)))} y1={T} y2={H - B} class="cur" />{/if}
        <text x={L + 4} y={T + 11} class="tl" text-anchor="start">P(XT ≤ x)</text>
      </svg>
      <div class="read">
        <span>P(XT &gt; −20 dB) = <b class="xt">{(100 * pAbove(-20)).toFixed(0)} %</b>, P(XT &gt; 0 dB) = {(100 * pAbove(0)).toFixed(0)} %</span>
        <span class="dim">median {fmtDb(median)} · x axis: crosstalk [dB] · white: this link</span>
      </div>
    </div>
  {/if}
{/if}

<style>
  .panel { background: #05070a; border: 1px solid #3a4256; border-radius: 4px; padding: 2px; }
  .ptitle { font-size: 0.74rem; color: #c9d1e0; font-weight: 600; padding: 0.1rem 0.3rem 0.15rem; }
  .ptitle span, .dim { color: #8a93a8; font-weight: 400; }
  svg { display: block; }
  .sweep svg { cursor: crosshair; touch-action: none; }
  svg:focus-visible { outline: 2px solid #f6a03a; outline-offset: 1px; }
  .scr { fill: #000; }
  .gr { stroke: rgba(170,170,170,0.25); stroke-dasharray: 1 3; }
  .lim { stroke: rgba(246,160,58,0.6); stroke-dasharray: 3 2; }
  .tl { fill: #8a93a8; font: 10px ui-monospace, monospace; }
  path { fill: none; stroke-width: 1.4; }
  path.cdf { stroke: #9bd94a; }
  .cur { stroke: #fff; stroke-width: 1.2; }
  .best { stroke: #f6a03a; stroke-dasharray: 2 2; }
  .read { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 0.1rem 0.7rem; font-size: 0.72rem; color: #c9d1e0; padding: 0.15rem 0.3rem; font-variant-numeric: tabular-nums; }
  .xt { color: #e6ebf5; }
</style>
