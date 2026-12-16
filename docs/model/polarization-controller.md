---
component: polarization_controller
title: Polarization controller (fiber paddles)
validation: [V24]
references: [lefevre-1980, hecht-optics]
---

## What it models

A manual fiber polarization controller (node kind `polarization_controller`), the common "paddle" or "bat-ear" type: the fiber is wound in loops on two or three paddles that rotate about the fiber axis. Bending makes the fiber birefringent, so each paddle acts as a waveplate (`waveplate.md`) whose slow axis turns with the paddle. With about λ/4, λ/2 and λ/4 on the three paddles it turns any polarization into any other: the first quarter-wave paddle makes the light linear, the half-wave paddle sets its direction, the last quarter-wave paddle sets the ellipticity.

The retardance follows from the number of loops, the loop diameter and the wavelength of each source, so the same controller acts differently on lanes at different wavelengths.

Needs the `stokes` or `field` signal level (`polarizer.md`).

## Equations

**Bend retardance** (`eq:pc-bend`, Lefèvre 1980): a fiber of cladding radius $r$ bent to radius $R$ has the linear birefringence (as a path difference per length) $a\thinspace(r/R)^2$. Over $N$ loops, length $\ell = 2\pi N R$, the retardance in waves is

$$\Gamma = \frac{a\thinspace\ell\thinspace(r/R)^2}{\lambda} = \frac{\pi\thinspace a\thinspace N\thinspace d^2}{\lambda\thinspace D}$$

with $d = 2r$ the cladding diameter, $D = 2R$ the loop diameter, $\lambda$ the source wavelength and $a \approx 0.133$ for silica. The slow axis is normal to the paddle plane.

**Jones matrix** of the controller: the waveplates of the paddles in light order (`eq:pol-jones`, `waveplate.md`), times the insertion loss $t = 10^{-\mathrm{IL}/20}$:

$$J = t\thinspace J_W(\Gamma_K, \theta_K)\cdots J_W(\Gamma_1, \theta_1)$$

Defaults: 3 / 6 / 3 loops of 125 µm fiber on Ø56 mm paddles give $\Gamma$ = 0.27 / 0.53 / 0.27 waves at 1310 nm and 0.23 / 0.45 / 0.23 at 1550 nm.

## Assumptions & limits

- Pure linear bend birefringence. The twist of the fiber between the paddles, which adds a small circular birefringence (rotation by about 0.08 × the paddle angle, Lefèvre), is neglected: read the paddle angle as the effective slow-axis angle.
- The bend coefficient $a$ depends on the fiber (photoelastic constants); 0.133 is the value for fused silica. Real controllers come with recommended loop numbers per wavelength; check the vendor's table rather than treating the defaults as a product model.
- No bend loss (tight loops of standard fiber lose light; bend-insensitive fiber does not). `insertion_loss_db` adds a flat loss.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `loops` | $N_k$ | — | [3, 6, 3] | 1–4 paddles, 0 … 50 loops each (0 = paddle unused) |
| `angles` | $\theta_k$ | rad | [0, 0, 0] | any, one per paddle |
| `loop_diameter` | $D$ | m | 0.056 | > 0 |
| `cladding_diameter` | $d$ | m | 125 × 10⁻⁶ | > 0 |
| `bend_coefficient` | $a$ | — | 0.133 | > 0 |
| `insertion_loss_db` | IL | dB | 0 | ≥ 0 |

## Validation

- **P5** (`graph_tests.rs`, `polarization`): `eq:pc-bend` gives 0.47 waves for Lefèvre's example of a λ/2 coil (80 µm fiber, 2 turns at R = 0.85 cm, 663 nm) and half of that for one turn; the default retardances scale as 1/λ; with exact λ/4 · λ/2 · λ/4 paddles at the angles (0, (ψ + χ)/2, ψ), H light reaches the target state of orientation ψ and ellipticity χ (four targets including circular, < 10⁻⁹), with power and DOP kept.
