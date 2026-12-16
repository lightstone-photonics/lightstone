"""Generate the link-type example graphs in examples/graphs/links/ (run after changing defaults).

Each graph starts from the engine's reference link (lightstone.Graph.reference), changes only
the values listed in its `layout.example` block, and adds analysis nodes. The block records the
source of each value and what is validated; the browser shows it in the examples menu and
docs/examples.md lists it. The text notes on the canvas (`layout.notes`) are written here too,
with the numbers of the run filled in. Validation graphs (examples/graphs/validation/) are made
by scripts/v20_broadcom.py and scripts/v21_marvell.py. Run:  python scripts/make_examples.py
"""

import json
from pathlib import Path

import lightstone

OUT = Path(__file__).resolve().parents[1] / "examples" / "graphs" / "links"
DOCS = "https://github.com/lightstone-photonics/lightstone/blob/main/docs"


def base(sps=8, baud=None, levels=4, ffe_taps=5):
    lane = {"tx": {"sps": sps, "levels": levels}, "rx": {"ffe_taps": ffe_taps}}
    if baud:
        lane["tx"]["baud"] = baud
    return lightstone.Graph.reference(lane_config=lane)


def finish(g, name, example, tdecq_taps=None, notes=None, layout_from=None):
    after = "ffe" if "ffe" in g.nodes() else "rxf"
    g.add("ana", "pam4_analyzer").wire(after, "ana").wire("src", "ana.ref")
    g.add("eye", "eye_diagram", width=300, height=200).wire(after, "eye").wire("src", "eye.ref")
    if tdecq_taps:
        g.add("tq", "tdecq", ffe_taps=tdecq_taps).wire("el1", "tq").wire("src", "tq.ref")
    cfg = g.config
    # Keep node positions and sizes arranged in the editor; only the example block is regenerated.
    path = OUT / f"{name}.json"
    old = json.loads(path.read_text()).get("layout", {}) if path.exists() else {}
    if not old and layout_from:
        # A new example: start from the layout of a similar one (same node ids).
        old = {k: v for k, v in json.loads((OUT / f"{layout_from}.json").read_text())["layout"].items()
               if k in ("positions", "sizes", "frames")}
        for k in ("positions", "sizes"):
            if "vcsel" in old.get(k, {}) and "eml" in g.nodes():
                old[k]["eml"] = old[k].pop("vcsel")
    cfg["layout"] = {**{k: v for k, v in old.items() if k not in ("example", "notes")}, "example": example}
    g = lightstone.Graph(cfg).run()
    a = g.report("ana")
    t = g.report("tq")["tdecq_db"] if tdecq_taps else None
    if notes:
        cfg["layout"]["notes"] = notes(a, t)
    (OUT / f"{name}.json").write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: SER {a['ser']:.2e}, BER {a['ber']:.2e}" + (f", TDECQ {t:.2f} dB" if t is not None else ""))


def note(nid, x, y, w, h, text):
    return {"id": nid, "x": x, "y": y, "w": w, "h": h, "text": text}


def sci(x):
    """SER as text, e.g. 1.9e-7."""
    if x <= 0:
        return "below the analysis floor"
    m, e = f"{x:.1e}".split("e")
    return f"{m}e{int(e)}"


def notes_100g(a, t):
    return [
        note("note1", -12, -230, 1806, 180, f"""# 100G SR lane (IEEE 802.3db)

One lane of 100GBASE-SR / 400GBASE-SR4: an 850 nm VCSEL sends **53.125 GBd PAM-4** (2 bits per symbol, 106.25 Gb/s) over **100 m of OM4**. The receiver detects, filters and equalizes it (5-tap FFE); the analyzer counts symbol errors.

**Read it left to right:** Transmitter → Channel → Receiver front end → Data recovery. The node displays show the result of the last run: here SER **{sci(a['ser'])}** (the KP4 FEC needs BER below 2.4e-4) and **TDECQ {t:.2f} dB** at the transmitter's fiber output (limit 4.3 dB for SR in 802.3db).

Click a node to edit it; the model document with its equations is in the inspector. [What is validated]({DOCS}/examples.md)"""),
        note("note2", -12, 290, 834, 150, """### Try this

- **Fiber length:** click the fiber, drag *length* to 150 m: the eye closes and SER rises.
- **VCSEL bandwidth:** lower the VCSEL's resonance to 20 GHz and watch TDECQ.
- **Equalizer:** set the FFE to 1 tap (no equalizer), then 9 taps.
- **Compare:** press ▶ Run after each change; the runs are listed and can be compared and exported."""),
    ]


