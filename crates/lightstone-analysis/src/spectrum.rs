//! Spectrum analyzers (`docs/model/optical-spectrum-analyzer.md`, `docs/model/electrical-spectrum-analyzer.md`).
//!
//! `eq:osa-model-spectrum` — Optical spectrum analyzer: the *model spectrum* of an optical
//! wire. Every source contribution is a Gaussian line with its centre wavelength λ_c, RMS width
//! σ_λ and its average power P at this point; the analyzer shows the power within a resolution
//! bandwidth (RBW) around each wavelength,
//! P_RBW(λ) = Σ_c P_c·[Φ((λ + RBW/2 − λ_c)/σ_c) − Φ((λ − RBW/2 − λ_c)/σ_c)].
//! No VCSEL mode structure and no modulation sidebands (±R_s/2 ≈ ±0.07 nm at 53 GBd, small
//! against σ_λ = 0.4 nm).
//!
//! `eq:esa-psd` — Electrical spectrum analyzer: one-sided power spectral densities of an
//! electrical wire. Signal: the periodogram of the noiseless (periodic) waveform,
//! S_x(f_k) = 2|X_k|²/(N²·Δf) (k > 0). Noise: from the noise terms, time-averaged,
//! S_n(f) = Σ g²·S̄·|H(f)|² (an explicit realization enters through its periodogram). Both are
//! averaged over display bins of width RBW = f_stop/points. ∫S_n df = mean σ²(t) and
//! ∫S_x df = variance of the noiseless waveform (Parseval).

use crate::stats::q_func;
use lightstone_core::component::*;
use lightstone_core::dsp::freq;
use lightstone_core::signal::{Quantity, Realization, Strength};
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

fn dbm(p: f64) -> f64 {
    10.0 * (p.max(1e-30) / 1e-3).log10()
}

