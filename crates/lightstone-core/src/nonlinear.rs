//! Kerr nonlinearity of single-mode fiber (docs/model/fiber-nonlinearity.md; validation V31).
//!
//! `eq:nlse` — the complex envelope A(z, t) of one channel obeys the nonlinear Schrödinger
//! equation (engineering convention, carrier e^{jωt}, Fourier transform with e^{−j2πft}):
//!
//! ∂A/∂z = −(α/2) A + (linear dispersion) − j γ_eff |A|² A,
//!
//! where the dispersion acts in the frequency domain as exp(jπλ²f²·D·z/c) (the same phase as
//! the linear model, `eq:smf-dispersion`), α is the power attenuation and γ_eff = (8/9)·γ the
//! Kerr coefficient averaged over the random birefringence of a real fiber (Manakov). The
//! nonlinear coefficient is γ = 2π n₂ / (λ A_eff) with the mode's effective area
//! A_eff = (∫|ψ|² dA)² / ∫|ψ|⁴ dA from the mode solver.
//!
//! `eq:ssfm` — symmetric split-step Fourier method: D(h/2) · N(h) · D(h/2) per step, with the
//! nonlinear step exact for the attenuating fiber, A ← A e^{−αh/2} e^{−jγ_eff |A|² L_eff(h)},
//! L_eff(h) = (1 − e^{−αh})/α. The step keeps the nonlinear phase per step below `phi_step`, for
//! the mean power or a quarter of the peak power, whichever is larger; without dispersion the
//! method is exact.

use crate::dsp::{freq, Spectral};
use crate::modes::ModeSet;
use num_complex::Complex64 as C;
use std::f64::consts::PI;

pub const C0: f64 = 299_792_458.0;

/// Nonlinear refractive index of silica \[m²/W\] (Kerr, including the electrostrictive part at
/// the time scales of telecom signals; typical value).
pub const N2_SILICA: f64 = 2.6e-20;

/// Manakov factor: the Kerr effect averaged over a randomly varying polarization.
pub const MANAKOV: f64 = 8.0 / 9.0;

/// Effective area of the fundamental mode \[m²\]: (∫|ψ|² dA)² / ∫|ψ|⁴ dA.
pub fn effective_area(set: &ModeSet) -> f64 {
    let Some(m) = set.modes.first() else {
        return f64::NAN;
    };
    let (mut a2, mut a4) = (0.0, 0.0);
    for (i, &psi) in m.field.iter().enumerate() {
        let r = set.r.get(i).copied().unwrap_or((i as f64 + 0.5) * set.dr);
        let p = psi * psi;
        a2 += p * r * set.dr;
        a4 += p * p * r * set.dr;
    }
    // The azimuthal integral (2π) appears squared above and once below.
    2.0 * PI * a2 * a2 / a4
}

/// Nonlinear coefficient γ = 2π n₂ / (λ A_eff) \[1/(W·m)\].
pub fn gamma(n2: f64, wavelength: f64, a_eff: f64) -> f64 {
    2.0 * PI * n2 / (wavelength * a_eff)
}

/// One span for the split-step method.
#[derive(Clone, Copy, Debug)]
pub struct KerrSpan {
    /// Length \[m\].
    pub length: f64,
    /// Power attenuation \[1/m\].
    pub alpha: f64,
    /// Accumulated dispersion D·L of the span \[s/m\] (D·L in the units of `ModeBin::slope`).
    pub dispersion_length: f64,
    /// Center wavelength \[m\].
    pub wavelength: f64,
    /// Effective nonlinear coefficient γ_eff \[1/(W·m)\] (Manakov factor included).
    pub gamma_eff: f64,
}

/// Result of a split-step run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SsfmStats {
    pub steps: usize,
    /// Largest accumulated nonlinear phase γ_eff·∫P_peak dz \[rad\] (peak power along z).
    pub phi_nl_peak: f64,
    /// Nonlinear phase of the mean power, γ_eff·P̄·L_eff \[rad\].
    pub phi_nl_mean: f64,
    /// Fraction of the output power in the outer 10 % of the simulated bandwidth (aliasing).
    pub edge_fraction: f64,
}

/// Effective length (1 − e^{−αL})/α \[m\] (L for α = 0).
pub fn effective_length(alpha: f64, length: f64) -> f64 {
    if alpha * length < 1e-12 {
        length
    } else {
        (1.0 - (-alpha * length).exp()) / alpha
    }
}

