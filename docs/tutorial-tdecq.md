# Tutorial: TDECQ

TDECQ (*Transmitter and Dispersion Eye Closure Quaternary*) is the number IEEE 802.3 uses to grade a PAM-4 optical transmitter. Data sheets, IEEE contributions and scope screens report it in dB, and it decides whether a transmitter passes. This tutorial explains what it measures, how it is computed, why it is built that way, and how to use it in Lightstone. All numbers come from Lightstone's reference link (53.125 GBd PAM-4, 850 nm VCSEL, OM4, PRBS13Q).

The exact definition with every detail is in [`model/tdecq.md`](model/tdecq.md); the validation is V13, V14b and V19 in [`validation.md`](validation.md).

---

## 1. The short version

> **TDECQ is how much more optical power this transmitter needs than a perfect one, so that a standard receiver makes the same number of errors.**

- **0 dB** is a perfect transmitter: four clean, equally spaced levels, no ISI, no noise.
- **3 dB** means: this transmitter wastes half of its optical power on a bad eye; it must send twice as much power to perform like a perfect one.
- **Lower is better.** Standards set a maximum, around 4.5 dB for 100G-per-lane multimode links (802.3cd/db; check the clause of your PMD for the exact value).
- If the eye is so bad that even with no added noise the error target is missed, TDECQ is **undefined** (Lightstone reports `None`, a scope reports a failed measurement).

It is a **power penalty in dB**, so it goes straight into a link budget: if the receiver needs −6 dBm with a perfect transmitter, it needs −6 dBm + TDECQ with this one.

---

## 2. Why not simply measure the BER?

A transmitter manufacturer has to prove that the transmitter is good **without knowing which receiver it will be connected to**. A BER measurement mixes the transmitter with one particular receiver: its noise, bandwidth, equalizer and sensitivity. Another receiver gives another BER.

TDECQ solves this with a **virtual, standardized receiver**:

1. Measure the transmitter's optical waveform on a scope (no receiver noise involved).
2. Process it in software with a fixed reference receiver and equalizer that every lab uses in the same way.
3. Ask: how much receiver noise could this signal tolerate? Compare with what a perfect signal could tolerate.

That gives a number that is:

- **receiver-independent**: it grades only the transmitter (and, through the "D", the dispersion of the fiber it must drive),
- **reproducible**: every scope vendor implements the same procedure,
- **budgetable**: it is in dB of optical power, like every other entry in the link budget.

Eye height alone is not enough either: PAM-4 has three eyes, an equalizer can open a closed eye (at the cost of noise), and what matters is the error rate at the target, not the eye at one point.

---

## 3. How it works, step by step

![Optical eye after the reference receiver and the 5-tap reference equalizer, with the two TDECQ time slices and the three fixed thresholds.](model/img/tdecq-eye.svg)

*The optical eye after the reference receiver and equalizer (100 m, TDECQ 3.26 dB). Shaded: the two time slices. Dashed: the three fixed thresholds.*

### Step 1: Capture the optical waveform

The transmitter sends a test pattern (PRBS13Q or SSPRQ). A sampling scope with an optical input records the **optical power** over one or more pattern periods. Only the transmitter's own imperfections are in it: limited bandwidth, overshoot, nonlinear levels, RIN, jitter.

### Step 2: Add the channel ("D" for dispersion)

The test should include the worst fiber the transmitter must drive:

- **Single-mode links**: the signal goes through a real fiber spool with the worst allowed chromatic dispersion.
- **Multimode links** (802.3db): instead of a fiber, a **fiber emulation filter** reduces the bandwidth like the worst-case modal dispersion, e.g. f_A = 18.0 GHz for 100 m OM4.

TDECQ **without** the channel is called **TECQ** (transmitter only).

### Step 3: Reference receiver

The scope does not look at the raw optical waveform. It first passes it through a **reference receiver**: an optical-to-electrical converter with a precisely defined frequency response, a **4th-order Bessel–Thomson low-pass** with its −3 dB point at **half the symbol rate** (26.5625 GHz at 53.125 GBd). Everything after this point (equalizer, thresholds, noise) works on the filtered waveform.

**Why a filter at all?** TDECQ should tell how a real link will perform, and every real receiver (photodiode + TIA) has limited bandwidth. Without a defined filter, the result would depend on the scope: a 60 GHz optical head shows a sharper eye than a 30 GHz one, and two labs would get different TDECQ for the same transmitter. The reference receiver makes the bandwidth part of the definition. It stands for a "typical" receiver: not ideal, not a bad one.

