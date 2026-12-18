# Changelog

All notable changes to Lightstone. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/) (before 1.0, a minor version may change the graph format or the Python API).

The version covers the Rust crates, the Python package [`lightstone`](https://pypi.org/project/lightstone/) and the browser editor.

## [Unreleased]

### Fixed

- Editor: the TIA symbol's feedback resistor now starts at the input line (it ended inside the amplifier).
- Editor: nodes whose ports depend on their parameters (combiner inputs, splitter outputs, analyzer channels) showed the default ports after a change; the ports from the engine were not matched to their nodes.

### Added

- **TDECQ options like a sampling scope** (802.3cd/db): `fiber_emulation` (Gaussian filter of Table 167-12, e.g. 18 GHz for 100 m OM4), `precursors` (position of the main equalizer tap, e.g. 3 of 9), `threshold_adjust` (thresholds may move by up to 1 % or 2 % of OMA); the result reports overshoot/undershoot at 1e-2 and 3e-3 and R_LM of the reference-receiver waveform. In Python as keyword arguments of `lightstone.tdecq`, in the editor in the TDECQ node.
- **Driver pre-emphasis and level mismatch:** `tx_fir` (T-spaced taps, e.g. [c₋₁, c₀, c₁], normalized to Σc = 1) and `rlm` (inner PAM-4 levels towards the middle; R_LM as in IEEE 802.3 Clause 94).
- **Scope view of the eye diagram** in the editor: graticule and scale readouts like a sampling scope, colour grade or grey persistence, hover readout, X/Y markers, zoom and pan recomputed at full resolution, Run / Stop / Single / Clear acquisition from the simulated waveform, fullscreen mode (also from the eye node: *↗ Scope* or double-click; the node shows a miniature of the scope screen), and a results table (levels, outer amplitude, eye heights and widths, R_LM, overshoot/undershoot at 1e-2 and 3e-3, SER, TDECQ of the graph).
- **Electrical analyzer with 1–4 channels and a scope view**: the electrical spectrum analyzer gets a `channels` parameter (`in`, `in2` … `in4`) and, in the editor, a scope screen with Spectrum, Time and Transfer tabs (graticule, hover readout, markers, zoom/pan, fullscreen, Run/Single in the time view). The Transfer tab shows gain, phase and group delay of each channel relative to CH1 on three stacked screens, e.g. before and after a filter, with the −3 dB frequency and the delay (validated against the analytic Bessel–Thomson response, S3). The node shows a small scope screen with *↗ Scope*.
- **PRBS15Q test pattern** (32 767 symbols, ITU-T O.150 PRBS15 Gray-coded like PRBS13Q), as used by scopes and in published TDECQ measurements; not defined in IEEE 802.3. Editor: pattern selector (sets the grid length).
- **Validation V20** against a published measurement: Broadcom's TDECQ of 3.7 dB after 75 m worst-case OM4 (802.3 100GSR, Jan 2020), with the VCSEL response digitized from the deck. ISI alone gives 2.2–2.5 dB; the measurement implies a RIN of about −139 dB/Hz at ER 4 dB (RIN and ER are not published). See [`docs/validation.md`](docs/validation.md).
- **Validation V21** against a published measurement (Marvell, 802.3db, Sept 2021): the transmitter is calibrated on back-to-back overshoot, R_LM and TDECQ, and TDECQ through the fiber emulation is predicted (33.6 GHz within 0.1 dB; 20.7 / 18 GHz 0.1–0.5 dB pessimistic). TDECQ vs. overshoot is not reproduced. Data read from the deck's charts in `tests/python/data/marvell_ghiasi_tdecq.json`.
- **Text boxes on the canvas:** Markdown with tables, links and math (`layout.notes`, ignored by the engine). "+ Text" in the toolbar; double-click to edit in place. Raw HTML is not rendered and only safe link types are allowed, since notes can come from shared links.
- **Links that open a graph:** `?example=<id>` opens a bundled example, and *Menu → Copy link to this graph* puts the whole graph with its notes into the link (`#g=…`, compressed; nothing is uploaded). New example `v21-marvell` (validation V21 with explanatory notes): `https://lightstone-photonics.github.io/lightstone/?example=v21-marvell`.
- **Example graphs reorganized:** `examples/graphs/links/` and `examples/graphs/validation/`, two groups in the menu, and text boxes that explain each example. New: `v20-broadcom` (validation V20 as a graph). The 100G SR lane is the start page; the former start page `pam4-100m-om4` (the same link without TDECQ) is removed, and links to it open the 100G SR lane.
- **TDECQ overshoot/undershoot and R_LM from the noise statistics:** in a graph the TDECQ node computes them from the noiseless reference-receiver waveform and the exact Gaussian σ(t) (`amplitude_method` "gaussian"), so they no longer scatter with the noise seed (before: R_LM 0.89–0.94, overshoot 21.5–24.7 % on the V21 transmitter). `lightstone.tdecq` on a given waveform still counts. V21 recalibrated (predictions moved by −0.02 … +0.06 dB).
- TDECQ faster on long patterns (Toeplitz equalizer fit, no per-sample modulo in the inner loops), same results.
- **TDECQ node shows its measurement chain** (reference receiver, fiber emulation, equalizer taps/precursors/threshold window) and warns when fiber emulation is on after a real fiber (the channel would be counted twice). The report includes `ref_rx_f3db`.
- `CONTRIBUTING.md`, `CITATION.cff` and issue templates (bug, feature, measured data).
- V21 noise-model study (`scripts/v21_noise_models.py`): the large benefit of threshold adjustment comes from Lightstone's level-dependent RIN (measured transmitter: mostly level-independent noise); no noise model explains the pessimistic 20.7/18 GHz predictions.
- **Single-mode links (stage 2, first part):** `eml` (electro-absorption modulated laser: bandwidth, chirp α, RIN, linewidth, 1260–1360 nm) and `smf` (G.652 preset: one guided mode from the mode solver, attenuation, dispersion from the fiber or the 802.3 formula with λ₀/S₀, e.g. the worst cases). Chromatic dispersion acts on chirped narrow-line sources through the small-signal transfer cos θ − α sin θ. PIN responsivity can be given at any wavelength (`responsivity_wavelength`). Example `400g-fr4-lane` (EML at 1271 nm, 2 km at the worst-case −10.4 ps/nm). Validation V22: 802.3 dispersion limits, exact transfer function, TDECQ vs. chirp sign. Not yet compared with single-mode measurements.
- **Field level for single-mode links (V23):** with `settings.level = "field"` a chirped EML is propagated as a complex envelope through the fiber's dispersion and detected as |E|², exact for transient chirp (noise linearized). The small-signal model stays at the `power` level; V23 maps its TDECQ error (≤ 0.01 dB at 2 km, optimistic by up to 3.8 dB with strong chirp at 20 km). The `400g-fr4-lane` example runs at the field level.
- **Polarization:** `polarizer`, `waveplate`, a fiber paddle **`polarization_controller`** (loops on 1–4 rotatable paddles, bend retardance from loops, loop diameter and each source's wavelength; default 3/6/3 loops on Ø56 mm ≈ λ/4·λ/2·λ/4 at 1310 nm), polarization beam splitter `pbs` and combiner `pbc`, a fixed random polarization rotation of the single-mode fiber (`rotation`), and a **Poincaré analyzer** (Stokes vector and DOP of each source and of all light, the trajectory over time; a rotatable sphere in the editor and on the node). Its fullscreen scope view adds ▶ Play with a time strip of s₁, s₂, s₃ and power, a polarization-ellipse inset, a demux angle sweep (crosstalk of an ideal PBS at θ, best angle) and the crosstalk distribution under a random fiber rotation without tracking. Needs the `stokes` or `field` level. Example `polmux-2x100g` (two lasers on X and Y). Validation V24: Malus' law, waveplate rotations, polmux crosstalk sin²φ exact.
- **Space-division multiplexing by mode groups (V25):** a few-mode fiber `fmf` (illustrative graded-index preset: six mode groups at 1550 nm, groups 1–3 within 30 ps/km) with optional distributed coupling between adjacent mode groups (`crosstalk_db_per_km`; first-order coupled-power model, coupled light arrives with a box-shaped delay spread between the two groups' delays), and a mode-group multiplexer `mode_mux` and demultiplexer `mode_demux` (photonic lantern: one port per group, insertion loss, lumped crosstalk into adjacent groups). Direct detection, no MIMO. Example `mgdm-3x100g-fmf` (3 × 53 GBd PAM-4 at 1550 nm over 2 km). Validated against closed forms and the exact coupled-power equations. The EML wavelength range now reaches the C-band (1260–1625 nm).
- **Erbium-doped fiber amplifier `edfa` (V26), single- and few-mode:** two-level rate and propagation equations with the transverse dependence kept, so each mode group's gain follows from the overlap integrals of its intensity and the pump's with the doped region (whole core or ring). Core pump in any mode group (980 or 1480 nm) or cladding pump; gain saturation by signals, pump and forward/backward ASE; output ASE as an optical contribution that travels on through fibers and (de)multiplexers; signal–ASE and ASE–ASE beat noise at the photodiode; gain, noise figure and differential modal gain in the report and on the node. Illustrative Er cross sections (McCumber emission). Example `fm-edfa-mgdm` (cladding-pumped few-mode EDFA in the mode-group link). Amplifiers can also be built from parts: a `pump_laser` (980/1480 nm, into a core mode group or the inner cladding) and an `erbium_fiber` with a forward pump port (`pump_fwd`; pump light on `in` works too) and an optional backward pump port (`pump_bwd`), for backward, bidirectional, shared (one pump split over several doped fibers) and remote pumping; leftover pump light travels on and the photodiode warns about it. The multimode presets (`mmf`) take the same mode-group coupling (`crosstalk_db_per_km`), for mode-group multiplexing over standard multimode fiber; it stays a preset (no conversion to a custom fiber). The fiber view of a node fed by several sources can now show each source's light (e.g. each mode-group channel), not only the first one's.
- **Polarization-mode dispersion (V27):** optional `pmd` on the single-mode fiber (`smf`, `custom_fiber`): random birefringent sections with a PMD coefficient (ps/√km), section count and seed (one fiber realization; DGD Maxwell distributed around D·√L). Exact at the field level (the EML's field through the frequency-dependent Jones matrix, including polarization optics after the fiber); first-order PMD (two principal states with their delays) at the power and stokes levels. The Poincaré analyzer reports DGD and principal state and draws the output polarization across the signal band as an arc around the principal-state axis; the editor has a PMD switch on the single-mode fiber. Example `pmd-10km` (with and without PMD side by side).
- **Optical spectrum analyzer:** span up to 1700 nm in the editor (pumps at 980/1480 nm, C/L band), a large spectrum plot in the inspector with a fullscreen mode (also from the node's *↗ Scope*); plot axes print wavelengths as plain numbers and scale their ticks with the plot size. The bandpass filter's centre reaches 1625 nm.
- Eye report: level means, thresholds, eye heights and widths, SER, outer amplitude, R_LM and overshoot/undershoot. Rust: `eye_window` (time/voltage window and symbol range) and `eye_amplitude`.

## [0.2.0] – 2026-12-03

### Added

- **Measured waveforms:** `lightstone.read_waveform` / `measured_waveform` load a scope capture (CSV, text or `.npy`) and compute TDECQ and eye metrics with the same code as the simulation ([`docs/measured-data.md`](docs/measured-data.md)).
- **TDECQ equalizer taps:** option `ffe_taps` (odd, 1–15, default 5; 1 = no equalizer).
- **SSPRQ test pattern** (65535 symbols). Marked *unverified*: not yet checked against the standard's symbol list.
- **Link-type example graphs** ([`docs/examples.md`](docs/examples.md)): 100G SR lane at 53.125 GBd PAM-4 (802.3db), 25GBASE-SR at 25.78125 GBd NRZ (802.3by), and a 200G-per-lane preview at 106.25 GBd (*not validated*; only the symbol rate is from 802.3dj). Each example lists what comes from the standard, what is a Lightstone assumption, and what is validated.
- **Editor:**
  - Settings popover next to Run: symbol rate in GBd with presets (10.3125 to 106.25 GBd), line rate, samples per UI, pattern periods, mode resolution, signal level, seed; warns when a VCSEL is too slow for the symbol rate.
  - Start page with the PAM-4 example, eye diagram and analyzer.
  - Port signal types (optical, electrical, data) on the nodes and in the inspector.
  - GitHub link in the header.
  - Phone layout: compact toolbar, palette behind "+ Add", full-width canvas, inspector below the canvas.

### Changed

- Noise seeds above 2^53 − 1 are stored as strings in graph JSON, so the browser keeps them exactly and reproduces the Python noise. Numbers, decimal strings and hex strings are accepted on input.
- Decimal inputs in the editor always show "." as decimal point, independent of the browser language; a typed "," is accepted.
- Taller canvas and inspector in the editor.
- `scripts/make_examples.py` keeps the node layout of existing example graphs.

### Fixed

- Formulas in the model documents that GitHub's math renderer showed as raw text (`\thickspace`, `\{`, `\,` and similar).
- Flaky browser test that counted nodes before the canvas had loaded the graph.

## [0.1.0] – 2026-11-19

First public release.

- Component graph engine in Rust with Python bindings (PyO3) and a browser editor (Svelte, WebAssembly). A graph saved in the browser runs unchanged in Python and vice versa.
- Components: PRBS/PAM-4/NRZ source, driver with jitter (RJ, DCD, SJ, clock recovery), VCSEL (modulation response with resonance and damping, RIN, mode-field launch), connector with launch offset and tilt, OM3/OM4/OM5 and custom multimode fiber (LP mode solver on the index profile), attenuator, splitter, combiner, probe, WDM mux/demux, bandpass filter, PIN photodiode, TIA, Bessel–Thomson filter, FFE, receiver output.
- Analysis: PAM-4/NRZ analyzer with semi-analytic SER and BER, eye diagram, TDECQ (IEEE method, MMSE taps), power meter, optical and electrical spectrum.
- Custom components in Python or Rust.
- Validation against IEEE 802.3 material and analytic results, V1–V19 ([`docs/validation.md`](docs/validation.md)).
- Editor: runs, parameter sweeps, undo/redo, frames, examples (reference link, SWDM4), export as JSON, CSV, PNG and SVG.
- Wheels for Linux, macOS and Windows on PyPI. License MIT OR Apache-2.0.

[Unreleased]: https://github.com/lightstone-photonics/lightstone/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/lightstone-photonics/lightstone/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/lightstone-photonics/lightstone/releases/tag/v0.1.0
