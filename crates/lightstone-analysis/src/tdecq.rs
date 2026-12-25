//! TDECQ (transmitter and dispersion eye closure, quaternary), IEEE 802.3-style.
//!
//! `eq:tdecq` — Following the IEEE 802.3 definition (Clauses 121/138), as summarized in
//! IEEE 802.3cd contributions:
//!
//! TDECQ = 10·log₁₀( (OMA_outer / (6·Q_t)) / (σ_G / C_eq) )
//!
//! * the waveform is observed through the reference receiver (4th-order Bessel–Thomson,
//!   f₃dB = 0.5 × baud) — the input is expected to be already filtered;
//! * a 5-tap, T-spaced FFE with Σcᵢ = 1 equalizes the waveform; C_eq is its noise enhancement
//!   for noise shaped by the reference receiver;
//! * σ_G is the largest Gaussian noise (at the equalizer output) for which the SER at both
//!   time slices (eye center ± 0.05 UI, histogram width 0.04 UI) is ≤ 4.8 × 10⁻⁴, using fixed
//!   thresholds P_ave − OMA/3, P_ave, P_ave + OMA/3;
//! * Q_t = 3.414 (1.5·Q(Q_t) = 4.8 × 10⁻⁴).
//!
//! Implementation notes (deviations, documented and sized in docs/model/tdecq.md, V19):
//! * FFE taps are the constrained least-squares (MMSE) solution, not the TDECQ-minimizing taps.
//! * Symbol-aware histograms (the known pattern assigns each sample to its level); identical to
//!   the standard's symbol-agnostic histograms while no sample lies beyond its threshold.
//! * The eye-center phase is the one minimizing TDECQ, searched near the MMSE optimum and near
//!   the standard's center (mean P_ave crossing + 0.5 UI); the standard (D3.4+) allows the
//!   0.1 UI histogram pair to be shifted.
//! * OMA_outer per 121.8.4 (central 2 UI of a run of 7 threes and of 6 zeros, as in PRBS13Q);
//!   patterns without such runs fall back to settled runs at mid-symbol.
//! * Cross-checked against an independent implementation of the standard's text
//!   (reference/lightstone_ref, V19); not against a commercial scope.

use crate::align::{align, Sampler};
use crate::eye::{eye_amplitude, eye_amplitude_gaussian, EyeAmplitude};
use crate::stats::{q_func, q_inv};
use lightstone_core::dsp::BesselThomson4;
use lightstone_core::ffe::{measure_oma, plateau_center, solve_dense};
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Target SER for TDECQ.
pub const SER_TARGET: f64 = 4.8e-4;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TdecqOptions {
    pub phases_per_ui: usize,
    /// Reference receiver −3 dB frequency relative to baud (for C_eq).
    pub ref_f3db_rel: f64,
    /// Fixed alignment delay; `None` = cross-correlation.
    pub delay: Option<usize>,
    /// Histogram bins across the waveform range.
    pub histogram_bins: usize,
    /// OMA_outer measured separately (e.g. per 121.8.4); `None` = settled runs of the pattern.
    pub oma_outer: Option<f64>,
    /// Taps of the T-spaced reference equalizer (odd, 1 … 15; default 5 as in IEEE 802.3).
    /// 1 = no equalization (the single tap is 1 because Σc = 1).
    pub ffe_taps: usize,
    /// Taps before the main cursor (precursors); `None` = (ffe_taps − 1)/2, the main cursor in
    /// the middle. Scopes call this "max precursors"; 802.3db measurements with 9 taps use 3.
    pub precursors: Option<usize>,
    /// Threshold adjustment (`eq:tdecq-threshold-adjust`): each of the three thresholds may
    /// move by up to this fraction of OMA_outer to minimize TDECQ (802.3cd: 0.01, 802.3db:
    /// 0.02). 0 = fixed thresholds.
    pub threshold_adjust: f64,
    /// Fiber emulation filter (`eq:tdecq-fiber-emulation`, 802.3db Table 167-12): a Gaussian
    /// low-pass with |H|² = ½ at this frequency \[Hz\] (e.g. 18.0e9 for 100 m OM4), applied
    /// to the reference-receiver waveform. `None` = none (TECQ / back-to-back).
    pub fiber_emulation: Option<f64>,
}

impl Default for TdecqOptions {
    fn default() -> Self {
        Self {
            phases_per_ui: 64,
            ref_f3db_rel: 0.5,
            delay: None,
            histogram_bins: 1000,
            oma_outer: None,
            ffe_taps: 5,
            precursors: None,
            threshold_adjust: 0.0,
            fiber_emulation: None,
        }
    }
}

