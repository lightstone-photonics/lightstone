# 3D bench (illustrative)

The editor's **3D bench** button shows the current graph as an optical bench in 3D: the parts on an optical table, the instruments on a shelf behind it, and the cables between them. It is generated live from the graph and the last run. It shows what a setup could look like in a lab, for teaching, planning and presentations.

It is **illustrative**: not to scale, not a layout, not simulated in 3D. The view says so in a banner and in every exported picture. All numbers on it (cable glow, instrument screens) are the simulation's results from the editor; the 3D models add no physics.

## What it shows

**Placement.**
- Every node stands where it is on the graph canvas: graph x along the table, graph y from back to front, 1 px = 1 mm. Parts that would overlap are pushed apart along the table.
- The table has an M6 hole grid on 25 mm centres and grows in 300 mm steps around the parts, as breadboards come in 300 mm multiples.
- Bench-top instruments stand in one row on a shelf behind the table, in the order of their graph x. They include the analyzers, the AWG (IQ DAC), the pattern generator and the QAM source. A camera stands on the table at the fiber end; its display, a monitor with the beam-profiler software, stands on the shelf in the same row, connected by a USB cable.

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
| eye diagram | live colour-graded eye: the last 50, 200 or 1000 symbols sliding through the pattern (*Eye screens* in the panel), or the build-up of the whole pattern |
| PAM-4 analyzer, TDECQ | the node's readout (SER, BER, TDECQ …) |
| Poincaré analyzer | the sources' polarization states, seen along s₃ |
| power meter | backlit LCD with the reading in large digits (dBm), the same in W, and an auto-range bar |
| EDFA, lasers, attenuator | their readout or settings |
| camera | its monitor on the shelf, with beam-profiler software titled with the camera's name: the live false-colour image of the fiber's end face, power, D4σ, centroid, speckle contrast and exposure |

## 3D models

Each kind has a model built from simple shapes and procedural textures (`web/src/lib/bench/scene.js`, `textures.js`). They are typical shapes, not real products.

**Lettering.** Panels and stickers name the function and show settings from the graph, for example "OPTICAL SPECTRUM ANALYZER · 1546–1554 nm", "IQ MODULATOR · Vπ 3.0 V · IL 5.0 dB" or "G.652.D SMF · 80.0 km · 0.20 dB/km". There are no brands or model numbers.

**Instruments** on the shelf:
- **Body and panel:** rounded body, a recessed screen in a bezel, softkeys beside and below the screen, a keypad, a rotary knob with grip ridges, a power switch with LED.
- **Lettering:** the printed name and setting, and labelled front-panel jacks at the cable positions.
- **Sides and feet:** ventilation grilles, carry handles with brackets, tilt feet in front.

**Parts on the table:**

