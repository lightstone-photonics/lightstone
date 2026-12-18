---
component: edfa
title: Erbium-doped fiber amplifier (single- and few-mode)
validation: [V26]
references: [giles-desurvire-1991, saleh-edfa-1990, ip-fm-edfa-2012]
---

## What it models

An erbium-doped fiber amplifier (node kind `edfa`) amplifies light around 1530–1565 nm in a length of Er³⁺-doped fiber pumped at 980 nm (or 1480 nm). It works for single-mode light and for few-mode light, where each mode group gets its own gain. The amplifier adds amplified spontaneous emission (ASE), which the receivers see as extra power and as beat noise.

The gain of each mode group comes from overlap integrals: how much of the group's light, and how much of the pump, falls on the doped region. Pumping in LP01 inverts the centre of the core, so LP01 gains most and higher groups less. A ring-shaped doping, a higher-order pump mode or cladding pumping changes this. The spread of the gains is the differential modal gain (DMG).

The doped fiber has the same core as the fiber before the amplifier unless `core_radius` and `na` are given. Its modes come from the same mode solver (`custom-fiber.md`). Only the doping profile and the erbium parameters are the amplifier's own.

## Equations

**Population** (`eq:edfa-rate`), two-level model of Er³⁺ (Giles & Desurvire 1991), at every position $z$ and radius $r$ in the doped region:

$$n_2(r, z) = n_t\thinspace\frac{R_a}{1/\tau + R_a + R_e}, \qquad R_{a,e}(r, z) = \sum_k \frac{P_k(z)\thinspace\psi_k(r)\thinspace\sigma_{a,e}(\lambda_k)}{h\nu_k}$$

Here $n_t$ is the Er³⁺ density (m⁻³), $n_2$ the excited ions, $\tau$ the lifetime of the upper level (s), and $P_k$, $\lambda_k$, $\nu_k$ the power, wavelength and frequency of light $k$. The sum runs over every signal mode bin, the pump, and the ASE in both directions. $\sigma_a$ and $\sigma_e$ are the absorption and emission cross sections (m²) and $h$ Planck's constant. $\psi_k(r)$ is the normalized intensity of light $k$ ($\int\psi\thinspace dA = 1$, averaged over the azimuth): from the mode solver's field for a mode or a mode group, or $1/(\pi b^2)$ over the inner cladding of radius $b$ for cladding pumping.

**Propagation** (`eq:edfa-gain`):

$$\pm\frac{dP_k}{dz} = g_k P_k + 2 M_k\thinspace h\nu_k\thinspace\Delta\nu_k\thinspace\sigma_e(\lambda_k)\int\psi_k\thinspace n_2\thinspace dA, \qquad g_k = \int\psi_k\bigl[\sigma_e n_2 - \sigma_a (n_t - n_2)\bigr]\thinspace dA$$

The integrals run over the doped region (the overlap integrals). The second term is spontaneous emission, only for ASE: $M_k$ spatial modes of the group, two polarizations, bandwidth $\Delta\nu_k$ (Hz). For the gain saturation, ASE is tracked in `ase_bins` bands between 1500 and 1600 nm per mode group, forward and backward. Forward light is integrated from $z = 0$ (Heun steps on the populations, exact exponential steps for each light), backward ASE from $z = L$. The two sweeps alternate until the outputs change by less than 10⁻⁹.

**Cross sections** (illustrative): $\sigma_a$ is tabulated for alumino-germanosilicate glass (peak 5.7 × 10⁻²⁵ m² at 1530 nm, 2.5 × 10⁻²⁵ m² at 980 nm). $\sigma_e$ follows from the McCumber relation, $\sigma_e = \sigma_a\exp((\varepsilon - h\nu)/kT)$, with $\varepsilon$ at 1531 nm and $T$ = 295 K. At 980 nm $\sigma_e$ = 0 (fast decay from ⁴I₁₁/₂). These are a typical shape, not a specific fiber.

**ASE at the output** (`eq:edfa-ase`): for every signal wavelength and mode group, the forward ASE density per mode and polarization, $S$ (W/Hz), from $dS/dz = g S + h\nu\thinspace\sigma_e\int\psi n_2\thinspace dA$ through the converged populations. In the output filter bandwidth $B_o$ (`filter_bandwidth`) the ASE carries $2 M S B_o$ (W) per group. It travels on as its own optical contribution: unpolarized, flat over $B_o$, in every mode of its group. Fibers, (de)multiplexers and attenuators act on it like on the signals. A second amplifier amplifies it and adds its own.

**Noise figure**, referred to the amplifier input: $\mathrm{NF} = (2S/(h\nu) + 1)/(G\thinspace t_{\mathrm{in}})$, with $G$ the gain of the doped fiber and $t_{\mathrm{in}}$ the input half of the insertion loss. At full inversion $S = n_{sp} h\nu (G - 1)$ with $n_{sp} \to 1$, the quantum limit NF → 3 dB.

