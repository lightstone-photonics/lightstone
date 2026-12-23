// Link margin with simulated receiver sensitivity (docs/link-budget.md).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { findMargin, marginPoints, withLoss, budgetChain, berOf, linkMargin, TARGETS } from '../src/lib/graph/margin.js';

const parts = JSON.parse(readFileSync(new URL('../../examples/graphs/links/coherent-parts-32gbd.json', import.meta.url), 'utf8'));
const q = (x) => 0.5 * erfc(x / Math.SQRT2);
function erfc(x) {
  // Abramowitz–Stegun 7.1.26 (|error| < 1.5e-7), enough for a test function.
  const t = 1 / (1 + 0.3275911 * x);
  const y = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
  return y * Math.exp(-x * x);
}

test('findMargin: the loss where a QPSK BER curve crosses the target, within the tolerance', async () => {
  // SNR 20 dB without extra loss, falling 1 dB per dB of loss: BER = Q(√SNR).
  const ber = async (loss) => q(Math.sqrt(10 ** ((20 - loss) / 10)));
  // Q(√SNR) = 3.8e-3 at SNR = 2.6713² → 8.533 dB, so the margin is 11.467 dB.
  const snrAt = 20 * Math.log10(2.6713);
  const r = await findMargin(ber, 3.8e-3);
  assert.ok(r.closes);
  assert.ok(Math.abs(r.margin - (20 - snrAt)) < 0.03, `${r.margin} vs ${20 - snrAt}`);
  assert.ok(r.steps < 20, `${r.steps} runs`);
  // Already failing: no margin.
  const bad = await findMargin(async () => 0.1, 3.8e-3);
  assert.equal(bad.closes, false);
  assert.equal(bad.margin, null);
});

test('marginPoints, withLoss, budgetChain on the coherent parts example', () => {
  const ports = {};
  const typ = (id, port) => (['i', 'q'].includes(port) ? 'electrical' : port === 'ref' || id === 'src' || (id === 'dac' && port === 'in') ? 'data' : 'optical');
  for (const n of parts.nodes) ports[n.id] = { inputs: [], outputs: [] };
  for (const w of parts.wires) {
    const [s, sp] = w.from.split('.');
    const [t, tp] = w.to.split('.');
    if (!ports[s].outputs.some((x) => x.name === sp)) ports[s].outputs.push({ name: sp, type: typ(s, sp) });
    if (!ports[t].inputs.some((x) => x.name === tp)) ports[t].inputs.push({ name: tp, type: typ(t, tp) });
  }
  const pts = marginPoints(parts, ports, 'dsp');
  // The receiver's optical inputs first (signal and LO into the front end), then upstream.
  assert.deepEqual(pts.slice(0, 2).map((w) => w.to).sort(), ['fe.lo', 'fe.sig']);
  assert.ok(pts.some((w) => w.from === 'fib.out' && w.to === 'att.in'));
  const sig = pts.find((w) => w.to === 'fe.sig');
  const g = withLoss(parts, sig, 7);
  assert.ok(g.wires.some((w) => w.from === 'amp.out' && w.to === '__margin_att.in'));
  assert.ok(g.wires.some((w) => w.from === '__margin_att.out' && w.to === 'fe.sig'));
  assert.ok(!g.wires.some((w) => w.from === 'amp.out' && w.to === 'fe.sig'));
  assert.equal(g.nodes.find((n) => n.id === '__margin_att').params.loss_db, 7);
  assert.ok(!parts.wires.some((w) => w.to === '__margin_att.in'), 'the original graph is unchanged');
  const pv = { las: { out: { type: 'optical', average_power: 0.04 } }, mod: { out: { type: 'optical', average_power: 1e-3 } },
    fib: { out: { type: 'optical', average_power: 2.5e-5 } }, att: { out: { type: 'optical', average_power: 2.5e-5 } }, amp: { out: { type: 'optical', average_power: 8e-3 } } };
  const rows = budgetChain(parts, ports, pv, sig);
  assert.deepEqual(rows.map((r) => r.id), ['las', 'mod', 'fib', 'att', 'amp']);
  assert.ok(Math.abs(rows[1].gainDb + 16.02) < 0.01);
  assert.equal(rows[0].gainDb, null);
});

test('berOf: counted BER, or the BER from the SNR when few errors were counted', () => {
  assert.equal(berOf({ type: 'pam4_analysis', ber: 1e-6 }), 1e-6);
  assert.equal(berOf({ type: 'coherent', ber: 1e-3, bit_errors: 40, ber_from_snr: 8e-4 }), 1e-3);
  assert.equal(berOf({ type: 'coherent', ber: 0, bit_errors: 0, ber_from_snr: 1e-9 }), 1e-9);
  assert.ok(TARGETS.kp4.ber === 2.4e-4 && TARGETS.hd_fec.ber === 3.8e-3);
});

test('linkMargin: sensitivity = power at the point − margin, with a model receiver', async () => {
  const ports = { a: { inputs: [], outputs: [{ name: 'out', type: 'optical' }] }, pin: { inputs: [{ name: 'in', type: 'optical' }], outputs: [{ name: 'out', type: 'electrical' }] },
    ana: { inputs: [{ name: 'in', type: 'electrical' }], outputs: [] } };
  const g = { nodes: [{ id: 'a', kind: 'laser' }, { id: 'pin', kind: 'pin' }, { id: 'ana', kind: 'pam4_analyzer' }], wires: [{ from: 'a.out', to: 'pin.in' }, { from: 'pin.out', to: 'ana.in' }] };
  // Received −5 dBm; the model receiver's SNR in dB = 2 × (P_dBm + 20) (electrical, ∝ P²).
  const run = async (gg) => {
    const loss = gg.nodes.find((n) => n.id === '__margin_att')?.params.loss_db ?? 0;
    const snr = 10 ** ((2 * (-5 - loss + 20)) / 10);
    return { ok: true, reports: { ana: { type: 'pam4_analysis', ber: q(Math.sqrt(snr)) } } };
  };
  const r = await linkMargin({ graph: g, ports, portValues: { a: { out: { type: 'optical', average_power: 10 ** -0.5 * 1e-3 } } }, id: 'ana', run });
  // KP4 2.4e-4: Q(√SNR) at √SNR = 3.4919 → 10.861 dB → P = 10.861/2 − 20 = −14.57 dBm.
  const sens = (20 * Math.log10(3.4919)) / 2 - 20;
  assert.ok(Math.abs(r.sensitivityDbm - sens) < 0.05, `${r.sensitivityDbm} vs ${sens}`);
  assert.ok(Math.abs(r.margin - (-5 - sens)) < 0.05);
  assert.deepEqual(r.at, { from: 'a.out', to: 'pin.in' });
});
