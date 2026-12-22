// Checks and analyses of the 3D bench (docs/bench-3d.md): the light path through a part with
// its power budget, approximate laser classes of the accessible emission, physical checks
// (photodiode overload, multimode light into single-mode parts), the engine's problems per
// part, and the plug logic of the bench's jacks. Pure functions on the graph and the run's
// port values; no three.js.

const split = (ref) => {
  const i = ref.lastIndexOf('.');
  return i < 0 ? [ref, ''] : [ref.slice(0, i), ref.slice(i + 1)];
};
const typeOf = (ports, id, port, side) => (ports[id]?.[side === 'in' ? 'inputs' : 'outputs'] ?? []).find((p) => p.name === port)?.type;
const isOptical = (t) => t === 'optical';
const dbm = (w) => 10 * Math.log10(w / 1e-3);

/** Kinds that emit light, and the wavelength [m] they emit (from their parameters). */
export function emittedWavelength(kind, q = {}) {
  switch (kind) {
    case 'laser': return 2.998e8 / (2.998e8 / (q.wavelength ?? 1550e-9) + (q.frequency_offset ?? 0));
    case 'coherent_transmitter': return q.wavelength ?? 1550e-9;
    case 'eml': return q.eml?.wavelength ?? 1310e-9;
    case 'vcsel': return q.vcsel?.wavelength ?? 850e-9;
    case 'pump_laser': return q.wavelength ?? 980e-9;
    case 'edfa': return 1550e-9; // ASE in the C band (plus the amplified signals, found upstream)
    default: return null;
  }
}

/**
 * Class 1 accessible emission limit [W] for continuous emission from a small source at
 * wavelength `lam` [m] (IEC 60825-1:2014, approximate; RP Photonics, "Laser safety classes"):
 * 0.39 mW·C4 for 700–1050 nm (C4 = 10^(0.002(λ/nm − 700)), 5 above 1050 nm, so 1.95 mW up to
 * 1200 nm), 15.6 mW for 1200–1400 nm (edition 2, C7 = 8; edition 3 raises the limit there,
 * so this is conservative), 10 mW above 1400 nm. Class 3R: 5 × Class 1, at most 0.5 W;
 * Class 3B: up to 0.5 W.
 */
export function class1Limit(lam) {
  const n = lam * 1e9;
  if (n < 700) return 0.39e-3;
  if (n < 1050) return 0.39e-3 * 10 ** (0.002 * (n - 700));
  if (n < 1200) return 0.39e-3 * 5;
  if (n < 1400) return 15.6e-3;
  return 10e-3;
}

/** Approximate laser class ('1', '3R', '3B', '4') of average power `p` [W] at `lam` [m]. */
export function laserClass(p, lam) {
  if (!(p > 0)) return '1';
  const c1 = class1Limit(lam);
  if (p <= c1) return '1';
  if (p <= Math.min(5 * c1, 0.5)) return '3R';
  if (p <= 0.5) return '3B';
  return '4';
}

/** Optical wires of the graph as { from: [node, port], to: [node, port], key }. */
function opticalWires(graph, ports) {
  return (graph?.wires ?? [])
    .map((w) => ({ w, f: split(w.from), t: split(w.to) }))
    .filter(({ f }) => isOptical(typeOf(ports, f[0], f[1], 'out')))
    .map(({ w, f, t }) => ({ from: f, to: t, key: `${w.from}>${w.to}` }));
}

/** Average optical power [W] at an output port from the run, or null. */
const outPower = (portValues, id, port) => {
  const v = portValues?.[id]?.[port];
  return v?.type === 'optical' && v.average_power >= 0 ? v.average_power : null;
};

/**
 * The light path through part `id`: every part connected to it by optical wires (up- and
 * downstream), in signal order (sources first), with the power budget
 * rows [{ id, kind, pin, pout, gainDb }] (W, null where there is no light), the wires on
 * the path (keys "from>to"), and the analyzers reached from the path by any wire.
 */
