---
component: laser
title: Narrow-linewidth laser (CW, local oscillator)
validation: [V28]
references: [seimetz-coherent-2009, ip-coherent-dsp-2008]
---

## What it models

A narrow-linewidth continuous-wave laser (node kind `laser`), for example an external-cavity laser or a tunable ITLA as used in coherent transponders. It has two uses in a coherent link:

- **Transmitter laser:** its light goes to an IQ modulator (`iq-modulator.md`), which writes the data onto the field.
- **Local oscillator (LO):** its light goes to the `lo` input of a coherent front end (`coherent-frontend.md`), where it beats with the received signal.

The output carries the optical **field** $E(t)$, not only a power. This is what distinguishes it from the pump laser (`pump-laser.md`, power only) and from the EML (`eml.md`, intensity-modulated with chirp). The phase of the field wanders with the laser's phase noise, and that phase noise is what the receiver's carrier phase recovery has to follow.

The combined nodes `coherent_transmitter` and `coherent_receiver` contain the same laser model internally (`coherent-transmitter.md`, `coherent-receiver.md`).

## Equations

**Field** (`eq:laser-field`):

$$E(t) = \sqrt{P}\thinspace e^{j\varphi(t)}$$

with $P$ the output power, and the field along the emitted polarization `stokes`.

**Phase noise.** The phase is a Wiener process (a random walk), the standard model of a semiconductor laser's quantum phase noise:

$$\varphi_{k+1} = \varphi_k + \Delta\varphi_k, \qquad \Delta\varphi_k \sim \mathcal N\bigl(0,\thinspace 2\pi\Delta\nu\thinspace T_s\bigr)$$

Here $T_s = 1/f_s$ is the sample interval and $\Delta\nu$ the full width at half maximum of the laser line. A Wiener phase has a Lorentzian line of FWHM $\Delta\nu$, and the phase difference over a time $\tau$ has variance $2\pi\Delta\nu\tau$. Two lasers (transmitter and LO) of linewidths $\Delta\nu_1$ and $\Delta\nu_2$ give a beat phase of linewidth $\Delta\nu_1 + \Delta\nu_2$.

The simulation grid is periodic (one pattern repeats). A random walk does not end where it started, so its linear trend is removed (a Brownian bridge): $\varphi_k \leftarrow \varphi_k - \varphi_N\thinspace k/N$. This adds a constant frequency shift of RMS $\sqrt{\Delta\nu/(2\pi T_{pattern})}$, for example 250 kHz for 100 kHz linewidth and a pattern of 8191 symbols at 32 GBd. The receiver tracks it like any other frequency offset.

**Frequency.** The carrier frequency is $\nu = c/\lambda + f_{off}$. The offset $f_{off}$ moves the carrier by a fixed amount, as when the LO of a receiver is not tuned exactly to the signal. It is stored as a shifted wavelength $\lambda' = c/\nu$, so it works the same wherever the light goes.

**Spectrum.** The optical spectrum analyzer shows a Gaussian line of RMS width $\Delta\nu/2$ (as for the EML, `eq:eml-linewidth`). A Lorentzian line has no finite RMS width, so this is only a display width. The field itself carries the exact phase noise.

**Typical numbers.** At 32 GBd ($T = 31.25$ ps) and $\Delta\nu = 100$ kHz per laser, the beat phase changes by $\sigma = \sqrt{2\pi \cdot 200\thinspace\text{kHz} \cdot T} = 6.3$ mrad RMS per symbol. Over a phase-recovery window of 32 symbols that adds up to 35 mrad. At 5 MHz per laser the walk is 44 mrad per symbol, and a 64-symbol window loses track (cycle slips, `coherent-dsp.md`).

## Assumptions & limits

- No relative intensity noise and no frequency drift. The phase noise is white-frequency noise only: no 1/f frequency noise and no mode hops.
- The field is ideal-coherent between samples. Linewidths approaching the sample rate are not meaningful.
- One polarization state (the emitted `stokes`). Polarization elements between the laser and the next part change it.
- The laser itself has no output isolator or back-reflection sensitivity.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `power_dbm` | $P$ | dBm | 13 | finite |
| `wavelength` | $\lambda$ | m | 1550 n | 1000 … 1700 n |
| `frequency_offset` | $f_{off}$ | Hz | 0 | \|f\| < 1 THz |
| `linewidth` | $\Delta\nu$ | Hz | 100 k | ≥ 0 (0 = no phase noise) |
| `stokes` | — | — | [1, 1, 0, 0] (linear H) | S₀ > 0 |
| `seed` | — | — | 7 | phase-noise realization |

Typical values: an external-cavity or ITLA laser has 10–300 kHz linewidth and 13–17 dBm output. A DFB laser has 1–10 MHz, which is too much for 16-QAM at 32 GBd with simple phase recovery.

## Validation

- **C4** (`graph_tests.rs`, `coherent`; V28): a `laser` with seed $s \oplus$ `LO_PHASE_SEED` $\oplus$ `LASER_PHASE_SEED` reproduces the internal LO of a `coherent_receiver` with seed $s$, and a `laser` with seed 7 the internal laser of a `coherent_transmitter` with seed 7. Through 80 km, an EDFA, a front end and the DSP the parts give the combined nodes' SNR within 0.02 dB and the same bit errors, with 1 MHz linewidths and a 300 MHz LO offset.
- **C3:** the SNR falls with the linewidth (0, 1, 10 MHz), and phase recovery beats a fixed phase by more than 3 dB at 1 MHz.
- The Wiener model is the textbook model of laser phase noise (Ip et al. 2008). It has not been compared with a measured laser here.
