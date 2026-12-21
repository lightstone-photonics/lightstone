---
component: coherent_frontend
title: Coherent front end (90° hybrid, balanced photodiodes)
validation: [V28]
references: [seimetz-coherent-2009, ip-coherent-dsp-2008]
---

## What it models

The optical front end of an intradyne coherent receiver for one polarization (node kind `coherent_frontend`): a 90° optical hybrid, two balanced photodiode pairs and their transimpedance amplifiers, as in an integrated coherent receiver (ICR) module.

- **`sig`:** the received light, which must have passed a fiber.
- **`lo`:** the local oscillator, a `laser` (`laser.md`) tuned close to the signal.
- **Outputs:** the in-phase photocurrent `i` and the quadrature photocurrent `q`. Together they are the signal's complex field, translated to baseband by the LO.

The coherent DSP (`coherent-dsp.md`) takes `i` and `q`. The front end also attaches what it knows about the light to its outputs: the accumulated dispersion, the signal power, the ASE density and its noise. The DSP uses that information for ideal CD compensation and for the analytic SNR and OSNR in its report.

The combined `coherent_receiver` contains the same front end, with the LO given as parameters (`coherent-receiver.md`).

## Equations

**Channel** (`eq:coh-rx`). The signal field $E(t)$ of each coherent source (`laser.md`, `iq-modulator.md`) is propagated through the channel in the frequency domain, per mode bin and Jones vector $v$ of the received light:

$$\tilde E_s(f) = \tilde E(f)\thinspace e^{j\pi\lambda^2 f^2 DL/c}\thinspace e^{-j2\pi f\tau}\thinspace T(2\pi f)\thinspace v$$

$DL$ is the accumulated dispersion (s/m), $\tau$ the bin's relative delay and $T(\omega)$ the polarization transfer with PMD (`smf.md`), including polarization optics after the fiber. Fiber loss, amplifier gain and splitters scale $v$.

**LO.** The LO light at `lo` gives the LO field $E_{LO}(t)$ (its phase noise included), its polarization $\hat e_{LO}$ (a unit Jones vector, after any polarization elements between laser and front end), its power $P_{LO}$ and its frequency $\nu_{LO}$. The front end detects the signal component along $\hat e_{LO}$, $\hat e_{LO}^\dagger \tilde E_s$, at the frequency difference $\Delta f = \nu_s - \nu_{LO}$.

**90° hybrid** (`eq:coh-frontend`). The hybrid mixes signal $E_s$ and LO into four outputs:

$$\tfrac12(E_s + E_{LO}),\quad \tfrac12(E_s - E_{LO}),\quad \tfrac12(E_s + jE_{LO}),\quad \tfrac12(E_s - jE_{LO})$$

**Balanced detection.** Each pair of photodiodes (responsivity $R$) subtracts its two currents. With $|a + b|^2 - |a - b|^2 = 4\thinspace\mathrm{Re}(a b^*)$:

$$i_I = R\thinspace\mathrm{Re}\bigl(E_s E_{LO}^*\bigr), \qquad i_Q = R\thinspace\mathrm{Im}\bigl(E_s E_{LO}^*\bigr), \qquad i_I + j\thinspace i_Q = R\thinspace E_s E_{LO}^*$$

