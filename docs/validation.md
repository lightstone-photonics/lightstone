# Lightstone – Validation

What has been checked, against what, and how well. Every test runs in CI: the Rust tests with `cargo test -p lightstone-core -p lightstone-analysis --release`, the Python tests with `pytest tests/python` (after `maturin develop` in `crates/lightstone-py`). Equations and the validation of each component are also in its model document in [`model/`](model/). The architecture is described in [`architecture.md`](architecture.md).

The references are analytic results, an independent NumPy implementation (`reference/lightstone_ref`), and public IEEE 802.3 material: the 10G Ethernet link model spreadsheet (802.3ae), the fiber emulation of 802.3db, the effective-bandwidth table of 802.3cm, and the TDECQ method of 802.3bs/cd. Lightstone is *compared with* these; it is not certified or endorsed by IEEE or TIA.

---

## 1. Validation suite

| ID | Component | Test | Reference | Tolerance |
|---|---|---|---|---|
| V1 | Mode solver | Step-index fiber, V = 4.5 | Analytical LP eigenvalue equation (Bessel) | Δn_eff < 10⁻⁶ |
| V2 | Mode solver | Near-infinite parabolic profile | Analytical mode-group spacing and degeneracy | Δn_eff < 10⁻⁵ |
| V3 | Mode solver | Orthonormality | ∬ ψ_m ψ_n* = δ_mn | < 10⁻⁶ |
| V4 | Coupling | Coaxial Gaussian on parabolic-fiber fundamental mode | Power efficiency (2w₀w₁/(w₀² + w₁²))² | < 0.1 % |
| V5 | Coupling | Power conservation | Σ\|c_m\|² ≤ 1; equals 1 for a fully guided input | < 10⁻⁶ |
| V6 | Coupling | Offset +Δx vs. −Δx | Identical \|c_m\|² | < 10⁻¹² of the largest mode power |
| V7 | Propagation | Two-mode link with known Δτ | Double peak separation | < 0.1 ps |
| V8 | Propagation | OFL bandwidth and EMB of the default OM4 model | OM4 spec: OFL ≥ 3500, EMB ≥ 4700 MHz·km | Both met |
| V9 | Receiver | Zero optical input | σ² = i_n² · B_n | < 1 % |
| V10 | Receiver | Constant optical input | Shot noise σ² = 2qIB_n added | < 1 % |
| V11 | Analysis | Noise-free back-to-back PAM-4 | Analytical EH, SER = 0 | Exact levels |
| V12 | Analysis | Back-to-back with known Gaussian noise | Analytical PAM-4 SER | < 5 % relative |
| V13 | Analysis | TDECQ of an ideal signal | ≈ 0 dB | < 0.1 dB |
| V14a | System | NRZ eye closure (VECP) vs. length (0–300 m), 10.3125 GBd, OM3-class fiber, two index profiles | IEEE 802.3ae 10G link model (`10GEPBud3_1_16a.xls`), given Lightstone's component values | ≤ 0.5 dB |
| V14b | System | PAM-4 TDECQ at 53.125 GBd over worst-case OM4 (50 and 100 m, two index profiles) | IEEE 802.3db fiber emulation (Table 167-12 bandwidths and their derivation) | ≤ 0.5 dB |
| V14c | System | NRZ eye closure with DCD (5 and 10 ps), 0–300 m, as V14a | Gaussian eye model of the 10G link model with the physical pulse widths T ± DCD | ≤ 0.5 dB; DCD increment ≤ 0.02 dB |
| V16a | Transmitter | Random-jitter slope noise σ(t), RJ 0.3 ps at 53.125 GBd, with and without DCD | Monte Carlo of exact random edge shifts | < 3 % per phase |
| V16b | System | NRZ bathtub with RJ and DCD (fast link) | Dual-Dirac model, TJ = DJ + 2·Q·σ_RJ | eye width within 0.5 σ_RJ, 10⁻³ … 10⁻¹² |
| V17a | WDM | SWDM4 (4 VCSELs, mux, 100 m OM5, demux) with ideal filters | Each single-wavelength link | < 10⁻⁹ (waveforms, σ, realization) |
| V17b | WDM | Crosstalk at a demux port (isolation 15 dB) | Σⱼ T(λⱼ)·yⱼ of the single-wavelength waveforms | < 10⁻⁹ |
| V19 | Analysis | TDECQ: ISI-free PAM-4 with Gaussian noise; reference link 0–150 m, jitter | Analytic TDECQ; independent implementation of the IEEE 802.3 method (`reference/lightstone_ref`) | Analytic < 0.02 dB; same mechanics < 0.02 dB; vs. full method −0.02 … +0.15 dB |
| V20 | System | TDECQ after 75 m worst-case OM4, 53.125 GBd PRBS15Q, VCSEL S21 digitized from the deck | Published measurement: Broadcom, 3.7 dB (ingham_100GSR_01_0120) | Consistency check: ISI-only TDECQ below 3.7 dB; implied RIN reported (RIN, ER not published) |
| V21 | Transmitter + TDECQ | Calibrate on back-to-back numbers (overshoot, R_LM, TDECQ), predict TDECQ through the 802.3db fiber emulation (33.6 / 20.7 / 18 GHz), vs. FFE taps, overshoot at 1e-2 | Published measurement: Marvell (ghiasi_802.3db_01_092321) | Prediction within 0.5 dB of the mean published value (their own repeatability: 0.3 dB) |
| V22 | Single-mode IM/DD | (a) 802.3 SMF dispersion formula with the worst-case fibers; (b) small-signal chirp–dispersion transfer of EML → SMF; (c) TDECQ of the FR4 lane vs. chirp sign | (a) 802.3cu FR4 limits −11.7 / +6.6 ps/nm and the 10 km table of stassar_cu_adhoc_041719; (b) closed form cos θ − α sin θ; (c) expected physics (pulse compression) | (a) < 0.06 ps/nm; (b) < 10⁻¹²; (c) qualitative |
| V23 | Single-mode, field level | Complex-envelope model of EML → SMF (`level` = `field`): independent NumPy implementation; small-signal limit; TDECQ error map of the small-signal model | NumPy reference; V22 model in the limit | < 10⁻⁹; error ∝ modulation depth; map documented |
| V24 | Polarization | Polarizer, waveplate, paddle polarization controller, PBS/PBC, fiber rotation, Poincaré analyzer; polarization multiplexing with two lasers | Malus' law, Jones calculus (signal-spec 8.6 P1–P4), crosstalk sin²φ | < 10⁻⁹ (crosstalk sample by sample < 10⁻¹²) |
| V25 | Mode-group multiplexing | Few-mode fiber, mode-group multiplexer and demultiplexer, distributed coupling between groups | Closed forms; exact coupled-power equations | < 10⁻¹² (lumped), < 10⁻⁸ (box transfer), O((κL)²) (first order) |
| V26 | Optical amplifier | Erbium-doped fiber amplifier, single- and few-mode: gain, saturation, ASE, noise figure, overlap integrals per mode group, beat noise | Closed forms (unpumped, fully inverted, saturated two-level solution, quantum-limit NF) | 0.01–0.05 dB; beat noise 10⁻⁶ |
| V27 | Polarization-mode dispersion | Random-section PMD of single-mode fiber: first order at the power/stokes levels, exact at the field level; DGD statistics | Exact two-path response (one section); Maxwell statistics; field model vs first order | < 10⁻⁸; 3 %; 2 × 10⁻³ |
| V29 | Fiber launch | Lens, 3-axis stage and tilt into single-mode and multimode fiber | Gaussian-beam coupling with offset, tilt, focus error | 0.2 % |
| V30 | Camera | Near field of a fiber's end face with speckle, spectral averaging and a CMOS/InGaAs sensor | Gaussian LP01 spot (D4σ = 2w); speckle statistics (contrast 1, 1/√2); image power = power meter | 1 %; 0.2 (contrast); 0.2 % |
| V31 | Fiber nonlinearity | Kerr effect in single-mode fiber (SPM, XPM, FWM) by split-step at the field level, WDM signals on one joint grid | Exact SPM; soliton; Gaussian SPM broadening; linear limit; P³ growth; XPM phase; FWM power with phase matching | 10⁻¹²; 1 %; 0.5 %; 10⁻⁹; 0.15 dB/dB; 1 %; 3 % |
| V32 | Dual polarization | DP-QPSK/DP-16-QAM, polarization-diverse receiver, 2×2 MIMO (CMA/RDE) | Error-free unmixing of rotation and PMD; 3 dB SNR of two polarizations; Gaussian BER; Manakov SPM | 0 errors; 0.5 dB; factor 2; 10⁻⁹ |
| V28 | Coherent transmission | QAM source, IQ transmitter, coherent receiver with DSP (CD compensation, frequency and phase recovery, equalizer), single polarization, QPSK and 16-QAM | Noise-free recovery; SNR from the noise PSD; BER vs SNR (Gray QAM); OSNR relation | EVM < 10⁻³ %; 0.1 dB; statistics; 0.15 dB |
| V29 | IQ-modulator bias and optical isolator | Static bias errors of the nested MZM (I, Q, quadrature) from parameters or a bias controller; optical isolator | Closed form of the carrier leakage; bias controller = static parameters; isolator = attenuator | 10⁻⁹; 10⁻⁹; 10⁻¹² |
| V18 | Fiber | OM3/OM4 effective bandwidth 844–918 nm (presets, modes at each λ, same dispersion term) | IEEE 802.3cm table (TIA worst-case EMB + 10G-model dispersion) | 850 nm within 1 %; gap pinned: OM4 +20…28 %, OM3 +6…12 % at 918 nm (documented, not a pass criterion) |
| S1/S2 | Analysis | Electrical / optical spectrum analyzer | Parseval (signal variance, mean σ²), Bessel–Thomson −3 dB point; OSA total power and line shape | 10⁻⁹ / 10⁻³ |
| S3 | Analysis | Electrical analyzer transfer function CH2/CH1 across the receive filter (TIA output → Bessel–Thomson output) | Analytic 4th-order Bessel–Thomson H(f): gain, group delay, −3 dB frequency, delay | gain < 0.02 dB; group delay < 0.01 ps (≤ f_3dB), < 0.15 ps (≤ 1.2 baud); f_3dB < 0.5 % |
| M1 | Measured data | Simulated reference-receiver waveform resampled like a scope capture (23 / 40 samples per UI, 1–3 periods, CSV / `.npy`) | Its own TDECQ | < 0.01 dB (whole periods), < 0.05 dB (1.3 periods) |
| V15 | Cross-impl. | Rust vs. NumPy reference, all stages | Identical outputs | n_eff < 10⁻¹²; delays 10⁻⁶ of spread; waveforms < 10⁻⁷ relative |

