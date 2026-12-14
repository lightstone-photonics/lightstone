---
component: tdecq
title: TDECQ
validation: [V13, V14b, V19]
references: [ieee-802.3, ieee-802.3bs-d31-tdecq, king-tdecq-eq-optimization-2017, king-tdecq-time-center-2017, dawe-tdecq-2018, ieee-tdecq-thresholds, ieee-802.3db-fiber-emulation, ghiasi-53gbd-tdecq, lecheminant-tdecq-reference-receiver-2020, lecheminant-mmse-tdecq-2022]
---

## What it models

Transmitter and dispersion eye closure for PAM-4 (TDECQ), the IEEE 802.3 figure of merit for PAM-4 optical transmitters. It is the dB ratio of the noise an ideal transmitter could tolerate to the noise this signal can tolerate, measured after a reference receiver and a 5-tap reference equalizer (the number of taps is an option; 1 = no equalizer).

## Equations

**Input and reference receiver** (`eq:tdecq-input`): the node takes the optical signal at its input, collects all light, and filters it with its own reference receiver, a 4th-order Bessel–Thomson low-pass (`bessel-thomson.md`) at $f_\text{3dB} = 0.5\times$ baud. Transmitter noise (RIN, transmitter jitter) is part of the waveform; receiver noise is not:

$$P_\text{ref}(t) = \mathcal{F}^{-1}\Big\lbrace H_\text{BT}(f)\sum_\text{sources}\big(\hat P_\text{tx}(f) + \hat P_\text{RIN}(f) + \hat P_\text{J}(f)\big)H_\text{ch}(f)\Big\rbrace$$

Here $P_\text{ref}(t)$ is the filtered optical power in W and $\mathcal{F}^{-1}$ the inverse Fourier transform (an inverse FFT on the time grid). $H_\text{BT}(f)$ is the reference receiver, $f$ the frequency in Hz, $f_\text{3dB}$ the filter's −3 dB frequency in Hz and baud the symbol rate in Bd. The sum runs over the optical sources. For each source, $\hat P_\text{tx}(f)$ is the spectrum of its transmitted power, $\hat P_\text{RIN}(f)$ the spectrum of its RIN realization (`vcsel.md`), $\hat P_\text{J}(f)$ that of its transmitter-jitter noise (zero without jitter, `driver.md`), and $H_\text{ch}(f)$ the power transfer function of its channel from the transmitter to the node, with all light collected.

**Fiber emulation** (`eq:tdecq-fiber-emulation`, option `fiber_emulation`): multimode PMDs (802.3db) test the transmitter through a filter that stands for the worst-case fiber instead of a real fiber. It is a Gaussian low-pass with zero phase and $|H|^2 = \tfrac12$ at $f_A$:

$$H_A(f) = \exp\mskip-3mu\left(-\frac{\ln 2}{2}\left(\frac{f}{f_A}\right)^2\right)$$

applied to $P_\text{ref}(t)$. Table 167-12 of 802.3db gives $f_A$ = 33.6 GHz for 50 m and 18.0 GHz for 100 m OM4 (SR); IEEE contributions also use 20.7 GHz for VR links. The derivation of these values is validated in V14b. The receiver noise in $C_\text{eq}$ is still shaped by the reference receiver only: the noise is added after the fiber. Use it on the transmitter's own signal (a TDECQ node at the VCSEL or connector output); after a real fiber it would count the fiber twice.

**Thresholds** (fixed): $P_\text{ave} - \mathrm{OMA_{outer}}/3,\ P_\text{ave},\ P_\text{ave} + \mathrm{OMA_{outer}}/3$. Here $P_\text{ave}$ is the average optical power of the waveform in W and $\mathrm{OMA_{outer}}$ the outer optical modulation amplitude in W (the power difference between levels 3 and 0). As in IEEE 802.3 121.8.4, $P_3$ is the mean over the central 2 UI of a run of 7 threes and $P_0$ the mean over the central 2 UI of a run of 6 zeros (PRBS13Q has both); for patterns without such runs, the mid-symbol values of settled runs are used. The three thresholds separate the four PAM-4 levels.