**Beat noise at the photodiode** (`eq:edfa-beat`, `pin.md`). For ASE with density $S$ per mode and polarization at the detector and responsivity $R$:
- **Signal–ASE:** current noise with one-sided PSD $4R^2 S\thinspace P_s(t)$, signal-dependent like shot noise. A signal beats with the ASE in its own modes and polarization, and only within $\pm B_o/2$ of the ASE's wavelength.
- **ASE–ASE:** $N\cdot 2R^2 S^2 B_o$, constant, with $N = 2M$ the number of modes and polarizations.
- Both are treated as white for frequencies well below $B_o$; the exact ASE–ASE PSD falls linearly to zero at $B_o$, which matters only for $B_e \sim B_o$.
- The ASE power adds to the detected power and to the shot noise.

## Assumptions & limits

- **Steady state.** The gain follows the average input powers ($\tau$ ≈ 10 ms ≫ the symbol time), so the amplifier is linear on the waveform. No transients, no gain dynamics.
- **Two-level model.** No excited-state absorption, no ion clustering or pair-induced quenching, no 1480 nm pump with level-dependent cross sections beyond McCumber.
- **Illustrative cross sections**, the same for all fibers. Real Er fibers differ (host glass, Al co-doping); use the model for trends and design comparisons until a fiber's measured spectra can be loaded.
- **Pumping and ASE.** The `edfa` has one co-propagating pump. For backward, bidirectional, shared or remote pumping build the amplifier from `pump_laser` and `erbium_fiber` (same model, `erbium-fiber.md`). ASE for the saturation in `ase_bins` bands with the mode fields at 1550 nm.
- **Transverse model.** The azimuthal structure is averaged: populations depend on $r$ only, each mode group is filled evenly, and no mode coupling inside the doped fiber. The doped region is a disc or a ring of uniform density, sampled with 32 rings.
- **ASE and beat noise.** The ASE slice keeps its group label but not its spectrum shape: flat over $B_o$. Polarization optics and WDM filters act on it as on light at its centre wavelength. Detector-radius limits (`detector_radius`) do not apply to ASE.
- **Input.** The light at the input must be guided (put at least a patch cord before a booster).

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `length` | $L$ | m | 10 | > 0 |
| `er_density` | $n_t$ | m⁻³ | 3 × 10²⁴ | > 0 |
| `lifetime` | $\tau$ | s | 10 m | > 0 |
| `pump_power` | $P_p$ | W | 0.1 | ≥ 0 |
| `pump_wavelength` | $\lambda_p$ | m | 980 n | 960–1000 n or 1450–1500 n |
| `pump_group` | — | — | 1 | a mode group guided at the pump wavelength |
| `cladding_pump` | — | — | false | true: pump uniform over `cladding_radius` |
| `cladding_radius` | $b$ | m | 62.5 µ | > 0 |
| `doping_inner_radius`, `doping_radius` | — | × core radius | 0, 1 | 0 ≤ inner < outer ≤ 3 |
| `core_radius`, `na` | — | m, — | the input fiber's | optional |
| `filter_bandwidth` | $B_o$ | Hz | 125 G | > 0 |
| `insertion_loss_db` | — | dB | 1 | ≥ 0, half before, half after |
| `steps`, `ase_bins` | — | — | 200, 21 | ≥ 10, ≥ 2 |
| `ase` | — | — | true | false: no ASE (validation) |

With the defaults, a G.652 core and −20 dBm at 1550 nm, the gain is 25.0 dB and the noise figure 3.8 dB. A few-mode fiber pumped in LP01 gives the lowest group the most gain (tens of dB of DMG); cladding pumping with 2 W evens the groups out to within 1 dB.

## Validation

V26 (`graph_tests.rs`, `edfa`):
- **E1:** unpumped, small signal: transmission exp(−σ_a Γ n_t L), with Γ from the mode solver; within 0.02 dB.
- **E2:** full inversion (50 W pump): gain exp(σ_e Γ n_t L) within 0.05 dB; ASE n_sp ∈ [1, 1.01]; NF = 2n_sp.
- **E3:** saturated gain against the closed-form two-level solution for confined doping (Saleh et al. 1990) at −20, 0 and +6 dBm; within 0.01 dB.
- **E4:** few-mode overlap integrals: the absorption of groups 1–3 for whole-core and ring doping equals exp(−σ_a Γ_g n_t L), with Γ_g the group's power inside the doped region; within 0.03 dB.
- **E5:** beat noise at the receiver: σ² = Z²(fs/2)(4R²S P̄ + 4R²S²B_o) to 10⁻⁶, and the ASE power on the detector.

The cross sections are not a measured fiber, and no gain or NF has been compared with a measured amplifier yet.
