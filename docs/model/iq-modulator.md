---
component: iq_modulator
title: IQ modulator (nested Mach–Zehnder)
validation: [V28, V29]
references: [seimetz-coherent-2009, ip-coherent-dsp-2008]
---

## What it models

The IQ modulator of a coherent transmitter (node kind `iq_modulator`): a nested Mach–Zehnder modulator, as made in lithium niobate, indium phosphide or silicon. The light of a laser (`laser.md`) enters at `in` and is split in two. Each half passes a Mach–Zehnder modulator (MZM) biased at its null, one driven by $V_I$ at input `i`, the other by $V_Q$ at input `q` (`iq-dac.md`). A 90° phase shift between the two arms, and the recombination, give the field

$$E_{out} \propto \text{(in-phase part)} + j\thinspace\text{(quadrature part)}$$

So the drive voltages set the real and imaginary part of the optical field directly. That is what makes any point of a QAM constellation reachable.

## Equations

**One MZM at its null** (`eq:iq-mzm`). A push-pull MZM biased at the transmission null has the field transmission

$$t(V) = \sin\Bigl(\frac{\pi}{2}\thinspace\frac{V}{V_\pi}\Bigr)$$

$V_\pi$ is the voltage that takes the modulator from null to full transmission. $t$ is odd in $V$: positive and negative drive give fields of opposite sign, a 180° phase step. This is how a binary drive gives BPSK on each axis.

**Nested MZM.** The input splits into two halves (field $1/\sqrt2$ each), each child MZM transmits $t(V)$, and the outputs recombine with 90° phase difference (again $1/\sqrt2$):

$$E_{out}(t) = E_{in}(t)\thinspace\sqrt{T_{IL}}\thinspace\tfrac12\Bigl[t\bigl(V_I(t)\bigr) + j\thinspace t\bigl(V_Q(t)\bigr)\Bigr]$$

with $T_{IL} = 10^{-IL/10}$ the excess insertion loss (waveguides, couplers, fiber pigtails).

**Bias errors** (`eq:iq-bias`). The bias points drift (see `bias-controller.md`). With errors $\varepsilon_I$, $\varepsilon_Q$ of the child modulators and $\varepsilon_\text{quad}$ of the quadrature phase, all in units of $V_\pi$:

$$E_{out}(t) = E_{in}(t)\thinspace\sqrt{T_{IL}}\thinspace\tfrac12\Bigl[t\bigl(V_I + \varepsilon_I V_\pi\bigr) + j\thinspace e^{j\pi\varepsilon_\text{quad}}\thinspace t\bigl(V_Q + \varepsilon_Q V_\pi\bigr)\Bigr]$$

An error in a child modulator moves its operating point away from the null: carrier leaks through, and the transfer becomes asymmetric. A quadrature error shears the constellation. Without errors the formula is the one above, to rounding.

**Modulation loss.** Even a lossless modulator transmits only part of the laser power, because the child MZMs work near their null:
- QPSK, outer levels $V = \pm V_{pp}/2$: $|E_{out}/E_{in}|^2 = \tfrac12 \sin^2(\tfrac{\pi}{2}x)$ with the drive swing $x = V_{pp}/(2V_\pi)$. That is −9.9 dB at $x = 0.3$, −6 dB at $x = 0.5$ and −3 dB at $x = 1$ (full swing, the minimum).
- 16-QAM: the inner levels carry less power. At $x = 0.3$ the average is −12.4 dB.

RRC drive spends time between the levels, so the average output power is a little lower again. In the example `coherent-parts-32gbd`, 16 dBm of laser power, 5 dB insertion loss and $x = 0.3$ give 0.6 dBm of QPSK into the fiber.

**Compression.** The sine compresses large drive values. For small $x$ the transfer is nearly linear and the constellation keeps its shape, but the modulation loss is high. Driving harder gains power and loses linearity:
- 16-QAM's inner and outer levels should have the amplitude ratio 1/3. After the sine they have $\sin(\tfrac{\pi}{6}x)/\sin(\tfrac{\pi}{2}x)$: 0.345 at $x = 0.3$ and 0.428 at $x = 0.8$.
- The equalizer in the receiver is linear and cannot undo this. In the parts example, 16-QAM with $V_{pp}$ = 4.8 V ($x = 0.8$) reaches only 19.1 dB SNR, against 30.8 dB at 1.8 V.
- QPSK has only outer levels and is insensitive to compression at the symbol centres. Its RRC overshoots between symbols are compressed, though, which adds intersymbol interference: in the combined example, $x = 0.3$ costs QPSK 3.7 dB SNR against a linear modulator (V28, `coherent-transmitter.md`).

## Assumptions & limits

- Ideal bias at the null and perfect 90° between the arms by default; bias errors are static (`bias_error_*`, or wired from a `bias_controller`). Equal arms: no IQ imbalance beyond the bias errors, infinite extinction ratio. The quadrature phase shifter is assumed to have the same $V_\pi$.
- The modulator's bandwidth is part of the DAC's (`iq-dac.md`). The modulator itself acts instantaneously.
- The light at `in` must come from one `laser` directly, or through attenuators and polarization elements. Their loss and polarization change are taken over. Light that already passed a fiber is refused, and so is light from IM/DD sources (VCSEL, EML), which carry no field.
- Polarization-independent: the output keeps the input's polarization (a real LiNbO₃ modulator passes only one, so align the laser to it).
- No residual chirp: the push-pull drive gives a real field transmission per arm.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `v_pi` | $V_\pi$ | V | 3 | > 0 |
| `insertion_loss_db` | $IL$ | dB | 5 | ≥ 0 |
| `bias_error_i`, `bias_error_q` | $\varepsilon_I$, $\varepsilon_Q$ | $V_\pi$ | 0 | −2 … 2 |
| `bias_error_quad` | $\varepsilon_\text{quad}$ | $V_\pi$ | 0 | −2 … 2 |
| `bias_ports` | — | — | false | adds the inputs `bias_i`, `bias_q`, `bias_quad` (volts), added to the static errors |

Typical values: lithium-niobate IQ modulators have $V_\pi$ ≈ 2.5–4 V and 4–6 dB insertion loss, InP modulators lower $V_\pi$ and higher loss.

## Validation

- **C4** (`graph_tests.rs`, `coherent`; V28): laser, IQ DAC and IQ modulator with $V_{pp}$ = 2.4 V and $V_\pi$ = 3 V ($x = 0.4$) reproduce the combined transmitter at drive swing 0.4 within 0.02 dB SNR and with the same bit errors. The output power with 16 dBm laser power and 5 dB insertion loss lies between −1 and 5 dBm for QPSK and 16-QAM, as the modulation loss above.
- **C5:** noise-free, 16-QAM through the parts and 80 km is error-free.
- **V29** (`graph_tests.rs`, `bias_and_isolator`): without drive the output power equals the closed form of the carrier leakage for five combinations of bias errors (within 10⁻⁹); zero errors reproduce the unbiased result exactly; a quadrature error of 0.1 $V_\pi$ or opposite I and Q errors of 0.1 $V_\pi$ lower the recovered SNR by more than 3 dB.
- The nested-MZM transfer is the textbook model (Seimetz 2009). It has not been compared with a measured modulator here.
