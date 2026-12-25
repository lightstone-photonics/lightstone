---
component: smf
title: Single-mode fiber (G.652)
validation: [V22, V23, V24, V27, V31]
references: [ieee-802.3, ieee-802.3cu-smf-dispersion, parsons-dispersion-2022, devaux-chirp-1993, wedding-transfer-1994, gordon-kogelnik-pmd-2000, agrawal-nlfo, marcuse-manakov-1997, poggiolini-gn-2012]
---

## What it models

Standard single-mode fiber, ITU-T G.652 (OS2), as used by IEEE 802.3 single-mode PMDs (node kind `smf`): one guided mode, low loss, and chromatic dispersion that is zero near 1310 nm and grows on both sides of it. Over the 2 km of a 100G FR lane the dispersion in the O-band is small but not negligible at 53 GBd: for the CWDM4 grid (1271–1331 nm) it reaches −11.7 / +6.6 ps/nm in the worst case. With a narrow-linewidth, chirped transmitter (`eml.md`) dispersion and chirp together shape the received waveform.

Like the multimode presets (`mmf.md`), the preset fixes the physics and exposes length, losses and the dispersion model. The core is a step-index germania-doped core (radius 4.1 µm, NA 0.115 at 850 nm) solved by the same mode solver as the multimode fibers (`custom-fiber.md`); it is single-mode above about 1250 nm (normalized frequency 2.25 at 1310 nm, below the LP11 cutoff 2.405). Below 1250 nm, for example with an 850 nm VCSEL, it guides a few modes and behaves as a few-mode fiber.

## Equations

**Chromatic dispersion** (`eq:smf-dispersion`). By default the dispersion is the mode solver's for the LP01 mode, material (Sellmeier of silica and germania-doped silica) plus waveguide dispersion: for the preset, zero near 1314 nm and −4.4 ps/(nm·km) at 1264.5 nm, a typical G.652 fiber (real fibers: λ₀ = 1313.4 ± 2.6 nm, parsons_3df_01a_2211). With `dispersion` set, the IEEE 802.3 / ITU-T formula is used instead:

$$D(\lambda) = \frac{S_0}{4}\left(\lambda - \frac{\lambda_0^4}{\lambda^3}\right)$$

Here $D$ is the chromatic dispersion (s/m², usually quoted in ps/(nm·km); 1 ps/(nm·km) = 10⁻⁶ s/m²), $\lambda$ the source wavelength (m), $\lambda_0$ the zero-dispersion wavelength (m) and $S_0$ the dispersion slope at $\lambda_0$ (s/m³; 0.092 ps/(nm²·km) = 92 s/m³). The 802.3 worst cases are $\lambda_0$ = 1324 nm (most negative $D$) and $\lambda_0$ = 1300 nm (most positive $D$), with $S_0$ = 0.092 ps/(nm²·km) (802.3cu; earlier clauses 0.093). Over spans, $D\thinspace L$ adds up; it is carried per mode as the accumulated chromatic delay slope.

**Chirp–dispersion transfer** (`eq:smf-chirp-dispersion`), for narrow-linewidth sources (`eml`), applied to the detected power (small-signal, Devaux et al. 1993, Wedding 1994):

$$H_{cd}(f) = \cos\theta - \alpha\sin\theta,\qquad \theta = \frac{\pi\lambda^2 f^2\thinspace D L}{c}$$

Here $H_{cd}$ is the transfer function of the power modulation at frequency $f$ (Hz, 1 at DC), $D L$ the accumulated dispersion of all spans (s/m), $c$ the speed of light (m/s) and $\alpha$ the source's chirp factor. $\lvert H_{cd}\rvert = \sqrt{1+\alpha^2}\thinspace\lvert\cos(\theta + \arctan\alpha)\rvert$: the response has notches. With $\alpha > 0$ and $D > 0$ the first notch moves to lower frequencies (chirp makes dispersion worse); with $D < 0$, below $\lambda_0$, a positive $\alpha$ first raises the response (pulse compression). $H_{cd}$ is evaluated at the detector from the accumulated $D L$, not per span, because $\cos(\theta_1+\theta_2) - \alpha\sin(\theta_1+\theta_2)$ is not the product of two span responses. For a broad incoherent source (VCSEL) dispersion is instead the Gaussian broadening of `custom-fiber.md` (`eq:fiber-power-propagation`) with the source's spectral width.

