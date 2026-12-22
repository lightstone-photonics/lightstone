---
component: bias_controller
title: Bias controller (IQ modulator)
validation: [V29]
references: [seimetz-coherent-2009]
---

## What it models

The automatic bias controller of an IQ modulator (node kind `bias_controller`). A nested Mach–Zehnder modulator has three bias points: one in each child modulator (I and Q), which belong at the transmission null, and the phase between them, which belongs at exactly 90°. In lithium-niobate and InP modulators these points drift with temperature and charge, over minutes to hours. A bias controller adds a small dither tone (about 1 kHz) to each bias voltage, watches a tap of the output, and moves the voltages until the dither signal vanishes. Without it (open loop) the bias is wherever the drift left it.

At the time scale of a symbol the drift is static. The simulation therefore models what the controller leaves behind: the net deviation of each bias point from its optimum, as a DC voltage on the ports `bias_i`, `bias_q`, `bias_quad`. They connect to the same-named inputs of an `iq_modulator` with `bias_ports: true`.

## Equations

**Bias errors left by the controller** (`eq:bias-controller`), in volts:

$$\varepsilon_k = \begin{cases} \pm r & \text{locked (alternating signs, } k = I, Q, \text{quad)}\\ d_k & \text{open loop}\end{cases}$$

$r$ is the lock residual `lock_residual_v` and $d_k$ the open-loop drift `drift_i_v`, `drift_q_v`, `drift_quad_v`. The modulator divides the voltages by its $V_\pi$ and applies them as bias errors (`iq-modulator.md`, `eq:iq-bias`).

**Effect of the errors.** A bias error in a child modulator leaks carrier into the output even without drive. At zero drive the output power is

$$P_\text{out} = P_\text{in}\thinspace T_{IL}\thinspace\tfrac14\bigl|\sin(\tfrac\pi2\varepsilon_I) + j\thinspace e^{j\pi\varepsilon_\text{quad}}\sin(\tfrac\pi2\varepsilon_Q)\bigr|^2$$

with the errors in units of $V_\pi$. In a modulated signal the same errors shift the constellation and, for a quadrature error, shear it from a square into a rhombus. A single complex equalizer tap cannot remove this.

## Assumptions & limits

- The loop is not simulated as a feedback in time: graphs cannot contain loops, and the drift is static at the symbol scale. The node gives the end state of the loop (residual) or the open-loop drift.
- The residual has fixed small values with alternating signs; the true residual of a dither lock is noise-like and depends on dither amplitude and integration time.
- The drift defaults (0.3 V, −0.24 V, 0.45 V for a 3 V modulator: 10 %, 8 % and 15 % of $V_\pi$) are illustrative; real drift depends on the device and on time.
- No bias-tee low-frequency cutoff and no dither modulation on the signal.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `locked` | — | — | true | closed loop or open loop |
| `lock_residual_v` | $r$ | V | 0.01 | ≥ 0 |
| `drift_i_v` | $d_I$ | V | 0.3 | finite |
| `drift_q_v` | $d_Q$ | V | −0.24 | finite |
| `drift_quad_v` | $d_\text{quad}$ | V | 0.45 | finite |

## Validation

- **V29** (`graph_tests.rs`, `bias_and_isolator`): the controller's voltages on the bias ports give exactly the same output power as the same errors given as static parameters of the modulator; locked, the carrier leakage is more than 10³ times smaller than with the open-loop drift; a controller wired to a modulator without `bias_ports` is refused.