def notes_25g(a, t):
    return [
        note("note1", -12, -270, 1394, 210, f"""# 25GBASE-SR (IEEE 802.3by), NRZ

The previous generation: **25.78125 GBd NRZ** (one bit per symbol) over **100 m OM4**, no equalizer. The receive filter is a 4th-order Bessel–Thomson at 0.75 × the symbol rate.

At this rate the 100 m channel costs little: the eye is wide open and the SER is **{sci(a['ser'])}**, far below what FEC needs. Compare with the 100G lane, which needs an equalizer at twice the rate per lane."""),
        note("note2", -12, 290, 820, 110, """### Note on validation

The NRZ path is validated against the IEEE 802.3ae 10G link model at 10.3125 GBd (V14a, V14c, V16b), **not at 25.78 GBd**."""),
    ]


def notes_200g(a, t):
    return [
        note("note1", -12, -300, 1730, 240, f"""# 200G per lane: a preview (not validated)

**106.25 GBd PAM-4** (212.5 Gb/s) over **50 m OM4**, the symbol rate of 200 Gb/s-per-lane Ethernet (802.3dj). No IEEE multimode standard exists at this rate yet. The **50 GHz VCSEL** and its RIN are assumptions, chosen so that the link closes: SER **{sci(a['ser'])}**, TDECQ **{t:.2f} dB** with a 9-tap equalizer.

Real 100 GBd multimode links are harder than this graph suggests. Use it to explore trade-offs, not to predict."""),
        note("note2", -12, 290, 834, 190, """### Try this

- Set the VCSEL resonance to **35 GHz** (published 200G VCSELs, e.g. OFC 2024): how much does TDECQ grow?
- Lengthen the fiber from 50 m to 100 m.
- Change the FFE from 9 to 15 taps."""),
    ]


def notes_swdm4(g):
    sers = [g.report(f"ana{i}")["ser"] for i in range(4)]
    worst = max(range(4), key=lambda i: sers[i])
    return [
        note("note1", -24, -330, 1800, 260, f"""# SWDM4: four wavelengths in one fiber

Four VCSELs at **850, 880, 910 and 940 nm** each carry their own data. A WDM multiplexer combines them into **100 m of OM5**, a demultiplexer separates them again, and each channel has its own receiver, equalizer and analyzer.

OM5 is specified for 850–953 nm, but multimode bandwidth still falls away from 850 nm, so the channels differ: SER per channel {", ".join(sci(x) for x in sers)} (worst: channel {worst}, {[850, 880, 910, 940][worst]} nm). The optical spectrum analyzer shows the four lines after the mux.

Try it: change the fiber type to OM4 (bandwidth specified at 850 nm only) and compare the channels."""),
    ]


