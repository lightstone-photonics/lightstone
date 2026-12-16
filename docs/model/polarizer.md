---
component: polarizer
title: Polarizer
validation: [V24]
references: [hecht-optics, collett-polarized-light]
---

## What it models

A linear polarizer (node kind `polarizer`): it passes light polarized along its transmission axis and blocks the orthogonal polarization, up to a finite extinction ratio. Behind a polarizer the power depends on the input polarization (Malus' law), so the polarization state of the light becomes visible in the detected signal.

Polarization is carried only at the `stokes` and `field` signal levels (⚙ Settings → Signal level). At the `power` level the light has no polarization state, and the polarizer stops the run with a message.

## Equations

**Jones matrix** (`eq:pol-jones`). Every polarization element acts on the polarization state of each mode bin as a 2×2 Jones matrix $J$, which maps the Jones vector $(E_x, E_y)$ (complex field amplitudes along x and y, √W) to $J(E_x, E_y)^T$. A contribution collects the matrices it passes, $J = J_n \cdots J_1$. For partially polarized light, $J$ is applied to each of the mutually incoherent Jones vectors that make up its Stokes vector (signal-spec 8), which is exact. The polarizer with its axis at angle $\theta$ from x is

$$J_P = t\thinspace R(\theta)\begin{pmatrix}1 & 0\\ 0 & \varepsilon\end{pmatrix}R(-\theta),\qquad R(\theta) = \begin{pmatrix}\cos\theta & -\sin\theta\\ \sin\theta & \cos\theta\end{pmatrix}$$

Here $t = 10^{-IL/20}$ is the amplitude transmission of the passed axis with insertion loss $IL$ (dB), $\varepsilon = 10^{-ER/20}$ the amplitude transmission of the blocked axis relative to the passed one with extinction ratio $ER$ (dB), and $R(\theta)$ the rotation by $\theta$ (rad).

**Malus' law**, which follows: linearly polarized light at angle $\psi$ is transmitted with $T = 10^{-IL/10}\left[\cos^2(\theta - \psi) + 10^{-ER/10}\sin^2(\theta - \psi)\right]$; unpolarized light with $\tfrac12\thinspace10^{-IL/10}(1 + 10^{-ER/10})$. Here $T$ is the power transmission.

## Assumptions & limits

- Ideal linear polarizer: wavelength-independent, no polarization-dependent phase.
- Applied to every mode bin alike; for multimode light this describes a bulk polarizer in front of the fiber or detector.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `angle` | $\theta$ | rad | 0 | any (0 = x) |
| `extinction_db` | $ER$ | dB | 40 | ≥ 0 |
| `insertion_loss_db` | $IL$ | dB | 0 | ≥ 0 |

## Validation

- **P2** (`graph_tests.rs`, `polarization`): linear light behind the polarizer follows Malus' law with the extinction floor (30 dB) at $\theta$ = 0, 0.3, 1.0 rad, and unpolarized light is halved, at the `stokes` and `field` levels (< 10⁻⁹); at the `power` level the run stops with a message.
- **P1**: without polarization components the detected power is the same at all three levels (< 10⁻¹²).