**Why half the symbol rate?** Half the symbol rate is the Nyquist frequency: the highest frequency a symbol stream needs to carry its information (an alternating 0-3-0-3 pattern has its fundamental there). A receiver with less bandwidth than that adds a lot of ISI; one with much more lets more noise in without opening the eye much. 0.5 × baud is the usual compromise for PAM-4. (For NRZ, older standards used 0.75 × bit rate.)

**Why Bessel–Thomson?** Among low-pass filters it has the **flattest group delay**: all frequencies up to the cut-off are delayed by almost the same time, so pulses keep their shape. Its step response has almost no overshoot or ringing. A filter with a sharper cut-off (e.g. Butterworth or Chebyshev) would ring after every edge and draw its own artefacts into the eye, which the transmitter would then be blamed for. Bessel–Thomson filters have been the standard scope reference receivers since the NRZ eye masks of SONET and Ethernet.

What this filter does, in numbers (from its transfer function):

| Frequency (relative to f_3dB) | 0.25 | 0.5 | 0.75 | 1 | 1.5 | 2 | 3 |
|---|---|---|---|---|---|---|---|
| Attenuation | −0.17 dB | −0.71 dB | −1.63 dB | −3.0 dB | −7.4 dB | −13.4 dB | −25.1 dB |

- **Gentle roll-off:** already −0.7 dB at a quarter of the symbol rate, −13 dB at the symbol rate. It is a soft filter, not a brick wall.
- **Group delay** varies by less than 2 % up to f_3dB (17 % up to 1.5 f_3dB).
- **Step response:** 10–90 % rise time 0.35 / f_3dB = 13 ps at 53.125 GBd (0.7 UI), overshoot 0.8 %.

**What it does to the eye.** Two things at once:

1. It **slows the edges and adds ISI**: neighbouring symbols leak into each other a little, on top of the transmitter's own ISI. The equalizer of Step 4 later undoes much of it.
2. It **defines the noise**: the Gaussian noise added in Step 6 stands for receiver noise that has passed this filter. That is why the equalizer's noise penalty C_eq is computed for noise shaped by the reference receiver.

**How much it matters** (Lightstone reference link, 100 m, 5 taps; only the filter bandwidth changed, which is *not* compliant, just to show the sensitivity):

| f_3dB / baud | 0.40 | **0.50 (standard)** | 0.60 | 0.75 |
|---|---|---|---|---|
| TDECQ | 3.99 dB | **3.26 dB** | 2.90 dB | 2.60 dB |
| C_eq | 2.22 dB | 1.87 dB | 1.63 dB | 1.41 dB |

A 20 % change of the reference bandwidth moves TDECQ by 0.4–0.7 dB, a large part of a 4.5 dB budget. That is why the standard fixes it, with tight tolerances on the response.

**In a real scope.** The optical head of a sampling scope has its own, not quite Bessel–Thomson, response. The scope measures it at the factory and corrects it in software to the exact reference response (Keysight calls this *system impulse response correction*, SIRC: "4th-order BT, 26.6 GHz" in the IEEE decks). For multimode links, the fiber emulation filter of Step 2 is applied in series with it.

**In Lightstone.** The TDECQ node applies the filter itself to the optical signal at its input (option `ref_f3db_rel`, default 0.5; keep it at 0.5 for standard TDECQ). It collects all light, as a scope's lens-coupled optical head does, and adds no receiver noise: the noise comes in Step 6. The filter is documented in [`model/bessel-thomson.md`](model/bessel-thomson.md).

### Step 4: Reference equalizer (FFE)

A real PAM-4 receiver has an equalizer, so the reference receiver has one too: a T-spaced FFE with **5 taps** (802.3bs/cd) or **9 taps** (802.3db). Its taps are chosen to open the eye as much as possible. The taps add up to 1, so the equalizer does not change the average power.

The equalizer's price is **noise enhancement**: boosting the high frequencies to undo ISI also boosts the receiver's noise. TDECQ accounts for it with the factor **C_eq** (how much the FFE amplifies white-ish receiver noise; C_eq = 1 without equalization).

### Step 5: Fixed thresholds and two time slices

The decision thresholds are **fixed** from two simple measurements of the waveform:

- P_ave, the average power, and
- OMA_outer, the difference between the highest and lowest level (P₃ − P₀).

Thresholds: P_ave − OMA/3, P_ave, P_ave + OMA/3. A good transmitter has its levels centred between them; a nonlinear one (levels squeezed together) gets close to a threshold and is penalized. 802.3db allows the thresholds to move by up to 2 % of OMA.

