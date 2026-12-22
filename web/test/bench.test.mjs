// 3D bench (docs/bench-3d.md): layout of parts and cables from a graph, and the three.js scene
// built from it (no WebGL needed: geometry and raycasting run in Node).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { benchLayout, partsList, glow, SHELF_Y, placeOf } from '../src/lib/bench/layout.js';

const parts = JSON.parse(readFileSync(new URL('../../examples/graphs/links/coherent-parts-32gbd.json', import.meta.url), 'utf8'));
const edfa = JSON.parse(readFileSync(new URL('../../examples/graphs/links/edfa-pumps.json', import.meta.url), 'utf8'));

/** Port lists from the wires (names), with the types of the coherent parts. */
function portsFrom(g) {
  const kind = Object.fromEntries(g.nodes.map((n) => [n.id, n.kind]));
  const ty = (id, port) => {
    const k = kind[id];
    if (port === 'ref' || k === 'qam_source' || k === 'prbs13q' || (k === 'iq_dac' && port === 'in')) return 'data';
    if (['i', 'q'].includes(port)) return k === 'coherent_frontend' || k === 'coherent_dsp' ? 'electrical (current)' : 'electrical (voltage)';
    if (k === 'electrical_spectrum_analyzer') return 'electrical';
    return 'optical';
  };
  const p = Object.fromEntries(g.nodes.map((n) => [n.id, { inputs: [], outputs: [] }]));
  for (const w of g.wires) {
    const [s, sp] = w.from.split('.');
    const [t, tp] = w.to.split('.');
    if (!p[s].outputs.some((x) => x.name === sp)) p[s].outputs.push({ name: sp, type: ty(s, sp) });
    if (!p[t].inputs.some((x) => x.name === tp)) p[t].inputs.push({ name: tp, type: ty(t, tp) });
  }
  return p;
}

const overlap = (a, b, gap = 0) => Math.abs(a.x - b.x) < (a.w + b.w) / 2 + gap - 1e-9 && Math.abs(a.z - b.z) < (a.d + b.d) / 2 + gap - 1e-9;

for (const [name, g] of [['coherent-parts-32gbd', parts], ['edfa-pumps', edfa]]) {
  test(`bench layout of ${name}: every node placed, nothing overlaps, cables end at the connectors`, () => {
    const ports = portsFrom(g);
    const L = benchLayout(g, ports, {});
    assert.equal(L.parts.length, g.nodes.length);
    const table = L.parts.filter((p) => p.place === 'table');
    const shelf = L.parts.filter((p) => p.place === 'shelf');
    for (const p of L.parts) assert.equal(p.place, placeOf(p.kind));
    for (const p of shelf) assert.equal(p.y, SHELF_Y);
    for (let i = 0; i < table.length; i++) for (let j = i + 1; j < table.length; j++) assert.ok(!overlap(table[i], table[j]), `${table[i].id} overlaps ${table[j].id}`);
    for (let i = 0; i < shelf.length; i++) for (let j = i + 1; j < shelf.length; j++) {
      assert.ok(Math.abs(shelf[i].x - shelf[j].x) >= (shelf[i].w + shelf[j].w) / 2 - 1e-9, `${shelf[i].id} overlaps ${shelf[j].id} on the shelf`);
    }
    // The table holds its parts and comes in 300 mm steps.
    const t = L.table;
    for (const p of table) assert.ok(p.x - p.w / 2 >= t.x0 && p.x + p.w / 2 <= t.x1 && p.z - p.d / 2 >= t.z0 && p.z + p.d / 2 <= t.z1, p.id);
    for (const v of [t.x1 - t.x0, t.z1 - t.z0]) assert.ok(Math.abs(v / 0.3 - Math.round(v / 0.3)) < 1e-9, `table size ${v}`);
    if (shelf.length) for (const p of shelf) assert.ok(p.z + p.d / 2 <= t.z0, `${p.id} stands behind the table`);
    // One cable per wire, from the source connector to the target connector.
    assert.equal(L.cables.length, g.wires.length);
    const byId = Object.fromEntries(L.parts.map((p) => [p.id, p]));
    for (const c of L.cables) {
      const [s, sp] = c.from.split('.');
      const [d, dp] = c.to.split('.');
      assert.deepEqual(c.points[0], byId[s].pos[`out:${sp}`]);
      assert.deepEqual(c.points.at(-1), byId[d].pos[`in:${dp}`]);
      for (const q of c.points) assert.ok(q[1] >= 0, `${c.from} → ${c.to} goes below the table`);
    }
  });
}