# 100 Gb/s per lane over multimode fiber: 100GBASE-SR / 200GBASE-SR2 / 400GBASE-SR4 (802.3db).
g = base()
finish(g, "100g-sr-lane", {
    "label": "100G SR lane (802.3db)",
    "note": "53.125 GBd PAM-4, 100 m OM4, 5-tap FFE; TDECQ with the 9-tap 802.3db reference equalizer",
    "describes": "One lane of 100GBASE-SR, 200GBASE-SR2 or 400GBASE-SR4 (IEEE 802.3db, Clause 167): "
                 "100 Gb/s per lane, 53.125 GBd PAM-4, 850 nm VCSEL, 100 m OM4.",
    "from_standard": ["symbol rate 53.125 GBd PAM-4", "reach 100 m OM4", "TDECQ reference receiver: "
                      "4th-order Bessel-Thomson at 26.5625 GHz (0.5 x baud)", "TDECQ reference equalizer: 9 taps"],
    "lightstone_defaults": ["VCSEL (28 GHz resonance, 0 dBm, ER 4 dB, RIN -140 dB/Hz)", "receiver noise and 5-tap link FFE",
                            "OM4 preset (minimum EMB 4700 MHz km at 850 nm)"],
    "validated": "Yes: V14b compares TDECQ at 53.125 GBd over worst-case OM4 with the 802.3db fiber emulation "
                 "(within 0.15 dB with matched dispersion), V19 the TDECQ method. docs/validation.md.",
}, tdecq_taps=9, notes=notes_100g)

# 25GBASE-SR (802.3by): 25.78125 GBd NRZ, 100 m OM4.
g = base(baud=25.78125e9, levels=2, ffe_taps=0)
g.set("rxf", f3db_rel=0.75)
finish(g, "25g-sr-nrz", {
    "label": "25GBASE-SR (802.3by), NRZ",
    "note": "25.78125 GBd NRZ, 100 m OM4, no equalizer; validated method, not validated at 25G",
    "describes": "25GBASE-SR (IEEE 802.3by, Clause 112): 25.78125 GBd NRZ, 850 nm VCSEL, 100 m OM4 (70 m OM3).",
    "from_standard": ["line rate 25.78125 GBd NRZ", "reach 100 m OM4", "receive filter: 4th-order Bessel-Thomson "
                      "at 0.75 x baud (as used for NRZ transmitter tests)"],
    "lightstone_defaults": ["VCSEL, receiver noise and OM4 preset as in the reference link", "no FFE"],
    "validated": "Partly: the NRZ path is validated against the IEEE 802.3ae 10G link model at 10.3125 GBd "
                 "(V14a, V14c, V16b), not at 25.78 GBd. 25GBASE-SR uses RS(528,514) FEC; no FEC margin is shown for NRZ.",
}, notes=notes_25g)

# 200 Gb/s per lane preview: 106.25 GBd PAM-4, 50 m OM4.
g = base(baud=106.25e9, ffe_taps=9)
g.set("vcsel", vcsel={"resonance_freq": 50e9, "damping": 0.7, "rin_db_hz": -145.0, "spectral_width_rms": 0.4e-9, "wavelength": 850e-9})
g.set("el1", length=50.0)
finish(g, "200g-lane-preview", {
    "label": "200G per lane, 106 GBd (preview, not validated)",
    "note": "106.25 GBd PAM-4, 50 m OM4, 50 GHz VCSEL, 9-tap FFE; not validated",
    "describes": "A 200 Gb/s-per-lane multimode lane: 106.25 GBd PAM-4, 850 nm VCSEL, 50 m OM4. No IEEE multimode "
                 "PMD at this rate is referenced here; the symbol rate is that of 200 Gb/s-per-lane Ethernet "
                 "(802.3dj, single-mode and electrical), the other values are assumptions.",
    "from_standard": ["symbol rate 106.25 GBd PAM-4 (as in 802.3dj)"],
    "lightstone_defaults": ["assumed: VCSEL resonance 50 GHz, RIN -145 dB/Hz", "assumed: 50 m OM4, 9-tap link FFE, "
                            "TDECQ with 9 taps", "receiver noise as in the reference link"],
    "validated": "No. Nothing at 106 GBd has been compared with a standard or a measurement. Use it to explore, "
                 "not to predict.",
}, tdecq_taps=9, notes=notes_200g)