The eye is looked at in **two time slices**, 0.04 UI wide, at ±0.05 UI around the eye centre. Two slices instead of one: the receiver's sampling instant is never perfect, so the eye must be open over a small time range.

### Step 6: Add noise until the eye fails

Now the key idea. Imagine adding Gaussian noise (standing for the receiver's noise) to the equalized waveform, more and more, and computing the symbol error ratio (SER) in both slices. At some noise level σ_G the SER reaches the target, **4.8 × 10⁻⁴** (the error rate the KP4 FEC can still correct). σ_G is the **largest noise this signal can tolerate**.

This is computed, not simulated: for every sample in the slices, the probability that noise σ_G pushes it across a threshold is a Gaussian tail, so the SER for any σ_G is a sum of these tails. σ_G is found by searching.

### Step 7: Compare with a perfect transmitter

A perfect PAM-4 signal with the same OMA has its levels exactly OMA/3 apart, so every level is OMA/6 from its nearest threshold. It reaches the target SER when the noise is

$$\sigma_\text{ideal} = \frac{\mathrm{OMA_{outer}}}{6\thinspace Q_t},\qquad Q_t = 3.414$$

($Q_t$ is where the Gaussian tail, times 1.5 for PAM-4, equals 4.8 × 10⁻⁴.)

The measured signal tolerated σ_G at the equalizer **output**. Referred back to the equalizer **input**, where the receiver noise really enters, that is σ_G / C_eq. TDECQ is the ratio, in dB:

$$\mathrm{TDECQ} = 10\log_{10}\frac{\sigma_\text{ideal}}{\sigma_G / C_\text{eq}}$$

A noise ratio in dB of *optical power*: since the receiver noise is fixed, tolerating x times less noise means needing x times more signal, and the optical signal is proportional to power. That is why TDECQ is a power penalty.

---

## 4. A worked example: 100 m OM4

The reference link at 100 m, with the default 5-tap equalizer (values from `g.report("tq")`):

| Quantity | Value | Meaning |
|---|---|---|
| OMA_outer | 0.788 mW | top minus bottom level |
| σ_ideal = OMA/(6 · 3.414) | 38.5 µW | noise a perfect signal tolerates |
| σ_G | 27.9 µW | noise this equalized signal tolerates |
| C_eq | 1.873 dB → ×1.54 | the equalizer amplifies receiver noise 1.54× |
| σ_G / C_eq | 18.2 µW | tolerated noise at the equalizer input |
| **TDECQ** | 10 log₁₀(38.5 / 18.2) = **3.26 dB** | |
| FFE taps | 0.062, −0.323, **1.485**, −0.299, 0.076 | strong main cursor, negative neighbours: undoing ISI |

Read it as: the ISI from VCSEL and fiber costs 27.9 vs 38.5 µW (1.4 dB), and the equalizer that fixes most of the ISI costs another 1.9 dB of noise enhancement.

### TDECQ vs. fiber length (5 taps)

| Length | 0 m | 50 m | 100 m | 150 m |
|---|---|---|---|---|
| TDECQ | 1.82 dB | 2.16 dB | 3.26 dB | 5.61 dB |
| C_eq | 0.73 dB | 1.02 dB | 1.87 dB | 3.24 dB |

The penalty grows quickly once the fiber, not the VCSEL, limits the bandwidth. At 150 m the transmitter fails a 4.5 dB limit.

### TDECQ vs. equalizer taps (100 m)

| Taps | 1 (no FFE) | 3 | 5 | 7 | 9 |
|---|---|---|---|---|---|
| TDECQ | closed eye | 4.62 dB | 3.26 dB | 3.13 dB | 3.12 dB |

Without an equalizer the eye is closed at the target SER. More taps help, but beyond 5–7 hardly at all at 100 m; at 150 m, 9 taps bring TDECQ from 5.61 to 4.76 dB. This is why 802.3db (100 Gb/s per lane, faster and harder) moved from 5 to 9 taps.

---

## 5. What TDECQ is good for

- **Transmitter compliance**: the pass/fail test for PAM-4 optics in IEEE 802.3 (and many MSAs).
- **Comparing transmitters**: 0.5 dB less TDECQ should show up as 0.5 dB better receiver sensitivity in a real link.
- **Link budget**: the "transmitter and dispersion penalty" entry.
- **Design trade-offs**: VCSEL bandwidth, driver pre-emphasis (overshoot), level linearity, fiber reach. In Lightstone you can sweep any parameter and watch TDECQ, e.g. the fiber length with the **Sweep** panel in the editor.

What it is **not**:

- **Not the link's BER.** TDECQ has no real receiver noise; the PAM-4 analyzer in Lightstone gives the SER of the simulated receiver, which is a different number (at 100 m: SER 1.9 × 10⁻⁷ from the analyzer, TDECQ 3.26 dB from the TDECQ node).
- **Not a receiver test.** Receivers are tested separately (stressed receiver sensitivity).
- **Not exactly what a physical receiver does**: the reference receiver is a convention. A receiver with a longer equalizer may do better than TDECQ predicts.

---

## 6. Common confusions

| Question | Answer |
|---|---|
| Why add noise to a measurement? | The scope waveform has (almost) no receiver noise. Adding noise virtually asks: how much receiver noise could this signal survive? |
| Why are the thresholds fixed? | A real receiver sets its thresholds from the average power and amplitude. Fixed thresholds penalize uneven levels (nonlinearity), which a perfect-threshold measurement would hide. |
| Why does the equalizer *cost* dB? | It opens the eye by amplifying high frequencies, and it amplifies the receiver's noise with them (C_eq). TDECQ counts both effects. |
| More taps always better? | They never make TDECQ worse, but the gain shrinks fast. The standard fixes the number so everyone measures the same way. |
| TDECQ vs. TECQ? | TECQ: transmitter alone. TDECQ: transmitter through the worst-case channel. |
| Why 4.8 × 10⁻⁴? | The SER the KP4 Reed–Solomon FEC (RS(544,514)) can still correct to a low post-FEC error rate. Other standards use other targets. |
| Can the scope's own noise spoil it? | Yes; the standard subtracts the scope's noise σ_S. A simulated waveform has none. |
| Iterative vs. MMSE taps? | The standard asks for the taps with the lowest TDECQ (a slow search). Scopes and Lightstone default to MMSE taps (fast); they agree within about 0.1–0.2 dB (Keysight, 802.3db). |

---

## 7. TDECQ in Lightstone

**Editor:** add a **TDECQ** node from the palette (Analysis) and wire its `in` to the optical signal you want to grade (e.g. the fiber output `el1.out`) and `ref` to the pattern source `src.out`. The node shows TDECQ; the eye diagram's scope view lists it in its results table. Its `ffe_taps` parameter sets the equalizer length.

**Python:**

```python
import lightstone

g = lightstone.Graph.reference()                       # 53.125 GBd PAM-4, 100 m OM4
g.add("tq", "tdecq", ffe_taps=5).wire("el1", "tq").wire("src", "tq.ref")
g.run()
r = g.report("tq")
print(r["tdecq_db"], r["ceq_db"], r["taps"])           # 3.26 dB, 1.87 dB, [0.062, -0.323, 1.485, -0.299, 0.076]

for n in (5, 9):                                        # 802.3cd vs 802.3db equalizer
    g.set("tq", ffe_taps=n).run()
    print(n, g.report("tq")["tdecq_db"])
```

**Measured waveforms:** a scope capture can be graded with the same code ([`measured-data.md`](measured-data.md)).

**Where Lightstone differs from the standard** (all documented in [`model/tdecq.md`](model/tdecq.md), measured against an independent implementation in V19): MMSE taps instead of the full search, a phase search for the eye centre, per-symbol histograms. Together they make Lightstone 0.02–0.09 dB *conservative* (slightly higher TDECQ). The node also has the options a scope uses for 802.3db measurements: `fiber_emulation` (the Gaussian filter of Step 2, e.g. 18.0e9 for 100 m), `precursors` (e.g. 3 with 9 taps) and `threshold_adjust` (0.01 or 0.02), and it reports the overshoot and R_LM of the waveform.

---

## 8. Further reading

- IEEE 802.3 Clause 121.8.5 (definition), Clause 138/167 (multimode PMDs with their exceptions).
- Keysight's IEEE contributions on the TDECQ reference receiver and tap optimization (`lecheminant-tdecq-reference-receiver-2020`, `lecheminant-mmse-tdecq-2022`); measured 53 GBd VCSEL TDECQ vs. taps and overshoot (`ghiasi-53gbd-tdecq`). Links in [`references.yaml`](references.yaml).
- In this repository: [`model/tdecq.md`](model/tdecq.md) (equations, limits, validation), [`tutorial-signals-and-math.md`](tutorial-signals-and-math.md) Section 8 (SER and the eye).
