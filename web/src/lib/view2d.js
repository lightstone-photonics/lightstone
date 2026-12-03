// View math of a zoomable 2D plot (the electrical scope's spectrum, time and transfer
// screens): a view {x0, x1, y0, y1} inside fixed bounds, zoom around a point, pan, box zoom.
// Pure functions, unit-tested in test/view2d.test.mjs.

/** Smallest zoom: 1/200 of the bounds in x, 1/200 in y. */
const MIN_FRAC = 1 / 200;

/** Fit [a, b] of length ≤ hi − lo into [lo, hi], keeping its length. */
function fit(a, b, lo, hi) {
  const span = Math.min(b - a, hi - lo);
  const s = Math.max(lo, Math.min(a, hi - span));
  return [s, s + span];
}

function minSpan(a, b, m) {
  if (b - a >= m) return [a, b];
  const c = (a + b) / 2;
  return [c - m / 2, c + m / 2];
}

/** Clamp a view into `bounds` (same shape); snaps to the bounds when within rounding. */
export function clampBox(v, bounds) {
  const bx = bounds.x1 - bounds.x0, by = bounds.y1 - bounds.y0;
  let [x0, x1] = minSpan(v.x0, v.x1, MIN_FRAC * bx);
  let [y0, y1] = minSpan(v.y0, v.y1, MIN_FRAC * by);
  [x0, x1] = fit(x0, x1, bounds.x0, bounds.x1);
  [y0, y1] = fit(y0, y1, bounds.y0, bounds.y1);
  if (x1 - x0 > bx * (1 - 1e-9)) [x0, x1] = [bounds.x0, bounds.x1];
  if (y1 - y0 > by * (1 - 1e-9)) [y0, y1] = [bounds.y0, bounds.y1];
  return { x0, x1, y0, y1 };
}

export const sameBox = (a, b) => a.x0 === b.x0 && a.x1 === b.x1 && a.y0 === b.y0 && a.y1 === b.y1;

/** Zoom by factors fx, fy (< 1 zooms in) around (x, y). */
export function zoomBox(v, bounds, fx, fy, x, y) {
  return clampBox({ x0: x - (x - v.x0) * fx, x1: x + (v.x1 - x) * fx, y0: y - (y - v.y0) * fy, y1: y + (v.y1 - y) * fy }, bounds);
}

export function panBox(v, bounds, dx, dy) {
  return clampBox({ x0: v.x0 + dx, x1: v.x1 + dx, y0: v.y0 + dy, y1: v.y1 + dy }, bounds);
}

/** Zoom to the rectangle between two points. */
export function rectBox(bounds, xa, ya, xb, yb) {
  return clampBox({ x0: Math.min(xa, xb), x1: Math.max(xa, xb), y0: Math.min(ya, yb), y1: Math.max(ya, yb) }, bounds);
}

/** Data coordinates at plot fractions (fx, fy), fy = 0 at the top. */
export const atBox = (v, fx, fy) => ({ x: v.x0 + fx * (v.x1 - v.x0), y: v.y1 - fy * (v.y1 - v.y0) });

/** Plot fractions of (x, y). */
export const fracBox = (v, x, y) => ({ fx: (x - v.x0) / (v.x1 - v.x0), fy: (v.y1 - y) / (v.y1 - v.y0) });

/** Index of the sample of an ascending array `xs` nearest to `x`. */
export function nearest(xs, x) {
  let lo = 0, hi = xs.length - 1;
  if (hi < 0) return -1;
  while (hi - lo > 1) {
    const m = (lo + hi) >> 1;
    if (xs[m] <= x) lo = m;
    else hi = m;
  }
  return Math.abs(xs[hi] - x) < Math.abs(xs[lo] - x) ? hi : lo;
}

/** Range [lo, hi] of finite values of several arrays, with a fractional margin; [0, 1] if none. */
export function rangeOf(arrays, margin = 0.05) {
  let lo = Infinity, hi = -Infinity;
  for (const a of arrays) for (const v of a ?? []) if (v !== null && isFinite(v)) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
  if (!isFinite(lo)) return [0, 1];
  if (hi - lo < 1e-30) return [lo - 1, hi + 1];
  const m = margin * (hi - lo);
  return [lo - m, hi + m];
}

/** dB range for a spectrum screen: top rounded up to 10 dB, `span` dB tall. */
export function dbRange(arrays, span = 80) {
  const [, hi] = rangeOf(arrays, 0);
  const top = Math.ceil(hi / 10) * 10;
  return [top - span, top];
}

/** A "nice" per-division step (1, 2, 5 × 10ⁿ) for a span over `div` divisions. */
export function niceDiv(span, div) {
  const raw = span / div;
  const mag = 10 ** Math.floor(Math.log10(raw));
  return [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw * 0.999) ?? raw;
}