The subtraction cancels the direct-detection terms $|E_s|^2$ and $|E_{LO}|^2$ (and the LO's intensity noise). What remains is linear in the signal field, scaled by $R\sqrt{P_{LO}}$. A strong LO amplifies the signal above the electronics' noise, which is why coherent receivers reach the shot-noise limit.

**Noise** per quadrature, white, one-sided PSDs in A²/Hz:
- **LO shot noise:** each of the four photodiodes carries $R P_{LO}/4$. A balanced pair adds the shot noise of both diodes, $2q \cdot 2 \cdot R P_{LO}/4 = q R P_{LO}$.
- **Thermal noise:** $i_n^2$ (input-referred, per TIA).
- **ASE** from amplifiers ($S$ per polarization, from the amplifier, over its filter bandwidth) arrives as complex field noise along $\hat e_{LO}$. It beats with the LO like the signal, so it is in the field, not a separate current term. ASE–ASE and signal–ASE beat terms cancel in balanced detection and are left out.

**SNR.** In field units (current divided by $R\sqrt{P_{LO}}$) the noise density is

$$N_0 = \frac{q}{R} + \frac{i_n^2}{R^2 P_{LO}} + S$$

and with a receive filter of noise bandwidth $B_n = \int |H|^2 df$ ($B_n = R_s$ for the matched RRC) the SNR per symbol is $P_s/(N_0 B_n)$. Typical numbers:
- **Shot-noise limit:** $\mathrm{SNR} = R P_s/(q R_s)$, the photons per symbol times the quantum efficiency. For $P_s$ = −30 dBm, $R$ = 0.9 A/W and 32 GBd that is 22.4 dB.
- **Shot against thermal noise:** at the defaults (13 dBm LO, 15 pA/√Hz) thermal noise is 11 dB below the shot noise. The two are equal at $P_{LO} = i_n^2/(qR)$ = 1.9 dBm.
- **OSNR:** for one polarization of signal and ASE in both, $\mathrm{SNR} = \mathrm{OSNR}\cdot 2\cdot 12.5\thinspace\mathrm{GHz}/R_s$. At 32 GBd that is 1.1 dB below the OSNR in 0.1 nm.

**Outputs.** `i` and `q` are electrical currents in A. The waveform is $R E_s E_{LO}^*$ with ASE and electrical noise. The noise-free waveform without ASE is kept separately, so scopes and the electrical spectrum analyzer show signal and noise apart.

## Report

| Key | Meaning |
|---|---|
| `received_power_dbm` | signal power at `sig`, both polarizations |
| `power_along_lo_dbm` | the part along the LO polarization (what is detected) |
| `lo_power_dbm` | LO power at `lo` |
| `osnr_db` | OSNR in 0.1 nm (12.5 GHz) from the ASE density, if there is ASE |
| `signal_current_rms` | RMS signal current per quadrature, $R\sqrt{P_{LO} P_s/2}$ |
| `noise_psd` | electrical noise PSD per quadrature (shot + thermal), A²/Hz |
| `dl_ps_nm` | accumulated dispersion of the strongest signal |
| `frequency_difference` | signal minus LO frequency, Hz |

## Assumptions & limits

- **Single polarization.** Only the signal component along the LO polarization is detected; the orthogonal part is lost. Align the LO (its `stokes`, or a polarization controller) with the received polarization, or keep the fiber's polarization fixed. A dual-polarization front end (polarization-diverse hybrid, 2×2 MIMO in the DSP) is planned.
- **Ideal hybrid and detectors:** exact 90°, equal splitting, perfectly balanced photodiode pairs (infinite common-mode rejection), no skew between I and Q, unlimited bandwidth. The receive filter and the ADC are in the DSP.
- The LO's own delay to the front end is not modeled (its phase noise is used as emitted). The LO must be one `laser`'s light; other light at `lo` is ignored.
- Coherent sources more than half the sample rate from the LO are ignored, and so are IM/DD sources (VCSEL, EML) and pump light: they carry no field. ASE more than half the sample rate from the LO is ignored too.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `responsivity` | $R$ | A/W | 0.9 | > 0 |
| `noise_density` | $i_n$ | A/√Hz | 15 p | ≥ 0, per quadrature |
| `shot_noise` | — | — | true | LO shot noise |
| `thermal_noise` | — | — | true | |
| `seed` | — | — | 11 | noise realizations |

## Validation

- **C4** (`graph_tests.rs`, `coherent`; V28): laser (LO), front end and DSP reproduce the combined receiver: SNR, OSNR, analytic SNR, received power and compensated dispersion within 0.02 dB (and 0.02 ps/nm), the same bit errors, with ASE, shot and thermal noise, phase noise and a 300 MHz LO offset. The front-end information reaches the DSP through Bessel–Thomson filters on `i` and `q`.
- **C5:** two front ends on one DSP (`i` from one, `q` from the other) are refused.
- **C2** (combined receiver, same code): the measured SNR equals the analytic SNR from $N_0$ within 0.1 dB, and the counted BER equals the theory at that SNR.
- Python (`test_v28_coherent.py`): in the parts example the DSP reports the front end's OSNR, received power and dispersion; an LO orthogonal to the signal detects nothing (< −60 dBm along the LO); a +1 GHz LO offset is estimated within 5 MHz.
