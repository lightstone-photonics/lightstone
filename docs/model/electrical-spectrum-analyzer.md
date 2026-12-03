---
component: electrical-spectrum-analyzer
title: Electrical spectrum analyzer
validation: [S1, S3]
references: []
---

## What it models

The electrical spectrum analyzer (ESA, node kind `electrical_spectrum_analyzer`) shows the power spectral density of the electrical signal at its input versus frequency, separately for the signal and for the noise, with the SNR and the signal and noise RMS. It observes only (monitor inputs). It has 1 to 4 channels: CH1 is the input `in`, CH2 … CH4 are `in2` … `in4` (parameter `channels`). With two or more channels it also compares each channel with CH1: gain, phase and group delay versus frequency, for example before and after a filter (`eq:esa-transfer`). In the editor it shows an instrument readout and a small trace screen on the node, and a scope view with Spectrum, Time and Transfer tabs in the inspector (see *Scope view* below).

## Equations

**Power spectral densities** (`eq:esa-psd`), one-sided, in unit²/Hz (V²/Hz after the TIA):

- Signal: the periodogram of the noiseless periodic waveform, $S_x(f_k) = 2|X_k|^2/(N^2\Delta f)$ for $k > 0$; the DC value is reported separately. Here $X_k$ is the $k$-th DFT coefficient of the noiseless waveform, $N$ the number of samples, $\Delta f$ the DFT bin spacing in Hz (sample rate / $N$), $k = 0 \dots N/2$ the bin index and $f_k = k\thinspace\Delta f$ its frequency. The factor 2 folds negative frequencies onto positive ones (one-sided PSD); the Nyquist bin $k = N/2$ has no negative partner and is counted once.
- Noise: from the noise terms, time-averaged, $S_n(f) = \sum g^2\thinspace\bar S\thinspace|H(f)|^2$. The sum runs over the noise terms; for each, $\bar S$ is its time-averaged one-sided PSD at the point of generation in unit²/Hz, $g$ the gain and $H(f)$ the transfer function it has passed since then. A noise realization after a nonlinear block enters through its periodogram.
- Both are averaged over display bins of width $\mathrm{RBW} = f_\text{stop}/\text{points}$. Here the RBW is in Hz, $f_\text{stop}$ is the stop frequency in Hz (`stop_rel` × symbol rate; the start is 0) and points the number of display bins (`points`). The PRBS signal is a line spectrum with lines $R_s/8191$ apart (6.5 MHz), where $R_s$ is the symbol rate in Bd and 8191 the pattern period in symbols; averaging over the RBW gives its envelope.
- $\int S_n\thinspace df = \overline{\sigma^2(t)}$ and $\int S_x\thinspace df$ = the variance of the noiseless waveform. Here σ(t) is the RMS noise versus time and the overline denotes the time average. SNR = their ratio.

**Transfer function** (`eq:esa-transfer`), channel $k \ge 2$ against CH1: from the noiseless spectra $X_1$ and $X_k$ (FFT bins $j$),

1. the delay $\tau_0$ is the peak of their circular cross-correlation $\mathcal{F}^{-1}\lbrace X_k X_1^*\rbrace$ (DC removed), refined by a parabola through the three samples at the peak;
2. per display bin $B$, with $\tau_0$ removed,

$$H_k(B) = \frac{\sum_{j \in B} X_k(f_j)\thinspace X_1^*(f_j)\thinspace e^{\thinspace j 2\pi f_j \tau_0}}{\sum_{j \in B} |X_1(f_j)|^2}$$

3. gain $20\log_{10}|H_k|$ in dB, phase $\arg H_k$ unwrapped along frequency (the linear phase of $\tau_0$ removed), and group delay $\tau_g = \tau_0 - \frac{1}{2\pi}\frac{d\arg H_k}{df}$, the phase difference over ±3 display bins;
4. the low-frequency gain (first valid bin) and the −3 dB frequency, the first crossing of that gain − 3.01 dB, linearly interpolated.

