<script>
  /**
   * Optical spectrum analyzer screen in the inspector, with a fullscreen mode: the trace in dBm
   * per resolution bandwidth over the analyzer's span, 10 dB/div over 60 dB below the peak.
   * report: the optical_spectrum report { wavelength, power_dbm, rbw, peak, sources }.
   */
  import Plot from '../Plot.svelte';

  let { report, nodeId = '', full = $bindable(false) } = $props();
  let box = $state();
  let w = $state(420);
  let closeBtn = $state();
  let vw = $state(1200);
  let vh = $state(800);
  $effect(() => {
    if (!box) return;
    const ro = new ResizeObserver(([e]) => (w = Math.max(260, Math.floor(e.contentRect.width))));
    ro.observe(box);
    return () => ro.disconnect();
  });
  $effect(() => {
    if (full) requestAnimationFrame(() => closeBtn?.focus());
  });
  const series = $derived(report?.power_dbm?.length
    ? [{ points: report.wavelength.map((l, i) => [l * 1e9, report.power_dbm[i]]).filter((p) => isFinite(p[1])), color: '#f08a5d', kind: 'line' }]
    : []);
  const top = $derived(report?.peak ? Math.ceil((report.peak.power_dbm + 2) / 10) * 10 : 0);
  const xdom = $derived(report?.wavelength?.length ? [report.wavelength[0] * 1e9, report.wavelength.at(-1) * 1e9] : null);
  const rbw = $derived(report?.rbw ? `${(report.rbw * 1e9).toFixed(2)} nm` : '');
</script>

<svelte:window bind:innerWidth={vw} bind:innerHeight={vh} onkeydown={(e) => full && e.key === 'Escape' && (full = false)} />

{#if report?.power_dbm?.length}
  <div class="osa" class:full role={full ? 'dialog' : undefined} aria-modal={full ? 'true' : undefined} aria-label={full ? `Optical spectrum ${nodeId}` : undefined}>
    <div class="bar">
      <span class="title">Optical spectrum{nodeId ? ` “${nodeId}”` : ''}</span>
      <span class="hint">{xdom ? `${xdom[0].toFixed(0)}–${xdom[1].toFixed(0)} nm` : ''} · 10 dB/div · RBW {rbw}</span>
      {#if full}
        <button type="button" class="close" bind:this={closeBtn} onclick={() => (full = false)} aria-label="Close the fullscreen view">✕</button>
      {:else}
        <button type="button" class="open" onclick={() => (full = true)} title="Fullscreen optical spectrum">Fullscreen</button>
      {/if}
    </div>
    <div class="screen" bind:this={box}>
      <Plot {series} xlabel="wavelength [nm]" ylabel="power per RBW [dBm]" xdomain={xdom} ydomain={[top - 60, top]}
        width={full ? Math.max(400, vw - 60) : w} height={full ? Math.max(300, vh - 160) : Math.round(0.62 * w)}
        label="Optical spectrum of {nodeId}" />
    </div>
    <div class="peak">Peak {report.peak.power_dbm.toFixed(2)} dBm at {(report.peak.wavelength * 1e9).toFixed(2)} nm · total {report.total_power_dbm.toFixed(2)} dBm</div>
  </div>
{/if}

<style>
  .osa { display: flex; flex-direction: column; gap: 0.35rem; }
  .osa.full { position: fixed; inset: 0; z-index: 1000; padding: 0.6rem 0.9rem; background: #07090d; overflow: auto; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; font-size: 0.8rem; color: #c9d1e0; }
  .title { font-weight: 600; font-size: 0.95rem; }
  .hint { color: #8a93a8; font-size: 0.74rem; }
  .bar button { margin-left: auto; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.5rem; font-size: 0.8rem; cursor: pointer; }
  .bar .close { font-size: 1rem; padding: 0.1rem 0.6rem; }
  .bar button:focus-visible { outline: 2px solid #f6a03a; }
  .screen { background: #05070a; border: 1px solid #3a4256; border-radius: 4px; padding: 3px; line-height: 0; }
  .peak { font-size: 0.76rem; color: #aab3c5; font-variant-numeric: tabular-nums; }
</style>
