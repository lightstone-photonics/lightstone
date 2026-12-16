---
component: pbs
title: Polarization beam splitter
validation: [V24]
references: [hecht-optics, collett-polarized-light]
---

## What it models

A polarization beam splitter (node kind `pbs`) separates the light into two orthogonal linear polarizations: output `x` carries the part polarized along its axis, output `y` the orthogonal part. In a polarization-multiplexed link it separates the two channels at the receiver, after a polarization controller (`waveplate.md`) has aligned them to its axes. Any misalignment leaks part of one channel into the other.

Needs the `stokes` or `field` signal level (`polarizer.md`).

## Equations

Each output is a polarizer (`eq:pol-jones`, `polarizer.md`): output `x` has $J_P(\theta)$, output `y` has $J_P(\theta + \pi/2)$, both with the same extinction ratio $ER$ (dB) and insertion loss $IL$ (dB). Here $\theta$ is the angle of the `x` axis from x (rad).

**Polarization-multiplexing crosstalk** (`eq:pol-crosstalk`): two independent channels on X and Y with powers $P_X(t)$, $P_Y(t)$ (W), rotated by $\varphi$ (rad) before the PBS, give at output `x`

$$P_x(t) = 10^{-IL/10}\left[\cos^2\varphi\thinspace P_X(t) + \sin^2\varphi\thinspace P_Y(t)\right]$$

for an ideal extinction ratio; with a finite one, a fraction $10^{-ER/10}$ of the blocked polarization is added. Light from different lasers is mutually incoherent, so the powers add.

## Assumptions & limits

- Ideal, wavelength-independent splitter; no coupling between the outputs other than the extinction.
- The two channels must come from different lasers. One laser split and recombined (coherent) is not modeled yet.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `angle` | $\theta$ | rad | 0 | any |
| `extinction_db` | $ER$ | dB | 40 | ≥ 0 |
| `insertion_loss_db` | $IL$ | dB | 0 | ≥ 0 |

## Validation

- **V24a** (`graph_tests.rs`, `polarization`): two EMLs on X and Y, a PBC, a half-wave plate rotating by $\varphi$ = 0, 0.2, π/4, 1 rad, a PBS: the detected power at `x` equals $\cos^2\varphi\thinspace P_X(t) + \sin^2\varphi\thinspace P_Y(t)$ sample by sample (< 10⁻¹²) at the `stokes` and `field` levels, and on average with 2 km of fiber in between.