impl TdecqOptions {
    /// Check the options (bindings and the graph node call this before [`tdecq`]).
    pub fn validate(&self) -> Result<(), String> {
        let l = self.ffe_taps;
        if l.is_multiple_of(2) || !(1..=15).contains(&l) {
            return Err(format!(
                "ffe_taps must be odd and 1 … 15 (1 = no equalizer, 5 = IEEE reference); got {l}"
            ));
        }
        if let Some(p) = self.precursors {
            if p >= l {
                return Err(format!(
                    "precursors must be less than ffe_taps ({l}); got {p}"
                ));
            }
        }
        if !(0.0..=0.1).contains(&self.threshold_adjust) {
            return Err(format!(
                "threshold_adjust must be 0 … 0.1 (fraction of OMA; 0.01 = 1 %); got {}",
                self.threshold_adjust
            ));
        }
        if let Some(f) = self.fiber_emulation {
            if !(f > 0.0 && f.is_finite()) {
                return Err("fiber_emulation must be a positive frequency in Hz".into());
            }
        }
        Ok(())
    }

    /// Index of the main cursor among the equalizer taps.
    pub fn main_cursor(&self) -> usize {
        self.precursors.unwrap_or((self.ffe_taps - 1) / 2)
    }
}

/// Hit ratios of the overshoot/undershoot reported with TDECQ (802.3cu: 1e-2; proposed for
/// 802.3db: 3e-3).
pub const TDECQ_HIT_RATIOS: [f64; 2] = [1e-2, 3e-3];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TdecqResult {
    /// TDECQ in dB; `None` if the eye cannot reach the target SER even without added noise.
    pub tdecq_db: Option<f64>,
    /// 10·log₁₀(C_eq) \[dB\].
    pub ceq_db: f64,
    pub taps: Vec<f64>,
    pub oma_outer: f64,
    pub p_ave: f64,
    pub thresholds: [f64; 3],
    /// σ_G at the equalizer output.
    pub sigma_g: f64,
    pub phase: f64,
    pub delay: usize,
    /// Overshoot/undershoot of the reference-receiver waveform (before the fiber emulation
    /// and the equalizer) at [`TDECQ_HIT_RATIOS`], relative to OMA_outer; also its R_LM.
    pub amplitude: EyeAmplitude,
    /// `"gaussian"`: amplitude from the noiseless waveform and σ(t) (graph node, exact
    /// expectation); `"counted"`: from the waveform's own samples (measured data).
    pub amplitude_method: String,
}

/// Noise statistics of the reference-receiver waveform, when known (graph node): the
/// noiseless waveform and the per-sample Gaussian σ(t). Used for R_LM and overshoot.
pub struct WaveformStats<'a> {
    pub noiseless: &'a [f64],
    pub sigma: &'a [f64],
}

/// Q_t such that 1.5·Q(Q_t) = SER_TARGET (≈ 3.414).
pub fn q_t() -> f64 {
    q_inv(SER_TARGET / 1.5)
}

/// Constrained LS FFE with `l` taps, main cursor at index `main`: minimize
/// Σ(Σⱼ cⱼ y_{n+m−j} − tₙ)² subject to Σcⱼ = 1. Returns (taps, mean squared error).
fn design_ffe(y: &[f64], t: &[f64], l: usize, main: usize) -> (Vec<f64>, f64) {
    let n = y.len();
    // The regressors are circular shifts of y, so R is Toeplitz: R[i][j] = a(|i − j|) with the
    // circular autocorrelation a(d) = Σₖ y[k]·y[k + d]; p[i] = Σₖ y[k + m − i]·t[k].
    let ext = wrap_pad(y, l);
    let a: Vec<f64> = (0..l)
        .map(|d| (0..n).map(|k| y[k] * ext[l + k + d]).sum())
        .collect();
    let mut r = vec![vec![0.0; l + 1]; l + 1];
    let mut p = vec![0.0; l + 1];
    for i in 0..l {
        for j in 0..l {
            r[i][j] = a[i.abs_diff(j)];
        }
        let off = l + main - i; // ext index of y[k + m − i] is off + k
        p[i] = (0..n).map(|k| ext[off + k] * t[k]).sum();
    }
    for i in 0..l {
        r[i][l] = 1.0;
        r[l][i] = 1.0;
    }
    p[l] = 1.0;
    let c: Vec<f64> = solve_dense(r, p)[..l].to_vec();
    let mut e = vec![0.0; n];
    equalize_padded(&ext, l, &c, main, &mut e);
    let mse = e.iter().zip(t).map(|(e, t)| (e - t) * (e - t)).sum::<f64>();
    (c, mse / n as f64)
}