/// Propagate the envelope `e` \[√W\] (sample rate `fs`) through `span` (`eq:ssfm`), in place.
/// `phi_step` bounds the nonlinear phase per step \[rad\]; at most `max_steps` steps.
pub fn ssfm(
    e: &mut [C],
    fs: f64,
    sp: &Spectral,
    span: &KerrSpan,
    phi_step: f64,
    max_steps: usize,
) -> SsfmStats {
    let n = e.len();
    let d_per_m = if span.length > 0.0 {
        span.dispersion_length / span.length
    } else {
        0.0
    };
    let k: Vec<f64> = (0..n)
        .map(|i| {
            let f = freq(i, n, fs);
            PI * span.wavelength * span.wavelength * f * f * d_per_m / C0
        })
        .collect();
    ssfm_core(
        e,
        &mut [],
        fs,
        sp,
        &k,
        span.length,
        span.alpha,
        span.gamma_eff,
        phi_step,
        f64::INFINITY,
        max_steps,
    )
}

/// The split-step with a given linear phase per metre `k[i]` \[rad/m\] at FFT bin i.
/// `h_max` \[m\] bounds the step (WDM: walk-off and phase mismatch, `eq:ssfm-wdm`; ∞ for one
/// channel).
#[allow(clippy::too_many_arguments)]
fn ssfm_core(
    e: &mut [C],
    ey: &mut [C],
    fs: f64,
    sp: &Spectral,
    k: &[f64],
    length: f64,
    alpha: f64,
    gamma_eff: f64,
    phi_step: f64,
    h_max: f64,
    max_steps: usize,
) -> SsfmStats {
    let n = e.len();
    let mut stats = SsfmStats::default();
    // Power of the field at each sample, both polarizations (`ey` empty: one polarization).
    let pw =
        |e: &[C], ey: &[C], i: usize| e[i].norm_sqr() + ey.get(i).map_or(0.0, |z| z.norm_sqr());
    let mean0 = (0..n).map(|i| pw(e, ey, i)).sum::<f64>() / n.max(1) as f64;
    stats.phi_nl_mean = gamma_eff * mean0 * effective_length(alpha, length);
    if length <= 0.0 {
        return stats;
    }
    let linear = k.iter().any(|x| *x != 0.0);
    let half_disp = |x: &mut [C], h: f64| {
        if !linear {
            return;
        }
        sp.forward_complex(x);
        for (z, kk) in x.iter_mut().zip(k) {
            *z *= C::from_polar(1.0, kk * 0.5 * h);
        }
        sp.inverse_complex(x);
    };
    let mut z = 0.0;
    let min_h = length / max_steps.max(1) as f64;
    while z < length * (1.0 - 1e-12) {
        let p_peak = (0..n).map(|i| pw(e, ey, i)).fold(0.0, f64::max);
        let p_mean = (0..n).map(|i| pw(e, ey, i)).sum::<f64>() / n.max(1) as f64;
        // Step rule: `phi_step` of nonlinear phase per step, of the mean power or a quarter of
        // the peak, whichever is larger (32 GBd 16-QAM, 80 km, +8 … +16 dBm: within 0.006 dB
        // of SNR of a 10× finer step; sparse pulses are limited by the peak, docs V31).
        let rate = gamma_eff * p_mean.max(0.25 * p_peak); // nonlinear phase per metre
        let mut h = if rate > 0.0 { phi_step / rate } else { length };
        h = h.min(h_max);
        h = h.max(min_h).min(length - z);
        half_disp(e, h);
        if !ey.is_empty() {
            half_disp(ey, h);
        }
        // Nonlinear step with the attenuation, exact for constant |A| shape over the step;
        // Manakov: one phase from the power of both polarizations.
        let leff = effective_length(alpha, h);
        let a = (-0.5 * alpha * h).exp();
        for i in 0..n {
            let r = C::from_polar(a, -gamma_eff * pw(e, ey, i) * leff);
            e[i] *= r;
            if let Some(z) = ey.get_mut(i) {
                *z *= r;
            }
        }
        stats.phi_nl_peak += gamma_eff * p_peak * leff;
        half_disp(e, h);
        if !ey.is_empty() {
            half_disp(ey, h);
        }
        z += h;
        stats.steps += 1;
    }
    // Aliasing check: power near the edges of the simulated band.
    let (mut tot, mut edge) = (0.0, 0.0);
    for v in [&*e, &*ey] {
        if v.is_empty() {
            continue;
        }
        let mut spec = v.to_vec();
        sp.forward_complex(&mut spec);
        for (i, x) in spec.iter().enumerate() {
            tot += x.norm_sqr();
            if freq(i, n, fs).abs() > 0.4 * fs {
                edge += x.norm_sqr();
            }
        }
    }
    stats.edge_fraction = if tot > 0.0 { edge / tot } else { 0.0 };
    stats
}

