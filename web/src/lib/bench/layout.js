// Layout of the illustrative 3D bench (docs/bench-3d.md): where each node of the graph stands
// on an optical table or on the instrument shelf behind it, where its connectors are, and the
// path of every cable. Pure functions on the graph document (no three.js), so they can be
// tested in Node. Units: metres; x along the table (graph x), y up, z towards the viewer
// (graph y: the graph's top row stands at the back).

/** Graph pixels → metres on the table (1 px = 1 mm; dense graphs are spread by de-overlapping). */
export const PX = 0.001;
/** Height of the instrument shelf's top surface above the table [m]. */
export const SHELF_Y = 0.42;
/** Depth of the shelf [m]. */
export const SHELF_D = 0.4;
const NODE_W = 250; // default node width on the canvas [px] (model.js NODE_SIZE)
const NODE_H = 60;

/**
 * Footprint [width x, depth z, height y] in metres and where a kind stands: on the table
 * (fiber-coupled parts, spools, free-space optics on posts) or on the shelf (bench-top
 * instruments: sources of data, analyzers, AWG).
 */
export const FOOT = {
  // Sources and transmitters
  laser: [0.2, 0.16, 0.08],
  pump_laser: [0.12, 0.1, 0.05],
  eml: [0.09, 0.07, 0.04],
  vcsel: [0.09, 0.07, 0.04],
  driver: [0.08, 0.06, 0.03],
  iq_modulator: [0.17, 0.07, 0.03],
  coherent_transmitter: [0.24, 0.18, 0.09],
  // Fiber
  smf: [0.17, 0.17, 0.07],
  mmf: [0.17, 0.17, 0.07],
  fmf: [0.17, 0.17, 0.07],
  custom_fiber: [0.17, 0.17, 0.07],
  erbium_fiber: [0.13, 0.13, 0.05],
  // Passive optics
  attenuator: [0.1, 0.06, 0.05],
  optical_isolator: [0.08, 0.03, 0.03],
  bias_controller: [0.2, 0.14, 0.07],
  connector: [0.04, 0.025, 0.02],
  fiber_launch: [0.15, 0.1, 0.09],
  camera: [0.09, 0.08, 0.1],
  splitter: [0.09, 0.04, 0.012],
  combiner: [0.09, 0.04, 0.012],
  probe: [0.09, 0.04, 0.012],
  wdm_mux: [0.1, 0.05, 0.015],
  wdm_demux: [0.1, 0.05, 0.015],
  bandpass_filter: [0.08, 0.04, 0.015],
  mode_mux: [0.12, 0.05, 0.02],
  mode_demux: [0.12, 0.05, 0.02],
  edfa: [0.26, 0.2, 0.09],
  polarizer: [0.09, 0.05, 0.1],
  waveplate: [0.09, 0.05, 0.1],
  polarization_controller: [0.2, 0.06, 0.1],
  pbs: [0.08, 0.06, 0.08],
  pbc: [0.08, 0.06, 0.08],
  // Receiver
  pin: [0.06, 0.05, 0.03],
  tia: [0.05, 0.04, 0.02],
  coherent_frontend: [0.13, 0.11, 0.03],
  bessel_thomson: [0.05, 0.025, 0.02],
  ffe: [0.06, 0.04, 0.02],
  receiver_output: [0.06, 0.04, 0.02],
};

/** Bench-top instruments on the shelf [width, depth, height]. */
export const INSTRUMENT = {
  optical_spectrum_analyzer: [0.42, 0.36, 0.22],
  electrical_spectrum_analyzer: [0.38, 0.34, 0.2],
  eye_diagram: [0.4, 0.3, 0.24],
  pam4_analyzer: [0.4, 0.3, 0.24],
  tdecq: [0.4, 0.3, 0.24],
  coherent_dsp: [0.44, 0.34, 0.26],
  coherent_receiver: [0.44, 0.34, 0.26],
  poincare_analyzer: [0.3, 0.28, 0.14],
  power_meter: [0.15, 0.09, 0.24],
  iq_dac: [0.4, 0.32, 0.18],
  prbs13q: [0.36, 0.3, 0.14],
  qam_source: [0.33, 0.23, 0.22],
};