/// `y` with `pad` samples of circular wrap on both sides: ext\[pad + i\] = y\[i mod n\].
fn wrap_pad(y: &[f64], pad: usize) -> Vec<f64> {
    let n = y.len();
    let mut ext = Vec::with_capacity(n + 2 * pad);
    ext.extend((0..pad).map(|i| y[(n - (pad - i) % n) % n]));
    ext.extend_from_slice(y);
    ext.extend((0..pad).map(|i| y[i % n]));
    ext
}

/// T-spaced equalizer on symbol-rate samples: out\[k\] = Σⱼ cⱼ·y\[(k + main − j) mod n\],
/// with `ext` = [`wrap_pad`]`(y, pad)`, pad ≥ number of taps.
fn equalize_padded(ext: &[f64], pad: usize, c: &[f64], main: usize, out: &mut [f64]) {
    out.fill(0.0);
    let n = out.len();
    for (j, &cj) in c.iter().enumerate() {
        let off = pad + main - j;
        for (o, x) in out.iter_mut().zip(&ext[off..off + n]) {
            *o += cj * x;
        }
    }
}

/// Noise enhancement of the FFE for noise shaped by the reference receiver.
fn noise_enhancement(c: &[f64], baud: f64, f3db_rel: f64) -> f64 {
    let bt = BesselThomson4::new(f3db_rel * baud);
    let t = 1.0 / baud;
    let m = (c.len() - 1) as f64 / 2.0;
    let fmax = 6.0 * baud;
    let steps = 6000;
    let df = fmax / steps as f64;
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..steps {
        let f = (i as f64 + 0.5) * df;
        let hr = bt.response(f).norm_sqr();
        let mut hf = Complex64::new(0.0, 0.0);
        for (j, cj) in c.iter().enumerate() {
            hf += Complex64::from_polar(*cj, -2.0 * PI * f * (j as f64 - m) * t);
        }
        num += hr * hf.norm_sqr();
        den += hr;
    }
    (num / den).sqrt()
}

/// Per-level histograms of equalized values at one time slice.
struct SliceHist {
    lo: f64,
    bin_width: f64,
    counts: [Vec<u32>; 4],
    total: usize,
}

impl SliceHist {
    fn new(values: &[(u8, f64)], lo: f64, hi: f64, n_bins: usize) -> Self {
        let bin_width = (hi - lo) / n_bins as f64;
        let mut counts: [Vec<u32>; 4] = std::array::from_fn(|_| vec![0u32; n_bins]);
        for &(k, v) in values {
            let i = (((v - lo) / bin_width).floor() as i64).clamp(0, n_bins as i64 - 1) as usize;
            counts[k as usize][i] += 1;
        }
        Self {
            lo,
            bin_width,
            counts,
            total: values.len(),
        }
    }

    fn ser(&self, sigma: f64, th: &[f64; 3]) -> f64 {
        let mut acc = 0.0;
        for k in 0..4 {
            for (i, &c) in self.counts[k].iter().enumerate() {
                if c == 0 {
                    continue;
                }
                let v = self.lo + (i as f64 + 0.5) * self.bin_width;
                let mut p = 0.0;
                if sigma == 0.0 {
                    if k > 0 && v <= th[k - 1] {
                        p += 1.0;
                    }
                    if k < 3 && v >= th[k] {
                        p += 1.0;
                    }
                } else {
                    if k > 0 {
                        p += q_func((v - th[k - 1]) / sigma);
                    }
                    if k < 3 {
                        p += q_func((th[k] - v) / sigma);
                    }
                }
                acc += c as f64 * p;
            }
        }
        acc / self.total as f64
    }
}

/// Outer levels per IEEE 802.3 121.8.4: P3 is the mean over the central 2 UI of a run of
/// exactly 7 threes, P0 the same for a run of exactly 6 zeros (all such runs averaged).
/// Returns (P0, P3); `None` if the pattern has no such runs.
fn outer_levels_121(
    waveform: &[f64],
    symbols: &[u8],
    sps: usize,
    delay: usize,
) -> Option<(f64, f64)> {
    let n = symbols.len();
    let nw = waveform.len();
    let level = |k: u8, run: usize| -> Option<f64> {
        let (mut acc, mut cnt) = (0.0, 0usize);
        for s in 0..n {
            if symbols[s] != k || symbols[(s + n - 1) % n] == k {
                continue;
            }
            let len = (0..=run).take_while(|&d| symbols[(s + d) % n] == k).count();
            if len != run {
                continue;
            }
            // Samples with time (in UI from the run start) in [a, a + 2), a = (run − 2)/2.
            let a = (run - 2) as f64 / 2.0;
            let i0 = (a * sps as f64 - 1e-9).ceil() as usize;
            let i1 = ((a + 2.0) * sps as f64 - 1e-9).ceil() as usize;
            for i in i0..i1 {
                acc += waveform[(s * sps + delay + i) % nw];
                cnt += 1;
            }
        }
        (cnt > 0).then_some(acc / cnt as f64)
    };
    Some((level(0, 6)?, level(3, 7)?))
}

