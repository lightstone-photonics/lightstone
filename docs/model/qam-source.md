---
component: qam_source
title: QAM symbol source
validation: [V28, V32]
references: [proakis-digital-communications]
---

## What it models

The data of a coherent transmitter (node kind `qam_source`): random QAM symbols, one per symbol of the simulation grid. The output is a data wire, so the same symbols can go to several places:
- **The transmitter:** a coherent transmitter (`coherent-transmitter.md`) or an IQ DAC (`iq-dac.md`).
- **The receiver's `ref` input:** the coherent receiver (`coherent-receiver.md`) or the coherent DSP (`coherent-dsp.md`), which aligns to the symbols and counts the errors.

QPSK carries 2 bits per symbol, 64 Gb/s at 32 GBd on one polarization. 16-QAM carries 4 bits per symbol, 128 Gb/s.

## Equations

**Symbols.** The symbols $s \in \lbrace 0, \dots, M-1\rbrace$ are drawn uniformly and independently with a seeded random generator, one per symbol of the grid ($N$ = pattern length × periods). The sequence repeats with the simulation grid.

**Mapping.** A symbol has $\log_2 M$ bits. The low $\log_2 M / 2$ bits select the in-phase level, the high bits the quadrature level. Each axis is Gray coded, so that neighbouring levels differ in one bit:

| Axis bits | QPSK level | 16-QAM level |
|---|---|---|
| 0 / 00 | $-1/\sqrt2$ | $-3/\sqrt{10}$ |
| 1 / 01 | $+1/\sqrt2$ | $-1/\sqrt{10}$ |
| 11 | | $+1/\sqrt{10}$ |
| 10 | | $+3/\sqrt{10}$ |

So the 16-QAM symbol 0b1101 has the in-phase bits 01 (level $-1/\sqrt{10}$) and the quadrature bits 11 ($+1/\sqrt{10}$). Every pair of nearest neighbours in the constellation differs in exactly one bit. A symbol error to a neighbour, the most likely error at useful SNR, costs one bit.

**Energy.** The points have unit mean energy $E_s = 1$: QPSK $(\pm 1 \pm j)/\sqrt 2$, 16-QAM $(a + jb)/\sqrt{10}$ with $a, b \in \lbrace\pm1, \pm3\rbrace$. The minimum distance between points is $\sqrt 2$ for QPSK and $2/\sqrt{10}$ = 0.63 for 16-QAM. That is why 16-QAM needs about 7 dB more SNR for the same BER: $20\log_{10}(\sqrt2 / 0.63) = 7.0$ dB.

**Theoretical BER** for Gaussian noise at $\mathrm{SNR} = E_s/N_0$, with Gray mapping (used by the receiver's `ber_from_snr`):
- QPSK: $\mathrm{BER} = Q(\sqrt{\mathrm{SNR}})$, exact.
- 16-QAM: $\mathrm{BER} = \tfrac34 Q(\sqrt{\mathrm{SNR}/5}) + \tfrac12 Q(3\sqrt{\mathrm{SNR}/5}) - \tfrac14 Q(5\sqrt{\mathrm{SNR}/5})$, exact for Gray mapping.

Per bit, $E_b/N_0 = \mathrm{SNR}/\log_2 M$. A BER of 10⁻³ needs an SNR of 9.8 dB for QPSK and 16.5 dB for 16-QAM.

**Dual polarization.** With `dual_polarization` the source also draws the Y symbols, from the same generator after the X symbols, so switching it on does not change X. A coherent transmitter then sends both polarizations (`coherent-transmitter.md`), and the coherent receiver uses both as references.

## Assumptions & limits

- **Random symbols** rather than a standard test pattern (no PRBS is defined for QAM here). A run has $N$ symbols, so counted error rates below about $10/(N \log_2 M)$ are not meaningful (`coherent-dsp.md`).
- **Square constellations only:** no probabilistic or geometric shaping, no pilots, no differential coding. The receiver resolves the phase ambiguity with the reference.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `format` | — | — | `qpsk` | `qpsk`, `16qam` |
| `seed` | — | — | 1 | any |
| `dual_polarization` | — | — | false | true: independent symbols for X and Y (the X symbols stay the same) |

## Validation

- **C0** (`graph_tests.rs`, `coherent`; V28): every symbol maps to its point and the decision maps it back; nearest neighbours differ in exactly one bit; unit mean energy.
- **C2:** the counted BER of QPSK and 16-QAM with Gaussian noise equals the formulas above at the analytic SNR, within the statistical error.
