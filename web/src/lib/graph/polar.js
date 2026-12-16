// Polarization helpers for the Poincaré scope view (PoincareSphere.svelte): demux angle sweep,
// polarization ellipse and crosstalk statistics under a random fiber rotation. Pure functions of
// the poincare_analyzer report (normalized Stokes vectors s = (s₁, s₂, s₃) of each source).

/** Fraction of a source's power passed by an ideal linear polarizer (PBS port) at angle θ [rad]:
 *  ½·(1 + s₁·cos 2θ + s₂·sin 2θ) (Stokes form of Malus's law). */
export function passFraction(s, theta) {
  return 0.5 * (1 + s[0] * Math.cos(2 * theta) + s[1] * Math.sin(2 * theta));
}

/** Polarization ellipse of a Stokes direction: orientation ψ = ½·atan2(s₂, s₁) and ellipticity
 *  χ = ½·asin(s₃/|s|) [rad]; `dop` = |s|. */
export function ellipse(s) {
  const dop = Math.hypot(s[0], s[1], s[2]);
  if (dop === 0) return { psi: 0, chi: 0, dop: 0 };
  return { psi: 0.5 * Math.atan2(s[1], s[0]), chi: 0.5 * Math.asin(Math.max(-1, Math.min(1, s[2] / dop))), dop };
}

/** Index of the source a port at θ is meant for: the one it passes best now. */
export function wantedAt(stokes, theta) {
  let best = 0;
  stokes.forEach((s, i) => { if (passFraction(s, theta) > passFraction(stokes[best], theta)) best = i; });
  return best;
}

/** Crosstalk into a port at θ: power of the other sources leaking into it, relative to the power
 *  of the wanted source there (sources weighted by their average power `p`). */
export function crosstalk(stokes, p, theta, wanted = wantedAt(stokes, theta)) {
  let other = 0;
  stokes.forEach((s, i) => { if (i !== wanted) other += p[i] * passFraction(s, theta); });
  const want = p[wanted] * passFraction(stokes[wanted], theta);
  return want > 0 ? other / want : Infinity;
}

/** Angle θ ∈ [0, π) of the least crosstalk for the port of source `wanted` (grid search). */
export function bestAngle(stokes, p, wanted, n = 720) {
  let best = 0, bx = Infinity;
  for (let k = 0; k < n; k++) {
    const t = (k / n) * Math.PI;
    if (wantedAt(stokes, t) !== wanted) continue;
    const x = crosstalk(stokes, p, t, wanted);
    if (x < bx) { bx = x; best = t; }
  }
  return best;
}

/** Deterministic normal deviates (xorshift32 + Box–Muller). */
export function normals(seed) {
  let x = seed >>> 0 || 1;
  const u = () => {
    x ^= x << 13; x >>>= 0; x ^= x >>> 17; x ^= x << 5; x >>>= 0;
    return (x + 0.5) / 4294967296;
  };
  return () => Math.sqrt(-2 * Math.log(u())) * Math.cos(2 * Math.PI * u());
}

/** Rotation of the Stokes vector by the SU(2) Jones matrix [[a+ib, c+id], [−c+id, a−ib]] with
 *  (a, b, c, d) a unit quaternion, the fiber rotation model (config.rs `rotation_jones`): a
 *  normalized Gaussian 4-vector, i.e. a uniformly random rotation of the sphere. */
export function rotateStokes(q, s) {
  const [a, b, c, d] = q;
  // E' = J·E on (Ex, Ey); applied to the Stokes vector through the Jones vector of s.
  const { psi, chi } = ellipse(s);
  const ex = [Math.cos(psi) * Math.cos(chi), -Math.sin(psi) * Math.sin(chi)];
  const ey = [Math.sin(psi) * Math.cos(chi), Math.cos(psi) * Math.sin(chi)];
  const mul = (p, r) => [p[0] * r[0] - p[1] * r[1], p[0] * r[1] + p[1] * r[0]];
  const add = (p, r) => [p[0] + r[0], p[1] + r[1]];
  const x2 = add(mul([a, b], ex), mul([c, d], ey));
  const y2 = add(mul([-c, d], ex), mul([a, -b], ey));
  return stokesOf(x2, y2, Math.hypot(s[0], s[1], s[2]));
}

/** Normalized Stokes vector of the Jones vector (Ex, Ey) (complex as [re, im]), scaled by dop:
 *  S₁ = |Ex|² − |Ey|², S₂ = 2·Re(Ex·Ey*), S₃ = −2·Im(Ex·Ey*) (poincare-analyzer.md). */
export function stokesOf(ex, ey, dop = 1) {
  const px = ex[0] ** 2 + ex[1] ** 2, py = ey[0] ** 2 + ey[1] ** 2, s0 = px + py || 1;
  const re = ex[0] * ey[0] + ex[1] * ey[1], im = ex[1] * ey[0] - ex[0] * ey[1];
  return [(dop * (px - py)) / s0, (dop * 2 * re) / s0, (dop * -2 * im) / s0];
}

/** Crosstalk into the port at θ (fixed demux, no polarization tracking) for `n` random fiber
 *  rotations applied to all sources together; sorted ascending (an empirical distribution). */
export function rotationCrosstalk(stokes, p, theta, n = 2000, seed = 1) {
  const wanted = wantedAt(stokes, theta);
  const g = normals(seed);
  const out = [];
  for (let k = 0; k < n; k++) {
    const q = [g(), g(), g(), g()];
    const m = Math.hypot(...q);
    const r = stokes.map((s) => rotateStokes(q.map((v) => v / m), s));
    out.push(crosstalk(r, p, theta, wanted));
  }
  return out.sort((x, y) => x - y);
}
