<script>
  /**
   * Illustrative 3D bench of the current graph (docs/bench-3d.md): the parts on an optical
   * table, instruments on a shelf, cables between them; patch cords glow with their optical
   * power, instrument screens show the run's results. Generated live from the graph; not to
   * scale and not simulated in 3D. three.js is loaded on demand when the view opens.
   */
  import { onMount } from 'svelte';
  import { partsList } from './layout.js';

  let {
    graph,
    ports = {},
    portValues = {},
    reports = {},
    eyes = {},
    selected = null,
    labelOf = (k) => k,
    displayOf = () => null,
    badgeOf = () => '',
    onselect = () => {},
    onclose = () => {},
  } = $props();

  let host = $state();
  let canvas = $state();
  let error = $state('');
  let ready = $state(false);
  let showLight = $state(true);
  let showLabels = $state(true);
  let hover = $state(null); // { x, y, title, lines }
  let info = $state({ parts: 0, cables: 0 });
  let list = $state([]);

  let T = null; // { THREE, createBench, pick, OrbitControls }
  let renderer, camera, controls, bench, raf, ro;
  let built = '';
  let fitted = false;

  // What the scene depends on: the graph, the port powers and the reports' headline values.
  function sceneKey() {
    const sig = Object.entries(reports ?? {}).map(([k, r]) => [k, r?.snr_db, r?.ber, r?.total_power_dbm, r?.dop, r?.average_power, r?.tdecq_db, r?.ser, r?.osnr_db, r?.received_power_dbm, r?.peak?.power_dbm, r?.channels?.[0]?.gain_db]);
    return JSON.stringify([graph?.nodes, graph?.wires, graph?.layout?.positions, graph?.layout?.sizes, portValues, sig, Object.keys(eyes ?? {}).map((k) => eyes[k]?.length), showLight, showLabels]);
  }

  function build() {
    if (!T || !renderer) return;
    const key = sceneKey();
    if (key === built) return;
    built = key;
    bench?.dispose();
    bench = T.createBench($state.snapshot(graph), {
      ports, portValues, reports, eyes, displayOf, labelOf, showLight, showLabels, selected, renderer, settings: graph?.settings,
    });
    info = { parts: bench.layout.parts.length, cables: bench.layout.cables.length };
    list = partsList(bench.layout);
    if (!fitted) {
      fit();
      fitted = true;
    }
  }

  /** Camera in front of the table, above it, looking at the middle of table and shelf. */
  function fit() {
    const { THREE } = T;
    const b = bench.bounds;
    const c = b.getCenter(new THREE.Vector3());
    const sph = b.getBoundingSphere(new THREE.Sphere());
    // Distance at which the bounding sphere fills the narrower field of view.
    const fov = (camera.fov * Math.PI) / 180;
    const hfov = 2 * Math.atan(Math.tan(fov / 2) * camera.aspect);
    const dist = (sph.radius * 0.78) / Math.sin(Math.min(fov, hfov) / 2);
    controls.target.set(c.x, 0.12, c.z - 0.05);
    camera.position.copy(controls.target).add(new THREE.Vector3(-0.05, 0.62, 0.78).normalize().multiplyScalar(dist));
    camera.near = 0.01;
    camera.far = 60;
    camera.updateProjectionMatrix();
    controls.update();
  }

  function focusOn(id) {
    const p = bench?.layout.parts.find((x) => x.id === id);
    if (!p) return;
    const { THREE } = T;
    const to = new THREE.Vector3(p.x, p.y + p.h / 2, p.z);
    const off = camera.position.clone().sub(controls.target);
    const len = Math.min(off.length(), 1.2);
    controls.target.copy(to);
    camera.position.copy(to).add(off.setLength(len));
    controls.update();
  }

  function choose(id, focus = false) {
    bench?.select(id);
    onselect(id);
    if (focus) focusOn(id);
  }

  function resize() {
    if (!renderer || !host) return;
    const r = canvas.parentElement.getBoundingClientRect();
    renderer.setSize(Math.max(1, r.width), Math.max(1, r.height), false);
    camera.aspect = Math.max(1, r.width) / Math.max(1, r.height);
    camera.updateProjectionMatrix();
  }

  function loop() {
    raf = requestAnimationFrame(loop);
    controls.update();
    bench.scaleLabels(camera);
    renderer.render(bench.scene, camera);
    if (!ready) {
      ready = true;
    }
  }

  // Click (without dragging): select the part under the pointer. Hover: name, or a cable's power.
  let down = null;
  const ray = () => {
    const { THREE } = T;
    const rc = new THREE.Raycaster();
    return rc;
  };
  function ndc(e) {
    const r = canvas.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1];
  }
  function onpointerdown(e) {
    down = [e.clientX, e.clientY];
  }
  function onpointerup(e) {
    if (!down || !bench) return;
    const moved = Math.hypot(e.clientX - down[0], e.clientY - down[1]);
    down = null;
    if (moved > 4) return;
    const rc = ray();
    rc.setFromCamera(new T.THREE.Vector2(...ndc(e)), camera);
    const id = T.pick(rc, bench.pickables);
    if (id) choose(id);
  }
  function onpointermove(e) {
    if (!bench || down) return;
    const rc = ray();
    rc.setFromCamera(new T.THREE.Vector2(...ndc(e)), camera);
    const hits = rc.intersectObjects(bench.scene.children, true);
    const r = host.getBoundingClientRect();
    for (const h of hits) {
      let o = h.object;
      if (o.userData?.cable) {
        const u = o.userData;
        const p = u.power > 0 ? `${(10 * Math.log10(u.power / 1e-3)).toFixed(2)} dBm` : u.domain === 'optical' ? 'no light' : u.domain;
        hover = { x: e.clientX - r.left + 14, y: e.clientY - r.top + 14, title: u.cable, lines: [p] };
        return;
      }
      while (o && !o.userData?.nodeId) o = o.parent;
      if (o) {
        const id = o.userData.nodeId;
        const n = graph.nodes.find((x) => x.id === id);
        const b = n ? badgeOf(n.kind, n.params ?? {}, reports[id]) : '';
        hover = { x: e.clientX - r.left + 14, y: e.clientY - r.top + 14, title: `${id} · ${labelOf(n?.kind)}`, lines: [b].flat().filter(Boolean) };
        return;
      }
    }
    hover = null;
  }

  function png() {
    renderer.render(bench.scene, camera);
    const a = document.createElement('a');
    a.href = renderer.domElement.toDataURL('image/png');
    a.download = 'lightstone-bench.png';
    a.click();
  }

  onMount(() => {
    let dead = false;
    (async () => {
      try {
        const [scene, oc] = await Promise.all([import('./scene.js'), import('three/examples/jsm/controls/OrbitControls.js')]);
        if (dead) return;
        T = { THREE: scene.THREE, createBench: scene.createBench, pick: scene.pick, OrbitControls: oc.OrbitControls };
        const { THREE } = T;
        renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
        renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
        renderer.shadowMap.enabled = true;
        renderer.shadowMap.type = THREE.PCFSoftShadowMap;
        renderer.toneMapping = THREE.ACESFilmicToneMapping;
        renderer.toneMappingExposure = 1.05;
        renderer.outputColorSpace = THREE.SRGBColorSpace;
        camera = new THREE.PerspectiveCamera(40, 1, 0.01, 60);
        controls = new T.OrbitControls(camera, canvas);
        controls.enableDamping = true;
        controls.maxPolarAngle = Math.PI * 0.49;
        controls.minDistance = 0.15;
        controls.maxDistance = 12;
        resize();
        build();
        ro = new ResizeObserver(resize);
        ro.observe(canvas.parentElement);
        loop();
      } catch (e) {
        error = `The 3D view needs WebGL, which is not available here (${e.message ?? e}).`;
      }
    })();
    return () => {
      dead = true;
      cancelAnimationFrame(raf);
      ro?.disconnect();
      controls?.dispose();
      bench?.dispose();
      renderer?.dispose();
    };
  });

  // Live: rebuild when the graph, the results or the display options change.
  $effect(() => {
    sceneKey();
    if (renderer) build();
  });
  $effect(() => {
    if (bench) bench.select(selected);
  });

  const selNode = $derived(graph?.nodes.find((n) => n.id === selected) ?? null);
  const selDisplay = $derived(selNode ? displayOf(selNode.kind, selNode.params ?? {}, reports[selNode.id]) : null);
  const selBadge = $derived(selNode ? [badgeOf(selNode.kind, selNode.params ?? {}, reports[selNode.id])].flat().filter(Boolean) : []);
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape') onclose(); }} />