export function lightPath(graph, ports, portValues, id) {
  const ow = opticalWires(graph, ports);
  const nodes = new Set([id]);
  for (let grown = true; grown;) {
    grown = false;
    for (const w of ow) {
      const a = nodes.has(w.from[0]), b = nodes.has(w.to[0]);
      if (a !== b) {
        nodes.add(a ? w.to[0] : w.from[0]);
        grown = true;
      }
    }
  }
  const wires = ow.filter((w) => nodes.has(w.from[0]) && nodes.has(w.to[0]));
  // Signal order (Kahn); a loop, if any, keeps the remaining parts at the end.
  const indeg = Object.fromEntries([...nodes].map((n) => [n, 0]));
  for (const w of wires) indeg[w.to[0]]++;
  // Among the parts whose inputs are all known, take the one first in the graph: a chain
  // reads in one piece (laser → modulator → fiber …) before the next source joins.
  const order = [];
  const graphOrder = (graph?.nodes ?? []).map((n) => n.id);
  const ready = [...nodes].filter((n) => indeg[n] === 0);
  while (ready.length) {
    ready.sort((a, b) => graphOrder.indexOf(a) - graphOrder.indexOf(b));
    const n = ready.shift();
    order.push(n);
    for (const w of wires) if (w.from[0] === n && --indeg[w.to[0]] === 0) ready.push(w.to[0]);
  }
  for (const n of nodes) if (!order.includes(n)) order.push(n);
  const kind = Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, n.kind]));
  const rows = order.map((n) => {
    const ins = wires.filter((w) => w.to[0] === n).map((w) => outPower(portValues, w.from[0], w.from[1]));
    const outs = (ports[n]?.outputs ?? []).filter((p) => isOptical(p.type)).map((p) => outPower(portValues, n, p.name));
    const sum = (xs) => (xs.length && xs.every((x) => x !== null) ? xs.reduce((a, b) => a + b, 0) : null);
    const pin = ins.length ? sum(ins) : null;
    const pout = outs.length ? sum(outs) : null;
    const gainDb = pin > 0 && pout > 0 ? dbm(pout) - dbm(pin) : null;
    return { id: n, kind: kind[n], pin, pout, gainDb };
  });
  // Analyzers reached downstream from the path by any wires (electrical too).
  const reach = new Set(order);
  for (let grown = true; grown;) {
    grown = false;
    for (const w of graph?.wires ?? []) {
      const [f] = split(w.from), [t] = split(w.to);
      if (reach.has(f) && !reach.has(t) && !typeOf(ports, t, split(w.to)[1], 'in')?.startsWith('data')) {
        reach.add(t);
        grown = true;
      }
    }
  }
  // Terminal parts (no outputs): analyzers and DSPs.
  const analyzers = [...reach].filter((n) => !(ports[n]?.outputs ?? []).length);
  return { nodes: order, wires: wires.map((w) => w.key), rows, analyzers };
}

/** Wavelengths [m] of the light at part `id`: emitted by it or by the sources upstream. */
function wavelengthsAt(graph, ports, id) {
  const ow = opticalWires(graph, ports);
  const byId = Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, n]));
  const seen = new Set([id]);
  const stack = [id];
  const out = [];
  while (stack.length) {
    const n = stack.pop();
    const lam = emittedWavelength(byId[n]?.kind, byId[n]?.params ?? {});
    if (lam) out.push(lam);
    for (const w of ow) if (w.to[0] === n && !seen.has(w.from[0])) {
      seen.add(w.from[0]);
      stack.push(w.from[0]);
    }
  }
  return out;
}

/**
 * Sources that a back-reflection can destabilize or destroy, and the kinds that already protect
 * them when they follow directly: an isolator, or an amplifier (commercial EDFAs have isolators
 * at input and output). The simulation has no reflections; this is a rule on the graph.
 */
const NEEDS_ISOLATOR = new Set(['laser', 'eml', 'pump_laser']);
const ISOLATES = new Set(['optical_isolator', 'edfa']);

/** Sources without an isolator right after them: [{ node, message }]. */
export function missingIsolators(graph, ports) {
  const kind = Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, n.kind]));
  const out = [];
  for (const n of graph?.nodes ?? []) {
    if (!NEEDS_ISOLATOR.has(n.kind)) continue;
    const next = opticalWires(graph, ports).filter((w) => w.from[0] === n.id).map((w) => kind[w.to[0]]);
    if (!next.length || next.some((k) => ISOLATES.has(k))) continue;
    out.push({
      node: n.id,
      message: `No optical isolator after “${n.id}”: light reflected by the connectors and parts downstream can make a laser unstable and can destroy it. Put an isolator directly at its output (the simulation has no reflections; this is a reminder, not a result).`,
    });
  }
  return out;
}