**Field model** (`eq:smf-field`, graph setting `level` = `field`). For a chirped narrow-linewidth source the transmitted power $P(t)$ (W) is turned into a complex envelope, propagated through the dispersion and detected:

$$E(t) = \sqrt{P(t)}\thinspace e^{\thinspace j\frac{\alpha}{2}\ln P(t)},\qquad \tilde E_{out}(f) = \tilde E(f)\thinspace e^{\thinspace j\theta(f)},\qquad P_{det}(t) = T\thinspace\lvert E_{out}(t)\rvert^2$$

Here $E$ is the envelope ($\sqrt{\mathrm W}$), $\tilde E$ its Fourier transform, $\theta$ as above, and the phase $\frac{\alpha}{2}\ln P$ is the integral of the transient chirp (`eq:eml-chirp`). This is exact for transient chirp at any modulation depth and dispersion; `eq:smf-chirp-dispersion` is its small-signal limit. Noise (RIN, drive noise) is still carried through the small-signal transfer, linearized around the signal, so σ(t) and the semi-analytic SER remain available. At the `power` and `stokes` levels the small-signal transfer is used for everything.

**Loss**: $T = 10^{-(\alpha_{att} L/1000 + L_x)/10}$ with the attenuation $\alpha_{att}$ (dB/km), the length $L$ (m) and the extra loss $L_x$ (dB, e.g. connectors and splices); the attenuation is the same at every wavelength (set the O-band value). The coupling of the source beam to the LP01 mode is the overlap integral of `connector.md` (≈ 99 % for a 4.6 µm beam).

**Polarization-mode dispersion** (optional `pmd`, at every signal level). Real fiber is slightly birefringent, with axes that change at random along it. The two polarizations therefore travel at slightly different speeds, and the light's polarization changes with frequency. The fiber is modeled as $N$ birefringent sections with random orientation (`eq:pmd-sections`):

$$J(\omega) = \prod_{k=1}^{N} D_k(\omega)\thinspace U_k, \qquad D_k(\omega) = \begin{pmatrix} e^{-j\omega\tau_s/2} & 0\\ 0 & e^{j\omega\tau_s/2}\end{pmatrix}, \qquad \tau_s = D_{PMD}\sqrt{L}\thinspace\sqrt{\frac{3\pi}{8N}}$$

Here $\omega$ is the angular frequency relative to the carrier (rad/s), $U_k$ are uniformly random unitary rotations (from `seed`), and $D_{PMD}$ is the PMD coefficient (ps/√km). The mean differential group delay (DGD) of such fibers is $\langle\Delta\tau\rangle = D_{PMD}\sqrt{L}$. The DGD of one fiber (one seed) is random and Maxwell distributed. Each span adds its sections; fixed polarization elements between spans (e.g. a polarization controller) stay in the chain at their place.

*At the `field` level* the EML's envelope goes through $T(\omega) = J_{after}\thinspace J(\omega)$, including any polarization optics after the fiber, for each Jones vector of its state, and is detected as $\lvert E_x\rvert^2 + \lvert E_y\rvert^2$. This is exact, including higher-order PMD and its combination with chromatic dispersion and chirp.

*At the `power` and `stokes` levels* the model is first-order PMD (`eq:pmd-first-order`). With $T(\omega) \approx T_0 + \omega T_1$, $G = T_0^\dagger T_0$ and $H = \mathrm{Herm}(j T_0^\dagger T_1)$, the principal states $u_\pm$ solve $H u = \lambda G u$. Light in state $v$ arrives as two copies, with power $\lvert u_\pm^\dagger G v\rvert^2$ and delays $\lambda_\pm$. Without polarization optics after the fiber this is the familiar split $\gamma = (1 + \hat s\cdot\hat p)/2$ and $1-\gamma$ at $\pm\Delta\tau/2$, with $\hat s$ the launched state and $\hat p$ the slow principal state at the input. At the `power` level the source's emitted polarization is used. The Poincaré analyzer reports the DGD and the slow output principal state.

