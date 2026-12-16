---
component: pbc
title: Polarization beam combiner
validation: [V24]
references: [hecht-optics, collett-polarized-light]
---

## What it models

A polarization beam combiner (node kind `pbc`), a polarization beam splitter used backwards: light at input `x` leaves polarized along its axis, light at input `y` orthogonal to it, both on one output. In a polarization-multiplexed transmitter it puts two channels on orthogonal polarizations of one fiber, doubling the capacity of one wavelength.

Needs the `stokes` or `field` signal level (`polarizer.md`).

## Equations

Input `x` passes the polarizer $J_P(\theta)$, input `y` the polarizer $J_P(\theta + \pi/2)$ (`eq:pol-jones`, `polarizer.md`); the two are added incoherently on the output (each source stays its own contribution). Here $\theta$ is the angle of the `x` axis (rad). A source that is not polarized along the input's axis loses the rest, as in a real combiner (Malus' law).

## Assumptions & limits

- Different lasers on the two inputs (mutually incoherent). If the same source reaches both inputs, the node warns: its two parts are added without interference, which is not what one laser split in two would do (coherent combination is a later step).

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `angle` | $\theta$ | rad | 0 | any |
| `extinction_db` | $ER$ | dB | 40 | ≥ 0 |
| `insertion_loss_db` | $IL$ | dB | 0 | ≥ 0 |

## Validation

- **V24a** and **P4** (`graph_tests.rs`, `polarization`): with two EMLs on X and Y the combined light has DOP 0 for equal powers, its trajectory lies on the $s_1$ axis, and a PBS separates the two exactly (`pbs.md`).
