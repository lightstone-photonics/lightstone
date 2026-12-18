---
component: erbium_fiber
title: Erbium-doped fiber
validation: [V26]
references: [giles-desurvire-1991, saleh-edfa-1990]
---

## What it models

The doped fiber of an EDFA without its own pump (node kind `erbium_fiber`). The pump comes from pump lasers in the graph (`pump-laser.md`):
- **Forward pump:** pump light on `pump_fwd` (with `forward_pump`, the default; a built-in WDM coupler), or on `in` together with the signals (through your own combiner or WDM).
- **Backward pump:** pump light on `pump_bwd` (with `backward_pump`), entering at the fiber's output end and travelling toward the input.
- **Bidirectional:** both at once.

This builds amplifiers that the all-in-one `edfa` (`edfa.md`) cannot: backward or bidirectional pumping, one pump shared between several doped fibers or cores, and remote pumping over a link. The physics is that of `edfa.md`, the same code: rate and propagation equations with radial overlap integrals, ASE in both directions, and output ASE that travels on as light.

## Equations

As `edfa.md` (`eq:edfa-rate`, `eq:edfa-gain`, `eq:edfa-ase`). Every pump contribution becomes a pump light with its own intensity $\psi(r)$:
- **Core mode pump:** from its mode bins (the mode solver's fields at the pump wavelength).
- **Not yet in a fiber:** from its launch group.
- **Cladding pump:** uniform over the inner cladding.

Forward pumps start at $z = 0$, backward pumps at $z = L$ (the solver's backward sweep, which also carries the backward ASE). Remaining forward pump light leaves at `out` in its modes. Remaining backward pump light leaves at the input end and is reported, not routed: the engine propagates forward only.

## Assumptions & limits

- As `edfa.md`.
- The input half of `insertion_loss_db` also applies to forward pump light. The default is 0 dB (a bare doped fiber; use couplers or attenuators for the losses).
- Light other than pump light on `pump_bwd` is an error.

## Parameters

The doped-fiber parameters of `edfa.md` (length, Er density, lifetime, doping profile, core, cladding radius, filter bandwidth, steps, ASE bins, `ase`), plus:

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `forward_pump` | — | — | true | true: input `pump_fwd` (pump light only) |
| `backward_pump` | — | — | false | true: input `pump_bwd` (pump light only) |
| `insertion_loss_db` | — | dB | 0 | ≥ 0 |

## Validation

V26 (`graph_tests.rs`, `edfa_parts`):
- **E6:** `pump_laser` → `pump_fwd` of an `erbium_fiber` equals `edfa` with the same pump (gain, NF, output power, remaining pump; < 10⁻⁹), and equals the same pump through a combiner into `in`. The photodiode warns about the remaining pump light.
- **E7:** 10 m, 100 mW at 980 nm. At −30 dBm the small-signal gain is the same for forward, backward and bidirectional pumping (26.35 dB). The noise figure is lowest forward (3.36 dB), highest backward (3.52 dB), with bidirectional between (3.43 dB). At +5 dBm backward pumping gives slightly more output power (48.31 vs 48.26 mW) and a higher noise figure (5.24 vs 3.84 dB). These are the textbook trends, here small because the fiber is short.
- **E8:** shared pump: one 200 mW pump split 1:2 gives each doped fiber the gain of an `edfa` with 100 mW.
- **Example** `links/edfa-pumps.json`: a shared 980 nm forward pump and a backward pump.
- **E9:** remote pump: 300 mW at 1480 nm through 20 km of SMF at 0.25 dB/km arrives as 94.9 mW, and the gain equals an `edfa` with that pump.