**Threshold adjustment** (`eq:tdecq-threshold-adjust`, option `threshold_adjust` $a$): 802.3cd allows each threshold to move by up to 1 % of OMA_outer to minimize TDECQ, 802.3db by up to 2 %. With $a > 0$, Lightstone searches the three thresholds within $\pm a\thinspace\mathrm{OMA_{outer}}$ (coordinate search: a 13-point grid and two finer grids per threshold, two sweeps) for the lowest worst-slice SER at the fixed-threshold σ_G, at the three best phases, and recomputes σ_G with them. TDECQ never increases.

**Equalizer** (`eq:ffe`): $L$ T-spaced taps (option `ffe_taps`, default 5 as in IEEE 802.3; odd, 1 … 15; $L = 1$ is no equalization, the single tap is then 1) with the main cursor at index `precursors` (default the middle tap; 802.3db measurements with 9 taps use 3 precursors) and $\sum c_i = 1$, where $c_i$ ($i = 0 \dots L-1$) are the dimensionless tap weights and $T$ is the symbol period. The constraint keeps the DC gain at 1. Its noise enhancement for noise shaped by the reference receiver is

$$C_\text{eq} = \sqrt{\frac{\int |H_\text{ref}(f)\thinspace H_\text{FFE}(f)|^2 df}{\int |H_\text{ref}(f)|^2 df}}$$

Here $f$ is the frequency in Hz, $H_\text{ref}(f)$ the transfer function of the reference receiver, and $H_\text{FFE}(f)$ that of the equalizer (`docs/model/ffe.md`). $C_\text{eq}$ (dimensionless) is the factor by which the equalizer scales the RMS of the receiver-shaped noise. Both integrals run from 0 to 6 × baud.

**σ_G**: the largest Gaussian noise at the equalizer output for which the SER (symbol error ratio) in both time slices (eye center ± 0.05 UI, width 0.04 UI, sampled at 16 uniformly spaced times) is ≤ 4.8 × 10⁻⁴. σ_G is a standard deviation in W; UI is the unit interval (one symbol period). The SER of a slice is the mean over its samples $v$ of the probability that noise of RMS σ_G moves $v$ across a threshold into a wrong level. The eye center is the phase (1/64 UI grid) that minimizes TDECQ, searched within ±1/16 UI of two candidates: the phase of minimum MMSE and the standard's center, the mean crossing time of $P_\text{ave}$ plus 0.5 UI.

**TDECQ** (`eq:tdecq`):

$$\mathrm{TDECQ} = 10\log_{10}\frac{\mathrm{OMA_{outer}} / (6\thinspace Q_t)}{\sigma_G / C_\text{eq}},\qquad Q_t = 3.414\quad\left(\tfrac32 Q(Q_t) = 4.8\times10^{-4}\right)$$

Here $\mathrm{OMA_{outer}}$ is the outer optical modulation amplitude in W, $Q(x)$ the Gaussian tail function (the probability that a standard normal variable exceeds $x$), and $Q_t$ the dimensionless Q-factor at which an ideal PAM-4 eye reaches the target SER. $\mathrm{OMA_{outer}}/(6\thinspace Q_t)$ is the noise standard deviation an ideal transmitter tolerates at the target SER (half the level spacing $\mathrm{OMA_{outer}}/3$, divided by $Q_t$). $\sigma_G / C_\text{eq}$ is the tolerated noise of this signal, referred back to the equalizer input. TDECQ is in dB.

An ideal, ISI-free transmitter gives 0 dB.

Graph node: `tdecq` with inputs `in` (optical, monitor) and `ref` (the transmitted symbols from the pattern source, `prbs-pattern.md`; PRBS13Q, PRBS15Q or SSPRQ). Options `ffe_taps` (default 5), `precursors`, `threshold_adjust` and `fiber_emulation`. The reference receiver, fiber emulation and equalizer are part of the measurement, as on a scope; they are not the link's own filter or FFE (an `ffe` node in front would equalize twice). The node reports the reference receiver's −3 dB frequency (`ref_rx_f3db`), the editor shows the chain on the node, and the node warns when `fiber_emulation` is on although its input has passed a real fiber (≥ about 2 m), which counts the channel twice. A measured scope waveform can be analyzed with the same function from Python (`measured-data.md`).

![Optical eye after the reference receiver and the 5-tap reference equalizer, with the two TDECQ time slices and the three fixed thresholds.](img/tdecq-eye.svg)

