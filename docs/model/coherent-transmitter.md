---
component: coherent_transmitter
title: Coherent transmitter (laser and IQ modulator)
validation: [V28, V32]
references: [seimetz-coherent-2009, ip-coherent-dsp-2008]
---

## What it models

A coherent transmitter in one node (node kind `coherent_transmitter`): a narrow-linewidth CW laser, a DAC with driver and a nested Mach–Zehnder IQ modulator. The data from a QAM source (`qam-source.md`) sets the in-phase and quadrature components of the optical field, so phase and amplitude both carry information. The output is the optical **field**, not just a power. Fibers, polarization optics, PMD and amplifiers act on that field, and a coherent receiver detects it (`coherent-receiver.md`, or `coherent-frontend.md` + `coherent-dsp.md`).

The same transmitter can be built from its parts, with the same model:

| Part | Kind | Doc |
|---|---|---|
| laser | `laser` | `laser.md` |
| DAC and driver | `iq_dac` | `iq-dac.md` |
| IQ modulator | `iq_modulator` | `iq-modulator.md` |

There is one difference between the two. The combined node is set to an average output power $\bar P$. The parts have a laser power, an insertion loss and the modulator's modulation loss, as a real transmitter (example `coherent-parts-32gbd`).

## Equations

**Drive** (`eq:coh-tx`, details in `iq-dac.md`). Per axis the Gray-coded symbol index sets a level $d \in [-1, 1]$ (QPSK ±1; 16-QAM ±1, ±1/3). The levels are shaped either by root-raised-cosine pulses of roll-off $\beta$ (Nyquist pulses, no intersymbol interference after the matched filter) or as rectangular symbols. Both then pass a 4th-order Bessel–Thomson response of −3 dB bandwidth $f_m$, for the DAC, driver and modulator together.

**Modulator** (`eq:iq-mzm`, details in `iq-modulator.md`). Each child MZM, biased at its null, has the field transmission $\sin(\tfrac{\pi}{2} V/V_\pi)$. With the drive $V = d\thinspace V_{pp}/2$ and the drive swing

$$x = \frac{V_{pp}}{2V_\pi}$$

it gives $\sin(\tfrac{\pi}{2} x d)$. Here it is normalized to 1 at the outer level, $f(d) = \sin(\tfrac{\pi}{2} x d)/\sin(\tfrac{\pi}{2} x)$. For $x \to 0$ it is linear, $f(d) = d$. At $x = 1$ the outer levels reach full transmission. The two MZMs are combined in quadrature:

$$E(t) = A\thinspace\bigl[f(d_I(t)) + j\thinspace f(d_Q(t))\bigr]\thinspace e^{j\varphi(t)}$$

**Laser phase noise** (`eq:laser-field`, details in `laser.md`). $\varphi$ is a Wiener process, $\varphi_{k+1} - \varphi_k \sim \mathcal N(0, 2\pi\Delta\nu/f_s)$, for the linewidth $\Delta\nu$ (FWHM). It is made periodic on the simulation grid by subtracting the linear trend (a Brownian bridge).

**Power.** $A$ sets the average power, $\langle |E|^2\rangle = \bar P$.

**Dual polarization** (`eq:coh-dp`). With a dual-polarization QAM source the transmitter has two IQ modulators fed by one laser (the same phase noise) and a polarization beam combiner: X carries the source's X symbols along `stokes`, Y its Y symbols along the orthogonal polarization, each with half the launch power. They travel as two signals of the same transmitter node and are separated again by the receiver's 2×2 MIMO equalizer (`coherent-receiver.md`). DP-QPSK at 32 GBd carries 128 Gb/s, DP-16-QAM 256 Gb/s.

## What the transmitter costs

Measured in the example `coherent-32gbd` (32 GBd, 80 km, EDFA, OSNR 38.1 dB). ASE and receiver noise alone allow an SNR of 37.0 dB. The LO's 100 kHz is present in all cases.

| Transmitter | QPSK SNR | 16-QAM SNR |
|---|---|---|
| ideal (linear, unlimited bandwidth, no phase noise) | 36.0 dB | 33.5 dB |
| only the 25 GHz bandwidth | 35.7 dB | 33.3 dB |
| only the 100 kHz phase noise | 35.2 dB | 33.2 dB |
| only the drive swing $x = 0.3$ | 32.3 dB | 31.6 dB |
| default (all three) | 32.6 dB | 31.6 dB |

The equalizer removes most of the bandwidth limit (`coherent-dsp.md`). The drive swing compresses the RRC overshoots between the symbols (and for 16-QAM the outer levels). That is nonlinear intersymbol interference, which a linear equalizer cannot undo, and it dominates at the default swing. The default is slightly better than the swing alone, probably because the bandwidth limit smooths the overshoots before the sine compresses them (not checked further). For a cleaner constellation lower `drive_swing`. In the parts the same trade-off appears as modulation loss against linearity (`iq-modulator.md`).

## Assumptions & limits

- **Single polarization:** the emitted state is `stokes`, linear H by default.
- **Ideal components:** no IQ imbalance or skew, no modulator bias drift, infinite extinction ratio, no DAC quantization, no laser intensity noise.
- **OSA display:** the OSA shows a Gaussian line of RMS width 0.4 × the symbol rate, not the exact modulated spectrum.
- **IM/DD detection:** a photodiode after this transmitter detects $|E|^2$ with the power model (dispersion acting on the power), which is not exact for a field-modulated source. Use the coherent receiver.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `p_avg_dbm` | $\bar P$ | dBm | 0 | any |
| `wavelength` | $\lambda$ | m | 1550 n | 1000 … 1700 n |
| `linewidth` | $\Delta\nu$ | Hz | 100 k | ≥ 0 |
| `bandwidth` | $f_m$ | Hz | 25 G | > 0 |
| `drive_swing` | $x = V_{pp}/(2V_\pi)$ | — | 0.3 | 0 … 1.9 (0 = linear, 1 = full transmission) |
| `pulse` | — | — | `rrc` | `rrc`, `nrz` |
| `rolloff` | $\beta$ | — | 0.1 | 0 … 1 |
| `bias_error_i`, `bias_error_q`, `bias_error_quad` | $\varepsilon$ | $V_\pi$ | 0 | −2 … 2; static bias errors as in `iq-modulator.md` (`eq:iq-bias`); ignored for drive swing 0 |
| `stokes` | — | — | [1, 1, 0, 0] | polarization state, S₀ > 0 |
| `seed` | — | — | 7 | phase-noise realization |

Earlier versions of this doc called $x$ "$V_{pp}/V_\pi$". The model was always $\sin(\tfrac{\pi}{2}xd)$, which is $V_{pp}/(2V_\pi)$ for the usual definition of $V_\pi$ (null to full transmission).

## Validation

V28 (`graph_tests.rs`, `coherent`):
- **C1:** with a linear modulator, unlimited bandwidth and no phase noise, the receiver recovers the constellation exactly (EVM < 10⁻³ %), back to back and after 80 km with ideal CD compensation.
- **C3:** the SNR falls with the linewidth (0, 1, 10 MHz).
- **C4:** laser + IQ DAC + IQ modulator give the same receiver result as this node within 0.02 dB SNR and the same bit errors (drive swing 0.4, 1 MHz linewidth, same launch power).
- Not compared with a measured transmitter.