/** Footprint of a kind not modelled yet: a labelled box. */
export const GENERIC = [0.08, 0.06, 0.04];
/** Table parts with a display on the shelf (a monitor with the camera's software) [w, d, h]. */
export const DISPLAY_OF = { camera: [0.34, 0.16, 0.3] };

export const placeOf = (kind) => (INSTRUMENT[kind] ? 'shelf' : 'table');
export const footOf = (kind) => INSTRUMENT[kind] ?? FOOT[kind] ?? GENERIC;
/** True if the kind has its own 3D model (else the generic labelled box). */
export const modelled = (kind) => !!(INSTRUMENT[kind] || FOOT[kind]);

const split = (ref) => {
  const i = ref.lastIndexOf('.');
  return i < 0 ? [ref, ''] : [ref.slice(0, i), ref.slice(i + 1)];
};
const domainOf = (ty) => (ty?.startsWith('electrical') ? 'electrical' : ty === 'data' ? 'data' : ty === 'optical' ? 'optical' : 'unknown');

/** Push apart boxes {x, z, w, d} that overlap (in place), along x; at least `gap` between them. */
function deoverlap(items, gap) {
  items.sort((a, b) => a.x - b.x || a.z - b.z);
  for (let iter = 0; iter < 8; iter++) {
    let moved = false;
    for (let i = 0; i < items.length; i++) {
      for (let j = i + 1; j < items.length; j++) {
        const a = items[i], b = items[j];
        const ox = (a.w + b.w) / 2 + gap - Math.abs(b.x - a.x);
        const oz = (a.d + b.d) / 2 + gap - Math.abs(b.z - a.z);
        if (ox > 0 && oz > 0) {
          b.x += b.x >= a.x ? ox : -ox;
          moved = true;
        }
      }
    }
    if (!moved) break;
  }
}

/** Connector positions of a part: inputs on the left face, outputs on the right face (table);
 *  for an instrument all on the lower front panel, inputs left of outputs. */
function connectors(part, inputs, outputs) {
  const pos = {};
  const dir = {};
  if (part.place === 'table') {
    // Bias ports (DC voltages of a bias controller and the modulator's bias inputs) sit on the
    // back face of a source and the front face of a receiver, away from the RF and light ports.
    const isBias = (p) => p.name.startsWith('bias_');
    const bias = (list, side) => {
      const l = list.filter(isBias);
      l.forEach((p, i) => {
        const key = `${side}:${p.name}`;
        const front = side === 'in' ? 1 : -1;
        pos[key] = [part.x + (i - (l.length - 1) / 2) * 0.022, part.y + Math.min(0.02, part.h / 2), part.z + front * part.d / 2];
        dir[key] = [0, 0, front];
      });
    };
    bias(inputs, 'in');
    bias(outputs, 'out');
    inputs = inputs.filter((p) => !isBias(p));
    outputs = outputs.filter((p) => !isBias(p));
    const put = (list, side) => {
      const n = list.length;
      const step = Math.min(0.022, part.d / (n + 1));
      list.forEach((p, i) => {
        const key = `${side}:${p.name}`;
        pos[key] = [part.x + (side === 'in' ? -1 : 1) * part.w / 2, part.y + Math.min(0.02, part.h / 2), part.z + (i - (n - 1) / 2) * step];
        dir[key] = [side === 'in' ? -1 : 1, 0, 0];
      });
    };
    put(inputs, 'in');
    put(outputs, 'out');
  } else {
    const all = [...inputs.map((p) => ['in', p]), ...outputs.map((p) => ['out', p])];
    const n = all.length;
    const span = Math.min(part.w * 0.8, 0.05 * n);
    all.forEach(([side, p], i) => {
      const key = `${side}:${p.name}`;
      pos[key] = [part.x - span / 2 + (n === 1 ? span / 2 : (i * span) / (n - 1)), part.y + 0.035, part.z + part.d / 2];
      dir[key] = [0, 0, 1];
    });
  }
  return { pos, dir };
}

