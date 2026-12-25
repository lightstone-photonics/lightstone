---
component: coherent_receiver
title: Coherent receiver with DSP
validation: [V28, V32]
references: [seimetz-coherent-2009, ip-coherent-dsp-2008, viterbi-viterbi-1983, pfau-bps-2009, proakis-digital-communications, godard-cma-1980, kikuchi-pdm-2008, savory-dsp-2010]
---

## What it models

An intradyne coherent receiver for one polarization in one node (node kind `coherent_receiver`): a local oscillator (LO) laser, the optical front end and the digital signal processing. Input `in` takes the optical signal and `ref` the transmitted symbols, for error counting.
- **LO and front end:** a 90° hybrid and two balanced photodiode pairs mix the signal with the LO and give the in-phase and quadrature currents.
- **DSP:** undoes chromatic dispersion, frequency offset and the carrier phase, finds the timing, equalizes and decides the symbols.

The result is the constellation and the error rates.

The same receiver can be built from its parts, with the same model:

| Part | Kind | Doc |
|---|---|---|
| LO laser | `laser` | `laser.md` |
| 90° hybrid, balanced photodiodes, TIAs | `coherent_frontend` | `coherent-frontend.md` |
| DSP | `coherent_dsp` | `coherent-dsp.md` |

The parts docs give the derivations, typical numbers and failure modes in detail. This page summarizes them.

## Equations

**Received field** (`eq:coh-rx`). Per mode bin and Jones vector $v$ of the received light:

$$\tilde E_s(f) = \tilde E(f)\thinspace e^{j\pi\lambda^2 f^2 DL/c}\thinspace e^{-j2\pi f\tau}\thinspace T(2\pi f)\thinspace v$$

$DL$ is the accumulated dispersion, $\tau$ the bin delay and $T$ the polarization transfer with PMD (`smf.md`). The receiver takes the component along the LO polarization $\hat e_{LO}$.

**LO.** Field $E_{LO} = \sqrt{P_{LO}}\thinspace e^{j\varphi_{LO}(t)}$ at the frequency $c/\lambda_{LO} + f_{off}$, with Wiener phase noise of linewidth $\Delta\nu_{LO}$ (`laser.md`).

**Detection** (`eq:coh-frontend`). Balanced detection after the 90° hybrid gives

$$i_I + j\thinspace i_Q = R\thinspace(\hat e_{LO}^\dagger E_s)\thinspace E_{LO}^* + n$$

The beat is at the frequency difference $\Delta f = c/\lambda_s - (c/\lambda_{LO} + f_{off})$. The noise $n$ per quadrature has three parts:
- LO shot noise, one-sided PSD $q R P_{LO}$ (four photodiodes, each with $P_{LO}/4$);
- thermal noise $i_n^2$;
- ASE from amplifiers as complex field noise of density $S$ per polarization over the amplifier's filter bandwidth. It beats with the LO like the signal.

In field units the noise density is $N_0 = q/R + i_n^2/(R^2 P_{LO}) + S$ (`coherent-frontend.md`).

**DSP** (details, measured trade-offs and limits in `coherent-dsp.md`), in this order:
1. **Chromatic dispersion compensation:** $e^{-j\pi\lambda^2 f^2 DL/c}$, with the accumulated $DL$ of the received light (ideal estimation) or a given value.
2. **Frequency offset:** the peak of the spectrum of $r^4$ within $\pm R_s/2$ gives $4\Delta f$ (range $|\Delta f| < R_s/8$). It is removed before the receive filter. The residual, below the resolution $R_s/(8N)$, is tracked by step 5.
3. **Receive filter:** a matched root-raised cosine (roll-off $\beta$) or a Bessel–Thomson.
4. **Timing and alignment:** the fractional delay with the largest power of the symbol-spaced samples (golden-section search), and the symbol alignment by cross-correlation with the reference.
5. **Carrier phase recovery** over a window of $W$ symbols, unwrapped in steps of $\pi/2$:
   - Viterbi–Viterbi for QPSK: $\hat\theta_k = \tfrac14\arg\bigl(-\sum_{|j|\le W/2} y_{k+j}^4\bigr)$;
   - blind phase search for 16-QAM: the test phase of the least squared distance to the decided points, summed over the window.
6. **Phase ambiguity:** the remaining multiple of $\pi/2$ is resolved with the reference (as pilots or differential coding would).
7. **Equalizer:** a complex least-squares feed-forward equalizer of `ffe_taps` taps, rescaled so that the constellation is unbiased.

