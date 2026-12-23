//! Erbium-doped fiber amplifier, single- and few-mode (docs/model/edfa.md; design-document
//! Section 19.5).
//!
//! `eq:edfa-rate` — two-level model of Er³⁺ (Giles & Desurvire 1991) with the transverse
//! dependence kept: at every position z and radius r the upper-level population is
//!
//!   n₂(r, z) = n_t(r) · R_a / (1/τ + R_a + R_e),   R_{a,e}(r, z) = Σ_k P_k ψ_k(r) σ_{a,e}(λ_k) / (h ν_k),
//!
//! summed over signals, pump and ASE (both directions). ψ_k(r) is the normalized intensity of
//! the light k (∫ψ dA = 1): a fiber mode, a mode group, or the cladding for cladding pumping.
//! Each light k grows as
//!
//!   ±dP_k/dz = g_k P_k + 2 M_k h ν_k Δν_k σ_e(λ_k) ∫ψ_k n₂ dA,   g_k = ∫ψ_k [σ_e n₂ − σ_a (n_t − n₂)] dA,
//!
//! (`eq:edfa-gain`; the second term only for ASE, M_k spatial modes, two polarizations). The
//! overlap integrals ∫ψ_k n₂ dA decide which mode group gains how much (differential modal
//! gain). Forward light is integrated from z = 0, backward ASE from z = L, alternately until
//! the populations settle.

use crate::component::*;
use crate::components::{forward_of, one_optical, optical};
use crate::modes::{ModeSet, SolverParams};
use crate::signal::{
    AseInfo, BinState, Contribution, Member, ModeBin, OpticalSignal, Propagation, SourceInfo,
    SpectrumShape,
};
use crate::tx::TxOutput;
use crate::units::{db_to_lin, C0, K_B};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Planck constant \[J·s\].
pub const H_PLANCK: f64 = 6.626_070_15e-34;
/// Wavelength of the McCumber zero-line ε for Er³⁺ in silica \[m\].
const MCCUMBER_WAVELENGTH: f64 = 1531e-9;
/// Temperature of the McCumber relation \[K\].
const TEMPERATURE: f64 = 295.0;

/// Illustrative absorption cross section of Er³⁺ in alumino-germanosilicate glass, 1500 nm
/// band: (wavelength \[nm\], σ_a \[10⁻²⁵ m²\]). Typical shape and peak (≈ 5.7 at 1530 nm), not a
/// specific fiber.
const SIGMA_A_1500: [(f64, f64); 23] = [
    (1450.0, 0.4),
    (1460.0, 0.6),
    (1470.0, 0.95),
    (1480.0, 1.5),
    (1490.0, 2.0),
    (1500.0, 2.5),
    (1510.0, 3.1),
    (1520.0, 4.0),
    (1525.0, 4.8),
    (1530.0, 5.7),
    (1535.0, 5.0),
    (1540.0, 3.6),
    (1545.0, 2.8),
    (1550.0, 2.3),
    (1555.0, 1.9),
    (1560.0, 1.55),
    (1565.0, 1.25),
    (1570.0, 0.95),
    (1580.0, 0.55),
    (1590.0, 0.3),
    (1600.0, 0.17),
    (1620.0, 0.06),
    (1650.0, 0.01),
];

/// Absorption in the 980 nm pump band (⁴I₁₅/₂ → ⁴I₁₁/₂): (nm, 10⁻²⁵ m²). No stimulated
/// emission there (fast decay to ⁴I₁₃/₂).
const SIGMA_A_980: [(f64, f64); 7] = [
    (960.0, 0.3),
    (970.0, 1.4),
    (975.0, 2.3),
    (980.0, 2.5),
    (985.0, 1.9),
    (990.0, 1.0),
    (1000.0, 0.2),
];

