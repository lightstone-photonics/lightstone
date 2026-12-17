---
component: eml
title: EML (electro-absorption modulated laser)
validation: [V22, V23]
references: [ieee-802.3, devaux-chirp-1993, wedding-transfer-1994, ieee-802.3cu-smf-dispersion]
---

## What it models

An electro-absorption modulated laser (node kind `eml`), the usual transmitter of 100G-per-lane single-mode links (802.3 DR, FR, LR; CWDM4 at 1271–1331 nm). A DFB laser emits continuously with a narrow linewidth; an electro-absorption modulator on the same chip turns the drive from the driver (`driver.md`) into optical power with M equally spaced levels (4 for PAM-4, 2 for NRZ). The modulator's finite bandwidth rounds the transitions, the laser's relative intensity noise (RIN) adds power fluctuations, and the modulator's **chirp** (a small optical-frequency change that follows the power changes) interacts with the fiber's chromatic dispersion (`smf.md`).

Unlike a VCSEL (`vcsel.md`), the light is narrow-band and coherent over many symbols. Chromatic dispersion then acts on the optical field, not as a spread of power over a broad spectrum. Lightstone models this either with the small-signal chirp–dispersion transfer at the `power` level, or exactly with the complex envelope at the `field` level (graph setting; `smf.md`, `eq:smf-field`).

## Equations

**Power levels** as for the VCSEL (`eq:tx-levels`): $P_0 = 2\bar P/(ER+1)$, $P_{M-1} = 2\bar P\thinspace ER/(ER+1)$, equally spaced levels in between. Here $\bar P$ is the average optical power (W; set in dBm), $ER$ the linear outer extinction ratio (set in dB), $P_k$ the power of level $k$ (W) and $M$ the number of levels.

**Drive to power** (`eq:eml-response`): the normalized drive $d(t)$ (0 … 1) gives

$$P(t) = \max\mskip-3mu \Big(0,\ \mathcal{F}^{-1}\big\lbrace H_E(f)\thinspace\mathcal{F}\lbrace P_0 + (P_{M-1} - P_0)\thinspace d\rbrace(f)\big\rbrace(t)\Big),\qquad H_E(f) = \frac{1}{1 - (f/f_E)^2 + j\sqrt2\thinspace f/f_E}$$

Here $P(t)$ is the transmitted optical power (W), $t$ time (s), $\mathcal{F}$ and $\mathcal{F}^{-1}$ the Fourier transform and its inverse, $H_E(f)$ the modulator's intensity response at modulation frequency $f$ (Hz), a second-order Butterworth low-pass whose −3 dB frequency is the set bandwidth $f_E$ (Hz), and $j$ the imaginary unit. Drive noise (transmitter jitter) is carried through $(P_{M-1} - P_0)\thinspace H_E(f)$ as for the VCSEL.

**Chirp** (`eq:eml-chirp`): the instantaneous optical frequency follows the logarithmic derivative of the power,

$$\Delta\nu(t) = \frac{\alpha}{4\pi}\frac{d\thinspace\ln P(t)}{dt}$$

Here $\Delta\nu$ is the frequency deviation from the laser frequency (Hz) and $\alpha$ the dimensionless transient chirp factor of the modulator (typically −1 … +1 for EMLs; it depends on the bias). Adiabatic chirp, which directly modulated lasers also have, is not part of this model. The chirp acts only together with dispersion; its effect on the detected power is in `smf.md` (`eq:smf-chirp-dispersion`).

**RIN** (`eq:vcsel-rin`): Gaussian power noise with one-sided PSD $\mathrm{RIN}\cdot P(t)^2$, white up to half the sample rate, as for the VCSEL. Here $\mathrm{RIN}$ is the linear relative intensity noise (1/Hz; set in dB/Hz).

**Source properties** handed on with the optical signal: the wavelength $\lambda$ (m); a single Gaussian beam of waist $w$ (m) at the fiber facet (one transverse mode), whose overlap with the fiber mode gives the coupling (`connector.md`); linear polarization; the chirp factor; and the linewidth $\Delta\nu_L$ (Hz, FWHM), which enters only the optical spectrum and the coherence descriptor as an RMS-equivalent width (`eq:eml-linewidth`) $\sigma_\lambda = \lambda^2\Delta\nu_L/(2c)$, where $c$ is the speed of light (m/s). A 2 MHz line at 1310 nm is $1.1 \times 10^{-5}$ nm wide, so it broadens nothing.

## Assumptions & limits

- **Small-signal model at the `power` level.** Within 0.05 dB of TDECQ of the field model at 2 km in the O-band for any chirp, and up to 10 km without chirp; with strong chirp and long fiber it is wrong (too optimistic by up to several dB, V23). Use the `field` level for LR and chirped transmitters.
- Transient chirp only, with a constant $\alpha$; no adiabatic chirp, no thermal chirp, no dependence of $\alpha$ on the level.
- Linear modulator: the levels stay equally spaced (no EAM transfer-curve nonlinearity). Use the driver's `rlm` (`driver.md`) for level mismatch.
- No laser phase noise → intensity noise conversion by dispersion, no back-reflections (MPI). Noise is linearized around the signal also at the `field` level.
- RIN is white.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `p_avg_dbm` | $\bar P$ | dBm | 1 | −8 … 6 |
| `er_db` | $ER$ | dB | 5 | 3 … 10 |
| `eml.wavelength` | $\lambda$ | m | 1310 n | 1260 … 1625 n (CWDM4: 1271, 1291, 1311, 1331 n; C-band 1530 … 1565 n) |
| `eml.bandwidth` | $f_E$ | Hz | 40 G | 15 … 80 G |
| `eml.chirp_alpha` | $\alpha$ | — | 0 | −2 … 3 |
| `eml.rin_db_hz` | RIN | dB/Hz | −145 | −160 … −130 |
| `eml.linewidth` | $\Delta\nu_L$ | Hz | 2 M | 0 … 100 M |
| `rin_enabled` | — | — | true | — |
| `beam_radius` | $w$ | m | 4.6 µ | 2 … 8 µ (the G.652 mode field radius at 1310 nm is ≈ 4.6 µm) |
| `stokes` | — | — | [1, 1, 0, 0] (linear) | normalized Stokes vector |
| `seed` | — | — | from the node | RIN random stream |

## Validation

- **V22b** (`graph_tests.rs`, `single_mode`): with an EML into a fiber with the 802.3 worst-case dispersion, the detected power is exactly $T\thinspace(\cos\theta - \alpha\sin\theta)$ times the emitted power for $\alpha$ = 0, ±1, 2 and both signs of $D$ (< 10⁻¹², `smf.md`); the first notch is where the closed form puts it. Without dispersion the chirp has no effect.
- The modulator response has its −3 dB point at the set bandwidth (< 0.1 %); a 4.6 µm beam couples ≈ 99 % into the G.652 preset's LP01 mode.
- Levels, RIN and drive noise use the VCSEL's code (`vcsel.md`, V15).
- Not done: comparison with a measured EML (chirp, TDECQ after fiber); see `docs/validation.md`, V22.