**Metrics:**
- **SNR and EVM:** SNR $= E_s/\langle|z - x|^2\rangle$ (data-aided), EVM $= 1/\sqrt{\mathrm{SNR}}$.
- **Error rates:** counted SER and BER (Gray mapping), and the BER for Gaussian noise at that SNR:
  - QPSK: $Q(\sqrt{\mathrm{SNR}})$;
  - 16-QAM: $\tfrac34 Q(\sqrt{\mathrm{SNR}/5}) + \tfrac12 Q(3\sqrt{\mathrm{SNR}/5}) - \tfrac14 Q(5\sqrt{\mathrm{SNR}/5})$.
- **Analytic SNR of the noise alone:** $P_s/(N_0 B_n)$, with $B_n = \int|H|^2 df$ and $P_s$ the signal power along the LO polarization.
- **OSNR** when ASE is present: $P_s/(2 S\cdot 12.5\thinspace\mathrm{GHz})$, with $P_s$ the total signal power. For one polarization, $\mathrm{SNR} = 2\cdot 12.5\thinspace\mathrm{GHz}\cdot\mathrm{OSNR}/R_s$.
- **Constellation density** of the equalized symbols.

**Dual polarization** (`eq:coh-mimo`). With a dual-polarization source (`qam_source`, `dual_polarization`) the receiver is polarization-diverse: a polarization beam splitter divides the signal along the LO's polarization X and the orthogonal Y, the LO is split equally into two 90° hybrids, and each branch has its own balanced photodiodes and noise. Both branches get CD compensation and the receive filter; frequency offset and timing are estimated from both. The fiber has rotated and mixed the transmitted X and Y (and PMD makes the mixing frequency dependent), so a 2×2 MIMO equalizer of T-spaced FIR filters $h_{oi}$ (input $i$, output $o$, `mimo_taps` each) unmixes them:

$$y_o[k] = \sum_{i\in\lbrace x,y\rbrace}\sum_j h_{oi}[j]\thinspace u_i[k - j], \qquad h_{oi}[j] \leftarrow h_{oi}[j] - \mu\thinspace\varepsilon_o[k]\thinspace u_i^*[k - j]$$

The error is blind: for QPSK the constant-modulus algorithm (CMA, Godard 1980), $\varepsilon_o = y_o(\lvert y_o\rvert^2 - R^2)$ with $R^2 = E\lvert a\rvert^4/E\lvert a\rvert^2$; for 16-QAM CMA in the first pass, then the radius-directed equalizer (RDE) with $R$ the nearest of the three ring radii. The taps start as the identity and adapt with step μ (`mimo_step`) over the periodic sequence `mimo_passes` times; the error per block of 64 symbols is reported as the convergence curve. If both outputs converge to the same polarization (the CMA singularity), Y restarts as the orthogonal complement of X ($h_{yx} = -\tilde h_{xy}^*$, $h_{yy} = \tilde h_{xx}^*$, time-reversed) and adapts again. Carrier phase recovery then runs per output. Which output carries the transmitted X is found data-aided (as with pilot symbols), together with the alignment in time; the MIMO may have swapped them. The report gives BER and SNR per polarization and in total, the constellations of both, the taps and the convergence.

## Typical results

The example `coherent-32gbd`, 32 GBd over 80 km with an EDFA preamplifier:
- **QPSK:** SNR 32.6 dB, OSNR 38.1 dB, no errors.
- **16-QAM:** 31.6 dB. With 20 dB more loss before the amplifier, 16-QAM has BER 9.2 × 10⁻⁴ while QPSK is still error-free.
- **Without CD compensation:** BER 0.49.

ASE and receiver noise alone would allow 37.0 dB. The gap comes from the transmitter, mostly the modulator's compression (`coherent-transmitter.md`), and from the lasers' phase noise (`coherent-dsp.md`).

## Assumptions & limits