*Figure 1. What TDECQ looks at: the optical waveform after the reference receiver and the 5-tap reference FFE (reference link, 100 m). The two shaded time slices, each 0.04 UI wide at ±0.05 UI around the eye center, and the fixed thresholds P_ave and P_ave ± OMA/3. σ_G is the largest added Gaussian noise for which the SER in both slices stays ≤ 4.8 × 10⁻⁴. Here TDECQ = 3.26 dB. Generated by `scripts/make_figures.py`.*

## Assumptions & limits

The implementation follows the IEEE 802.3 method (121.8.5.3, with the histogram shift of D3.4) with the simplifications below. Validation V19 sizes each one against an independent implementation of the standard's text; together, Lightstone is 0.02–0.09 dB **conservative** (higher TDECQ) on the reference link from 0 to 150 m with and without jitter. It has not been compared with a commercial scope.

- **Taps.** The FFE taps are the constrained MMSE solution, not the taps that minimize TDECQ for the added noise (king_02_0217_smf). With the phase search, this costs 0.02–0.09 dB (most at 150 m, TDECQ ≈ 5.8 dB). The standard's wording is ambiguous between minimizing TDECQ and maximizing σ_G at the equalizer output; the second gives 0.04–0.05 dB more TDECQ on the same links.
- **Eye center.** Searched over the phase (see σ_G) instead of taking the mean crossing time and optionally shifting the histogram pair. A fixed crossing-based center with MMSE taps can be far off: +1.1 dB at 150 m, so the search matters for MMSE taps.
- **Histograms per symbol.** The pattern tells which level each sample belongs to. The standard's symbol-agnostic histograms give the same TDECQ while no sample lies beyond its threshold. When samples do (strong RIN, TDECQ far above any limit), Lightstone counts them as errors and reports a closed eye (`tdecq_db = None`), while the standard method returns a finite value (V19: 9.9 dB at RIN −135 dB/Hz, 100 m).
- **OMA_outer** is measured on the PRBS13Q waveform itself, which 121.8.4 allows. Before V19 it used mid-symbol values of settled runs; that gave 0.85–1.2 % less OMA and 0.10–0.13 dB less TDECQ. `oma_outer` can be given as an option (for example from a separate square-wave measurement).
- **Window sampling.** 16 times per 0.04 UI window, converged to ~0.003 dB. Fewer points matter: 3 points within ±1/64 UI changed TDECQ by up to 0.05 dB at 150 m.
- No scope noise $\sigma_S$ (the RMS noise of the measuring oscilloscope). Threshold adjustment is an option (default off, the fixed thresholds of Clause 121); its search is a coordinate search, not an exhaustive one.
- **Overshoot / undershoot and R_LM** are reported with every result (`amplitude`): overshoot at hit ratios 10⁻² (802.3cu) and 3 × 10⁻³ (proposed for 802.3db) is the level exceeded by that fraction of all samples of the reference-receiver waveform (before fiber emulation and equalizer), above $P_3$, relative to OMA_outer; undershoot likewise below $P_0$. $P_3$, $P_0$ as for OMA_outer; the inner levels for R_LM are the means at the eye centre (mean $P_\text{ave}$ crossing + 0.5 UI) of the middle symbols of runs of five equal symbols. The exact definitions of the standard have not been checked against its text; treat these as indicative.
- **Amplitude from the noise statistics** (`eq:eye-overshoot-gaussian`, `amplitude_method`). In a graph the TDECQ node knows the noiseless reference-receiver waveform $\mu_i$ and the exact Gaussian σ(t) of its RIN and drive noise $\sigma_i$ (signal-spec 5). The levels ($P_0$, $P_3$, the inner levels for R_LM) are then taken from $\mu$, and the overshoot level $X$ at hit ratio $h$ solves
$$\frac1N\sum_{i=1}^{N} Q\left(\frac{X - \mu_i}{\sigma_i}\right) = h,$$
where $N$ is the number of samples and $Q$ the Gaussian tail probability; the undershoot level likewise with the lower tail. These are the expected values of what the counting method measures on one realization, without its random error: on the V21 transmitter (RIN −136 dB/Hz) the counted R_LM of one realization scattered between 0.89 and 0.94 and the overshoot at 3 × 10⁻³ between 21.5 and 24.7 % over seven noise seeds; the Gaussian values are 0.938 and 22.9 % for every seed. TDECQ itself is still computed from the noisy waveform, as a scope does. `lightstone.tdecq` on a measured or given waveform has no noise statistics and counts (`amplitude_method` "counted").
- The node collects all light (lens-coupled reference receiver), regardless of a photodiode's `detector_radius` elsewhere in the graph. Receiver clock jitter is not included, as in the standard.

