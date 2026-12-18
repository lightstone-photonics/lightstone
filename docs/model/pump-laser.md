---
component: pump_laser
title: Pump laser
validation: [V26]
references: [giles-desurvire-1991]
---

## What it models

A pump laser (node kind `pump_laser`) for erbium-doped fiber (`erbium-fiber.md`): continuous light at 980 nm or 1480 nm with no data on it. The pump is ordinary light in the graph. Splitters share one pump between several doped fibers, a long fiber before the doped fiber makes a remote pump, and a combiner or WDM puts it together with the signals. A pump laser can also feed the backward pump port of a doped fiber.

The light is launched into one principal mode group of the first fiber after the laser (`group`, 1 = LP01), as from a single-mode pump diode with a mode-selective coupler. Alternatively it goes into the inner cladding (`cladding`), as a multimode pump diode into a double-clad fiber.

## Equations

Power $P(t) = P_p$ (W), constant, unpolarized, wavelength $\lambda_p$. At the first fiber the whole power goes into mode group `group` and is spread over its modes in proportion to their orientations (as `mode-mux.md`). Cladding light is not in a core mode: fibers only attenuate it (their attenuation at $\lambda_p$ and extra loss), and in a doped fiber it is spread evenly over the inner cladding.

## Assumptions & limits

- No pump noise: the Er³⁺ lifetime (≈ 10 ms) averages it, and no wavelength drift.
- Cladding pump light passes fibers, splitters and combiners with their losses only; a mode-group demultiplexer removes it (it does not reach single-mode outputs).
- Pump light that reaches a photodiode is detected like other light; the photodiode warns when it is more than 1 % of the detected power.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `power` | $P_p$ | W | 0.1 | ≥ 0 |
| `wavelength` | $\lambda_p$ | m | 980 n | 960–1000 n or 1450–1500 n |
| `group` | — | — | 1 | ≥ 1, a group guided at $\lambda_p$ by the next fiber |
| `cladding` | — | — | false | true: inner cladding |

## Validation

- **E6–E9** (`graph_tests.rs`, `edfa_parts`; V26): see `erbium-fiber.md`. A shared pump split 1:2 gives each doped fiber the gain of an `edfa` with half the pump (< 10⁻⁹ dB). A 1480 nm pump through 20 km of SMF (0.25 dB/km) arrives with exactly the span loss.