- **Single polarization** (a single-polarization source): the receiver detects only the signal component along its LO polarization. Use a polarization controller, or keep the fiber's polarization fixed.
- **Dual polarization:** T-spaced MIMO (real receivers often use 2 samples per symbol), adapted over repeated passes of the periodic pattern (a static channel; no tracking of a polarization that changes in time). The X/Y assignment uses the known symbols. Only in the combined `coherent_receiver`; the separate front end and DSP are single-polarization (the DSP refuses a dual-polarization reference). No polarization-dependent loss.
- **Idealized DSP:** an ideal ADC (no quantization, sampling at the simulation rate) and ideal CD estimation. The equalizer is fitted on the received data with the known symbols (a trained equalizer); its few taps barely bias the SNR.
- **Ignored light:** coherent sources more than half the sample rate away from the LO, IM/DD sources (VCSEL, EML) and pump light.
- **Counting floor:** BER below about 10/(bits per run) is not countable. Use the BER from the SNR there, which assumes Gaussian noise (not valid for strong phase noise or modulator compression). With the default transmitter at OSNR 19 dB, the counted 16-QAM BER is about twice the Gaussian estimate.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `lo_power_dbm` | $P_{LO}$ | dBm | 13 | any |
| `lo_wavelength` | $\lambda_{LO}$ | m | 1550 n | |
| `lo_frequency_offset` | $f_{off}$ | Hz | 0 | |
| `lo_linewidth` | $\Delta\nu_{LO}$ | Hz | 100 k | ≥ 0 |
| `lo_stokes` | $\hat e_{LO}$ | — | [1, 1, 0, 0] | LO polarization |
| `responsivity` | $R$ | A/W | 0.9 | > 0 |
| `noise_density` | $i_n$ | A/√Hz | 15 p | per quadrature |
| `shot_noise`, `thermal_noise` | — | — | true | |
| `matched_filter`, `rolloff` | $\beta$ | — | true, 0.1 | else Bessel–Thomson at `f3db_rel` × baud |
| `f3db_rel` | — | × baud | 0.7 | > 0 |
| `cd_compensation_ps_nm` | — | ps/nm | ideal | a value (0 = off) |
| `frequency_recovery` | — | — | true | |
| `cpr` | — | — | `auto` | `viterbi_viterbi`, `blind_phase_search`, `off` |
| `cpr_window`, `bps_phases` | $W$, $B$ | symbols, — | 32, 32 | ≥ 1, ≥ 4 |
| `ffe_taps` | — | — | 7 | 1 … 63 |
| `mimo_taps` | — | — | 11 | 1 … 63 (dual polarization) |
| `mimo_step` | μ | — | 10⁻³ | 0 … 0.1 |
| `mimo_passes` | — | — | 3 | 1 … 20 |
| `seed` | — | — | 11 | noise and LO phase-noise realizations |

The front-end parameters (`responsivity` … `thermal_noise`, `seed`) are those of `coherent_frontend`, and the DSP parameters (`matched_filter` … `ffe_taps`) those of `coherent_dsp`.

## Validation

V28 (`graph_tests.rs`, `coherent`):
- **C1:** noise-free, back to back and after 80 km with ideal CD compensation, QPSK and 16-QAM: EVM < 10⁻³ %. Without CD compensation the BER is above 0.1. The compensated dispersion equals $S_0/4\cdot(\lambda - \lambda_0^4/\lambda^3)\cdot L$.
- **C2:** ASE-limited (EDFA preamplifier), ideal transmitter, 65 536 symbols:
  - the measured SNR equals the analytic SNR of ASE, shot and thermal noise within 0.1 dB;
  - the counted BER equals the theoretical BER at the analytic SNR within the statistical error, for QPSK at 11 dB and 16-QAM at 18 dB;
  - without receiver noise the SNR follows $2\cdot 12.5\thinspace\mathrm{GHz}\cdot\mathrm{OSNR}/R_s$ within 0.15 dB.
- **C3:** a 1 GHz LO offset is estimated within 5 MHz and costs < 0.4 dB at 37 dB SNR. Phase noise of 1 and 10 MHz linewidth lowers the SNR, and phase recovery beats a fixed phase by > 3 dB at 1 MHz.
- **C4:** laser + front end + DSP reproduce this node within 0.02 dB with the same bit errors.
- **V32** dual polarization (`graph_tests.rs`, `dual_polarization`; `nonlinear.rs`):
  - **D1:** DP-QPSK and DP-16-QAM over 80 km: both polarizations error-free, SNR > 25 dB.
  - **D2:** random fiber rotations and PMD (mean DGD 4.5 ps, three fibers): the MIMO separates the polarizations, error-free, SNR > 20 dB; the convergence falls by more than 10 dB. On one of them (seed 5) a single-polarization receiver on the same light reads −4 dB SNR, and a 1-tap MIMO 21 dB against 31.7 dB with 11 taps (the PMD needs taps).
  - **D3:** X sent along the LO's Y: the assignment undoes the swap, error-free.
  - **D4:** ASE-limited DP-16-QAM: SNR 3.0 ± 0.5 dB below single polarization at the same launch power (half the power per polarization); the counted BER follows the Gaussian theory of the measured SNR within a factor 2.
  - **D5:** the separate coherent DSP refuses a dual-polarization reference.
  - **D6 / X4:** through the nonlinear fiber both polarizations share one field (Manakov): without dispersion each gets the phase −γ(|A_x|² + |A_y|²)L_eff exactly (10⁻⁹); DP-QPSK at −2 dBm changes by < 0.2 dB, at +12 dBm loses > 3 dB.
- Not compared with a measured transceiver.
