---
component: waveplate
title: Waveplate (retarder)
validation: [V24]
references: [hecht-optics, collett-polarized-light]
---

## What it models

A waveplate (node kind `waveplate`) delays the light polarized along its slow axis relative to the orthogonal one. A half-wave plate (retardance ½) rotates linear polarization; a quarter-wave plate (¼) turns linear into circular polarization and back. Two quarter-wave plates and a half-wave plate in a row make a polarization controller, which can turn any polarization state into any other. On the Poincaré sphere (`poincare-analyzer.md`) a waveplate is a rotation about the axis given by its slow axis.

Needs the `stokes` or `field` signal level (`polarizer.md`).

## Equations

**Jones matrix** (`eq:pol-jones`, conventions in `polarizer.md`):

$$J_W = R(\theta)\begin{pmatrix}e^{-j\pi\Gamma} & 0\\ 0 & e^{j\pi\Gamma}\end{pmatrix}R(-\theta)$$

Here $\Gamma$ is the retardance in waves (the phase delay between the two axes is $2\pi\Gamma$), $\theta$ the angle of the slow axis from x (rad), $R(\theta)$ the rotation matrix of `polarizer.md` and $j$ the imaginary unit. $J_W$ is unitary: it keeps the power and the degree of polarization.

Examples: a half-wave plate at $\theta$ maps linear polarization at angle $\psi$ to $2\theta - \psi$ (on the sphere: azimuth $2\psi \to 4\theta - 2\psi$); a quarter-wave plate at 45° turns linear 0° into circular polarization.

## Assumptions & limits

- Wavelength-independent retardance (a zero-order plate at its design wavelength); no loss.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `retardance` | $\Gamma$ | waves | 0.5 | any (0.25 quarter-wave, 0.5 half-wave) |
| `angle` | $\theta$ | rad | 0 | any |

## Validation

- **P3** (`graph_tests.rs`, `polarization`): a quarter-wave plate at 45° turns linear 0° into circular ($\lvert s_3\rvert$ = 1); a half-wave plate at $\theta$ = 0.3 rad gives linear polarization at $2\theta$ (normalized Stokes vector $(\cos4\theta, \sin4\theta, 0)$), both < 10⁻⁹.
- **V24a**: a half-wave plate at $\varphi/2$ between PBC and PBS gives the crosstalk $\sin^2\varphi$ exactly (`pbs.md`).
