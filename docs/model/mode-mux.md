---
component: mode_mux
title: Mode-group multiplexer
validation: [V25]
references: [birks-photonic-lantern-2015, benyahya-mgdm-2018]
---

## What it models

A mode-group multiplexer (node kind `mode_mux`) launches each of its inputs into one principal mode group of the following few-mode fiber (`fmf.md`). Real devices are photonic lanterns (several single-mode cores tapered into one few-mode core) or multi-plane light converters. Input k goes into group `groups[k]`, for example LP01, LP11 and LP21 + LP02 for groups 1, 2 and 3.

A real device puts part of each input into the neighbouring groups. That part is crosstalk once the light reaches the receivers.

## Equations

**Launch of port k** (`eq:mg-mux`), into group $g = $ `groups[k]`:

$$P_{g} = t\thinspace(1 - n x)\thinspace P_{\mathrm{in}}, \qquad P_{g\pm1} = t\thinspace x\thinspace P_{\mathrm{in}}, \qquad x = 10^{X/10},\ t = 10^{-\mathrm{IL}/10}$$

Here $X$ = `crosstalk_db` is the lumped power into each adjacent group (dB), $n$ the number of adjacent groups (1 for group 1, else 2), and IL the insertion loss (dB). The first fiber after the multiplexer spreads each group's power over that group's modes, in proportion to their number of orientations. This launch replaces the beam overlap of a transmitter at a fiber facet (`connector.md`).

## Assumptions & limits

- The inputs are single-mode pigtails. Connect transmitters directly, or through connectors and attenuators; a fiber before the multiplexer is not modeled (the engine stops). A connector between the multiplexer and the fiber only adds its loss; its offset is ignored.
- Crosstalk only into adjacent groups, the same for every port. Light launched into groups the fiber does not guide is lost, with a warning.
- No mode-dependent loss and no wavelength dependence.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `groups` | — | — | [1, 2, 3] | 1–8 distinct groups (1 = LP01); one input `in0` … per group |
| `insertion_loss_db` | IL | dB | 1 | ≥ 0 |
| `crosstalk_db` | $X$ | dB | −20 | ≤ −3 |

Defaults are of the order of published photonic lanterns and multi-plane light converters (insertion loss around 1 dB, crosstalk −15 … −25 dB). They are not a specific device.

## Validation

- **M1** (`graph_tests.rs`, `sdm`): three EMLs through `mode_mux`, 2 km `fmf` without coupling, `mode_demux` and three receivers. Each receiver gets Σ_h mux(j→h)·demux(k←h)·T of channel j, exactly (< 10⁻¹²). With the defaults the neighbouring channels arrive about 17 dB below the wanted one (V25).
