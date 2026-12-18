//! Polarization components (docs/model/polarizer.md, waveplate.md, pbs.md, pbc.md,
//! poincare-analyzer.md; design: signal-spec 8).
//!
//! `eq:pol-jones` — every element is a 2×2 Jones matrix; a contribution accumulates them
//! (`Contribution::apply_jones`) and they act on every mode bin's polarization state. Rotation
//! R(θ) = [[cos θ, −sin θ], [sin θ, cos θ]]:
//!
//! - polarizer at θ: J = t·R(θ)·diag(1, ε)·R(−θ), t = 10^(−IL/20), ε = 10^(−ER/20);
//! - waveplate of retardance Γ (waves) at θ: J = R(θ)·diag(e^(−jπΓ), e^(jπΓ))·R(−θ);
//! - PBS / PBC: the polarizer at θ (port `x`) and at θ + 90° (port `y`);
//! - paddle polarization controller: waveplates of bend retardance Γ = π·a·N·d²/(λ·D)
//!   (`eq:pc-bend`) at the paddle angles.
//!
//! Polarization needs the `Stokes` or `Field` level; at `Power` there is no state, and the
//! components stop with a message.

use crate::component::*;
use crate::components::{forward_of, one_optical, optical};
use crate::signal::{Jones, Level, OpticalSignal, Propagation};
use crate::units::db_to_lin;
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const C0: Complex64 = Complex64 { re: 0.0, im: 0.0 };

fn rot(th: f64) -> Jones {
    let (s, c) = th.sin_cos();
    [
        [Complex64::new(c, 0.0), Complex64::new(-s, 0.0)],
        [Complex64::new(s, 0.0), Complex64::new(c, 0.0)],
    ]
}

/// R(θ)·diag(a, b)·R(−θ).
fn rotated_diag(th: f64, a: Complex64, b: Complex64) -> Jones {
    let d = [[a, C0], [C0, b]];
    crate::signal::jones_mul(&rot(th), &crate::signal::jones_mul(&d, &rot(-th)))
}

/// Jones matrix of a polarizer with transmission axis at `angle`.
pub fn polarizer_jones(angle: f64, extinction_db: f64, insertion_loss_db: f64) -> Jones {
    let t = db_to_lin(-insertion_loss_db).sqrt();
    let e = db_to_lin(-extinction_db).sqrt();
    rotated_diag(angle, Complex64::new(t, 0.0), Complex64::new(t * e, 0.0))
}

/// Jones matrix of a waveplate of `retardance` waves with its slow axis at `angle`.
pub fn waveplate_jones(retardance: f64, angle: f64) -> Jones {
    let p = std::f64::consts::PI * retardance;
    rotated_diag(
        angle,
        Complex64::from_polar(1.0, -p),
        Complex64::from_polar(1.0, p),
    )
}

fn require_polarization(s: &OpticalSignal, kind: &str) -> Result<(), String> {
    if s.level == Level::Power {
        return Err(format!(
            "A {kind} acts on polarization, which the `power` signal level does not carry. Set \
             ⚙ Settings → Signal level to `stokes` or `field` (graph setting `level`)."
        ));
    }
    Ok(())
}

