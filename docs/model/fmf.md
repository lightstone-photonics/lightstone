---
component: fmf
title: Few-mode fiber
validation: [V25]
references: [gloge-power-flow-1972, benyahya-mgdm-2018]
---

## What it models

A few-mode fiber (node kind `fmf`) guides a handful of principal mode groups. Mode-group division multiplexing uses each group as its own channel (`mode-mux.md`, `mode-demux.md`). The modes inside a group have almost the same propagation constant and mix within metres, so a group is detected as a whole. Groups couple only weakly; that coupling is crosstalk between channels.

The same coupling is available on the multimode presets (`mmf`, `crosstalk_db_per_km`) and on `custom_fiber` (`mode_coupling`), for mode-group multiplexing over standard multimode fiber. The fiber uses the same LP mode solver as `mmf` and `smf` (`custom-fiber.md`): mode groups, group delays, chromatic dispersion and radial fields come from the index profile at each source's wavelength. On top of that, the fiber can couple power between **adjacent** mode groups along its length.

Preset `graded` (an illustrative design, not a product): germania-doped graded-index core, radius 18 µm, NA 0.16 (at 850 nm), profile α = 1.90. At 1550 nm (V = 11.6) it guides six principal mode groups. Groups 1–3 lie within about 30 ps/km of each other: LP11 +21, LP02 +8, LP21 +27 ps/km relative to LP01. Groups 4–6 have larger delay differences (LP12 −210 ps/km, groups 5 and 6 near cutoff). Use groups 1–3 for channels; light that couples into the unused groups is lost to the receivers.

## Equations

**Propagation** of each mode bin as in `custom-fiber.md` (`eq:system-modal-path`): delay (τ_g − τ_ref)·L, chromatic slope, attenuation.

**Coupling between adjacent groups** (`eq:fmf-coupling`), coupled-power model (Gloge 1972):

$$\frac{dP_g}{dz} = \sum_{h = g \pm 1} \kappa\thinspace(P_h - P_g), \qquad \kappa = \frac{10^{X/10}}{1\thinspace\mathrm{km}}$$

Here $P_g$ is the power in group $g$ (W), $z$ the position along the fiber (m), and $X$ = `crosstalk_db_per_km`, the fraction of a group's power that moves into each adjacent group per km, in dB.

**First-order solution** per span of length $L$ (weak coupling, $\kappa L \ll 1$). Light launched into group $a$ keeps $1 - n\thinspace\kappa L$ of its power, with $n$ the number of adjacent guided groups. Each adjacent group $h$ receives $\kappa L$. Light that changes group at $z$ arrives after $\tau_a z + \tau_h (L - z)$. Coupling is uniform along $z$, so the impulse response of the coupled light is a box between $\tau_a L$ and $\tau_h L$:

$$H_{a\to h}(f) = \kappa L\thinspace T\thinspace \mathrm{sinc}\bigl(\pi f\thinspace\lvert\tau_a - \tau_h\rvert L\bigr)\thinspace e^{-j 2\pi f\thinspace(\tau_a + \tau_h) L/2}$$

with $T$ the span transmission. The power of all groups together is conserved (to first order, exactly). Light that has coupled once does not couple again; the error is of order $(\kappa L)^2$. A following span couples the direct light again.

## Assumptions & limits

- Weak coupling: at most 20 % of a group's power may couple in one span (the engine stops otherwise). Strongly coupled fibers need the per-mode coherent model with MIMO, which is not built.
- Coupling only between adjacent principal mode groups, with one coefficient for all of them. Mode-dependent loss is not modeled.
- Inside a group the delays of its modes are averaged at the `mode_group` resolution (one bin per group). Use the `mode` resolution to see the delay split inside a group.
- The coupled light is spread evenly over the receiving group's modes. It carries the polarization of the light it came from.
- Incoherent: no interference between groups (the power model of `mmf.md`).

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `type` | — | — | `graded` | `graded` |
| `length` | $L$ | m | 2000 | ≥ 0 |
| `attenuation_db_per_km` | — | dB/km | 0.25 | 0 … 1 (same for all wavelengths) |
| `extra_loss_db` | — | dB | 0 | ≥ 0 |
| `crosstalk_db_per_km` | $X$ | dB/km | none (no coupling) | −80 … −5 |
| `rotation` | — | — | none | `{ seed }`: fixed random polarization rotation, as `smf` |

## Validation

- **M2** (`graph_tests.rs`, `sdm`): group 1 launched, 2 km, −20 dB/km. At the group-2 port the channel carries κL·T, with a box spread of exactly |τ₁ − τ₂|·L around (τ₁ + τ₂)L/2 and the transfer of `eq:fmf-coupling` (< 10⁻⁸). The group-1 port carries T·(1 − κL).
- **M2b**: the first-order transfer against the exact two-group coupled-power equations (2×2 matrix exponential per frequency, 0–100 GHz): the difference stays below 1.5·(κL)² for κL = 0.001, 0.01, 0.05.
- **M3**: power conservation over all six groups (< 10⁻¹²); group 2 couples into groups 1 and 3 only.
- The fiber design and its coupling coefficient are illustrative. They are not compared with a measured fiber (V25).