/// Walk-off between the outermost channels allowed per step \[symbols\] (`eq:ssfm-wdm`):
/// three 32 GBd QPSK channels at 50 and 150 GHz over 80 km, +6 dBm each: the centre's SNR is
/// within 0.005 dB of the result with 0.05 symbols (0.5 symbols: 0.9 dB off).
const WALKOFF: f64 = 0.25;

/// One signal entering a nonlinear span together with others (`eq:ssfm-wdm`).
#[derive(Clone, Debug)]
pub struct ChannelIn {
    /// Envelope at the span input \[√W\], on the common grid (n samples at `fs`).
    pub field: Vec<C>,
    /// Carrier frequency relative to the reference channel \[Hz\].
    pub offset: f64,
    /// Arrival time relative to the reference channel \[s\] (walk-off of earlier spans).
    pub delay: f64,
    /// Chromatic dispersion of this channel as quadratic phase per metre and Hz², πλ²D/c
    /// \[rad/(m·Hz²)\] (the linear model's, `eq:smf-dispersion`).
    pub q: f64,
    /// Polarization at the span input (unit Jones vector). Signals at the same frequency
    /// (the X and Y of a dual-polarization transmitter) are separated by it after the span.
    pub jones: [C; 2],
}

/// Result of a joint (WDM) split-step.
#[derive(Clone, Debug)]
pub struct WdmOut {
    /// Per channel: the output referred back to the span input (the span's linear dispersion,
    /// walk-off and loss undone), so that the linear model's propagation reproduces the
    /// output. Equal to the input without the Kerr effect.
    pub fields: Vec<Vec<C>>,
    pub stats: SsfmStats,
    /// Oversampling of the joint grid (its sample rate is `factor`·fs).
    pub factor: usize,
    /// Power outside every channel's grid (FWM products beyond the outer channels), relative
    /// to the total.
    pub lost_fraction: f64,
    /// The joint output spectrum (FFT bins of the oversampled grid, before referring back),
    /// for tests and the report.
    pub joint_spectrum: Vec<C>,
}

/// Largest joint grid \[samples\]; wider channel plans fall back to per-channel SPM.
pub const MAX_JOINT: usize = 1 << 21;