const add = (a, b, k = 1) => [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]];

/**
 * The bench of a graph.
 * - `graph`: the graph document (nodes, wires, layout.positions, layout.sizes).
 * - `ports`: per node id `{ inputs: [{name, type}], outputs: [{name, type}] }`.
 * - `portValues`: per node id, per output port, the run's port summary (`average_power` [W]
 *   for optical ports), or `{}`.
 * Returns `{ table: {x0, x1, z0, z1}, shelf: {x0, x1, z0, z1, y} | null, parts, cables }`.
 */
export function benchLayout(graph, ports, portValues = {}) {
  const pos = graph?.layout?.positions ?? {};
  const sizes = graph?.layout?.sizes ?? {};
  const nodes = graph?.nodes ?? [];
  const center = (n) => {
    const p = pos[n.id] ?? [0, 0];
    const s = sizes[n.id] ?? [NODE_W, NODE_H];
    return [p[0] + s[0] / 2, p[1] + s[1] / 2];
  };
  const cs = nodes.map(center);
  const minX = Math.min(0, ...cs.map((c) => c[0]));
  const minY = Math.min(...cs.map((c) => c[1]), 0);
  const parts = nodes.map((n, i) => {
    const [w, d, h] = footOf(n.kind);
    return { id: n.id, kind: n.kind, params: n.params ?? {}, place: placeOf(n.kind), modelled: modelled(n.kind),
      x: (cs[i][0] - minX) * PX, z: (cs[i][1] - minY) * PX, y: 0, w, d, h };
  });
  const onTable = parts.filter((p) => p.place === 'table');
  const onShelf = parts.filter((p) => p.place === 'shelf');
  // A camera stands on the table; its display (a monitor with the profiler software) is on the
  // shelf, in the instruments' row (`p.display`, world coordinates, with its USB cable).
  const cams = onTable.filter((p) => DISPLAY_OF[p.kind]);
  deoverlap(onTable, 0.03);
  // Table: around the parts, in 0.3 m steps (breadboards come in 300 mm multiples), at least 0.9 × 0.6 m.
  const snap = (v, f) => f(v / 0.3) * 0.3;
  const tx = onTable.length ? [Math.min(...onTable.map((p) => p.x - p.w / 2)), Math.max(...onTable.map((p) => p.x + p.w / 2))] : [0, 0.9];
  const tz = onTable.length ? [Math.min(...onTable.map((p) => p.z - p.d / 2)), Math.max(...onTable.map((p) => p.z + p.d / 2))] : [0, 0.3];
  const table = { x0: snap(tx[0] - 0.15, Math.floor), x1: snap(tx[1] + 0.15, Math.ceil), z0: snap(tz[0] - 0.2, Math.floor), z1: snap(tz[1] + 0.2, Math.ceil) };
  if (table.x1 - table.x0 < 0.9) table.x1 = table.x0 + 0.9;
  if (table.z1 - table.z0 < 0.6) table.z1 = table.z0 + 0.6;
  // Shelf behind the table; instruments in one row, ordered by their graph x.
  let shelf = null;
  if (onShelf.length || cams.length) {
    const front = table.z0 - 0.02; // the shelf's front edge
    for (const p of onShelf) {
      p.z = front - p.d / 2 - 0.01; // fronts flush with the shelf's front edge
      p.y = SHELF_Y;
    }
    const disp = cams.map((p) => {
      const [w, d, h] = DISPLAY_OF[p.kind];
      return { cam: p, x: p.x, y: SHELF_Y, z: front - d / 2 - 0.01, w, d, h };
    });
    // One row: overlap only along x.
    const row = [...onShelf, ...disp].map((p) => ({ ref: p, x: p.x, z: 0, w: p.w, d: 0.01 }));
    deoverlap(row, 0.04);
    for (const r of row) r.ref.x = r.x;
    const all = [...onShelf, ...disp];
    const sx = [Math.min(...all.map((p) => p.x - p.w / 2)) - 0.05, Math.max(...all.map((p) => p.x + p.w / 2)) + 0.05];
    shelf = { x0: Math.min(sx[0], table.x0), x1: Math.max(sx[1], table.x1), z0: table.z0 - SHELF_D - 0.02, z1: table.z0 - 0.02, y: SHELF_Y };
    for (const d of disp) {
      const { cam, ...at } = d;
      // USB cable: from the camera's back, along the table to its back edge, up the shelf
      // front, past the stand's base plate into the back of the monitor's neck.
      const c0 = [cam.x + 0.005, 0.06, cam.z - 0.023];
      const edge = table.z0 + 0.04;
      const nz = at.z - at.d * 0.12 - 0.008; // back of the monitor's neck
      const l0 = [at.x, SHELF_Y + 0.03, nz];
      const side = at.x - at.w * 0.21 - 0.02; // beside the stand's base plate
      const cable = [c0, [c0[0] + 0.02, 0.02, c0[2] - 0.01], [c0[0] + 0.03, 0.006, c0[2] - 0.04], [c0[0] * 0.5 + side * 0.5, 0.006, edge],
        [side, SHELF_Y - 0.06, front + 0.02], [side, SHELF_Y + 0.004, front - 0.03], [side, SHELF_Y + 0.004, nz - 0.02],
        [at.x - 0.02, SHELF_Y + 0.012, nz - 0.01], l0];
      cam.display = { ...at, cable };
    }
  }
  // Connectors.
  const byId = Object.fromEntries(parts.map((p) => [p.id, p]));
  for (const p of parts) {
    const pp = ports[p.id] ?? { inputs: [], outputs: [] };
    Object.assign(p, connectors(p, pp.inputs ?? [], pp.outputs ?? []));
  }
  // Cables.
  const fiberMM = new Set(['mmf', 'custom_fiber', 'vcsel']);
  const cables = [];
  for (const w of graph?.wires ?? []) {
    const [s, sp] = split(w.from);
    const [t, tp] = split(w.to);
    const a = byId[s], b = byId[t];
    const p0 = a?.pos[`out:${sp}`], p1 = b?.pos[`in:${tp}`];
    if (!p0 || !p1) continue;
    const ty = (ports[s]?.outputs ?? []).find((o) => o.name === sp)?.type;
    const domain = domainOf(ty);
    const pv = portValues?.[s]?.[sp];
    const power = domain === 'optical' && pv?.average_power > 0 ? pv.average_power : null;
    const biasWire = domain === 'electrical' && sp.startsWith('bias_');
    const jacket = biasWire ? 'bias' : domain !== 'optical' ? domain : fiberMM.has(a.kind) || fiberMM.has(b.kind) ? 'multimode' : 'singlemode';
    const d0 = a.dir[`out:${sp}`], d1 = b.dir[`in:${tp}`];
    const q0 = add(p0, d0, 0.04), q1 = add(p1, d1, 0.04);
    const LIE = 0.006; // a cable lying on the table
    let points;
    if (a.place === 'table' && b.place === 'table') {
      const mid = [(q0[0] + q1[0]) / 2, LIE, (q0[2] + q1[2]) / 2 + 0.03];
      points = [p0, q0, [q0[0] + 0.02 * d0[0], LIE, q0[2]], mid, [q1[0] + 0.02 * d1[0], LIE, q1[2]], q1, p1];
    } else if (a.place === 'shelf' && b.place === 'shelf') {
      const sag = Math.max(SHELF_Y - 0.12, SHELF_Y - 0.05 - 0.1 * Math.abs(p1[0] - p0[0]));
      points = [p0, q0, [(q0[0] + q1[0]) / 2, sag, Math.max(q0[2], q1[2]) + 0.04], q1, p1];
    } else {
      // Between the shelf and the table: down the shelf front, along the table's back edge.
      const [ps, qs, pt, qt] = a.place === 'shelf' ? [p0, q0, p1, q1] : [p1, q1, p0, q0];
      const edge = table.z0 + 0.06;
      const path = [ps, qs, [qs[0], SHELF_Y - 0.08, qs[2] + 0.02], [qs[0] * 0.6 + qt[0] * 0.4, LIE, edge], [qt[0], LIE, Math.min(qt[2], edge + 0.05)], qt, pt];
      points = a.place === 'shelf' ? path : path.reverse();
    }
    cables.push({ from: w.from, to: w.to, domain, jacket, power, points });
  }
  return { table, shelf, parts, cables };
}