test('bench cables: signal types, jacket colours and glow from the port power', () => {
  const ports = portsFrom(parts);
  const L = benchLayout(parts, ports, { las: { out: { type: 'optical', average_power: 0.04 } } });
  const c = (from, to) => L.cables.find((x) => x.from === from && x.to === to);
  assert.equal(c('las.out', 'mod.in').domain, 'optical');
  assert.equal(c('las.out', 'mod.in').jacket, 'singlemode');
  assert.equal(c('las.out', 'mod.in').power, 0.04);
  assert.equal(c('dac.i', 'mod.i').domain, 'electrical');
  assert.equal(c('src.out', 'dsp.ref').domain, 'data');
  assert.equal(glow(1e-6), 0); // −30 dBm
  assert.equal(glow(0.1), 1); // +20 dBm
  assert.ok(Math.abs(glow(1e-3) - 0.6) < 1e-12); // 0 dBm
  const list = partsList(L);
  assert.equal(list.find((x) => x.kind === 'laser').count, 2);
  assert.equal(list.reduce((a, x) => a + x.count, 0), parts.nodes.length);
});

test('bench scene: one pickable group per node; a ray from above picks the part under it', async () => {
  const { createBench, pick, THREE } = await import('../src/lib/bench/scene.js');
  const ports = portsFrom(parts);
  const b = createBench(parts, { ports, reports: {}, showLabels: false });
  assert.equal(b.pickables.length, parts.nodes.length);
  const ray = new THREE.Raycaster();
  for (const id of ['mod', 'fe', 'dsp', 'fib', 'lo']) {
    const p = b.layout.parts.find((x) => x.id === id);
    ray.set(new THREE.Vector3(p.x, p.y + 1.5, p.z), new THREE.Vector3(0, -1, 0));
    assert.equal(pick(ray, b.pickables), id);
  }
  b.select('fe');
  assert.ok(b.scene.children.some((o) => o.type === 'Box3Helper'));
  assert.ok(b.bounds.max.x > b.bounds.min.x);
  // Size guard (detailed models, cables included): stays light enough for laptops and phones.
  let tri = 0, meshes = 0;
  b.scene.traverse((o) => {
    if (!o.isMesh) return;
    meshes++;
    tri += (o.geometry.index ? o.geometry.index.count : o.geometry.attributes.position.count) / 3;
  });
  assert.ok(tri < 250000 && meshes < 2000, `${Math.round(tri)} triangles in ${meshes} meshes`);
  b.dispose();
});

test('bench checks: laser classes, light path and power budget, overload and plug pairs', async () => {
  const { class1Limit, laserClass, lightPath, benchChecks, plugPair } = await import('../src/lib/bench/checks.js');
  // IEC 60825-1 (approximate): 10 mW at 1550 nm, 15.6 mW at 1310 nm (edition 2), 0.39·C4 mW at 850 nm.
  assert.equal(class1Limit(1550e-9), 10e-3);
  assert.equal(class1Limit(1310e-9), 15.6e-3);
  assert.ok(Math.abs(class1Limit(850e-9) - 0.39e-3 * 10 ** 0.3) < 1e-9);
  assert.equal(laserClass(5e-3, 1550e-9), '1');
  assert.equal(laserClass(40e-3, 1550e-9), '3R');
  assert.equal(laserClass(0.1, 1550e-9), '3B');
  assert.equal(laserClass(0.1, 980e-9), '3B');
  assert.equal(laserClass(1, 980e-9), '4');
  const ports = portsFrom(parts);
  // Port powers as a run gives them (W).
  const pv = { las: { out: { type: 'optical', average_power: 0.04 } }, mod: { out: { type: 'optical', average_power: 1.15e-3 } },
    fib: { out: { type: 'optical', average_power: 2.8e-5 } }, att: { out: { type: 'optical', average_power: 2.8e-5 } },
    amp: { out: { type: 'optical', average_power: 7.8e-3 } }, lo: { out: { type: 'optical', average_power: 0.02 } } };
  const L = lightPath(parts, ports, pv, 'fib');
  assert.deepEqual(L.nodes.slice(0, 4), ['las', 'mod', 'fib', 'att']);
  assert.ok(L.nodes.includes('fe') && L.nodes.includes('lo') && L.nodes.includes('osa'));
  const row = (id) => L.rows.find((r) => r.id === id);
  assert.ok(Math.abs(row('mod').gainDb - 10 * Math.log10(1.15e-3 / 0.04)) < 1e-9);
  assert.ok(Math.abs(row('fib').gainDb + 16.13) < 0.01);
  assert.equal(row('las').pin, null);
  assert.ok(L.analyzers.includes('dsp'), L.analyzers.join());
  assert.ok(L.wires.includes('las.out>mod.in'));
  const C = benchChecks({ graph: parts, ports, portValues: pv, warnings: [{ node: 'amp', message: 'w' }], issues: [] });
  const laser = C.filter((c) => c.level === 'laser');
  assert.deepEqual(laser.map((c) => [c.node, c.laserClass]).sort(), [['las', '3R'], ['lo', '3R']]);
  assert.ok(C.some((c) => c.node === 'amp' && c.level === 'warning'));
  // A PIN with +5 dBm is overloaded.
  const g2 = { nodes: [{ id: 'a', kind: 'laser' }, { id: 'p', kind: 'pin' }], wires: [{ from: 'a.out', to: 'p.in' }] };
  const p2 = { a: { inputs: [], outputs: [{ name: 'out', type: 'optical' }] }, p: { inputs: [{ name: 'in', type: 'optical' }], outputs: [] } };
  const C2 = benchChecks({ graph: g2, ports: p2, portValues: { a: { out: { type: 'optical', average_power: 3.2e-3 } } } });
  assert.ok(C2.some((c) => c.node === 'p' && /overload/.test(c.message)));
  assert.deepEqual(plugPair({ node: 'a', port: 'out', side: 'out', type: 'optical' }, { node: 'p', port: 'in', side: 'in', type: 'optical' }), { from: 'a.out', to: 'p.in' });
  assert.ok(plugPair({ node: 'a', port: 'out', side: 'out', type: 'optical' }, { node: 'p', port: 'i', side: 'in', type: 'electrical (voltage)' }).error);
});