/** Typical overload of a PIN photodiode receiver [W] (+3 dBm; illustrative, not a datasheet). */
export const PIN_OVERLOAD = 2e-3;
const MULTIMODE_OUT = new Set(['mmf', 'custom_fiber', 'vcsel']);
const SINGLE_MODE_IN = new Set(['smf', 'fmf', 'edfa', 'erbium_fiber', 'iq_modulator', 'coherent_frontend', 'coherent_receiver', 'polarization_controller', 'mode_mux']);

/**
 * Checks of the bench, per part: { node, level: 'error' | 'warning' | 'laser', message,
 * laserClass?, power?, wavelength? }.
 * - the engine's problems (`issues`, errors) and `warnings` from the last run;
 * - photodiode overload, multimode light into single-mode parts;
 * - laser class of the accessible emission at each part's optical outputs (above Class 1).
 */
export function benchChecks({ graph, ports = {}, portValues = {}, issues = [], warnings = [] }) {
  const out = [];
  const kind = Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, n.kind]));
  for (const i of issues) {
    const w = i.wire !== null && i.wire !== undefined ? graph?.wires?.[i.wire] : null;
    const node = i.node ?? (w ? split(w.to)[0] : null);
    if (node) out.push({ node, level: 'error', message: i.message });
  }
  for (const w of warnings) if (w.node) out.push({ node: w.node, level: 'warning', message: w.message });
  const ow = opticalWires(graph, ports);
  for (const w of ow) {
    const p = outPower(portValues, w.from[0], w.from[1]);
    if (kind[w.to[0]] === 'pin' && p > PIN_OVERLOAD) {
      out.push({ node: w.to[0], level: 'warning', message: `${dbm(p).toFixed(1)} dBm into the photodiode: above a typical PIN receiver's overload of about +3 dBm (illustrative; check the datasheet). Add attenuation.` });
    }
    if (MULTIMODE_OUT.has(kind[w.from[0]]) && SINGLE_MODE_IN.has(kind[w.to[0]])) {
      out.push({ node: w.to[0], level: 'warning', message: `Multimode light from “${w.from[0]}” into a single-mode part: in a real setup most of it would not couple into the single-mode fiber.` });
    }
  }
  for (const m of missingIsolators(graph, ports)) out.push({ node: m.node, level: 'warning', message: m.message });
  // Laser classes at the optical outputs (accessible emission at an open connector).
  for (const n of graph?.nodes ?? []) {
    const outs = (ports[n.id]?.outputs ?? []).filter((p) => isOptical(p.type));
    if (!outs.length) continue;
    const p = Math.max(0, ...outs.map((o) => outPower(portValues, n.id, o.name) ?? 0));
    if (!(p > 0)) continue;
    const lams = wavelengthsAt(graph, ports, n.id);
    if (!lams.length) continue;
    // The most restrictive wavelength present.
    const lam = lams.reduce((a, b) => (class1Limit(b) < class1Limit(a) ? b : a));
    const cls = laserClass(p, lam);
    if (cls === '1') continue;
    out.push({
      node: n.id, level: 'laser', laserClass: cls, power: p, wavelength: lam,
      message: `Up to ${(p * 1e3).toPrecision(3)} mW (${dbm(p).toFixed(1)} dBm) at ${(lam * 1e9).toFixed(0)} nm at this part's output: about laser Class ${cls} at an open connector (approximate, from the simulated average power; not a safety assessment).`,
    });
  }
  return out;
}

/**
 * Wire between two jacks clicked on the bench: { from, to } (output → input), or { error }.
 * A jack is { node, port, side: 'in' | 'out', type }.
 */
export function plugPair(a, b) {
  if (!a || !b) return { error: 'Choose two jacks.' };
  if (a.node === b.node) return { error: 'Both jacks are on the same part.' };
  if (a.side === b.side) return { error: `Both are ${a.side === 'in' ? 'inputs' : 'outputs'}: connect an output to an input.` };
  const [o, i] = a.side === 'out' ? [a, b] : [b, a];
  const dom = (t) => (t?.startsWith('electrical') ? 'electrical' : t);
  if (dom(o.type) !== dom(i.type)) return { error: `An ${dom(o.type)} output cannot feed an ${dom(i.type)} input.` };
  return { from: `${o.node}.${o.port}`, to: `${i.node}.${i.port}` };
}