/** Parts list (illustrative bill of materials): `[{ kind, count, ids }]`, most common first. */
export function partsList(layout) {
  const m = new Map();
  for (const p of layout.parts) {
    const e = m.get(p.kind) ?? { kind: p.kind, count: 0, ids: [] };
    e.count++;
    e.ids.push(p.id);
    m.set(p.kind, e);
  }
  return [...m.values()].sort((a, b) => b.count - a.count || a.kind.localeCompare(b.kind));
}

/** Glow of an optical cable from its power: 0 at ≤ −30 dBm, 1 at ≥ +20 dBm (log scale). */
export function glow(power) {
  if (!(power > 0)) return 0;
  const dbm = 10 * Math.log10(power / 1e-3);
  return Math.max(0, Math.min(1, (dbm + 30) / 50));
}

/**
 * Controls that can be turned on the bench: parameter path, range, step, display unit and
 * scale (display = value × scale). Values outside the range are clamped while turning.
 */
export const CONTROLS = {
  attenuator: { path: 'loss_db', label: 'Attenuation', min: 0, max: 30, step: 0.1, unit: 'dB', def: 0 },
  laser: { path: 'power_dbm', label: 'Laser power', min: -10, max: 20, step: 0.1, unit: 'dBm', def: 13 },
  edfa: { path: 'pump_power', label: 'Pump power', min: 0, max: 1, step: 0.005, unit: 'mW', scale: 1e3, def: 0.1 },
  iq_dac: { path: 'v_pp', label: 'Drive voltage', min: 0, max: 6, step: 0.05, unit: 'Vpp', def: 1.8 },
  waveplate: { path: 'angle', label: 'Waveplate angle', min: -Math.PI / 2, max: Math.PI / 2, step: Math.PI / 360, unit: '°', scale: 180 / Math.PI, def: 0 },
  polarizer: { path: 'angle', label: 'Polarizer angle', min: -Math.PI / 2, max: Math.PI / 2, step: Math.PI / 360, unit: '°', scale: 180 / Math.PI, def: 0 },
  polarization_controller: { path: 'angles.#', label: 'Paddle # angle', min: -Math.PI / 2, max: Math.PI / 2, step: Math.PI / 360, unit: '°', scale: 180 / Math.PI, def: 0 },
  // A fiber launch: the stage's three micrometers and the two tilt screws of the lens mount.
  fiber_launch: [
    { path: 'x', label: 'Stage X', min: -10e-6, max: 10e-6, step: 0.05e-6, unit: 'µm', scale: 1e6, def: 0 },
    { path: 'y', label: 'Stage Y', min: -10e-6, max: 10e-6, step: 0.05e-6, unit: 'µm', scale: 1e6, def: 0 },
    { path: 'z', label: 'Stage Z', min: -300e-6, max: 300e-6, step: 1e-6, unit: 'µm', scale: 1e6, def: 0 },
    { path: 'tilt_x', label: 'Tilt X', min: -0.06, max: 0.06, step: 0.0005, unit: 'mrad', scale: 1e3, def: 0 },
    { path: 'tilt_y', label: 'Tilt Y', min: -0.06, max: 0.06, step: 0.0005, unit: 'mrad', scale: 1e3, def: 0 },
  ],
};

/** The controls of a part as a list (paddles expanded to one per paddle). */
export function controlsOf(kind, params = {}, node = '') {
  const c = CONTROLS[kind];
  if (!c) return [];
  if (Array.isArray(c)) return c.map((x) => ({ node, ...x }));
  if (c.path.includes('#')) {
    const n = (params.loops ?? [3, 6, 3]).length;
    return Array.from({ length: n }, (_, i) => ({ node, ...c, path: c.path.replace('#', String(i)), label: c.label.replace('#', String(i + 1)) }));
  }
  return [{ node, ...c }];
}