def notes_fr4(a, t):
    return [
        note("note1", -12, -260, 1806, 210, f"""# 400GBASE-FR4 lane over 2 km of single-mode fiber

One of the four lanes of 400GBASE-FR4 (IEEE 802.3cu): an **EML** (a DFB laser with an electro-absorption modulator) sends 53.125 GBd PAM-4 at **1271 nm**, the CWDM4 lane farthest from the fiber's zero-dispersion wavelength, over **2 km of G.652 fiber** with the 802.3 worst-case dispersion (λ₀ = 1324 nm): **{DL_FR4:.1f} ps/nm**.

The laser's narrow line makes dispersion act on the optical field; together with the modulator's chirp α it shapes the received signal. The graph runs at the **field** level (⚙ Settings → Signal level): the EML's complex envelope goes through the fiber's dispersion and is detected as |E|². Here α = 0: TDECQ **{t:.2f} dB** at the fiber output, SER **{sci(a['ser'])}**. [What is validated]({DOCS}/examples.md)"""),
        note("note2", -12, 290, 834, 170, """### Try this

- **Chirp:** set the EML's chirp α to +1, then −1. Below λ₀ (negative dispersion) a positive α compresses the pulses and TDECQ drops; a negative α makes it worse.
- **Wavelength:** 1331 nm with the fiber's dispersion set to the 802.3 worst case λ₀ = 1300 nm (positive dispersion): now the signs swap.
- **Length:** 10 km (LR): the dispersion grows fivefold.
- **Model:** switch ⚙ Settings → Signal level to *power* for the small-signal model; at 2 km both agree within 0.05 dB (V23)."""),
    ]


# 400GBASE-FR4 lane 0 (802.3cu): EML at 1271 nm over 2 km G.652 with the 802.3 worst-case dispersion.
FR4_LAMBDA = 1271e-9
FR4_DISP = {"zero_dispersion_wavelength": 1324e-9, "dispersion_slope": 92.0}
DL_FR4 = FR4_DISP["dispersion_slope"] / 4 * (FR4_LAMBDA - FR4_DISP["zero_dispersion_wavelength"] ** 4 / FR4_LAMBDA ** 3) * 2000 * 1e3
g = base()
cfg = g.config
cfg["settings"]["level"] = "field"  # field model for the EML (eq:smf-field), V23
for n in cfg["nodes"]:
    if n["id"] == "vcsel":
        n["id"], n["kind"] = "eml", "eml"
        n["params"] = {"p_avg_dbm": 1.0, "er_db": 5.0, "eml": {"wavelength": FR4_LAMBDA, "chirp_alpha": 0.0, "bandwidth": 40e9,
                                                               "rin_db_hz": -145.0, "linewidth": 2e6}, "seed": n["params"]["seed"]}
    if n["id"] == "el1":
        n["kind"], n["params"] = "smf", {"type": "g652", "length": 2000.0, "attenuation_db_per_km": 0.4, "extra_loss_db": 0.0,
                                         "dispersion": FR4_DISP}
    if n["id"] == "pin":
        n["params"].update(responsivity=0.8, responsivity_wavelength=1310e-9)
for w in cfg["wires"]:
    w["from"], w["to"] = (x.replace("vcsel.", "eml.") for x in (w["from"], w["to"]))