## 2. V14a: NRZ against the IEEE 802.3ae link model

**Reference.** The 10G Ethernet link model spreadsheet `10GEPBud3_1_16a.xls` (Hanson, Cunningham, Dawe, Dolfi; aligned to 802.3ae D3.2/3.3), public at the [802.3ae serial PMD ad hoc](https://www.ieee802.org/3/ae/public/adhoc/serial_pmd/documents/10GEPBud3_1_16a.xls). It is the only IEEE 802.3 link model spreadsheet that is public. The later PAM-4 multimode models (802.3cd/cm/db) were private tools (e.g. a compiled MATLAB model, [castro_3cm_02a_1118](https://www.ieee802.org/3/cm/public/November18/castro_3cm_02a_1118.pdf)); their comparison is V14b.

**What is compared.** The link model's ISI penalty P_isi, which its notes define as the vertical eye closure penalty (VECP): the closure of the worst-case NRZ eye at its centre, relative to the full swing, without noise. The model treats every element as a Gaussian with a 10–90 % rise time (T = 480 ns·MHz / B), adds them in quadrature to T_c, and evaluates the eye as 2·erf(T_b/(2√2 σ)) − 1 with σ = T_c/2.563. Noise penalties (RIN, MPN, modal and reflection noise) and their interaction terms are not part of V14a.

**How.**
1. `scripts/extract_ieee_10g_link_model.py` copies the computed cells of the five 850 nm sheets into `tests/python/data/ieee_10g_link_model.json`. `tests/python/ieee_link_model.py` re-implements the equations. They reproduce all 110 rows: T_e and T_c to 10⁻⁷, P_isi to 2 × 10⁻³ dB (the sheet's σ factor is 2.563 to four digits).
2. Lightstone simulates a 10GBASE-SR-like link: NRZ (PRBS13), 10.3125 GBd, 840 nm, 0.29 nm RMS spectral width, a critically damped 10 GHz VCSEL, no noise, a 4th-order Bessel–Thomson receiver at 8.25 GHz. The fiber is OM3-class: two graded-index profiles on either side of the optimum (α = 1.9708 and 2.1256, germania-doped core) whose computed EMB with the VCSEL launch is 2071 and 2070 MHz·km.
3. The link model gets Lightstone's own component values: the back-to-back 10–90 % rise time measured on the simulated waveform (67.9 ps, VCSEL and receiver together), the computed EMB, the launch-weighted RMS chromatic dispersion of the guided modes (97 ps/(nm·km)) and the source width. There is no duty-cycle distortion on either side.
4. Lightstone's VECP is the worst-case eye at the best sampling instant over the settled swing.

**Result** (16 samples/UI; `pytest -s tests/python/test_v14_ieee_link_model.py` prints the table):

| Length | VECP α = 1.9708 | VECP α = 2.1256 | Link model | Δ (α = 1.9708 / 2.1256) |
|---|---|---|---|---|
| 0 m | 0.575 dB | 0.575 dB | 0.627 dB | −0.05 / −0.05 dB |
| 100 m | 0.795 dB | 0.801 dB | 0.808 dB | −0.01 / −0.01 dB |
| 200 m | 1.435 dB | 1.502 dB | 1.387 / 1.386 dB | +0.05 / +0.12 dB |
| 300 m | 2.460 dB | 2.584 dB | 2.398 dB | +0.06 / +0.19 dB |

Both profiles stay within 0.2 dB of the link model up to 300 m (target ≤ 0.5 dB). The remaining differences are expected:
- At 0 m the Gaussian approximation of the VCSEL and receiver responses overestimates the closure by 0.05 dB.
- At long lengths the real modal impulse response is not Gaussian. Two fibers with the same EMB give different eyes (0.12 dB apart at 300 m), which the link model cannot distinguish by construction.
- Lightstone's launched modes have D ≈ −97 ps/(nm·km) at 840 nm (germania-doped core). The sheets use the 802.3ae worst-case fiber formula (−117.8 ps/(nm·km)). V14a gives the link model Lightstone's value; with the sheet's value the link model would show ≈ 0.08 dB more closure at 300 m.
- Numbers since v0.12 (germania-doped core, profiles re-chosen for the same EMB). With the v0.11 pure-silica model the differences to the link model were within 0.01 dB of these (max. Δ 0.18 dB).

For reference, the published OM3 sheet (`850S2000`, with 6 ps duty-cycle distortion and its own rise times) gives P_isi = 0.75 dB at 2 m and 3.02 dB at 300 m.

## 3. V14b: PAM-4 TDECQ against the IEEE 802.3db fiber emulation

**Reference.** No PAM-4 multimode link model is public. What 802.3db (100 Gb/s per lane over MMF) publishes is how the worst-case OM4 channel enters the transmitter test: TDECQ is measured through a **fiber emulation filter** of bandwidth f_A, 18.0 GHz for 100 m and 33.6 GHz for 50 m (Table 167-12, quoted in [murty_3db_01a_092321](https://www.ieee802.org/3/db/public/September-09-September-29-2021/murty_3db_01a_092321.pdf)). The baseline proposal ([murty_3db_adhoc_01a_121720](https://www.ieee802.org/3/db/public/adhoc/presentations/murty_3db_adhoc_01a_121720.pdf)) derives the filter with the 10GE link model method ([king_3cm_adhoc_01_062818](https://www.ieee802.org/3/cm/public/adhoc/king_3cm_adhoc_01_062818.pdf)):
- a Gaussian fiber with BW_eff = (EMB⁻² + BW_cd⁻²)^(−½);
- BW_cd = 1.87 × 10⁵/Δλ / √(D² + E²), D = λ/4 · S₀ (1 − (U₀/λ)⁴), E = 0.7 S₀ Δλ;
- EMB = 4700 MHz·km, U₀ = 1328 nm, S₀ = 0.093477 ps/(nm²·km);
- worst-case sources 844 nm / 0.6 nm RMS (100 m) and 842 nm / 0.65 nm (50 m).

**How.**
1. The re-implemented method reproduces the published numbers: f_A = 18.22 / 34.18 GHz (published 18.0 / 33.6) and the fiber + 26.5625 GHz Bessel–Thomson reference responses 15.16 / 21.19 GHz (published 15.0 / 21.0), within 1.7 %.
2. Lightstone simulates PAM-4 at 53.125 GBd with the default VCSEL (RIN off) over OM4-class fiber with a germania-doped core on both sides of the optimum (α = 2.0119 and 2.0802, EMB 4616–4790 MHz·km) at the worst-case wavelength and width, and computes TDECQ with the same implementation for every case (5-tap reference FFE; 802.3db uses 9 taps).
3. Three comparisons:
   - **Shape:** Lightstone's fiber vs. a Gaussian filter with the same −3 dB bandwidth.
   - **Worst case, matched:** Lightstone vs. the Table 167-12 filter, with the source width scaled so that D·Δλ equals the standard's (the chromatic term depends only on this product).
   - **Worst case, unmatched:** the same with Lightstone's own dispersion.

**Result** (back-to-back TDECQ 1.10 dB; `pytest -s tests/python/test_v14b_pam4_link_model.py` prints the table):

| Profile, length | Fiber f_3dB | TDECQ: Lightstone / same-bandwidth Gaussian | TDECQ matched / Table 167-12 | Unmatched Δ |
|---|---|---|---|---|
| α = 2.0119, 50 m | 35.5 GHz | 1.641 / 1.638 dB | 1.690 / 1.706 dB (Δ −0.02) | −0.07 dB |
| α = 2.0119, 100 m | 19.0 GHz | 3.239 / 3.243 dB | 3.457 / 3.543 dB (Δ −0.09) | −0.30 dB |
| α = 2.0802, 50 m | 34.3 GHz | 1.687 / 1.679 dB | 1.736 / 1.706 dB (Δ +0.03) | −0.02 dB |
| α = 2.0802, 100 m | 18.0 GHz | 3.455 / 3.535 dB | 3.690 / 3.543 dB (Δ +0.15) | −0.09 dB |

Findings:
- **The standard's Gaussian fiber emulation is a faithful stand-in** for a mode-resolved OM4 channel at 53 GBd: within 0.08 dB of TDECQ.
- **With matched dispersion, Lightstone agrees with 802.3db within 0.15 dB** (target ≤ 0.5 dB). The measured TDECQ of a 100 m SR transmitter in [ghiasi_802.3db_01_092321](https://www.ieee802.org/3/db/public/September-09-September-29-2021/ghiasi_802.3db_01_092321.pdf) (about 3.5–4.3 dB, real VCSEL, 9 taps) is in the same range; this is not a quantitative check, since the transmitter differs.
- **Dispersion gap, found by V14b and mostly closed in v0.12.** With the pure-silica fiber of v0.11 the launched modes had D ≈ −87 ps/(nm·km) at 844 nm against the 802.3 MMF value of −101, and the 100 m TDECQ was 0.4–0.6 dB optimistic. v0.12 models the core as germania-doped silica (Fleming 1984, `docs/model/custom-fiber.md`): D ≈ −95.5 ps/(nm·km), and the unmatched gap at 100 m is now 0.09–0.30 dB. The remaining 6 % may come from real fibers' higher or non-uniform GeO₂ content.

## 4. V20: TDECQ against a published measurement (Broadcom, 75 m OM4)

**Reference.** [ingham_100GSR_01_0120](https://www.ieee802.org/3/100GSR/public/Jan20/ingham_100GSR_01_0120.pdf) (Murty, Ingham, Broadcom; IEEE 802.3 100GSR Study Group, Jan 2020). Slide 4: **TDECQ 3.7 dB** measured after 75 m of "worst-case" OM4 (estimated EMB ≈ 4700 MHz·km), PAM-4 at 53.125 GBd, PRBS15Q, 853 nm, 0.56 nm RMS, DCA with 34 GHz optical plug-in, 4th-order Bessel–Thomson reference receiver at 26.6 GHz, 5-tap T-spaced FFE, SER target 4.8 × 10⁻⁴. Slide 3: the S21 of the VCSEL.

**Known and unknown.** The setup above is known. Not published: the RIN (the deck names low RIN as a design target), the extinction ratio, jitter, the fiber's actual index profile, and the k factor of mode-partition noise (slide 5: 0.04–0.15 dB MPN penalty at 75 m for k = 0.05–0.1). So V20 cannot be a pass/fail comparison of one number. It checks that Lightstone is consistent with the measurement and reports which RIN the measurement implies.

**How** (`tests/python/test_v20_broadcom.py`):
1. **VCSEL.** The blue S21 curve was digitized from the slide image (`tests/python/data/broadcom_vcsel_s21.csv`, 0–30 GHz, resolution ≈ 0.05 dB; digitized by us, not data from the authors). Lightstone's 2nd-order response fits it with f_r = 22.21 GHz, ζ = 0.554 (rms 0.17 dB, f_3dB 26.8 GHz); 2nd order × a parasitic pole (a custom component) fits better: f_r = 24.01 GHz, ζ = 0.468, f_p = 30.9 GHz (rms 0.065 dB).
2. **Fiber.** Two OM4-class profiles on either side of the optimum (α = 2.0098 and 2.0763) whose computed EMB at 853 nm with the default launch is 4700 MHz·km, 75 m.
3. **TDECQ** with PRBS15Q (`docs/model/prbs-pattern.md`), 5 taps, 26.5625 GHz reference receiver, 8 samples/UI (16 changes it by 0.02 dB).

**Result:**

| | α = 2.0098 (below the optimum) | α = 2.0763 (above the optimum) |
|---|---|---|
| No RIN, 2nd-order VCSEL / + pole | 2.22 / 2.31 dB | 2.38 / 2.47 dB |
| RIN −140 dB/Hz (Lightstone default), ER 4 dB | 3.14 dB | 3.32 dB |
| Implied RIN for 3.7 dB, ER 3 / 4 / 5 dB | −140.5 / −138.6 / −137.4 dB/Hz | −140.9 / −139.0 / −137.7 dB/Hz |
| Implied RIN, ER 4 dB, + pole | −138.9 dB/Hz | −139.3 dB/Hz |
| Measured | 3.7 dB | |

Back-to-back (0.5 m, no RIN) the link gives 1.17 dB. Findings:
- **ISI alone stays below the measurement** (2.2–2.5 dB vs. 3.7 dB): the fiber and VCSEL bandwidth explain about 60 % of the TDECQ in dB, and noise the rest.
- **The measurement implies a RIN of about −139 dB/Hz at ER 4 dB**, for both profiles and both VCSEL fits (within 0.7 dB/Hz). Lightstone's RIN is relative to the instantaneous power (`vcsel.md`), so the value depends on ER: −140.5 … −137.4 dB/Hz for ER 3–5 dB. Whether the real VCSEL has this RIN is not known; MPN, jitter and modal noise would take part of the 1.2–1.5 dB gap, which would raise the implied RIN.
- The result depends on Lightstone's RIN model (white, no relaxation-oscillation peak) and on the ER, both unconfirmed for this VCSEL. V20 is evidence of consistency, not a validation of the noise model.

## 5. V21: calibration and prediction against a published measurement (Marvell, 802.3db)

**Reference.** [ghiasi_802.3db_01_092321](https://www.ieee802.org/3/db/public/September-09-September-29-2021/ghiasi_802.3db_01_092321.pdf) (Ghiasi, Nachum, Bemra; Marvell, Sept 2021). A 100G SR VCSEL die on the driver substrate, a 3-tap Tx FIR [C₋₁, C₀, C₁] (values not published), SSPRQ, a Keysight DCA (FlexDCA A.06.80) with TDECQ through the 802.3db fiber emulation filters, 9-tap MMSE FFE with 3 precursors and 2 % threshold adjustment. One acquisition (slide 6, 22 % overshoot) lists:

| F1 back-to-back | F2 33.6 GHz (50 m SR) | F3 20.7 GHz (VR) | F4 18.0 GHz (100 m SR) | Overshoot 1e-2 / 3e-3 | R_LM | Outer OMA |
|---|---|---|---|---|---|---|
| 2.12 dB | 2.56 dB | 3.41 dB | 3.77 dB | 15.18 / 21.85 % | 0.938 | −0.573 dBm |

Slide 9 (TDECQ vs. number of FFE taps at 22 % overshoot) and slide 10 (TDECQ vs. overshoot, 13–30.7 %) are vector graphics; their marker positions were read from the PDF (`tests/python/data/marvell_ghiasi_tdecq.json`, ≈ 0.02 dB resolution; extracted by us, not data from the authors). At the same nominal setting (22 %, 9 taps, 2 %) the three sources give F2 2.56 / 2.46 / 2.47, F3 3.41 / 3.10 / 3.23 and F4 3.77 / 3.47 / 3.57 dB: **the measurement repeats to about 0.3 dB**.

**Why this is a real test.** Unlike V20, the compared numbers are not used to set anything. The transmitter is calibrated on back-to-back quantities only, and the fiber-emulation results are predicted.

**How** (`tests/python/test_v21_marvell.py`; extraction and calibration in `scripts/v21_marvell.py`): transmitter only (pattern → driver → VCSEL → TDECQ nodes), 8 samples/UI.
1. **Fixed:** symbol rate, SSPRQ, reference receiver, the FFE (9 taps, 3 precursors, 2 %), the filters. ER = 3.1 dB, estimated from the screenshot's scale (272 µW/div, centre 1.28 mW taken as P_ave, outer OMA 0.877 mW).
2. **Calibrated** to the back-to-back numbers: Tx FIR strength → overshoot at 3e-3 = 21.85 %; driver R_LM → R_LM = 0.938; RIN → F1 = 2.12 dB. Overshoot and R_LM are the expected values for the waveform's Gaussian noise (`docs/model/tdecq.md`, amplitude from the noise statistics), so they do not depend on the noise seed. Two rounds of coordinate iteration.
3. **Unknown, spanned:** VCSEL f_r = 22 / 28 / 34 GHz with ζ = 0.5 / 0.7 / 0.9, and the Tx FIR shape C₋₁/C₁ = 0, 0.5, 1: nine calibrations. Each needs RIN −136.2 … −138.1 dB/Hz.

**Result** (spread over the nine calibrations; the test runs the central one, f_r 28 GHz, ζ 0.7, C₋₁/C₁ = 0.5):

| Predicted | Lightstone | Published | Δ to the published mean |
|---|---|---|---|
| F2, 33.6 GHz | 2.45 … 2.52 dB | 2.46 … 2.56 dB | −0.04 … +0.02 dB |
| F3, 20.7 GHz | 3.37 … 3.54 dB | 3.10 … 3.41 dB | +0.13 … +0.29 dB |
| F4, 18.0 GHz | 3.93 … 4.13 dB | 3.47 … 3.77 dB | +0.33 … +0.53 dB |
| Overshoot at 1e-2 | 16.2 … 17.3 % | 15.2 % | +1.0 … +2.1 points |
| F4, 5 → 7 → 9 taps (central) | 4.35 → 3.99 → 3.95 dB | 4.82 → 3.49 → 3.47 dB | 7 taps are enough in both |

Findings:
- **The predictions do not depend much on the unknown VCSEL and Tx FIR** (±0.1 dB): with the overshoot and F1 pinned, the transmitter is constrained well enough.
- **Noise seed.** TDECQ is computed from one noise realization, as on a scope: with other RIN seeds the calibrated F1 is 2.04–2.13 dB (±0.05 dB). Overshoot and R_LM are seed-independent. Before they were computed from the noise statistics, the counted overshoot at 3e-3 of one realization ranged over 21.5–24.7 % and R_LM over 0.89–0.94 (seven seeds), and the calibration had used a low draw (21.8 % for an expected 22.9 %); the recalibration moved the predictions by −0.02 … +0.06 dB.
- **The 33.6 GHz case is predicted within 0.1 dB, the 20.7 and 18 GHz cases are 0.13–0.53 dB pessimistic**, growing as the filter narrows. Within 0.5 dB of the published mean for the central calibration, but systematically high, so TDECQ through narrow filters is not validated to the measurement's 0.3 dB.
- **Equalizer taps.** The published 9-tap equalizers have a stronger first post-cursor and second precursor (F4: c₋₂ = 18 %, c₁ = −25 %, main 1.40) than Lightstone's (6–13 %, −10 … −23 %, main 1.23–1.36). The real transmitter has ISI that a 2nd-order VCSEL with a 3-tap FIR does not have. Back-to-back, the published TDECQ improves by 0.25 dB from 5 to 9 taps, Lightstone's by < 0.05 dB.
- **Overshoot sweep: not reproduced.** Slide 10 is nearly flat (F4: 3.81 dB at 13 %, 3.46 dB at 26 %). Lightstone, with the calibrated transmitter and only the FIR strength changed, gives 6.47 → 3.19 dB. The deck says the FIR *and the VCSEL driver* were re-optimized for each overshoot, so the measured points are not one transmitter; the comparison is not clean, and the test pins the difference instead of a pass.
- **Noise type matters.** Calibrating F1 with random jitter instead of RIN (1.47 ps RMS) closes the eye for all three filters, so the measurement is not jitter-limited. A RIN spectrum with the relaxation-oscillation peak was tested and makes F3/F4 worse, not better (below).
- **Threshold adjustment and the noise model** (`scripts/v21_noise_models.py`). The deck reports that the 2 % threshold window lowers TDECQ by about 0.05 dB for this transmitter; in Lightstone it lowers F1 by 0.66 dB. The study takes the noiseless reference-receiver waveform of the calibrated transmitter, adds noise of a chosen model, recalibrates its level on F1 = 2.12 dB and predicts F2–F4 (Δ to the published mean; one noise seed, ±0.07 dB):

  | Noise model | F2 | F3 | F4 | Threshold window benefit at F1 |
  |---|---|---|---|---|
  | white, σ ∝ P(t) (Lightstone's RIN) | −0.07 | +0.06 | +0.24 | 0.63 dB |
  | white, constant σ | −0.01 | +0.17 | +0.37 | 0.08 dB |
  | relaxation-oscillation peak (\|H_VCSEL\|), σ ∝ P / constant | +0.22 / +0.25 | +0.55 / +0.63 | +0.82 / +0.92 | 0.57 / 0.08 dB |
  | low-frequency (10 GHz pole), σ ∝ P / constant | +0.22 / +0.25 | +0.56 / +0.62 | +0.83 / +0.89 | 0.53 / 0.05 dB |

  Findings: the large threshold benefit comes from noise that grows with the power level (σ ∝ P, as RIN); with level-independent noise it is 0.05–0.08 dB, as measured. So the measured transmitter's noise is dominated by a level-independent part (for example the scope's optical-to-electrical converter, which the deck's FlexDCA setup does not back out, or a different RIN behaviour). **The noise model does not explain the pessimistic F3/F4**: level-independent noise makes them slightly worse, and noise concentrated at the relaxation oscillation or at low frequencies much worse (+0.5 … +0.9 dB); white noise fits best. The remaining gap is on the signal side: the published 9-tap equalizers show ISI that the 2nd-order VCSEL with a 3-tap FIR does not have (above). Fitting the VCSEL response to F2–F4 would close it, but would then no longer be a prediction.
- **Found and fixed during V21:** R_LM and overshoot of the TDECQ result were measured on one noisy realization and scattered with the noise seed (above). The TDECQ node now computes them from the noiseless waveform and σ(t).

## 6. V22: single-mode IM/DD (EML, G.652), option A

**Model.** Stage 2 starts with the small-signal model at the power level (`docs/model/eml.md`, `smf.md`): a narrow-linewidth EML with transient chirp α, G.652 fiber, and the detected power filtered by cos θ − α sin θ with θ = π λ² f² D L / c. The field-level model (option B) follows and will measure the small-signal error.

**V22a, dispersion** (`graph_tests.rs`, `single_mode`). The formula D(λ) = S₀/4·(λ − λ₀⁴/λ³) with the 802.3 worst cases reproduces −11.7 / +6.6 ps/nm for 400GBASE-FR4 (2 km, 1264.5–1337.5 nm, S₀ = 0.092; 802.3cu D1.0 comments #1/#2) and the eight 10 km values of stassar_cu_adhoc_041719 (CWDM and 800 GHz grids, S₀ = 0.093) within 0.06 ps/nm. The G.652 preset's own LP01 dispersion from the mode solver lies between the two worst cases at all four CWDM4 wavelengths (−3.82, −1.99, −0.25, +1.42 ps/(nm·km)), with λ₀ inside 1300–1324 nm.

**V22b, chirp–dispersion transfer.** EML → SMF → PIN: the detected power is exactly T·(cos θ − α sin θ) times the emitted power (α = 0, ±1, 2; both signs of D; < 10⁻¹²), and the first notch lies where the closed form puts it. Without dispersion the chirp has no effect.

**V22c, TDECQ on the FR4 lane** (`tests/python/test_v22_single_mode.py`, example `links/400g-fr4-lane.json`; 53.125 GBd PAM-4, 40 GHz EML, 2 km):

| Lane | D·L | α = −1 | α = 0 | α = +1 |
|---|---|---|---|---|
| 1271 nm, λ₀ = 1324 nm | −10.4 ps/nm | 1.16 dB | 0.78 dB | 0.48 dB |
| 1331 nm, λ₀ = 1300 nm | +5.5 ps/nm | 0.58 dB | 0.76 dB | 0.97 dB |

Back-to-back 0.75 dB. As expected, chirp of the right sign compresses pulses (lower TDECQ) and of the wrong sign broadens them; without chirp, 2 km of O-band dispersion costs < 0.1 dB at 53 GBd. **Not yet compared with measurements.** Candidate: the measured TDECQ − SECQ vs. dispersion of 100G-per-lane transmitters in anslow_3cu_02a_0519 (−70 … +40 ps/nm, several suppliers); it needs the chirp of the measured devices, which is not published, and large dispersions where the small-signal model is least accurate, so it is planned together with the field model.

## 7. V23: single-mode at the field level (option B) and the small-signal error

**Model.** At the graph setting `level` = `field`, a chirped EML is propagated as the complex envelope E = √P·exp(j α/2 · ln P) through the dispersion exp(jπλ²f²DL/c) and detected as |E|² (`docs/model/smf.md`, `eq:smf-field`). This is exact for transient chirp; the `power` level keeps the small-signal transfer of V22. Noise is linearized around the signal in both.

**V23a** (`graph_tests.rs`, `single_mode`): the two models give the same mean power; their AC difference is below 5 % at ER 0.4 dB over 10 km at 1271 nm and shrinks to under a third of that at ER 0.1 dB (∝ modulation depth), for α = 0, ±1; without dispersion they are identical. **V23b** (`tests/python/test_v23_field.py`): the detected power equals an independent NumPy implementation of the field model to 1.8 × 10⁻¹³.

**V23c, error of the small-signal model on TDECQ** (400GBASE-FR4 lane, 1271 nm, λ₀ = 1324 nm, 53.125 GBd PAM-4; small-signal / field):

| Length | D·L | ER | α = −0.5 | α = 0 | α = +1 | α = +2 |
|---|---|---|---|---|---|---|
| 2 km | −10 ps/nm | 5 dB | 0.96 / 0.95 | 0.78 / 0.78 | 0.48 / 0.47 | 0.23 / 0.23 |
| 10 km | −52 ps/nm | 5 dB | 3.01 / 2.88 | 1.48 / 1.46 | 0.11 / 0.17 | −0.63 / −0.01 |
| 10 km | −52 ps/nm | 8 dB | 2.92 / 2.70 | 1.41 / 1.39 | 0.05 / 0.29 | −0.69 / 0.92 |
| 20 km | −104 ps/nm | 5 dB | closed | closed | 0.86 / 1.50 | −0.26 / 3.54 |

Findings:
- **At the FR reach (2 km, O-band) the small-signal model is as good as the field model** (≤ 0.01 dB for every chirp), so V22 holds for FR.
- **Without chirp it stays within 0.05 dB up to 10 km**, even at ER 8 dB.
- **With chirp and long fiber it fails, always optimistically**: at 10 km and α = 2 it predicts better than back-to-back (negative TDECQ from pulse compression that the field model limits), and at 20 km it misses by 0.6–3.8 dB. LR (10 km) links with chirped EMLs need the field level.
- Not yet compared with measurements (as for V22).

## 8. V24: polarization optics and polarization multiplexing

**Model** (`docs/model/polarizer.md`, `waveplate.md`, `polarization-controller.md`, `pbs.md`, `pbc.md`, `poincare-analyzer.md`). Polarization elements are 2×2 Jones matrices accumulated per source contribution and applied to its polarization state (exact for partially polarized light through its incoherent Jones decomposition). They need the `stokes` or `field` level. Light of different lasers is incoherent and adds in power. Not yet: one laser split onto both polarizations (coherent recombination).

**Tests** (`graph_tests.rs`, `polarization`; `tests/python/test_v24_polarization.py`):
- **P1**: without polarization components the detected power is the same at the `power`, `stokes` and `field` levels (< 10⁻¹²). At `power` the components stop with a message.
- **P2**: Malus' law with a 30 dB extinction floor at three angles, and ½ for unpolarized light, at `stokes` and `field` (< 10⁻⁹).
- **P3/P4**: λ/4 at 45° turns linear 0° into circular; λ/2 at θ gives linear 2θ; two equal orthogonal sources give DOP < 0.02 and a trajectory on the s₁ axis; a random fiber rotation keeps DOP = 1 and the two channels antipodal.
- **P5**, paddle polarization controller: the bend retardance Γ = π·a·N·d²/(λ·D) gives 0.47 waves for Lefèvre's λ/2 example coil (80 µm fiber, 2 turns at R = 0.85 cm, 663 nm; patent US 4,389,090) and scales as 1/λ; λ/4 · λ/2 · λ/4 paddles at (0, (ψ + χ)/2, ψ) take H to the state (ψ, χ) for four targets including circular (< 10⁻⁹).
- **V24a**, polarization multiplexing: two EMLs on X and Y, a PBC, a half-wave plate rotating by φ, a PBS. The detected power at `x` is cos²φ·P_X(t) + sin²φ·P_Y(t) sample by sample (< 10⁻¹²) at `stokes` and `field`, and on average with 2 km of fiber in between. On the example `links/polmux-2x100g.json` (2 × 53 GBd PAM-4 at 1310 nm, 2 km), the SER of both channels stays below 10⁻¹² up to 8° rotation (crosstalk 1.9 %), is 3 × 10⁻¹¹ at 20° (11.7 %), 0.19 at 30° and 0.56 at 45°.

---

## 9. V25: mode-group multiplexing over few-mode fiber

**Model** (`docs/model/fmf.md`, `mode-mux.md`, `mode-demux.md`). Space-division multiplexing by principal mode groups with direct detection: a mode-group multiplexer launches channel k into group g_k, the few-mode fiber couples adjacent groups weakly (coupled-power model, first order in κL), and a demultiplexer sends each group to its own receiver. No MIMO: light in the wrong group is crosstalk. Light that changes group along the fiber arrives spread out between the two groups' delays (a box of width |τ_a − τ_h|·L). Not modeled: per-mode coherent MDM with MIMO, mode-dependent loss, strong coupling.

**Tests** (`graph_tests.rs`, `sdm`; `tests/python/test_v25_mgdm.py`):
- **M1**, lumped crosstalk: three EMLs at 1550 nm, mux, 2 km few-mode fiber without coupling, demux. Receiver k gets Σ_h mux(j→h)·demux(k←h)·T of channel j, exactly (< 10⁻¹²); with −20 dB per adjacent group in both devices the neighbours arrive 17 dB below the wanted channel.
- **M2**, distributed coupling: group 1 launched, −20 dB/km over 2 km. The group-2 port carries κL·T with the box spread |τ₁ − τ₂|·L around (τ₁ + τ₂)L/2, transfer κL·T·sinc(πf|τ₁ − τ₂|L) (< 10⁻⁸); the group-1 port T·(1 − κL).
- **M2b**: the first-order transfer against the exact two-group coupled-power equations (matrix exponential per frequency, 0–100 GHz): difference < 1.5·(κL)² for κL = 0.001 … 0.05.
- **M3**: total power over the six groups conserved (< 10⁻¹²); a group couples only into its neighbours.
- **Link** (`links/mgdm-3x100g-fmf.json`, 3 × 53.125 GBd PAM-4, 2 km): SER of every channel below 10⁻¹⁸ with −20 dB devices and −25 dB/km fiber coupling; with −12 dB devices the middle channel (two neighbours) fails first (SER 4 × 10⁻³, outer channels 4 × 10⁻¹¹ and 2 × 10⁻⁷).

The few-mode fiber (graded-index, a = 18 µm, α = 1.90) and the device values are illustrative; nothing here is compared with a measurement yet. A published reference for a later comparison: mode-group multiplexing with direct detection over 2.2 km of OM2 fiber with four mode groups (Benyahya et al., JLT 2018).

## 10. V26: erbium-doped fiber amplifier, single- and few-mode

**Model** (`docs/model/edfa.md`). Two-level Er³⁺ rate and propagation equations with the transverse dependence kept: the population at every radius follows the local intensities of signals, pump and ASE, and each light's gain is its overlap integral with the inverted ions. That gives single-mode gain, saturation and ASE, and for few-mode fiber the gain per mode group (differential modal gain) from the doping profile and the pump's mode. ASE travels on as an optical contribution; the photodiode adds signal–ASE and ASE–ASE beat noise. Cross sections are illustrative (tabulated absorption, McCumber emission).

**Tests** (`graph_tests.rs`, `edfa`; `tests/python/test_v26_edfa.py`):
- **E1**, unpumped: transmission exp(−σ_a Γ n_t L), Γ from the mode solver (within 0.02 dB).
- **E2**, full inversion: gain exp(σ_e Γ n_t L) (within 0.05 dB); ASE per mode and polarization n_sp·hν·(G − 1) with n_sp ∈ [1, 1.01]; noise figure 2·n_sp, the 3 dB quantum limit.
- **E3**, saturation: against the closed-form two-level solution for confined doping (Saleh et al. 1990), from −20 to +6 dBm input, within 0.01 dB.
- **E4**, few-mode overlap integrals: the absorption of mode groups 1–3 of the few-mode fiber for whole-core and ring doping equals exp(−σ_a Γ_g n_t L) with Γ_g the group's power in the doped region (within 0.03 dB).
- **E5**, beat noise: the receiver's σ² equals Z²(fs/2)(4R²S·P̄ + 4R²S²B_o) to 10⁻⁶; the ASE power reaches the detector.
- **E6–E9**, pump laser and doped fiber as separate components (`edfa_parts`): they equal `edfa` with the same pump (< 10⁻⁹). Backward pumping has the same small-signal gain (26.35 dB) and a higher noise figure (3.52 vs 3.36 dB at −30 dBm, 5.24 vs 3.84 dB at +5 dBm) than forward pumping, and slightly more saturated output (48.31 vs 48.26 mW). A pump shared 1:2 gives each fiber the gain of half the pump. A remote 1480 nm pump through 20 km arrives with exactly the span loss.
- **Link** (`links/fm-edfa-mgdm.json`): with 15 dB extra loss the three mode-group channels fail without the amplifier (SER ≈ 7 × 10⁻²). With a cladding-pumped few-mode EDFA all groups gain 15.1–15.6 dB (NF 5.5 dB), SER 3–6 × 10⁻⁶. With a 0.3 W LP01 core pump the gains spread over 28 dB and groups 2 and 3 fail.

Not compared with a measured amplifier: the cross sections are a typical shape, the fiber an illustrative design. Candidates for a comparison: published single-mode EDFA gain and NF curves, and few-mode EDFA DMG measurements (e.g. Ip 2012).

## 11. V27: polarization-mode dispersion

**Model** (`docs/model/smf.md`, "Polarization-mode dispersion"). A fiber with PMD is a chain of randomly oriented birefringent sections with a frequency-dependent Jones matrix J(ω); the mean DGD is D_PMD·√L. At the `field` level the EML's envelope is propagated through J(ω) and any polarization optics after it and detected exactly. At the `power` and `stokes` levels first-order PMD: the light splits over the two principal states with their delays (generalized to polarization optics after the fiber). The Poincaré analyzer reports the DGD and the principal state.

**Tests** (`graph_tests.rs`, `pmd`; `tests/python/test_v27_pmd.py`):
- **Q1**, one section (first-order PMD exact): DGD as set (< 10⁻⁶ of a sample); detected power γ·P(t − Δτ/2) + (1 − γ)·P(t + Δτ/2) sample by sample (< 10⁻⁸ of the peak) at the `stokes` and the `field` level, γ from the analyzer's principal state.
- **Q2**, statistics: 2000 fibers of 100 sections, 80 km at 0.5 ps/√km: mean DGD within 3 % of D_PMD·√L, ⟨Δτ²⟩/⟨Δτ⟩² = 3π/8 (Maxwell) within 3 %; J(ω) unitary.
- **Q3**, higher order: 50 sections, mean DGD ≈ 1 ps over 10 km (zero chromatic dispersion): the exact field model and the first-order terms agree within 2 × 10⁻³ of the peak power; mean power conserved; a PBS after the fiber passes ½(1 + s₁) of the light; `power` and `stokes` levels identical.
- **Q4**, time-varying state: with one section (DGD 0.375 symbols, launch between the principal states) the analyzer's trajectory moves, and its total power equals the detected power sample by sample (< 10⁻⁹) at the `field` and `stokes` levels; without PMD it stays at one point.
- **Link** (Python): 10 km, 53.125 GBd PAM-4 at 1310 nm with a 5-tap FFE: one fiber realization with DGD 4.0 / 11.9 / 19.9 ps (0.21 / 0.63 / 1.06 UI) gives SER 0 / 3.6 × 10⁻²² / 9.6 × 10⁻¹⁵ (the FFE removes much of the two-path ISI); with one section the SER depends on the launch polarization by more than a factor 10.

Not compared with a measured fiber. The section model and its Maxwell statistics are standard (Gordon & Kogelnik 2000); time drift of PMD is not modeled.

## 12. V28: coherent transmission (QPSK, 16-QAM, one polarization)

**Model** (`docs/model/qam-source.md`, `coherent-transmitter.md`, `coherent-receiver.md`, and the parts `laser.md`, `iq-dac.md`, `iq-modulator.md`, `coherent-frontend.md`, `coherent-dsp.md`). The coherent transmitter puts the QAM symbols onto the optical field (RRC or NRZ drive, nested-MZM transfer, laser phase noise). The channel acts on the field (dispersion, delays, polarization and PMD, loss, EDFA gain; ASE as complex field noise). The receiver mixes the component along its LO polarization with the LO (balanced detection, LO shot and thermal noise) and runs a DSP chain: CD compensation, frequency offset, timing, carrier phase (Viterbi–Viterbi or blind phase search), a least-squares equalizer and decisions. It reports counted BER and SER, SNR and EVM, the BER from the SNR, and the OSNR. Transmitter and receiver also exist as parts: laser, IQ DAC and IQ modulator; laser (LO), coherent front end (90° hybrid, balanced photodiodes; currents `i` and `q`) and coherent DSP. The parts run the same code as the combined nodes.

**Tests** (`graph_tests.rs`, `coherent`; `tests/python/test_v28_coherent.py`):
- **C0**, mapping: Gray coding (neighbours one bit apart), unit mean energy, decisions invert the mapping.
- **C1**, noise-free: QPSK and 16-QAM back to back and after 80 km with ideal CD compensation: EVM < 10⁻³ %; without compensation BER > 0.1; the compensated D·L is the G.652 formula.
- **C2**, Gaussian noise (ASE-limited, ideal transmitter, 65 536 symbols): measured SNR = analytic SNR of ASE, shot and thermal noise within 0.1 dB; counted BER = theory at that SNR within the statistical error (QPSK 11 dB, 16-QAM 18 dB); SNR = 2·12.5 GHz·OSNR/R_s within 0.15 dB.
- **C3**, impairments: a 1 GHz LO offset is found within 5 MHz (< 0.4 dB at 37 dB SNR); phase noise of 1 and 10 MHz linewidth lowers the SNR; phase recovery beats a fixed phase by > 3 dB at 1 MHz.
- **C4**, parts = combined: laser + IQ DAC + IQ modulator and laser + front end + DSP (with Bessel–Thomson filters on `i` and `q`) give the combined nodes' SNR, OSNR, analytic SNR, received power and compensated D·L within 0.02 dB and the same bit errors, with 1 MHz linewidths, a 300 MHz LO offset, modulator compression, EDFA and receiver noise.
- **C5**, parts noise-free: 16-QAM through the parts and 80 km is error-free and the default SMF's 1312 ps/nm are compensated; `i` and `q` from two front ends are refused.
- **Link** (`links/coherent-32gbd.json`, Python): BER vs OSNR for QPSK and 16-QAM, with the BER from the SNR; 16-QAM needs about 7 dB more OSNR. Parts link (`links/coherent-parts-32gbd.json`): the DSP reports the front end's OSNR, power and D·L; a 1 GHz LO offset is found; an LO orthogonal to the signal detects nothing.

Not compared with a measured transceiver. Not modeled yet: dual polarization, IQ imbalance and skew, ADC resolution, fiber nonlinearity.

## 13. V29: fiber launch (lens and 3-axis stage)

**Model** (`docs/model/fiber-launch.md`). A lens focuses a collimated Gaussian beam to the waist w₀ = λf/(πw_in). The stage sets the fiber facet's offset (X, Y) and its distance Z behind the focus; a tilt sets the beam angle. The facet field (radius w(Z), curvature 1/R(Z), offset, tilt) is overlapped with the fiber's modes by the same coupling code as every launch.

**Tests** (`coupling.rs`, `launch.rs`, `graph_tests.rs` `fiber_launch`):
- **L1–L3**, closed forms (Joyce & DeLoach 1984) for a Gaussian beam into the exactly Gaussian LP01 mode of a parabolic-index fiber: offset in x and y, tilt in x and y, focus error, matched and unmatched waists, within 0.2 %.
- **L4**, combined offset, tilt and focus error: the single-Gaussian and the LG-mixture code agree to 10⁻⁹; power is conserved.
- **L5**, the node in a graph: power after the fiber = laser × lens × clipping × overlap (10⁻⁹) for five settings; on G.652 at 1550 nm with the default lens: 99 % coupled, 2 µm offset 0.6 dB, 100 µm focus error 2.4 dB.
- **L6**: a launch after a fiber is refused.
- **Alignment map**: maximum at the aligned position, symmetric in X; 32 angular points equal 256 to 10⁻¹⁵.

Not compared with a measured launch.

## 14. V30: camera at a fiber's end face (near field and speckle)

**Model** (`docs/model/camera.md`). The near field is the sum of the fiber's guided mode orientations with their output power and random phases (one seeded realization of the fiber), averaged over the source's spectrum through the modal delays. Two scrambled polarizations add as independent patterns. A CMOS or InGaAs sensor (typical quantum efficiency) turns it into electrons with shot and read noise.

**Tests** (`graph_tests.rs` `camera`):
- **C1**, a matched, centred Gaussian launch into a parabolic-index fiber excites only the Gaussian LP01 mode: D4σ = 2w₁ within 1 %, image power = power meter within 0.2 %, speckle contrast < 0.02.
- **C2**, a narrow laser launched off centre into multimode fiber: fully developed speckle behind a polarizer (contrast 0.7 … 1.2), 1/√2 of that with two polarizations (Goodman 2007), power kept within 1 %.
- **C3**, a 400 GHz wide source over 1 km: contrast below 0.35 of the narrow laser's.
- **C4**: a silicon sensor at 1550 nm sees nothing and warns; free-space light at the camera is refused.
- **C5**, the speckle movie: no drift, identical frames; a 200 GHz laser sweep keeps the 2 m pattern (> 0.9) and decorrelates 1 km (< 0.6); 100 µε of strain changes the 2 m pattern (< 0.5) with the power kept in every frame; single-mode fiber never changes.

Not compared with measured camera images. The far field is not modeled yet.

## 15. V31: Kerr nonlinearity of single-mode fiber (SPM, XPM, FWM)

**Model** (`docs/model/smf.md`, `eq:nlse`, `eq:ssfm`). At the `field` level a span with `nonlinear` solves the nonlinear Schrödinger equation by the symmetric split-step Fourier method, with γ = 2πn₂/(λA_eff) from the mode solver's LP01 mode and the Manakov factor 8/9. The source's envelope is replaced by the nonlinear one, so the rest of the graph is unchanged.

**Tests** (`nonlinear.rs`, `graph_tests.rs` `nonlinearity`):
- **N1**, pure SPM without dispersion: exact (10⁻¹²).
- **N2**, γ = 0: the linear fiber is reproduced, coherent (SNR to 10⁻⁶ dB) and EML at the field level (10⁻⁹).
- **N3**, fundamental soliton over five dispersion lengths: shape kept within 1 %, power conserved; without the Kerr effect it spreads.
- **N4**, SPM broadening of a Gaussian pulse: √(1 + 4φ²/(3√3)) (Agrawal) within 0.5 %.
- **N5**, G.652 preset: A_eff 85 µm², γ 1.23 /(W·km); mean nonlinear phase γ_eff·P̄·L_eff exact; one 80 km span of 32 GBd QPSK: < 0.1 dB at −4 dBm, more than 3 dB SNR lost at +16 dBm.
- **N6**: warnings at the power level and for multimode fiber.
- **N7**, nonlinear interference of one 16-QAM channel: SNR_NLI falls 2.0 ± 0.15 dB per dB of launch power (P³).
- **Step size**: a 10× finer step changes the SNR by < 0.01 dB at +8 … +16 dBm.
- **X1**, joint WDM step with γ = 0: every channel's input returned (10⁻⁹).
- **X2**, XPM of two CW channels: −γ(P_self + 2P_other)L_eff within 1 %.
- **X3**, degenerate FWM with phase matching (D = 0, 0.3, 3 ps/(nm·km)): product power within 3 % of the closed form; near a zero of η the closed form is 5 % off and an independent NumPy split-step agrees with Lightstone.
- **W1**, three 32 GBd QPSK channels, +6 dBm, 80 km: γ = 0 equals the linear fiber; SNR_NLI of the centre 30.3 dB (SPM only), 29.2 dB (50 GHz neighbours), 30.2 dB (150 GHz); walk-off bound converged within 0.005 dB.

Not modeled yet: Raman, nonlinear interaction with ASE. Not compared with the GN/EGN model or measurements yet.

## 16. V32: dual-polarization coherent transmission with a 2×2 MIMO equalizer

**Model** (`docs/model/coherent-receiver.md`, `eq:coh-dp`, `eq:coh-mimo`). A dual-polarization QAM source and transmitter send independent symbols on X and Y (one laser, half the power each). The receiver is polarization-diverse (PBS, two 90° hybrids, LO split equally); after CD compensation, filter and timing a 2×2 MIMO equalizer of T-spaced FIR filters, adapted blind (CMA; 16-QAM: CMA then RDE), unmixes the polarizations; carrier recovery per output; the X/Y assignment and alignment are data-aided. In a nonlinear fiber both polarizations share one field (Manakov).

**Tests** (`graph_tests.rs` `dual_polarization`, `nonlinear.rs`):
- **D1**, DP-QPSK and DP-16-QAM over 80 km: error-free, SNR > 25 dB.
- **D2**, random rotation and PMD (mean DGD 4.5 ps), three fibers: error-free, SNR > 20 dB, convergence falls > 10 dB; a single-polarization receiver reads −4 dB SNR on the same light (seed 5).
- **D3**, X sent along the LO's Y: the swap is undone.
- **D4**, ASE-limited DP-16-QAM: SNR 3.0 ± 0.5 dB below single polarization at the same launch power; counted BER within a factor 2 of the Gaussian theory.
- **D5**: the separate coherent DSP refuses a dual-polarization reference.
- **X4 / D6**, Manakov SPM of two polarizations: exact without dispersion (10⁻⁹); DP-QPSK at −2 dBm < 0.2 dB, at +12 dBm > 3 dB lost.

Not compared with a measured transceiver. No time-varying polarization, no polarization-dependent loss.

## 17. Results by test

| ID | Where | Result |
|---|---|---|
| V1 | `tests/python` | Pass. Δn_eff ≤ 5.5 × 10⁻⁹ (LP01/11/21/02) |
| V2 | `lightstone-core` modes | Pass (groups 1–4 < 10⁻⁵; group degeneracy ⌈g/2⌉) |
| V3 | `lightstone-core` modes | Pass |
| V4 | `lightstone-core` coupling | Pass. Max. relative error 3.6 × 10⁻⁵ |
| V5, V6 | `lightstone-core` coupling | Pass |
| V7 | `lightstone-core` link | Pass |
| V8 | `lightstone-core` link | Pass: the OM4 preset's EMB with the default launch is 4710 MHz·km (minimum 4700; v0.13). Earlier defaults: v0.12 OFL 3966 / EMB 6850, v0.11 3590 / 6565 MHz·km |
| V9, V10 | `lightstone-core` rx | Pass (< 1 %) |
| V11, V12 | `lightstone-analysis` pam4 | Pass |
| V13 | `lightstone-analysis` tdecq | Pass (< 0.1 dB) |
| V19 | `tests/python/test_v19_tdecq.py` | Pass. No public IEEE TDECQ code or waveforms exist; the oracle is an independent NumPy implementation of the standard's text (symbol-agnostic histograms, crossing-time center with histogram shift, taps optimized for minimum TDECQ, OMA_outer per 121.8.4). Analytic ISI-free cases within 0.02 dB for both; Lightstone is 0.02–0.09 dB conservative on the reference link (0–150 m, jitter). V19 found and fixed three deviations: OMA_outer from mid-symbol settled runs (now 121.8.4, was 0.10–0.13 dB low), a 0.031 UI histogram window sampled at 3 points (now 0.04 UI, 16 points), and an eye center taken only from the MMSE optimum (now also the crossing-time center; a flat eye with symbol-constant noise read 0.5 dB high) (`docs/model/tdecq.md`) |
| V14a | `tests/python/test_v14_ieee_link_model.py` | Pass (v0.11). The re-implemented link model equations reproduce the five 850 nm sheets (T_e, T_c to 10⁻⁷, P_isi to 2 × 10⁻³ dB). Lightstone vs. the link model at 0–300 m: max. \|Δ\| 0.06 dB (α = 1.917) and 0.18 dB (α = 2.07), see Section 2 |
| V14b | `tests/python/test_v14b_pam4_link_model.py` | Pass (v0.12). The 802.3db method reproduces Table 167-12 (18.0 / 33.6 GHz) and the baseline reference responses (15.0 / 21.0 GHz) within 1.7 %. Lightstone's mode-resolved fiber and a Gaussian of the same bandwidth give the same TDECQ within 0.08 dB. Worst case vs. Table 167-12: within 0.15 dB with the chromatic dispersion matched; 0.09–0.30 dB less TDECQ at 100 m with Lightstone's own dispersion (germania-doped core; pure silica: 0.4–0.6 dB) (Section 3) |
| V20 | `tests/python/test_v20_broadcom.py` | Consistent. The digitized S21 is fitted within 0.17 dB rms (2nd order) and 0.065 dB (with parasitic pole); both fibers have EMB 4700 MHz·km at 853 nm. ISI-only TDECQ 2.2–2.5 dB, below the measured 3.7 dB; the measurement implies RIN ≈ −139 dB/Hz at ER 4 dB (Section 4). The test pins these values |
| V21 | `tests/python/test_v21_marvell.py` | Partial. Calibrated on back-to-back overshoot, R_LM and TDECQ; predicted TDECQ through the 802.3db fiber emulation: 33.6 GHz within 0.05 dB, 20.7 GHz +0.13…+0.29 dB, 18 GHz +0.33…+0.53 dB against the published mean (repeatability 0.3 dB). TDECQ vs. overshoot not reproduced (driver re-optimized per point in the measurement) (Section 5) |
| V22 | `graph_tests.rs` (`single_mode`), `tests/python/test_v22_single_mode.py` | Pass. 802.3 dispersion limits within 0.06 ps/nm; chirp–dispersion transfer exact (< 10⁻¹²); G.652 preset dispersion between the 802.3 worst cases; TDECQ vs. chirp sign as expected (Section 6). No measurement comparison yet |
| V23 | `graph_tests.rs` (`single_mode`), `tests/python/test_v23_field.py` | Pass. Field model equals a NumPy implementation (< 10⁻¹²); small-signal limit reached; small-signal TDECQ error ≤ 0.01 dB at 2 km, up to 3.8 dB with strong chirp at 20 km (Section 7) |
| V24 | `graph_tests.rs` (`polarization`), `tests/python/test_v24_polarization.py` | Pass. Malus' law, waveplate rotations, paddle controller (bend retardance, any-to-any state), DOP of orthogonal sources, unitary fiber rotation; polmux crosstalk sin²φ exact (Section 8) |
| V25 | `graph_tests.rs` (`sdm`), `tests/python/test_v25_mgdm.py` | Pass. Lumped and distributed crosstalk exact; first order within 1.5·(κL)² of the exact coupled-power solution; power conserved (Section 9) |
| V26 | `graph_tests.rs` (`edfa`, `edfa_parts`), `tests/python/test_v26_edfa.py` | Pass. Gain unpumped, fully inverted and saturated within 0.01–0.05 dB of the closed forms; NF at the quantum limit; few-mode overlap integrals; beat noise exact (Section 10) |
| V27 | `graph_tests.rs` (`pmd`), `tests/python/test_v27_pmd.py` | Pass. One section exact; mean DGD and Maxwell ratio within 3 %; field and first order within 2 × 10⁻³ at ⟨Δτ⟩ ≈ 1 ps (Section 11) |
| V28 | `graph_tests.rs` (`coherent`), `tests/python/test_v28_coherent.py` | Pass. Noise-free recovery after 80 km, SNR and BER against theory for QPSK and 16-QAM, OSNR relation, frequency offset and phase noise; the parts reproduce the combined nodes within 0.02 dB (Section 12) |
| V29 | `coupling.rs`, `launch.rs`, `graph_tests.rs` (`fiber_launch`) | Pass. Offset, tilt and focus error against the Gaussian closed forms within 0.2 %; the node's power chain to 10⁻⁹ (Section 13) |
| V30 | `graph_tests.rs` (`camera`) | Pass. LP01 spot D4σ within 1 % of 2w₁; speckle contrast ≈ 1 behind a polarizer and 1/√2 without; spectral averaging; image power = power meter; the speckle movie under strain and laser sweep (Section 14) |
| V31 | `nonlinear.rs`, `graph_tests.rs` (`nonlinearity`) | Pass. Exact SPM, soliton within 1 %, SPM broadening within 0.5 %, linear limit, P³ growth; XPM phase within 1 %, FWM within 3 % (and = NumPy), three-channel WDM (Section 15) |
| V32 | `graph_tests.rs` (`dual_polarization`), `nonlinear.rs` | Pass. Rotation and PMD unmixed error-free; DP SNR 3 dB below SP; swap undone; Manakov SPM exact (Section 16) |
| V29 | `graph_tests.rs` (`bias_and_isolator`) | Pass. Carrier leakage of five bias-error combinations equals the closed form; the controller's voltages equal the static parameters; locked leaves < 10⁻³ of the open-loop leakage; zero errors reproduce the unbiased result; the isolator equals an attenuator of the same loss |
| V15 | `tests/python` | Pass, with the tolerances in Section 1. The original 10⁻⁹ target was not reachable: finite-difference derivatives of n_eff(λ) amplify the ~10⁻¹³ eigenvalue differences between the two solvers |

---

## 18. Known limitations

- TDECQ uses MMSE taps and symbol-aware histograms; V19 sizes the deviations against an independent implementation of the IEEE method (0.02–0.09 dB conservative). Not compared with a commercial scope or measured TDECQ.
- α is a calibrated parameter, not a measured profile. Profile dispersion is modeled since v0.12 (germania-doped core).
- PRBS13Q seed and bit order have not been verified bit-for-bit against Clause 120.5.11.2.1.
- SER, EH and EW are for an unequalized slicer. At ≥ 100 m the default link needs equalization, which matches practice for 100G/lane SR.
- Fiber presets are single fibers with ideal power-law profiles, calibrated at 850 nm. Away from 850 nm they are optimistic against the TIA worst-case bandwidth (V18: OM4 +24 % at 918 nm), so WDM results at 880–940 nm over OM3/OM4 are optimistic. Import of measured DMD data is planned.
- Chromatic dispersion of the launched modes is about 6 % below the IEEE 802.3 MMF value (V14b), which makes the 100 m TDECQ 0.1–0.3 dB optimistic.
- Two comparisons with published measurements: V20 (RIN and ER unknown and fitted) and V21 (calibrated back-to-back, predicted with fiber emulation: up to 0.5 dB pessimistic for the 18 GHz filter). No comparison with measured waveforms.
- Single-mode links: the `power` level uses a small-signal chirp–dispersion model, accurate at FR reach but optimistic with chirp at 10 km and beyond (V23); the `field` level is exact for the signal, with the noise linearized. No adiabatic chirp (DML), no MPI. Not compared with single-mode measurements yet.
- Polarization: fixed polarization per source and per fiber span; no PMD, no polarization-dependent loss in fibers, no time-varying polarization, no coherent recombination of one laser on two polarizations (V24).
- RIN is white (no relaxation-oscillation peak) and grows with the power level. V21 suggests the measured transmitter's noise is mostly level-independent (threshold adjustment); the noise model does not explain V21's pessimistic narrow-filter TDECQ, the transmitter's ISI is the likelier cause (`scripts/v21_noise_models.py`).
- If you have measured eye diagrams, SER or TDECQ of a multimode link, please open an issue.

---

## 19. Browser performance

Measured in headless Chromium in a development VM (software rendering), not on a laptop: a fiber-length change ≈ 95–100 ms engine time (≈ 125 ms until painted), a connector-offset change ≈ 150 ms (includes re-coupling); TDECQ runs only on slider release (≈ 70 ms).