<div class="bench full" role="dialog" aria-modal="true" aria-label="Illustrative 3D bench of the graph" bind:this={host}>
  <div class="view">
    <canvas bind:this={canvas} class="gl" data-ready={ready ? '1' : '0'} data-parts={info.parts} data-cables={info.cables}
      aria-label="3D view of the graph as an optical bench: {info.parts} parts and {info.cables} cables. The parts list on the right has the same information."
      {onpointerdown} {onpointerup} {onpointermove} onpointerleave={() => (hover = null)}></canvas>
    <p class="banner">Illustrative 3D view · not to scale · not a layout · not simulated in 3D</p>
    {#if error}<p class="err">{error}</p>{:else if !ready}<p class="loading">Loading the 3D view…</p>{/if}
    {#if hover}
      <div class="tip" style="left: {hover.x}px; top: {hover.y}px">
        <b>{hover.title}</b>{#each hover.lines as l}<br />{l}{/each}
      </div>
    {/if}
  </div>
  <aside class="side">
    <div class="head">
      <h2>3D bench</h2>
      <button type="button" class="close" onclick={onclose} aria-label="Close the 3D bench (Escape)">✕</button>
    </div>
    <p class="hint">Drag to orbit, right-drag to pan, scroll to zoom. Click a part to select it.</p>
    <div class="opts">
      <label><input type="checkbox" bind:checked={showLight} /> Light in the patch cords (brightness = power)</label>
      <label><input type="checkbox" bind:checked={showLabels} /> Labels</label>
      <div class="btns">
        <button type="button" onclick={() => fit()} disabled={!ready}>Reset view</button>
        <button type="button" onclick={png} disabled={!ready}>PNG</button>
      </div>
    </div>
    {#if selNode}
      <div class="sel">
        <h3>{labelOf(selNode.kind)} <span class="id">{selNode.id}</span></h3>
        {#each selBadge as b}<p class="badge">{b}</p>{/each}
        {#if selDisplay}
          <table class="rows">
            <tbody>
              <tr><td>{selDisplay.main.label}</td><td>{selDisplay.main.value} {selDisplay.main.unit}</td></tr>
              {#each selDisplay.rows ?? [] as [k, v]}<tr><td>{k}</td><td>{v}</td></tr>{/each}
            </tbody>
          </table>
        {/if}
        <button type="button" class="edit" onclick={onclose}>Show in the editor</button>
      </div>
    {/if}
    <h3>Parts ({info.parts})</h3>
    <ul class="parts">
      {#each list as e (e.kind)}
        <li>
          <span class="n">{e.count} ×</span> {labelOf(e.kind)}
          <span class="ids">{#each e.ids as id}<button type="button" class="pid" class:on={id === selected} onclick={() => choose(id, true)}>{id}</button>{/each}</span>
        </li>
      {/each}
    </ul>
    <h3>Cables</h3>
    <ul class="legend">
      <li><span class="sw" style="background: #f2c81e"></span>single-mode patch cord</li>
      <li><span class="sw" style="background: #2fc2c9"></span>multimode patch cord</li>
      <li><span class="sw" style="background: #15161a; border: 1px solid #555"></span>coax (electrical)</li>
      <li><span class="sw" style="background: #8c93a3"></span>data cable</li>
      <li><span class="sw glow"></span>glow: optical power, −30 … +20 dBm (log)</li>
    </ul>
    <p class="hint">Parts with an orange label have no 3D model yet and are shown as a box. Instruments stand on the shelf; their screens show the last run.</p>
  </aside>
</div>

<style>
  .bench.full { position: fixed; inset: 0; z-index: 1000; background: #07090d; display: grid; grid-template-columns: minmax(0, 1fr) 21rem; }
  .view { position: relative; min-width: 0; min-height: 0; }
  canvas.gl { position: absolute; inset: 0; width: 100%; height: 100%; display: block; cursor: grab; touch-action: none; }
  canvas.gl:active { cursor: grabbing; }
  .banner { position: absolute; left: 0.8rem; top: 0.6rem; margin: 0; padding: 0.15rem 0.5rem; font-size: 0.78rem; color: #e6d39a; background: #10131cd0; border: 1px solid #5c5232; border-radius: 4px; pointer-events: none; }
  .loading, .err { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); margin: 0; color: #aab3c5; }
  .err { color: #ffb4ab; max-width: 30rem; text-align: center; }
  .tip { position: absolute; z-index: 2; pointer-events: none; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.2rem 0.5rem; font-size: 0.78rem; max-width: 22rem; }
  .side { background: #10131c; border-left: 1px solid #262c3d; padding: 0.8rem 0.9rem; overflow-y: auto; color: #e6ebf5; font-size: 0.85rem; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { font-size: 1.05rem; margin: 0; }
  h3 { font-size: 0.85rem; margin: 0.9rem 0 0.3rem; color: #aab3c5; }
  .hint { font-size: 0.78rem; color: #8a93a8; margin: 0.4rem 0; }
  .opts label { display: block; margin: 0.25rem 0; }
  .btns { display: flex; gap: 0.4rem; margin-top: 0.4rem; }
  button { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.2rem 0.55rem; cursor: pointer; font-size: 0.82rem; }
  button:disabled { opacity: 0.45; }
  button:focus-visible, input:focus-visible { outline: 2px solid #f6a03a; }
  .close { font-size: 0.95rem; }
  .sel { background: #161b28; border: 1px solid #39425a; border-radius: 6px; padding: 0.5rem 0.6rem; margin-top: 0.7rem; }
  .sel h3 { margin: 0 0 0.3rem; color: #e6ebf5; }
  .id { color: #f6a03a; font-weight: 400; margin-left: 0.3rem; }
  .badge { margin: 0.1rem 0; color: #b9d7ff; font-size: 0.8rem; }
  table.rows { width: 100%; border-collapse: collapse; font-size: 0.78rem; margin: 0.3rem 0; }
  table.rows td { padding: 0.08rem 0.2rem; border-bottom: 1px solid #2a3145; }
  table.rows td:last-child { text-align: right; font-variant-numeric: tabular-nums; }
  .edit { margin-top: 0.3rem; }
  ul { margin: 0; padding: 0; list-style: none; }
  .parts li { margin: 0.2rem 0; }
  .n { color: #8a93a8; font-variant-numeric: tabular-nums; }
  .ids { display: flex; flex-wrap: wrap; gap: 0.2rem; margin: 0.1rem 0 0 1.4rem; }
  .pid { font-size: 0.72rem; padding: 0 0.35rem; }
  .pid.on { border-color: #f6a03a; color: #f6a03a; }
  .legend li { display: flex; align-items: center; gap: 0.45rem; margin: 0.2rem 0; font-size: 0.8rem; }
  .sw { width: 1.4rem; height: 0.35rem; border-radius: 2px; display: inline-block; }
  .sw.glow { background: linear-gradient(90deg, #3a2a22, #f08a5d, #ffd7b8); }
  @media (max-width: 800px) { .bench.full { grid-template-columns: 1fr; grid-template-rows: 62vh auto; } .side { border-left: none; border-top: 1px solid #262c3d; } }
</style>