fn data(kind: &str, v: serde_json::Value) -> Output {
    Output {
        report: Some(Report::Data {
            kind: kind.into(),
            value: Arc::new(v),
        }),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------------------------
// Optical spectrum analyzer
// ---------------------------------------------------------------------------------------------

/// Parameters of `optical_spectrum_analyzer`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OsaParams {
    /// Start and stop wavelength \[m\].
    pub start: f64,
    pub stop: f64,
    /// Number of trace points.
    pub points: usize,
    /// Resolution bandwidth \[m\].
    pub rbw: f64,
}

impl Default for OsaParams {
    fn default() -> Self {
        Self {
            start: 820e-9,
            stop: 970e-9,
            points: 751,
            rbw: 0.1e-9,
        }
    }
}

pub(crate) struct Osa(pub OsaParams);

impl Osa {
    pub(crate) fn new(p: OsaParams) -> Result<Self, String> {
        if !(p.start > 0.0 && p.stop > p.start) {
            return Err("The span needs 0 < start < stop.".into());
        }
        if !(2..=20_000).contains(&p.points) {
            return Err("points must be 2 … 20000.".into());
        }
        if p.rbw.is_nan() || p.rbw <= 0.0 {
            return Err("The resolution bandwidth must be > 0.".into());
        }
        Ok(Self(p))
    }
}

/// Power of a Gaussian line (centre `c`, RMS `s`, power `p`) within `[a, b]`.
fn line_power(p: f64, c: f64, s: f64, a: f64, b: f64) -> f64 {
    if s <= 0.0 {
        return if (a..b).contains(&c) { p } else { 0.0 };
    }
    p * (q_func((a - c) / s) - q_func((b - c) / s))
}

impl Component for Osa {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::monitor("in", PortType::Optical)]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = &inputs[0].as_optical()?.forward;
        let p = &self.0;
        let lines: Vec<(String, f64, f64, f64)> = s
            .contributions
            .iter()
            .map(|c| {
                let pw =
                    c.source.power_spec[0].re / c.source.power_spec.len() as f64 * c.transmission();
                (
                    c.source.node.clone(),
                    c.source.wavelength,
                    c.source.spectral_width_rms,
                    pw,
                )
            })
            .collect();
        let step = (p.stop - p.start) / (p.points - 1) as f64;
        let wl: Vec<f64> = (0..p.points).map(|i| p.start + i as f64 * step).collect();
        let trace: Vec<f64> = wl
            .iter()
            .map(|&l| {
                let (a, b) = (l - 0.5 * p.rbw, l + 0.5 * p.rbw);
                dbm(lines.iter().map(|x| line_power(x.3, x.1, x.2, a, b)).sum())
            })
            .collect();
        let (pk_i, pk) =
            trace.iter().enumerate().fold(
                (0, f64::NEG_INFINITY),
                |m, (i, &v)| if v > m.1 { (i, v) } else { m },
            );
        let total: f64 = lines.iter().map(|x| x.3).sum();
        let sources: Vec<_> = lines
            .iter()
            .map(|(n, l, w, pw)| {
                serde_json::json!({ "source": n, "wavelength": l, "spectral_width_rms": w,
                                    "power": pw, "power_dbm": dbm(*pw) })
            })
            .collect();
        Ok(data(
            "optical_spectrum",
            serde_json::json!({
                "wavelength": wl, "power_dbm": trace, "rbw": p.rbw,
                "total_power": total, "total_power_dbm": dbm(total),
                "peak": { "wavelength": wl[pk_i], "power_dbm": pk },
                "sources": sources,
                "model": "Gaussian line per source (centre wavelength, RMS width, average power); \
                          no mode structure or modulation sidebands",
            }),
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// Electrical spectrum analyzer
// ---------------------------------------------------------------------------------------------

/// Parameters of `electrical_spectrum_analyzer`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EsaParams {
    /// Stop frequency relative to the symbol rate (start is 0).
    pub stop_rel: f64,
    /// Number of display bins; RBW = stop / points.
    pub points: usize,
    /// Number of input channels (1 … 4): `in` (CH1), `in2`, `in3`, `in4`. Channels 2 … 4 are
    /// also compared with CH1 (transfer function, `eq:esa-transfer`).
    pub channels: usize,
}

impl Default for EsaParams {
    fn default() -> Self {
        Self {
            stop_rel: 1.5,
            points: 400,
            channels: 1,
        }
    }
}

pub(crate) struct Esa(pub EsaParams);

impl Esa {
    pub(crate) fn new(p: EsaParams) -> Result<Self, String> {
        if p.stop_rel.is_nan() || p.stop_rel <= 0.0 {
            return Err("stop_rel must be > 0.".into());
        }
        if !(2..=20_000).contains(&p.points) {
            return Err("points must be 2 … 20000.".into());
        }
        if !(1..=MAX_CHANNELS).contains(&p.channels) {
            return Err(format!("channels must be 1 … {MAX_CHANNELS}."));
        }
        Ok(Self(p))
    }
}

/// Most input channels of the electrical spectrum analyzer.
pub const MAX_CHANNELS: usize = 4;

/// Input port of channel `i` (0-based): `in`, `in2`, `in3`, `in4`.
pub fn esa_port(i: usize) -> String {
    if i == 0 {
        "in".into()
    } else {
        format!("in{}", i + 1)
    }
}

/// Display bins below this power (relative to the strongest bin of CH1) carry no usable
/// transfer function (the NRZ-hold spectrum has nulls at multiples of the symbol rate).
const TRANSFER_FLOOR: f64 = 1e-9;

/// Half-width (display bins) of the phase difference for the group delay.
const GD_SPAN: usize = 3;

/// One-sided PSDs (signal, noise) per FFT bin k = 0 … n/2 \[unit²/Hz\] and the DC value.
pub fn electrical_psd(
    e: &lightstone_core::signal::ElectricalSignal,
    fs: f64,
) -> (Vec<f64>, Vec<f64>, f64) {
    let base = e.spectrum_unscaled();
    let n = base.len();
    let df = fs / n as f64;
    let nf = n as f64;
    let half = n / 2;
    let one_sided = |k: usize| if k == 0 || 2 * k == n { 1.0 } else { 2.0 };
    let sig: Vec<f64> = (0..=half)
        .map(|k| {
            if k == 0 {
                0.0
            } else {
                one_sided(k) * (e.gain * base[k]).norm_sqr() / (nf * nf * df)
            }
        })
        .collect();
    let mut noise = vec![0.0; half + 1];
    for t in &e.noise {
        let h2 = |k: usize| t.filter.as_ref().map_or(1.0, |h| h[k].norm_sqr());
        let s_mean = match &t.strength {
            Strength::Constant(s) => *s,
            Strength::Varying { spectrum, .. } => spectrum[0].re / nf,
        };
        if s_mean > 0.0 {
            for (k, v) in noise.iter_mut().enumerate() {
                // One-sided PSD; the Nyquist bin is counted once.
                let w = if 2 * k == n || k == 0 { 0.5 } else { 1.0 };
                *v += w * t.gain * t.gain * s_mean * h2(k);
            }
        } else if let Realization::Given(g) = &t.realization {
            for (k, v) in noise.iter_mut().enumerate() {
                *v += one_sided(k) * t.gain * t.gain * g[k].norm_sqr() * h2(k) / (nf * nf * df);
            }
        }
    }
    (sig, noise, e.gain * base[0].re / nf)
}

/// Display grid of the analyzer: bins `[a, b)` of FFT indices, their centre frequencies and
/// the RBW.
fn display_bins(
    stop_rel: f64,
    points: usize,
    baud: f64,
    n: usize,
    fs: f64,
) -> (Vec<(usize, usize)>, Vec<f64>, f64) {
    let df = fs / n as f64;
    let stop = (stop_rel * baud).min(0.5 * fs);
    let kmax = ((stop / df).floor() as usize).min(n / 2);
    let points = points.min(kmax.max(1));
    let rbw = kmax as f64 * df / points as f64;
    let bins: Vec<(usize, usize)> = (0..points)
        .map(|i| {
            (
                1 + i * kmax / points,
                (1 + (i + 1) * kmax / points).max(2 + i * kmax / points),
            )
        })
        .collect();
    let f = bins
        .iter()
        .map(|&(a, b)| 0.5 * (freq(a, n, fs) + freq(b - 1, n, fs)))
        .collect();
    (bins, f, rbw)
}

fn unit_of(q: Quantity) -> &'static str {
    match q {
        Quantity::Voltage => "V",
        Quantity::Current => "A",
        Quantity::Dimensionless => "1",
    }
}

/// Delay of `y` against `x` \[s\] from the peak of their circular cross-correlation (from the
/// spectra, DC removed), refined by a parabola through the peak. Wrapped to ± half a period.
fn cross_delay(
    x: &[Complex64],
    y: &[Complex64],
    sp: &lightstone_core::dsp::Spectral,
    fs: f64,
) -> f64 {
    let n = x.len();
    let mut c: Vec<Complex64> = x.iter().zip(y).map(|(a, b)| b * a.conj()).collect();
    c[0] = Complex64::new(0.0, 0.0);
    let r = sp.inverse_real(c);
    let (i, _) =
        r.iter().enumerate().fold(
            (0, f64::NEG_INFINITY),
            |m, (i, &v)| if v > m.1 { (i, v) } else { m },
        );
    let (a, b, cc) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
    let den = a - 2.0 * b + cc;
    let frac = if den.abs() > 0.0 {
        0.5 * (a - cc) / den
    } else {
        0.0
    };
    let mut k = i as f64 + frac;
    if k > 0.5 * n as f64 {
        k -= n as f64;
    }
    k / fs
}

/// Transfer function CH_k / CH1 on the display grid (`eq:esa-transfer`): the cross spectrum
/// over each display bin divided by CH1's power there, with the delay τ₀ removed first.
fn transfer(
    x: &[Complex64],
    y: &[Complex64],
    bins: &[(usize, usize)],
    f: &[f64],
    sp: &lightstone_core::dsp::Spectral,
    fs: f64,
) -> serde_json::Value {
    let n = x.len();
    let tau0 = cross_delay(x, y, sp, fs);
    let mut h = Vec::with_capacity(bins.len());
    let mut den = Vec::with_capacity(bins.len());
    for &(a, b) in bins {
        let (mut num, mut d) = (Complex64::new(0.0, 0.0), 0.0);
        for k in a..b.min(n / 2 + 1) {
            let rot =
                Complex64::from_polar(1.0, 2.0 * std::f64::consts::PI * freq(k, n, fs) * tau0);
            num += y[k] * x[k].conj() * rot;
            d += x[k].norm_sqr();
        }
        h.push(if d > 0.0 {
            num / d
        } else {
            Complex64::new(0.0, 0.0)
        });
        den.push(d);
    }
    let dmax = den.iter().cloned().fold(0.0, f64::max);
    let valid: Vec<bool> = den
        .iter()
        .map(|&d| d > TRANSFER_FLOOR * dmax && dmax > 0.0)
        .collect();
    // Gain, unwrapped phase (delay τ₀ removed) and group delay (τ₀ + the residual slope).
    let gain_db: Vec<Option<f64>> = h
        .iter()
        .zip(&valid)
        .map(|(z, &v)| v.then(|| 20.0 * z.norm().max(1e-300).log10()))
        .collect();
    let mut phase = vec![None; h.len()];
    let mut prev: Option<f64> = None;
    for (i, z) in h.iter().enumerate() {
        if !valid[i] {
            continue;
        }
        let mut p = z.arg();
        if let Some(q) = prev {
            p += (2.0 * std::f64::consts::PI) * ((q - p) / (2.0 * std::f64::consts::PI)).round();
        }
        phase[i] = Some(p);
        prev = Some(p);
    }
    let mut gd = vec![None; h.len()];
    for i in 0..h.len() {
        // Central difference over ±GD_SPAN display bins: less scatter from the line weights.
        let (lo, hi) = (i.saturating_sub(GD_SPAN), (i + GD_SPAN).min(h.len() - 1));
        if let (Some(p0), Some(p1)) = (phase[lo], phase[hi]) {
            if hi > lo {
                gd[i] = Some(tau0 - (p1 - p0) / (2.0 * std::f64::consts::PI * (f[hi] - f[lo])));
            }
        }
    }
    let lf = gain_db.iter().flatten().next().cloned();
    // −3 dB frequency: first crossing of (low-frequency gain − 3 dB), interpolated.
    let f3db = lf.and_then(|g0| {
        let target = g0 - 10.0 * 2f64.log10();
        let mut last: Option<(f64, f64)> = None;
        for (i, g) in gain_db.iter().enumerate() {
            let Some(g) = *g else { continue };
            if g < target {
                return Some(match last {
                    Some((f0, g0)) => f0 + (f[i] - f0) * (g0 - target) / (g0 - g),
                    None => f[i],
                });
            }
            last = Some((f[i], g));
        }
        None
    });
    serde_json::json!({
        "delay": tau0,
        "gain_db": gain_db,
        "phase_deg": phase.iter().map(|p| p.map(f64::to_degrees)).collect::<Vec<_>>(),
        "group_delay": gd,
        "gain_lf_db": lf,
        "f3db": f3db,
    })
}

impl Component for Esa {
    fn inputs(&self) -> Vec<PortSpec> {
        (0..self.0.channels)
            .map(|i| PortSpec::monitor(&esa_port(i), PortType::Electrical(None)))
            .collect()
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
        let df = fs / n as f64;
        let (bins, f, rbw) = display_bins(self.0.stop_rel, self.0.points, ctx.grid.baud, n, fs);
        let db = |x: f64| 10.0 * x.max(1e-300).log10();
        let mut chans = Vec::new();
        let mut spectra = Vec::new();
        for (i, s) in inputs.iter().enumerate() {
            let e = s.as_electrical()?;
            let (sig, noise, dc) = electrical_psd(e, fs);
            let avg = |v: &[f64], a: usize, b: usize| {
                v[a..b.min(v.len())].iter().sum::<f64>() / (b - a).max(1) as f64
            };
            let s_db: Vec<f64> = bins.iter().map(|&(a, b)| db(avg(&sig, a, b))).collect();
            let n_db: Vec<f64> = bins.iter().map(|&(a, b)| db(avg(&noise, a, b))).collect();
            let signal_var: f64 = sig.iter().sum::<f64>() * df;
            let noise_var: f64 = noise.iter().sum::<f64>() * df;
            let x = e.noiseless(&ctx.spectral);
            let (lo, hi) = x
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| {
                    (l.min(v), h.max(v))
                });
            let unit = unit_of(e.quantity);
            chans.push(serde_json::json!({
                "port": esa_port(i), "signal_db": s_db, "noise_db": n_db, "unit": unit, "dc": dc,
                "signal_rms": signal_var.sqrt(), "noise_rms": noise_var.sqrt(),
                "snr_db": 10.0 * (signal_var / noise_var.max(1e-300)).log10(),
                "min": lo, "max": hi, "density_unit": format!("{unit}²/Hz"),
            }));
            spectra.push(
                e.spectrum_unscaled()
                    .iter()
                    .map(|z| e.gain * z)
                    .collect::<Vec<_>>(),
            );
        }
        let transfers: Vec<serde_json::Value> = (1..spectra.len())
            .map(|k| {
                let mut t = transfer(&spectra[0], &spectra[k], &bins, &f, &ctx.spectral, fs);
                t["port"] = esa_port(k).into();
                t["unit"] = format!(
                    "{}/{}",
                    chans[k]["unit"].as_str().unwrap_or("1"),
                    chans[0]["unit"].as_str().unwrap_or("1")
                )
                .into();
                t
            })
            .collect();
        // CH1 also at the top level (the single-channel report, unchanged).
        let c1 = &chans[0];
        Ok(data(
            "electrical_spectrum",
            serde_json::json!({
                "frequency": f, "signal_db": c1["signal_db"], "noise_db": c1["noise_db"], "rbw": rbw,
                "unit": c1["unit"], "dc": c1["dc"],
                "signal_rms": c1["signal_rms"], "noise_rms": c1["noise_rms"],
                "snr_db": c1["snr_db"], "density_unit": c1["density_unit"],
                "channels": chans, "transfer": transfers, "baud": ctx.grid.baud,
            }),
        ))
    }
}