| Kind | Model |
|---|---|
| `laser` | bench-top laser source: wavelength, power and linewidth on its display, POWER/TEC/EMISSION LEDs, key switch, enable button, tuning knob, heat-sink fins on the sides |
| `pump_laser` | butterfly package with 14 pins and a fiber boot on a TEC plate and a finned heat sink, red sticker with wavelength and power |
| `eml`, `vcsel` | transmitter module on an evaluation board (traces, silkscreen, standoffs) |
| `driver`, `tia`, `ffe`, `receiver_output` | evaluation board with a chip and SMA edge launchers |
| `bessel_thomson` | inline SMA filter with hex flats |
| `iq_modulator` | gold package with a ridged lid on a mounting plate: mounting tabs and screws, three SMA RF inputs, DC bias pins, fiber boots, label with V_π and insertion loss |
| `coherent_transmitter` | transmitter instrument |
| `smf`, `fmf`, `mmf`, `custom_fiber`, `erbium_fiber` | spool with spoked flanges, visible winding in the jacket colour (yellow single-mode, aqua OM3/OM4, lime OM5, green few-mode, magenta erbium), hub, label with fiber type, length and attenuation |
| `attenuator` | variable attenuator with knob and display |
| `optical_isolator` | fiber isolator module with the direction of light (▶▶▶), isolation and insertion loss printed on top |
| `bias_controller` | bench unit with a display of the lock state, the residual or the drift of the three bias points, a knob and LEDs; its bias outputs (violet cables) are on the back face and go to the front face of the modulator |
| `connector` | mating sleeve with APC rings |
| `fiber_launch` | fiber launch system: lens in a mount on a post with two tilt screws, a 3-axis flexure stage with three micrometers and the fiber chuck, the converging beam from the lens to the facet; the chuck moves with the stage (exaggerated: µm shown as mm) |
| `camera` | camera body with an objective on a post, sensor type and magnification on the label, on the table; a USB cable up to its monitor on the shelf |
| `splitter`, `combiner`, `probe`, `wdm_*`, `bandpass_filter` | fused-coupler tube on a tray, with the split ratio or function printed |
| `mode_mux`, `mode_demux` | photonic lantern: a glass taper in a holder |
| `edfa` | 19-inch-style unit with rack ears: gain, noise figure and pump on the screen |
| `polarizer`, `waveplate` | rotation mount with a graduated ring on a post and post holder, the optic turned to the set angle, two collimators on posts, the beam between them |
| `pbs`, `pbc` | beam-splitter cube on a kinematic platform with adjusters, collimators and beam |
| `polarization_controller` | three paddles at their set angles, each holding as many fiber loops as set |
| `pin` | photodiode module with responsivity on the label |
| `coherent_frontend` | integrated coherent receiver (gold package) on an evaluation board, fiber pigtails to the SIG and LO inputs, SMA launchers for I and Q |
| `iq_dac` | arbitrary waveform generator (2 channels) |
| `prbs13q` | pattern generator |
| `qam_source` | laptop with keyboard, showing the constellation |
| `power_meter` | handheld power meter on its kickstand: rubber bumper, large LCD, softkeys and navigation pad, the fiber adapter at the bottom of the front, the sensor port on top |
| analyzers | instruments as in the table above |

Kinds without a model are a grey box with an orange label.

**Cables.** Optical cables end in FC connectors with a knurled nut, body and strain-relief boot. Electrical cables end in SMA plugs with a hex nut. Optical cords longer than 45 cm lie with a slack loop. Free-space beams between collimators glow with the power arriving at the part, like the patch cords.

**Table and room.**
- **Breadboard:** M6 holes on 25 mm centres, a black damping strip around the edge.
- **Legs:** with pneumatic isolators.
- **Shelf:** a shelf on aluminium profiles.
- **Shadows and light:** soft shadows, with a contact shadow under each part. Neutral image-based lighting gives the reflections on metal.

**Size.** The examples have about 50 000–90 000 triangles in 400–700 meshes, without the cables. Repeated hardware (screws, keys, nuts, pins) shares its geometry. The unit test keeps a scene below 250 000 triangles.

## Using it

- **Navigation:** drag to orbit, right-drag to pan, scroll to zoom.
- **Selection:** click a part, or its name in the parts list, to select it. The side panel shows its readout, its controls, its jacks and its warnings. On closing (Escape or *Show in the editor*), the part is selected in the editor.
- **Parts list:** groups the parts by kind with their count, a starting point for a parts list of a real setup.
- **Export:** *PNG* saves the current view.
- **Loading:** three.js (about 210 kB gzipped) is loaded only when the view is opened.

## Operating the bench

The bench changes the graph like the editor does. Every change re-runs the simulation (with *Live update* on), is one undo step, and is saved with the graph.

**Turning controls.** Drag up or right to turn up; 300 px cover the full range. The mouse wheel steps finer, and Shift steps 10 times coarser. The value shows while turning, and the selected part's panel has the same controls as sliders. The controls:

| Part | Control | Range |
|---|---|---|
| attenuator | knob: attenuation | 0 … 30 dB |
| laser | knob: output power | −10 … +20 dBm |
| EDFA | knob: pump power | 0 … 1000 mW |
| IQ DAC (AWG) | knob: drive voltage | 0 … 6 Vpp |
| waveplate, polarizer | rotation mount: angle | −90° … +90° |
| polarization controller | each paddle: angle | −90° … +90° |
| fiber launch | micrometers: stage X, Y; stage Z; tilt screws: tilt X, Y | ±10 µm; ±300 µm; ±60 mrad |

