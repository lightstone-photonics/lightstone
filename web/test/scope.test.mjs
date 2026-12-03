// View math of the scope eye (lib/scope.js).
import test from 'node:test';
import assert from 'node:assert/strict';
import { atFrac, boxView, chunkSize, clampView, fracOf, fullView, hitAt, isFull, panBy, scales, siu, srcRect, zoomAt } from '../src/lib/scope.js';

const r = { v_min: 0, v_max: 0.8 };
const near = (a, b, eps = 1e-12) => assert.ok(Math.abs(a - b) < eps, `${a} vs ${b}`);

test('zooming in and back out returns to the full eye', () => {
  const f = fullView(r);
  assert.ok(isFull(f, r));
  const z = zoomAt(f, r, 0.5, 0.5, 0, 0.4);
  near(z.t0, -0.5); near(z.t1, 0.5); near(z.vLo, 0.2); near(z.vHi, 0.6);
  assert.ok(!isFull(z, r));
  const back = zoomAt(z, r, 2, 2, 0, 0.4);
  assert.ok(isFull(back, r), JSON.stringify(back));
  // Zooming out past the full eye stays at the full eye.
  assert.ok(isFull(zoomAt(f, r, 3, 3, 0.7, 0.1), r));
});

test('zoom keeps the point under the cursor fixed', () => {
  const z = zoomAt(fullView(r), r, 0.25, 0.5, 0.5, 0.6);
  const a = fracOf(fullView(r), 0.5, 0.6);
  const b = fracOf(z, 0.5, 0.6);
  near(a.fx, b.fx); near(a.fy, b.fy);
});

test('pan and box zoom stay inside the eye; minimum zoom', () => {
  const z = zoomAt(fullView(r), r, 0.5, 0.5, 0, 0.4);
  const p = panBy(z, r, 10, -10); // far past the edges: pushed back inside
  near(p.t1, 1); near(p.t0, 0); near(p.vLo, 0); near(p.vHi, 0.4);
  const b = boxView(r, 0.2, 0.1, 0.2001, 0.1001); // tiny box → minimum span
  near(b.t1 - b.t0, 2 / 40); near(b.vHi - b.vLo, 0.8 / 64);
  const c = clampView({ t0: -3, t1: 3, vLo: -1, vHi: 2 }, r);
  assert.ok(isFull(c, r));
});

test('scale readouts like a scope: per division, offset, position, ps', () => {
  const s = scales(fullView(r), 53.125e9);
  near(s.vdiv, 0.1); near(s.offset, 0.4); near(s.tdiv, 0.2); near(s.position, 0);
  near(s.psdiv, (0.2 / 53.125e9) * 1e12, 1e-9);
  assert.equal(scales(fullView(r), 0).psdiv, null);
});

test('hit count under a point and the visible part of an image', () => {
  const img = { w: 4, h: 2, counts: Uint32Array.from([1, 2, 3, 4, 5, 6, 7, 8]), view: fullView(r) };
  const p = atFrac(img.view, 0.9, 0.9); // bottom right pixel
  assert.equal(hitAt(img, p.t, p.v), 8);
  const q = atFrac(img.view, 0.1, 0.1);
  assert.equal(hitAt(img, q.t, q.v), 1);
  assert.equal(hitAt(img, 1.5, 0.4), null);
  const s = srcRect(img, zoomAt(img.view, r, 0.5, 0.5, 0, 0.4));
  near(s.sx, 1); near(s.sw, 2); near(s.sy, 0.5); near(s.sh, 1);
});

test('SI formatting and acquisition steps', () => {
  assert.equal(siu(0.000272, 'W'), '272 µW');
  assert.equal(siu(0.00128, 'W'), '1.28 mW');
  assert.equal(siu(0, 'V'), '0 V');
  assert.equal(siu(NaN, 'V'), '—');
  assert.equal(chunkSize(8191), 171);
  assert.equal(chunkSize(10), 1);
});
