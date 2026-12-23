<script>
  /**
   * Illustrative 3D bench of the current graph (docs/bench-3d.md): the parts on an optical
   * table, instruments on a shelf, cables between them; patch cords glow with their optical
   * power, instrument screens show the run's results. Generated live from the graph; not to
   * scale and not simulated in 3D. three.js is loaded on demand when the view opens.
   *
   * Operating the bench: knobs, paddles and rotation mounts turn by dragging (or the wheel);
   * clicking two jacks plugs a cable, a cable can be unplugged; "Follow the light" shows the
   * light path with its power budget; warnings and laser classes stand on the parts.
   */
  import { onMount } from 'svelte';
  import { partsList, CONTROLS } from './layout.js';
  import { benchChecks, lightPath, plugPair } from './checks.js';
  import { get } from '../params.js';
  import { eyeStream } from '../eyeStream.js';

  let {
    graph,
    ports = {},
    portValues = {},
    reports = {},
    eyes = {},
    warnings = [],
    issues = [],
    margins = {},
    engine = null,
    selected = null,
    labelOf = (k) => k,
    displayOf = () => null,
    badgeOf = () => '',
    onselect = () => {},
    onparam = () => {},
    onconnect = () => {},
    onunplug = () => {},
    onclose = () => {},
  } = $props();

  let host = $state();
  let canvas = $state();
  let error = $state('');
  let ready = $state(false);
  let showLight = $state(true);
  let showLabels = $state(true);
  // Eye screens: the last `eyePersist` symbols stream live (0 = the build-up animation).
  let eyePersist = $state(200);
  let realistic = $state(false); // ambient occlusion, bloom (off: plain render, faster)
  let hover = $state(null); // { x, y, title, lines }
  let info = $state({ parts: 0, cables: 0 });
  let list = $state([]);
  let follow = $state(null); // node id whose light path is shown
  let pending = $state(null); // first jack clicked when plugging: { node, port, side, type }
  let cableSel = $state(null); // { from, to, power, domain }
  let note = $state(''); // one-line feedback (plugging, limits)
  let turning = $state(null); // { label, text } while a control is dragged

  let T = null; // { THREE, createBench, OrbitControls }
  let R = null; // realism.js (post-processing)
  let post = null;
  let renderer, camera, controls, bench, raf, ro;
  let built = '';
  let fitted = false;

  const checks = $derived(benchChecks({ graph, ports, portValues, issues, warnings }));
  const path = $derived(follow ? lightPath(graph, ports, portValues, follow) : null);

  // What the scene depends on: the graph, the port powers, the reports' headline values, checks
  // and the followed path.
  function sceneKey() {
    const sig = Object.entries(reports ?? {}).map(([k, r]) => [k, r?.snr_db, r?.ber, r?.total_power_dbm, r?.dop, r?.average_power, r?.tdecq_db, r?.ser, r?.osnr_db, r?.received_power_dbm, r?.peak?.power_dbm, r?.channels?.[0]?.gain_db, r?.stokes]);
    return JSON.stringify([graph?.nodes, graph?.wires, graph?.layout?.positions, graph?.layout?.sizes, portValues, sig, Object.keys(eyes ?? {}).map((k) => eyes[k]?.length), showLight, showLabels, checks, path?.wires]);
  }

  function opts() {
    return { ports, portValues, reports, eyes, displayOf, labelOf, showLight, showLabels, selected, renderer, settings: graph?.settings, checks, path };
  }

  function build() {
    if (!T || !renderer) return;
    const key = sceneKey();
    if (key === built) return;
    built = key;
    const g = $state.snapshot(graph);
    if (bench) bench.update(g, opts());
    else bench = T.createBench(g, opts());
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
    cableSel = null;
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
    post?.setSize(Math.max(1, r.width), Math.max(1, r.height));
  }

  function draw() {
    if (R && bench && realistic) {
      if (!post) {
        const r = canvas.parentElement.getBoundingClientRect();
        post = R.createPost(renderer, bench.scene, camera, Math.max(1, r.width), Math.max(1, r.height));
      }
      post.render();
    } else renderer.render(bench.scene, camera);
  }

  // Frame budget: the animated instruments render continuously, but a frame never starts
  // before the previous one has had the same time again for input and the simulation, so
  // rendering uses at most about half the main thread (slow GPUs, software rendering). Camera
  // moves draw at once; nothing is drawn while the page is hidden.
  let lastFrame = 0;
  let frameMs = 0;
  let wantDraw = true;
  function loop() {
    raf = requestAnimationFrame(loop);
    const moving = controls.update();
    const now = performance.now();
    if (document.hidden) return;
    if (!moving && !wantDraw && now - lastFrame < frameMs) return;
    wantDraw = false;
    bench.scaleLabels(camera);
    bench.tick?.(now / 1000);
    draw();
    const took = performance.now() - now;
    frameMs = 0.8 * frameMs + 0.2 * took; // smoothed cost of a frame
    lastFrame = performance.now();
    if (!ready) ready = true;
  }

  // ---- pointer: turn controls, click parts, jacks, cables and signs ---------------------------
  let down = null; // { x, y, hit, value0, last }
  function rayAt(e) {
    const r = canvas.getBoundingClientRect();
    const rc = new T.THREE.Raycaster();
    rc.setFromCamera(new T.THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1), camera);
    return rc;
  }
  const valueOf = (c) => {
    const n = graph.nodes.find((x) => x.id === c.node);
    const v = get(n?.params ?? {}, c.path);
    return typeof v === 'number' ? v : c.def;
  };
  const shown = (c, v) => `${(v * (c.scale ?? 1)).toFixed(c.step * (c.scale ?? 1) < 0.1 ? 2 : 1)} ${c.unit}`;
  function setControl(c, v) {
    const s = Math.max(c.min, Math.min(c.max, Math.round(v / c.step) * c.step));
    turning = { label: c.label, text: shown(c, s) };
    onparam(c.node, c.path, Number(s.toFixed(10)));
    return s;
  }

  function onpointerdown(e) {
    if (!bench) return;
    const h = bench.hit(rayAt(e));
    down = { x: e.clientX, y: e.clientY, hit: h, value0: h?.type === 'control' ? valueOf(h.control) : null, sent: 0 };
    if (h?.type === 'control') {
      e.stopImmediatePropagation();
      controls.enabled = false;
      canvas.setPointerCapture(e.pointerId);
      turning = { label: h.control.label, text: shown(h.control, down.value0) };
    }
  }
  function onpointermove(e) {
    if (down?.hit?.type === 'control') {
      // Up or right turns up: the full range in 300 px.
      const c = down.hit.control;
      const px = down.y - e.clientY + (e.clientX - down.x);
      const now = performance.now();
      if (now - down.sent > 70) {
        setControl(c, down.value0 + (px / 300) * (c.max - c.min));
        down.sent = now;
      }
      return;
    }
    if (!bench || down) return;
    const h = bench.hit(rayAt(e));
    const r = host.getBoundingClientRect();
    const at = { x: e.clientX - r.left + 14, y: e.clientY - r.top + 14 };
    canvas.style.cursor = h?.type === 'control' ? 'ns-resize' : h?.type === 'jack' || h?.type === 'cable' || h?.type === 'sign' ? 'pointer' : '';
    if (!h) return (hover = null);
    if (h.type === 'control') hover = { ...at, title: h.control.label, lines: [`${shown(h.control, valueOf(h.control))} · drag or scroll to turn`] };
    else if (h.type === 'jack') {
      const j = h.jack;
      const plugged = graph.wires.some((w) => w[j.side === 'in' ? 'to' : 'from'] === `${j.node}.${j.port}`);
      hover = { ...at, title: `${j.node}.${j.port}`, lines: [`${j.type} ${j.side === 'in' ? 'input' : 'output'}${plugged ? ' · plugged' : ' · open'}`, pending ? 'click to connect' : 'click to plug a cable here'] };
    } else if (h.type === 'cable') {
      const u = h.cable;
      const p = u.power > 0 ? `${(10 * Math.log10(u.power / 1e-3)).toFixed(2)} dBm` : u.domain === 'optical' ? 'no light' : u.domain;
      hover = { ...at, title: `${u.from} → ${u.to}`, lines: [p, 'click for options'] };
    } else if (h.type === 'sign') hover = { ...at, title: h.node, lines: h.checks.map((c) => c.message) };
    else {
      const n = graph.nodes.find((x) => x.id === h.node);
      const b = n ? badgeOf(n.kind, n.params ?? {}, reports[h.node]) : '';
      hover = { ...at, title: `${h.node} · ${labelOf(n?.kind)}`, lines: [b].flat().filter(Boolean) };
    }
  }
  function onpointerup(e) {
    const d = down;
    down = null;
    controls.enabled = true;
    if (!d || !bench) return;
    if (d.hit?.type === 'control') {
      const c = d.hit.control;
      const px = d.y - e.clientY + (e.clientX - d.x);
      if (Math.abs(px) > 1) setControl(c, d.value0 + (px / 300) * (c.max - c.min));
      turning = null;
      return;
    }
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return; // orbiting
    const h = d.hit;
    note = '';
    if (!h) {
      pending = null;
      cableSel = null;
      return;
    }
    if (h.type === 'jack') return clickJack(h.jack);
    if (h.type === 'cable') {
      cableSel = h.cable;
      return;
    }
    if (h.type === 'sign' || h.type === 'part') choose(h.node);
  }
  function onwheel(e) {
    if (!bench) return;
    const h = bench.hit(rayAt(e));
    if (h?.type !== 'control') return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const c = h.control;
    setControl(c, valueOf(c) + (e.deltaY < 0 ? 1 : -1) * c.step * (e.shiftKey ? 10 : 1) * 5);
    setTimeout(() => (turning = null), 600);
  }

  function clickJack(j) {
    if (!pending) {
      pending = j;
      note = `Plugging from ${j.node}.${j.port}: click the jack to connect it to (Escape cancels).`;
      return;
    }
    const pr = plugPair(pending, j);
    if (pr.error) {
      note = pr.error;
      pending = null;
      return;
    }
    onconnect(pr.from, pr.to);
    note = `Connected ${pr.from} → ${pr.to}.`;
    pending = null;
  }

  function png() {
    draw();
    const a = document.createElement('a');
    a.href = renderer.domElement.toDataURL('image/png');
    a.download = 'lightstone-bench.png';
    a.click();
  }

  function onkey(e) {
    if (e.key !== 'Escape') return;
    if (pending || cableSel) {
      pending = null;
      cableSel = null;
      note = '';
      return;
    }
    onclose();
  }

  onMount(() => {
    let dead = false;
    (async () => {
      try {
        const [scene, oc, rl] = await Promise.all([import('./scene.js'), import('three/examples/jsm/controls/OrbitControls.js'), import('./realism.js')]);
        R = rl;
        if (dead) return;
        T = { THREE: scene.THREE, createBench: scene.createBench, OrbitControls: oc.OrbitControls };
        const { THREE } = T;
        renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
        renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
        renderer.shadowMap.enabled = true;
        renderer.shadowMap.type = THREE.PCFSoftShadowMap;
        renderer.toneMapping = THREE.ACESFilmicToneMapping;
        renderer.toneMappingExposure = 1.05;
        renderer.outputColorSpace = THREE.SRGBColorSpace;
        camera = new THREE.PerspectiveCamera(40, 1, 0.01, 60);
        // Own listeners first (not Svelte's delegated ones), so a control drag can stop the orbit.
        canvas.addEventListener('pointerdown', onpointerdown);
        canvas.addEventListener('pointermove', onpointermove);
        canvas.addEventListener('pointerup', onpointerup);
        canvas.addEventListener('wheel', onwheel, { passive: false });
        canvas.addEventListener('pointerleave', () => (hover = null));
        controls = new T.OrbitControls(camera, canvas);
        controls.enableDamping = true;
        controls.maxPolarAngle = Math.PI * 0.49;
        controls.minDistance = 0.15;
        controls.maxDistance = 12;
        resize();
        build();
        // For tests and automation: screen position of a part's control (or the part).
        canvas.benchScreenOf = (id) => {
          let target = null;
          bench.scene.traverse((o) => { if (!target && o.userData?.control?.node === id) target = o; });
          target ??= bench.pickables.find((g) => g.userData.nodeId === id);
          if (!target) return null;
          const v = target.getWorldPosition(new THREE.Vector3()).project(camera);
          const r = canvas.getBoundingClientRect();
          return { x: r.left + ((v.x + 1) / 2) * r.width, y: r.top + ((1 - v.y) / 2) * r.height };
        };
        canvas.benchFocus = (id) => focusOn(id);
        canvas.benchEyeStream = (id) => eyeFrames[id] ?? null;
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
      post?.dispose();
      bench?.dispose();
      renderer?.dispose();
    };
  });

  // Streams of the eye screens, restarted when an eye's result or the persistence changes.
  let streams = {};
  const eyeFrames = {}; // id → { held, at } of the latest streamed frame (tests read it)
  $effect(() => {
    const want = {};
    if (engine && ready && eyePersist > 0) {
      for (const n of graph?.nodes ?? []) {
        const r = reports?.[n.id];
        if (n.kind !== 'eye_diagram' || !r?.width || !(eyes?.[n.id]?.length)) continue;
        want[n.id] = JSON.stringify([r.width, r.height, r.v_min, r.v_max, r.traces ?? r.symbols, eyes[n.id].length, eyePersist, portValues]);
      }
    }
    for (const [id, s] of Object.entries(streams)) {
      if (want[id] === s.key) continue;
      s.handle.stop();
      bench?.setStream(id, null);
      delete streams[id];
    }
    for (const [id, key] of Object.entries(want)) {
      if (streams[id]) continue;
      const r = reports[id];
      const handle = eyeStream({
        engine, node: id, width: r.width, height: r.height, view: { t0: -1, t1: 1, vLo: r.v_min, vHi: r.v_max },
        total: r.traces ?? r.symbols ?? 0, persist: eyePersist, onframe: (counts, at) => { bench?.setStream(id, counts); eyeFrames[id] = at; },
      });
      streams[id] = { key, handle };
    }
  });
  $effect(() => () => {
    for (const s of Object.values(streams)) s.handle.stop();
    streams = {};
  });

  // Live: update when the graph, the results or the display options change.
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
  const selChecks = $derived(selNode ? checks.filter((c) => c.node === selNode.id) : []);
  const hasLight = (id) => (ports[id]?.inputs ?? []).concat(ports[id]?.outputs ?? []).some((p) => p.type === 'optical');
  /** Controls of the selected part (also as sliders in the panel). */
  const selControls = $derived.by(() => {
    if (!selNode || !CONTROLS[selNode.kind]) return [];
    const c = CONTROLS[selNode.kind];
    if (c.path.includes('#')) {
      const n = (selNode.params?.loops ?? [3, 6, 3]).length;
      return Array.from({ length: n }, (_, i) => ({ node: selNode.id, ...c, path: c.path.replace('#', String(i)), label: c.label.replace('#', String(i + 1)) }));
    }
    return [{ node: selNode.id, ...c }];
  });
  const dbmTxt = (w) => (w > 0 ? `${(10 * Math.log10(w / 1e-3)).toFixed(1)}` : '—');
  /** Jacks of the selected part with what they are plugged to (data references left out). */
  const selJacks = $derived.by(() => {
    if (!selNode) return [];
    const id = selNode.id;
    const rows = [];
    for (const p of ports[id]?.inputs ?? []) {
      if (p.type === 'data') continue;
      rows.push({ side: 'in', port: p.name, type: p.type, peer: graph.wires.find((w) => w.to === `${id}.${p.name}`)?.from ?? null });
    }
    for (const p of ports[id]?.outputs ?? []) {
      if (p.type === 'data') continue;
      const ws = graph.wires.filter((w) => w.from === `${id}.${p.name}`);
      if (ws.length) for (const w of ws) rows.push({ side: 'out', port: p.name, type: p.type, peer: w.to });
      else rows.push({ side: 'out', port: p.name, type: p.type, peer: null });
    }
    return rows;
  });
  const ICON = { error: '✖', warning: '⚠', laser: '☢' };
</script>

<svelte:window onkeydown={onkey} />

<div class="bench full" role="dialog" aria-modal="true" aria-label="Illustrative 3D bench of the graph" bind:this={host}>
  <div class="view">
    <canvas bind:this={canvas} class="gl" data-ready={ready ? '1' : '0'} data-parts={info.parts} data-cables={info.cables} data-checks={checks.length}
      aria-label="3D view of the graph as an optical bench: {info.parts} parts and {info.cables} cables. The panel on the right has the same information and controls."
      ></canvas>
    <p class="banner">Illustrative 3D view · not to scale · not a layout · not simulated in 3D</p>
    {#if error}<p class="err">{error}</p>{:else if !ready}<p class="loading">Loading the 3D view…</p>{/if}
    {#if turning}<p class="turning">{turning.label}: <b>{turning.text}</b></p>{/if}
    {#if note}<p class="note" role="status">{note}</p>{/if}
    {#if hover && !turning}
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
    <p class="hint">Drag to orbit, right-drag to pan, scroll to zoom. Drag a knob, paddle or mount to turn it. Click two jacks to plug a cable.</p>
    <div class="opts">
      <label><input type="checkbox" bind:checked={showLight} /> Light in the patch cords (brightness = power)</label>
      <label><input type="checkbox" bind:checked={showLabels} /> Labels</label>
      <label class="row3">Eye screens
        <select class="eyepersist" bind:value={eyePersist} aria-label="Persistence of the eye screens">
          <option value={50}>live, last 50 UI</option>
          <option value={200}>live, last 200 UI</option>
          <option value={1000}>live, last 1000 UI</option>
          <option value={0}>build-up of the whole pattern</option>
        </select>
      </label>
      <label><input type="checkbox" bind:checked={realistic} /> Realistic rendering (slower)</label>
      <div class="btns">
        <button type="button" onclick={() => fit()} disabled={!ready}>Reset view</button>
        <button type="button" onclick={png} disabled={!ready}>PNG</button>
      </div>
    </div>

    {#if cableSel}
      <div class="sel cable">
        <h3>Cable <span class="id">{cableSel.from} → {cableSel.to}</span></h3>
        <p class="badge">{cableSel.domain}{cableSel.power > 0 ? ` · ${dbmTxt(cableSel.power)} dBm` : ''}</p>
        <div class="btns">
          <button type="button" class="unplug" onclick={() => { onunplug(cableSel.from, cableSel.to); note = `Unplugged ${cableSel.from} → ${cableSel.to}.`; cableSel = null; }}>Unplug</button>
          <button type="button" onclick={() => (cableSel = null)}>Close</button>
        </div>
      </div>
    {/if}

    {#if selNode}
      <div class="sel">
        <h3>{labelOf(selNode.kind)} <span class="id">{selNode.id}</span></h3>
        {#each selBadge as b}<p class="badge">{b}</p>{/each}
        {#if selDisplay?.main}
          <table class="rows">
            <tbody>
              <tr><td>{selDisplay.main.label}</td><td>{selDisplay.main.value} {selDisplay.main.unit}</td></tr>
              {#each selDisplay.rows ?? [] as [k, v]}<tr><td>{k}</td><td>{v}</td></tr>{/each}
            </tbody>
          </table>
        {/if}
        {#each selControls as c (c.path)}
          {@const v = valueOf(c)}
          <label class="ctl">{c.label} <b>{shown(c, v)}</b>
            <input type="range" class="benchctl" data-path={c.path} min={c.min} max={c.max} step={c.step} value={v}
              oninput={(e) => setControl(c, Number(e.currentTarget.value))} onchange={() => (turning = null)} />
          </label>
        {/each}
        {#each selChecks as c}<p class="chk {c.level}">{ICON[c.level]} {c.message}</p>{/each}
        {#if selJacks.length}
          <table class="rows jacks">
            <tbody>
              {#each selJacks as j (`${j.side}:${j.port}>${j.peer}`)}
                <tr>
                  <td>{j.port}{#if j.port !== j.side}<span class="dim"> {j.side}</span>{/if}</td>
                  <td class="peer">{j.peer ?? 'open'}</td>
                  <td>
                    {#if j.peer}
                      <button type="button" class="mini unplugj" onclick={() => { const [f, t] = j.side === 'in' ? [j.peer, `${selNode.id}.${j.port}`] : [`${selNode.id}.${j.port}`, j.peer]; onunplug(f, t); note = `Unplugged ${f} → ${t}.`; }}>Unplug</button>
                    {:else if pending}
                      <button type="button" class="mini plughere" onclick={() => clickJack({ node: selNode.id, port: j.port, side: j.side, type: j.type })}>Connect here</button>
                    {:else}
                      <button type="button" class="mini plugj" onclick={() => clickJack({ node: selNode.id, port: j.port, side: j.side, type: j.type })}>Plug…</button>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        <div class="btns">
          {#if hasLight(selNode.id)}
            <button type="button" class="follow" class:on={follow === selNode.id} onclick={() => (follow = follow === selNode.id ? null : selNode.id)}>{follow === selNode.id ? 'Stop following' : 'Follow the light'}</button>
          {/if}
          <button type="button" class="edit" onclick={onclose}>Show in the editor</button>
        </div>
      </div>
    {/if}

    {#if path}
      <div class="budget">
        <h3>Power budget <span class="id">light through {follow}</span> <button type="button" class="mini" onclick={() => (follow = null)}>✕</button></h3>
        <table class="rows">
          <thead><tr><th>Part</th><th>In dBm</th><th>Out dBm</th><th>Δ dB</th></tr></thead>
          <tbody>
            {#each path.rows as r}
              <tr class:here={r.id === follow}>
                <td><button type="button" class="linkbtn" onclick={() => choose(r.id, true)}>{r.id}</button></td>
                <td>{dbmTxt(r.pin)}</td><td>{dbmTxt(r.pout)}</td>
                <td class:gain={r.gainDb > 0} class:loss={r.gainDb < 0}>{r.gainDb === null ? '' : `${r.gainDb > 0 ? '+' : ''}${r.gainDb.toFixed(1)}`}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#each path.analyzers as a}
          {@const n = graph.nodes.find((x) => x.id === a)}
          {@const d = n ? displayOf(n.kind, n.params ?? {}, reports[a]) : null}
          {#if d?.main}<p class="end"><b>{a}</b>: {d.main.label} {d.main.value} {d.main.unit}{#each (d.rows ?? []).slice(0, 2) as [k, v]} · {k} {v}{/each}</p>{/if}
          {#if margins[a]}
            {@const m = margins[a]}
            <p class="end margin">{m.closes ? `Margin ${m.margin >= 0 ? '+' : ''}${m.margin.toFixed(1)} dB · sensitivity ${m.sensitivityDbm.toFixed(1)} dBm at BER ${m.target.toExponential(1)} (loss added at ${m.at.to})` : 'Misses the BER target (margin < 0 dB)'}{m.stale ? ' · stale' : ''}</p>
          {/if}
        {/each}
        <p class="hint">In: total power arriving; out: total leaving its optical outputs (average power from the last run).</p>
      </div>
    {/if}

    <h3>Warnings ({checks.length})</h3>
    {#if checks.length}
      <ul class="checks">
        {#each checks as c}
          <li class={c.level}><button type="button" class="linkbtn" onclick={() => choose(c.node, true)}>{ICON[c.level]} {c.node}</button>{c.level === 'laser' ? ` · Class ${c.laserClass}` : ''}<br /><span class="msg">{c.message}</span></li>
        {/each}
      </ul>
    {:else}<p class="hint">None.</p>{/if}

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
      <li><span class="sw" style="background: #8e5bd9"></span>bias cable (DC voltage)</li>
      <li><span class="sw glow"></span>glow: optical power, −30 … +20 dBm (log)</li>
    </ul>
    <p class="hint">Laser classes are approximate (IEC 60825-1, from the simulated average power at an open connector); not a safety assessment. Parts with an orange label have no 3D model yet.</p>
  </aside>
</div>

<style>
  .bench.full { position: fixed; inset: 0; z-index: 1000; background: #07090d; display: grid; grid-template-columns: minmax(0, 1fr) 23rem; }
  .view { position: relative; min-width: 0; min-height: 0; }
  canvas.gl { position: absolute; inset: 0; width: 100%; height: 100%; display: block; cursor: grab; touch-action: none; }
  .banner { position: absolute; left: 0.8rem; top: 0.6rem; margin: 0; padding: 0.15rem 0.5rem; font-size: 0.78rem; color: #e6d39a; background: #10131cd0; border: 1px solid #5c5232; border-radius: 4px; pointer-events: none; }
  .turning, .note { position: absolute; left: 50%; transform: translateX(-50%); margin: 0; padding: 0.3rem 0.8rem; border-radius: 6px; background: #161b28e8; border: 1px solid #39425a; color: #e6ebf5; font-size: 0.9rem; pointer-events: none; }
  .turning { top: 0.6rem; border-color: #f6a03a; }
  .turning b { color: #f6a03a; font-variant-numeric: tabular-nums; }
  .note { bottom: 0.8rem; }
  .loading, .err { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); margin: 0; color: #aab3c5; }
  .err { color: #ffb4ab; max-width: 30rem; text-align: center; }
  .tip { position: absolute; z-index: 2; pointer-events: none; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.2rem 0.5rem; font-size: 0.78rem; max-width: 24rem; }
  .side { background: #10131c; border-left: 1px solid #262c3d; padding: 0.8rem 0.9rem; overflow-y: auto; color: #e6ebf5; font-size: 0.85rem; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { font-size: 1.05rem; margin: 0; }
  h3 { font-size: 0.85rem; margin: 0.9rem 0 0.3rem; color: #aab3c5; }
  .hint { font-size: 0.78rem; color: #8a93a8; margin: 0.4rem 0; }
  .opts label { display: block; margin: 0.25rem 0; }
  .opts select { margin-left: 0.4rem; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; }
  .btns { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.4rem; }
  button { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.2rem 0.55rem; cursor: pointer; font-size: 0.82rem; }
  button:disabled { opacity: 0.45; }
  button:focus-visible, input:focus-visible { outline: 2px solid #f6a03a; }
  .mini { font-size: 0.7rem; padding: 0 0.3rem; margin-left: 0.3rem; }
  .linkbtn { background: none; border: none; color: #8cc8ff; padding: 0; text-decoration: underline; font: inherit; }
  .close { font-size: 0.95rem; }
  .sel, .budget { background: #161b28; border: 1px solid #39425a; border-radius: 6px; padding: 0.5rem 0.6rem; margin-top: 0.7rem; }
  .sel h3, .budget h3 { margin: 0 0 0.3rem; color: #e6ebf5; }
  .sel.cable { border-color: #6cb6ff; }
  .id { color: #f6a03a; font-weight: 400; margin-left: 0.3rem; }
  .badge { margin: 0.1rem 0; color: #b9d7ff; font-size: 0.8rem; }
  .ctl { display: block; margin: 0.4rem 0 0.1rem; font-size: 0.8rem; }
  .ctl b { color: #f6a03a; font-variant-numeric: tabular-nums; float: right; }
  .ctl input { width: 100%; }
  .follow.on { border-color: #f08a5d; color: #f08a5d; }
  .unplug { border-color: #7a2a33; }
  .chk { margin: 0.3rem 0; font-size: 0.78rem; }
  .chk.error, .checks .error { color: #ffb4ab; }
  .chk.warning, .checks .warning { color: #ffd38a; }
  .chk.laser, .checks .laser { color: #ffe066; }
  table.rows { width: 100%; border-collapse: collapse; font-size: 0.78rem; margin: 0.3rem 0; }
  table.rows th { text-align: right; color: #8a93a8; font-weight: 400; padding: 0.08rem 0.2rem; }
  table.rows th:first-child { text-align: left; }
  table.rows td { padding: 0.08rem 0.2rem; border-bottom: 1px solid #2a3145; font-variant-numeric: tabular-nums; }
  table.rows td:not(:first-child) { text-align: right; }
  .budget tr.here td { background: #2a2216; }
  td.gain { color: #8df0a6; }
  td.loss { color: #ffb4ab; }
  .end { margin: 0.25rem 0; font-size: 0.8rem; color: #c9d1e0; }
  .end.margin { color: #8df0a6; }
  table.jacks td.peer { text-align: left; color: #b9d7ff; }
  .dim { color: #8a93a8; }
  ul { margin: 0; padding: 0; list-style: none; }
  .checks li { margin: 0.3rem 0; font-size: 0.8rem; }
  .checks .msg { color: #aab3c5; }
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
