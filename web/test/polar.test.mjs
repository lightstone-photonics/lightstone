// Polarization helpers of the Poincaré scope view (src/lib/graph/polar.js).
import test from 'node:test';
import assert from 'node:assert/strict';
import { passFraction, ellipse, crosstalk, bestAngle, rotateStokes, rotationCrosstalk, normals } from '../src/lib/graph/polar.js';

const H = [1, 0, 0], V = [-1, 0, 0], D = [0, 1, 0], R = [0, 0, 1];
const close = (a, b, e = 1e-9) => assert.ok(Math.abs(a - b) < e, `${a} ≠ ${b}`);

test('pass fraction is Malus’s law for linear light, ½ for circular', () => {
  for (const deg of [0, 8, 30, 45, 90, 135]) {
    const t = (deg * Math.PI) / 180;
    close(passFraction(H, t), Math.cos(t) ** 2);
    close(passFraction(V, t), Math.sin(t) ** 2);
    close(passFraction(R, t), 0.5);
  }
  close(passFraction(D, Math.PI / 4), 1);
});

test('ellipse: orientation and ellipticity of H, +45°, R and partial light', () => {
  close(ellipse(H).psi, 0); close(ellipse(H).chi, 0);
  close(ellipse(D).psi, Math.PI / 4);
  close(ellipse(R).chi, Math.PI / 4);
  close(ellipse([0.5, 0, 0]).dop, 0.5);
  assert.equal(ellipse([0, 0, 0]).dop, 0);
});

test('crosstalk of a PBS misaligned by 8°: tan²(8°) (V24), best angle 0°', () => {
  const t = (8 * Math.PI) / 180;
  close(crosstalk([H, V], [1, 1], t), Math.tan(t) ** 2);
  close(crosstalk([H, V], [1, 1], Math.PI / 2 + t), Math.tan(t) ** 2);
  close(bestAngle([H, V], [1, 1], 0), 0, 1e-6);
  close(bestAngle([H, V], [1, 1], 1), Math.PI / 2, 1e-6);
});

test('a random rotation keeps the DOP and the angle between sources', () => {
  const g = normals(7);
  for (let k = 0; k < 50; k++) {
    const q = [g(), g(), g(), g()];
    const m = Math.hypot(...q);
    const u = q.map((v) => v / m);
    const a = rotateStokes(u, H), b = rotateStokes(u, V), c = rotateStokes(u, [0.3, 0.4, 0]);
    close(Math.hypot(...a), 1, 1e-9);
    close(a[0] * b[0] + a[1] * b[1] + a[2] * b[2], -1, 1e-9);
    close(Math.hypot(...c), 0.5, 1e-9);
  }
});

test('random fiber rotation without tracking: the leaked fraction is uniform on [0, 1]', () => {
  // XT = f / (1 − f) with f the other channel's pass fraction; uniform rotations give f ~ U(0, 1).
  const xt = rotationCrosstalk([H, V], [1, 1], 0, 4000, 3);
  assert.equal(xt.length, 4000);
  const f = xt.map((x) => x / (1 + x));
  for (const q of [0.1, 0.25, 0.5, 0.75, 0.9]) close(f[Math.floor(q * f.length)], q, 0.03);
  assert.deepEqual(rotationCrosstalk([H, V], [1, 1], 0, 100, 3), rotationCrosstalk([H, V], [1, 1], 0, 100, 3));
});

test('paddle controller: bend retardance as polarization.rs (Lefèvre’s example, 1/λ), badge', async () => {
  const { paddleRetardance, badge, SPECS } = await import('../src/lib/graph/catalog.js');
  // 80 µm fiber, 2 turns at R = 0.85 cm, 663 nm: ≈ λ/2.
  close(paddleRetardance(2, { cladding_diameter: 80e-6, loop_diameter: 1.7e-2 }, 0.663e-6), 0.4745, 1e-3);
  close(paddleRetardance(6, {}, 1310e-9), 0.534, 1e-3);
  close(paddleRetardance(6, {}, 1310e-9) * 1310, paddleRetardance(6, {}, 1550e-9) * 1550, 1e-9);
  assert.deepEqual(badge('polarization_controller', { loops: [3, 6, 3], angles: [0, Math.PI / 4, -Math.PI / 18] }, null), ['0 / 45 / -10°', '0.27 · 0.53 · 0.27 λ @1310']);
  assert.ok(SPECS.polarization_controller.some((s) => s.path === 'angles.1'));
});
