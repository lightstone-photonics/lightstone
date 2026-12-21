---
component: coherent_dsp
title: Coherent DSP (constellation, BER)
validation: [V28]
references: [ip-coherent-dsp-2008, viterbi-viterbi-1983, pfau-bps-2009, proakis-digital-communications, seimetz-coherent-2009]
---

## What it models

The digital signal processing of a single-polarization coherent receiver (node kind `coherent_dsp`). It plays the role of the ADC and the DSP ASIC of a coherent transponder:

- **Inputs:** the in-phase and quadrature photocurrents of a coherent front end at `i` and `q` (`coherent-frontend.md`), and the transmitted symbols at `ref` (from the QAM source, `qam-source.md`), for error counting.
- **Processing:** it undoes chromatic dispersion, the frequency offset between the lasers and the carrier phase, finds the symbol timing, equalizes and decides the symbols.
- **Result:** the constellation, SER and BER, SNR and EVM, and the BER that Gaussian noise of that SNR would give.

The combined `coherent_receiver` runs the same DSP (`coherent-receiver.md`).

## Equations

The DSP works on the complex current $r(t) = i_I(t) + j\thinspace i_Q(t)$ on the simulation grid (ideal ADC, $f_s$ = samples per symbol × $R_s$). If the front end's information is present, $r$ is first divided by $R\sqrt{P_{LO}}$ to field units ($\sqrt{\mathrm W}$). The steps, in order:

**1. Chromatic-dispersion compensation.** One frequency-domain filter, the inverse of the fiber's dispersion:

$$\tilde r(f) \leftarrow \tilde r(f)\thinspace e^{-j\pi\lambda^2 f^2 DL/c}$$

- **Ideal** (default): $DL$ is the accumulated dispersion of the strongest received signal, reported by the front end. It includes every fiber and dispersion element on the way.
- **A value** in ps/nm (`cd_compensation_ps_nm`), e.g. a fixed compensator, or 0 for off.