/// Mean P_ave crossing phase of the waveform \[UI, circular mean\], relative to the symbols.
fn crossing_phase(waveform: &[f64], sps: usize, delay: usize, p_ave: f64) -> f64 {
    let n = waveform.len();
    let (mut cs, mut sn) = (0.0, 0.0);
    for i in 0..n {
        let (a, b) = (waveform[i] - p_ave, waveform[(i + 1) % n] - p_ave);
        if (a < 0.0) != (b < 0.0) {
            let t = i as f64 + a / (a - b) - delay as f64;
            let ph = 2.0 * PI * t.rem_euclid(sps as f64) / sps as f64;
            cs += ph.cos();
            sn += ph.sin();
        }
    }
    (sn.atan2(cs) / (2.0 * PI)).rem_euclid(1.0)
}

/// Compute TDECQ of an optical waveform already filtered by the reference receiver.
pub fn tdecq(
    waveform: &[f64],
    symbols: &[u8],
    sps: usize,
    baud: f64,
    opts: &TdecqOptions,
) -> TdecqResult {
    tdecq_with_stats(waveform, symbols, sps, baud, opts, None)
}

/// [`tdecq`] with the noise statistics of the waveform: TDECQ itself is computed from the
/// waveform as before; R_LM and overshoot/undershoot come from `stats` (levels from the
/// noiseless waveform, overshoot from [`eye_amplitude_gaussian`]), so they carry no random
/// error of one noise realization.
pub fn tdecq_with_stats(
    waveform: &[f64],
    symbols: &[u8],
    sps: usize,
    baud: f64,
    opts: &TdecqOptions,
    stats: Option<WaveformStats>,
) -> TdecqResult {
    if let Err(e) = opts.validate() {
        panic!("{e}");
    }
    let reference = waveform;
    // Fiber emulation (eq:tdecq-fiber-emulation): Gaussian |H|² = ½ at f_A, zero phase.
    let emulated;
    let waveform: &[f64] = match opts.fiber_emulation {
        Some(fa) => {
            let sp = lightstone_core::dsp::Spectral::new(waveform.len());
            let g = std::f64::consts::LN_2 / 2.0;
            emulated = sp.filter(waveform, baud * sps as f64, |f| {
                Complex64::new((-g * (f / fa).powi(2)).exp(), 0.0)
            });
            &emulated
        }
        None => waveform,
    };
    let delay = opts.delay.unwrap_or_else(|| align(waveform, symbols, sps));
    let s = Sampler::new(waveform, sps, delay);
    let n = symbols.len();
    let p_ave = waveform.iter().sum::<f64>() / waveform.len() as f64;
    let oma = opts
        .oma_outer
        .or_else(|| outer_levels_121(waveform, symbols, sps, delay).map(|(p0, p3)| p3 - p0))
        .unwrap_or_else(|| measure_oma(&s, symbols, 4));
    // Overshoot of the reference-receiver waveform (before fiber emulation), against its own
    // outer levels.
    let amplitude = {
        let d0 = opts.delay.unwrap_or_else(|| align(reference, symbols, sps));
        // Levels from the noiseless waveform when it is known (their exact expectation).
        let reference = stats.as_ref().map_or(reference, |st| st.noiseless);
        let ave = reference.iter().sum::<f64>() / reference.len() as f64;
        let (p0, p3) = outer_levels_121(reference, symbols, sps, d0).unwrap_or_else(|| {
            let o = measure_oma(&Sampler::new(reference, sps, d0), symbols, 4);
            (ave - o / 2.0, ave + o / 2.0)
        });
        let s0 = Sampler::new(reference, sps, d0);
        let mut means = [0.0; 4];
        let mut cnt = [0usize; 4];
        // Inner level means at the eye centre of the reference waveform (mean P_ave
        // crossing + 0.5 UI), for R_LM.
        let y = s0.at_phase((crossing_phase(reference, sps, d0, ave) + 0.5).rem_euclid(1.0));
        // Settled levels: the middle symbol of runs of at least five equal symbols (three if
        // the pattern has none), so the transmitter's ISI has died out.
        let ns = symbols.len();
        let settled = |i: usize, h: usize| {
            (1..=h).all(|d| {
                symbols[(i + d) % ns] == symbols[i] && symbols[(i + ns - d) % ns] == symbols[i]
            })
        };
        for h in [2usize, 1] {
            for i in 0..ns {
                if settled(i, h) {
                    means[symbols[i] as usize] += y[i];
                    cnt[symbols[i] as usize] += 1;
                }
            }
            if cnt.iter().all(|&c| c > 0) {
                break;
            }
            means = [0.0; 4];
            cnt = [0; 4];
        }
        let mut lv: Vec<f64> = (0..4).map(|k| means[k] / cnt[k].max(1) as f64).collect();
        lv[0] = p0;
        lv[3] = p3;
        match &stats {
            Some(st) => eye_amplitude_gaussian(st.noiseless, st.sigma, &lv, &TDECQ_HIT_RATIOS),
            None => eye_amplitude(reference, &lv, &TDECQ_HIT_RATIOS),
        }
    };
    let amplitude_method = if stats.is_some() {
        "gaussian"
    } else {
        "counted"
    }
    .to_string();
    let thresholds = [p_ave - oma / 3.0, p_ave, p_ave + oma / 3.0];
    let target: Vec<f64> = symbols
        .iter()
        .map(|&k| p_ave + oma * (k as f64 - 1.5) / 3.0)
        .collect();
    let np = opts.phases_per_ui.max(16);
    let qt = q_t();

    // 1) MMSE phase search (cheap).
    let mut mses = Vec::with_capacity(np);
    let l = opts.ffe_taps;
    let main = opts.main_cursor();
    let mut per_phase: Vec<Vec<f64>> = Vec::with_capacity(np);
    for i in 0..np {
        let ph = i as f64 / np as f64;
        let y = s.at_phase(ph);
        let (c, mse) = design_ffe(&y, &target, l, main);
        per_phase.push(c);
        mses.push(mse);
    }
    let center = plateau_center(&mses, 1e-9 * oma * oma);
    // The standard's center: mean P_ave crossing + 0.5 UI (robust where the MMSE optimum is not).
    let cross = crossing_phase(waveform, sps, delay, p_ave);
    let center_x = (((cross + 0.5) * np as f64).round() as usize) % np;

    // 2) Full TDECQ for phases near both centers.
    let slice_off = 0.05;
    // Histogram window 0.04 UI, uniform in time: 16 midpoints (converged to ~0.003 dB, V19).
    let window: Vec<f64> = (0..16)
        .map(|i| ((i as f64 + 0.5) / 16.0 - 0.5) * 0.04)
        .collect();
    // ±1/16 UI around each center.
    let search = (np / 16).max(2) as i64;
    let mut candidates: Vec<usize> = Vec::new();
    for c in [center, center_x] {
        for di in -search..=search {
            let idx = (c as i64 + di).rem_euclid(np as i64) as usize;
            if !candidates.contains(&idx) {
                candidates.push(idx);
            }
        }
    }
    let mut evaluated: Vec<(TdecqResult, Vec<SliceHist>, f64)> = Vec::new();
    for idx in candidates {
        let ph = idx as f64 / np as f64;
        let c = per_phase[idx].clone();
        let ceq = noise_enhancement(&c, baud, opts.ref_f3db_rel);
        let mut hists = Vec::with_capacity(2);
        let mut e = vec![0.0; n];
        let mut y = vec![0.0; n + 2 * l];
        for side in [-slice_off, slice_off] {
            let mut vals = Vec::with_capacity(n * window.len());
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for w in &window {
                // Symbol-rate samples at this phase, wrap-padded by l (as wrap_pad), equalized.
                let p = ph + side + w;
                s.at_phase_into_shifted(p, l, &mut y);
                equalize_padded(&y, l, &c, main, &mut e);
                for (&k, &v) in symbols.iter().zip(&e) {
                    lo = lo.min(v);
                    hi = hi.max(v);
                    vals.push((k, v));
                }
            }
            let pad = 1e-9 * (hi - lo).abs().max(oma.abs()).max(1e-300);
            hists.push(SliceHist::new(
                &vals,
                lo - pad,
                hi + pad,
                opts.histogram_bins,
            ));
        }
        let sigma_g = sigma_g_of(&hists, &thresholds, oma);
        let res = TdecqResult {
            tdecq_db: tdecq_of(sigma_g, oma, qt, ceq),
            ceq_db: 10.0 * ceq.log10(),
            taps: c,
            oma_outer: oma,
            p_ave,
            thresholds,
            sigma_g,
            phase: ph,
            delay,
            amplitude: amplitude.clone(),
            amplitude_method: amplitude_method.clone(),
        };
        evaluated.push((res, hists, ceq));
    }
    let key = |r: &TdecqResult| r.tdecq_db.unwrap_or(f64::INFINITY);
    evaluated.sort_by(|a, b| key(&a.0).total_cmp(&key(&b.0)));
    // 3) Threshold adjustment (eq:tdecq-threshold-adjust) at the three best phases.
    if opts.threshold_adjust > 0.0 && oma > 0.0 {
        let lim = opts.threshold_adjust * oma;
        for (res, hists, ceq) in evaluated.iter_mut().take(3) {
            let th = adjust_thresholds(hists, &thresholds, lim, oma, res.sigma_g);
            let sg = sigma_g_of(hists, &th, oma);
            if sg > res.sigma_g {
                res.sigma_g = sg;
                res.thresholds = th;
                res.tdecq_db = tdecq_of(sg, oma, qt, *ceq);
            }
        }
        evaluated.sort_by(|a, b| key(&a.0).total_cmp(&key(&b.0)));
    }
    evaluated
        .into_iter()
        .next()
        .expect("at least one phase evaluated")
        .0
}