## Validation

- **V13**: TDECQ of an ideal PAM-4 signal is 0 dB (< 0.1 dB).
- Amplitude from noise statistics (`eye.rs`): on 400 000 samples with level-dependent Gaussian noise the analytic overshoot and undershoot at 10⁻² and 3 × 10⁻³ equal the counted ones within 0.2 % of the amplitude; without noise they are the quantile of the noiseless samples. The σ(t) of the TDECQ node matches the variance of its noise realization within 0.6 % (V21 transmitter).
- The `tdecq` node gives the same TDECQ as the analysis function applied to the lane's reference-receiver waveform (to 10⁻⁹ dB).
- More reference-receiver bandwidth limitation gives monotonically higher TDECQ.
- **V14b**: TDECQ at 53.125 GBd over worst-case OM4 agrees with TDECQ through the IEEE 802.3db fiber emulation filter (Table 167-12) within 0.15 dB with matched dispersion (docs/validation.md, Section 3). Both sides use this implementation; it checks the channel, not the TDECQ algorithm.
- `ffe_taps` (`tdecq.rs`, `tests/python/test_measured.py`): with 1 tap the tap is 1 and $C_\text{eq}$ = 0 dB; on an ISI-limited signal 1 tap gives more TDECQ than 5, and 9 taps no more than 5 (+0.02 dB); even counts are rejected. TDECQ of measured waveforms: `measured-data.md`.
- **V19** (`tests/python/test_v19_tdecq.py`): an independent TDECQ in `reference/lightstone_ref` (NumPy/SciPy), written from the standard's text: symbol-agnostic histograms, center from the mean crossing time with the 0.1 UI histogram pair shifted for minimum TDECQ, taps optimized for minimum TDECQ (Nelder–Mead), OMA_outer per 121.8.4, band-limited interpolation, and $C_\text{eq}$ from the noise autocorrelation at symbol lags instead of the frequency integral. No public IEEE reference code or waveforms exist to compare with.
  - Analytic: ISI-free PAM-4 with Gaussian noise of RMS $\sigma_s$ has $\mathrm{TDECQ} = 10\log_{10}\big(\sigma_\text{ideal}/\sqrt{\sigma_\text{ideal}^2 - \sigma_s^2}\big)$, $\sigma_\text{ideal} = \mathrm{OMA_{outer}}/(6Q_t)$. Both implementations agree within 0.02 dB for $\sigma_s/\sigma_\text{ideal}$ = 0 … 0.7.
  - Mechanics: with Lightstone's taps, phase and per-symbol histograms the oracle gives Lightstone's TDECQ within 0.02 dB (measured ≤ 0.011 dB), $C_\text{eq}$ within 10⁻⁶ dB, and the same OMA_outer.
  - Method: Lightstone minus the full standard method is +0.05 to +0.06 dB on the reference link at 32 samples/UI (0, 100, 150 m, RJ 0.01 UI); test bound −0.02 … +0.15 dB.
- Options (`tdecq.rs`, `tests/tx_fir_rlm.rs`, `test_measured.py`): `fiber_emulation` equals the same Gaussian applied to the waveform beforehand (10⁻⁹ dB) and raises TDECQ monotonically (b2b 0.33, 33.6 GHz 0.92, 18.0 GHz 2.48 dB on a filtered ideal signal); `precursors` places the largest tap at the configured index; `threshold_adjust` leaves equally spaced levels unchanged (< 0.05 dB) and lowers TDECQ for uneven levels (0.68 → 0.60 → 0.58 dB at 0 / 1 / 2 %), with the thresholds within the limit; R_LM of 0.75 levels measured as 0.749.
- Not done: comparison with measured TDECQ or a commercial scope (802.3db uses a 9-tap FFE; here the default is 5 taps, and `ffe_taps = 9` is possible).