Without dispersion compensation, 1397 ps/nm (80 km at 1550 nm) spreads each symbol over $DL\cdot\Delta\lambda$ ≈ 390 ps, about 13 symbols at 32 GBd ($\Delta\lambda$ = 0.28 nm for the signal's width $(1 + \beta)R_s$), and the BER is about 0.5.

**2. Frequency-offset estimation.** QPSK symbols raised to the 4th power lose their modulation ($(\pm1 \pm j)^4 = -4$), which leaves a tone at $4\Delta f$. The DSP low-pass weights the spectrum by $\max(0, 1 - |f|/R_s)$, takes $r^4$ and finds the largest spectral line within $\pm R_s/2$:

$$\hat{\Delta f} = \tfrac14 \arg\max_{|f| \le R_s/2} \bigl|\mathcal F\lbrace r^4\rbrace(f)\bigr|$$

then removes it, $r(t) \leftarrow r(t)\thinspace e^{-j2\pi\hat{\Delta f}t}$, before the receive filter. 16-QAM has the same 4-fold symmetry, so the same estimator works, with more self-noise.
- **Range:** $|\Delta f| < R_s/8$, i.e. ±4 GHz at 32 GBd. A larger offset is estimated modulo $R_s/4$: tune the LO closer.
- **Resolution:** one FFT bin of $r^4$ is $R_s/N$ for $N$ symbols, so $\hat{\Delta f}$ is within $\pm R_s/(8N)$, 0.5 MHz for 8191 symbols at 32 GBd. The residual is a slow phase ramp, which step 5 follows.
- Rejected refinements: parabolic interpolation of the peak (biased at zero offset), and a fine estimate from the phase steps of $r^4$ (the modulation self-noise adds up over $N$ symbols).

**3. Receive filter.** The matched root-raised cosine of roll-off $\beta$ (`matched_filter`, the transmitter's pulse; `iq-dac.md`), or a 4th-order Bessel–Thomson with −3 dB at `f3db_rel` × $R_s$. Its noise bandwidth $B_n = \int|H|^2 df$ enters the analytic SNR ($B_n = R_s$ for the RRC).

**4. Timing and alignment.**
- **Timing:** the sampling delay $\tau$ is chosen to maximize the mean power of the symbol-spaced samples, $\sum_k |r(kT + \tau)|^2$. The DSP first tests the integer sample offsets, then refines within ±1 sample by golden-section search. Fractional delays are applied as a phase ramp $e^{j2\pi f\tau}$ in the frequency domain.
- **Symbol alignment:** the circular cross-correlation $|\sum_k y_{k+m} x_k^*|$ with the reference symbols $x$ gives the shift $m$. Its magnitude does not depend on the carrier phase.
- **Normalization:** the samples are scaled to unit mean power.

**5. Carrier phase recovery** (`cpr`). The phase is estimated per symbol $k$ from the $W + 1$ symbols $k - W/2 \dots k + W/2$ (`cpr_window` = $W$):
- **Viterbi–Viterbi** (QPSK): the 4th power removes the modulation,
  $$\hat\theta_k = \tfrac14 \arg\Bigl(-\sum_{|j| \le W/2} y_{k+j}^4\Bigr)$$
- **Blind phase search** (16-QAM; Pfau et al. 2009): rotate by $B$ test phases $\phi_b$ in $[-\pi/4, \pi/4)$ (`bps_phases` = $B$), decide each rotated symbol, and keep the test phase with the least squared distance to the decisions, summed over the window.
- **Auto** (default): Viterbi–Viterbi for QPSK, blind phase search for 16-QAM. **Off:** one constant phase for the whole block.

Both estimates are ambiguous by $\pi/2$ (the constellation's symmetry). They are unwrapped from symbol to symbol in steps of $\pi/2$, and $y_k \leftarrow y_k e^{-j\hat\theta_k}$.

**6. π/2 ambiguity.** The one remaining rotation by a multiple of $\pi/2$ is chosen data-aided: the one with the largest $\mathrm{Re}\sum_k y_k x_k^*$. A real receiver uses pilot symbols or differential coding for this.

**7. Equalizer.** A complex feed-forward equalizer with $L$ taps (`ffe_taps`), centre tap at $L/2$, fitted by least squares to the known symbols:

$$w = \arg\min_w \sum_k \Bigl|\sum_j w_j\thinspace y_{k+L/2-j} - x_k\Bigr|^2$$

It is solved from the normal equations by Gaussian elimination. The equalizer removes linear intersymbol interference: the transmitter's bandwidth, residual dispersion and a residual timing error. The least-squares solution is an MMSE solution and shrinks the constellation by $\mathrm{SNR}/(1+\mathrm{SNR})$. So the output $z$ is rescaled by $g = \sum z_k x_k^* / \sum |x_k|^2$ to be unbiased. Without this rescale the SNR read 0.35 dB high and 16-QAM decisions got worse.

**8. Decisions and metrics.** Each $z_k$ is decided to the nearest constellation point (`qam-source.md`).
- **SER and BER:** counted, with Gray mapping (bit errors from the XOR of the decided and sent symbol).
- **SNR (data-aided):** $\mathrm{SNR} = E_s/\langle |z_k - x_k|^2\rangle$. **EVM** $= 1/\sqrt{\mathrm{SNR}}$ (RMS, relative to the mean symbol energy).
- **BER from the SNR** for Gaussian noise: QPSK $Q(\sqrt{\mathrm{SNR}})$; 16-QAM $\tfrac34 Q(\sqrt{\mathrm{SNR}/5}) + \tfrac12 Q(3\sqrt{\mathrm{SNR}/5}) - \tfrac14 Q(5\sqrt{\mathrm{SNR}/5})$.
- **Analytic SNR of the noise** (with front-end information): $P_s/(N_0 B_n)$, $N_0$ from shot, thermal and ASE noise (`coherent-frontend.md`).
- **Constellation:** a 160 × 160 density map of $z$ over ±1.5 (unit mean energy).

## What limits the SNR

Measured on the example `coherent-32gbd` (QPSK, 80 km, EDFA; the DSP is the same in both examples). The ASE and receiver noise alone allow 37.0 dB:
- **No phase noise, ideal transmitter:** the measured SNR equals the analytic 37.0 dB, for QPSK and 16-QAM. The DSP itself costs nothing measurable.
- **LO phase noise, 100 kHz:** QPSK 36.0 dB, 16-QAM 33.5 dB. For 16-QAM most of the loss is the blind phase search's step of $(\pi/2)/B$: its quantization error has the variance $(\pi/2B)^2/12$, an SNR ceiling of 37 dB at $B$ = 32, and the phase noise makes it count. 16, 32, 64 and 128 test phases give 30.1, 33.5, 35.2 and 35.8 dB.
- **Equalizer:** with 1 tap (gain only) QPSK has 26.3 dB, with 7 taps 32.6 dB and with 15 taps 32.6 dB. The 25 GHz transmitter bandwidth causes intersymbol interference that a few taps remove.
- **CPR window:** a longer window averages the noise better, a shorter one follows the phase noise better. At 100 kHz per laser, QPSK has 33.2 dB at $W$ = 8, 32.6 dB at 32 and 30.5 dB at 128. At 1 MHz per laser: 30.7, 28.3 and 23.3 dB at 8, 32 and 128. At 5 MHz a window of 64 loses the phase (cycle slips, SNR ≈ 0 dB), while 8 still gives 26.2 dB.

## Report

The report has the kind `coherent`, the same as the combined receiver's: `format`, `symbols`, `ser`, `ber`, `bit_errors`, `snr_db`, `evm_percent`, `ber_from_snr`, `snr_noise_db`, `osnr_db`, `received_power_dbm`, `lo_power_dbm`, `cd_compensated_ps_nm`, `frequency_offset_estimate` (Hz), `sample_delay_samples`, `taps` (complex equalizer taps), `density`, `density_bins`, `density_extent` and `constellation` (the ideal points).

## Assumptions & limits

- **Front-end information.** `i` and `q` must come from one coherent front end, directly or through linear electrical blocks (filters), which keep the information. Without it (e.g. after a nonlinear block), ideal CD compensation is not possible: the DSP warns and compensates 0 ps/nm unless a value is set, and `snr_noise_db`, `osnr_db`, `received_power_dbm` and `lo_power_dbm` are empty. `i` and `q` from two different front ends are refused.
- **Wiring.** Swapping `i` and `q` conjugates the signal ($q + ji = j\thinspace\overline{(i + jq)}$). The dispersion then has the wrong sign for the compensation and the constellation is mirrored, which the DSP does not detect. Skew between `i` and `q` (e.g. a filter in only one branch) costs SNR: in test C4 a 6 × baud Bessel–Thomson in the `q` branch alone cost 1 dB, because of its group delay.
- **Ideal ADC:** sampling at the simulation rate, no quantization, no clock jitter, no ADC bandwidth (use a filter before the DSP).
- **Ideal estimation of the dispersion:** real receivers estimate CD blindly (e.g. by scanning). The equalizer and the π/2 fix are data-aided, trained on the whole block with the known symbols. They show what a converged receiver reaches, not an acquisition process. The FFE's few taps barely bias the SNR estimate at 8191 symbols.
- **Counting floor:** BER below about 10/(bits per run) is not countable. Use `ber_from_snr` there, which assumes Gaussian noise. That is not valid for strong phase noise or modulator compression, where the counted BER can be twice the estimate or more (`coherent-transmitter.md`).
- Single polarization. Dual polarization (2×2 CMA/MIMO, PMD tracking) is planned.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `matched_filter` | — | — | true | false: Bessel–Thomson |
| `rolloff` | $\beta$ | — | 0.1 | 0 … 1, as the transmitter |
| `f3db_rel` | — | × baud | 0.7 | > 0 (Bessel–Thomson only) |
| `cd_compensation_ps_nm` | $DL$ | ps/nm | ideal | a value, 0 = off |
| `frequency_recovery` | — | — | true | |
| `cpr` | — | — | `auto` | `viterbi_viterbi`, `blind_phase_search`, `off` |
| `cpr_window` | $W$ | symbols | 32 | ≥ 1 |
| `bps_phases` | $B$ | — | 32 | ≥ 4 |
| `ffe_taps` | $L$ | — | 7 | 1 … 63 |

## Validation

V28 (`graph_tests.rs`, `coherent`; the combined receiver runs the same DSP):
- **C1:** noise-free back to back and after 80 km, QPSK and 16-QAM: EVM < 10⁻³ %, no errors. Without CD compensation the BER is above 0.1.
- **C2:** with ASE, shot and thermal noise the measured SNR equals the analytic SNR within 0.1 dB, and the counted BER the theoretical BER at that SNR within the statistical error (QPSK at 11 dB, 16-QAM at 18 dB).
- **C3:** a 1 GHz LO offset is estimated within 5 MHz and costs < 0.4 dB; phase recovery beats a fixed phase by more than 3 dB at 1 MHz linewidth.
- **C4:** the DSP fed by the parts reproduces the combined receiver within 0.02 dB, with the same bit errors.
- **C5:** noise-free parts with 16-QAM are error-free and compensate the fiber's 1312 ps/nm; `i` and `q` from two front ends are refused.
- The algorithms follow the cited literature. They have not been compared with a measured transceiver.
