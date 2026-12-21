---
component: iq_dac
title: IQ DAC and driver
validation: [V28]
references: [seimetz-coherent-2009, proakis-digital-communications]
---

## What it models

The digital-to-analog converter and the driver amplifiers of a coherent transmitter (node kind `iq_dac`). It turns QAM symbols (`qam-source.md`) into the two drive voltages of an IQ modulator (`iq-modulator.md`): $V_I(t)$ at output `i` for the in-phase modulator and $V_Q(t)$ at output `q` for the quadrature modulator.

Real transponders shape the symbols digitally before the DAC, usually with root-raised-cosine (RRC) pulses. These Nyquist pulses keep the optical spectrum within $(1 + \beta)R_s$ and cause no intersymbol interference after the matched filter in the receiver. As an alternative, `pulse: nrz` gives rectangular symbols, as from a binary driver without digital shaping.

The outputs are ordinary electrical wires (voltage). An electrical spectrum analyzer or a scope can show them, and an electrical filter between DAC and modulator acts on them.

## Equations

**Levels** (`eq:iq-dac`). Each QAM symbol has an in-phase and a quadrature index (`qam-source.md`, Gray coded per axis). Per axis the index $m = 0 \dots \sqrt M - 1$ maps to the level

$$d_m = -1 + \frac{2m}{\sqrt M - 1}$$

QPSK has the levels ±1. 16-QAM has −1, −1/3, 1/3 and 1.

**RRC pulses.** The levels sit as impulses at the symbol centres $kT$ and are filtered with the RRC response of roll-off $\beta$:

- $H_{RRC}(f) = 1$ for $|f| \le (1-\beta)/(2T)$;
- $H_{RRC}(f) = \sqrt{\tfrac12\bigl[1 + \cos\bigl(\tfrac{\pi T}{\beta}(|f| - \tfrac{1-\beta}{2T})\bigr)\bigr]}$ for $(1-\beta)/(2T) < |f| < (1+\beta)/(2T)$;
- $H_{RRC}(f) = 0$ above.

$H_{RRC}(0) = 1$, so a long run of one level gives exactly that level. One RRC pulse alone does not have zero crossings at the other symbol centres, but RRC·RRC (transmitter and matched receiver filter) is a raised cosine, which does. At 32 GBd and β = 0.1 the drive is flat up to 14.4 GHz and zero above 17.6 GHz.

**NRZ.** Rectangular symbols of width $T$ (the same synthesis as the IM/DD driver, `driver.md`).

**Bandwidth.** Both pulse shapes then pass a 4th-order Bessel–Thomson response with −3 dB at `bandwidth` (`bessel-thomson.md`). It stands for the DAC's analog bandwidth, the driver and the modulator's electrode, lumped together.

**Voltage.**

$$V_{I,Q}(t) = \frac{V_{pp}}{2}\thinspace d_{I,Q}(t)$$

$V_{pp}$ is the peak-to-peak voltage between the outer nominal levels. RRC pulses overshoot between symbols, so the waveform's actual peaks exceed $\pm V_{pp}/2$. The IQ modulator's sine transfer then compresses those peaks.

## Assumptions & limits

- Ideal DAC: no quantization (effective number of bits), no clock jitter, no sample-and-hold response other than the bandwidth.
- I and Q are identical channels: no gain imbalance and no skew between them. Skew can be added with a delay in one branch, for example the `rust_example` component (gain and delay, `rust-example.md`).
- No digital pre-emphasis or pre-distortion of the modulator's sine.
- The RRC is applied on the simulation grid, so the pulse is periodic with the pattern (no truncation).

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `v_pp` | $V_{pp}$ | V | 1.8 | ≥ 0 |
| `bandwidth` | $f_m$ | Hz | 25 G | > 0 |
| `pulse` | — | — | `rrc` | `rrc`, `nrz` |
| `rolloff` | $\beta$ | — | 0.1 | 0 … 1 |

With the IQ modulator's default $V_\pi$ = 3 V, the default $V_{pp}$ = 1.8 V gives the drive swing $V_{pp}/(2V_\pi) = 0.3$ of the combined `coherent_transmitter`.

## Validation

- **C4** (`graph_tests.rs`, `coherent`; V28): DAC and IQ modulator reproduce the combined transmitter (same drive synthesis) within 0.02 dB SNR after 80 km and the receiver.
- **C5:** with unlimited bandwidth and no noise, 16-QAM through DAC, modulator, 80 km and the receiver parts is error-free.
- The RRC response is the textbook definition (Proakis). The DAC is not compared with a measured DAC here.
