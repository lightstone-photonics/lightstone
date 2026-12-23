# Link budget with simulated sensitivity

Every analyzer with a BER (PAM-4/NRZ analyzer, coherent DSP, coherent receiver) has a **Link budget** card in the editor's inspector. It answers the question a link budget is made for: how much more loss can this link take before it fails? The answer comes from the simulation itself, not from a datasheet value.

## How it works

1. **Where.** Choose where the extra loss goes. The default is the receiver's optical input, the wire into the photodiode or coherent front end. Any optical wire upstream can be chosen instead, for example before an optical preamplifier.
2. **Search.** The simulation inserts an attenuator there and raises its loss until the analyzer's BER reaches the target. It doubles the loss from 3 dB until the BER passes the target, then bisects to 0.05 dB, and finally interpolates log BER in the last interval. That takes about 10–15 runs of the graph. The runs use the editor's sweep channel, so live editing is not blocked.
3. **Result.**
   - **Margin:** the loss at which the BER reaches the target.
   - **Sensitivity:** the power at the chosen point (from the current run) minus the margin. It is the receiver sensitivity *for this transmitter and channel*: penalties from dispersion, jitter, crosstalk or noise upstream are included.
   - **Budget table:** the chain of parts from the source to the chosen point, with the power after each part and its gain or loss. Where a part has several optical inputs, the strongest is followed.

The margin also appears on the analyzer's node, for example "Margin +5.9 dB" and "Sens. −6.3 dBm" on the 100G SR lane's analyzer (KP4, loss at the photodiode). When the graph changes afterwards, it is marked *stale* until you recompute. In the 3D bench, *Follow the light* shows the same margin under the power budget.

## BER targets

| Target | BER | Used for |
|---|---|---|
| KP4 RS(544,514) | 2.4 × 10⁻⁴ | 100G/lane PAM-4 Ethernet (default for the PAM-4/NRZ analyzer) |
| KR4 RS(528,514) | 5 × 10⁻⁵ (approximate) | 25G/lane NRZ Ethernet |
| HD-FEC, 7 % overhead | 3.8 × 10⁻³ | coherent (default for the coherent DSP and receiver) |
| SD-FEC, ~20 % overhead | 2 × 10⁻² (typical) | coherent with soft-decision FEC |
| no FEC | 10⁻¹² | unprotected links |

## Which BER is used

- **PAM-4/NRZ analyzer:** the semi-analytic BER (`pam4-analysis.md`), smooth down to about 10⁻¹⁹, so the search is exact to its tolerance.
- **Coherent DSP and receiver:** the counted BER when at least 10 bit errors were counted, else the BER from the measured SNR for Gaussian noise. At the coherent targets (≥ 3.8 × 10⁻³) the count is used: with 8191 QPSK symbols that is about 60 errors at the target. Strong phase noise or modulator compression make the counted BER differ from the Gaussian estimate (`coherent-dsp.md`).

## Limits

- **No gain:** the search adds loss only. If the link misses the target already, the card says "margin < 0 dB" without a number.
- **Noise realization:** the result belongs to the graph's noise realization (its seeds). Counted BERs near the target scatter by about ±1/√(errors), roughly ±0.1 dB at 60 errors.
- **Where the loss acts:** the added loss scales the light at that point only. Effects that depend on the absolute power upstream (EDFA saturation upstream of the point) are kept as they are. If the point is before an amplifier, the amplifier sees the lower power and saturates less, as in a real link.
- **Up to 60 dB:** a margin above 60 dB is reported as "60 dB or more".

## Validation

- **Unit tests** (`web/test/margin.test.mjs`):
  - the search finds the crossing of a known QPSK BER curve within 0.03 dB in fewer than 20 runs;
  - a model receiver gives the expected sensitivity within 0.05 dB;
  - points, wiring and budget chain on the coherent parts example.
- **Browser test** (`web/e2e/graph.mjs`): the margins computed in the editor match a bisection in Python on the same engine.
  - 100G SR lane, loss at the photodiode, KP4: 5.93 dB.
  - Coherent parts example, loss before the attenuator, HD-FEC: 28.9 dB.
