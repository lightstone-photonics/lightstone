---
component: optical_isolator
title: Optical isolator
validation: [R3, V29]
references: []
---

## What it models

An optical isolator (node kind `optical_isolator`) lets light pass from `in` to `out` and blocks light travelling backwards. It protects lasers and amplifiers from back-reflections of connectors, facets and splices. Reflected light that re-enters a laser cavity can make it unstable (mode hops, noise) and, at high power, can destroy the laser or the pump diode of an amplifier. In a real setup an isolator follows every laser and every amplifier output.

## Equations

**Forward transmission** (`eq:isolator`):

$$P_\text{out}(t) = T\thinspace P_\text{in}(t),\qquad T = 10^{-IL/10}$$

$IL$ is the insertion loss `insertion_loss_db` (dB). The isolator acts like an attenuator of $IL$ dB in the forward direction and does not change polarization, spectrum or mode distribution.

**Backward transmission.** Light travelling backwards is attenuated by the isolation $I$ (`isolation_db`, dB):

$$P_\text{back,out} = 10^{-I/10}\thinspace P_\text{back,in}$$

The simulation has no backward light, because no component reflects. The isolation is therefore not used in any result. It is shown on the node and in the 3D bench, which warns when a laser or amplifier feeds a reflective part without an isolator in between.

## Assumptions & limits

- Forward loss only. Polarization-dependent loss, polarization-mode dispersion and wavelength dependence of the isolator are not modelled; a fiber isolator has about 0.1 dB of polarization-dependent loss.
- No reflections anywhere in the simulation: the isolator cannot change a result except by its insertion loss.
- The bench's missing-isolator check is a rule on the graph (a source followed by a reflective part), not a simulation of reflections. It is a reminder, not a safety assessment.
- A single-stage isolator gives about 30 dB isolation, a two-stage one about 50 dB. Free-space isolators with polarizers work on one linear polarization only; this model is the polarization-insensitive fiber type.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `insertion_loss_db` | $IL$ | dB | 0.5 | ≥ 0 |
| `isolation_db` | $I$ | dB | 30 | ≥ 0 |

## Validation

- **R3** (`graph_tests.rs`): an isolator of $IL$ dB gives exactly the same power as an attenuator of $IL$ dB.
- **V29** (`graph_tests.rs`, `bias_and_isolator`): the power after the isolator is the input power minus $IL$ (10 dBm − 0.7 dB = 9.3 dBm), the default loss is 0.5 dB, and a negative loss is refused.