test('bench: optical isolator and bias controller are modelled; bias cables; missing-isolator check', async () => {
  const { FOOT } = await import('../src/lib/bench/layout.js');
  const { missingIsolators, benchChecks } = await import('../src/lib/bench/checks.js');
  assert.ok(FOOT.optical_isolator && FOOT.bias_controller);
  const opt = { name: 'out', type: 'optical' }, optIn = { name: 'in', type: 'optical' };
  const v = 'electrical (voltage)';
  const g = {
    nodes: [
      { id: 'las', kind: 'laser' }, { id: 'iso', kind: 'optical_isolator' }, { id: 'mod', kind: 'iq_modulator', params: { bias_ports: true } },
      { id: 'bc', kind: 'bias_controller' }, { id: 'las2', kind: 'laser' }, { id: 'pm', kind: 'power_meter' },
    ],
    wires: [
      { from: 'las.out', to: 'iso.in' }, { from: 'iso.out', to: 'mod.in' },
      { from: 'bc.bias_i', to: 'mod.bias_i' }, { from: 'bc.bias_q', to: 'mod.bias_q' }, { from: 'bc.bias_quad', to: 'mod.bias_quad' },
      { from: 'las2.out', to: 'pm.in' },
    ],
  };
  const ports = {
    las: { inputs: [], outputs: [opt] }, las2: { inputs: [], outputs: [opt] },
    iso: { inputs: [optIn], outputs: [opt] },
    mod: { inputs: [optIn, { name: 'i', type: v }, { name: 'q', type: v }, { name: 'bias_i', type: v }, { name: 'bias_q', type: v }, { name: 'bias_quad', type: v }], outputs: [opt] },
    bc: { inputs: [], outputs: [{ name: 'bias_i', type: v }, { name: 'bias_q', type: v }, { name: 'bias_quad', type: v }] },
    pm: { inputs: [optIn], outputs: [] },
  };
  // A laser with an isolator after it passes; one without is flagged.
  assert.deepEqual(missingIsolators(g, ports).map((m) => m.node), ['las2']);
  const C = benchChecks({ graph: g, ports, portValues: {}, issues: [], warnings: [] });
  assert.ok(C.some((c) => c.node === 'las2' && c.level === 'warning' && /isolator/.test(c.message)));
  assert.ok(!C.some((c) => c.node === 'las'));
  // The bias ports sit on the front of the modulator and the back of the controller; the cables are bias cables.
  const L = benchLayout(g, ports, {});
  const bias = L.cables.filter((c) => c.from.startsWith('bc.'));
  assert.equal(bias.length, 3);
  assert.ok(bias.every((c) => c.jacket === 'bias' && c.domain === 'electrical'));
  const m = L.parts.find((p) => p.id === 'mod'), b = L.parts.find((p) => p.id === 'bc');
  assert.deepEqual(m.dir['in:bias_i'], [0, 0, 1]);
  assert.deepEqual(b.dir['out:bias_i'], [0, 0, -1]);
  assert.equal(m.pos['in:bias_i'][2], m.z + m.d / 2);
  // An amplifier right after a laser counts as protection (it has isolators inside).
  const g2 = { nodes: [{ id: 'l', kind: 'laser' }, { id: 'a', kind: 'edfa' }], wires: [{ from: 'l.out', to: 'a.in' }] };
  const p2 = { l: { inputs: [], outputs: [opt] }, a: { inputs: [optIn], outputs: [opt] } };
  assert.deepEqual(missingIsolators(g2, p2), []);
});