/// Several signals through one nonlinear span together (`eq:ssfm-wdm`): their envelopes are
/// placed at their carrier offsets (rounded to the grid's frequency step) and relative delays
/// on one oversampled grid, propagated by one split-step (SPM, XPM and FWM, with the walk-off
/// from the dispersion across the band), and assigned back by frequency, each bin to the
/// nearest channel within that channel's grid. The dispersion across the band is the
/// quadratic-plus-cubic phase whose local curvature matches each channel's dispersion (a
/// least-squares fit of πλ²D/c over the offsets; exact for one or two channels).
#[allow(clippy::too_many_arguments)]
pub fn ssfm_wdm(
    chs: &[ChannelIn],
    fs: f64,
    sp: &Spectral,
    t_sym: f64,
    length: f64,
    alpha: f64,
    gamma_eff: f64,
    phi_step: f64,
    max_steps: usize,
) -> Result<WdmOut, String> {
    let n = sp.len();
    let df = fs / n as f64;
    let bins: Vec<i64> = chs.iter().map(|c| (c.offset / df).round() as i64).collect();
    let (lo, hi) = (
        *bins.iter().min().unwrap_or(&0),
        *bins.iter().max().unwrap_or(&0),
    );
    let factor = if chs.len() <= 1 {
        1
    } else {
        // The channels' span plus two of the base grid's widths: room for the FWM products
        // beyond the outer channels, so they do not wrap onto the channels (one width is too
        // little: V31 X2, X3 fail).
        (((hi - lo) as f64 * df / fs + 2.0).ceil() as usize).next_power_of_two()
    };
    let big = n * factor;
    if big > MAX_JOINT {
        return Err(format!(
            "the channels span {:.0} GHz: a joint simulation needs {} samples (at most {})",
            (hi - lo) as f64 * df / 1e9,
            big,
            MAX_JOINT
        ));
    }
    let spj = if factor == 1 {
        sp.clone()
    } else {
        Spectral::new(big)
    };
    let fsj = fs * factor as f64;
    let wrap = |b: i64| -> usize { b.rem_euclid(big as i64) as usize };
    let signed = |i: usize, len: usize| -> i64 {
        if i <= len / 2 {
            i as i64
        } else {
            i as i64 - len as i64
        }
    };
    // Dispersion across the band: local curvature q(F) = a2 + 3·a3·F through the channels.
    let fcs: Vec<f64> = bins.iter().map(|b| *b as f64 * df).collect();
    let (a2, a3) = if chs.len() == 1 {
        (chs[0].q, 0.0)
    } else {
        let m = chs.len() as f64;
        let sx = fcs.iter().sum::<f64>();
        let sy = chs.iter().map(|c| c.q).sum::<f64>();
        let sxx: f64 = fcs.iter().map(|x| x * x).sum();
        let sxy: f64 = fcs.iter().zip(chs).map(|(x, c)| x * c.q).sum();
        let den = m * sxx - sx * sx;
        let slope = if den.abs() > 0.0 {
            (m * sxy - sx * sy) / den
        } else {
            0.0
        };
        ((sy - slope * sx) / m, slope / 3.0)
    };
    let k: Vec<f64> = (0..big)
        .map(|i| {
            let f = signed(i, big) as f64 * df;
            a2 * f * f + a3 * f * f * f
        })
        .collect();
    // Joint field (two polarizations): each channel's spectrum at its offset, delayed by its
    // arrival time, along its Jones vector.
    let mut joint = vec![C::new(0.0, 0.0); big];
    let mut joint_y = vec![C::new(0.0, 0.0); big];
    for (c, &b) in chs.iter().zip(&bins) {
        let mut x = c.field.clone();
        sp.forward_complex(&mut x);
        for (i, z) in x.iter().enumerate() {
            let s = signed(i, n);
            let f = (b + s) as f64 * df;
            let v = z * C::from_polar(factor as f64, -2.0 * PI * f * c.delay);
            joint[wrap(b + s)] += v * c.jones[0];
            joint_y[wrap(b + s)] += v * c.jones[1];
        }
    }
    spj.inverse_complex(&mut joint);
    spj.inverse_complex(&mut joint_y);
    // Step bound for several channels (`eq:ssfm-wdm`): the phase mismatch Δβ of four-wave
    // mixing between the outermost pair stays below 0.1 rad per step, or, where that would be
    // finer, the walk-off between them stays below `WALKOFF` symbols per step (`t_sym`; FWM
    // that far from phase matching is negligible).
    let kf = |f: f64| a2 * f * f + a3 * f * f * f;
    let (f1, f2) = (lo as f64 * df, hi as f64 * df);
    let h_max = if chs.len() > 1 && f2 > f1 && gamma_eff > 0.0 {
        let mismatch = (2.0 * kf(f1) - kf(f2) - kf(2.0 * f1 - f2))
            .abs()
            .max((2.0 * kf(f2) - kf(f1) - kf(2.0 * f2 - f1)).abs());
        // Group delay per metre: dK/dF / 2π.
        let tg = |f: f64| (2.0 * a2 * f + 3.0 * a3 * f * f) / (2.0 * PI);
        let walk = (tg(f2) - tg(f1)).abs();
        let h_phase = if mismatch > 0.0 {
            0.1 / mismatch
        } else {
            f64::INFINITY
        };
        let h_walk = if walk > 0.0 {
            WALKOFF * t_sym / walk
        } else {
            f64::INFINITY
        };
        h_phase.max(h_walk)
    } else {
        f64::INFINITY
    };
    let stats = ssfm_core(
        &mut joint,
        &mut joint_y,
        fsj,
        &spj,
        &k,
        length,
        alpha,
        gamma_eff,
        phi_step,
        h_max,
        max_steps,
    );
    spj.forward_complex(&mut joint);
    spj.forward_complex(&mut joint_y);
    let joint_spectrum = joint.clone();
    // Refer back to the input: undo the span's linear phase and loss.
    let back = (0.5 * alpha * length).exp();
    for ((z, zy), kk) in joint.iter_mut().zip(joint_y.iter_mut()).zip(&k) {
        let r = C::from_polar(back, -kk * length);
        *z *= r;
        *zy *= r;
    }
    // Assign each bin to the nearest channel frequency, within the channel's grid; channels at
    // the same frequency share the bin and are separated by their polarization (projection on
    // the Jones vector; light moved into another polarization by the nonlinearity is lost).
    let total: f64 = joint
        .iter()
        .zip(&joint_y)
        .map(|(a, b)| a.norm_sqr() + b.norm_sqr())
        .sum();
    let mut kept = 0.0;
    let mut fields = Vec::with_capacity(chs.len());
    for (ci, (c, &b)) in chs.iter().zip(&bins).enumerate() {
        let mut x = vec![C::new(0.0, 0.0); n];
        for (i, slot) in x.iter_mut().enumerate() {
            let s = signed(i, n);
            let g = b + s;
            let nearest = bins
                .iter()
                .min_by_key(|&&bb| ((g - bb).abs(), bb))
                .copied()
                .unwrap_or(b);
            if nearest != bins[ci] {
                continue;
            }
            let f = g as f64 * df;
            let z = joint[wrap(g)] * c.jones[0].conj() + joint_y[wrap(g)] * c.jones[1].conj();
            kept += z.norm_sqr();
            *slot = z * C::from_polar(1.0 / factor as f64, 2.0 * PI * f * c.delay);
        }
        sp.inverse_complex(&mut x);
        fields.push(x);
    }
    let lost_fraction = if total > 0.0 {
        (1.0 - kept / total).max(0.0)
    } else {
        0.0
    };
    Ok(WdmOut {
        fields,
        stats,
        factor,
        lost_fraction,
        joint_spectrum,
    })
}

