//! Camera (beam profiler) at a fiber's output (`camera`, docs/model/camera.md; validation V30):
//! the near field of the fiber end face imaged onto a CMOS or InGaAs sensor.
//!
//! `eq:camera-near-field` — the field at the end face is a sum over the guided mode
//! orientations (cos lφ, sin lφ), E = Σ a_m e^{jφ_m} ψ_m(r, φ), with |a_m|² the mode's power at
//! the output and φ_m its phase. The phases are not known in practice (bends and temperature
//! shuffle them along a real fiber), so they are drawn at random (a seeded realization of the
//! fiber). A source of spectral width σ_ν is averaged over its spectrum: at offset Δν the mode
//! with group delay τ_m gets the phase 2πΔν τ_m, and the camera integrates
//! I = Σ_k w_k |Σ_m a_m e^{j(φ_m + 2πΔν_k τ_m)} ψ_m|² over Gaussian-weighted Δν_k. A narrow
//! laser (σ_ν τ_spread ≪ 1) shows full-contrast speckle; a broad source (VCSEL) averages it to
//! the incoherent Σ|a_m|²|ψ_m|². Without a polarizer the two polarizations, scrambled in a
//! multimode fiber, add as two independent patterns.
//!
//! `eq:camera-drift` — the speckle movie: frame f adds the phase
//! x_f·[2π δν (τ_m − τ_min) + ξ ε (β_m − β_min) L] with x_f = (1 − cos 2πf/F)/2, for a laser
//! sweep δν and a fiber strain ε (photoelastic factor ξ = 0.78), so the modes beat and the
//! pattern moves.
//!
//! `eq:camera-sensor` — electrons per pixel e = I·(p/M)²·t·η(λ)·λ/(hc) for pixel pitch p,
//! magnification M, exposure t and quantum efficiency η; shot and read noise; full well and
//! bit depth set the grey levels (saturating).

use crate::component::*;
use crate::components::{forward_of, optical};
use crate::rng::Rng;
use crate::signal::*;
use crate::units::db_to_lin;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::sync::Arc;

const H_PLANCK: f64 = 6.626_070_15e-34;
const C_LIGHT: f64 = 299_792_458.0;

/// Sensor type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sensor {
    /// Silicon CMOS: about 400–1050 nm.
    #[default]
    Cmos,
    /// InGaAs: about 950–1700 nm.
    Ingaas,
}