fn through(s: &OpticalSignal, j: &Jones) -> OpticalSignal {
    let mut o = s.clone();
    o.contributions.iter_mut().for_each(|c| c.apply_jones(j));
    o
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PolarizerParams {
    /// Transmission axis \[rad\], from x.
    pub angle: f64,
    /// Extinction ratio \[dB\]: power transmission of the blocked axis relative to the passed.
    pub extinction_db: f64,
    pub insertion_loss_db: f64,
}

impl Default for PolarizerParams {
    fn default() -> Self {
        Self {
            angle: 0.0,
            extinction_db: 40.0,
            insertion_loss_db: 0.0,
        }
    }
}

/// Check polarizer, PBS and PBC parameters.
pub fn p_check(p: &PolarizerParams) -> Result<(), String> {
    p.check()
}

impl PolarizerParams {
    fn check(&self) -> Result<(), String> {
        if self.extinction_db < 0.0 || self.insertion_loss_db < 0.0 {
            return Err("Extinction ratio and insertion loss must be ≥ 0 dB.".into());
        }
        Ok(())
    }
}

/// Linear polarizer (node kind `polarizer`).
pub struct Polarizer(pub PolarizerParams);

impl Component for Polarizer {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        require_polarization(s, "polarizer")?;
        let p = &self.0;
        Ok(one_optical(through(
            s,
            &polarizer_jones(p.angle, p.extinction_db, p.insertion_loss_db),
        )))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaveplateParams {
    /// Retardance in waves: 0.25 = quarter-wave, 0.5 = half-wave.
    pub retardance: f64,
    /// Slow axis \[rad\], from x.
    pub angle: f64,
}

impl Default for WaveplateParams {
    fn default() -> Self {
        Self {
            retardance: 0.5,
            angle: 0.0,
        }
    }
}

/// Waveplate (retarder), node kind `waveplate`; several in a row make a polarization
/// controller.
pub struct Waveplate(pub WaveplateParams);

impl Component for Waveplate {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        require_polarization(s, "waveplate")?;
        Ok(one_optical(through(
            s,
            &waveplate_jones(self.0.retardance, self.0.angle),
        )))
    }
}

/// Retardance in waves of `loops` turns of fiber (cladding diameter `d`) on a paddle of loop
/// diameter `big_d` at wavelength `lambda` (`eq:pc-bend`): Γ = π·a·N·d²/(λ·D), from the bend
/// birefringence δ = a·ℓ·(r/R)² with ℓ = 2πNR (Lefèvre 1980, a ≈ 0.133 for silica).
pub fn bend_retardance(a: f64, loops: f64, d: f64, big_d: f64, lambda: f64) -> f64 {
    std::f64::consts::PI * a * loops * d * d / (lambda * big_d)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PolarizationControllerParams {
    /// Fiber turns on each paddle, in light order (0 = paddle unused).
    pub loops: Vec<f64>,
    /// Paddle angles \[rad\]: the slow axis (the paddle plane's normal) from x.
    pub angles: Vec<f64>,
    /// Loop diameter of the paddles \[m\].
    pub loop_diameter: f64,
    /// Cladding diameter of the fiber \[m\].
    pub cladding_diameter: f64,
    /// Photoelastic bend coefficient a (silica ≈ 0.133).
    pub bend_coefficient: f64,
    pub insertion_loss_db: f64,
}

impl Default for PolarizationControllerParams {
    fn default() -> Self {
        Self {
            loops: vec![3.0, 6.0, 3.0],
            angles: vec![0.0; 3],
            loop_diameter: 0.056,
            cladding_diameter: 125e-6,
            bend_coefficient: 0.133,
            insertion_loss_db: 0.0,
        }
    }
}

impl PolarizationControllerParams {
    pub fn check(&self) -> Result<(), String> {
        if self.loops.is_empty() || self.loops.len() > 4 || self.loops.len() != self.angles.len() {
            return Err("A polarization controller has 1 to 4 paddles, each with a number of loops and an angle.".into());
        }
        if self.loops.iter().any(|&n| !(0.0..=50.0).contains(&n)) {
            return Err("Loops per paddle must be between 0 and 50.".into());
        }
        if !(self.loop_diameter > 0.0
            && self.cladding_diameter > 0.0
            && self.bend_coefficient > 0.0)
        {
            return Err(
                "Loop diameter, cladding diameter and bend coefficient must be > 0.".into(),
            );
        }
        if self.insertion_loss_db < 0.0 {
            return Err("Insertion loss must be ≥ 0 dB.".into());
        }
        Ok(())
    }

    /// Retardance of each paddle in waves at `lambda`.
    pub fn retardances(&self, lambda: f64) -> Vec<f64> {
        self.loops
            .iter()
            .map(|&n| {
                bend_retardance(
                    self.bend_coefficient,
                    n,
                    self.cladding_diameter,
                    self.loop_diameter,
                    lambda,
                )
            })
            .collect()
    }

    /// Jones matrix of the whole controller at `lambda` (paddles in light order).
    pub fn jones(&self, lambda: f64) -> Jones {
        let t = db_to_lin(-self.insertion_loss_db).sqrt();
        let mut j: Jones = [[Complex64::new(t, 0.0), C0], [C0, Complex64::new(t, 0.0)]];
        for (g, &a) in self.retardances(lambda).iter().zip(&self.angles) {
            j = crate::signal::jones_mul(&waveplate_jones(*g, a), &j);
        }
        j
    }
}

/// Fiber paddle polarization controller (`polarization_controller`): loops of fiber on rotatable
/// paddles, each a waveplate of bend-induced retardance (`eq:pc-bend`) at the paddle angle; the
/// retardance follows each source's wavelength. Default: 3 / 6 / 3 loops on Ø56 mm, about
/// λ/4 · λ/2 · λ/4 at 1310 nm, which turns any polarization into any other.
pub struct PolarizationController(pub PolarizationControllerParams);

impl Component for PolarizationController {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        require_polarization(s, "polarization controller")?;
        let mut o = s.clone();
        for c in o.contributions.iter_mut() {
            let j = self.0.jones(c.source.wavelength);
            c.apply_jones(&j);
        }
        Ok(one_optical(o))
    }
}

/// Polarization beam splitter (`pbs`): `in` → `x` (axis at `angle`) and `y` (+90°).
pub struct Pbs(pub PolarizerParams);

impl Component for Pbs {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("x", optical()), PortSpec::new("y", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        require_polarization(s, "polarization beam splitter")?;
        let p = &self.0;
        let half = std::f64::consts::FRAC_PI_2;
        let out = |a: f64| {
            Signal::Optical(Arc::new(crate::signal::OpticalWave::forward(through(
                s,
                &polarizer_jones(a, p.extinction_db, p.insertion_loss_db),
            ))))
        };
        Ok(Output::signals(vec![out(p.angle), out(p.angle + half)]))
    }
}

/// Polarization beam combiner (`pbc`): `x` (axis at `angle`) and `y` (+90°) → `out`. Light of
/// different sources adds incoherently; the same source on both inputs (one laser, two
/// modulators) needs the coherent model of step 2 and is flagged.
pub struct Pbc(pub PolarizerParams);

impl Component for Pbc {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("x", optical()), PortSpec::new("y", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let (a, b) = (forward_of(&inputs[0])?, forward_of(&inputs[1])?);
        require_polarization(a, "polarization beam combiner")?;
        if a.level != b.level {
            return Err("Both inputs must have the same signal level.".into());
        }
        let p = &self.0;
        let half = std::f64::consts::FRAC_PI_2;
        let mut out = through(
            a,
            &polarizer_jones(p.angle, p.extinction_db, p.insertion_loss_db),
        );
        out.contributions.extend(
            through(
                b,
                &polarizer_jones(p.angle + half, p.extinction_db, p.insertion_loss_db),
            )
            .contributions,
        );
        let mut o = one_optical(out);
        let shared = a.contributions.iter().any(|x| {
            b.contributions
                .iter()
                .any(|y| Arc::ptr_eq(&x.source, &y.source) || x.source.node == y.source.node)
        });
        if shared {
            o.warnings.push(
                "The same source reaches both inputs: its two parts are added incoherently \
                 (no interference). Coherent recombination of one laser is not modeled yet."
                    .into(),
            );
        }
        Ok(o)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PoincareParams {
    /// Length of the trajectory in symbols: every sample of the first `symbols` symbols of the
    /// record (contiguous, so transitions between states are drawn as paths).
    pub symbols: usize,
}

impl Default for PoincareParams {
    fn default() -> Self {
        Self { symbols: 64 }
    }
}

/// Poincaré-sphere analyzer (`poincare_analyzer`, monitor input): polarization of every source
/// contribution, of the total light, and the trajectory of the total Stokes vector in time
/// (incoherent sum of the contributions, `eq:pol-trajectory`).
pub struct PoincareAnalyzer(pub PoincareParams);

impl Component for PoincareAnalyzer {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::monitor("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        require_polarization(s, "Poincaré analyzer")?;
        let grid = ctx.grid;
        let n = grid.n();
        let sps = grid.sps;
        let n_sym = n / sps;
        let k = self.0.symbols.clamp(1, n_sym.max(1)) * sps;
        let idx: Vec<usize> = (0..k).collect();
        let mut contribs = Vec::new();
        let mut total = [0.0f64; 4];
        let mut traj = vec![[0.0f64; 4]; k];
        for c in &s.contributions {
            let st = c.stokes_bins().into_iter().fold([0.0; 4], |a, b| {
                [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
            });
            let norm = if st[0] > 0.0 {
                [1.0, st[1] / st[0], st[2] / st[0], st[3] / st[0]]
            } else {
                [0.0; 4]
            };
            // Detected power of this contribution over time (all light collected).
            let ch = c.channel(None);
            let mut spec = c.detected_spectrum(&ch, &grid, &ctx.spectral, s.level);
            if let Some(h) = &c.h_extra {
                spec.iter_mut().zip(h.iter()).for_each(|(a, b)| *a *= b);
            }
            let p = ctx.spectral.inverse_real(spec);
            let avg = p.iter().sum::<f64>() / n as f64;
            // With PMD the state changes in time (`eq:pmd-first-order`): the Stokes waveform.
            match c.stokes_waveform(&grid, &ctx.spectral, s.level) {
                Some(sw) => {
                    for (t, &i) in traj.iter_mut().zip(&idx) {
                        for (q, x) in t.iter_mut().enumerate() {
                            *x += sw[q][i];
                        }
                    }
                }
                None => {
                    for (t, &i) in traj.iter_mut().zip(&idx) {
                        for (q, x) in t.iter_mut().enumerate() {
                            *x += p[i] * norm[q];
                        }
                    }
                }
            }
            for (q, x) in total.iter_mut().enumerate() {
                *x += avg * norm[q];
            }
            let dop = (norm[1] * norm[1] + norm[2] * norm[2] + norm[3] * norm[3]).sqrt();
            // PMD up to here: DGD and the slow output principal state (`eq:pmd-first-order`).
            let (dgd, psp) = match &c.pmd {
                Some(p) => {
                    let (d, s) =
                        crate::pmd::dgd_and_psp(|w| c.pol_transfer(w).unwrap(), p.total_tau());
                    (Some(d), Some(s))
                }
                None => (None, None),
            };
            // Output state across the signal band (±baud/2 around the carrier): with PMD it
            // traces an arc around the principal-state axis (frequency-resolved polarimetry).
            let sweep = c.pmd.as_ref().and_then(|_| {
                let Propagation::Guided { mode_bins, .. } = &c.prop else {
                    return None;
                };
                let vs: Vec<_> = mode_bins.iter().flat_map(|b| c.bin_vectors(b)).collect();
                let n = 121;
                let offsets: Vec<f64> = (0..n)
                    .map(|i| grid.baud * (i as f64 / (n - 1) as f64 - 0.5))
                    .collect();
                let st: Vec<[f64; 3]> = offsets
                    .iter()
                    .map(|&f| {
                        let t = c.pol_transfer(2.0 * std::f64::consts::PI * f).unwrap();
                        let s = vs.iter().fold([0.0; 4], |a, v| {
                            let x =
                                crate::signal::jones_to_stokes(&crate::signal::jones_apply(&t, v));
                            [a[0] + x[0], a[1] + x[1], a[2] + x[2], a[3] + x[3]]
                        });
                        let s0 = s[0].max(1e-300);
                        [s[1] / s0, s[2] / s0, s[3] / s0]
                    })
                    .collect();
                Some(serde_json::json!({ "offsets": offsets, "stokes": st }))
            });
            contribs.push(serde_json::json!({
                "source": c.source.node,
                "average_power": avg,
                "stokes": [norm[1], norm[2], norm[3]],
                "dop": dop,
                "guided": matches!(c.prop, Propagation::Guided { .. }),
                "dgd": dgd,
                "psp": psp,
                "pmd_sweep": sweep,
            }));
        }
        let unit = |v: &[f64; 4]| -> [f64; 3] {
            if v[0] > 0.0 {
                [v[1] / v[0], v[2] / v[0], v[3] / v[0]]
            } else {
                [0.0; 3]
            }
        };
        let tn = unit(&total);
        let dop = (tn[0] * tn[0] + tn[1] * tn[1] + tn[2] * tn[2]).sqrt();
        let tr: Vec<[f64; 3]> = traj.iter().map(unit).collect();
        let value = serde_json::json!({
            "contributions": contribs,
            "average_power": total[0],
            "stokes": tn,
            "dop": dop,
            "trajectory": {
                "sps": sps,
                "baud": grid.baud,
                "s1": tr.iter().map(|x| x[0]).collect::<Vec<_>>(),
                "s2": tr.iter().map(|x| x[1]).collect::<Vec<_>>(),
                "s3": tr.iter().map(|x| x[2]).collect::<Vec<_>>(),
                "s0": traj.iter().map(|x| x[0]).collect::<Vec<_>>(),
            },
        });
        Ok(Output {
            report: Some(Report::Data {
                kind: "poincare".into(),
                value: Arc::new(value),
            }),
            ..Default::default()
        })
    }
}