/// Apply the linear dispersion D·L \[s/m\] to `e` (exp(jπλ²f²·DL/c)), in place.
pub fn disperse(e: &mut [C], fs: f64, sp: &Spectral, wavelength: f64, dl: f64) {
    if dl == 0.0 {
        return;
    }
    let n = e.len();
    sp.forward_complex(e);
    for (k, z) in e.iter_mut().enumerate() {
        let f = freq(k, n, fs);
        *z *= C::from_polar(1.0, PI * wavelength * wavelength * f * f * dl / C0);
    }
    sp.inverse_complex(e);
}

/// RMS width of the power spectrum of `e` \[Hz\].
pub fn rms_bandwidth(e: &[C], fs: f64, sp: &Spectral) -> f64 {
    let n = e.len();
    let mut s = e.to_vec();
    sp.forward_complex(&mut s);
    let (mut w, mut m1, mut m2) = (0.0, 0.0, 0.0);
    for (k, z) in s.iter().enumerate() {
        let f = freq(k, n, fs);
        let p = z.norm_sqr();
        w += p;
        m1 += p * f;
        m2 += p * f * f;
    }
    if w <= 0.0 {
        return 0.0;
    }
    let mu = m1 / w;
    (m2 / w - mu * mu).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(n: usize) -> Spectral {
        Spectral::new(n)
    }

    /// V31 N1: without dispersion the split-step result is exact self-phase modulation:
    /// A_out = A_in e^{−αL/2} e^{−jγ|A_in|² L_eff} for any waveform.
    #[test]
    fn n1_pure_spm_is_exact() {
        let n = 1024;
        let fs = 100e9;
        let sp = grid(n);
        let mut rng = crate::rng::Rng::new(7);
        let a0: Vec<C> = (0..n)
            .map(|_| C::new(rng.normal(), rng.normal()) * 0.05)
            .collect();
        let span = KerrSpan {
            length: 50e3,
            alpha: 0.2 / 4.343 / 1000.0,
            dispersion_length: 0.0,
            wavelength: 1550e-9,
            gamma_eff: 1.3e-3,
        };
        let mut a = a0.clone();
        let st = ssfm(&mut a, fs, &sp, &span, 0.01, 10_000);
        let leff = effective_length(span.alpha, span.length);
        let t = (-0.5 * span.alpha * span.length).exp();
        let err = a
            .iter()
            .zip(&a0)
            .map(|(x, y)| (x - y * C::from_polar(t, -span.gamma_eff * y.norm_sqr() * leff)).norm())
            .fold(0.0, f64::max);
        assert!(err < 1e-12, "{err}");
        assert!(st.steps >= 1);
    }

    /// V31 N3: a fundamental soliton (sech, P₀ = |β₂|/(γT₀²)) keeps its shape over five
    /// dispersion lengths in lossless anomalous-dispersion fiber; without the Kerr effect the
    /// same pulse spreads.
    #[test]
    fn n3_fundamental_soliton() {
        let n = 4096;
        let fs = 2e12;
        let sp = grid(n);
        let lam = 1550e-9;
        let d = 17e-6; // 17 ps/(nm·km) in s/m²
        let beta2 = -d * lam * lam / (2.0 * PI * C0);
        let gamma = 1.3e-3;
        let t0 = 5e-12;
        let p0 = beta2.abs() / (gamma * t0 * t0);
        let ld = t0 * t0 / beta2.abs();
        let a0: Vec<C> = (0..n)
            .map(|k| {
                let t = crate::dsp::time(k, n, fs);
                C::new(p0.sqrt() / (t / t0).cosh(), 0.0)
            })
            .collect();
        let run = |g: f64| {
            let mut a = a0.clone();
            let span = KerrSpan {
                length: 5.0 * ld,
                alpha: 0.0,
                dispersion_length: d * 5.0 * ld,
                wavelength: lam,
                gamma_eff: g,
            };
            ssfm(&mut a, fs, &sp, &span, 0.0005, 200_000);
            a
        };
        let sol = run(gamma);
        let lin = run(0.0);
        let err = sol
            .iter()
            .zip(&a0)
            .map(|(x, y)| (x.norm_sqr() - y.norm_sqr()).abs())
            .fold(0.0, f64::max)
            / p0;
        assert!(err < 0.01, "soliton shape error {err}");
        let peak_lin = lin.iter().map(|x| x.norm_sqr()).fold(0.0, f64::max);
        assert!(peak_lin < 0.3 * p0, "linear peak {}", peak_lin / p0);
        // Power is conserved without loss.
        let pw = |v: &[C]| v.iter().map(|x| x.norm_sqr()).sum::<f64>();
        assert!((pw(&sol) / pw(&a0) - 1.0).abs() < 1e-9);
    }

    /// V31 N4: self-phase modulation broadens an unchirped Gaussian pulse's RMS spectrum by
    /// √(1 + 4φ²/(3√3)) without dispersion (φ: peak nonlinear phase; Agrawal, Nonlinear Fiber
    /// Optics, Section 4.1).
    #[test]
    fn n4_spm_broadening_of_a_gaussian() {
        let n = 8192;
        let fs = 4e12;
        let sp = grid(n);
        let t0 = 10e-12;
        let a0: Vec<C> = (0..n)
            .map(|k| {
                let t = crate::dsp::time(k, n, fs);
                C::new((-0.5 * (t / t0).powi(2)).exp(), 0.0)
            })
            .collect();
        let w0 = rms_bandwidth(&a0, fs, &sp);
        for phi in [1.0, 2.0, 4.0 * PI / 3.0] {
            let mut a = a0.clone();
            let span = KerrSpan {
                length: 1000.0,
                alpha: 0.0,
                dispersion_length: 0.0,
                wavelength: 1550e-9,
                gamma_eff: phi / 1000.0,
            };
            ssfm(&mut a, fs, &sp, &span, 0.01, 10_000);
            let ratio = rms_bandwidth(&a, fs, &sp) / w0;
            let expect = (1.0 + 4.0 * phi * phi / (3.0 * 3f64.sqrt())).sqrt();
            assert!(
                (ratio / expect - 1.0).abs() < 0.005,
                "φ {phi}: {ratio} vs {expect}"
            );
        }
    }

    /// Dispersion alone through the split-step equals the linear model's phase exactly.
    #[test]
    fn dispersion_only_matches_the_linear_model() {
        let n = 2048;
        let fs = 256e9;
        let sp = grid(n);
        let mut rng = crate::rng::Rng::new(3);
        let a0: Vec<C> = (0..n).map(|_| C::new(rng.normal(), rng.normal())).collect();
        let dl = 17e-6 * 80e3;
        let mut a = a0.clone();
        ssfm(
            &mut a,
            fs,
            &sp,
            &KerrSpan {
                length: 80e3,
                alpha: 0.0,
                dispersion_length: dl,
                wavelength: 1550e-9,
                gamma_eff: 0.0,
            },
            0.01,
            10,
        );
        let mut b = a0.clone();
        disperse(&mut b, fs, &sp, 1550e-9, dl);
        let err = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).norm())
            .fold(0.0, f64::max);
        assert!(err < 1e-9, "{err}");
    }

    const X: [C; 2] = [C { re: 1.0, im: 0.0 }, C { re: 0.0, im: 0.0 }];

    fn cw(n: usize, p: f64) -> Vec<C> {
        vec![C::new(p.sqrt(), 0.0); n]
    }

    /// Two CW channels ±50 GHz apart (D = 0) through `length` with `d` \[s/m²\].
    fn pump_probe(p1: f64, p2: f64, length: f64, d: f64) -> (WdmOut, f64, usize, f64) {
        let (n, fs, lam) = (1024, 100e9, 1550e-9);
        let sp = grid(n);
        let q = PI * lam * lam * d / C0;
        let chs = [
            ChannelIn {
                field: cw(n, p1),
                offset: -50e9,
                delay: 0.0,
                q,
                jones: X,
            },
            ChannelIn {
                field: cw(n, p2),
                offset: 50e9,
                delay: 0.0,
                q,
                jones: X,
            },
        ];
        let alpha = 0.2 / 4.343 / 1000.0;
        let w = ssfm_wdm(&chs, fs, &sp, 0.0, length, alpha, 1.3e-3, 0.001, 100_000).unwrap();
        (w, alpha, n, fs)
    }

    /// V31 X1: without the Kerr effect the joint WDM step returns every channel's input exactly
    /// (band-limited channels at −50, 0, +50 GHz with dispersion and walk-off).
    #[test]
    fn x1_wdm_linear_limit() {
        let (n, fs) = (4096, 128e9);
        let sp = grid(n);
        let mut rng = crate::rng::Rng::new(5);
        let chs: Vec<ChannelIn> = [-50e9, 0.0, 50e9]
            .iter()
            .enumerate()
            .map(|(j, &off)| {
                let mut x: Vec<C> = (0..n).map(|_| C::new(rng.normal(), rng.normal())).collect();
                sp.forward_complex(&mut x);
                for (k, z) in x.iter_mut().enumerate() {
                    if freq(k, n, fs).abs() > 20e9 {
                        *z = C::new(0.0, 0.0);
                    }
                }
                sp.inverse_complex(&mut x);
                ChannelIn {
                    field: x,
                    offset: off,
                    delay: 40e-12 * j as f64,
                    q: PI * 2.4e-12 * (17e-6 + 0.06e-6 * j as f64) / C0,
                    jones: X,
                }
            })
            .collect();
        let w = ssfm_wdm(&chs, fs, &sp, 0.0, 80e3, 4.6e-5, 0.0, 0.005, 10).unwrap();
        for (o, c) in w.fields.iter().zip(&chs) {
            let peak = c.field.iter().map(|z| z.norm()).fold(0.0, f64::max);
            let err = o
                .iter()
                .zip(&c.field)
                .map(|(a, b)| (a - b).norm())
                .fold(0.0, f64::max);
            assert!(err < 1e-9 * peak, "{err}");
        }
        assert!(w.lost_fraction < 1e-12);
    }

    /// V31 X2: cross-phase modulation of two CW channels without dispersion: each one's phase
    /// is −γ(P_self + 2·P_other)·L_eff (twice the weight of SPM).
    #[test]
    fn x2_xpm_phase() {
        let (p1, p2, len) = (2e-3, 8e-3, 20e3);
        let (w, alpha, n, _) = pump_probe(p1, p2, len, 0.0);
        let leff = effective_length(alpha, len);
        for (o, (ps, po)) in w.fields.iter().zip([(p1, p2), (p2, p1)]) {
            let mean: C = o.iter().sum::<C>() / n as f64;
            let expect = -1.3e-3 * (ps + 2.0 * po) * leff;
            assert!(
                (mean.arg() / expect - 1.0).abs() < 0.01,
                "{} vs {expect}",
                mean.arg()
            );
            assert!((mean.norm_sqr() / ps - 1.0).abs() < 0.01);
        }
    }

    /// V31 X3 (also against an independent NumPy split-step with 20 000 steps: 4.388 × 10⁻⁹ W
    /// at D = 1 ps/(nm·km), where the closed form is 5 % off near a zero of η):
    /// degenerate four-wave mixing: the product at 2f₁ − f₂ has the power
    /// γ²P₁²P₂L_eff²e^{−αL} without dispersion, times the phase-matching efficiency
    /// η = |∫₀ᴸ e^{(−α + jΔβ)z}dz|²/L_eff² with Δβ = 2πλ²D(f₁ − f₂)²/c (Agrawal, Section 10.2).
    #[test]
    fn x3_fwm_power_and_phase_matching() {
        let (p1, p2, len) = (1e-3, 1e-3, 10e3);
        let lam: f64 = 1550e-9;
        // Away from the zeros of η, where the neglected nonlinear phase mismatch matters.
        for d in [0.0, 0.3e-6, 3e-6] {
            let (w, alpha, n, _) = pump_probe(p1, p2, len, d);
            let big = n * w.factor;
            let df = 100e9 / n as f64;
            let bin = |f: f64| ((f / df).round() as i64).rem_euclid(big as i64) as usize;
            let tone = |f: f64| w.joint_spectrum[bin(f)].norm_sqr() / (big * big) as f64;
            let leff = effective_length(alpha, len);
            let db = 2.0 * PI * lam * lam * d * 100e9 * 100e9 / C0;
            let z = C::new(-alpha, db);
            let eta = ((C::new(1.0, 0.0) - (z * len).exp()) / -z).norm_sqr() / (leff * leff);
            let expect =
                1.3e-3f64.powi(2) * p1 * p1 * p2 * leff * leff * (-alpha * len).exp() * eta;
            for f in [-150e9, 150e9] {
                let got = tone(f);
                assert!(
                    (got / expect - 1.0).abs() < 0.03,
                    "D {d}: {got:.3e} vs {expect:.3e} (η {eta:.3})"
                );
            }
        }
    }

    /// V32 X4: two signals at the same frequency on orthogonal polarizations (the X and Y of a
    /// dual-polarization transmitter), no dispersion: each gets the Manakov phase of the total
    /// power, −γ(|A_x|² + |A_y|²)L_eff, and they are separated again exactly.
    #[test]
    fn x4_dual_polarization_manakov_spm() {
        let (n, fs) = (1024, 100e9);
        let sp = grid(n);
        let mut rng = crate::rng::Rng::new(9);
        let mut band = |a: f64| -> Vec<C> {
            let mut x: Vec<C> = (0..n)
                .map(|_| C::new(rng.normal(), rng.normal()) * a)
                .collect();
            sp.forward_complex(&mut x);
            for (k, z) in x.iter_mut().enumerate() {
                if freq(k, n, fs).abs() > 20e9 {
                    *z = C::new(0.0, 0.0);
                }
            }
            sp.inverse_complex(&mut x);
            x
        };
        let (ax, ay) = (band(0.03), band(0.05));
        let r = std::f64::consts::FRAC_1_SQRT_2;
        let jx = [C::new(r, 0.0), C::new(0.0, r)];
        let jy = [C::new(0.0, r), C::new(r, 0.0)];
        let chs = [
            ChannelIn {
                field: ax.clone(),
                offset: 0.0,
                delay: 0.0,
                q: 0.0,
                jones: jx,
            },
            ChannelIn {
                field: ay.clone(),
                offset: 0.0,
                delay: 0.0,
                q: 0.0,
                jones: jy,
            },
        ];
        let (alpha, len, g) = (4.6e-5, 40e3, 1.3e-3);
        let w = ssfm_wdm(&chs, fs, &sp, 0.0, len, alpha, g, 0.002, 100_000).unwrap();
        // Referred back to the input, the output is the input with the nonlinear phase only,
        // computed on the same oversampled grid and band-limited to the channel's grid.
        let leff = effective_length(alpha, len);
        let f = w.factor;
        let big = n * f;
        let spb = Spectral::new(big);
        let up = |a: &[C]| -> Vec<C> {
            let mut x = a.to_vec();
            sp.forward_complex(&mut x);
            let mut y = vec![C::new(0.0, 0.0); big];
            for (i, z) in x.iter().enumerate() {
                let s = if i <= n / 2 {
                    i as i64
                } else {
                    i as i64 - n as i64
                };
                y[s.rem_euclid(big as i64) as usize] = z * f as f64;
            }
            spb.inverse_complex(&mut y);
            y
        };
        let (ux, uy) = (up(&ax), up(&ay));
        let down = |y: &[C]| -> Vec<C> {
            let mut s = y.to_vec();
            spb.forward_complex(&mut s);
            let mut x = vec![C::new(0.0, 0.0); n];
            for (i, z) in x.iter_mut().enumerate() {
                let k = if i <= n / 2 {
                    i as i64
                } else {
                    i as i64 - n as i64
                };
                *z = s[k.rem_euclid(big as i64) as usize] / f as f64;
            }
            sp.inverse_complex(&mut x);
            x
        };
        for (o, u) in w.fields.iter().zip([&ux, &uy]) {
            let ph: Vec<C> = u
                .iter()
                .zip(ux.iter().zip(&uy))
                .map(|(a, (x, y))| {
                    a * C::from_polar(1.0, -g * (x.norm_sqr() + y.norm_sqr()) * leff)
                })
                .collect();
            let want = down(&ph);
            let peak = want.iter().map(|z| z.norm()).fold(0.0, f64::max);
            let err = o
                .iter()
                .zip(&want)
                .map(|(a, b)| (a - b).norm())
                .fold(0.0, f64::max);
            assert!(err < 1e-9 * peak, "{err} of {peak}");
        }
        // Only the spectral broadening beyond the channels' grid is lost.
        assert!(w.lost_fraction < 1e-4, "{}", w.lost_fraction);
    }
}
