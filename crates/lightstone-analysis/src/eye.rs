//! 2-UI eye-diagram density rasterizer.
//!
//! Each symbol contributes one trace spanning 2 UI centered on the sampling phase. Traces are
//! drawn as connected line segments (consecutive columns are joined vertically), so steep
//! edges produce continuous traces like a persistence-mode oscilloscope.

use serde::{Deserialize, Serialize};

/// Accumulated eye density. `counts[row * width + col]`, row 0 is the top (v_max).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EyeDiagram {
    pub width: usize,
    pub height: usize,
    pub counts: Vec<u32>,
    pub v_min: f64,
    pub v_max: f64,
    /// Time span of the window \[UI\] and phase of the sampling instant \[UI\]. The window
    /// covers `t_start .. t_start + span_ui` relative to the sampling instant (−1 … 1 UI for
    /// the full eye).
    pub span_ui: f64,
    pub center_phase: f64,
    #[serde(default = "full_start")]
    pub t_start: f64,
    pub max_count: u32,
    /// Number of symbols (traces) accumulated.
    #[serde(default)]
    pub traces: usize,
}

fn full_start() -> f64 {
    -1.0
}

impl EyeDiagram {
    /// Counts normalized to \[0, 1\] by the maximum.
    pub fn normalized(&self) -> Vec<f32> {
        let m = self.max_count.max(1) as f32;
        self.counts.iter().map(|&c| c as f32 / m).collect()
    }
}

/// Window of an eye: time range relative to the sampling instant \[UI\], vertical range, and
/// the symbols whose traces are accumulated. [`EyeWindow::full`] is the classic 2-UI eye.
#[derive(Clone, Debug, PartialEq)]
pub struct EyeWindow {
    /// Time range \[UI\], within −1 … 1.
    pub t_range: (f64, f64),
    /// Vertical range; `None` = min/max of the waveform with 5 % margin.
    pub v_range: Option<(f64, f64)>,
    /// First symbol and number of symbols (wraps around the pattern); `None` = all.
    pub symbols: Option<(usize, usize)>,
}

impl EyeWindow {
    pub fn full(v_range: Option<(f64, f64)>) -> Self {
        Self {
            t_range: (-1.0, 1.0),
            v_range,
            symbols: None,
        }
    }
}

/// Rasterize the 2-UI eye of all symbols.
///
/// * `delay`, `center_phase` – alignment from [`crate::analyze`] (window centered there)
/// * `range` – vertical range; `None` = min/max of the waveform with 5 % margin
pub fn eye_density(
    samples: &[f64],
    sps: usize,
    delay: usize,
    center_phase: f64,
    width: usize,
    height: usize,
    range: Option<(f64, f64)>,
) -> EyeDiagram {
    eye_window(
        samples,
        sps,
        delay,
        center_phase,
        width,
        height,
        &EyeWindow::full(range),
    )
}

