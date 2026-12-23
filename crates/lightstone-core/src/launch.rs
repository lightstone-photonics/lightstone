//! Fiber launch system (`fiber_launch`, docs/model/fiber-launch.md; validation V29): a lens that
//! focuses a collimated free-space beam onto the facet of the next fiber, on a 3-axis stage
//! with a tilt adjustment.
//!
//! `eq:launch-focus` — a collimated Gaussian beam of 1/e² radius w_in at the lens (focal length
//! f) has its waist w₀ = λf/(πw_in) in the focal plane. The stage moves the fiber facet by
//! (x, y) across the beam and by z along it (z > 0: the facet is behind the focus). The fiber
//! then sees a beam of radius w(z) with wavefront curvature 1/R(z), offset (x, y) and tilt
//! (θx, θy); its overlap with the fiber's modes gives the coupled power per mode
//! (`coupling.md`, `facet_beam`). The lens's clear aperture D clips the input beam:
//! T_clip = 1 − exp(−2(D/2)²/w_in²).

use crate::component::*;
use crate::components::{forward_of, one_optical, optical};
use crate::signal::*;
use crate::units::db_to_lin;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FiberLaunchParams {
    /// 1/e² intensity diameter of the collimated input beam at the lens \[m\].
    pub beam_diameter: f64,
    /// Focal length of the lens \[m\].
    pub focal_length: f64,
    /// Clear aperture of the lens \[m\].
    pub clear_aperture: f64,
    /// Stage position of the fiber facet across the beam \[m\].
    pub x: f64,
    pub y: f64,
    /// Stage position along the beam \[m\]: the facet's distance behind the focus.
    pub z: f64,
    /// Angle of the beam to the fiber axis in the x–z and y–z planes \[rad\].
    pub tilt_x: f64,
    pub tilt_y: f64,
    /// Loss of the lens (surfaces, coatings) \[dB\].
    pub insertion_loss_db: f64,
}

impl Default for FiberLaunchParams {
    fn default() -> Self {
        Self {
            beam_diameter: 2.0e-3,
            focal_length: 11.0e-3,
            clear_aperture: 5.0e-3,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            insertion_loss_db: 0.2,
        }
    }
}

impl FiberLaunchParams {
    pub fn check(&self) -> Result<(), String> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        if !pos(self.beam_diameter) || !pos(self.focal_length) || !pos(self.clear_aperture) {
            return Err("Beam diameter, focal length and clear aperture must be > 0.".into());
        }
        let fin = [self.x, self.y, self.z, self.tilt_x, self.tilt_y];
        if fin.iter().any(|v| !v.is_finite()) || self.tilt_x.abs() > 0.5 || self.tilt_y.abs() > 0.5
        {
            return Err("Stage positions finite, tilts within ±0.5 rad.".into());
        }
        if self.insertion_loss_db.is_nan() || self.insertion_loss_db < 0.0 {
            return Err("Insertion loss ≥ 0 dB.".into());
        }
        Ok(())
    }

    /// Waist of the focused beam at wavelength `lam` \[m\] (`eq:launch-focus`).
    pub fn waist(&self, lam: f64) -> f64 {
        lam * self.focal_length / (PI * 0.5 * self.beam_diameter)
    }

    /// Transmission of the clear aperture for the Gaussian input beam.
    pub fn clip(&self) -> f64 {
        let a = 0.5 * self.clear_aperture;
        let w = 0.5 * self.beam_diameter;
        1.0 - (-2.0 * a * a / (w * w)).exp()
    }
}

/// Fiber launch system (`fiber_launch`): lens, 3-axis stage and tilt between a free-space
/// source and the first fiber.
pub struct FiberLaunch(pub FiberLaunchParams);

impl Component for FiberLaunch {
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
        let p = &self.0;
        let mut s = forward_of(&inputs[0])?.clone();
        let t = p.clip() * db_to_lin(-p.insertion_loss_db);
        let mut sources = Vec::new();
        let mut warnings = Vec::new();
        for c in s.contributions.iter_mut() {
            let lam = c.source.wavelength;
            match &mut c.prop {
                Propagation::FreeSpace {
                    offset,
                    tilt,
                    factor,
                    launch_groups,
                    beam,
                } => {
                    if launch_groups.is_some() {
                        return Err(
                            "Light from a mode-group multiplexer is already launched; the fiber \
                             launch couples a free-space beam."
                                .into(),
                        );
                    }
                    let w0 = p.waist(lam);
                    *offset = p.x;
                    *tilt = p.tilt_x;
                    *factor *= t;
                    *beam = Some(LaunchBeam {
                        waist: w0,
                        defocus: p.z,
                        offset_y: p.y,
                        tilt_y: p.tilt_y,
                    });
                    let zr = PI * w0 * w0 / lam;
                    sources.push(serde_json::json!({
                        "source": c.source.node, "wavelength": lam, "waist": w0,
                        "mode_field_diameter": 2.0 * w0, "rayleigh_range": zr,
                    }));
                }
                Propagation::Guided { .. } => {
                    return Err(
                        "The fiber launch couples free-space light into a fiber: put it between \
                         the source and the first fiber."
                            .into(),
                    )
                }
            }
        }
        let na = (0.5 * p.beam_diameter / p.focal_length).atan().sin();
        if na > 0.3 {
            warnings.push(format!(
                "The focusing NA is {na:.2}: the Gaussian beam model (paraxial) is approximate above about 0.3."
            ));
        }
        if p.clip() < 0.99 {
            warnings.push(format!(
                "The lens's clear aperture clips the input beam ({:.1} % transmitted).",
                100.0 * p.clip()
            ));
        }
        let mut out = one_optical(s);
        out.warnings = warnings;
        out.report = Some(Report::Data {
            kind: "fiber_launch".into(),
            value: Arc::new(serde_json::json!({
                "sources": sources,
                "na": na,
                "clip_transmission": p.clip(),
                "transmission": t,
                "x": p.x, "y": p.y, "z": p.z, "tilt_x": p.tilt_x, "tilt_y": p.tilt_y,
            })),
        });
        Ok(out)
    }
}