fn interp(t: &[(f64, f64)], x: f64) -> f64 {
    if x <= t[0].0 || x >= t[t.len() - 1].0 {
        return 0.0;
    }
    let i = t.iter().position(|p| p.0 > x).unwrap();
    let (a, b) = (t[i - 1], t[i]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

/// Cross sections (σ_a, σ_e) \[m²\] at `lambda`: tabulated absorption; emission from the
/// McCumber relation σ_e = σ_a·exp((ε − hν)/kT) in the 1500 nm band, zero at 980 nm.
pub fn cross_sections(lambda: f64) -> (f64, f64) {
    let nm = lambda * 1e9;
    if nm < 1100.0 {
        return (interp(&SIGMA_A_980, nm) * 1e-25, 0.0);
    }
    let sa = interp(&SIGMA_A_1500, nm) * 1e-25;
    let de = H_PLANCK * C0 * (1.0 / MCCUMBER_WAVELENGTH - 1.0 / lambda);
    (sa, sa * (de / (K_B * TEMPERATURE)).exp())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EdfaParams {
    /// Length of the doped fiber \[m\].
    pub length: f64,
    /// Er³⁺ ion density in the doped region \[m⁻³\].
    pub er_density: f64,
    /// Upper-level lifetime τ \[s\].
    pub lifetime: f64,
    /// Pump power at the input (co-propagating) \[W\].
    pub pump_power: f64,
    pub pump_wavelength: f64,
    /// Mode group the pump travels in (1 = LP01).
    pub pump_group: u32,
    /// Pump in the inner cladding (uniform over `cladding_radius`) instead of a core mode.
    pub cladding_pump: bool,
    pub cladding_radius: f64,
    /// Doped region: inner and outer radius as fractions of the core radius (0, 1 = the whole
    /// core; e.g. 0.5, 1 = a ring).
    pub doping_inner_radius: f64,
    pub doping_radius: f64,
    /// Core of the doped fiber \[m\] and NA; `None` = the same as the fiber before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core_radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub na: Option<f64>,
    /// Optical bandwidth of the output filter: the ASE slice that reaches a receiver \[Hz\].
    pub filter_bandwidth: f64,
    /// Total passive loss (isolators, WDM couplers), half before and half after the doped
    /// fiber \[dB\].
    pub insertion_loss_db: f64,
    /// Integration steps along the fiber.
    pub steps: usize,
    /// ASE spectral bins between 1500 and 1600 nm (for the gain saturation by ASE).
    pub ase_bins: usize,
    /// Spontaneous emission on (`false`: no ASE, a noiseless amplifier, for validation).
    pub ase: bool,
}

impl Default for EdfaParams {
    fn default() -> Self {
        Self {
            length: 10.0,
            er_density: 3e24,
            lifetime: 10e-3,
            pump_power: 0.1,
            pump_wavelength: 980e-9,
            pump_group: 1,
            cladding_pump: false,
            cladding_radius: 62.5e-6,
            doping_inner_radius: 0.0,
            doping_radius: 1.0,
            core_radius: None,
            na: None,
            filter_bandwidth: 125e9,
            insertion_loss_db: 1.0,
            steps: 200,
            ase_bins: 21,
            ase: true,
        }
    }
}

impl EdfaParams {
    pub fn check(&self) -> Result<(), String> {
        let pos = [
            self.length,
            self.er_density,
            self.lifetime,
            self.filter_bandwidth,
            self.cladding_radius,
        ];
        if pos.iter().any(|x| x.is_nan() || *x <= 0.0) {
            return Err(
                "EDFA length, Er density, lifetime, filter bandwidth and cladding \
                        radius must be > 0."
                    .into(),
            );
        }
        if self.pump_power < 0.0 || self.insertion_loss_db < 0.0 {
            return Err("Pump power and insertion loss must be ≥ 0.".into());
        }
        if !(0.0..1.0).contains(&self.doping_inner_radius)
            || !(self.doping_radius > self.doping_inner_radius && self.doping_radius <= 3.0)
        {
            return Err(
                "Doping radii: 0 ≤ inner < outer ≤ 3 (fractions of the core radius).".into(),
            );
        }
        let (sa, _) = cross_sections(self.pump_wavelength);
        if sa <= 0.0 {
            return Err(
                "The pump wavelength must lie in an Er³⁺ absorption band: 960–1000 nm \
                        or 1450–1500 nm."
                    .into(),
            );
        }
        if self.steps < 10 || self.ase_bins < 2 {
            return Err("At least 10 steps and 2 ASE bins.".into());
        }
        Ok(())
    }
}

/// Transverse grid of the doped region: ring centres r \[m\] and areas dA \[m²\].
struct Rings {
    r: Vec<f64>,
    da: Vec<f64>,
}

impl Rings {
    fn new(inner: f64, outer: f64, n: usize) -> Self {
        let dr = (outer - inner) / n as f64;
        let r: Vec<f64> = (0..n).map(|i| inner + (i as f64 + 0.5) * dr).collect();
        let da = r
            .iter()
            .map(|r| 2.0 * std::f64::consts::PI * r * dr)
            .collect();
        Self { r, da }
    }
}

/// Normalized intensity (∫ψ dA = 1, φ-averaged) of mode `k` of `set` at radius `r`.
fn mode_intensity(set: &ModeSet, k: usize, r: f64) -> f64 {
    let m = &set.modes[k];
    let x = r / set.dr - 0.5;
    let f = if x <= 0.0 {
        m.field[0]
    } else {
        let i = x.floor() as usize;
        if i + 1 >= m.field.len() {
            0.0
        } else {
            let u = x - i as f64;
            m.field[i] * (1.0 - u) + m.field[i + 1] * u
        }
    };
    // 2π∫F²r dr = 1 (l = 0); π∫F²r dr = 1 per orientation (l > 0), both orientations equally
    // filled: ⟨cos²⟩ = ½.
    if m.l == 0 {
        f * f
    } else {
        0.5 * f * f
    }
}

/// ψ of a set of members (mode labels with power fractions) on the rings, from mode set `set`.
/// Members not guided in `set` fall back to their group's mean; if the group is not guided,
/// zero.
fn members_intensity(set: &ModeSet, members: &[Member], group: u32, rings: &Rings) -> Vec<f64> {
    let by_label = |l: u32, m: u32| set.modes.iter().position(|x| x.l == l && x.m == m);
    let mut psi = vec![0.0; rings.r.len()];
    let mut add = |k: usize, w: f64| {
        for (p, r) in psi.iter_mut().zip(&rings.r) {
            *p += w * mode_intensity(set, k, *r);
        }
    };
    let group_modes: Vec<usize> = (0..set.modes.len())
        .filter(|&k| set.modes[k].group == group)
        .collect();
    let gw: f64 = group_modes
        .iter()
        .map(|&k| set.modes[k].orientations() as f64)
        .sum();
    for mm in members {
        match by_label(mm.l, mm.m) {
            Some(k) => add(k, mm.frac),
            None => {
                for &k in &group_modes {
                    add(k, mm.frac * set.modes[k].orientations() as f64 / gw);
                }
            }
        }
    }
    psi
}

/// Group intensity (orientation-weighted mean of the group's modes) and its spatial-mode count.
fn group_intensity(set: &ModeSet, group: u32, rings: &Rings) -> (Vec<f64>, u32) {
    let members: Vec<Member> = set
        .modes
        .iter()
        .filter(|m| m.group == group)
        .map(|m| Member {
            l: m.l,
            m: m.m,
            frac: m.orientations() as f64,
        })
        .collect();
    let tot: f64 = members.iter().map(|m| m.frac).sum();
    let members: Vec<Member> = members
        .into_iter()
        .map(|m| Member {
            frac: m.frac / tot,
            ..m
        })
        .collect();
    let count = set
        .modes
        .iter()
        .filter(|m| m.group == group)
        .map(|m| m.orientations())
        .sum();
    (members_intensity(set, &members, group, rings), count)
}

/// One light travelling in the doped fiber.
#[derive(Clone)]
struct Light {
    psi: Vec<f64>,
    sa: f64,
    se: f64,
    /// Photon energy h ν \[J\].
    hv: f64,
    /// Spontaneous emission into this light per unit inversion: 2 M h ν Δν σ_e (ASE only).
    spont: f64,
    forward: bool,
}

/// Result of a doped-fiber solve: power of every light at z = 0 … L (index i·dz) and the
/// population n₂(z, r).
struct Solution {
    p: Vec<Vec<f64>>,
    n2: Vec<Vec<f64>>,
    iterations: usize,
}

/// Solve the steady-state rate and propagation equations (`eq:edfa-rate`, `eq:edfa-gain`).
fn solve_fiber(
    lights: &[Light],
    p0: &[f64],
    rings: &Rings,
    nt: f64,
    tau: f64,
    length: f64,
    steps: usize,
) -> Solution {
    let nl = lights.len();
    let dz = length / steps as f64;
    let mut p = vec![vec![0.0; steps + 1]; nl];
    for (k, l) in lights.iter().enumerate() {
        if l.forward {
            p[k][0] = p0[k];
        } else {
            p[k][steps] = p0[k];
        }
    }
    let nr = rings.r.len();
    let mut n2 = vec![vec![0.0; nr]; steps + 1];
    let pop = |p: &Vec<Vec<f64>>, i: usize, out: &mut Vec<f64>| {
        for (j, o) in out.iter_mut().enumerate() {
            let (mut ra, mut re) = (0.0, 0.0);
            for (k, l) in lights.iter().enumerate() {
                let phi = p[k][i] * l.psi[j] / l.hv;
                ra += phi * l.sa;
                re += phi * l.se;
            }
            *o = nt * ra / (1.0 / tau + ra + re);
        }
    };
    // Gain coefficient and spontaneous source of light k for population `n` \[1/m, W/m\].
    let coeff = |k: usize, n: &[f64]| -> (f64, f64) {
        let l = &lights[k];
        let (mut g, mut s) = (0.0, 0.0);
        for ((psi, da), n) in l.psi.iter().zip(&rings.da).zip(n) {
            let w = psi * da;
            g += w * (l.se * n - l.sa * (nt - n));
            s += w * n;
        }
        (g, l.spont * s)
    };
    let step = |p: f64, g: f64, s: f64| -> f64 {
        let x = g * dz;
        let e = x.exp();
        let f = if x.abs() < 1e-9 { dz } else { (e - 1.0) / g };
        p * e + s * f
    };
    let mut last: Vec<f64> = vec![f64::NAN; nl];
    let mut iterations = 0;
    let mut tmp = vec![0.0; nr];
    for it in 0..60 {
        iterations = it + 1;
        // Forward sweep (Heun: populations at both ends of each step), with the backward light
        // of the previous sweep.
        pop(&p, 0, &mut tmp);
        n2[0].copy_from_slice(&tmp);
        let mut gs = vec![(0.0, 0.0); nl];
        for i in 0..steps {
            for k in 0..nl {
                if lights[k].forward {
                    gs[k] = coeff(k, &n2[i]);
                    p[k][i + 1] = step(p[k][i], gs[k].0, gs[k].1);
                }
            }
            pop(&p, i + 1, &mut tmp);
            let n_mid: Vec<f64> = n2[i].iter().zip(&tmp).map(|(a, b)| 0.5 * (a + b)).collect();
            for k in 0..nl {
                if lights[k].forward {
                    let (g, s) = coeff(k, &n_mid);
                    p[k][i + 1] = step(p[k][i], g, s);
                }
            }
            pop(&p, i + 1, &mut tmp);
            n2[i + 1].copy_from_slice(&tmp);
        }
        // Backward sweep with the populations of the forward sweep.
        let any_back = lights.iter().any(|l| !l.forward);
        if any_back {
            for i in (0..steps).rev() {
                for k in 0..nl {
                    if !lights[k].forward {
                        let n_mid: Vec<f64> = n2[i]
                            .iter()
                            .zip(&n2[i + 1])
                            .map(|(a, b)| 0.5 * (a + b))
                            .collect();
                        let (g, s) = coeff(k, &n_mid);
                        p[k][i] = step(p[k][i + 1], g, s);
                    }
                }
            }
        }
        let out: Vec<f64> = (0..nl)
            .map(|k| {
                if lights[k].forward {
                    p[k][steps]
                } else {
                    p[k][0]
                }
            })
            .collect();
        let done = out
            .iter()
            .zip(&last)
            .all(|(a, b)| (a - b).abs() <= 1e-9 * a.abs().max(1e-30));
        last = out;
        if done || !any_back {
            break;
        }
    }
    Solution { p, n2, iterations }
}

/// Erbium-doped fiber amplifier (`edfa`): single- or few-mode, core or cladding pumped.
pub struct Edfa(pub EdfaParams);

/// A signal (or incoming ASE) mode bin amplified by the EDFA.
struct Channel {
    ci: usize,
    bi: usize,
    lambda: f64,
    group: u32,
    power: f64,
}

impl Component for Edfa {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        // The gain depends on the average input powers only (τ ≫ symbol time): linear in the
        // waveform.
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        amplify(ctx, &self.0, forward_of(&inputs[0])?, None, true)
    }
}

/// One pump light entering the doped fiber: where it is (`psi`), its power, direction and the
/// output bin that carries its remainder (`None`: internal pump or backward pump).
struct PumpIn {
    psi: Vec<f64>,
    lambda: f64,
    power: f64,
    forward: bool,
    out: Option<(usize, Option<usize>)>,
}

/// The doped fiber with its signals, ASE and pumps (`eq:edfa-rate`, `eq:edfa-gain`). `internal`:
/// the pump of `p` (an `edfa`); pump light in `s` is a forward pump, pump light in `bwd` a
/// backward pump (an `erbium_fiber`). External pumps pass the input half of the insertion loss.
fn amplify(
    ctx: &mut ProcessCtx,
    p: &EdfaParams,
    s: &OpticalSignal,
    bwd: Option<&OpticalSignal>,
    internal: bool,
) -> Result<Output, String> {
    {
        let mut out = s.clone();
        // Basis of the light: the fiber before the amplifier.
        let solver0 = match s.contributions.iter().find_map(|c| match &c.prop {
            Propagation::Guided { solver, .. } => Some(solver.clone()),
            _ => None,
        }) {
            Some(x) => x,
            None if s.contributions.is_empty() => return Ok(one_optical(out)),
            None => {
                return Err(
                    "The EDFA amplifies light guided in a fiber: put a fiber (or patch \
                            cord) before it."
                        .into(),
                )
            }
        };
        let mut edf = solver0.clone();
        if let Some(a) = p.core_radius {
            edf.core_radius = a;
        }
        if let Some(na) = p.na {
            edf.na = na;
        }
        let modes_at = |ctx: &mut ProcessCtx, lam: f64| -> Arc<ModeSet> {
            ctx.shared.modes(&SolverParams {
                wavelength: lam,
                ..edf.clone()
            })
        };
        let a = edf.core_radius;
        let rings = Rings::new(p.doping_inner_radius * a, p.doping_radius * a, 32);
        let t_half = db_to_lin(-0.5 * p.insertion_loss_db);

        // Signals and incoming ASE: one light per mode bin.
        let mut channels = Vec::new();
        let mut lights = Vec::new();
        let mut p0 = Vec::new();
        for (ci, c) in s.contributions.iter().enumerate() {
            if c.source.pump.is_some() {
                continue;
            }
            let Propagation::Guided { mode_bins, .. } = &c.prop else {
                return Err("Every light at the EDFA input must be guided in a fiber.".into());
            };
            let set = modes_at(ctx, c.source.wavelength);
            let (sa, se) = cross_sections(c.source.wavelength);
            let p_src = c.source.power_spec[0].re / c.source.power_spec.len() as f64;
            for (bi, b) in mode_bins.iter().enumerate() {
                let power = p_src * c.bin_power(b) * t_half;
                lights.push(Light {
                    psi: members_intensity(&set, &b.members, b.group, &rings),
                    sa,
                    se,
                    hv: H_PLANCK * C0 / c.source.wavelength,
                    spont: 0.0,
                    forward: true,
                });
                p0.push(power);
                channels.push(Channel {
                    ci,
                    bi,
                    lambda: c.source.wavelength,
                    group: b.group,
                    power,
                });
            }
        }
        let n_ch = lights.len();
        // Pumps.
        let clad = vec![1.0 / (std::f64::consts::PI * p.cladding_radius.powi(2)); rings.r.len()];
        let mut pumps: Vec<PumpIn> = Vec::new();
        let group_psi = |ctx: &mut ProcessCtx, lam: f64, g: u32| -> Result<Vec<f64>, String> {
            let set = modes_at(ctx, lam);
            if !set.modes.iter().any(|m| m.group == g) {
                return Err(format!(
                    "The doped fiber does not guide mode group {g} at the pump wavelength {:.0} nm.",
                    lam * 1e9
                ));
            }
            Ok(group_intensity(&set, g, &rings).0)
        };
        if internal {
            let psi = if p.cladding_pump {
                clad.clone()
            } else {
                group_psi(ctx, p.pump_wavelength, p.pump_group)?
            };
            pumps.push(PumpIn {
                psi,
                lambda: p.pump_wavelength,
                power: p.pump_power,
                forward: true,
                out: None,
            });
        }
        for (sig, forward) in [(Some(s), true), (bwd, false)] {
            let Some(sig) = sig else { continue };
            for (ci, c) in sig.contributions.iter().enumerate() {
                let Some(info) = c.source.pump else {
                    if !forward {
                        return Err(
                            "Only pump light (a pump laser) may enter the backward pump \
                                    port."
                                .into(),
                        );
                    }
                    continue;
                };
                let lam = c.source.wavelength;
                let p_src = c.source.power_spec[0].re / c.source.power_spec.len() as f64;
                let tl = t_half;
                let at = |bi: Option<usize>| if forward { Some((ci, bi)) } else { None };
                match &c.prop {
                    _ if info.cladding => pumps.push(PumpIn {
                        psi: clad.clone(),
                        lambda: lam,
                        power: p_src * c.transmission() * tl,
                        forward,
                        out: at(None),
                    }),
                    Propagation::Guided { mode_bins, .. } => {
                        let set = modes_at(ctx, lam);
                        for (bi, b) in mode_bins.iter().enumerate() {
                            pumps.push(PumpIn {
                                psi: members_intensity(&set, &b.members, b.group, &rings),
                                lambda: lam,
                                power: p_src * c.bin_power(b) * tl,
                                forward,
                                out: at(Some(bi)),
                            });
                        }
                    }
                    Propagation::FreeSpace { launch_groups, .. } => {
                        let lg = launch_groups.clone().unwrap_or_else(|| vec![(1, 1.0)]);
                        let t = p_src * c.transmission() * tl;
                        let tot: f64 = lg.iter().map(|x| x.1).sum::<f64>().max(1e-300);
                        for (g, f) in lg {
                            pumps.push(PumpIn {
                                psi: group_psi(ctx, lam, g)?,
                                lambda: lam,
                                power: t * f / tot,
                                forward,
                                out: at(None),
                            });
                        }
                    }
                }
            }
        }
        let n_pump = pumps.len();
        for pm in &pumps {
            let (psa, pse) = cross_sections(pm.lambda);
            lights.push(Light {
                psi: pm.psi.clone(),
                sa: psa,
                se: pse,
                hv: H_PLANCK * C0 / pm.lambda,
                spont: 0.0,
                forward: pm.forward,
            });
            p0.push(pm.power);
        }
        // ASE bins (both directions) for the saturation, per group guided at 1550 nm.
        let ref_set = modes_at(ctx, 1550e-9);
        let mut groups: Vec<u32> = ref_set.modes.iter().map(|m| m.group).collect();
        groups.sort_unstable();
        groups.dedup();
        let gi: Vec<(Vec<f64>, u32)> = groups
            .iter()
            .map(|&g| group_intensity(&ref_set, g, &rings))
            .collect();
        let nb = if p.ase { p.ase_bins } else { 0 };
        let dl = 100e-9 / nb as f64;
        for j in 0..nb {
            let lam = 1500e-9 + (j as f64 + 0.5) * dl;
            let (sa, se) = cross_sections(lam);
            let hv = H_PLANCK * C0 / lam;
            let dnu = C0 * dl / (lam * lam);
            for (psi, m) in &gi {
                for forward in [true, false] {
                    lights.push(Light {
                        psi: psi.clone(),
                        sa,
                        se,
                        hv,
                        spont: 2.0 * *m as f64 * hv * dnu * se,
                        forward,
                    });
                    p0.push(0.0);
                }
            }
        }
        let nt = p.er_density;
        let sol = solve_fiber(&lights, &p0, &rings, nt, p.lifetime, p.length, p.steps);
        let steps = p.steps;
        let gains: Vec<f64> = (0..n_ch)
            .map(|k| {
                if p0[k] > 0.0 {
                    sol.p[k][steps] / p0[k]
                } else {
                    // A bin without power: its small-signal gain from the populations.
                    small_signal_gain(&lights[k], &sol.n2, &rings, nt, p.length / steps as f64)
                }
            })
            .collect();

        // Output: every bin × internal gain × output loss.
        for (ch, g) in channels.iter().zip(&gains) {
            if let Propagation::Guided { mode_bins, .. } = &mut out.contributions[ch.ci].prop {
                mode_bins[ch.bi].state.scale(g * t_half * t_half);
            }
        }
        // Remaining forward pump light leaves at the output (per bin, or per free-space
        // contribution); backward pump light leaves at the input and is only reported.
        let mut pump_out = 0.0;
        let mut pump_back = 0.0;
        let mut per_contrib: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for (k, pm) in pumps.iter().enumerate() {
            let l = n_ch + k;
            let (p_end, p_start) = if pm.forward {
                (sol.p[l][steps], p0[l])
            } else {
                (sol.p[l][0], p0[l])
            };
            if pm.forward {
                pump_out += p_end * t_half;
            } else {
                pump_back += p_end;
            }
            let ratio = if p_start > 0.0 { p_end / p_start } else { 0.0 };
            match pm.out {
                Some((ci, Some(bi))) => {
                    if let Propagation::Guided { mode_bins, .. } = &mut out.contributions[ci].prop {
                        mode_bins[bi].state.scale(ratio * t_half * t_half);
                    }
                }
                Some((ci, None)) => {
                    let e = per_contrib.entry(ci).or_default();
                    e.0 += p_end;
                    e.1 += p_start;
                }
                None => {}
            }
        }
        for (ci, (a, b)) in per_contrib {
            let r = if b > 0.0 { a / b } else { 0.0 };
            out.contributions[ci].scale(r * t_half * t_half);
        }

        // ASE at each signal wavelength, per group: forward PSD per mode and polarization
        // (`eq:edfa-ase`) through the converged populations.
        let mut wavelengths: Vec<f64> = Vec::new();
        for ch in channels.iter().filter(|_| p.ase) {
            if s.contributions[ch.ci].source.ase.is_none()
                && !wavelengths.iter().any(|w| (w - ch.lambda).abs() < 1e-13)
            {
                wavelengths.push(ch.lambda);
            }
        }
        let dz = p.length / steps as f64;
        let mut ase_report = Vec::new();
        for &lam in &wavelengths {
            let set = modes_at(ctx, lam);
            let (sa, se) = cross_sections(lam);
            let hv = H_PLANCK * C0 / lam;
            let mut per_group: BTreeMap<u32, (f64, u32)> = BTreeMap::new();
            for &g in &groups {
                if !set.modes.iter().any(|m| m.group == g) {
                    continue;
                }
                let (psi, m) = group_intensity(&set, g, &rings);
                let probe = Light {
                    psi,
                    sa,
                    se,
                    hv,
                    spont: hv * se,
                    forward: true,
                };
                let psd = integrate_probe(&probe, &sol.n2, &rings, nt, dz);
                per_group.insert(g, (psd, m));
            }
            // The contribution whose basis the ASE uses: the first one at this wavelength.
            let ci = channels
                .iter()
                .find(|ch| (ch.lambda - lam).abs() < 1e-13)
                .map(|ch| ch.ci)
                .unwrap();
            let bw = p.filter_bandwidth;
            let new: BTreeMap<u32, f64> = per_group
                .iter()
                .map(|(&g, &(psd, m))| (g, 2.0 * m as f64 * psd * bw * t_half))
                .collect();
            ase_report.push(serde_json::json!({
                "wavelength": lam,
                "groups": per_group.iter().map(|(g, (psd, m))| serde_json::json!({
                    "group": g, "modes": m, "psd_per_mode": psd * t_half,
                })).collect::<Vec<_>>(),
            }));
            add_ase(&mut out, ci, lam, &new, bw, ctx);
        }

        // Report: per signal channel gain and noise figure, per group, inversion along z.
        let mut rows = Vec::new();
        for (k, ch) in channels.iter().enumerate() {
            let c = &s.contributions[ch.ci];
            if c.source.ase.is_some() {
                continue;
            }
            let hv = H_PLANCK * C0 / ch.lambda;
            let g = gains[k];
            let psd = ase_report
                .iter()
                .find(|a| (a["wavelength"].as_f64().unwrap() - ch.lambda).abs() < 1e-13)
                .and_then(|a| {
                    a["groups"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|x| x["group"].as_u64() == Some(ch.group as u64))
                        .map(|x| x["psd_per_mode"].as_f64().unwrap() / t_half)
                })
                .unwrap_or(0.0);
            // NF = (2 S/(hν) + 1)/G, referred to the amplifier input (input loss included).
            let nf = (2.0 * psd / hv + 1.0) / g / t_half;
            rows.push(serde_json::json!({
                "source": c.source.node, "group": ch.group, "wavelength": ch.lambda,
                "input_power": ch.power / t_half, "output_power": ch.power * g * t_half,
                "gain_db": 10.0 * (g * t_half * t_half).log10(), "nf_db": 10.0 * nf.log10(),
            }));
        }
        let mean_inv: Vec<f64> = sol
            .n2
            .iter()
            .map(|n| {
                let a: f64 = rings.da.iter().sum();
                n.iter().zip(&rings.da).map(|(x, d)| x * d).sum::<f64>() / (a * nt)
            })
            .collect();
        let gain_db: Vec<f64> = rows
            .iter()
            .map(|r| r["gain_db"].as_f64().unwrap())
            .collect();
        // Differential modal gain: over the groups that carry signal (≥ 5 % of the strongest
        // bin), at each wavelength the gain is the same for every bin of a group.
        let pmax = rows
            .iter()
            .map(|r| r["input_power"].as_f64().unwrap())
            .fold(0.0, f64::max);
        let mut per_group: BTreeMap<u32, f64> = BTreeMap::new();
        for (r, g) in rows.iter().zip(&gain_db) {
            if r["input_power"].as_f64().unwrap() >= 0.05 * pmax {
                per_group.insert(r["group"].as_u64().unwrap() as u32, *g);
            }
        }
        let dmg = if per_group.is_empty() {
            0.0
        } else {
            per_group.values().cloned().fold(f64::MIN, f64::max)
                - per_group.values().cloned().fold(f64::MAX, f64::min)
        };
        let value = serde_json::json!({
            "channels": rows,
            "groups": per_group.iter().map(|(g, d)| serde_json::json!({ "group": g, "gain_db": d })).collect::<Vec<_>>(),
            "gain_spread_db": dmg,
            "pump_power": pumps.iter().map(|x| x.power).sum::<f64>(),
            "pump_remaining": pump_out,
            "pump_backward_remaining": pump_back,
            "pumps": n_pump,
            "inversion": mean_inv.iter().step_by((steps / 50).max(1)).collect::<Vec<_>>(),
            "ase": ase_report,
            "iterations": sol.iterations,
        });
        let mut o = one_optical(out);
        o.report = Some(Report::Data {
            kind: "edfa".into(),
            value: Arc::new(value),
        });
        Ok(o)
    }
}

/// exp(∫g dz) of a light through the populations (no spontaneous term).
fn small_signal_gain(l: &Light, n2: &[Vec<f64>], rings: &Rings, nt: f64, dz: f64) -> f64 {
    let mut lg = 0.0;
    for (i, n) in n2.iter().enumerate().take(n2.len() - 1) {
        let g = |n: &[f64]| -> f64 {
            (0..rings.r.len())
                .map(|j| l.psi[j] * rings.da[j] * (l.se * n[j] - l.sa * (nt - n[j])))
                .sum()
        };
        lg += 0.5 * (g(n) + g(&n2[i + 1])) * dz;
    }
    lg.exp()
}

/// Forward ASE PSD per mode and polarization at z = L \[W/Hz\]: dS/dz = g S + hν σ_e ∫ψ n₂ dA
/// (coefficients averaged over each step).
fn integrate_probe(l: &Light, n2: &[Vec<f64>], rings: &Rings, nt: f64, dz: f64) -> f64 {
    let coeff = |n: &[f64]| -> (f64, f64) {
        let (mut g, mut sp) = (0.0, 0.0);
        for ((psi, da), n) in l.psi.iter().zip(&rings.da).zip(n) {
            let w = psi * da;
            g += w * (l.se * n - l.sa * (nt - n));
            sp += w * n;
        }
        (g, sp * l.spont)
    };
    let mut s = 0.0;
    for i in 0..n2.len() - 1 {
        let (g0, s0) = coeff(&n2[i]);
        let (g1, s1) = coeff(&n2[i + 1]);
        let (g, sp) = (0.5 * (g0 + g1), 0.5 * (s0 + s1));
        let x = g * dz;
        let f = if x.abs() < 1e-9 {
            dz
        } else {
            (x.exp() - 1.0) / g
        };
        s = s * x.exp() + sp * f;
    }
    s
}

/// Add the new ASE power per group (`new`, \[W\] in the filter bandwidth) at wavelength `lam` to
/// the output: into an incoming ASE contribution at that wavelength (already amplified), or as a
/// new contribution in the basis of contribution `ci`.
fn add_ase(
    out: &mut OpticalSignal,
    ci: usize,
    lam: f64,
    new: &BTreeMap<u32, f64>,
    bw: f64,
    ctx: &ProcessCtx,
) {
    let level = out.level;
    let unpol = [1.0, 0.0, 0.0, 0.0];
    let (basis, solver, reference_delay) = match &out.contributions[ci].prop {
        Propagation::Guided {
            basis,
            solver,
            reference_delay,
            ..
        } => (basis.clone(), solver.clone(), *reference_delay),
        _ => return,
    };
    let members_of = |g: u32| -> Vec<Member> {
        let ms: Vec<Member> = basis
            .modes
            .iter()
            .filter(|m| m.group == g)
            .map(|m| Member {
                l: m.l,
                m: m.m,
                frac: m.orientations() as f64,
            })
            .collect();
        let tot: f64 = ms.iter().map(|m| m.frac).sum();
        ms.into_iter()
            .map(|m| Member {
                frac: m.frac / tot,
                ..m
            })
            .collect()
    };
    let existing = out
        .contributions
        .iter()
        .position(|c| c.source.ase.is_some() && (c.source.wavelength - lam).abs() < 1e-13);
    let mut total: BTreeMap<u32, f64> = new.clone();
    if let Some(e) = existing {
        let c = &out.contributions[e];
        if let Propagation::Guided { mode_bins, .. } = &c.prop {
            for b in mode_bins {
                *total.entry(b.group).or_default() += c.bin_power(b);
            }
        }
    }
    let mode_bins: Vec<ModeBin> = total
        .iter()
        .filter(|(g, _)| basis.modes.iter().any(|m| m.group == **g))
        .map(|(&g, &pw)| ModeBin {
            group: g,
            members: members_of(g),
            state: BinState::new(level, pw, &unpol),
            delay: 0.0,
            slope: 0.0,
            spread: 0.0,
            coupled: false,
        })
        .collect();
    let prop = Propagation::Guided {
        basis,
        solver,
        mode_bins,
        reference_delay,
    };
    if let Some(e) = existing {
        out.contributions[e].prop = prop;
        return;
    }
    let n = ctx.grid.n();
    let ones = vec![1.0; n];
    let spec = Arc::new(ctx.spectral.forward(&ones));
    let source = Arc::new(SourceInfo {
        node: format!("{} ASE", ctx.node),
        tx: Arc::new(TxOutput {
            symbols: vec![],
            levels: vec![1.0],
            sample_rate: ctx.grid.fs(),
            power: ones,
            rin: vec![0.0; n],
            vcsel_bandwidth: 0.0,
        }),
        power_spec: spec.clone(),
        rin_spec: Arc::new(vec![num_complex::Complex64::new(0.0, 0.0); n]),
        power_sq_spec: spec,
        rin_lin: 0.0,
        wavelength: lam,
        // Flat over the filter bandwidth: RMS width B/√12 (in wavelength).
        spectral_width_rms: lam * lam * bw / C0 / 12f64.sqrt(),
        spectrum_shape: SpectrumShape::Gaussian,
        beam_radius: 0.0,
        vcsel_mode_groups: 0,
        stokes: unpol,
        tx_noise: vec![],
        chirp: None,
        ase: Some(AseInfo { bandwidth: bw }),
        pump: None,
        field: None,
    });
    out.contributions.push(Contribution {
        source,
        prop,
        h_extra: None,
        jones: None,
        pmd: None,
    });
}

/// Parameters of a bare doped fiber (`erbium_fiber`): the doped-fiber part of [`EdfaParams`]
/// (its pump fields are ignored) and the backward pump port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErbiumFiberParams {
    #[serde(flatten)]
    pub fiber: EdfaParams,
    /// Input `pump_fwd`: pump light entering at the fiber's input end with the signals (a
    /// built-in WDM coupler). Pump light on `in` is a forward pump too.
    pub forward_pump: bool,
    /// Input `pump_bwd`: pump light entering at the fiber's output end (backward pump).
    pub backward_pump: bool,
}

impl Default for ErbiumFiberParams {
    fn default() -> Self {
        Self {
            fiber: EdfaParams {
                insertion_loss_db: 0.0,
                ..EdfaParams::default()
            },
            forward_pump: true,
            backward_pump: false,
        }
    }
}

impl ErbiumFiberParams {
    /// Default parameters as JSON without the pump fields of `edfa`.
    pub fn default_json() -> serde_json::Value {
        let mut v = serde_json::to_value(Self::default()).expect("serializable");
        if let Some(o) = v.as_object_mut() {
            for k in [
                "pump_power",
                "pump_wavelength",
                "pump_group",
                "cladding_pump",
            ] {
                o.remove(k);
            }
        }
        v
    }
}

/// Er³⁺-doped fiber (`erbium_fiber`): the doped fiber of an EDFA without its own pump. Pump light
/// (`pump_laser`) arriving on `in` with the signals is a forward pump, on `pump_bwd` a backward
/// pump. Remaining forward pump light leaves at `out`.
pub struct ErbiumFiber(pub ErbiumFiberParams);

impl Component for ErbiumFiber {
    fn inputs(&self) -> Vec<PortSpec> {
        let mut v = vec![PortSpec::new("in", optical())];
        if self.0.forward_pump {
            v.push(PortSpec::new("pump_fwd", optical()));
        }
        if self.0.backward_pump {
            v.push(PortSpec::new("pump_bwd", optical()));
        }
        v
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let mut k = 1;
        let fwd = if self.0.forward_pump {
            k += 1;
            Some(forward_of(&inputs[1])?)
        } else {
            None
        };
        let bwd = match self.0.backward_pump {
            true => Some(forward_of(&inputs[k])?),
            false => None,
        };
        // Forward pump port: its light joins the signals at the input (pump light only).
        let mut joined;
        let s = match fwd {
            Some(f) => {
                if f.contributions.iter().any(|c| c.source.pump.is_none()) {
                    return Err(
                        "Only pump light (a pump laser) may enter the forward pump port; \
                                signals go to `in`."
                            .into(),
                    );
                }
                joined = forward_of(&inputs[0])?.clone();
                joined.contributions.extend(f.contributions.iter().cloned());
                &joined
            }
            None => forward_of(&inputs[0])?,
        };
        let has_pump = s.contributions.iter().any(|c| c.source.pump.is_some())
            || bwd.is_some_and(|b| b.contributions.iter().any(|c| c.source.pump.is_some()));
        let mut o = amplify(ctx, &self.0.fiber, s, bwd, false)?;
        if !has_pump {
            o.warnings.push(
                "No pump light reaches the doped fiber: it only absorbs. Connect a pump laser \
                 to its forward or backward pump port."
                    .into(),
            );
        }
        Ok(o)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PumpLaserParams {
    /// Output power \[W\].
    pub power: f64,
    pub wavelength: f64,
    /// Mode group the pump is launched into at the first fiber (1 = LP01).
    pub group: u32,
    /// Multimode pump diode into the inner cladding of a double-clad fiber.
    pub cladding: bool,
}

impl Default for PumpLaserParams {
    fn default() -> Self {
        Self {
            power: 0.1,
            wavelength: 980e-9,
            group: 1,
            cladding: false,
        }
    }
}

impl PumpLaserParams {
    pub fn check(&self) -> Result<(), String> {
        if self.power < 0.0 || self.group == 0 {
            return Err("Pump power ≥ 0 W and mode group ≥ 1.".into());
        }
        if cross_sections(self.wavelength).0 <= 0.0 {
            return Err(
                "The pump wavelength must lie in an Er³⁺ absorption band: 960–1000 nm \
                        or 1450–1500 nm."
                    .into(),
            );
        }
        Ok(())
    }
}

/// Pump laser (`pump_laser`): continuous light at the pump wavelength, launched into a core mode
/// group or the inner cladding. It travels through fibers, splitters and couplers like any light.
pub struct PumpLaser(pub PumpLaserParams);

impl Component for PumpLaser {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, _: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let n = ctx.grid.n();
        let power = vec![p.power; n];
        let spec = Arc::new(ctx.spectral.forward(&power));
        let sq: Vec<f64> = power.iter().map(|x| x * x).collect();
        let unpol = [1.0, 0.0, 0.0, 0.0];
        let source = Arc::new(SourceInfo {
            node: ctx.node.to_string(),
            tx: Arc::new(TxOutput {
                symbols: vec![],
                levels: vec![p.power],
                sample_rate: ctx.grid.fs(),
                power,
                rin: vec![0.0; n],
                vcsel_bandwidth: 0.0,
            }),
            power_spec: spec,
            rin_spec: Arc::new(vec![num_complex::Complex64::new(0.0, 0.0); n]),
            power_sq_spec: Arc::new(ctx.spectral.forward(&sq)),
            rin_lin: 0.0,
            wavelength: p.wavelength,
            spectral_width_rms: 0.5e-9,
            spectrum_shape: SpectrumShape::Gaussian,
            beam_radius: 3e-6,
            vcsel_mode_groups: 1,
            stokes: unpol,
            tx_noise: vec![],
            chirp: None,
            ase: None,
            pump: Some(crate::signal::PumpInfo {
                cladding: p.cladding,
            }),
            field: None,
        });
        Ok(one_optical(OpticalSignal {
            level: ctx.settings.level,
            resolution: ctx.settings.resolution,
            contributions: vec![Contribution {
                source,
                prop: Propagation::FreeSpace {
                    offset: 0.0,
                    tilt: 0.0,
                    factor: 1.0,
                    launch_groups: (!p.cladding).then(|| vec![(p.group, 1.0)]),
                    beam: None,
                },
                h_extra: None,
                jones: None,
                pmd: None,
            }],
        }))
    }
}
