---
component: mode_demux
title: Mode-group demultiplexer
validation: [V25]
references: [birks-photonic-lantern-2015, benyahya-mgdm-2018]
---

## What it models

A mode-group demultiplexer (node kind `mode_demux`) separates the principal mode groups of a few-mode fiber (`fmf.md`) onto its outputs: output k carries group `groups[k]`, ready for its own receiver. It is the reverse of the multiplexer (`mode-mux.md`), and like it lets part of the neighbouring groups through.

## Equations

**Output k** (`eq:mg-mux`, the same matrix as the multiplexer), for group $g = $ `groups[k]`: every mode bin of group $g$ passes with $t(1 - n x)$, every bin of an adjacent group $g \pm 1$ with $t x$, and all other groups are blocked. Here $x = 10^{X/10}$, $t = 10^{-\mathrm{IL}/10}$ and $n$ the number of adjacent groups. The bins keep their delays and their delay spread, so light that coupled between groups in the fiber keeps its spread-out arrival.

## Assumptions & limits

- The input must be light guided in a fiber. Connect the outputs to receivers. A fiber after the demultiplexer must have the same core as the few-mode fiber before it.
- Light in groups that no output takes is lost.
- No mode-dependent loss and no wavelength dependence.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `groups` | — | — | [1, 2, 3] | 1–8 distinct groups (1 = LP01); one output `out0` … per group |
| `insertion_loss_db` | IL | dB | 1 | ≥ 0 |
| `crosstalk_db` | $X$ | dB | −20 | ≤ −3 |

## Validation

- **M1, M2, M3** (`graph_tests.rs`, `sdm`): see `mode-mux.md` and `fmf.md` (V25).