/// An axis of the alignment map: the stage's x, y, z or the tilts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
    TiltX,
    TiltY,
}

impl Axis {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "x" => Axis::X,
            "y" => Axis::Y,
            "z" => Axis::Z,
            "tilt_x" => Axis::TiltX,
            "tilt_y" => Axis::TiltY,
            _ => return None,
        })
    }
    fn set(self, l: &mut crate::config::LaunchConfig, v: f64) {
        match self {
            Axis::X => l.offset = v,
            Axis::Y => l.offset_y = v,
            Axis::Z => l.defocus = v,
            Axis::TiltX => l.tilt = v,
            Axis::TiltY => l.tilt_y = v,
        }
    }
}

/// Alignment map: the fraction of the beam coupled into the guided modes of `set` on an
/// `n` × `n` grid of axis `a` (columns, −span_a … span_a) and axis `b` (rows, top = +span_b),
/// the other parameters as in `base`. Row-major.
pub fn coupling_map(
    set: &crate::modes::ModeSet,
    base: &crate::config::LaunchConfig,
    (a, span_a): (Axis, f64),
    (b, span_b): (Axis, f64),
    n: usize,
    angular_points: usize,
) -> Vec<f64> {
    let n = n.max(2);
    // The quadrature must resolve the highest azimuthal order of the fiber (2 l_max < M).
    let l_max = set.modes.iter().map(|m| m.l).max().unwrap_or(0) as usize;
    let angular_points = angular_points.max((2 * l_max + 2).next_power_of_two());
    let mut out = vec![0.0; n * n];
    for j in 0..n {
        let vb = span_b * (1.0 - 2.0 * j as f64 / (n - 1) as f64);
        for i in 0..n {
            let va = span_a * (-1.0 + 2.0 * i as f64 / (n - 1) as f64);
            let mut l = base.clone();
            a.set(&mut l, va);
            b.set(&mut l, vb);
            out[j * n + i] =
                crate::coupling::couple_launch(set, &l, angular_points).guided_fraction;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LaunchConfig;
    use crate::modes::{solve, SolverParams};

    /// The map of an aligned launch peaks at the centre, is symmetric in x, and a coarse map of
    /// a single-mode fiber is quick (the inspector computes it on demand).
    #[test]
    fn map_peaks_at_the_aligned_position() {
        let f =
            crate::components::fiber_config("smf", &serde_json::json!({ "length": 1.0 })).unwrap();
        let set = solve(&SolverParams::from_fiber(&f, 1550e-9));
        let base = LaunchConfig {
            beam_radius: 5.4e-6,
            vcsel_mode_groups: 1,
            ..LaunchConfig::default()
        };
        let t = std::time::Instant::now();
        let m = coupling_map(&set, &base, (Axis::X, 8e-6), (Axis::Z, 200e-6), 21, 64);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let c = m[10 * 21 + 10];
        assert!(
            m.iter().all(|&v| v <= c + 1e-12),
            "the centre is the maximum"
        );
        for j in 0..21 {
            for i in 0..21 {
                assert!((m[j * 21 + i] - m[j * 21 + 20 - i]).abs() < 1e-6);
            }
        }
        eprintln!("21×21 map: {ms:.0} ms (release)");
        let t = std::time::Instant::now();
        let q = coupling_map(&set, &base, (Axis::X, 8e-6), (Axis::Z, 200e-6), 15, 32);
        let ms32 = t.elapsed().as_secs_f64() * 1e3;
        let r = coupling_map(&set, &base, (Axis::X, 8e-6), (Axis::Z, 200e-6), 15, 256);
        let err = q
            .iter()
            .zip(&r)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        eprintln!(
            "15×15 map, 32 angular points: {ms32:.0} ms, max difference to 256 points {err:.1e}"
        );
        assert!(err < 1e-9);
        assert!(ms < 20_000.0);
    }
}