impl Sensor {
    /// Approximate quantum efficiency at `lam` \[m\] (typical curves, not a datasheet).
    pub fn qe(self, lam: f64) -> f64 {
        let n = lam * 1e9;
        let lerp = |pts: &[(f64, f64)]| -> f64 {
            if n <= pts[0].0 || n >= pts[pts.len() - 1].0 {
                return 0.0;
            }
            for w in pts.windows(2) {
                if n <= w[1].0 {
                    let u = (n - w[0].0) / (w[1].0 - w[0].0);
                    return w[0].1 + u * (w[1].1 - w[0].1);
                }
            }
            0.0
        };
        match self {
            Sensor::Cmos => lerp(&[
                (350.0, 0.0),
                (450.0, 0.55),
                (600.0, 0.65),
                (800.0, 0.35),
                (850.0, 0.28),
                (950.0, 0.1),
                (1050.0, 0.02),
                (1100.0, 0.0),
            ]),
            Sensor::Ingaas => lerp(&[
                (900.0, 0.0),
                (950.0, 0.6),
                (1100.0, 0.75),
                (1550.0, 0.8),
                (1650.0, 0.7),
                (1700.0, 0.3),
                (1750.0, 0.0),
            ]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraParams {
    pub sensor: Sensor,
    /// Pixels across (the image is square).
    pub pixels: usize,
    /// Pixel pitch \[m\].
    pub pixel_pitch: f64,
    /// Magnification of the imaging objective (end face to sensor).
    pub magnification: f64,
    /// Exposure time \[s\]; `None`: automatic (the brightest pixel at 80 % of the full well).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<f64>,
    /// Neutral-density filter in front of the camera \[dB\].
    pub nd_db: f64,
    pub full_well: f64,
    /// Read noise \[electrons RMS\].
    pub read_noise: f64,
    pub bit_depth: u32,
    /// A polarizer in front of the camera (one polarization's speckle, half the power).
    pub polarizer: bool,
    /// Realization of the fiber's mode phases (and of the sensor noise).
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
    /// Speckle movie (`eq:camera-drift`): number of frames (1: a still image).
    pub frames: usize,
    /// Laser frequency change over the movie \[Hz\] (there and back, so the movie loops).
    pub sweep_hz: f64,
    /// Fiber strain over the movie (stretching or touching it; 1e-6 = 1 µε), there and back.
    pub strain: f64,
    /// Playback rate of the movie \[frames/s\] (display only).
    pub fps: f64,
}

impl Default for CameraParams {
    fn default() -> Self {
        Self {
            sensor: Sensor::Cmos,
            pixels: 128,
            pixel_pitch: 5.0e-6,
            magnification: 8.0,
            exposure: None,
            nd_db: 0.0,
            full_well: 10_000.0,
            read_noise: 5.0,
            bit_depth: 12,
            polarizer: false,
            seed: 1,
            frames: 1,
            sweep_hz: 0.0,
            strain: 0.0,
            fps: 8.0,
        }
    }
}

impl CameraParams {
    pub fn check(&self) -> Result<(), String> {
        if !(16..=512).contains(&self.pixels) {
            return Err("Pixels 16 … 512.".into());
        }
        let pos = |v: f64| v.is_finite() && v > 0.0;
        if !pos(self.pixel_pitch) || !pos(self.magnification) || !pos(self.full_well) {
            return Err("Pixel pitch, magnification and full well must be > 0.".into());
        }
        if self.exposure.is_some_and(|t| !pos(t))
            || self.nd_db.is_nan()
            || self.nd_db < 0.0
            || self.read_noise < 0.0
        {
            return Err("Exposure > 0, ND ≥ 0 dB, read noise ≥ 0.".into());
        }
        if !(8..=16).contains(&self.bit_depth) {
            return Err("Bit depth 8 … 16.".into());
        }
        if !(1..=48).contains(&self.frames) {
            return Err("Movie frames 1 … 48.".into());
        }
        if !self.sweep_hz.is_finite() || !self.strain.is_finite() || self.strain.abs() > 0.01 {
            return Err("Frequency sweep finite, strain within ±1 %.".into());
        }
        if !pos(self.fps) {
            return Err("Movie frame rate must be > 0.".into());
        }
        Ok(())
    }
    /// The drift of each movie frame: a cosine ramp from 0 to the full sweep and strain at the
    /// middle frame and back, so the movie loops without a jump.
    pub fn drift(&self) -> Vec<Drift> {
        let f = self.frames.max(1);
        (0..f)
            .map(|i| {
                let x = 0.5 * (1.0 - (2.0 * PI * i as f64 / f as f64).cos());
                Drift {
                    dnu: x * self.sweep_hz,
                    strain: x * self.strain,
                }
            })
            .collect()
    }
    /// Half-width of the imaged area at the end face \[m\].
    pub fn half_field(&self) -> f64 {
        0.5 * self.pixels as f64 * self.pixel_pitch / self.magnification
    }
}

/// One mode orientation at the output: amplitude √P \[√W\], group delay \[s\], the optical
/// length β·L of its path \[rad\], and its field.
struct Orientation<'a> {
    amp: f64,
    delay: f64,
    beta_l: f64,
    l: u32,
    sin: bool,
    field: &'a [f64],
}

/// Photoelastic factor of silica: stretching a fiber by the strain ε changes the optical length
/// β·L by (1 − p_e)·ε·β·L with p_e ≈ 0.22.
pub const PHOTOELASTIC: f64 = 0.78;

/// A change of the mode phases for one frame of the speckle movie (`eq:camera-drift`): the laser
/// frequency shifted by `dnu` \[Hz\] and the fiber stretched by `strain` (relative).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drift {
    pub dnu: f64,
    pub strain: f64,
}

/// The camera's near field: intensity with speckle (one image per drift frame), the smooth
/// (incoherent) intensity with the same power, the number of spectral samples and the largest
/// modal delay spread.
pub struct NearField {
    pub frames: Vec<Vec<f64>>,
    pub smooth: Vec<f64>,
    pub spectral_samples: usize,
    pub delay_spread: f64,
}

/// Near-field intensity \[W/m²\] on an n × n grid of half-width `half` (row 0 = top, +y up), one
/// image per entry of `drift` (the first is usually no drift).
pub fn near_field(
    c_all: &OpticalSignal,
    n: usize,
    half: f64,
    polarizer: bool,
    seed: u64,
    drift: &[Drift],
) -> Result<NearField, String> {
    let nf = drift.len().max(1);
    let still = [Drift::default()];
    let drift = if drift.is_empty() { &still[..] } else { drift };
    let mut frames = vec![vec![0.0; n * n]; nf];
    let mut smooth = vec![0.0; n * n];
    let mut k_used = 1;
    let mut spread_used = 0.0;
    let coord = |i: usize| -half + (i as f64 + 0.5) * 2.0 * half / n as f64;
    let mut rng = Rng::new(seed ^ 0x4341_4D45_5241_5048);
    let mut any = false;
    for c in &c_all.contributions {
        if c.source.pump.is_some() {
            continue;
        }
        let Propagation::Guided {
            basis,
            mode_bins,
            reference_delay,
            ..
        } = &c.prop
        else {
            return Err("The camera images a fiber's end face: put a fiber before it.".into());
        };
        any = true;
        let p_src = c.source.tx.power.iter().sum::<f64>() / c.source.tx.power.len().max(1) as f64;
        let dr = basis.dr;
        // Fiber length from the reference delay (Σ τ_ref·L over the spans; exact for one fiber
        // type), for the optical lengths β·L = 2π n_eff L/λ of the strain term.
        let tref = basis.modes.first().map_or(0.0, |m| m.group_delay);
        let length = if tref > 0.0 {
            reference_delay / tref
        } else {
            0.0
        };
        let k0 = 2.0 * PI / c.source.wavelength;
        // Mode orientations with their power.
        let mut ors = Vec::new();
        for b in mode_bins {
            let pb = c.bin_power(b) * p_src;
            if pb <= 0.0 {
                continue;
            }
            for mm in &b.members {
                let Some(md) = basis.modes.iter().find(|x| x.l == mm.l && x.m == mm.m) else {
                    continue;
                };
                let pm = pb * mm.frac;
                if pm < 1e-18 {
                    continue;
                }
                let k = if md.l == 0 { 1 } else { 2 };
                for o in 0..k {
                    ors.push(Orientation {
                        amp: (pm / k as f64).sqrt(),
                        delay: b.delay,
                        beta_l: k0 * md.n_eff * length,
                        l: md.l,
                        sin: o == 1,
                        field: &md.field,
                    });
                }
            }
        }
        if ors.is_empty() {
            continue;
        }
        // Field of every orientation at every pixel (linear interpolation on the radial grid).
        let radial = |f: &[f64], r: f64| -> f64 {
            let x = r / dr - 0.5;
            if x <= 0.0 {
                return f[0];
            }
            let i = x.floor() as usize;
            if i + 1 >= f.len() {
                return 0.0;
            }
            let u = x - i as f64;
            f[i] * (1.0 - u) + f[i + 1] * u
        };
        let m = ors.len();
        let mut psi = vec![0f32; n * n * m];
        for iy in 0..n {
            let y = -coord(iy);
            for ix in 0..n {
                let x = coord(ix);
                let r = (x * x + y * y).sqrt();
                let ph = y.atan2(x);
                let base = (iy * n + ix) * m;
                for (j, o) in ors.iter().enumerate() {
                    let ang = if o.l == 0 {
                        1.0
                    } else if o.sin {
                        (o.l as f64 * ph).sin()
                    } else {
                        (o.l as f64 * ph).cos()
                    };
                    psi[base + j] = (radial(o.field, r) * ang) as f32;
                }
            }
        }
        // Spectral samples: enough to average the speckle over σ_ν·τ_spread, at most 48; beyond
        // that the rest of the averaging is applied as a blend toward the incoherent image.
        let (dmin, dmax) = ors
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), o| {
                (a.min(o.delay), b.max(o.delay))
            });
        let bmin = ors.iter().map(|o| o.beta_l).fold(f64::INFINITY, f64::min);
        let spread = (dmax - dmin).max(0.0);
        let sig = c.source.sigma_nu();
        let need = (8.0 * sig * spread).ceil() as usize + 1;
        let k = need.clamp(1, 48);
        k_used = k_used.max(k);
        spread_used = f64::max(spread_used, spread);
        let pols = if polarizer { 1 } else { 2 };
        let pol_w = 0.5; // half the power in each polarization
        let sample = |s: usize| -> (f64, f64) {
            // Gaussian spectrum sampled at ±3σ (one sample: the centre).
            if k == 1 {
                (0.0, 1.0)
            } else {
                let u = -3.0 + 6.0 * s as f64 / (k - 1) as f64;
                (u * sig, (-0.5 * u * u).exp())
            }
        };
        let wsum: f64 = (0..k).map(|s| sample(s).1).sum();
        let blend = if need > k {
            (k as f64 / need as f64).sqrt()
        } else {
            1.0
        };
        let pol_scale = if polarizer { 1.0 } else { 2.0 }; // two polarizations, ½ each
                                                           // The incoherent image (the same for every frame).
        let mut inc = vec![0.0; n * n];
        for (px, v) in inc.iter_mut().enumerate() {
            let base = px * m;
            let mut s = 0.0;
            for (j, o) in ors.iter().enumerate() {
                s += o.amp * o.amp * (psi[base + j] as f64).powi(2);
            }
            *v = s * 0.5 * pol_scale; // the same power per polarization as the coherent image
            smooth[px] += *v;
        }
        let phases: Vec<Vec<f64>> = (0..pols)
            .map(|_| (0..m).map(|_| 2.0 * PI * rng.uniform()).collect())
            .collect();
        for (img, d) in frames.iter_mut().zip(drift) {
            let mut coh = vec![0.0; n * n];
            for ph0 in &phases {
                for s in 0..k {
                    let (dnu, w) = sample(s);
                    let coef: Vec<(f32, f32)> = ors
                        .iter()
                        .zip(ph0)
                        .map(|(o, &p0)| {
                            let p = p0
                                + 2.0 * PI * (dnu + d.dnu) * (o.delay - dmin)
                                + PHOTOELASTIC * d.strain * (o.beta_l - bmin);
                            ((o.amp * p.cos()) as f32, (o.amp * p.sin()) as f32)
                        })
                        .collect();
                    for (px, cv) in coh.iter_mut().enumerate() {
                        let base = px * m;
                        let (mut re, mut im) = (0f32, 0f32);
                        for j in 0..m {
                            let f = psi[base + j];
                            re += coef[j].0 * f;
                            im += coef[j].1 * f;
                        }
                        *cv += w * pol_w * (re * re + im * im) as f64;
                    }
                }
            }
            for px in 0..n * n {
                let cv = coh[px] / wsum;
                img[px] += inc[px] + blend * (cv - inc[px]);
            }
        }
    }
    if !any {
        return Err("No light at the camera.".into());
    }
    Ok(NearField {
        frames,
        smooth,
        spectral_samples: k_used,
        delay_spread: spread_used,
    })
}