**Kerr nonlinearity** (optional `nonlinear`, `field` level). At high power the refractive index grows with the intensity (Kerr effect), so a signal shifts its own phase where it is strong: self-phase modulation (SPM). Together with dispersion this turns into distortion: the spectrum broadens and a coherent constellation smears. Each span then solves the nonlinear Schrödinger equation for the envelope $A(z,t)$ (`eq:nlse`):

$$\frac{\partial A}{\partial z} = -\frac{\alpha}{2}A + \hat D A - j\gamma_{eff}\lvert A\rvert^2 A, \qquad \gamma = \frac{2\pi n_2}{\lambda A_{eff}}, \qquad \gamma_{eff} = \frac{8}{9}\gamma$$

Here $\alpha$ is the power attenuation (1/m), $\hat D$ the same chromatic dispersion as the linear model (in the frequency domain $e^{j\pi\lambda^2 f^2 D z/c}$), $n_2$ = 2.6 × 10⁻²⁰ m²/W the nonlinear index of silica, and $A_{eff} = (\int\lvert\psi\rvert^2 dA)^2/\int\lvert\psi\rvert^4 dA$ the effective area of the LP01 mode from the mode solver (85 µm² and γ = 1.23 /(W·km) for the preset at 1550 nm). The factor 8/9 averages the Kerr effect over the random birefringence of a real fiber (Manakov equation, Marcuse et al. 1997). The equation is solved by the symmetric split-step Fourier method (`eq:ssfm`): per step half the dispersion, the nonlinear phase $e^{-j\gamma_{eff}\lvert A\rvert^2 L_{eff}(h)}$ with the loss over the step, then the other half, with $L_{eff}(h) = (1-e^{-\alpha h})/\alpha$. The step keeps the nonlinear phase per step below 5 mrad (for the mean power, or a quarter of the peak). The source's envelope is replaced by the nonlinear one (referred back to the span input, so that the linear propagation reproduces the output), so everything after the fiber (amplifiers, filters, receivers, the DSP's dispersion compensation) is unchanged. The fiber's report gives γ, $A_{eff}$ and per signal the mean nonlinear phase $\phi_{NL} = \gamma_{eff}\bar P L_{eff}$ (`L_eff` of the span), shown on the node.

**Several signals (WDM)** (`eq:ssfm-wdm`). Signals that share a nonlinear span interact: a neighbour's power modulates a channel's phase (cross-phase modulation, XPM, twice as strong as SPM per watt), and three waves mix into new frequencies $f_1 + f_2 - f_3$ (four-wave mixing, FWM), which fall on or between the channels. All signals of a span are therefore propagated together on one grid: each envelope is placed at its carrier offset from the middle channel (rounded to the grid's frequency step, i.e. 1/pattern length) and at its arrival time (the walk-off of earlier spans, from the accumulated delays). The grid is oversampled to the channels' span plus two base widths, so the FWM products beyond the outer channels do not wrap onto the band. The dispersion across the band is a quadratic-plus-cubic phase whose local curvature matches each channel's own $D$ (a fit over the channels, exact for one or two). After the span each frequency bin goes back to the nearest channel. The step is the smallest of the SPM rule above and, for the outermost channel pair, a phase mismatch of 0.1 rad or a walk-off of a quarter symbol, whichever is larger (FWM that far from phase matching is negligible). Above $2^{21}$ samples on the joint grid (very wide channel plans) the signals fall back to SPM each, with a warning. Receivers must select their channel, as in a real system: put a bandpass filter or demultiplexer before a coherent receiver whose neighbours are within its bandwidth.

Typical numbers (32 GBd 16-QAM, one 80 km span at 0.2 dB/km, EDFA, coherent receiver):

| Launch power | SNR, linear | SNR, nonlinear | $\phi_{NL}$ (mean) |
|---|---|---|---|
| −4 dBm | 30.0 dB | 29.8 dB | 0.009 rad |
| +4 dBm | 32.4 dB | 28.7 dB | 0.06 rad |
| +8 dBm | 32.8 dB | 22.6 dB | 0.15 rad |
| +12 dBm | 32.9 dB | 14.3 dB | 0.36 rad |

Without the nonlinearity more power is always better, until the amplifier noise no longer matters. With it, the SNR has an optimum launch power, the basic trade-off of long links.

## Assumptions & limits

- **Nonlinearity:** SPM, XPM and FWM of all signals in a span (joint grid). Carrier offsets are rounded to the grid's frequency step; very wide channel plans fall back to SPM per signal. ASE is not part of the nonlinear field (no signal–ASE mixing). No Raman scattering, no self-steepening, no nonlinear interaction with ASE noise. Dispersion is $D$ at the carrier (no dispersion slope across the signal's band). With PMD the nonlinearity is computed without it (averaged). Single-mode fiber and narrow-linewidth sources (laser, EML, IQ transmitter) only; at the `power` and `stokes` levels the fiber stays linear (with a warning). Not compared with a measurement or the GN model yet.