/// Rasterize part of the eye: a time and voltage window (zoom) and a range of symbols
/// (progressive acquisition). Counts of consecutive symbol ranges add up to the counts of
/// the whole range.
pub fn eye_window(
    samples: &[f64],
    sps: usize,
    delay: usize,
    center_phase: f64,
    width: usize,
    height: usize,
    win: &EyeWindow,
) -> EyeDiagram {
    assert!(width >= 2 && height >= 2);
    let (t0, t1) = win.t_range;
    assert!(
        (-1.0..1.0).contains(&t0) && t1 > t0 && t1 <= 1.0,
        "time window must lie within −1 … 1 UI"
    );
    let (v_min, v_max) = win.v_range.unwrap_or_else(|| {
        let lo = samples.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = samples.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let m = 0.05 * (hi - lo).max(1e-300);
        (lo - m, hi + m)
    });
    assert!(v_max > v_min, "empty vertical range");
    let center_phase = center_phase.rem_euclid(1.0);
    let n = samples.len();
    let mut counts = vec![0u32; width * height];
    let scale = height as f64 / (v_max - v_min);
    let h = height as i64;
    // Every symbol's window starts at an integer sample offset (k·sps + delay), so the
    // per-column integer offsets and interpolation weights are shared by all symbols.
    let pad = 3 * sps + 2;
    assert!(n >= pad + sps, "waveform too short for a 2-UI eye window");
    let mut ext = Vec::with_capacity(n + 2 * pad + sps);
    ext.extend_from_slice(&samples[n - pad..]);
    ext.extend_from_slice(samples);
    ext.extend_from_slice(&samples[..pad + sps]);
    let span = t1 - t0;
    let cols: Vec<(usize, f64)> = (0..width)
        .map(|c| {
            let ph = center_phase + t0 + span * (c as f64 + 0.5) / width as f64;
            let t = ph * sps as f64 + pad as f64;
            let i = t.floor();
            (i as usize, t - i)
        })
        .collect();
    let n_sym = n / sps;
    let (first, count) = win.symbols.unwrap_or((0, n_sym));
    for j in 0..count.min(n_sym) {
        let k = (first + j) % n_sym;
        let base = (k * sps + delay) % n;
        let seg = &ext[base..base + 2 * pad + sps];
        let mut prev: Option<i64> = None;
        for (col, &(io, u)) in cols.iter().enumerate() {
            let v = seg[io] + u * (seg[io + 1] - seg[io]);
            let r = ((v_max - v) * scale).floor() as i64;
            let (a, b) = match prev {
                // Fill the vertical gap (excluding the previous row, already counted).
                Some(p) if p < r - 1 => (p + 1, r),
                Some(p) if p > r + 1 => (r, p - 1),
                _ => (r, r),
            };
            for row in a.max(0)..=b.min(h - 1) {
                counts[row as usize * width + col] += 1;
            }
            prev = Some(r);
        }
    }
    let max_count = counts.iter().cloned().max().unwrap_or(0);
    EyeDiagram {
        width,
        height,
        counts,
        v_min,
        v_max,
        span_ui: span,
        center_phase,
        t_start: t0,
        max_count,
        traces: count.min(n_sym),
    }
}

/// Scope-style amplitude measurements of a PAM-4 or NRZ waveform.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EyeAmplitude {
    /// Outer amplitude: highest minus lowest level mean (outer OMA for an optical power
    /// waveform).
    pub outer_amplitude: f64,
    /// Level separation mismatch ratio R_LM (IEEE 802.3 Clause 94 definition); PAM-4 only.
    pub rlm: Option<f64>,
    /// Hit ratios and the overshoot / undershoot at each \[fraction of the outer amplitude\].
    pub hit_ratios: Vec<f64>,
    pub overshoot: Vec<f64>,
    pub undershoot: Vec<f64>,
}

