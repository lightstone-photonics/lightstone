// View math of the scope-style eye display (ScopeEye.svelte): the visible window, zoom and
// pan inside the 2-UI eye, the scale readouts, and the hit count under a point. Pure
// functions, unit-tested in test/scope.test.mjs.

/** Graticule divisions like a sampling scope: 10 horizontal × 8 vertical. */
export const DIV_X = 10;
export const DIV_Y = 8;
/** Smallest zoom: 1/40 of the 2-UI window, 1/64 of the vertical range. */
const MIN_SPAN_T = 2 / 40;
const MIN_SPAN_V = 1 / 64;

/** The whole eye of a report: −1 … 1 UI and its vertical range. */
export const fullView = (r) => ({ t0: -1, t1: 1, vLo: r.v_min, vHi: r.v_max });

export const isFull = (v, r) => v.t0 === -1 && v.t1 === 1 && v.vLo === r.v_min && v.vHi === r.v_max;

/** Fit [a, b] of length ≤ hi − lo into [lo, hi], keeping its length. */
function fit(a, b, lo, hi) {
  const span = Math.min(b - a, hi - lo);
  let s = Math.max(lo, Math.min(a, hi - span));
  return [s, s + span];
}

/** Clamp a view into the eye of report `r`: within −1 … 1 UI and the eye's vertical range. */
export function clampView(v, r) {
  const fv = r.v_max - r.v_min;
  let [t0, t1] = v.t1 - v.t0 < MIN_SPAN_T ? [(v.t0 + v.t1) / 2 - MIN_SPAN_T / 2, (v.t0 + v.t1) / 2 + MIN_SPAN_T / 2] : [v.t0, v.t1];
  let [vLo, vHi] = v.vHi - v.vLo < MIN_SPAN_V * fv ? [(v.vLo + v.vHi) / 2 - (MIN_SPAN_V * fv) / 2, (v.vLo + v.vHi) / 2 + (MIN_SPAN_V * fv) / 2] : [v.vLo, v.vHi];
  [t0, t1] = fit(t0, t1, -1, 1);
  [vLo, vHi] = fit(vLo, vHi, r.v_min, r.v_max);
  // Snap to the full range when within rounding, so "zoomed out" is recognized exactly.
  if (t1 - t0 > 2 - 1e-9) [t0, t1] = [-1, 1];
  if (vHi - vLo > fv * (1 - 1e-9)) [vLo, vHi] = [r.v_min, r.v_max];
  return { t0, t1, vLo, vHi };
}

/** Zoom by factors `ft` (time) and `fv` (voltage; < 1 zooms in) around the point (t, v). */
export function zoomAt(view, r, ft, fv, t, v) {
  return clampView({
    t0: t - (t - view.t0) * ft, t1: t + (view.t1 - t) * ft,
    vLo: v - (v - view.vLo) * fv, vHi: v + (view.vHi - v) * fv,
  }, r);
}

/** Shift the view by dt [UI] and dv [V]. */
export function panBy(view, r, dt, dv) {
  return clampView({ t0: view.t0 + dt, t1: view.t1 + dt, vLo: view.vLo + dv, vHi: view.vHi + dv }, r);
}

/** Zoom to the box between two points (rubber band), at least the minimum span. */
export function boxView(r, ta, va, tb, vb) {
  return clampView({ t0: Math.min(ta, tb), t1: Math.max(ta, tb), vLo: Math.min(va, vb), vHi: Math.max(va, vb) }, r);
}

/** Scale readouts: volts and UI per division, centre offset and position, ps per division. */
export function scales(view, baud) {
  const tdiv = (view.t1 - view.t0) / DIV_X;
  return {
    vdiv: (view.vHi - view.vLo) / DIV_Y,
    offset: (view.vHi + view.vLo) / 2,
    tdiv,
    psdiv: baud ? (tdiv / baud) * 1e12 : null,
    position: (view.t0 + view.t1) / 2,
  };
}

/** Time [UI] and voltage at fractions (fx, fy) of the plot, fy = 0 at the top. */
export const atFrac = (view, fx, fy) => ({ t: view.t0 + fx * (view.t1 - view.t0), v: view.vHi - fy * (view.vHi - view.vLo) });

/** Plot fractions of (t, v). */
export const fracOf = (view, t, v) => ({ fx: (t - view.t0) / (view.t1 - view.t0), fy: (view.vHi - v) / (view.vHi - view.vLo) });

/** Hit count of an image `img` = {counts, w, h, view} at (t, v); null outside the image. */
export function hitAt(img, t, v) {
  if (!img?.counts) return null;
  const { fx, fy } = fracOf(img.view, t, v);
  if (fx < 0 || fx >= 1 || fy < 0 || fy >= 1) return null;
  return img.counts[Math.floor(fy * img.h) * img.w + Math.floor(fx * img.w)];
}

/** Source rectangle (in image pixels) of an image that is visible in `view`. */
export function srcRect(img, view) {
  const a = fracOf(img.view, view.t0, view.vHi);
  const b = fracOf(img.view, view.t1, view.vLo);
  return { sx: a.fx * img.w, sy: a.fy * img.h, sw: (b.fx - a.fx) * img.w, sh: (b.fy - a.fy) * img.h };
}

/** Number with SI prefix and unit, `digits` significant digits ("272 µW", "1.28 mW"). */
export function siu(v, unit, digits = 3) {
  if (v === null || v === undefined || !isFinite(v)) return '—';
  if (v === 0) return `0 ${unit}`;
  const p = [[1e9, 'G'], [1e6, 'M'], [1e3, 'k'], [1, ''], [1e-3, 'm'], [1e-6, 'µ'], [1e-9, 'n'], [1e-12, 'p'], [1e-15, 'f']];
  const [s, pre] = p.find(([s]) => Math.abs(v) >= s * 0.9995) ?? p.at(-1);
  return `${+(v / s).toPrecision(digits)} ${pre}${unit}`;
}

/** Symbols per acquisition step: the pattern in about `steps` steps. */
export const chunkSize = (total, steps = 48) => Math.max(1, Math.ceil(total / steps));