- At the `power` level the chirp–dispersion model is small-signal; the `field` level is exact for the signal (V23 compares them). Noise is linearized in both. Fiber nonlinearity only with `nonlinear` (above); no multipath interference from reflections.
- PMD: static (one fiber realization per seed, no drift in time), single-mode only, no polarization-dependent loss. At the `power` and `stokes` levels first-order only, which holds while the DGD is well below the symbol time and the PMD bandwidth above the signal bandwidth; behind polarization optics the two principal states are added as powers there (exact only at the `field` level). The detector-radius limit does not apply to the field model with PMD.
- Attenuation independent of wavelength across the band (G.652 varies by ≈ 0.05 dB/km over 1260–1360 nm, more near the water peak at 1383 nm).
- Spans after a `smf` must have the same core (another `smf`); mixing with multimode fiber is not modeled.
- The solver's dispersion is that of an ideal step-index fiber with the given NA; real G.652 fibers have other index profiles and a spread of λ₀ and S₀. Use `dispersion` for 802.3 worst-case or a measured fiber.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `type` | — | — | `g652` | `g652` |
| `length` | $L$ | m | 2000 | 0 … 120 000 (editor slider) |
| `attenuation_db_per_km` | $\alpha_{att}$ | dB/km | 0.4 | 0 … 1 |
| `extra_loss_db` | $L_x$ | dB | 0 | ≥ 0 |
| `dispersion` | — | — | none (mode solver) | `{zero_dispersion_wavelength, dispersion_slope}` |
| `dispersion.zero_dispersion_wavelength` | $\lambda_0$ | m | — | 1000 … 1700 n (802.3: 1300 … 1324 n) |
| `dispersion.dispersion_slope` | $S_0$ | s/m³ | — | 0 … 1000 (802.3: 92) |
| `rotation` | — | — | none | `{ seed }`: fixed random polarization rotation (V24) |
| `pmd` | — | — | none | `{ ps_per_sqrt_km, sections, seed }` |
| `pmd.ps_per_sqrt_km` | $D_{PMD}$ | ps/√km | 0.1 | 0 … 10 (modern fiber 0.02–0.1, old fiber up to ≈ 1) |
| `pmd.sections` | $N$ | — | 100 | 1 … 10 000 |
| `pmd.seed` | — | — | 1 | the fiber realization |
| `nonlinear` | — | — | off | on: Kerr nonlinearity (`field` level) |
| `gamma` | $\gamma$ | 1/(W·km) | from $n_2$ and $A_{eff}$ (1.23 at 1550 nm) | 0 … 100 |

## Validation