g = lightstone.Graph(cfg)
finish(g, "400g-fr4-lane", {
    "label": "400GBASE-FR4 lane, 2 km SMF (802.3cu)",
    "note": "53.125 GBd PAM-4, EML at 1271 nm, 2 km G.652 at the 802.3 worst-case dispersion; single-mode (power-level model)",
    "describes": "One lane of 400GBASE-FR4 (IEEE 802.3cu, Clause 151): 100 Gb/s per wavelength on the CWDM4 grid "
                 "(1271/1291/1311/1331 nm), 2 km of single-mode fiber. This is lane 0, the one with the most negative dispersion.",
    "from_standard": ["symbol rate 53.125 GBd PAM-4", "lane wavelength 1271 nm (CWDM4)", "reach 2 km SMF",
                      "worst-case dispersion: lambda0 1324 nm, S0 0.092 ps/(nm2 km) (-10.4 ps/nm at 1271 nm)",
                      "TDECQ reference receiver: 4th-order Bessel-Thomson at 26.5625 GHz, 5-tap equalizer"],
    "lightstone_defaults": ["assumed EML: 40 GHz bandwidth, chirp 0, RIN -145 dB/Hz, ER 5 dB, 1 dBm",
                            "PIN 0.8 A/W at 1310 nm, receiver noise and 5-tap link FFE as in the reference link",
                            "fiber 0.4 dB/km, no connector loss"],
    "validated": "Partly: the dispersion values and the chirp-dispersion transfer are validated (V22a, V22b); TDECQ after "
                 "fiber has not been compared with measurements yet, and the model is small-signal (docs/model/eml.md).",
}, tdecq_taps=5, notes=notes_fr4, layout_from="100g-sr-lane")