/// Largest σ (at the equalizer output) with SER ≤ target in both slices; 0 if the eye fails
/// the target even without noise.
fn sigma_g_of(hists: &[SliceHist], th: &[f64; 3], oma: f64) -> f64 {
    let ser_at = |sg: f64| hists.iter().map(|h| h.ser(sg, th)).fold(0.0, f64::max);
    if oma <= 0.0 || ser_at(0.0) > SER_TARGET {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, oma);
    // 40 halvings: σ_G resolved to 1e-12 of OMA.
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if ser_at(mid) <= SER_TARGET {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn tdecq_of(sigma_g: f64, oma: f64, qt: f64, ceq: f64) -> Option<f64> {
    (sigma_g > 0.0).then(|| 10.0 * ((oma / (6.0 * qt)) / (sigma_g / ceq)).log10())
}

/// Thresholds within ±`lim` of the fixed ones that minimize the worst-slice SER at the noise
/// σ_G of the fixed thresholds (or a small probe noise if the eye was closed): coordinate
/// search over the three thresholds, a grid and two refinements each, two sweeps. Lowering
/// the SER at σ_G raises σ_G, so TDECQ never increases.
fn adjust_thresholds(
    hists: &[SliceHist],
    fixed: &[f64; 3],
    lim: f64,
    oma: f64,
    sigma0: f64,
) -> [f64; 3] {
    let sigma = if sigma0 > 0.0 { sigma0 } else { 0.02 * oma };
    let ser = |th: &[f64; 3]| hists.iter().map(|h| h.ser(sigma, th)).fold(0.0, f64::max);
    let mut th = *fixed;
    let mut best = ser(&th);
    for _ in 0..2 {
        for k in 0..3 {
            let (mut c, mut step) = (th[k], lim / 6.0);
            for _ in 0..3 {
                for i in -6..=6 {
                    let v = (c + i as f64 * step).clamp(fixed[k] - lim, fixed[k] + lim);
                    let mut t = th;
                    t[k] = v;
                    let e = ser(&t);
                    if e < best {
                        best = e;
                        th = t;
                    }
                }
                c = th[k];
                step /= 6.0;
            }
        }
    }
    th
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightstone_core::prbs::{prbs13q, PRBS13_DEFAULT_SEED};

    #[test]
    fn qt_value() {
        assert!((q_t() - 3.414).abs() < 1e-3, "{}", q_t());
    }

    /// V13: TDECQ of an ideal (ISI-free) PAM-4 signal is 0 dB.
    #[test]
    fn v13_ideal_signal() {
        let syms = prbs13q(PRBS13_DEFAULT_SEED);
        let lv = [0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3];
        let sps = 8;
        let w: Vec<f64> = syms
            .iter()
            .flat_map(|&s| std::iter::repeat_n(lv[s as usize], sps))
            .collect();
        let r = tdecq(
            &w,
            &syms,
            sps,
            53.125e9,
            &TdecqOptions {
                delay: Some(0),
                ..TdecqOptions::default()
            },
        );
        let t = r.tdecq_db.unwrap();
        assert!(t.abs() < 0.1, "TDECQ {t} dB, taps {:?}", r.taps);
        assert!((r.oma_outer - 1.2e-3).abs() < 1e-12);
    }

    /// `ffe_taps`: 1 tap is no equalization (tap = 1, C_eq = 0 dB); more taps never raise
    /// TDECQ on an ISI-limited signal; even or out-of-range counts are rejected.
    #[test]
    fn ffe_tap_count() {
        use lightstone_core::dsp::Spectral;
        let syms = prbs13q(PRBS13_DEFAULT_SEED);
        let lv = [0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3];
        let (sps, baud) = (16, 53.125e9);
        let w: Vec<f64> = syms
            .iter()
            .flat_map(|&s| std::iter::repeat_n(lv[s as usize], sps))
            .collect();
        let bt = BesselThomson4::new(0.5 * baud);
        let y = Spectral::new(w.len()).filter(&w, baud * sps as f64, |f| bt.response(f));
        let run = |l| {
            tdecq(
                &y,
                &syms,
                sps,
                baud,
                &TdecqOptions {
                    ffe_taps: l,
                    ..TdecqOptions::default()
                },
            )
        };
        let (r1, r5, r9) = (run(1), run(5), run(9));
        assert_eq!(r1.taps, vec![1.0]);
        assert!(r1.ceq_db.abs() < 1e-9, "C_eq {} dB", r1.ceq_db);
        assert_eq!(r5.taps.len(), 5);
        let (t1, t5, t9) = (
            r1.tdecq_db.unwrap(),
            r5.tdecq_db.unwrap(),
            r9.tdecq_db.unwrap(),
        );
        assert!(
            t1 > t5 + 0.1 && t9 <= t5 + 0.02,
            "1 tap {t1}, 5 taps {t5}, 9 taps {t9}"
        );
        for bad in [0, 2, 17] {
            let o = TdecqOptions {
                ffe_taps: bad,
                ..TdecqOptions::default()
            };
            assert!(o.validate().is_err());
        }
    }

    /// PAM-4 waveform through the reference receiver, optionally with compressed inner levels.
    fn filtered(lv: [f64; 4], sps: usize, baud: f64, f3_rel: f64) -> (Vec<f64>, Vec<u8>) {
        use lightstone_core::dsp::Spectral;
        let syms = prbs13q(PRBS13_DEFAULT_SEED);
        let w: Vec<f64> = syms
            .iter()
            .flat_map(|&s| std::iter::repeat_n(lv[s as usize], sps))
            .collect();
        let bt = BesselThomson4::new(f3_rel * baud);
        (
            Spectral::new(w.len()).filter(&w, baud * sps as f64, |f| bt.response(f)),
            syms,
        )
    }

    /// Fiber emulation: a Gaussian of f_A applied by the option equals the same Gaussian
    /// applied to the waveform beforehand; a narrower filter gives more TDECQ.
    #[test]
    fn fiber_emulation_option() {
        use lightstone_core::dsp::Spectral;
        let (sps, baud) = (16, 53.125e9);
        let (y, syms) = filtered([0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3], sps, baud, 0.5);
        let g = |fa: f64| {
            let k = std::f64::consts::LN_2 / 2.0;
            Spectral::new(y.len()).filter(&y, baud * sps as f64, |f| {
                Complex64::new((-k * (f / fa).powi(2)).exp(), 0.0)
            })
        };
        let opt = |fa| TdecqOptions {
            fiber_emulation: Some(fa),
            ..TdecqOptions::default()
        };
        let a = tdecq(&y, &syms, sps, baud, &opt(18.0e9));
        let b = tdecq(&g(18.0e9), &syms, sps, baud, &TdecqOptions::default());
        assert!((a.tdecq_db.unwrap() - b.tdecq_db.unwrap()).abs() < 1e-9);
        let t50 = tdecq(&y, &syms, sps, baud, &opt(33.6e9)).tdecq_db.unwrap();
        let t0 = tdecq(&y, &syms, sps, baud, &TdecqOptions::default())
            .tdecq_db
            .unwrap();
        let t100 = a.tdecq_db.unwrap();
        println!("TDECQ b2b {t0:.3}, f_A 33.6 GHz {t50:.3}, 18.0 GHz {t100:.3} dB");
        assert!(t0 < t50 && t50 < t100);
        assert!(TdecqOptions {
            fiber_emulation: Some(-1.0),
            ..TdecqOptions::default()
        }
        .validate()
        .is_err());
    }

    /// Precursors: the main cursor (largest tap) sits at the configured index; the default is
    /// the middle tap; out-of-range counts are rejected.
    #[test]
    fn precursor_option() {
        let (sps, baud) = (16, 53.125e9);
        let (y, syms) = filtered([0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3], sps, baud, 0.4);
        let run = |p: Option<usize>| {
            tdecq(
                &y,
                &syms,
                sps,
                baud,
                &TdecqOptions {
                    ffe_taps: 9,
                    precursors: p,
                    ..TdecqOptions::default()
                },
            )
        };
        let (mid, p3, p1) = (run(None), run(Some(3)), run(Some(1)));
        assert_eq!(
            TdecqOptions {
                ffe_taps: 9,
                ..TdecqOptions::default()
            }
            .main_cursor(),
            4
        );
        // The main tap carries most of the weight, at the configured position.
        let argmax = |c: &[f64]| {
            c.iter()
                .enumerate()
                .fold((0, f64::MIN), |m, (i, &v)| if v > m.1 { (i, v) } else { m })
                .0
        };
        assert_eq!(argmax(&mid.taps), 4);
        assert_eq!(argmax(&p3.taps), 3);
        assert_eq!(argmax(&p1.taps), 1);
        println!(
            "TDECQ 9 taps: 4 pre {:.3}, 3 pre {:.3}, 1 pre {:.3} dB",
            mid.tdecq_db.unwrap(),
            p3.tdecq_db.unwrap(),
            p1.tdecq_db.unwrap()
        );
        for bad in [9, 12] {
            assert!(TdecqOptions {
                ffe_taps: 9,
                precursors: Some(bad),
                ..TdecqOptions::default()
            }
            .validate()
            .is_err());
        }
    }

    /// Threshold adjustment: with equally spaced levels it changes TDECQ by almost nothing; with
    /// uneven levels the fixed thresholds are off-centre and adjusting them lowers TDECQ, more
    /// with 2 % than with 1 %; the thresholds stay within the limit.
    #[test]
    fn threshold_adjustment() {
        let (sps, baud) = (16, 53.125e9);
        let opt = |a| TdecqOptions {
            threshold_adjust: a,
            ..TdecqOptions::default()
        };
        let (y, syms) = filtered([0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3], sps, baud, 0.5);
        let (t0, t2) = (
            tdecq(&y, &syms, sps, baud, &opt(0.0)),
            tdecq(&y, &syms, sps, baud, &opt(0.02)),
        );
        let d_lin = t0.tdecq_db.unwrap() - t2.tdecq_db.unwrap();
        assert!((0.0..0.05).contains(&d_lin), "linear: {d_lin}");
        // Both inner levels shifted up (a compressive transmitter): the middle eye is centred
        // 2 % of OMA above the fixed threshold P_ave; R_LM = 0.75.
        let (y, syms) = filtered([0.2e-3, 0.65e-3, 1.05e-3, 1.4e-3], sps, baud, 0.5);
        let (a0, a1, a2) = (
            tdecq(&y, &syms, sps, baud, &opt(0.0)),
            tdecq(&y, &syms, sps, baud, &opt(0.01)),
            tdecq(&y, &syms, sps, baud, &opt(0.02)),
        );
        let (x0, x1, x2) = (
            a0.tdecq_db.unwrap(),
            a1.tdecq_db.unwrap(),
            a2.tdecq_db.unwrap(),
        );
        println!(
            "R_LM {:.3}: TDECQ fixed {x0:.3}, 1 % {x1:.3}, 2 % {x2:.3} dB",
            a0.amplitude.rlm.unwrap()
        );
        assert!(x1 < x0 - 0.02 && x2 < x1 - 0.02, "{x0} {x1} {x2}");
        for (t, f) in a2.thresholds.iter().zip(&a0.thresholds) {
            assert!((t - f).abs() <= 0.02 * a0.oma_outer * (1.0 + 1e-9));
        }
        assert!((a0.amplitude.rlm.unwrap() - 0.75).abs() < 0.03);
        assert!(opt(0.2).validate().is_err());
    }

    #[test]
    fn isi_increases_tdecq() {
        use lightstone_core::dsp::Spectral;
        let syms = prbs13q(PRBS13_DEFAULT_SEED);
        let lv = [0.2e-3, 0.6e-3, 1.0e-3, 1.4e-3];
        let sps = 16;
        let baud = 53.125e9;
        let w: Vec<f64> = syms
            .iter()
            .flat_map(|&s| std::iter::repeat_n(lv[s as usize], sps))
            .collect();
        let sp = Spectral::new(w.len());
        let mut last = -1.0;
        for f3 in [0.75, 0.5, 0.35] {
            let bt = BesselThomson4::new(f3 * baud);
            let y = sp.filter(&w, baud * sps as f64, |f| bt.response(f));
            let t = tdecq(&y, &syms, sps, baud, &TdecqOptions::default())
                .tdecq_db
                .unwrap();
            assert!(t > last, "f3 {f3}: {t} <= {last}");
            last = t;
        }
    }
}
