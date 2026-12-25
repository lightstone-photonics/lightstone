<script>
  import { SvelteFlow, Background, Controls, MiniMap } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import GraphNode from './GraphNode.svelte';
  import GraphSymbol from './GraphSymbol.svelte';
  import FrameNode from './FrameNode.svelte';
  import PoincareSphere from './PoincareSphere.svelte';
  import OsaView from './OsaView.svelte';
  import ConstellationView from './ConstellationView.svelte';
  import Bench3D from '../bench/Bench3D.svelte';
  import LaunchMapView from './LaunchMapView.svelte';
  import CameraView from './CameraView.svelte';
  import { MARGIN_KINDS, TARGETS, linkMargin, marginPoints } from './margin.js';
  import NoteNode from './NoteNode.svelte';
  import ParamEditor from '../ParamEditor.svelte';
  import MathPanel from '../MathPanel.svelte';
  import ScopeEye from '../ScopeEye.svelte';
  import ElectricalScope from '../ElectricalScope.svelte';
  import Plot from '../Plot.svelte';
  import FiberZoom from '../FiberZoom.svelte';
  import FacetCanvas from '../FacetCanvas.svelte';
  import RunsPanel from './RunsPanel.svelte';
  import SweepPanel from './SweepPanel.svelte';
  import { makeRun, newStudy } from './study.js';
  import { createHistory } from './history.js';
  import swdm4Example from '../../../../examples/graphs/links/swdm4-wdm-link.json';
  import sr100Example from '../../../../examples/graphs/links/100g-sr-lane.json';
  import sr25Example from '../../../../examples/graphs/links/25g-sr-nrz.json';
  import g200Example from '../../../../examples/graphs/links/200g-lane-preview.json';
  import fr4Example from '../../../../examples/graphs/links/400g-fr4-lane.json';
  import polmuxExample from '../../../../examples/graphs/links/polmux-2x100g.json';
  import mgdmExample from '../../../../examples/graphs/links/mgdm-3x100g-fmf.json';
  import fmEdfaExample from '../../../../examples/graphs/links/fm-edfa-mgdm.json';
  import edfaPumpsExample from '../../../../examples/graphs/links/edfa-pumps.json';
  import pmdExample from '../../../../examples/graphs/links/pmd-10km.json';
  import coherentExample from '../../../../examples/graphs/links/coherent-32gbd.json';
  import coherentPartsExample from '../../../../examples/graphs/links/coherent-parts-32gbd.json';
  import fiberLaunchExample from '../../../../examples/graphs/links/fiber-launch-1550.json';
  import coherentBiasExample from '../../../../examples/graphs/links/coherent-bias-32gbd.json';
  import nonlinearExample from '../../../../examples/graphs/links/nonlinear-80km.json';
  import nonlinearWdmExample from '../../../../examples/graphs/links/nonlinear-wdm-3ch.json';
  import dpExample from '../../../../examples/graphs/links/dp-qpsk-80km-pmd.json';
  import broadcomExample from '../../../../examples/graphs/validation/v20-broadcom.json';
  import marvellExample from '../../../../examples/graphs/validation/v21-marvell.json';
  import { decodeGraph, encodeGraph, linkTarget, shareUrl, withoutTarget } from './share.js';
  import { canvasPNG, svgFile, svgPNG, safe } from './export.js';
  import { get, set as setPath, parseNum } from '../params.js';
  import { GROUPS, LABEL, DOC, SPECS, SWITCHES, ZONES, ZONE_OF, MMF_TYPES, PALETTE_LABEL, badge, display, trace, isFiberPhysics, liveValues, connects, domain, portText, portKind } from './catalog.js';
  import {
    addNode, autoLayout, autoWire, connect, connectionProblem, disconnect, emptyGraph,
    ensurePositions, insertSplitter, opticalConflict, positions, removeNode, removeWire, rename, split,
    addFrame, bbox, convertToCustomFiber, duplicateFrame, frames, inFrame, nodeSizes, normalizeKinds, removeFrame, zoneFrames,
    addNote, notes, notesInFrame, removeNote,
  } from './model.js';

  /**
   * Browser graph editor (docs/architecture.md, Section 7.9).
   * graph: the graph JSON document (bindable, kept by the parent across tab switches).
   */
  let { engine, kinds, reference, engineVersion = '', fiberPresets = null, docs, graph = $bindable(), study = $bindable() } = $props();

  const AUTOSAVE = 'lightstone.graph-editor.v1';
  let live = $state(true); // re-run on every change
  let stale = $state(false); // graph changed since the last run (live off)
  let withData = $state(true); // record eyes and signal previews with a run
  let inspW = $state(440); // inspector width [px]
  let facetKind = $state(0); // 0 launch beam, 1 guided intensity, 2 mode field
  let facetMode = $state(0);
  let fiberSource = $state(0); // which source's light the fiber view shows (contribution index)
  const EXTENT = 32e-6;

  const nodeTypes = { component: GraphNode, frame: FrameNode, note: NoteNode };
  const FRAME = 'frame:'; // prefix of frame node ids on the canvas
  const NOTE = 'note:'; // prefix of note node ids on the canvas
  const kindInfo = $derived(Object.fromEntries(kinds.map((k) => [k.kind, k])));

  let nodes = $state.raw([]);
  let edges = $state.raw([]);
  let selected = $state(null); // node id
  let selectedFrame = $state(null); // frame id
  let selectedNote = $state(null); // note id
  let result = $state(null); // { summary, ports, eyes, previews }
  let status = $state('');
  let runs = $state(0); // completed runs (lets tests wait for a result)
  let message = $state('');
  let view = $state(0); // remount key: re-fit the view after loading a graph
  let paramsText = $state('');
  let paramsError = $state('');
  let renameError = $state('');
  let fileInput;
  let menuOpen = $state(false);
  let settingsOpen = $state(false);
  // Phone layout (CSS breakpoint 700 px): palette behind "+ Add", inspector below the canvas.
  const PHONE = '(max-width: 700px)';
  let phone = $state(typeof window !== 'undefined' && window.matchMedia(PHONE).matches);
  $effect(() => {
    const mq = window.matchMedia(PHONE);
    const on = () => (phone = mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });
  let paletteOpen = $state(false);
  // Collapsed groups of the component palette (remembered in this browser).
  const PAL_KEY = 'lightstone.palette.collapsed';
  let palClosed = $state((() => { try { return JSON.parse(localStorage.getItem(PAL_KEY) ?? '{}') ?? {}; } catch { return {}; } })());
  function togglePal(name) {
    palClosed = { ...palClosed, [name]: !palClosed[name] };
    try { localStorage.setItem(PAL_KEY, JSON.stringify(palClosed)); } catch { /* private mode */ }
  }
  // Illustrative 3D bench of the graph (docs/bench-3d.md), fullscreen.
  let benchOpen = $state(false);
  /** The first fiber after a fiber launch (through connectors), or null. */
  const FIBER_KINDS = ['smf', 'mmf', 'fmf', 'custom_fiber'];
  function fiberAfter(id) {
    let at = id;
    for (let k = 0; k < 8; k++) {
      const w = graph?.wires.find((x) => x.from === `${at}.out`);
      if (!w) return null;
      const [t] = split(w.to);
      const kind = graph.nodes.find((n) => n.id === t)?.kind;
      if (FIBER_KINDS.includes(kind)) return t;
      if (kind !== 'connector') return null;
      at = t;
    }
    return null;
  }
  /** A fiber launch's report with the coupled fraction from the fiber after it. */
  const launchReport = (id) => {
    const r = reports[id];
    const f = fiberAfter(id);
    return r ? { ...r, coupled: f ? reports[f]?.guided_fraction : null } : r;
  };

  // Link budgets with simulated sensitivity (docs/link-budget.md), per analyzer node:
  // { key, result, running, step, error, targetKey, at } — `key` is the graph it was computed for.
  let margins = $state({});
  const graphKey = () => JSON.stringify([graph?.nodes, graph?.wires, graph?.settings]);
  const marginOf = (id) => {
    const m = margins[id];
    return m?.result ? { ...m.result, stale: m.key !== graphKey() } : null;
  };
  async function computeMargin(id) {
    const m = (margins[id] ??= {});
    m.running = true;
    m.error = '';
    m.step = 0;
    const key = graphKey();
    const at = m.at ? (marginPoints(graph, ports, id).find((w) => `${w.from}>${w.to}` === m.at) ?? null) : null;
    const run = async (g) => {
      for (let i = 0; i < 3; i++) {
        const r = await engine.sweepPoint(g, false);
        if (r) return r.summary;
      }
      throw new Error('the sweep channel is busy (a sweep is running)');
    };
    try {
      const res = await linkMargin({ graph: $state.snapshot(graph), ports, portValues, id, run, at, targetKey: m.targetKey ?? null,
        onstep: (loss, ber, n) => { margins[id].step = n; margins[id].last = { loss, ber }; } });
      margins[id] = { ...margins[id], key, result: res, running: false };
      message = res.closes
        ? `Link margin at “${id}”: ${res.margin.toFixed(1)} dB (${res.steps} runs).`
        : `The link at “${id}” already misses the BER target without extra loss.`;
    } catch (e) {
      margins[id] = { ...margins[id], running: false, error: String(e.message ?? e) };
    }
    rebuild();
  }
  // Fullscreen scope of the selected eye node (ScopeEye in the inspector), opened from the node.
  let scopeFull = $state(false);
  function openScope(id) {
    if (selected !== id) select(id);
    scopeFull = true;
  }
  let inspectorEl;
  let canvasEl;
  /** On a phone the inspector is below the canvas: bring it into view after tapping a node. */
  const showInspector = () => phone && requestAnimationFrame(() => inspectorEl?.scrollIntoView({ behavior: 'smooth', block: 'start' }));
  /** Fiber emulation filters of 802.3db (Table 167-12) and the VR value used in IEEE contributions [Hz]. */
  const FIBER_EMULATION = [[33.6e9, '33.6 GHz · 50 m OM4 (SR)'], [20.7e9, '20.7 GHz · VR'], [18.0e9, '18.0 GHz · 100 m OM4 (SR)']];
  /** Common symbol rates [Bd] with the PMD family they belong to. */
  const BAUD_PRESETS = [
    [10.3125e9, '10GBASE-SR (NRZ)'], [25.78125e9, '25GBASE-SR (NRZ)'], [26.5625e9, '50G per lane PAM-4 (802.3cd, cm)'],
    [53.125e9, '100G per lane PAM-4 (802.3db)'], [106.25e9, '200G per lane PAM-4 (802.3dj rate)'],
  ];
  const fmtBaud = (b) => `${(Number(b ?? 53.125e9) / 1e9).toPrecision(7).replace(/\.?0+$/, '')} GBd`;
  /** Line rate: symbol rate × bits per symbol (PAM-4: 2, NRZ: 1) of the pattern source. */
  function bitRate() {
    const lv = graph?.nodes.find((n) => n.kind === 'prbs13q')?.params?.levels ?? 4;
    const g = (Number(graph?.settings?.baud ?? 53.125e9) * Math.log2(lv)) / 1e9;
    return `${g.toPrecision(7).replace(/\.?0+$/, '')} Gb/s ${lv === 2 ? 'NRZ' : 'PAM-4'}`;
  }
  /** VCSELs whose −3 dB bandwidth (last run) is well below half the symbol rate. */
  function slowVcsels() {
    const half = Number(graph?.settings?.baud ?? 53.125e9) / 2;
    return (graph?.nodes ?? []).filter((n) => n.kind === 'vcsel' && reports[n.id]?.vcsel_bandwidth && reports[n.id].vcsel_bandwidth < 0.7 * half)
      .map((n) => `VCSEL “${n.id}”: bandwidth ${(reports[n.id].vcsel_bandwidth / 1e9).toFixed(1)} GHz is well below half the symbol rate (${(half / 1e9).toFixed(1)} GHz). Raise its resonance frequency for this rate.`);
  }
  let saveName = $state('lightstone-graph.json'); // suggested file name for Save

  // Undo/redo: snapshots of the graph document, recorded by autosave. Repeated edits of one
  // control (a slider drag, typing a label) within 400 ms are one step; `editKey` names it.
  const history = createHistory({ limit: 100, settleMs: 400 });
  let editKey = null;
  let canUndo = $state(false);
  let canRedo = $state(false);
  const syncHistory = () => ([canUndo, canRedo] = [history.canUndo(), history.canRedo()]);

  /**
   * Example graphs of the menu: examples/graphs/links/ (scripts/make_examples.py), the engine's
   * reference link, and examples/graphs/validation/ (scripts/v20_broadcom.py, v21_marvell.py).
   * Label, note, source and validation status come from layout.example. The first example is
   * what a new visitor sees (no autosaved graph).
   */
  const fromFile = (group, id, g) => ({ group, id, label: g.layout.example.label, note: g.layout.example.note, graph: () => g });
  /** Folders of the Examples menu, in this order. */
  const F = {
    sr: 'PAM-4 / NRZ, multimode (SR)', sm: 'Single-mode IM/DD', wdm: 'WDM', pol: 'Polarization', sdm: 'SDM (few-mode)',
    amp: 'Amplifiers', coh: 'Coherent', bench: 'Bench and alignment', val: 'Validation against measurements',
  };
  const EXAMPLES = [
    fromFile(F.sr, '100g-sr-lane', sr100Example),
    fromFile(F.sr, '25g-sr-nrz', sr25Example),
    fromFile(F.sr, '200g-lane-preview', g200Example),
    { group: F.sr, id: 'reference', label: 'Reference link (bare)', note: 'PAM-4 53 GBd, 100 m OM4, 5-tap FFE, as generated by the engine', graph: () => reference },
    fromFile(F.sm, '400g-fr4-lane', fr4Example),
    { group: F.wdm, id: 'swdm4-wdm-link', label: 'SWDM4 WDM link', note: '4 × 850–940 nm, 100 m OM5, eye diagram per channel', graph: () => swdm4Example },
    fromFile(F.pol, 'polmux-2x100g', polmuxExample),
    fromFile(F.pol, 'pmd-10km', pmdExample),
    fromFile(F.sdm, 'mgdm-3x100g-fmf', mgdmExample),
    fromFile(F.sdm, 'fm-edfa-mgdm', fmEdfaExample),
    fromFile(F.amp, 'edfa-pumps', edfaPumpsExample),
    fromFile(F.coh, 'coherent-32gbd', coherentExample),
    fromFile(F.coh, 'coherent-parts-32gbd', coherentPartsExample),
    fromFile(F.coh, 'coherent-bias-32gbd', coherentBiasExample),
    fromFile(F.coh, 'nonlinear-80km', nonlinearExample),
    fromFile(F.coh, 'nonlinear-wdm-3ch', nonlinearWdmExample),
    fromFile(F.coh, 'dp-qpsk-80km-pmd', dpExample),
    fromFile(F.bench, 'fiber-launch-1550', fiberLaunchExample),
    fromFile(F.val, 'v20-broadcom', broadcomExample),
    fromFile(F.val, 'v21-marvell', marvellExample),
  ];
  const GROUPS_OF_EXAMPLES = Object.values(F).filter((f) => EXAMPLES.some((e) => e.group === f));
  let examplesOpen = $state(false);
  let openFolder = $state(null); // the expanded folder of the Examples menu
  /** Example ids of earlier versions, so old links keep working. */
  const RENAMED_EXAMPLES = { 'pam4-100m-om4': '100g-sr-lane' };
  const exampleById = (id) => EXAMPLES.find((e) => e.id === (RENAMED_EXAMPLES[id] ?? id));

  const portsOf = (n) => result?.ports?.[n.id] ?? kindInfo[n.kind] ?? { inputs: [], outputs: [] };
  const ports = $derived(Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, portsOf(n)])));
  const reports = $derived(result?.summary?.ok ? result.summary.reports : {});
  // Summary of every output port from the last run: { node: { port: summary } }.
  const portValues = $derived(result?.summary?.ok ? (result.summary.ports ?? {}) : {});
  const issues = $derived(result?.summary?.issues ?? []);
  const warnings = $derived(result?.summary?.warnings ?? []);
  const node = $derived(graph?.nodes.find((n) => n.id === selected) ?? null);

  // ---- graph ↔ flow ------------------------------------------------------------------------
  /** Measured node sizes from the canvas (for frame bounds). */
  function sizes() {
    return Object.fromEntries(nodes.filter((n) => n.measured?.width).map((n) => [n.id, [n.measured.width, n.measured.height]]));
  }

  function onresize(fid, p) {
    const f = frames(graph).find((x) => `${FRAME}${x.id}` === fid);
    if (!f) return;
    Object.assign(f, { x: Math.round(p.x), y: Math.round(p.y), w: Math.round(p.width), h: Math.round(p.height) });
    autosave();
  }

  function onresizeNote(nid, p) {
    const n = notes(graph).find((x) => `${NOTE}${x.id}` === nid);
    if (!n) return;
    Object.assign(n, { x: Math.round(p.x), y: Math.round(p.y), w: Math.round(p.width), h: Math.round(p.height) });
    autosave();
  }
  function onnoteedit(nid, text) {
    const n = notes(graph).find((x) => `${NOTE}${x.id}` === nid);
    if (!n) return;
    n.text = text;
    rebuild();
    autosave();
  }

  /** A node was resized on the canvas: keep its size (and position, for top/left handles). */
  function onsize(id, p) {
    nodeSizes(graph)[id] = [Math.round(p.width), Math.round(p.height)];
    positions(graph)[id] = [Math.round(p.x), Math.round(p.y)];
    rebuild();
    autosave();
  }
  /** Back to the natural size. */
  function resetSize(id) {
    delete nodeSizes(graph)[id];
    rebuild();
    autosave();
  }

  function rebuild() {
    if (!graph) return;
    const pos = positions(graph);
    const sz = nodeSizes(graph);
    const frameNodes = frames(graph).map((f) => ({
      id: `${FRAME}${f.id}`,
      type: 'frame',
      position: { x: f.x, y: f.y },
      width: f.w,
      height: f.h,
      zIndex: -1,
      selected: f.id === selectedFrame,
      data: { label: f.label, onresize },
    }));
    const noteNodes = notes(graph).map((n) => ({
      id: `${NOTE}${n.id}`,
      type: 'note',
      position: { x: n.x, y: n.y },
      width: n.w,
      height: n.h,
      selected: n.id === selectedNote,
      data: { text: n.text ?? '', onresize: onresizeNote, onedit: onnoteedit },
    }));
    const issueOf = (id) => issues.find((i) => i.node === id)?.message ?? '';
    const warnOf = (id) => warnings.find((w) => w.node === id)?.message ?? '';
    nodes = [...frameNodes, ...noteNodes, ...graph.nodes.map((n) => ({
      id: n.id,
      type: 'component',
      position: { x: pos[n.id]?.[0] ?? 0, y: pos[n.id]?.[1] ?? 0 },
      ...(sz[n.id] ? { width: sz[n.id][0], height: sz[n.id][1] } : {}),
      selected: n.id === selected,
      data: {
        sized: !!sz[n.id],
        onsize,
        display: (() => {
          const d = display(n.kind, n.params ?? {}, reports[n.id]);
          const m = marginOf(n.id);
          if (!d || !m) return d;
          const v = m.closes ? `${m.margin >= 0 ? '+' : ''}${m.margin.toFixed(1)} dB${m.atLimit ? '+' : ''}` : '< 0 dB';
          return { ...d, rows: [...(d.rows ?? []), ['Margin', `${v}${m.stale ? ' (stale)' : ''}`], ...(m.closes ? [['Sens.', `${m.sensitivityDbm.toFixed(1)} dBm`]] : [])] };
        })(),
        kind: n.kind,
        fiberType: n.kind === 'mmf' ? (n.params?.type ?? 'om4') : null,
        label: LABEL[n.kind] ?? n.kind,
        inputs: ports[n.id].inputs,
        outputs: ports[n.id].outputs,
        badge: (() => {
          const b = badge(n.kind, n.params ?? {}, n.kind === 'fiber_launch' ? launchReport(n.id) : reports[n.id]);
          const m = marginOf(n.id);
          if (!m) return b;
          const t = m.closes ? `Margin ${m.margin >= 0 ? '+' : ''}${m.margin.toFixed(1)} dB${m.atLimit ? '+' : ''} · sens. ${m.sensitivityDbm.toFixed(1)} dBm` : 'Margin < 0 dB: misses the BER target';
          return [b, `${t}${m.stale ? ' (stale)' : ''}`].flat().filter(Boolean);
        })(),
        eye: n.kind === 'eye_diagram' && reports[n.id] ? { counts: result?.eyes?.[n.id], meta: reports[n.id] } : null,
        poincare: n.kind === 'poincare_analyzer' ? (reports[n.id] ?? null) : null,
        constellation: ['coherent_receiver', 'coherent_dsp'].includes(n.kind) ? (reports[n.id] ?? null) : null,
        camera: n.kind === 'camera' ? (reports[n.id] ?? null) : null,
        onscope: ['eye_diagram', 'electrical_spectrum_analyzer', 'poincare_analyzer', 'optical_spectrum_analyzer', 'coherent_receiver', 'coherent_dsp', 'camera'].includes(n.kind) ? openScope : null,
        trace: trace(n.kind, reports[n.id]),
        issue: issueOf(n.id),
        warning: warnOf(n.id),
      },
    }))];
    const badWire = new Set(issues.filter((i) => i.wire !== null && i.wire !== undefined).map((i) => i.wire));
    edges = graph.wires.map((w, i) => {
      const [s, sp] = split(w.from);
      const [t, tp] = split(w.to);
      const o = ports[s]?.outputs.find((p) => p.name === sp);
      const d = o ? domain(o.type) : 'unknown';
      const value = portText(portValues[s]?.[sp]);
      return {
        id: `${w.from}>${w.to}`,
        source: s,
        sourceHandle: sp,
        target: t,
        targetHandle: tp,
        class: `wire ${d}${badWire.has(i) ? ' bad' : ''}`,
        ariaLabel: `Wire from ${w.from} to ${w.to}${value ? `: ${value}` : ''}`,
        data: { value },
      };
    });
  }

  // ---- running -----------------------------------------------------------------------------
  // Hovering a wire shows the value at its source port from the last run.
  let wireTip = $state(null); // { x, y, from, text } relative to the canvas section
  function wireEnter({ edge, event }) {
    const text = edge.data?.value;
    const box = event.currentTarget?.closest?.('.canvas') ?? event.target?.closest?.('.canvas');
    if (!text || !box) return;
    const r = box.getBoundingClientRect();
    wireTip = { x: event.clientX - r.left + 12, y: event.clientY - r.top + 12, from: `${edge.source}.${edge.sourceHandle}`, text };
  }

  async function run() {
    if (!graph) return;
    rebuild();
    const previews = node ? portsOf(node).outputs.map((p) => ({ node: node.id, port: p.name })) : [];
    const fnode = fiberNodeOf(node);
    const fiberReq = fnode ? { node: fnode, kind: facetKind, mode: facetMode, source: fiberSource, n: 160, extent: EXTENT } : null;
    status = 'Running…';
    try {
      const r = await engine.graph($state.snapshot(graph), previews, fiberReq);
      if (!r) return; // superseded
      // A request resolves with the result of the latest graph when a newer one superseded it.
      const total = graph.nodes.length;
      result = { summary: r.summary, ports: r.ports, eyes: r.eyes, previews: r.previews, fiber: r.fiber };
      const s = r.summary;
      status = s.ok
        ? `Computed ${s.computed} of ${total} nodes in ${s.ms.toFixed(0)} ms` + (s.warnings.length ? ` · ${s.warnings.length} warning(s)` : '')
        : `Not simulated: ${s.issues.length} problem(s), see the list below.`;
      stale = false;
      rebuild();
      runs++;
    } catch (e) {
      status = `Error: ${e.message ?? e}`;
    }
  }

  function autosave() {
    const json = JSON.stringify($state.snapshot(graph));
    history.record(json, editKey);
    editKey = null;
    syncHistory();
    try {
      localStorage.setItem(AUTOSAVE, json);
    } catch {
      /* storage full or disabled: autosave is best effort */
    }
  }

  /** After an edit: autosave, then re-run (live) or mark the results as stale. */
  function changed() {
    autosave();
    if (live) run();
    else {
      stale = true;
      status = 'Changed – press Run to simulate.';
      rebuild();
    }
  }

  /** Run now and record the result in the run list. */
  async function record() {
    await run();
    if (!result?.summary) return;
    const n = study.runs.length + 1;
    study.runs.push(
      makeRun($state.snapshot(graph), result.summary, {
        label: `Run ${n}`,
        eyes: withData ? result.eyes : undefined,
        previews: withData ? result.previews : undefined,
      })
    );
    message = `Recorded run ${n}${result.summary.ok ? '' : ' (invalid graph: problems recorded, no results)'}.`;
  }

  function load(g, fit = true) {
    graph = normalizeKinds(g);
    graph.layout ??= {};
    const hadLayout = !!graph.layout.positions && Object.keys(graph.layout.positions).length > 0;
    ensurePositions(graph);
    // Graphs without a layout (presets, Python files) get the system-view zones as frames.
    if (!hadLayout && !graph.layout.frames) zoneFrames(graph, (k) => ZONE_OF[k], ZONES);
    selected = null;
    result = null;
    if (fit) view++;
    changed();
  }

  $effect.pre(() => {
    study ??= newStudy({ name: 'lightstone-web', engine: engineVersion });
    if (graph) return;
    let saved = null;
    try {
      saved = JSON.parse(localStorage.getItem(AUTOSAVE) ?? 'null');
    } catch {
      saved = null;
    }
    const linked = linkTarget(location.search, location.hash);
    if (linked?.example && exampleById(linked.example) && !saved?.nodes?.length) {
      // New visitor with an example link: no need to show the start page first.
      openLink(false);
      return;
    }
    if (saved?.nodes?.length) {
      load(saved);
      message = 'Restored your last graph (autosaved in this browser).';
    } else load(JSON.parse(JSON.stringify(EXAMPLES[0].graph())));
    openLink();
  });

  /**
   * Open the graph a link asks for (?example=<id> or #g=<data>, share.js). It replaces the graph
   * on the canvas as one undo step (`replaces`: there was one); the target is then removed from the address, so a reload
   * keeps the user's edits (autosaved) instead of opening the link again.
   */
  async function openLink(replaces = true) {
    const t = linkTarget(location.search, location.hash);
    if (!t) return;
    clearLinkFromAddress();
    try {
      if (t.example) {
        const ex = exampleById(t.example);
        if (!ex) throw new Error(`there is no example “${t.example}”`);
        loadExample(ex);
        message = `Opened the example “${ex.label}” from the link.${replaces ? ' Undo goes back to your previous graph.' : ''}`;
      } else {
        load(await decodeGraph(t.data));
        saveName = 'shared-graph.json';
        message = 'Opened the graph from the link. Undo goes back to your previous graph.';
      }
    } catch (e) {
      message = `Could not open the link: ${e.message ?? e}.`;
    }
  }
  function clearLinkFromAddress() {
    try {
      window.history.replaceState(window.history.state, '', withoutTarget(location.href));
    } catch {
      /* file:// or sandboxed: keep the address */
    }
  }

  /** Copy a link that opens the current graph (with its layout and notes) to the clipboard. */
  async function copyLink() {
    menuOpen = false;
    const pos = positions(graph);
    for (const n of nodes) if (!n.id.startsWith(FRAME) && !n.id.startsWith(NOTE)) pos[n.id] = [Math.round(n.position.x), Math.round(n.position.y)];
    const url = shareUrl(location.href, { data: await encodeGraph($state.snapshot(graph)) });
    const size = `${(url.length / 1024).toFixed(1)} kB`;
    try {
      await navigator.clipboard.writeText(url);
      message = `Link copied (${size}). Anyone who opens it gets this graph, its layout and its text boxes; nothing is uploaded.`;
    } catch {
      prompt(`Copy this link (${size}):`, url);
      message = `Link shown for copying (${size}).`;
    }
    lastLink = url;
  }
  let lastLink = $state(''); // the last copied link (tests read it from the page)

  function selectNote(nid) {
    selected = null;
    selectedFrame = null;
    selectedNote = nid;
    rebuild();
    showInspector();
  }
  function addNoteNow() {
    const pos = Object.values(positions(graph));
    const all = [...pos, ...frames(graph).map((f) => [f.x, f.y]), ...notes(graph).map((n) => [n.x, n.y])];
    const x = all.length ? Math.min(...all.map((p) => p[0])) : 0;
    const y = all.length ? Math.min(...all.map((p) => p[1])) - 220 : 0;
    const id = addNote(graph, [x, y, 380, 180], '### Text\n\nDouble-click to edit. **Markdown**, [links](https://example.com) and math such as $f_{3\\mathrm{dB}}$ work.');
    selectNote(id);
    message = 'Added a text box above the graph. Double-click it to edit; drag its corners to resize.';
    autosave();
  }

  // ---- canvas events -----------------------------------------------------------------------
  function onconnect(c) {
    const from = `${c.source}.${c.sourceHandle}`;
    const to = `${c.target}.${c.targetHandle}`;
    const problem = connectionProblem(graph, ports, from, to);
    if (problem) {
      message = problem;
      rebuild();
      return;
    }
    const other = opticalConflict(graph, ports, from, to);
    if (other) {
      if (confirm(`Light cannot be copied: ${from} already feeds ${other}. Insert a 1×2 splitter?`)) {
        const id = insertSplitter(graph, from, other, to, kindInfo.splitter.params);
        message = `Inserted splitter "${id}".`;
      } else {
        message = 'Not connected: an optical output can feed only one component (use a splitter, or a monitor input).';
        rebuild();
        return;
      }
    } else {
      connect(graph, from, to);
      message = '';
    }
    changed();
  }
  const isValidConnection = (c) =>
    !connectionProblem(graph, ports, `${c.source}.${c.sourceHandle}`, `${c.target}.${c.targetHandle}`);

  function ondelete({ nodes: ns, edges: es }) {
    for (const n of ns) {
      if (n.id.startsWith(FRAME)) {
        removeFrame(graph, n.id.slice(FRAME.length));
        if (selectedFrame === n.id.slice(FRAME.length)) selectedFrame = null;
      } else if (n.id.startsWith(NOTE)) {
        removeNote(graph, n.id.slice(NOTE.length));
        if (selectedNote === n.id.slice(NOTE.length)) selectedNote = null;
      } else removeNode(graph, n.id);
    }
    for (const e of es) removeWire(graph, `${e.source}.${e.sourceHandle}`, `${e.target}.${e.targetHandle}`);
    if (ns.some((n) => n.id === selected)) selected = null;
    changed();
  }
  // Dragging a frame carries the nodes inside it along.
  let carry = null; // { frame, x0, y0, members: { id: [x, y] } }
  function onnodedragstart({ targetNode: t }) {
    if (!t?.id.startsWith(FRAME)) return (carry = null);
    const f = frames(graph).find((x) => `${FRAME}${x.id}` === t.id);
    const pos = positions(graph);
    const members = inFrame(graph, f, sizes()).map((id) => [id, [...pos[id]]]);
    for (const nid of notesInFrame(graph, f)) {
      const n = notes(graph).find((x) => x.id === nid);
      members.push([`${NOTE}${nid}`, [n.x, n.y]]);
    }
    carry = { x0: t.position.x, y0: t.position.y, members: Object.fromEntries(members) };
  }
  function onnodedrag({ targetNode: t }) {
    if (!carry || !t?.id.startsWith(FRAME)) return;
    const [dx, dy] = [t.position.x - carry.x0, t.position.y - carry.y0];
    nodes = nodes.map((n) => (carry.members[n.id] ? { ...n, position: { x: carry.members[n.id][0] + dx, y: carry.members[n.id][1] + dy } } : n));
  }
  function onnodedragstop({ nodes: moved }) {
    const pos = positions(graph);
    const place = (n) => {
      const xy = [Math.round(n.position.x), Math.round(n.position.y)];
      if (n.id.startsWith(FRAME)) {
        const f = frames(graph).find((x) => `${FRAME}${x.id}` === n.id);
        if (f) [f.x, f.y] = xy;
      } else if (n.id.startsWith(NOTE)) {
        const t = notes(graph).find((x) => `${NOTE}${x.id}` === n.id);
        if (t) [t.x, t.y] = xy;
      } else pos[n.id] = xy;
    };
    for (const n of moved) place(n);
    if (carry) for (const n of nodes) if (carry.members[n.id]) place(n);
    carry = null;
    autosave();
  }
  function selectFrame(fid) {
    selected = null;
    selectedNote = null;
    selectedFrame = fid;
    rebuild();
  }
  function frameAround() {
    const ids = nodes.filter((n) => n.selected && !n.id.startsWith(FRAME)).map((n) => n.id);
    const box = bbox(graph, ids.length ? ids : selected ? [selected] : [], sizes()) ?? [0, 0, 400, 200];
    selectFrame(addFrame(graph, 'Frame', box));
    message = ids.length ? `Framed ${ids.length} node(s).` : 'Added a frame; drag and resize it.';
    autosave();
  }
  function zoneFramesNow() {
    zoneFrames(graph, (k) => ZONE_OF[k], ZONES, sizes());
    selectedFrame = null;
    message = 'Frames for the zones Transmitter, Channel, Receiver front end and Data recovery.';
    rebuild();
    autosave();
  }
  function fitFrame(f) {
    const box = bbox(graph, inFrame(graph, f, sizes()), sizes());
    if (box) [f.x, f.y, f.w, f.h] = box.map(Math.round);
    rebuild();
    autosave();
  }

  function select(id) {
    selectedFrame = null;
    selectedNote = null;
    const n = graph.nodes.find((x) => x.id === id);
    if (n) ensureParams(n);
    selected = id;
    paramsText = node ? JSON.stringify(node.params ?? {}, null, 2) : '';
    paramsError = '';
    renameError = '';
    // Previews of the new selection: a cheap cached re-run, unless the graph has pending changes.
    if (live || !stale) run();
    else rebuild();
  }

  // ---- editing -----------------------------------------------------------------------------
  function add(kind) {
    const info = kindInfo[kind];
    const pos = positions(graph);
    const anchor = selected && pos[selected];
    const maxX = Math.max(0, ...Object.values(pos).map((p) => p[0]));
    const at = anchor ? [anchor[0] + 280, anchor[1]] : [maxX + 280, 0];
    const wire = selected ? autoWire(graph, ports, selected, info) : null;
    const id = addNode(graph, kind, info.params, at);
    if (wire) connect(graph, wire.from, `${id}.${wire.input}`);
    // Analyzers and the FFE need the transmitted symbols: wire the only pattern source.
    if (info.inputs.some((p) => p.name === 'ref')) {
      const srcs = graph.nodes.filter((n) => n.kind === 'prbs13q');
      if (srcs.length === 1) connect(graph, `${srcs[0].id}.out`, `${id}.ref`);
    }
    message = wire ? `Added ${LABEL[kind]} "${id}" after "${selected}".` : `Added ${LABEL[kind]} "${id}". Wire it on the canvas or in the inspector.`;
    autosave(); // also records the step for undo
    select(id);
  }
  // Multimode presets: the sliders show the preset's physics; changing it converts the node to a
  // custom fiber (with "Back to OMx").
  let undoConvert = $state(null); // { id, kind, params, type } of the last conversion
  const presetOf = (n) => fiberPresets?.types?.[n.params?.type ?? 'om4'];
  const sliderTarget = $derived(node?.kind === 'mmf' ? { ...(presetOf(node) ?? {}), ...node.params } : node?.params);
  function onParam(path, value) {
    if (node.kind === 'mmf' && isFiberPhysics(path, value) && presetOf(node)) {
      const type = node.params?.type ?? 'om4';
      undoConvert = { id: node.id, type, ...convertToCustomFiber(graph, node.id, presetOf(node)) };
      message = `Converted the ${type.toUpperCase()} preset to a custom fiber: its physics changed.`;
    }
    setPath(node.params, path, value);
    paramsText = JSON.stringify(node.params, null, 2);
    editKey = `param:${node.id}:${path}`;
    changed();
  }
  /** Nested parameter objects (e.g. vcsel.wavelength) may be missing in hand-written graphs. */
  function ensureParams(n) {
    n.params ??= {};
    // Paddle controller: per-paddle arrays (the sliders edit `loops.0`, `angles.1`, …).
    if (n.kind === 'polarization_controller') {
      n.params.loops ??= [3, 6, 3];
      n.params.angles ??= n.params.loops.map(() => 0);
      return;
    }
    // A multimode preset owns no nested physics objects (they would make it invalid).
    if (n.kind === 'mmf' || n.kind === 'smf' || n.kind === 'fmf') return;
    for (const sp of SPECS[n.kind] ?? []) {
      let o = n.params;
      for (const k of sp.path.split('.').slice(0, -1)) o = o[k] ??= {};
    }
  }
  /** Pattern source: pattern and alphabet; PRBS15Q and SSPRQ also set the grid's symbols per period. */
  function setPattern(v) {
    ensureParams(node);
    node.params.levels = v === 'nrz' ? 2 : 4;
    node.params.pattern = v === 'ssprq' || v === 'prbs15q' ? v : 'prbs13q';
    const len = { ssprq: 65535, prbs15q: 32767 }[v] ?? 8191;
    if ((graph.settings.pattern_length ?? 8191) !== len) {
      graph.settings.pattern_length = len;
      message = `Simulation grid set to ${len} symbols per pattern period.`;
    }
    changed();
  }
  function setSwitch(key, v) {
    node.params[key] = v;
    paramsText = JSON.stringify(node.params, null, 2);
    changed();
  }
  function applyParams() {
    try {
      const p = JSON.parse(paramsText);
      if (typeof p !== 'object' || Array.isArray(p) || p === null) throw new Error('parameters must be a JSON object');
      node.params = p;
      paramsError = '';
      changed();
    } catch (e) {
      paramsError = String(e.message ?? e);
    }
  }
  function doRename(v) {
    const old = selected;
    renameError = rename(graph, old, v.trim());
    if (!renameError) {
      selected = v.trim();
      changed();
    }
  }
  function wireInput(port, from) {
    const to = `${node.id}.${port}`;
    if (!from) disconnect(graph, to);
    else {
      const other = opticalConflict(graph, ports, from, to);
      if (other) {
        message = `${from} already feeds ${other}. Insert a splitter (drag the wire on the canvas to be offered one).`;
        return;
      }
      connect(graph, from, to);
    }
    changed();
  }
  const sourceOf = (port) => graph.wires.find((w) => w.to === `${node.id}.${port}`)?.from ?? '';
  const candidates = (inp) =>
    graph.nodes
      .filter((n) => n.id !== node.id)
      .flatMap((n) => ports[n.id].outputs.filter((o) => connects(o.type, inp.type)).map((o) => `${n.id}.${o.name}`));
  function removeSelected() {
    removeNode(graph, selected);
    selected = null;
    changed();
  }

  // ---- undo / redo -------------------------------------------------------------------------
  /** Put a recorded snapshot back (keeps the view and, if it still exists, the selection). */
  function restore(json) {
    if (json == null) return;
    graph = JSON.parse(json);
    if (selected && !graph.nodes.some((n) => n.id === selected)) selected = null;
    if (selectedFrame && !(graph.layout?.frames ?? []).some((f) => f.id === selectedFrame)) selectedFrame = null;
    if (selectedNote && !(graph.layout?.notes ?? []).some((n) => n.id === selectedNote)) selectedNote = null;
    undoConvert = null;
    changed();
  }
  function undo() {
    restore(history.undo());
    syncHistory();
    message = canUndo ? 'Undone.' : 'Undone (nothing more to undo).';
  }
  function redo() {
    restore(history.redo());
    syncHistory();
    message = 'Redone.';
  }
  function onkey(e) {
    const t = e.target;
    if (t?.closest?.('input, textarea, select, [contenteditable="true"]')) return; // native text undo
    if (!(e.ctrlKey || e.metaKey)) return;
    const k = e.key.toLowerCase();
    if (k === 'z' && !e.shiftKey && canUndo) { e.preventDefault(); undo(); }
    else if (((k === 'z' && e.shiftKey) || k === 'y') && canRedo) { e.preventDefault(); redo(); }
  }

  // ---- files and presets -------------------------------------------------------------------
  function loadExample(ex) {
    menuOpen = false;
    examplesOpen = false;
    load(JSON.parse(JSON.stringify(ex.graph())));
    saveName = `${ex.id}.json`;
    message = `Example loaded: ${ex.label}. Undo goes back to your previous graph.`;
  }
  /**
   * Save the graph as a JSON file. Where the browser supports it (Chromium: File System Access
   * API) a save dialog asks for folder and name; elsewhere the name is asked for and the file
   * goes to the browser's download folder (browsers do not let pages choose other folders).
   */
  async function save() {
    menuOpen = false;
    const pos = positions(graph);
    for (const n of nodes) pos[n.id] = [Math.round(n.position.x), Math.round(n.position.y)];
    const text = JSON.stringify($state.snapshot(graph), null, 2);
    if (typeof window.showSaveFilePicker === 'function') {
      try {
        const h = await window.showSaveFilePicker({
          suggestedName: saveName,
          types: [{ description: 'Lightstone graph (JSON)', accept: { 'application/json': ['.json'] } }],
        });
        const w = await h.createWritable();
        await w.write(text);
        await w.close();
        saveName = h.name;
        message = `Saved ${h.name}.`;
      } catch (e) {
        if (e?.name !== 'AbortError') message = `Could not save: ${e.message ?? e}`;
      }
      return;
    }
    let name = prompt('File name (this browser saves to its download folder):', saveName);
    if (name === null) return;
    name = name.trim() || saveName;
    if (!/\.json$/i.test(name)) name += '.json';
    const blob = new Blob([text], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = name;
    a.click();
    URL.revokeObjectURL(a.href);
    saveName = name;
    message = `Saved ${name} to the download folder.`;
  }
  async function openFile(ev) {
    const input = ev.currentTarget; // gone after the first await
    const f = input.files?.[0];
    if (!f) return;
    try {
      const g = JSON.parse(await f.text());
      if (!Array.isArray(g.nodes) || !Array.isArray(g.wires ?? [])) throw new Error('not a Lightstone graph (needs "nodes" and "wires")');
      g.wires ??= [];
      g.settings ??= {};
      load(g);
      saveName = f.name;
      message = `Loaded ${f.name}.`;
    } catch (e) {
      message = `Could not load ${f.name}: ${e.message ?? e}`;
    }
    input.value = ''; // allow reopening the same file
  }
  function relayout() {
    autoLayout(graph);
    zoneFrames(graph, (k) => ZONE_OF[k], ZONES);
    view++;
    rebuild();
    autosave();
  }

  /** Fiber node shown for the selection: the fiber itself, or the fiber a connector feeds. */
  function fiberNodeOf(n) {
    if (!n) return null;
    if (['mmf', 'smf', 'fmf', 'custom_fiber'].includes(n.kind)) return n.id;
    if (n.kind === 'connector') {
      const w = graph.wires.find((x) => x.from === `${n.id}.out`);
      const t = w && graph.nodes.find((x) => x.id === split(w.to)[0]);
      return ['mmf', 'smf', 'fmf', 'custom_fiber'].includes(t?.kind) ? t.id : null;
    }
    return null;
  }

  function loadRun(r) {
    load(JSON.parse(JSON.stringify(r.graph)));
    message = `Loaded the graph of “${r.label || r.id}”.`;
  }

  // ---- inspector width ---------------------------------------------------------------------
  function dragSplit(ev) {
    const x0 = ev.clientX;
    const w0 = inspW;
    const move = (e) => (inspW = Math.min(900, Math.max(300, w0 - (e.clientX - x0))));
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }
  function keySplit(e) {
    if (e.key === 'ArrowLeft') inspW = Math.min(900, inspW + 40);
    else if (e.key === 'ArrowRight') inspW = Math.max(300, inspW - 40);
    else return;
    e.preventDefault();
  }

  // ---- settings ----------------------------------------------------------------------------
  function setSetting(k, v) {
    graph.settings[k] = v;
    changed();
  }

  // ---- inspector results -------------------------------------------------------------------
  const liveRows = $derived(node ? liveValues(node.kind, reports[node.id]) : []);
  const eyeReport = $derived(node?.kind === 'eye_diagram' ? reports[node.id] : null);
  const eyeCounts = $derived(eyeReport ? result?.eyes?.[node.id] : null);
  function previewSeries(p) {
    if (!p) return null;
    const ui = (i) => i / p.sps;
    if (p.type === 'electrical') {
      const scale = p.quantity === 'voltage' ? 1e3 : p.quantity === 'current' ? 1e3 : 1;
      return {
        unit: p.quantity === 'voltage' ? 'mV' : p.quantity === 'current' ? 'mA' : 'drive (0…1)',
        series: [
          { points: Array.from(p.signal, (v, i) => [ui(i), v * scale]), color: '#5b6478', kind: 'line', label: 'noisy' },
          { points: Array.from(p.noiseless, (v, i) => [ui(i), v * scale]), color: '#6cb6ff', kind: 'line', label: 'noiseless' },
        ],
      };
    }
    if (p.type === 'optical') {
      return { unit: 'mW (detected, all light)', series: [{ points: Array.from(p.power, (v, i) => [ui(i), v * 1e3]), color: '#f08a5d', kind: 'line' }] };
    }
    return null;
  }
  // A step profile has no α slider.
  const specsOf = (k) => (SPECS[k] ?? []).filter((sp) => !(sp.path === 'profile.alpha' && node?.params?.profile?.kind === 'step')
    && !(sp.path.startsWith('dispersion.') && !node?.params?.dispersion));
  /** Dispersion models of the single-mode fiber (docs/model/smf.md): the mode solver's, or the 802.3 formula. */
  const SMF_DISPERSION = {
    fiber: null,
    ieee_min: { zero_dispersion_wavelength: 1324e-9, dispersion_slope: 92 },
    ieee_max: { zero_dispersion_wavelength: 1300e-9, dispersion_slope: 92 },
    typical: { zero_dispersion_wavelength: 1313.4e-9, dispersion_slope: 86 },
  };
  function smfDispersionKey(d) {
    if (!d) return 'fiber';
    const k = Object.entries(SMF_DISPERSION).find(([, v]) => v && v.zero_dispersion_wavelength === d.zero_dispersion_wavelength && v.dispersion_slope === d.dispersion_slope);
    return k ? k[0] : 'custom';
  }
  const fiberView = $derived(result?.fiber && result.fiber.node === fiberNodeOf(node) ? result.fiber : null);
  // Light launched by a mode-group multiplexer has no launch beam: show the guided intensity.
  $effect(() => {
    if (fiberView?.by_group && facetKind === 0) {
      facetKind = 1;
      run();
    }
  });
  const topModes = $derived(fiberView ? [...fiberView.modes].sort((a, b) => b.launched_power - a.launched_power).slice(0, 10) : []);
  const facetLabels = ['VCSEL launch intensity at the fiber facet', 'Guided intensity at the span output', 'Selected fiber mode field'];
  const fmt = (v, d = 2) => (v === null || v === undefined || !isFinite(v) ? '—' : Number(v).toFixed(d));
</script>

<svelte:window onkeydown={onkey} onhashchange={() => openLink()} onclick={(e) => { if (!e.target.closest?.('.menu')) { menuOpen = false; settingsOpen = false; examplesOpen = false; } }} />

<div class="editor">
  <div class="toolbar" role="toolbar" aria-label="Graph editor">
    <div class="menu">
      <button type="button" class="menubtn" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => { menuOpen = !menuOpen; examplesOpen = false; }}>☰ Menu</button>
      {#if menuOpen}
        <div class="dropdown" role="menu" aria-label="File">
          <button type="button" role="menuitem" onclick={save}>Save graph as…<span class="kbd">JSON file: choose folder and name</span></button>
          <button type="button" role="menuitem" onclick={() => { menuOpen = false; fileInput.click(); }}>Load graph…<span class="kbd">JSON file</span></button>
          <button type="button" role="menuitem" onclick={() => { menuOpen = false; load(emptyGraph()); message = 'New empty graph. Undo goes back to your previous graph.'; }}>New empty graph</button>
          <button type="button" role="menuitem" onclick={copyLink}>Copy link to this graph<span class="kbd">opens it with its text boxes; the graph is inside the link</span></button>
        </div>
      {/if}
    </div>
    <div class="menu">
      <button type="button" class="menubtn exbtn" aria-haspopup="menu" aria-expanded={examplesOpen} onclick={() => { examplesOpen = !examplesOpen; menuOpen = false; settingsOpen = false; }}>▤ Examples</button>
      {#if examplesOpen}
        <div class="dropdown examples" role="menu" aria-label="Example graphs">
          {#each GROUPS_OF_EXAMPLES as grp}
            {@const items = EXAMPLES.filter((e) => e.group === grp)}
            <div class="folder" class:open={openFolder === grp}>
              <button type="button" class="fhead" aria-expanded={openFolder === grp} onclick={() => (openFolder = openFolder === grp ? null : grp)}>
                <span class="chev" aria-hidden="true">{openFolder === grp ? '▾' : '▸'}</span>{grp}<span class="count">{items.length}</span>
              </button>
              <div class="fitems" hidden={openFolder !== grp}>
                {#each items as ex}
                  <button type="button" role="menuitem" onclick={() => loadExample(ex)}>{ex.label}<span class="kbd">{ex.note}</span></button>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
    <input bind:this={fileInput} type="file" accept=".json,application/json" class="sr-only" tabindex="-1" aria-hidden="true" onchange={openFile} />
    <button type="button" onclick={undo} disabled={!canUndo} title="Undo (Ctrl+Z)" aria-label="Undo">↶ Undo</button>
    <button type="button" onclick={redo} disabled={!canRedo} title="Redo (Ctrl+Shift+Z / Ctrl+Y)" aria-label="Redo">↷ Redo</button>
    <span class="sepv" aria-hidden="true"></span>
    <button type="button" class="desk" onclick={relayout}>Auto layout</button>
    <button type="button" class="desk" onclick={frameAround} title="Frame the selected nodes (shift-click or drag a box to select several)">+ Frame</button>
    <button type="button" class="desk" onclick={zoneFramesNow} title="Replace the frames with the system-view zones">Zone frames</button>
    <button type="button" class="desk" onclick={addNoteNow} title="Add a text box (Markdown with $math$) on the canvas">+ Text</button>
    <span class="sepv" aria-hidden="true"></span>
    <button type="button" class="addbtn" aria-expanded={paletteOpen} aria-controls="palette" onclick={() => (paletteOpen = !paletteOpen)}>{paletteOpen ? '✕ Close' : '+ Add'}</button>
    <button type="button" class="run" onclick={record} title="Simulate and add the result to the run list">▶ Run</button>
    <button type="button" class="bench3d" onclick={() => (benchOpen = true)} title="The graph as an optical bench in 3D (illustrative)">3D bench</button>
    <div class="menu settings-menu">
      <button type="button" class="menubtn setbtn" aria-haspopup="dialog" aria-expanded={settingsOpen} onclick={() => { settingsOpen = !settingsOpen; examplesOpen = false; }}>⚙ Settings</button>
      {#if settingsOpen}
        <div class="dropdown settings" role="dialog" aria-label="Simulation settings">
          <p class="mhead">Simulation settings (whole graph)</p>
          <label class="row">Symbol rate
            <span class="baud">
              <input type="text" inputmode="decimal" value={String((graph.settings.baud ?? 53.125e9) / 1e9)} aria-label="Symbol rate in GBd"
                onchange={(e) => { const v = parseNum(e.currentTarget.value); if (v > 0 && v <= 400) { setSetting('baud', v * 1e9); e.currentTarget.value = String(v); } else e.currentTarget.value = String((graph.settings.baud ?? 53.125e9) / 1e9); }} /> GBd
            </span>
          </label>
          <p class="hint">= {bitRate()} line rate. Driver, receive filter, analyzers and TDECQ follow it; the VCSEL bandwidth (in GHz) does not.</p>
          <div class="presets" role="group" aria-label="Common symbol rates">
            {#each BAUD_PRESETS as [v, lab]}
              <button type="button" class:on={Math.abs((graph.settings.baud ?? 0) - v) < 1} onclick={() => setSetting('baud', v)} title={lab}>{String(v / 1e9)}</button>
            {/each}
          </div>
          {#each slowVcsels() as w}<p class="err">{w}</p>{/each}
          <label class="row">Samples per UI
            <select value={graph.settings.sps ?? 16} onchange={(e) => setSetting('sps', Number(e.currentTarget.value))}>
              {#each [4, 8, 16] as v}<option value={v}>{v}</option>{/each}
            </select>
          </label>
          <label class="row">Pattern periods ({graph.settings.pattern_length ?? 8191} symbols)
            <input type="number" min="1" max="8" value={graph.settings.pattern_periods ?? 1} onchange={(e) => setSetting('pattern_periods', Number(e.currentTarget.value))} />
          </label>
          <label class="row">Mode resolution
            <select value={graph.settings.resolution ?? 'mode_group'} onchange={(e) => setSetting('resolution', e.currentTarget.value)}>
              <option value="mode">per LP mode</option><option value="mode_group">per mode group</option>
            </select>
          </label>
          <label class="row">Signal level
            <select value={graph.settings.level ?? 'power'} onchange={(e) => setSetting('level', e.currentTarget.value)}>
              <option value="power">power</option><option value="stokes">Stokes</option><option value="field">field</option>
            </select>
          </label>
          {#if graph.nodes.some((n) => n.kind === 'eml')}<p class="hint">EML links: <b>field</b> propagates the laser's complex envelope through the fiber's dispersion (exact); <b>power</b> uses the small-signal model, equal at 2 km, optimistic with chirp at ≥ 10 km (validation V23).</p>{/if}
          <label class="row">Seed <input type="number" min="0" value={graph.settings.seed ?? 0} onchange={(e) => setSetting('seed', Number(e.currentTarget.value))} /></label>
          <p class="hint">Browser default: 8 samples/UI (results agree with 16 to &lt; 0.002 dB TDECQ without RIN).</p>
          <button type="button" onclick={() => (settingsOpen = false)}>Close</button>
        </div>
      {/if}
    </div>
    <label class="tl"><input type="checkbox" bind:checked={live} onchange={() => live && stale && run()} /> Live update</label>
    <label class="tl desk"><input type="checkbox" bind:checked={withData} /> Record eyes and waveforms</label>
  </div>
  {#if message}<p class="message" role="status">{message}
    {#if undoConvert && message.startsWith('Converted the')}
      <button type="button" class="linkbtn" onclick={() => {
        const n = graph.nodes.find((x) => x.id === undoConvert.id);
        if (n) { n.kind = undoConvert.kind; n.params = undoConvert.params; message = `Back to the ${undoConvert.type.toUpperCase()} preset.`; undoConvert = null; changed(); }
      }}>Back to {undoConvert.type.toUpperCase()}</button>
    {/if}</p>{/if}

  <div class="cols" style="--insp: {inspW}px">
    <nav class="palette" class:open={paletteOpen} id="palette" aria-label="Component palette">
      <p class="hint">{phone ? 'Tap' : 'Click'} to add{selected ? ` after “${selected}”` : ''}.</p>
      {#each GROUPS as grp}
        {@const shut = !!palClosed[grp.name]}
        <h3><button type="button" class="ghead" aria-expanded={!shut} onclick={() => togglePal(grp.name)}><span class="chev" aria-hidden="true">{shut ? '▸' : '▾'}</span>{grp.name}</button></h3>
        {#if !shut}
          {#each grp.kinds as k}
            {#if kindInfo[k]}
              <button type="button" class="pal" onclick={() => { add(k); if (phone) paletteOpen = false; }} aria-label="Add {LABEL[k]}">
                <GraphSymbol kind={k} />{PALETTE_LABEL[k] ?? LABEL[k]}
              </button>
            {/if}
          {/each}
        {/if}
      {/each}
      <p class="legend">
        <span class="dot optical"></span>optical <span class="dot electrical"></span>electrical <span class="dot data"></span>data
      </p>
    </nav>

    <section class="canvas" bind:this={canvasEl} aria-label="Graph canvas. Drag from an output port (right) to an input port (left) to wire. Delete removes the selection.">
      {#key view}
        <SvelteFlow
          bind:nodes
          bind:edges
          {nodeTypes}
          colorMode="dark"
          fitView
          minZoom={0.2}
          deleteKey={['Delete', 'Backspace']}
          {isValidConnection}
          {onconnect}
          {ondelete}
          {onnodedragstop}
          {onnodedragstart}
          {onnodedrag}
          onnodeclick={({ node: n }) => { if (n.id.startsWith(FRAME)) selectFrame(n.id.slice(FRAME.length)); else if (n.id.startsWith(NOTE)) selectNote(n.id.slice(NOTE.length)); else { select(n.id); showInspector(); } }}
          elevateNodesOnSelect={false}
          onpaneclick={() => { selectedFrame = null; selectedNote = null; select(null); }}
          onedgepointerenter={wireEnter}
          onedgepointerleave={() => (wireTip = null)}
          proOptions={{ hideAttribution: false }}
        >
          <Background gap={20} />
          <Controls />
          {#if !phone}<MiniMap pannable zoomable width={150} height={100} />{/if}
        </SvelteFlow>
      {/key}
      {#if wireTip}<div class="wiretip" role="tooltip" style="left: {wireTip.x}px; top: {wireTip.y}px">{wireTip.from}: {wireTip.text}</div>{/if}
      <p class="status" class:stale aria-live="polite" data-runs={runs}>{status}</p>
    </section>

    <!-- WAI-ARIA window splitter: a focusable separator is interactive (drag or arrow keys). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="split" role="separator" aria-orientation="vertical" aria-label="Resize the inspector" aria-valuenow={inspW} aria-valuemin="300" aria-valuemax="900" tabindex="0" onpointerdown={dragSplit} onkeydown={keySplit}></div>
    <aside class="inspector" aria-label="Inspector" bind:this={inspectorEl}>
      {#if phone}<button type="button" class="backgraph" onclick={() => canvasEl?.scrollIntoView({ behavior: 'smooth', block: 'start' })}>↑ Back to the graph</button>{/if}
      {#if selectedFrame && frames(graph).find((f) => f.id === selectedFrame)}
        {@const f = frames(graph).find((x) => x.id === selectedFrame)}
        <div class="card">
          <h2>Frame</h2>
          <label class="row">Label <input type="text" bind:value={f.label} oninput={() => { rebuild(); editKey = `frame-label:${f.id}`; autosave(); }} /></label>
          <p class="hint">Contains: {inFrame(graph, f, sizes()).join(', ') || 'no nodes'}. Dragging the frame moves these nodes too; drag its corners to resize.</p>
          <button type="button" onclick={() => fitFrame(f)}>Fit to its nodes</button>
          <button type="button" onclick={() => { const id = duplicateFrame(graph, f.id, sizes()); selectFrame(id); message = 'Duplicated the frame and its nodes (new noise seeds); wires from outside feed the copy too.'; changed(); }}>Duplicate (e.g. another lane)</button>
          <button type="button" class="danger" onclick={() => { removeFrame(graph, f.id); selectedFrame = null; rebuild(); autosave(); }}>Remove frame</button>
        </div>
      {:else if selectedNote && notes(graph).find((n) => n.id === selectedNote)}
        {@const t = notes(graph).find((x) => x.id === selectedNote)}
        <div class="card">
          <h2>Text</h2>
          <label class="col">Markdown ($…$ and $$…$$ for math)
            <textarea class="notetext" rows="16" bind:value={t.text} oninput={() => { rebuild(); editKey = `note:${t.id}`; autosave(); }}></textarea>
          </label>
          <p class="hint">Double-click the text on the canvas to edit it there. Links open in a new tab; links to <code>?example=…</code> open an example. Raw HTML is shown as text. Text boxes are saved with the graph and in shared links; the engine ignores them.</p>
          <button type="button" class="danger" onclick={() => { removeNote(graph, t.id); selectedNote = null; rebuild(); autosave(); }}>Remove text</button>
        </div>
      {:else if node}
        {@const info = portsOf(node)}
        <div class="card">
          <h2>{LABEL[node.kind] ?? node.kind} <span class="tag">{kindInfo[node.kind]?.linear ? 'linear' : 'nonlinear / sink'}</span></h2>
          <label class="row">Node id
            <input type="text" value={node.id} onchange={(e) => doRename(e.currentTarget.value)} aria-describedby="rename-err" />
          </label>
          {#if renameError}<p id="rename-err" class="err">{renameError}</p>{/if}

          {#if specsOf(node.kind).length}
            {#key node.id}
              <ParamEditor specs={specsOf(node.kind)} target={sliderTarget} idPrefix="g-{node.id}" onchange={onParam} />
            {/key}
          {/if}
          {#each SWITCHES[node.kind] ?? [] as [key, lab, def]}
            <label class="check"><input type="checkbox" checked={!!(node.params[key] ?? def)} onchange={(e) => setSwitch(key, e.currentTarget.checked)} /> {lab}</label>
          {/each}
          {#if node.kind === 'mmf'}
            <label class="row">Fiber type
              <select value={node.params.type ?? 'om4'} onchange={(e) => setSwitch('type', e.currentTarget.value)}>
                {#each MMF_TYPES as t}<option value={t}>{t.toUpperCase()} (minimum spec)</option>{/each}
              </select>
            </label>
            <p class="hint">Preset: only length, attenuation (≤ 3.5 dB/km) and extra loss belong to it. Changing any other slider converts it to a custom fiber.</p>
          {/if}
          {#if node.kind === 'smf'}
            <label class="row">Dispersion
              <select value={smfDispersionKey(node.params.dispersion)} onchange={(e) => { const v = e.currentTarget.value; if (v === 'fiber') { delete node.params.dispersion; changed(); } else if (v !== 'custom') setSwitch('dispersion', { ...SMF_DISPERSION[v] }); else setSwitch('dispersion', { ...(node.params.dispersion ?? SMF_DISPERSION.typical) }); }}>
                <option value="fiber">from the fiber (mode solver, λ₀ ≈ 1314 nm)</option>
                <option value="ieee_min">802.3 worst case, most negative (λ₀ 1324 nm)</option>
                <option value="ieee_max">802.3 worst case, most positive (λ₀ 1300 nm)</option>
                <option value="typical">typical installed fiber (λ₀ 1313.4 nm, S₀ 0.086)</option>
                <option value="custom">custom λ₀ / S₀</option>
              </select>
            </label>
            <label class="check"><input type="checkbox" checked={!!node.params.rotation} onchange={(e) => { if (e.currentTarget.checked) setSwitch('rotation', { seed: Math.floor(Math.random() * 1e9) }); else { delete node.params.rotation; changed(); } }} /> Polarization rotation (birefringence: fixed random rotation, needs Signal level stokes/field)</label>
            {#if node.params.rotation}<label class="row">Rotation seed <input type="number" min="0" value={node.params.rotation.seed} onchange={(e) => setSwitch('rotation', { seed: Number(e.currentTarget.value) })} /></label>{/if}
            <label class="check"><input type="checkbox" class="pmdcheck" checked={!!node.params.pmd} onchange={(e) => { if (e.currentTarget.checked) setSwitch('pmd', { ps_per_sqrt_km: 0.1, sections: 100, seed: Math.floor(Math.random() * 1e9) }); else { delete node.params.pmd; changed(); } }} /> Polarization-mode dispersion (PMD: random birefringent sections; mean DGD = coefficient × √length)</label>
            {#if node.params.pmd}
              {@const pm = node.params.pmd}
              <label class="row">PMD coefficient [ps/√km] <input type="text" inputmode="decimal" class="pmdcoef" value={pm.ps_per_sqrt_km} onchange={(e) => { const v = parseNum(e.currentTarget.value); if (v >= 0 && v <= 10) setSwitch('pmd', { ...pm, ps_per_sqrt_km: v }); }} /></label>
              <label class="row">Sections <input type="number" min="1" max="10000" value={pm.sections} onchange={(e) => setSwitch('pmd', { ...pm, sections: Math.max(1, Number(e.currentTarget.value)) })} /></label>
              <label class="row">Fiber realization (seed) <input type="number" min="0" value={pm.seed} onchange={(e) => setSwitch('pmd', { ...pm, seed: Number(e.currentTarget.value) })} /></label>
              <p class="hint">Mean DGD {(pm.ps_per_sqrt_km * Math.sqrt((node.params.length ?? 2000) / 1000)).toFixed(2)} ps over this span. Modern fiber 0.02–0.1 ps/√km, old installed fiber up to 1 ps/√km. Each seed is one fiber; the DGD of a fiber is random (Maxwell distributed around the mean). Exact at the field level; at the power and stokes levels first-order PMD.</p>
            {/if}
            <p class="hint">G.652 preset: step-index core, single mode above ≈ 1250 nm. The 802.3 worst cases give, for example, −11.7 … +6.6 ps/nm for 400GBASE-FR4 (2 km, 1264.5–1337.5 nm).</p>
          {/if}
          {#if node.kind === 'mmf' || node.kind === 'custom_fiber' || node.kind === 'fmf'}
            {@const xtKey = node.kind === 'custom_fiber' ? 'mode_coupling' : 'crosstalk_db_per_km'}
            {@const xt = node.kind === 'custom_fiber' ? node.params.mode_coupling?.crosstalk_db_per_km : node.params.crosstalk_db_per_km}
            {@const setXt = (v) => setSwitch(xtKey, node.kind === 'custom_fiber' ? { crosstalk_db_per_km: v } : v)}
            {#if node.kind !== 'fmf'}
              <label class="check"><input type="checkbox" class="mgcheck" checked={xt !== undefined && xt !== null} onchange={(e) => { if (e.currentTarget.checked) setXt(-30); else { delete node.params[xtKey]; changed(); } }} /> Coupling between mode groups along the fiber (needed for mode-group multiplexing)</label>
              {#if xt !== undefined && xt !== null}
                <label class="row">Group coupling [dB/km] <input type="text" inputmode="decimal" class="mgxt" value={xt} onchange={(e) => { const v = parseNum(e.currentTarget.value); if (v >= -80 && v <= -5) setXt(v); }} /></label>
                <p class="hint">Power moved into each neighbouring principal mode group per km (first-order coupled-power model, docs/model/fmf.md).</p>
              {/if}
            {/if}
          {/if}
          {#if node.kind === 'custom_fiber'}
            <label class="row">Profile
              <select value={node.params.profile?.kind ?? 'graded'} onchange={(e) => setSwitch('profile', e.currentTarget.value === 'step' ? { kind: 'step' } : { kind: 'graded', alpha: node.params.profile?.alpha ?? 2.0777 })}>
                <option value="graded">graded index (α)</option>
                <option value="step">step index</option>
              </select>
            </label>
            <label class="row">Core glass
              <select value={node.params.core_material ?? 'germania_doped'} onchange={(e) => setSwitch('core_material', e.currentTarget.value)}>
                <option value="germania_doped">germania-doped silica</option>
                <option value="fixed_delta">fixed Δ (pure silica, ≤ v0.11)</option>
              </select>
            </label>
          {/if}
          {#if node.kind === 'prbs13q'}
            <label class="row">Pattern
              <select value={(node.params.levels ?? 4) === 2 ? 'nrz' : (node.params.pattern ?? 'prbs13q')} onchange={(e) => setPattern(e.currentTarget.value)}>
                <option value="prbs13q">PAM-4, PRBS13Q (8191 symbols)</option>
                <option value="prbs15q">PAM-4, PRBS15Q (32 767 symbols)</option>
                <option value="ssprq">PAM-4, SSPRQ (65 535 symbols, unverified)</option>
                <option value="nrz">NRZ, PRBS13 (8191 bits)</option>
              </select>
            </label>
            {#if node.params.pattern === 'ssprq'}<p class="hint">SSPRQ sets the grid to 65 535 symbols per period (8 × longer runs). Its construction follows the public IEEE 802.3bs contributions and is not yet checked against the standard (see the model doc).</p>{/if}
            {#if node.params.pattern === 'prbs15q'}<p class="hint">PRBS15Q sets the grid to 32 767 symbols per period (4 × longer runs). It is an instrument pattern, not defined in IEEE 802.3 (see the model doc).</p>{/if}
          {/if}
          {#if node.kind === 'tia'}
            <label class="check"><input type="checkbox" checked={!!node.params.clip}
              onchange={(e) => setSwitch('clip', e.currentTarget.checked ? [0.3, 0.6] : null)} /> Output clipping (makes the TIA nonlinear)</label>
            {#if node.params.clip}
              <div class="pair">
                <label>low [V] <input type="text" inputmode="decimal" value={String(node.params.clip[0])} onchange={(e) => { const v = parseNum(e.currentTarget.value); if (isFinite(v)) { setSwitch('clip', [v, node.params.clip[1]]); e.currentTarget.value = String(v); } else e.currentTarget.value = String(node.params.clip[0]); }} /></label>
                <label>high [V] <input type="text" inputmode="decimal" value={String(node.params.clip[1])} onchange={(e) => { const v = parseNum(e.currentTarget.value); if (isFinite(v)) { setSwitch('clip', [node.params.clip[0], v]); e.currentTarget.value = String(v); } else e.currentTarget.value = String(node.params.clip[1]); }} /></label>
              </div>
            {/if}
          {/if}
          {#if node.kind === 'splitter'}
            <label class="row">Split ratios
              <input type="text" value={(node.params.ratios ?? []).join(', ')}
                onchange={(e) => setSwitch('ratios', e.currentTarget.value.split(',').map((x) => Number(x.trim())).filter((x) => !isNaN(x)))} />
            </label>
          {/if}
          {#if node.kind === 'wdm_mux' || node.kind === 'wdm_demux'}
            <label class="row">Channels [nm]
              <input type="text" value={(node.params.channels ?? []).map((x) => +(x * 1e9).toFixed(3)).join(', ')}
                onchange={(e) => setSwitch('channels', e.currentTarget.value.split(',').map((x) => Number(x.trim())).filter((x) => x > 0).map((x) => x * 1e-9))} />
            </label>
          {/if}
          {#if ['wdm_mux', 'wdm_demux', 'bandpass_filter'].includes(node.kind)}
            <label class="row"><input type="checkbox" checked={node.params.isolation_db === null}
              onchange={(e) => setSwitch('isolation_db', e.currentTarget.checked ? null : 30)} /> Ideal (no isolation floor)</label>
          {/if}
          {#if node.kind === 'electrical_spectrum_analyzer'}
            <label class="row">Channels
              <select value={node.params.channels ?? 1} onchange={(e) => setSwitch('channels', Number(e.currentTarget.value))}>
                {#each [1, 2, 3, 4] as c}<option value={c}>{c}{c > 1 ? ` (in … in${c})` : ' (in)'}</option>{/each}
              </select>
            </label>
            <p class="hint">CH1 is <code>in</code>; CH2 … CH4 are <code>in2</code> … <code>in4</code>. With 2 or more, the Transfer tab shows each channel relative to CH1 (gain, phase, group delay).</p>
          {/if}
          {#if node.kind === 'combiner'}
            <label class="row">Inputs <input type="number" min="2" max="8" value={node.params.inputs ?? 2} onchange={(e) => setSwitch('inputs', Number(e.currentTarget.value))} /></label>
          {/if}
          {#if node.kind === 'driver'}
            <label class="row">Tx FIR taps (pre-emphasis; empty = none)
              <input type="text" placeholder="e.g. -0.05, 1, -0.15" value={(node.params.tx_fir ?? []).join(', ')}
                onchange={(e) => { const t = e.currentTarget.value.split(',').map((x) => x.trim()).filter(Boolean).map(parseNum); if (t.every(isFinite)) setSwitch('tx_fir', t); else e.currentTarget.value = (node.params.tx_fir ?? []).join(', '); }} />
            </label>
            <p class="hint">T-spaced taps such as c₋₁, c₀, c₁, normalized to Σc = 1; the largest tap is the main cursor.</p>
          {/if}
          {#if node.kind === 'tdecq'}
            <label class="row">Precursors
              <select value={node.params.precursors ?? ''} onchange={(e) => setSwitch('precursors', e.currentTarget.value === '' ? null : Number(e.currentTarget.value))}>
                <option value="">auto (main tap in the middle)</option>
                {#each Array.from({ length: node.params.ffe_taps ?? 5 }, (_, i) => i) as p}<option value={p}>{p}</option>{/each}
              </select>
            </label>
            <label class="row">Fiber emulation (802.3db)
              <select value={node.params.fiber_emulation == null ? '' : String(node.params.fiber_emulation)} onchange={(e) => setSwitch('fiber_emulation', e.currentTarget.value === '' ? null : Number(e.currentTarget.value))}>
                <option value="">none (as measured at the input)</option>
                {#each FIBER_EMULATION as [v, lab]}<option value={String(v)}>{lab}</option>{/each}
                {#if node.params.fiber_emulation != null && !FIBER_EMULATION.some(([v]) => v === node.params.fiber_emulation)}<option value={String(node.params.fiber_emulation)}>{(node.params.fiber_emulation / 1e9).toFixed(2)} GHz (custom)</option>{/if}
              </select>
            </label>
          {/if}
          {#if node.kind === 'ffe'}
            <label class="row">Fixed taps (empty = adapt)
              <input type="text" value={(node.params.taps ?? []).join(', ')}
                onchange={(e) => { const t = e.currentTarget.value.split(',').map((x) => x.trim()).filter(Boolean).map(Number); setSwitch('taps', t.length ? t : null); }} />
            </label>
          {/if}

          {#if info.inputs.length}
            <h3>Inputs</h3>
            {#each info.inputs as inp (inp.name)}
              {@const pk = portKind(inp.type)}
              <label class="row">{inp.name} <span class="ptype {pk.domain}" title="{pk.label}: {pk.detail}{inp.monitor ? '. Monitor input: observes only, takes no light.' : ''}"><span class="pdot"></span>{pk.label}{inp.monitor ? ' · monitor' : ''}<span class="pdetail">{pk.detail}</span></span>
                <select value={sourceOf(inp.name)} onchange={(e) => wireInput(inp.name, e.currentTarget.value)}>
                  <option value="">— not connected —</option>
                  {#each candidates(inp) as c}<option value={c}>{c}</option>{/each}
                </select>
              </label>
            {/each}
          {/if}
          {#if info.outputs.length}
            <h3>Outputs</h3>
            <ul class="outs">
              {#each info.outputs as o (o.name)}
                {@const to = graph.wires.filter((w) => w.from === `${node.id}.${o.name}`).map((w) => w.to)}
                {@const pv = portValues[node.id]?.[o.name]}
                {@const pk = portKind(o.type)}
                <li>{o.name} <span class="ptype {pk.domain}" title="{pk.label}: {pk.detail}"><span class="pdot"></span>{pk.label} <span class="pdetail inline">({pk.detail})</span></span> → {to.length ? to.join(', ') : 'not connected'}{#if pv}<br /><span class="pval">{portText(pv)}</span>{/if}</li>
              {/each}
            </ul>
          {/if}

          <details>
            <summary>All parameters (JSON)</summary>
            <textarea rows="8" bind:value={paramsText} aria-label="Parameters as JSON" spellcheck="false"></textarea>
            <button type="button" onclick={applyParams}>Apply</button>
            {#if paramsError}<p class="err">{paramsError}</p>{/if}
          </details>
          {#if nodeSizes(graph)[node.id]}<button type="button" onclick={() => resetSize(node.id)}>Reset node size</button>{/if}
          <button type="button" class="danger" onclick={removeSelected}>Remove node</button>
        </div>

        {#if ['coherent_receiver', 'coherent_dsp'].includes(node.kind) && reports[node.id]?.density}
          <div class="card"><ConstellationView report={reports[node.id]} nodeId={node.id} bind:full={scopeFull} /></div>
        {/if}
        {#if node.kind === 'camera'}
          <div class="card">
            <h2>Camera “{node.id}”</h2>
            <label class="row">Sensor
              <select class="camsensor" value={node.params.sensor ?? 'cmos'} onchange={(e) => setSwitch('sensor', e.currentTarget.value)}>
                <option value="cmos">silicon CMOS (400–1050 nm)</option>
                <option value="ingaas">InGaAs (950–1700 nm)</option>
              </select>
            </label>
            <label class="row">Exposure
              <select class="camexp" value={node.params.exposure == null ? 'auto' : 'manual'} onchange={(e) => { if (e.currentTarget.value === 'auto') { delete node.params.exposure; changed(); } else setSwitch('exposure', reports[node.id]?.exposure ?? 1e-3); }}>
                <option value="auto">automatic (peak at 80 % of the full well)</option>
                <option value="manual">fixed (the current value; edit in JSON)</option>
              </select>
            </label>
            {#if reports[node.id]?.image}<CameraView report={reports[node.id]} nodeId={node.id} bind:full={scopeFull} />{/if}
          </div>
        {/if}
        {#if node.kind === 'fiber_launch' && reports[node.id]}
          {@const fb = fiberAfter(node.id)}
          {@const lr = launchReport(node.id)}
          <div class="card launch">
            <h2>Fiber launch</h2>
            <table class="pt">
              <tbody>
                {#each lr.sources ?? [] as src}
                  <tr><td>Spot (focus) for {src.source}</td><td>{(2 * src.waist * 1e6).toFixed(2)} µm MFD · z<sub>R</sub> {(src.rayleigh_range * 1e6).toFixed(0)} µm</td></tr>
                {/each}
                <tr><td>Focusing NA</td><td>{lr.na.toFixed(3)}</td></tr>
                <tr><td>Lens (loss and clear aperture)</td><td>{(100 * lr.transmission).toFixed(1)} %</td></tr>
                {#if lr.coupled > 0}
                  <tr class="tot"><td>Coupled into “{fb}”</td><td>{(100 * lr.coupled).toFixed(1)} % of the beam</td></tr>
                  <tr class="tot"><td>Launch efficiency</td><td>{(100 * lr.coupled * lr.transmission).toFixed(1)} % · {(10 * Math.log10(lr.coupled * lr.transmission)).toFixed(2)} dB</td></tr>
                {/if}
              </tbody>
            </table>
            {#if !fb}<p class="hint">Connect a fiber to the output to see the coupling and the alignment map.</p>{/if}
          </div>
          {#if fb}
            <div class="card"><LaunchMapView {engine} fiber={fb} params={node.params} report={reports[node.id]} {runs} /></div>
          {/if}
        {/if}
        {#if MARGIN_KINDS[node.kind]}
          {@const m = margins[node.id] ?? {}}
          {@const r = marginOf(node.id)}
          {@const pts = marginPoints(graph, ports, node.id)}
          {@const dbm = (w) => (w > 0 ? (10 * Math.log10(w / 1e-3)).toFixed(1) : '—')}
          <div class="card margin">
            <h2>Link budget <span class="tag">simulated sensitivity</span></h2>
            <label class="row">BER target
              <select class="margintarget" value={m.targetKey ?? MARGIN_KINDS[node.kind]} onchange={(e) => { (margins[node.id] ??= {}).targetKey = e.currentTarget.value; }}>
                {#each Object.entries(TARGETS) as [k, t]}<option value={k}>{t.label}</option>{/each}
              </select>
            </label>
            <label class="row">Add loss at
              <select class="marginat" value={m.at ?? (pts[0] ? `${pts[0].from}>${pts[0].to}` : '')} onchange={(e) => { (margins[node.id] ??= {}).at = e.currentTarget.value; }}>
                {#each pts as w, i}<option value={`${w.from}>${w.to}`}>{w.from} → {w.to}{i === 0 ? ' (receiver input)' : ''}</option>{/each}
              </select>
            </label>
            <p class="hint">The simulation adds loss at that point until the BER reaches the target: that loss is the margin, the power there minus the margin the receiver sensitivity (for this transmitter and channel).</p>
            <button type="button" class="computemargin" disabled={m.running || !pts.length} onclick={() => computeMargin(node.id)}>{m.running ? `Computing… run ${m.step ?? 0}` : r ? 'Recompute' : 'Compute margin'}</button>
            {#if m.error}<p class="err">{m.error}</p>{/if}
            {#if r}
              {#if r.stale}<p class="hint stale">The graph changed since: recompute for current numbers.</p>{/if}
              <table class="pt budget">
                <thead><tr><th>Part</th><th>Power</th><th>Δ</th></tr></thead>
                <tbody>
                  {#each r.rows as row, i}
                    <tr><td>{row.id} <span class="dim">{LABEL[row.kind] ?? row.kind}</span></td><td>{dbm(row.pout)} dBm</td><td>{row.gainDb === null ? (i === 0 ? 'source' : '') : `${row.gainDb > 0 ? '+' : ''}${row.gainDb.toFixed(1)} dB`}</td></tr>
                  {/each}
                  <tr class="tot"><td>Power at {r.at.to}</td><td>{dbm(r.power)} dBm</td><td></td></tr>
                  {#if r.closes}
                    <tr><td>Sensitivity (BER {r.target.toExponential(1)})</td><td>{r.sensitivityDbm.toFixed(1)} dBm</td><td></td></tr>
                    <tr class="tot"><td>Margin</td><td class="ok">{r.margin >= 0 ? '+' : ''}{r.margin.toFixed(1)} dB{r.atLimit ? ' or more' : ''}</td><td></td></tr>
                  {:else}
                    <tr class="tot"><td>Margin</td><td class="bad">&lt; 0 dB</td><td></td></tr>
                  {/if}
                </tbody>
              </table>
              <p class="hint">BER now {r.ber0 === 0 ? '0' : r.ber0.toExponential(1)} · {r.steps} simulation runs{node.kind !== 'pam4_analyzer' ? ' · counted BER, or the BER from the SNR below 10 counted errors' : ''}.{r.closes ? '' : ' The link misses the target already; the search does not go below 0 dB of extra loss.'}</p>
            {/if}
          </div>
        {/if}
        {#if node.kind === 'qam_source'}
          <div class="card">
            <label class="row">Modulation format
              <select class="qamfmt" value={node.params.format ?? 'qpsk'} onchange={(e) => setSwitch('format', e.currentTarget.value)}>
                <option value="qpsk">QPSK (2 bits/symbol)</option>
                <option value="16qam">16-QAM (4 bits/symbol)</option>
              </select>
            </label>
          </div>
        {/if}
        {#if node.kind === 'iq_dac'}
          <div class="card">
            <label class="row">Pulse shape
              <select class="dacpulse" value={node.params.pulse ?? 'rrc'} onchange={(e) => setSwitch('pulse', e.currentTarget.value)}>
                <option value="rrc">root-raised cosine (Nyquist)</option>
                <option value="nrz">rectangular (NRZ)</option>
              </select>
            </label>
          </div>
        {/if}
        {#if node.kind === 'coherent_receiver' || node.kind === 'coherent_dsp'}
          <div class="card">
            <label class="row">Phase recovery
              <select value={node.params.cpr ?? 'auto'} onchange={(e) => setSwitch('cpr', e.currentTarget.value)}>
                <option value="auto">automatic (Viterbi–Viterbi for QPSK, blind phase search for 16-QAM)</option>
                <option value="viterbi_viterbi">Viterbi–Viterbi (4th power)</option>
                <option value="blind_phase_search">blind phase search</option>
                <option value="off">off (one constant phase)</option>
              </select>
            </label>
            <label class="row">CD compensation
              <select value={node.params.cd_compensation_ps_nm === undefined || node.params.cd_compensation_ps_nm === null ? 'auto' : 'off'} onchange={(e) => { if (e.currentTarget.value === 'auto') { delete node.params.cd_compensation_ps_nm; changed(); } else setSwitch('cd_compensation_ps_nm', 0); }}>
                <option value="auto">ideal (the link's accumulated dispersion{node.kind === 'coherent_dsp' ? ', from the front end' : ''})</option>
                <option value="off">off</option>
              </select>
            </label>
          </div>
        {/if}
        {#if node.kind === 'optical_spectrum_analyzer' && reports[node.id]?.power_dbm}
          <div class="card"><OsaView report={reports[node.id]} nodeId={node.id} bind:full={scopeFull} /></div>
        {/if}
        {#if node.kind === 'poincare_analyzer' && reports[node.id]}
          <div class="card"><PoincareSphere report={reports[node.id]} nodeId={node.id} bind:full={scopeFull} label="Poincaré sphere of {node.id}" /></div>
        {/if}
        {#if eyeReport && eyeCounts}
          <div class="card">
            <h2>Eye diagram “{node.id}” <button type="button" class="mini" onclick={(e) => canvasPNG(e.currentTarget.closest('.card').querySelector('canvas'), `eye-${safe(node.id)}.png`)}>PNG</button></h2>
            {#key node.id}
              <ScopeEye {engine} nodeId={node.id} report={eyeReport} counts={eyeCounts} bind:full={scopeFull}
                tdecqs={Object.entries(reports).filter(([, r]) => r?.type === 'tdecq').map(([id, r]) => ({ id, db: r.tdecq_db ?? null }))} />
            {/key}
          </div>
        {/if}
        {#if node.kind === 'electrical_spectrum_analyzer' && reports[node.id]?.frequency}
          <div class="card">
            <h2>Electrical analyzer “{node.id}”</h2>
            {#key node.id}
              <ElectricalScope {engine} nodeId={node.id} report={reports[node.id]} bind:full={scopeFull} />
            {/key}
          </div>
        {/if}
        {#if fiberView}
          {@const fv = fiberView}
          <div class="card">
            <h2>Fiber facet — {fv.node}</h2>
            {#if fv.sources?.length > 1}
              <label class="row">Light from
                <select class="fibersrc" value={fv.source} onchange={(e) => { fiberSource = Number(e.currentTarget.value); run(); }}>
                  {#each fv.sources as s, i}<option value={i}>{s}</option>{/each}
                </select>
              </label>
              <p class="hint">The views below show one source's light; each source has its own launch{fv.by_group ? ' (here: its mode group from the multiplexer)' : ''}.</p>
            {/if}
            <fieldset class="facetsel">
              <legend class="sr-only">Facet view</legend>
              {#each ['Launch beam', 'Guided intensity', 'Mode field'] as lab, k}
                <label><input type="radio" name="gfacet" value={k} bind:group={facetKind} disabled={k === 0 && (!fv.first_span || fv.by_group)} onchange={() => run()} /> {lab}</label>
              {/each}
            </fieldset>
            {#if facetKind === 2}
              <label class="row">Mode
                <select bind:value={facetMode} onchange={() => run()}>
                  {#each topModes as m}<option value={m.index}>LP{m.l}{m.m} — {(100 * m.launched_power).toFixed(1)} %</option>{/each}
                </select>
              </label>
            {/if}
            <FacetCanvas image={fv.image} n={fv.n} kind={fv.kind} extent={EXTENT} coreRadius={fv.fiber.core_radius} offset={fv.metrics.offset ?? 0} label={facetLabels[fv.kind]} />
            {#if fv.group_power.length}
              <figure class="groups">
                <figcaption>Power per principal mode group at the span output{fv.sources?.length > 1 ? ` (light from ${fv.sources[fv.source]})` : ''}</figcaption>
                <div class="bars" role="img" aria-label="Bar chart of power per mode group">
                  {#each fv.group_power as gp, g}
                    <div class="bar" style="height: {Math.max(1, (100 * gp) / Math.max(...fv.group_power))}%" title="group {g + 1}: {(100 * gp).toFixed(2)} %"></div>
                  {/each}
                </div>
                <div class="axis"><span>g = 1</span><span>g = {fv.group_power.length}</span></div>
              </figure>
            {/if}
          </div>
          <div class="card">
            <h2>Fiber — component view</h2>
            <FiberZoom summary={fv} />
          </div>
        {/if}
        {#each info.outputs as o (o.name)}
          {@const pv = previewSeries(result?.previews?.[`${node.id}.${o.name}`])}
          {#if pv}
            <div class="card">
              <h2>Signal at {node.id}.{o.name}
                <button type="button" class="mini" onclick={(e) => svgFile(e.currentTarget.closest('.card').querySelector('svg'), `signal-${safe(node.id)}-${o.name}.svg`)}>SVG</button>
                <button type="button" class="mini" onclick={(e) => svgPNG(e.currentTarget.closest('.card').querySelector('svg'), `signal-${safe(node.id)}-${o.name}.png`)}>PNG</button>
              </h2>
              <Plot series={pv.series} xlabel="time [UI]" ylabel={pv.unit} width={420} height={180} label="Signal at {node.id}.{o.name} over 32 symbols" />
            </div>
          {/if}
        {/each}
        {#if docs[DOC[node.kind]]}<MathPanel doc={docs[DOC[node.kind]]} live={liveRows} ports={portsOf(node)} />{/if}
      {:else if graph}
        <div class="card">
          <h2>Graph</h2>
          <p class="hint">{graph.nodes.length} nodes, {graph.wires.length} wires. Select a node to edit it.</p>
          {#if graph.layout?.example}
            {@const ex = graph.layout.example}
            <h3>Example: {ex.label}</h3>
            <p class="exdesc">{ex.describes}</p>
            {#if ex.from_standard?.length}<p class="exk">From the standard</p><ul class="exl">{#each ex.from_standard as x}<li>{x}</li>{/each}</ul>{/if}
            {#if ex.lightstone_defaults?.length}<p class="exk">Lightstone values / assumptions</p><ul class="exl">{#each ex.lightstone_defaults as x}<li>{x}</li>{/each}</ul>{/if}
            {#if ex.validated}<p class="exk">Validated</p><p class="exdesc">{ex.validated}</p>{/if}
          {/if}
          <p class="hint">Symbol rate {fmtBaud(graph.settings.baud)} ({bitRate()}), {graph.settings.sps ?? 16} samples/UI. Change them with <button type="button" class="linkbtn" onclick={(e) => { e.stopPropagation(); settingsOpen = true; if (phone) window.scrollTo({ top: 0, behavior: 'smooth' }); }}>⚙ Settings</button> in the toolbar.</p>
        </div>
      {/if}

      {#if issues.length || warnings.length}
        <div class="card">
          <h2>Problems</h2>
          <ul class="issues">
            {#each issues as i}
              <li class="error">
                {#if i.node}<button type="button" class="linkbtn" onclick={() => select(i.node)}>{i.node}</button>:{:else if i.wire !== null && i.wire !== undefined}wire {graph.wires[i.wire]?.from} → {graph.wires[i.wire]?.to}:{/if}
                {i.message}
              </li>
            {/each}
            {#each warnings as w}
              <li class="warning"><button type="button" class="linkbtn" onclick={() => select(w.node)}>{w.node}</button>: {w.message}</li>
            {/each}
          </ul>
        </div>
      {/if}
    </aside>
  </div>
  {#if benchOpen}
    <Bench3D {engine} {graph} {ports} {portValues} {reports} eyes={result?.eyes ?? {}} {warnings} {issues} {selected} margins={Object.fromEntries(Object.keys(margins).map((k) => [k, marginOf(k)]).filter(([, v]) => v))}
      labelOf={(k) => LABEL[k] ?? k} displayOf={display} badgeOf={badge}
      onselect={(id) => select(id)} onclose={() => (benchOpen = false)}
      onparam={(id, path, value) => {
        const n = graph.nodes.find((x) => x.id === id);
        if (!n) return;
        ensureParams(n);
        setPath(n.params, path, value);
        if (selected === id) paramsText = JSON.stringify(n.params, null, 2);
        editKey = `param:${id}:${path}`;
        changed();
      }}
      onconnect={(from, to) => {
        const [s, sp] = from.split('.');
        const [t, tp] = to.split('.');
        onconnect({ source: s, sourceHandle: sp, target: t, targetHandle: tp });
      }}
      onunplug={(from, to) => { removeWire(graph, from, to); changed(); }} />
  {/if}
  {#if study}
    <div class="results">
      <RunsPanel bind:study onload={loadRun} onmessage={(m) => (message = m)} />
      <SweepPanel {engine} {graph} bind:study onmessage={(m) => (message = m)} />
    </div>
  {/if}
</div>

<style>
  .editor { display: flex; flex-direction: column; gap: 0.5rem; }
  .toolbar { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; }
  .toolbar button:disabled { opacity: 0.45; cursor: default; }
  .toolbar > button, .toolbar > .menu > .menubtn { padding: 0.32rem 0.75rem; font-size: 0.9rem; }
  .menu { position: relative; }
  .dropdown { position: absolute; top: calc(100% + 4px); left: 0; z-index: 50; min-width: 21rem; background: #161b28; border: 1px solid #39425a; border-radius: 6px; padding: 0.3rem; box-shadow: 0 6px 24px #0008; display: flex; flex-direction: column; gap: 0.15rem; }
  .dropdown button { text-align: left; display: flex; flex-direction: column; align-items: flex-start; gap: 0.05rem; width: 100%; }
  .dropdown .kbd { font-size: 0.72rem; color: #8a93a8; }
  .dropdown.examples { min-width: 24rem; max-height: 80vh; overflow-y: auto; }
  .dropdown .fhead { flex-direction: row; align-items: center; gap: 0.4rem; font-weight: 600; }
  .dropdown .fhead .count { margin-left: auto; font-weight: 400; font-size: 0.72rem; color: #8a93a8; }
  .folder.open .fhead { border-color: #f6a03a; }
  .fitems[hidden] { display: none; }
  .fitems { display: flex; flex-direction: column; gap: 0.15rem; padding: 0.15rem 0 0.3rem 1.1rem; }
  .dropdown.settings { min-width: 26rem; padding: 0.6rem 0.8rem; }
  .dropdown.settings button { width: auto; display: inline-block; text-align: center; }
  .dropdown.settings .row { grid-template-columns: 10rem 1fr; }
  .baud { display: flex; align-items: center; gap: 0.4rem; } .baud input { width: 7rem; }
  .presets { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: 0.2rem 0 0.5rem; }
  .presets button.on { border-color: #f6a03a; color: #f6a03a; }
  .mhead { margin: 0.4rem 0.3rem 0.1rem; font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; color: #8a93a8; }
  .tl { font-size: 0.8rem; color: #8a93a8; }
  button { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.2rem 0.55rem; cursor: pointer; font-size: 0.82rem; }
  button:focus-visible, select:focus-visible, input:focus-visible, textarea:focus-visible { outline: 2px solid #f6a03a; }
  .danger { margin-top: 0.6rem; border-color: #7a2a33; }
  .sepv { width: 1px; height: 1.2rem; background: #39425a; margin: 0 0.3rem; }
  .message { margin: 0; font-size: 0.85rem; color: #b9d7ff; }
  /* The row is as tall as the palette, at least the window minus the header: canvas and inspector
     fill it, so they end level with the palette, right above the Runs panel. */
  .cols { display: grid; grid-template-columns: 13rem minmax(0, 1fr) 8px var(--insp); gap: 0.5rem; align-items: stretch; }
  @media (max-width: 1100px) { .cols { grid-template-columns: 10rem minmax(0, 1fr); } .cols .inspector { grid-column: 1 / -1; height: auto; min-height: 0; max-height: 80vh; } .split { display: none; } }
  .addbtn, .backgraph { display: none; }
  /* Phone: one column. Toolbar keeps the essentials, the palette opens with "+ Add", the canvas
     leaves room above and below for scrolling the page, dropdowns span the screen width. */
  @media (max-width: 700px) {
    .toolbar { position: relative; gap: 0.3rem; }
    .toolbar .desk, .toolbar .sepv { display: none; }
    .toolbar button { padding: 0.35rem 0.6rem; font-size: 0.9rem; }
    .addbtn { display: inline-block; }
    .menu { position: static; }
    .dropdown, .dropdown.settings { left: 0; right: 0; min-width: 0; max-height: 75vh; overflow-y: auto; }
    .dropdown.settings .row { grid-template-columns: 8rem 1fr; }
    .cols { grid-template-columns: minmax(0, 1fr); }
    .palette { display: none; }
    .palette.open { display: grid; grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr)); gap: 0.25rem 0.4rem; align-content: start; }
    .palette.open > .hint, .palette.open h3, .palette.open .legend { grid-column: 1 / -1; }
    .palette.open .pal { margin: 0; padding: 0.3rem 0.4rem; }
    .cols .canvas { min-height: 0; height: 62vh; height: 62svh; }
    .cols .inspector { max-height: none; scroll-margin-top: 0.5rem; }
    .backgraph { display: block; margin: 0 0 0.5rem auto; }
    .cols .row { grid-template-columns: minmax(6.5rem, 40%) minmax(0, 1fr); }
  }
  .split { cursor: col-resize; border-radius: 4px; background: #1a1f2c; }
  .split:hover, .split:focus-visible { background: #39425a; outline: none; }
  .run { background: #2d4a2a; border-color: #4f7d48; font-weight: 600; }
  .mini { font-size: 0.7rem; padding: 0 0.35rem; margin-left: 0.3rem; vertical-align: middle; }
  .status.stale { color: #e6d39a; }
  .results { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr); gap: 0.8rem; align-items: start; }
  @media (max-width: 1300px) { .results { grid-template-columns: 1fr; } }
  .facetsel { border: none; padding: 0; margin: 0 0 0.5rem; display: flex; gap: 0.8rem; flex-wrap: wrap; font-size: 0.85rem; }
  .groups { margin: 0.8rem 0 0; }
  .groups figcaption { font-size: 0.8rem; color: #aab3c5; margin-bottom: 0.3rem; }
  .bars { display: flex; align-items: flex-end; gap: 2px; height: 60px; }
  .bar { flex: 1; background: linear-gradient(#f6c56b, #c4512f); border-radius: 2px 2px 0 0; }
  .axis { display: flex; justify-content: space-between; font-size: 0.72rem; color: #8a93a8; }
  .palette { background: #10131c; border: 1px solid #262c3d; border-radius: 8px; padding: 0.5rem; align-self: start; max-height: max(520px, calc(100vh - 190px)); overflow-y: auto; }
  .palette h3 { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.05em; color: #8a93a8; margin: 0.45rem 0 0.15rem; }
  .palette .ghead { background: none; border: none; padding: 0.1rem 0; width: 100%; text-align: left; font: inherit; color: inherit; letter-spacing: inherit; text-transform: inherit; display: flex; gap: 0.35rem; align-items: center; }
  .palette .ghead:hover { color: #c9d1e0; }
  .chev { display: inline-block; width: 0.8em; color: #8a93a8; }
  .pal { display: flex; align-items: center; gap: 0.5rem; width: 100%; text-align: left; margin: 0.12rem 0; padding: 0.1rem 0.4rem; }
  .pal :global(.sym) { width: 33px; height: 21px; }
  .dot { display: inline-block; width: 0.6rem; height: 0.6rem; border-radius: 50%; margin-right: 0.15rem; }
  .dot.optical { background: #f08a5d; }
  .dot.electrical { background: #6cb6ff; }
  .dot.data { background: #b7bfd0; border-radius: 1px; }
  .legend { font-size: 0.72rem; color: #8a93a8; margin-top: 0.8rem; }
  .canvas { position: relative; min-height: max(520px, calc(100vh - 190px)); background: #0c0f17; border: 1px solid #262c3d; border-radius: 8px; overflow: hidden; }
  .canvas .status { position: absolute; left: 0.6rem; bottom: 0.3rem; margin: 0; font-size: 0.78rem; color: #8a93a8; z-index: 5; pointer-events: none; }
  /* Height 0 + min-height 100 %: the inspector never makes the row taller, it fills it and scrolls. */
  .inspector { height: 0; min-height: 100%; overflow-y: auto; }
  .card { background: #10131c; border: 1px solid #262c3d; border-radius: 8px; padding: 0.7rem 0.9rem; margin-bottom: 0.8rem; }
  h2 { font-size: 1rem; margin: 0 0 0.5rem; }
  h3 { font-size: 0.85rem; margin: 0.8rem 0 0.3rem; color: #aab3c5; }
  .exdesc { font-size: 0.85rem; margin: 0.2rem 0 0.4rem; color: #c9d1e0; }
  .exk { font-size: 0.75rem; color: #8a93a8; margin: 0.4rem 0 0.1rem; text-transform: uppercase; letter-spacing: 0.04em; }
  .exl { margin: 0 0 0.3rem 1.1rem; padding: 0; font-size: 0.82rem; color: #c9d1e0; }
  .tag { font-size: 0.7rem; font-weight: 400; color: #8a93a8; border: 1px solid #39425a; border-radius: 3px; padding: 0 0.3rem; margin-left: 0.3rem; }
  .row { display: grid; grid-template-columns: 9.5rem 1fr; gap: 0.4rem; align-items: center; font-size: 0.85rem; margin: 0.3rem 0; }
  .row .ptype { grid-column: 1; font-size: 0.72rem; }
  .ptype { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 0.1rem 0.3rem; font-weight: 600; }
  .ptype.optical { color: #f08a5d; }
  .ptype.electrical { color: #6cb6ff; }
  .ptype.data { color: #c9d1e0; }
  .pdot { width: 0.55rem; height: 0.55rem; border-radius: 50%; background: currentColor; flex: none; }
  .ptype.data .pdot { border-radius: 1px; }
  .pdetail { flex-basis: 100%; font-weight: 400; color: #8a93a8; }
  .pdetail.inline { flex-basis: auto; }
  .row select, .row input, textarea, .pair input { background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.3rem; min-width: 0; }
  .pair { display: flex; gap: 0.8rem; font-size: 0.85rem; }
  .pair input { width: 5rem; }
  .check { display: block; font-size: 0.85rem; margin: 0.3rem 0; }
  .outs { margin: 0; padding-left: 1.1rem; font-size: 0.82rem; }
  .ptype { color: #8a93a8; font-size: 0.72rem; }
  .pval { color: #b9d7ff; font-size: 0.78rem; font-variant-numeric: tabular-nums; }
  .wiretip { position: absolute; z-index: 6; pointer-events: none; background: #1d2333; color: #e6ebf5; border: 1px solid #39425a; border-radius: 4px; padding: 0.15rem 0.45rem; font-size: 0.75rem; white-space: nowrap; font-variant-numeric: tabular-nums; }
  details { margin-top: 0.6rem; font-size: 0.85rem; }
  textarea { width: 100%; box-sizing: border-box; font-family: ui-monospace, monospace; font-size: 0.78rem; margin: 0.3rem 0; }
  .err { color: #ffb4ab; font-size: 0.8rem; margin: 0.2rem 0; }
  .hint { font-size: 0.8rem; color: #aab3c5; margin: 0.2rem 0; }
  label.col { display: flex; flex-direction: column; font-size: 0.85rem; gap: 0.2rem; }
  .notetext { min-height: 14rem; resize: vertical; }
  table.pt { width: 100%; border-collapse: collapse; font-size: 0.78rem; margin-top: 0.4rem; }
  table.pt th, table.pt td { text-align: right; padding: 0.1rem 0.3rem; border-bottom: 1px solid #2a3145; }
  table.pt th:first-child, table.pt td:first-child { text-align: left; }
  table.pt tr.tot td { font-weight: 600; }
  .issues { margin: 0; padding-left: 1.1rem; font-size: 0.82rem; }
  .issues .error { color: #ffb4ab; }
  .margin .ok { color: #8df0a6; font-weight: 600; }
  .margin .bad { color: #ffb4ab; font-weight: 600; }
  .margin .dim { color: #8a93a8; font-size: 0.72rem; }
  .margin .stale { color: #e6d39a; }
  .computemargin { margin: 0.3rem 0; }
  .issues .warning { color: #e6d39a; }
  .linkbtn { background: none; border: none; color: #8cc8ff; padding: 0; text-decoration: underline; font: inherit; }
  :global(.svelte-flow .svelte-flow__edge.wire .svelte-flow__edge-path) { stroke-width: 2; }
  :global(.svelte-flow .svelte-flow__edge.optical .svelte-flow__edge-path) { stroke: #f08a5d; }
  :global(.svelte-flow .svelte-flow__edge.electrical .svelte-flow__edge-path) { stroke: #6cb6ff; }
  :global(.svelte-flow .svelte-flow__edge.data .svelte-flow__edge-path) { stroke: #b7bfd0; stroke-dasharray: 5 4; }
  :global(.svelte-flow .svelte-flow__edge.bad .svelte-flow__edge-path) { stroke: #ff6b6b; stroke-width: 3; }
  :global(.svelte-flow .svelte-flow__edge.selected .svelte-flow__edge-path) { stroke-width: 3.5; }
</style>
