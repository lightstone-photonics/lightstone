---
component: poincare_analyzer
title: Poincaré-sphere analyzer (polarimeter)
validation: [V24]
references: [hecht-optics, collett-polarized-light]
---

## What it models

A polarimeter (node kind `poincare_analyzer`, a monitor input like a power meter): it measures the polarization of the light and shows it on the Poincaré sphere. Every fully polarized state is a point on the unit sphere: linear polarizations on the equator (horizontal and vertical at $s_1 = \pm1$, ±45° at $s_2 = \pm1$), circular polarizations at the poles ($s_3 = \pm1$). Partially polarized light lies inside, at the distance DOP from the centre. The analyzer shows each source, the average of all light, and how the total polarization moves in time when polarization-multiplexed channels change their power.

Needs the `stokes` or `field` signal level (`polarizer.md`).

## Equations

**Stokes vector** (`eq:pol-stokes`) of a Jones vector $(E_x, E_y)$: $S_0 = \lvert E_x\rvert^2 + \lvert E_y\rvert^2$, $S_1 = \lvert E_x\rvert^2 - \lvert E_y\rvert^2$, $S_2 = 2\thinspace\mathrm{Re}(E_x E_y^{*})$, $S_3 = -2\thinspace\mathrm{Im}(E_x E_y^{*})$ (W); incoherent parts add. The normalized Stokes vector is $s_i = S_i/S_0$ and the degree of polarization $\mathrm{DOP} = \sqrt{s_1^2 + s_2^2 + s_3^2}$.

**Trajectory** (`eq:pol-trajectory`): with $P_c(t)$ the detected power of source contribution $c$ (W, all light collected, including the fiber and the field-level model) and $\hat s_c$ its normalized Stokes vector,

$$\mathbf S(t) = \sum_c P_c(t)\thinspace(1, \hat s_c),\qquad \mathbf s(t) = \frac{(S_1, S_2, S_3)(t)}{S_0(t)}$$

sampled at every sample of the first `symbols` symbols of the record (contiguous, so the path between states is visible). The average is the same sum with the average powers. Sources are incoherent, so their Stokes vectors add.

## Assumptions & limits

- Polarization state per source contribution is fixed (no time-varying polarization within one source, e.g. no polarization modulation or fast drift).
- Coherent superposition of one laser on both polarizations is not modeled yet.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `symbols` | — | — | 64 | 1 … symbols per record |

**Trajectory with PMD** (`smf.md`): after a fiber with PMD the state of one source changes in time too, because the two principal states carry copies of the signal that arrive DGD apart. The analyzer then uses the source's Stokes waveform instead of P_c(t)·ŝ_c: at the `field` level exactly, from the field E(t) through the frequency-dependent transfer, and at the `power` and `stokes` levels from the two first-order copies.

Report: per contribution `source`, `average_power`, `stokes` $(s_1, s_2, s_3)$, `dop`, and after PMD (`smf.md`) `dgd`, `psp` (slow output principal state) and `pmd_sweep` (the output state at 121 frequencies over ±baud/2 around the carrier, drawn as a coloured arc with the principal-state axis); total `average_power`, `stokes`, `dop`; `trajectory` with `sps`, `baud`, `s1`, `s2`, `s3`, `s0`.

Editor scope view (fullscreen), computed in the editor from this report (`web/src/lib/graph/polar.js`):

- **Polarization ellipse** of every source, orientation $\psi = \tfrac12\operatorname{atan2}(s_2, s_1)$, ellipticity $\chi = \tfrac12\arcsin s_3$; dashed: the polarized part of all light (size DOP).
- **Demux angle sweep**: the fraction of a source passed by an ideal PBS port at angle $\theta$ placed at the analyzer, $\tfrac12(1 + s_1\cos 2\theta + s_2\sin 2\theta)$, and the crosstalk into that port, $\mathrm{XT}(\theta) = \sum_{c\ne w} P_c f_c(\theta) / (P_w f_w(\theta))$ with $w$ the source the port passes best. With the sources at $\pm\delta$ from H it is $\tan^2\delta$ (V24).
- **Random fiber rotation**: the distribution of $\mathrm{XT}(\theta)$ over 2000 uniformly random rotations of all sources together (the SMF `rotation` model: a normalized Gaussian quaternion), the demux fixed at $\theta$, i.e. a receiver without polarization tracking. For two orthogonal sources the leaked fraction is uniform on [0, 1], so $P(\mathrm{XT} > -20\thinspace\mathrm{dB}) \approx 99\thinspace\%$.

## Validation

- **P3/P4** (`graph_tests.rs`, `polarization`): two equal sources on X and Y give DOP < 0.02 on average (the two PAM-4 patterns have the same mean power) and a trajectory exactly on the $s_1$ axis; waveplates move a linear state to the positions of `waveplate.md`; a fiber with a random polarization rotation keeps DOP = 1 and moves the state.
