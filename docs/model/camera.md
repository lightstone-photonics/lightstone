---
component: camera
title: Camera (beam profiler at a fiber's end face)
validation: [V30]
references: [goodman-speckle-2007, iso-11146-2021]
---

## What it models

A camera (node kind `camera`) looking at the end face of a fiber through a microscope objective, as used on a bench to check a launch: a silicon CMOS sensor for visible and 850 nm light, an InGaAs sensor for 1310 and 1550 nm. It shows the **near field**, the light leaving the fiber's core. Single-mode fiber shows a smooth round spot. Multimode fiber lit by a narrow laser shows **speckle**, the interference of its guided modes. A broad source (a VCSEL, an LED) or a long fiber averages the speckle away.

The camera is a monitor: connect it to a fiber's output next to the next component or a power meter. It does not change the signal. The node shows the image with false colours; the inspector adds the readouts (power, centroid, D4σ beam diameter, encircled flux, speckle contrast) and the sensor settings. *Fullscreen* (on the node, double-click the image, or in the inspector) shows the image as large as the window with the readouts and the line profiles through the centroid; Escape closes it. In the 3D bench the camera stands on the table and its monitor on the instrument shelf, where the beam-profiler software shows the live image.

## Equations

**Near field** (`eq:camera-near-field`). The field at the end face is a sum over the guided mode orientations m (for LP_lm with l > 0, the cos lφ and sin lφ patterns):

$$E(r, \varphi) = \sum_m a_m e^{j\phi_m} \psi_m(r, \varphi), \qquad |a_m|^2 = P_m$$

P_m is the mode's power at the fiber's output (from the launch, mode coupling and mode-dependent loss), split equally between the two orientations of a mode, and ψ_m is its normalized field from the mode solver. The phases φ_m are not known: bends and temperature shuffle them along a real fiber. They are drawn at random from the camera's `seed`, so each seed is one realization of the fiber.

**Spectral averaging.** The camera integrates over the source's spectrum (Gaussian, RMS width σ_ν). At an offset Δν from the centre, mode m with group delay τ_m gets an extra phase 2πΔν τ_m:

$$I = \sum_k w_k \left|\sum_m a_m e^{j(\phi_m + 2\pi\Delta\nu_k\tau_m)} \psi_m\right|^2$$

with K Gaussian weights w_k over ±3σ_ν. The image needs K ≈ 8 σ_ν Δτ + 1 samples, with Δτ the spread of the modal delays. The camera uses at most 48. Beyond that it blends the sampled image toward the incoherent image $I_\mathrm{inc} = \sum_m P_m|\psi_m|^2$ by $\sqrt{48/K}$, which approximates the reduction of contrast by averaging K independent speckle patterns (Goodman 2007). A narrow laser (σ_ν Δτ ≪ 1) shows fully developed speckle; a broad source shows the smooth incoherent image.

**Speckle movie** (`eq:camera-drift`). With `frames` > 1 the camera records a short movie in which the mode phases drift. Frame f gets the extra phase

$$\Delta\phi_m(f) = x_f \left[2\pi\thinspace\delta\nu\thinspace(\tau_m - \tau_\mathrm{min}) + \xi\thinspace\varepsilon\thinspace(\beta_m - \beta_\mathrm{min}) L\right], \qquad x_f = \tfrac12\left(1 - \cos\frac{2\pi f}{F}\right)$$

for a laser frequency sweep δν (`sweep_hz`) and a fiber strain ε (`strain`), there and back over the F frames so the movie loops. β_m L = 2π n_eff,m L/λ is the mode's optical length and ξ = 0.78 the photoelastic factor of silica (stretching by ε changes the optical length by ξε). Only the differences between the modes move the pattern: this is the modes beating against each other. A frequency sweep moves it once δν·Δτ approaches 1, so a short fiber hardly reacts and a long one does; strain acts through the much larger differences of the optical lengths, so 100 µε (0.2 mm on 2 m) already changes the pattern of a 2 m multimode fiber. The *pattern correlation* readout is the correlation of the first and the middle frame (1: unchanged, 0: a new pattern). All frames share one exposure.

**Polarization.** Multimode fiber scrambles the polarization. Without a polarizer the two polarizations add as two independent speckle patterns with half the power each (contrast 1/√2). The `polarizer` option keeps one of them, at half the power.

**Sensor** (`eq:camera-sensor`). The objective of magnification M images the end face onto pixels of pitch p. A pixel collects the electrons

$$e = I \left(\frac{p}{M}\right)^2 t \thinspace \eta(\lambda) \frac{\lambda}{hc}$$

for exposure t and quantum efficiency η(λ), plus shot noise (√e) and read noise (Gaussian, in electrons RMS). The full well clips; the bit depth sets the grey levels. Automatic exposure puts the brightest pixel at 80 % of the full well (10 µs … 1 s). An ND filter attenuates in front of the sensor. Fiber outputs of milliwatts need a strong one: 10 mW in the 10 µm spot of single-mode fiber saturate the sensor at 10 µs without about 50–60 dB of ND (the node warns).

**Readouts** (from the noise-free intensity, before the ND filter):
- **Power:** the image integrated over the field of view.
- **Centroid** and **D4σ** (ISO 11146): D4σ = 4 times the intensity-weighted standard deviation in x and y. For a Gaussian spot of 1/e² radius w, D4σ = 2w.
- **Encircled flux** about the centroid at 32 radii.
- **Speckle contrast:** σ/μ of I/I_inc over the bright area (I_inc above 20 % of its peak), so the spot's own shape does not count. 1 is fully developed speckle behind a polarizer, 0 a smooth image.

## Typical numbers

From the example `fiber-launch-1550` (1550 nm, narrow laser at 10 dBm, 2 m of fiber, 60 dB ND filter):

| Fiber | Camera | Image |
|---|---|---|
| G.652 single-mode, aligned | InGaAs, 20× | smooth spot, D4σ 11.1 µm (≈ the mode field diameter) |
| OM4 multimode, launch 10 µm off centre | InGaAs, 8× | speckle, contrast 0.55, D4σ 25.9 µm; movie with 200 µε strain: pattern correlation 0.59 |

## Assumptions & limits

- **Movie drift:** uniform stretching and a laser sweep only. Bends, which mix the modes, are not modelled, and the modes of one degenerate group keep their relative phase under the sweep (they share the group's delay), so part of the pattern stays even for a large drift. The fiber length for the strain term comes from the accumulated reference delay (exact for one fiber type). Not modal noise: the movie does not change the link's power or noise.
- **Random mode phases:** the speckle pattern is one random realization, not the pattern of a particular fiber. Its statistics (contrast, grain size, envelope) are what the model predicts. Changing the seed gives another fiber.
- **Ideal imaging:** the objective is ideal and in focus (no aberrations, no limit from its NA, no defocus).
- **Near field only:** the far field (the angular pattern, the fiber's NA) is not imaged yet.
- **Typical sensors:** the quantum-efficiency curves are typical shapes for silicon CMOS (350–1100 nm) and InGaAs (900–1750 nm), not a datasheet. No dark current, fixed-pattern noise or pixel crosstalk.
- **Spectral blend:** beyond 48 spectral samples the remaining averaging is an approximation (see above).
- **Fiber input only:** the camera images a fiber's end face. Free-space light at its input is refused.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `sensor` | — | — | `cmos` | `cmos`, `ingaas` |
| `pixels` | — | — | 128 | 16 … 512 (square image) |
| `pixel_pitch` | p | m | 5e-6 | > 0 |
| `magnification` | M | — | 8 | > 0 |
| `exposure` | t | s | automatic | > 0 |
| `nd_db` | — | dB | 0 | ≥ 0 |
| `full_well` | — | e⁻ | 10000 | > 0 |
| `read_noise` | — | e⁻ RMS | 5 | ≥ 0 |
| `bit_depth` | — | bit | 12 | 8 … 16 |
| `polarizer` | — | — | off | on, off |
| `seed` | — | — | 1 | realization of the mode phases and the noise |
| `frames` | F | — | 1 | 1 … 48 (1: a still image) |
| `sweep_hz` | δν | Hz | 0 | laser frequency change over the movie |
| `strain` | ε | — | 0 | fiber strain over the movie, \|ε\| ≤ 1 % |
| `fps` | — | frames/s | 8 | playback only |

The field of view at the end face is pixels × p / M (128 × 5 µm / 8 = 80 µm by default).

## Validation

V30 (`graph_tests.rs`, mod `camera`):
- **C1:** a matched, centred Gaussian launch into a parabolic-index fiber excites only its Gaussian LP01 mode (w₁² = 2a²/V). The camera's D4σ equals 2w₁ within 1 %, the image power equals the power meter's within 0.2 %, the speckle contrast is below 0.02 and the centroid is at the centre.
- **C2:** an offset launch fills the multimode core with a narrow laser: the image keeps the power (1 %). Behind a polarizer the speckle contrast is 0.7 … 1.2 (fully developed); without it, the contrast is 1/√2 of that (±0.2).
- **C3:** a broad source (400 GHz) over 1 km of the same fiber averages the speckle to below 0.35 of the narrow-laser contrast, with more than 10 spectral samples.
- **C4:** a silicon CMOS camera at 1550 nm has zero quantum efficiency and warns to use InGaAs; a camera on free-space light is refused. The ND filter leaves the readouts unchanged; without it 10 dBm saturate the sensor (with a warning), with 60 dB the automatic exposure is in range.
- **C5:** the movie: without drift every frame equals the first (correlation > 0.999999); the same 200 GHz laser sweep keeps most of the pattern over 2 m (> 0.9) and decorrelates it over 1 km (< 0.6); 1 nε of strain leaves the pattern (> 0.99), 100 µε changes it (< 0.5), and every frame keeps the power (3 %); single-mode fiber does not change under any drift.

Not compared with measured camera images.