/// Outer amplitude, R_LM and overshoot/undershoot of `samples` given the level means
/// (ascending). Overshoot at hit ratio h: the level exceeded by a fraction h of all samples,
/// above the top level mean, relative to the outer amplitude; undershoot likewise below the
/// bottom level.
pub fn eye_amplitude(samples: &[f64], level_mean: &[f64], hit_ratios: &[f64]) -> EyeAmplitude {
    assert!(level_mean.len() >= 2 && !samples.is_empty());
    let lo = level_mean[0];
    let hi = level_mean[level_mean.len() - 1];
    let oma = hi - lo;
    let rlm = (level_mean.len() == 4).then(|| {
        let mid = 0.5 * (lo + hi);
        let es1 = (level_mean[1] - mid) / (lo - mid);
        let es2 = (level_mean[2] - mid) / (hi - mid);
        [3.0 * es1, 3.0 * es2, 2.0 - 3.0 * es1, 2.0 - 3.0 * es2]
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    });
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    // The value reached or exceeded by a fraction h of the samples (and its mirror below).
    let count = |h: f64| ((h * n as f64).round() as usize).clamp(1, n);
    let above = |h: f64| sorted[n - count(h)];
    let below = |h: f64| sorted[count(h) - 1];
    EyeAmplitude {
        outer_amplitude: oma,
        rlm,
        hit_ratios: hit_ratios.to_vec(),
        overshoot: hit_ratios.iter().map(|&h| (above(h) - hi) / oma).collect(),
        undershoot: hit_ratios.iter().map(|&h| (lo - below(h)) / oma).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_signal_single_row() {
        let x = vec![0.5; 64 * 8];
        let e = eye_density(&x, 8, 0, 0.5, 40, 20, Some((0.0, 1.0)));
        let row = 10; // v = 0.5 → (1 − 0.5)/1 · 20 = 10
        let total: u32 = e.counts.iter().sum();
        let in_row: u32 = e.counts[row * 40..(row + 1) * 40].iter().sum();
        assert_eq!(total, in_row);
        assert_eq!(total, 64 * 40);
    }

    /// Consecutive symbol ranges add up to the whole eye; a time/voltage window equals the
    /// matching block of a finer full eye.
    #[test]
    fn chunks_add_up_and_windows_match() {
        let sps = 8;
        let x: Vec<f64> = (0..97 * sps)
            .map(|i| ((i * 7919 / sps) % 4) as f64 + 0.01 * (i % 13) as f64)
            .collect();
        let full = eye_density(&x, sps, 3, 0.4, 64, 40, Some((-0.5, 3.5)));
        let mut sum = vec![0u32; 64 * 40];
        for (a, n) in [(0, 30), (30, 30), (60, 37)] {
            let w = EyeWindow {
                symbols: Some((a, n)),
                ..EyeWindow::full(Some((-0.5, 3.5)))
            };
            let e = eye_window(&x, sps, 3, 0.4, 64, 40, &w);
            assert_eq!(e.traces, n);
            for (s, c) in sum.iter_mut().zip(&e.counts) {
                *s += c;
            }
        }
        assert_eq!(sum, full.counts);
        assert_eq!(full.traces, 97);
        // Right half in time and the middle half of the voltage range: the same columns and
        // rows of the full eye (except the first column, where the full eye also fills the
        // vertical gap from the column before the window).
        let w = EyeWindow {
            t_range: (0.0, 1.0),
            v_range: Some((0.5, 2.5)),
            symbols: None,
        };
        let z = eye_window(&x, sps, 3, 0.4, 32, 20, &w);
        assert_eq!(z.t_start, 0.0);
        assert_eq!(z.span_ui, 1.0);
        for r in 1..19 {
            for c in 1..32 {
                let f = full.counts[(r + 10) * 64 + c + 32];
                assert_eq!(z.counts[r * 32 + c], f, "row {r} col {c}");
            }
        }
    }

    #[test]
    fn amplitude_rlm_and_overshoot() {
        // Equally spaced PAM-4 levels: R_LM = 1. Samples 0, 1, 2, 3 plus 1 % at 3.3 and
        // 1 % at −0.3: overshoot and undershoot at h = 1e-2 are 10 % of the outer amplitude.
        let mut x = Vec::new();
        for i in 0..9800 {
            x.push((i % 4) as f64);
        }
        x.extend(std::iter::repeat_n(3.3, 100));
        x.extend(std::iter::repeat_n(-0.3, 100));
        let a = eye_amplitude(&x, &[0.0, 1.0, 2.0, 3.0], &[1e-2, 1e-3]);
        assert_eq!(a.outer_amplitude, 3.0);
        assert!((a.rlm.unwrap() - 1.0).abs() < 1e-12);
        assert!((a.overshoot[0] - 0.1).abs() < 1e-12, "{:?}", a.overshoot);
        assert!((a.undershoot[0] - 0.1).abs() < 1e-12, "{:?}", a.undershoot);
        // Inner levels pulled to the middle (1.2 and 1.8 instead of 1 and 2): ES1 = ES2 = 0.2,
        // R_LM = 3 · 0.2 = 0.6.
        let b = eye_amplitude(&x, &[0.0, 1.2, 1.8, 3.0], &[1e-2]);
        assert!((b.rlm.unwrap() - 0.6).abs() < 1e-12);
        assert!(eye_amplitude(&x, &[0.0, 3.0], &[1e-2]).rlm.is_none());
    }

    #[test]
    fn transitions_are_continuous() {
        // Alternating 0/1 symbols: every column between plateaus must be hit.
        let sps = 8;
        let x: Vec<f64> = (0..64 * sps).map(|i| ((i / sps) % 2) as f64).collect();
        let e = eye_density(&x, sps, 0, 0.5, 64, 32, Some((-0.1, 1.1)));
        for col in 0..64 {
            let hits: u32 = (0..32).map(|r| e.counts[r * 64 + col]).sum();
            assert!(hits > 0, "column {col} empty");
        }
    }
}
