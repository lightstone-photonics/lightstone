// View math of the electrical scope screens (lib/view2d.js).
import test from 'node:test';
import assert from 'node:assert/strict';
import { atBox, clampBox, dbRange, fracBox, nearest, niceDiv, panBox, rangeOf, rectBox, sameBox, zoomBox } from '../src/lib/view2d.js';

const b = { x0: 0, x1: 80e9, y0: -100, y1: 0 };
const near = (a, c, eps = 1e-9) => assert.ok(Math.abs(a - c) <= eps * Math.max(1, Math.abs(c)), `${a} vs ${c}`);

test('zoom in and out returns to the bounds; the point under the cursor stays', () => {
  const z = zoomBox(b, b, 0.5, 0.5, 20e9, -50);
  near(z.x0, 10e9); near(z.x1, 50e9); near(z.y0, -75); near(z.y1, -25);
  const a = fracBox(b, 20e9, -50), c = fracBox(z, 20e9, -50);
  near(a.fx, c.fx); near(a.fy, c.fy);
  assert.ok(sameBox(zoomBox(z, b, 2, 2, 20e9, -50), b));
  assert.ok(sameBox(zoomBox(b, b, 3, 3, 1e9, -1), b));
});

test('pan and box zoom stay inside the bounds; minimum span', () => {
  const z = zoomBox(b, b, 0.25, 0.25, 40e9, -50);
  const p = panBox(z, b, 1e12, 1e3);
  near(p.x1, 80e9); near(p.y1, 0); near(p.x1 - p.x0, 20e9);
  const r = rectBox(b, 1e9, -10, 1e9 + 1, -10.0001);
  near(r.x1 - r.x0, 80e9 / 200); near(r.y1 - r.y0, 0.5);
  assert.ok(sameBox(clampBox({ x0: -1, x1: 1e12, y0: -1e3, y1: 1e3 }, b), b));
});

test('coordinates, nearest sample, ranges and divisions', () => {
  const q = atBox(b, 0.25, 0.75);
  near(q.x, 20e9); near(q.y, -75);
  assert.equal(nearest([0, 1, 2, 3], 1.6), 2);
  assert.equal(nearest([0, 1, 2, 3], -5), 0);
  assert.equal(nearest([], 1), -1);
  assert.deepEqual(rangeOf([[1, null, 3], [NaN, 2]], 0), [1, 3]);
  assert.deepEqual(rangeOf([[]]), [0, 1]);
  assert.deepEqual(dbRange([[-12, -95]], 80), [-90, -10]);
  assert.equal(niceDiv(100, 8), 20);
  assert.equal(niceDiv(0.8, 8), 0.1);
});