/// Pearson correlation of two images (1: the same speckle pattern, 0: independent).
pub fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()).max(1) as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    if saa <= 0.0 || sbb <= 0.0 {
        return 1.0;
    }
    sab / (saa * sbb).sqrt()
}

/// Camera (`camera`, `eq:camera-near-field`, `eq:camera-sensor`).
pub struct Camera(pub CameraParams);

impl Component for Camera {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::monitor("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let s = forward_of(&inputs[0])?;
        let n = p.pixels;
        let half = p.half_field();
        let drift = p.drift();
        let nf = near_field(s, n, half, p.polarizer, p.seed, &drift)?;
        let smooth = nf.smooth;
        let mut movie = nf.frames;
        let img = movie.remove(0);
        // Pattern change: frame 0 against the frame of the largest drift (the movie's middle).
        let mid = movie.len().div_ceil(2);
        let frame_corr = if movie.is_empty() {
            1.0
        } else {
            correlation(&img, &movie[mid - 1])
        };
        let (k, spread) = (nf.spectral_samples, nf.delay_spread);
        // The ND filter attenuates the light on the sensor; the readouts below are of the end
        // face (before the filter), so the power equals a power meter's.
        let t_nd = db_to_lin(-p.nd_db);
        // Wavelength and quantum efficiency (power-weighted over the sources).
        let mut lam_w = 0.0;
        let mut pw = 0.0;
        for c in &s.contributions {
            let p0 = c.source.tx.power.iter().sum::<f64>() / c.source.tx.power.len().max(1) as f64;
            let w = match &c.prop {
                Propagation::Guided { mode_bins, .. } => {
                    mode_bins.iter().map(|b| c.bin_power(b)).sum::<f64>() * p0
                }
                _ => 0.0,
            };
            lam_w += w * c.source.wavelength;
            pw += w;
        }
        let lam = if pw > 0.0 { lam_w / pw } else { 1e-6 };
        let qe = p.sensor.qe(lam);
        let a_pix = (p.pixel_pitch / p.magnification).powi(2);
        let photon = H_PLANCK * C_LIGHT / lam;
        // Exposure for the brightest pixel of the whole movie (the camera does not re-expose).
        let peak_i = std::iter::once(&img)
            .chain(&movie)
            .flat_map(|f| f.iter().cloned())
            .fold(0.0, f64::max);
        let e_per_s = |i: f64| i * t_nd * a_pix * qe / photon; // electrons per second per pixel
        let mut warnings = Vec::new();
        let exposure = match p.exposure {
            Some(t) => t,
            None => {
                let rate = e_per_s(peak_i);
                let t = if rate > 0.0 {
                    0.8 * p.full_well / rate
                } else {
                    1.0
                };
                let t = t.clamp(10e-6, 1.0);
                if rate > 0.0 && rate * 10e-6 > p.full_well {
                    warnings.push(
                        "Saturated even at the shortest exposure (10 µs): add an ND filter."
                            .to_string(),
                    );
                }
                t
            }
        };
        if qe < 0.01 {
            warnings.push(format!(
                "The {} sensor does not detect {:.0} nm (quantum efficiency {:.0} %): use {}.",
                if p.sensor == Sensor::Cmos {
                    "silicon CMOS"
                } else {
                    "InGaAs"
                },
                lam * 1e9,
                100.0 * qe,
                if lam > 1.05e-6 {
                    "an InGaAs camera"
                } else {
                    "a CMOS camera"
                }
            ));
        }
        let max_dn = ((1u64 << p.bit_depth) - 1) as f64;
        let mut rng = Rng::new(p.seed ^ 0x5345_4E53_4F52_4E53);
        let mut saturated = 0usize;
        let mut sensor = |frame: &[f64], count: bool| -> Vec<u16> {
            frame
                .iter()
                .map(|&i| {
                    let e = e_per_s(i) * exposure;
                    let noisy = e + e.max(0.0).sqrt() * rng.normal() + p.read_noise * rng.normal();
                    if count && noisy >= p.full_well {
                        saturated += 1;
                    }
                    (noisy.clamp(0.0, p.full_well) / p.full_well * max_dn).round() as u16
                })
                .collect()
        };
        let dn = sensor(&img, true);
        let movie_dn: Vec<Vec<u16>> = movie.iter().map(|f| sensor(f, false)).collect();
        // Readouts from the noise-free intensity: power, centroid, D4σ, encircled flux, contrast.
        let px = 2.0 * half / n as f64;
        let coord = |i: usize| -half + (i as f64 + 0.5) * px;
        let total: f64 = img.iter().sum::<f64>() * px * px;
        let (mut sx, mut sy) = (0.0, 0.0);
        for iy in 0..n {
            for ix in 0..n {
                let v = img[iy * n + ix];
                sx += v * coord(ix);
                sy += v * -coord(iy);
            }
        }
        let sum: f64 = img.iter().sum::<f64>().max(1e-300);
        let (cx, cy) = (sx / sum, sy / sum);
        let (mut vx, mut vy) = (0.0, 0.0);
        for iy in 0..n {
            for ix in 0..n {
                let v = img[iy * n + ix];
                vx += v * (coord(ix) - cx).powi(2);
                vy += v * (-coord(iy) - cy).powi(2);
            }
        }
        let (d4x, d4y) = (4.0 * (vx / sum).sqrt(), 4.0 * (vy / sum).sqrt());
        // Encircled flux about the centroid at 32 radii up to the half-field.
        let radii: Vec<f64> = (1..=32).map(|i| half * i as f64 / 32.0).collect();
        let mut ef = vec![0.0; radii.len()];
        for iy in 0..n {
            for ix in 0..n {
                let r = ((coord(ix) - cx).powi(2) + (-coord(iy) - cy).powi(2)).sqrt();
                for (e, &rr) in ef.iter_mut().zip(&radii) {
                    if r <= rr {
                        *e += img[iy * n + ix];
                    }
                }
            }
        }
        for e in ef.iter_mut() {
            *e /= sum;
        }
        // Speckle contrast: σ/μ of I/I_smooth over the bright area (I_smooth above 20 % of
        // its peak), so the spot's own shape does not count (1: fully developed speckle).
        let peak_s = smooth.iter().cloned().fold(0.0, f64::max);
        let ratio: Vec<f64> = img
            .iter()
            .zip(&smooth)
            .filter(|(_, &s0)| s0 > 0.2 * peak_s)
            .map(|(&i, &s0)| i / s0)
            .collect();
        let mu = ratio.iter().sum::<f64>() / ratio.len().max(1) as f64;
        let var = ratio.iter().map(|v| (v - mu).powi(2)).sum::<f64>() / ratio.len().max(1) as f64;
        let contrast = if mu > 0.0 { var.sqrt() / mu } else { 0.0 };
        let value = serde_json::json!({
            "image": dn,
            "pixels": n,
            "half_field": half,
            "max_dn": max_dn,
            "exposure": exposure,
            "auto_exposure": p.exposure.is_none(),
            "saturated_pixels": saturated,
            "power": total,
            "wavelength": lam,
            "quantum_efficiency": qe,
            "centroid": [cx, cy],
            "d4sigma": [d4x, d4y],
            "ef_radius": radii,
            "encircled_flux": ef,
            "speckle_contrast": contrast,
            "movie": movie_dn,
            "movie_fps": p.fps,
            "frame_correlation": frame_corr,
            "spectral_samples": k,
            "modal_delay_spread": spread,
            "sensor": p.sensor,
        });
        Ok(Output {
            report: Some(Report::Data {
                kind: "camera".into(),
                value: Arc::new(value),
            }),
            warnings,
            ..Default::default()
        })
    }
}