# Polarization multiplexing: two EMLs on X and Y of one fiber (docs/model/pbc.md, pbs.md; V24).
def polmux():
    import math
    name = "polmux-2x100g"
    path = OUT / f"{name}.json"
    mis_deg = 8.0
    g = lightstone.Graph(settings={"sps": 8, "level": "field"})
    for i, (pol, seed) in enumerate((([1.0, 1.0, 0.0, 0.0], 2731), ([1.0, -1.0, 0.0, 0.0], 1234)), start=1):
        g.add(f"src{i}", "prbs13q", seed=seed)
        g.add(f"drv{i}", "driver")
        g.add(f"eml{i}", "eml", eml={"wavelength": 1310e-9}, stokes=pol)
        g.chain(f"src{i}", f"drv{i}", f"eml{i}")
    g.add("pbc", "pbc").wire("eml1", "pbc.x").wire("eml2", "pbc.y")
    g.add("poi_tx", "poincare_analyzer").wire("pbc", "poi_tx")
    g.add("fib", "smf", length=2000.0)
    g.add("pc", "waveplate", retardance=0.5, angle=math.radians(mis_deg / 2))
    g.add("poi_rx", "poincare_analyzer").wire("pc", "poi_rx")
    g.add("pbs", "pbs")
    g.chain("pbc", "fib", "pc", "pbs")
    for i, port in ((1, "x"), (2, "y")):
        g.add(f"pin{i}", "pin", responsivity=0.8, responsivity_wavelength=1310e-9)
        g.add(f"tia{i}", "tia").add(f"rxf{i}", "bessel_thomson").add(f"ffe{i}", "ffe", n_taps=5)
        g.add(f"ana{i}", "pam4_analyzer")
        g.wire(f"pbs.{port}", f"pin{i}").chain(f"pin{i}", f"tia{i}", f"rxf{i}", f"ffe{i}", f"ana{i}")
        g.wire(f"src{i}", f"ffe{i}.ref").wire(f"src{i}", f"ana{i}.ref")
    cfg = g.config
    pos = {"src1": [0, 0], "drv1": [280, 0], "eml1": [560, 0], "src2": [0, 170], "drv2": [280, 170], "eml2": [560, 170],
           "pbc": [860, 85], "poi_tx": [860, 260], "fib": [1140, 85], "pc": [1420, 85], "poi_rx": [1420, 260], "pbs": [1700, 85]}
    for i, y in ((1, 0), (2, 170)):
        for j, k in enumerate(("pin", "tia", "rxf", "ffe", "ana")):
            pos[f"{k}{i}"] = [1980 + 280 * j, y]
    r = lightstone.Graph(json.loads(json.dumps(cfg))).run()
    ser = [r.report(f"ana{i}")["ser"] for i in (1, 2)]
    tx, rx = r.report("poi_tx"), r.report("poi_rx")
    xt = math.sin(math.radians(mis_deg)) ** 2
    notes = [
        note("note1", 0, -320, 1960, 260, f"""# Polarization multiplexing: 2 × 100G on one wavelength

Two EMLs at 1310 nm send independent 53 GBd PAM-4 streams on the two orthogonal polarizations of one single-mode fiber: a **polarization beam combiner** puts laser 1 on X and laser 2 on Y, a **polarization beam splitter** separates them again at the receiver. The two lasers are independent, so their light adds without interference.

The **Poincaré analyzers** show the polarization: at the transmitter the two sources sit on opposite points of the sphere (X at s₁ = +1, Y at s₁ = −1), and the total light moves along the s₁ axis as the two PAM-4 powers change (average DOP {tx['dop']:.2f}). A polarization controller (here one half-wave plate) aligns the light to the PBS. It is **misaligned by {mis_deg:.0f}°**, so each receiver gets sin²({mis_deg:.0f}°) = {100 * xt:.1f} % ({10 * math.log10(xt):.0f} dB) of the other channel: SER {sci(ser[0])} / {sci(ser[1])}.

The graph runs at the field level (⚙ Settings → Signal level); polarization needs *stokes* or *field*."""),
        note("note2", 0, 560, 1400, 250, """### Try this

- **Align:** set the half-wave plate's slow axis to 0°: the crosstalk vanishes. At 22.5° (45° rotation) each receiver gets half of each channel and the eye closes.
- **Real fiber:** tick *Polarization rotation* on the fiber: the states move to random points of the sphere, and the receivers get a mix of both channels. One waveplate is not enough now: replace it with a *Polarization controller (paddles)* from the palette (three fiber paddles, about λ/4 · λ/2 · λ/4) and turn the paddles until the receiver-side sphere shows the sources back on s₁ = ±1; the scope view's angle sweep shows the remaining crosstalk. Note: both lasers carry the same PRBS13Q, shifted by thousands of symbols (as from one pattern generator and a delay line), so an analyzer that synchronizes to the pattern may lock onto the *other* channel and still show a clean eye: the sphere tells which one arrives.
- **Why products don't do this:** the fiber's rotation drifts with temperature and handling, so a real IM/DD receiver would need fast polarization tracking. Coherent receivers separate the polarizations in DSP instead."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "frames": [
            {"id": "frame1", "label": "Two transmitters, X and Y", "x": -20, "y": -40, "w": 1180, "h": 420},
            {"id": "frame2", "label": "Channel and polarization controller", "x": 1120, "y": 40, "w": 820, "h": 340},
            {"id": "frame3", "label": "Receivers X and Y", "x": 1960, "y": -40, "w": 1400, "h": 420},
        ],
        "notes": notes,
        "example": {
            "label": "Polarization multiplexing 2 × 100G (1310 nm)",
            "note": "two EMLs on X and Y, PBC, 2 km SMF, polarization controller, PBS; Poincaré spheres",
            "describes": "Polarization multiplexing with direct detection: two independent 53.125 GBd PAM-4 channels on the "
                         "two polarizations of one wavelength, separated by a polarization beam splitter.",
            "from_standard": ["symbol rate 53.125 GBd PAM-4 (as 100G-per-lane Ethernet); not an IEEE PMD"],
            "lightstone_defaults": ["EML, fiber and receiver defaults as in the 400GBASE-FR4 lane", f"polarization controller misaligned by {mis_deg:.0f} degrees"],
            "validated": "The polarization optics and the crosstalk sin^2 are validated exactly (V24); the link itself is an illustration.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: SER {ser[0]:.2e} / {ser[1]:.2e}, DOP Tx {tx['dop']:.3f}, Rx {rx['dop']:.3f}, crosstalk {xt:.4f}")


polmux()

# SWDM4 (hand-made layout, examples/graphs/links/swdm4-wdm-link.json): only its notes are generated.
path = OUT / "swdm4-wdm-link.json"
cfg = json.loads(path.read_text())
cfg["layout"]["notes"] = notes_swdm4(lightstone.Graph(cfg).run())
path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
print("swdm4-wdm-link: notes")
