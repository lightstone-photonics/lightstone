# 3D bench (illustrative)

The editor's **3D bench** button shows the current graph as an optical bench in 3D: the parts on an optical table, the instruments on a shelf behind it, and the cables between them. It is generated live from the graph and the last run. It shows what a setup could look like in a lab, for teaching, planning and presentations.

It is **illustrative**: not to scale, not a layout, not simulated in 3D. The view says so in a banner and in every exported picture. All numbers on it (cable glow, instrument screens) are the simulation's results from the editor; the 3D models add no physics.

## What it shows

**Placement.**
- Every node stands where it is on the graph canvas: graph x along the table, graph y from back to front, 1 px = 1 mm. Parts that would overlap are pushed apart along the table.
- The table has an M6 hole grid on 25 mm centres and grows in 300 mm steps around the parts, as breadboards come in 300 mm multiples.
- Bench-top instruments stand in one row on a shelf behind the table, in the order of their graph x. They include the analyzers, the AWG (IQ DAC), the pattern generator and the QAM source.

**Cables.** One cable per wire, from the source's output connector to the target's input connector:

| Signal | Cable | Connector |
|---|---|---|
| optical, single-mode light | yellow patch cord | FC/APC (green boot) |
| optical, from or to a multimode fiber or a VCSEL | aqua patch cord | |
| electrical | black coax | SMA (gold) |
| data | grey data cable | |

Cables between table parts lie on the table. Cables to the shelf run along the table's back edge and up the shelf front.

**Light in the patch cords.** With *Light in the patch cords* on, an optical cable glows with the average power at its source port from the last run: dark at −30 dBm or less, brightest at +20 dBm, logarithmic in between. Hovering a cable shows its power in dBm.

**Instrument screens.** The screens show the last run:

| Instrument | Screen |
|---|---|
| coherent DSP, coherent receiver | constellation density, with BER and SNR |
| optical spectrum analyzer | spectrum (10 dB/div) |
| electrical spectrum analyzer | signal and noise spectrum |
| eye diagram | colour-graded eye |
| PAM-4 analyzer, TDECQ | the node's readout (SER, BER, TDECQ …) |
| Poincaré analyzer | the sources' polarization states, seen along s₃ |
| power meter, EDFA, lasers, attenuator | their readout or settings |

## 3D models

Each kind has a model built from simple shapes (`web/src/lib/bench/scene.js`).

| Kind | Model |
|---|---|
| `laser` | bench-top laser source with a display of wavelength, power and linewidth |
| `pump_laser` | butterfly package on a finned heat sink |
| `eml`, `vcsel` | transmitter module on a small board |
| `driver`, `tia`, `ffe`, `receiver_output` | evaluation board with a chip |
| `iq_modulator` | long LiNbO₃-style package with RF connectors and fiber pigtails |
| `coherent_transmitter` | transmitter instrument |
| `smf`, `fmf` | fiber spool with its length on the label (yellow; green for few-mode) |
| `mmf`, `custom_fiber` | spool or coil in aqua |
| `erbium_fiber` | small spool in magenta |
| `attenuator` | variable attenuator with knob and display |
| `connector` | mating sleeve |
| `splitter`, `combiner`, `probe`, `wdm_*`, `bandpass_filter`, `mode_*` | fused-coupler tube on a tray |
| `edfa` | amplifier instrument with gain and noise figure |
| `polarizer`, `waveplate` | optic in a rotation mount on a post, between two collimators (turned to the set angle) |
| `pbs`, `pbc` | beam-splitter cube on a platform |
| `polarization_controller` | three-paddle controller, paddles at their set angles |
| `pin` | photodiode module |
| `coherent_frontend` | integrated coherent receiver on an evaluation board |
| `iq_dac` | arbitrary waveform generator (2 channels) |
| `prbs13q` | pattern generator |
| `qam_source` | laptop with the constellation |
| analyzers | instruments as in the table above |

Kinds without a model are a grey box with an orange label.

## Using it

- **Navigation:** drag to orbit, right-drag to pan, scroll to zoom.
- **Selection:** click a part, or its name in the parts list, to select it. The side panel shows its readout. On closing (Escape or *Show in the editor*), the part is selected in the editor.
- **Parts list:** groups the parts by kind with their count, a starting point for a parts list of a real setup.
- **Export:** *PNG* saves the current view.
- **Performance:** three.js (about 200 kB gzipped) is loaded only when the view is opened.

## Limits

- **Not real geometry:** sizes are typical, not of specific products, and positions follow the graph canvas, not a real table plan. Lengths of patch cords are cosmetic; the simulated fiber lengths are on the spools' labels.
- **Light along the cables:** the glow shows the power at the cable's source port. Losses along a patch cord are not part of the model (patch cords are wires in the graph).
- **Not a digital twin yet:** nothing is synchronized with a real setup. Measured data can be loaded in the editor (`measured-data.md`), but the bench does not show it at the instrument yet.
- **WebGL needed:** without it the view shows a message instead.

Tests: `web/test/bench.test.mjs` checks the layout (every node placed, no overlaps, cables end at the connectors, signal types and glow) and the scene (one pickable part per node; a ray from above picks the part under it). The browser test (`web/e2e/graph.mjs`) opens the bench of `coherent-parts-32gbd`, checks the parts, cables and a rendered picture, and selects a part from the list.