**Plugging cables.**
- **Plug:** click an open jack, then the jack it should connect to; open jacks have dust caps. Or use *Plug…* and *Connect here* in the panels.
- **Unplug:** click a cable, then *Unplug*, or use *Unplug* in a part's jack list.
- **Rules:** as in the editor. An output connects to an input of the same signal type. An optical output already feeding a part asks for a splitter. Escape cancels a half-made connection.

**Follow the light.** *Follow the light* on a selected part highlights its whole optical path: the parts it is connected to by optical cables, upstream and downstream. The other cables are dimmed, and every lit cable carries a tag with its power. The panel shows the **power budget** in signal order:
- for each part, the power arriving (the sum over its optical inputs) and leaving (the sum over its optical outputs), with the gain or loss in dB;
- the readouts of the analyzers the path reaches (BER, SNR, OSNR, peak).

For example, in `coherent-parts-32gbd`: laser 16.0 dBm → IQ modulator −15.4 dB → 80 km −16.0 dB → attenuator → EDFA +25.5 dB → front end, with the DSP's BER and SNR at the end. The numbers are the run's average powers, the same as on the editor's wires.

## Warnings and laser classes

Problems stand on the part as a sign; hovering shows the message, and the panel lists all of them.

- **Errors** (red): the engine's problems, for example an input that is not connected. The graph is then not simulated.
- **Warnings** (amber):
  - the engine's warnings from the run, for example pump light reaching a photodiode or a doped fiber without pump;
  - a photodiode receiving more than +3 dBm, a typical overload of a PIN receiver (an illustrative value: check the datasheet);
  - multimode light (from a VCSEL or multimode fiber) entering a single-mode part.
- **Laser classes** (yellow laser sign with the class): every part whose optical output carries more than the Class 1 limit. That is the accessible emission at an open connector. The class follows from the simulated average power and the most restrictive wavelength present, using the continuous-wave limits of IEC 60825-1:2014 for a small source ([RP Photonics: laser safety classes](https://www.rp-photonics.com/laser_safety_classes.html)):

| Wavelength | Class 1 limit |
|---|---|
| 700–1050 nm | 0.39 mW × C4, C4 = 10^(0.002(λ/nm − 700)); 0.78 mW at 850 nm |
| 1050–1200 nm | 1.95 mW |
| 1200–1400 nm | 15.6 mW (the edition-2 value; edition 3 is higher there, so this is conservative) |
| above 1400 nm | 10 mW |

Class 3R is up to 5 × the Class 1 limit, Class 3B up to 0.5 W, and above that Class 4. Class 1M and other conditions are not considered. In the coherent examples the 16 dBm laser (40 mW) and the 13 dBm LO (20 mW) at 1550 nm are about Class 3R; a 100 mW pump at 980 nm is Class 3B. **This is an approximation for planning, not a laser safety assessment.**

There is no check of connector types (APC/UPC), because the graph does not describe them.

## Limits

- **Not real geometry:** sizes are typical, not of specific products, and positions follow the graph canvas, not a real table plan. Lengths of patch cords are cosmetic; the simulated fiber lengths are on the spools' labels.
- **Light along the cables:** the glow shows the power at the cable's source port. Losses along a patch cord are not part of the model (patch cords are wires in the graph).
- **Controls and checks cover what the graph models:** connectors have no APC/UPC type, patch cords have no loss, and the photodiode overload is a typical value, not a datasheet value.
- **Not a digital twin yet:** nothing is synchronized with a real setup. Measured data can be loaded in the editor (`measured-data.md`), but the bench does not show it at the instrument yet.
- **WebGL needed:** without it the view shows a message instead.

Tests:
- `web/test/bench.test.mjs` checks:
  - the layout: every node placed, no overlaps, cables end at the connectors, signal types and glow;
  - the scene: one pickable part per node, a ray from above picks the part under it, the size guard;
  - the checks: Class 1 limits at 850, 1310 and 1550 nm, classes, the light path in signal order with its budget, PIN overload, plug rules.
- The browser test (`web/e2e/graph.mjs`) opens the bench of `coherent-parts-32gbd` and checks:
  - the parts, the cables and a rendered picture;
  - selection from the parts list, and the two Class 3R lasers;
  - turning the attenuator's knob in 3D to 15.0 dB, and following the light with its budget row;
  - unplugging the attenuator (error on the part) and plugging it back.