Here $f_j$ is the frequency of FFT bin $j$ in Hz, $^*$ the complex conjugate and $j$ in the exponent the imaginary unit. Display bins whose CH1 power is below $10^{-9}$ of the strongest bin carry no transfer function (the NRZ-hold spectrum has nulls at multiples of the symbol rate) and are left out. The ratio has the unit of CH$k$ over CH1 (V/V, V/A, …). The pattern is periodic, so $\tau_0$ is known only modulo the pattern period, and the cross-correlation finds the delay with the largest correlation; for a filter or an amplifier that is its delay.

## Assumptions & limits

- The transfer function uses the noiseless waveforms: it is the response of the blocks between the two channels to the signal, not affected by noise. After a nonlinear block (e.g. a clipping TIA) it is the ratio of the two waveforms' spectra, an "effective" response, not a transfer function of a linear system.
- The group delay is a phase difference over ±3 display bins; the weighting by the pattern's line powers within a bin makes it scatter by up to about 0.1 ps where the response changes fast (measured above f_3dB of a Bessel–Thomson filter), and it is smoothed over 6 display bins (1.2 GHz at the defaults).
- Densities, not dBm into 50 Ω; the analyzer shows the unit of the wire.
- The noise PSD is time-averaged: RIN and shot noise vary along the waveform (σ(t)), which a spectrum does not show.
- No noise floor or detector of its own.

## Parameters

| Name | Unit | Default | Meaning |
|---|---|---|---|
| `stop_rel` | × baud | 1.5 | stop frequency relative to the symbol rate |
| `points` | — | 400 | display bins |
| `channels` | — | 1 | inputs: 1 … 4 (`in`, `in2`, `in3`, `in4`) |

## Scope view (editor)

The inspector shows the analyzer as a scope screen with three tabs, each with a 10 × 8 graticule, a hover readout, X markers with the value of every trace at X1 and X2, zoom and pan (Ctrl + wheel, pinch, Shift-drag a box, drag; wheel in fullscreen), Auto scale and fullscreen. The node's *↗ Scope* button (or a double-click on its screen) opens the fullscreen view.

- **Spectrum:** signal and noise PSD of every channel in its colour (CH1 yellow, CH2 cyan, CH3 magenta, CH4 green), in dB of unit²/Hz.
- **Time:** the waveforms at the inputs over 8 … 128 symbols, noiseless bright and noisy dim, with one vertical scale for all channels (if they have the same unit) or one per channel. *Run* scrolls through the pattern, *Single* shows the next window.
- **Transfer:** gain, phase and group delay of CH2 … CH4 relative to CH1, stacked on three screens with a common frequency axis (`eq:esa-transfer`); zoom and pan act on the frequency, each screen scales its own axis.

A results table lists per channel the mean, noiseless minimum and maximum, signal and noise RMS and SNR, and against CH1 the low-frequency gain, the −3 dB frequency and the delay.

## Validation

- **S1** (`tests/spectrum_analyzers.rs`): on the reference link after the receive filter, the signal PSD integrates to the variance of the noiseless waveform and the noise PSD to the mean of σ²(t), both to 10⁻⁹ (Parseval); the DC matches the mean. With thermal noise only, the noise PSD at the receive filter's −3 dB frequency is 3.010 dB below its low-frequency value.
- **S3** (`tests/spectrum_analyzers.rs`, `esa_transfer_function_of_the_receive_filter`): CH1 at the TIA output, CH2 after the 4th-order Bessel–Thomson receive filter of the reference link. Gain CH2/CH1 within 0.007 dB of the analytic |H(f)| up to 1.2 × baud (away from the spectral nulls), group delay within 0.002 ps up to f_3dB and 0.07 ps up to 1.2 × baud, −3 dB frequency 26.557 GHz (analytic 26.5625 GHz), delay τ₀ 12.650 ps (DC group delay 12.666 ps). A two-channel analyzer reports exactly the single-channel values for CH1.