- **V22a** (`graph_tests.rs`, `single_mode`): the formula with the 802.3 worst cases gives the published limits, 400GBASE-FR4 at 2 km over 1264.5–1337.5 nm −11.7 / +6.6 ps/nm (802.3cu final), and the eight 10 km values of the CWDM and 800 GHz grids in stassar_cu_adhoc_041719 (−59.4 … +33.4 ps/nm, $S_0$ = 0.093), each within 0.06 ps/nm. The preset's own dispersion has $\lambda_0$ within 1300–1324 nm and $S_0$ ≤ 0.092 ps/(nm²·km), with one LP0m mode at 1300 and 1324 nm.
- **V22b**: chirp–dispersion transfer exact to 10⁻¹² (`eml.md`).
- **V23** (field level): the detected power equals an independent NumPy implementation of `eq:smf-field` (1.8 × 10⁻¹³, 10 km, α = 1.5); in the small-signal limit it approaches the power-level result, with the difference shrinking in proportion to the modulation depth, and the mean power is the same; the small-signal model's TDECQ error is mapped in `docs/validation.md`, V23.
- **V27** PMD (`graph_tests.rs`, `pmd`): one section (first-order PMD exact): DGD as set (< 10⁻⁶), detected power γ·P(t − Δτ/2) + (1 − γ)·P(t + Δτ/2) sample by sample (< 10⁻⁸) at the `stokes` and `field` levels; 2000 fibers of 100 sections: mean DGD D_PMD·√L and ⟨Δτ²⟩/⟨Δτ⟩² = 3π/8 (Maxwell) within 3 %, J(ω) unitary; 50 sections with ⟨Δτ⟩ ≈ 1 ps over 10 km: field model and first-order terms within 2 × 10⁻³ of the peak power, mean power conserved, a PBS after the fiber passes ½(1 + s₁); the Poincaré analyzer's time trajectory moves with PMD and its power equals the detected power (Q4).
- **V31** Kerr nonlinearity (`nonlinear.rs`, `graph_tests.rs` `nonlinearity`):
  - **N1:** without dispersion the split-step equals exact SPM, $A e^{-\alpha L/2} e^{-j\gamma\lvert A\rvert^2 L_{eff}}$, for a random waveform (10⁻¹²).
  - **N2:** switched on with γ = 0 the fiber reproduces the linear one, for a coherent signal (SNR to 10⁻⁶ dB) and an EML at the `field` level (10⁻⁹ of the peak).
  - **N3:** a fundamental soliton (sech, $P_0 = \lvert\beta_2\rvert/(\gamma T_0^2)$) keeps its shape over five dispersion lengths (1 %); without the Kerr effect it spreads; power conserved (10⁻⁹).
  - **N4:** SPM broadens a Gaussian pulse's RMS spectrum by $\sqrt{1 + 4\phi^2/(3\sqrt3)}$ (Agrawal) within 0.5 % at φ = 1, 2 and 4π/3.
  - **N5:** the preset's $A_{eff}$ (70–95 µm²) and γ (1.0–1.6 /(W·km)); the reported mean nonlinear phase is $\gamma_{eff}\bar P L_{eff}$ (10⁻⁹); at −4 dBm the SNR changes by < 0.1 dB, at +16 dBm it drops by more than 3 dB.
  - **N6:** warnings at the `power` level and for multimode fiber.
  - **X1:** the joint WDM step with γ = 0 returns every channel's input (three band-limited channels with dispersion and walk-off, 10⁻⁹).
  - **X2:** XPM of two CW channels: phase −γ(P_self + 2P_other)L_eff within 1 %.
  - **X3:** degenerate FWM: the products at 2f₁ − f₂ have γ²P₁²P₂L_eff²e^{−αL}·η, with the phase-matching efficiency η for D = 0, 0.3 and 3 ps/(nm·km), within 3 %; at D = 1 ps/(nm·km), near a zero of η, the closed form (which neglects the nonlinear phase mismatch) is 5 % off, and an independent NumPy split-step agrees with Lightstone (4.39 × 10⁻⁹ W).
  - **W1:** three 32 GBd QPSK channels, +6 dBm, one 80 km span: with γ = 0 the joint path equals the linear fiber (10⁻³ dB); the centre channel's nonlinear interference SNR_NLI is 30.3 dB with SPM only, 29.2 dB with neighbours 50 GHz away (XPM, FWM), 30.2 dB at 150 GHz (walk-off). A walk-off bound of 0.25 symbols per step is within 0.005 dB of 0.05.
  - **N7:** the nonlinear interference of one 16-QAM channel, $1/\mathrm{SNR}_{NLI} = 1/\mathrm{SNR}_{on} - 1/\mathrm{SNR}_{off}$, grows as $P^3$: 2 dB of SNR per dB of launch power (±0.15).
  - **Step size:** at +8, +12 and +16 dBm a 10× finer step changes the SNR by < 0.01 dB.
- Not done: TDECQ after fiber against measurements (`docs/validation.md`, V22); the nonlinearity against the GN/EGN model or a measurement.
