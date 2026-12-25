"""Generate the link-type example graphs in examples/graphs/links/ (run after changing defaults).

Each graph starts from the engine's reference link (lightstone.Graph.reference), changes only
the values listed in its `layout.example` block, and adds analysis nodes. The block records the
source of each value and what is validated; the browser shows it in the examples menu and
docs/examples.md lists it. The text notes on the canvas (`layout.notes`) are written here too,
with the numbers of the run filled in. Validation graphs (examples/graphs/validation/) are made
by scripts/v20_broadcom.py and scripts/v21_marvell.py. Run:  python scripts/make_examples.py
"""

import json
import math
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
- **PMD:** tick *Polarization-mode dispersion* on the fiber and set 5 ps/√km (old fiber): the polarization now changes with frequency, so no setting of the controller removes the crosstalk completely; the receiver-side Poincaré analyzer lists the DGD.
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


# Mode-group division multiplexing: three channels on mode groups 1–3 of a few-mode fiber
# (docs/model/fmf.md, mode-mux.md, mode-demux.md; V25).
def mgdm():
    name = "mgdm-3x100g-fmf"
    path = OUT / f"{name}.json"
    length, xt_km = 2000.0, -25.0

    def build(mux_xt=-20.0, xt=xt_km):
        g = lightstone.Graph(settings={"sps": 8, "level": "field"})
        for i, seed in enumerate((2731, 1234, 4321)):
            g.add(f"src{i}", "prbs13q", seed=seed)
            g.add(f"drv{i}", "driver")
            g.add(f"eml{i}", "eml", eml={"wavelength": 1550e-9})
            g.chain(f"src{i}", f"drv{i}", f"eml{i}")
        g.add("mux", "mode_mux", groups=[1, 2, 3], insertion_loss_db=1.0, crosstalk_db=mux_xt)
        for i in range(3):
            g.wire(f"eml{i}", f"mux.in{i}")
        g.add("fib", "fmf", length=length, crosstalk_db_per_km=xt)
        g.add("demux", "mode_demux", groups=[1, 2, 3], insertion_loss_db=1.0, crosstalk_db=mux_xt)
        g.chain("mux", "fib", "demux")
        for i in range(3):
            g.add(f"pin{i}", "pin", responsivity=0.8, responsivity_wavelength=1310e-9)
            g.add(f"tia{i}", "tia").add(f"rxf{i}", "bessel_thomson").add(f"ffe{i}", "ffe", n_taps=5)
            g.add(f"ana{i}", "pam4_analyzer")
            g.wire(f"demux.out{i}", f"pin{i}").chain(f"pin{i}", f"tia{i}", f"rxf{i}", f"ffe{i}", f"ana{i}")
            g.wire(f"src{i}", f"ffe{i}.ref").wire(f"src{i}", f"ana{i}.ref")
        g.add("eye1", "eye_diagram", width=300, height=200).wire("ffe1", "eye1").wire("src1", "eye1.ref")
        return g

    cfg = build().config
    r = lightstone.Graph(json.loads(json.dumps(cfg))).run()
    ser = [r.report(f"ana{i}")["ser"] for i in range(3)]
    worse = lightstone.Graph(json.loads(json.dumps(build(mux_xt=-12.0).config))).run()
    ser12 = [worse.report(f"ana{i}")["ser"] for i in range(3)]
    pos = {}
    for i in range(3):
        y = 190 * i
        pos.update({f"src{i}": [0, y], f"drv{i}": [280, y], f"eml{i}": [560, y]})
        for j, k in enumerate(("pin", "tia", "rxf", "ffe", "ana")):
            pos[f"{k}{i}"] = [1980 + 280 * j, y]
    pos.update({"mux": [860, 190], "fib": [1140, 190], "demux": [1420, 190], "eye1": [3380, 190]})
    notes = [
        note("note1", 0, -350, 2000, 290, f"""# Mode-group multiplexing: 3 × 100G on one wavelength

Three EMLs at 1550 nm send independent 53 GBd PAM-4 streams through **one few-mode fiber**, each in its own **principal mode group**: a mode-group multiplexer (a photonic lantern) launches channel 0 into LP01 (group 1), channel 1 into LP11 (group 2) and channel 2 into LP21 + LP02 (group 3). After {length / 1000:.0f} km a demultiplexer sends each group to its own receiver.

The modes *inside* a group mix within metres and are detected together; *between* groups the coupling is weak, so no MIMO processing is needed. What reaches the wrong receiver is crosstalk: here −20 dB per neighbouring group in the multiplexer and in the demultiplexer, and {xt_km:.0f} dB/km along the fiber (light that changes group on the way arrives spread out in time, between the two groups' delays). SER {", ".join(sci(x) for x in ser)}: the middle channel has two neighbours and is worst.

The few-mode fiber is an illustrative graded-index design (a = 18 µm, 6 mode groups at 1550 nm), not a product. [What is validated]({DOCS}/examples.md)"""),
        note("note2", 0, 620, 1500, 210, f"""### Try this

- **Crosstalk:** set both (de)multiplexers' crosstalk to −12 dB: SER {", ".join(sci(x) for x in ser12)}.
- **Fiber coupling:** raise the fiber's crosstalk to −15 dB/km, or make it 10 km long.
- **Groups:** use groups 1, 2 and 4 on the multiplexer and the demultiplexer: group 4 has no common neighbour with group 2, but its delay differs more.
- **Inspect:** select the fiber to see its modes and delays per group."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "frames": [
            {"id": "frame1", "label": "Three transmitters at 1550 nm", "x": -20, "y": -40, "w": 860, "h": 600},
            {"id": "frame2", "label": "Mode-group mux, few-mode fiber, demux", "x": 840, "y": 120, "w": 1120, "h": 260},
            {"id": "frame3", "label": "Receivers for groups 1, 2, 3", "x": 1960, "y": -40, "w": 1720, "h": 600},
        ],
        "notes": notes,
        "example": {
            "label": "Mode-group multiplexing 3 × 100G (few-mode fiber)",
            "note": "three EMLs on mode groups 1–3 of a few-mode fiber, photonic-lantern mux/demux, direct detection",
            "describes": "Space-division multiplexing by mode groups with direct detection: three independent 53.125 GBd "
                         "PAM-4 channels in the principal mode groups of one few-mode fiber at 1550 nm.",
            "from_standard": ["symbol rate 53.125 GBd PAM-4 (as 100G-per-lane Ethernet); not an IEEE PMD"],
            "lightstone_defaults": ["illustrative graded-index few-mode fiber (a = 18 um, NA 0.16, alpha 1.90), 0.25 dB/km",
                                    "mux/demux: 1 dB insertion loss, -20 dB per adjacent group (photonic-lantern order of magnitude)",
                                    f"fiber group coupling {xt_km:.0f} dB/km", "EML and receiver defaults"],
            "validated": "The lumped and distributed crosstalk are validated against closed forms and the exact coupled-power "
                         "equations (V25); the fiber design and the link are illustrations, not compared with measurements.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: SER {', '.join(f'{x:.2e}' for x in ser)}; at -12 dB mux crosstalk {', '.join(f'{x:.2e}' for x in ser12)}")


mgdm()


# Few-mode EDFA in a mode-group multiplexed link (docs/model/edfa.md; V26).
def mgdm_edfa():
    name = "fm-edfa-mgdm"
    path = OUT / f"{name}.json"
    loss = 15.0

    def build(amp):
        g = lightstone.Graph(settings={"sps": 8, "level": "field"})
        for i, seed in enumerate((2731, 1234, 4321)):
            g.add(f"src{i}", "prbs13q", seed=seed).add(f"drv{i}", "driver")
            g.add(f"eml{i}", "eml", p_avg_dbm=3.0, eml={"wavelength": 1550e-9})
            g.chain(f"src{i}", f"drv{i}", f"eml{i}")
        g.add("mux", "mode_mux", groups=[1, 2, 3])
        for i in range(3):
            g.wire(f"eml{i}", f"mux.in{i}")
        g.add("fib", "fmf", length=2000.0, crosstalk_db_per_km=-25.0)
        g.add("att", "attenuator", loss_db=loss)
        g.chain("mux", "fib", "att")
        last = "att"
        if amp is not None:
            g.add("amp", "edfa", **amp).chain("att", "amp")
            last = "amp"
        g.add("demux", "mode_demux", groups=[1, 2, 3]).chain(last, "demux")
        for i in range(3):
            g.add(f"pin{i}", "pin", responsivity=0.8, responsivity_wavelength=1310e-9)
            g.add(f"tia{i}", "tia").add(f"rxf{i}", "bessel_thomson").add(f"ffe{i}", "ffe", n_taps=5)
            g.add(f"ana{i}", "pam4_analyzer")
            g.wire(f"demux.out{i}", f"pin{i}").chain(f"pin{i}", f"tia{i}", f"rxf{i}", f"ffe{i}", f"ana{i}")
            g.wire(f"src{i}", f"ffe{i}.ref").wire(f"src{i}", f"ana{i}.ref")
        return g

    def run(amp):
        r = lightstone.Graph(json.loads(json.dumps(build(amp).config))).run()
        return r, [r.report(f"ana{i}")["ser"] for i in range(3)]

    clad = {"cladding_pump": True, "pump_power": 2.0}
    cfg = build(clad).config
    r, ser = run(clad)
    a = r.report("amp")
    gains = [x["gain_db"] for x in a["groups"]]
    nf = a["channels"][0]["nf_db"]
    _, ser_none = run(None)
    r01, ser01 = run({"pump_power": 0.3})
    g01 = [x["gain_db"] for x in r01.report("amp")["groups"]]
    pos = {}
    for i in range(3):
        y = 190 * i
        pos.update({f"src{i}": [0, y], f"drv{i}": [280, y], f"eml{i}": [560, y]})
        for j, k in enumerate(("pin", "tia", "rxf", "ffe", "ana")):
            pos[f"{k}{i}"] = [2540 + 280 * j, y]
    pos.update({"mux": [860, 190], "fib": [1140, 190], "att": [1420, 190], "amp": [1700, 190], "demux": [1980, 190]})
    gtxt = " / ".join(f"{x:.1f}" for x in gains)
    notes = [
        note("note1", 0, -380, 2400, 320, f"""# A few-mode EDFA for mode-group multiplexing

The three-channel mode-group link of `mgdm-3x100g-fmf`, now with **{loss:.0f} dB more loss** (a passive split or a longer span) and a **few-mode erbium-doped fiber amplifier** before the demultiplexer. Without the amplifier every channel fails: SER {", ".join(sci(x) for x in ser_none)}.

Each mode group gains as much as its light overlaps the inverted erbium ions: the **overlap integrals** of the signal's and the pump's mode intensity with the doped core. Here the pump runs in the inner cladding (**2 W, cladding-pumped**): it fills the core evenly, so all groups gain alike, {gtxt} dB for groups 1, 2, 3 (noise figure {nf:.1f} dB). SER {", ".join(sci(x) for x in ser)}.

Pumping in the core's LP01 mode instead (0.3 W) inverts mostly the core's centre, where LP01 lives: the groups gain {" / ".join(f"{x:.1f}" for x in g01)} dB, a differential modal gain of {max(g01[:3]) - min(g01[:3]):.0f} dB over the three channels, and SER {", ".join(sci(x) for x in ser01)}.

The erbium cross sections and the fiber are illustrative (docs/model/edfa.md). [What is validated]({DOCS}/examples.md)"""),
        note("note2", 0, 620, 1700, 220, """### Try this

- **Pump mode:** untick *Cladding pump* and set the pump power to 300 mW (LP01), then the pump mode group to 2 (LP11): the gain moves between the groups.
- **Ring doping:** set the doping inner radius to 0.5: LP01 has little light in the ring, the higher groups more.
- **Noise:** lower the pump power until the noise figure grows; untick *ASE* to see the amplifier without noise.
- **Inspect:** select the amplifier; the node shows the gain, noise figure and DMG, its report lists them per channel and group."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "frames": [
            {"id": "frame1", "label": "Three transmitters at 1550 nm", "x": -20, "y": -40, "w": 860, "h": 600},
            {"id": "frame2", "label": "Mode groups, few-mode fiber, loss, few-mode EDFA", "x": 840, "y": 120, "w": 1400, "h": 260},
            {"id": "frame3", "label": "Receivers for groups 1, 2, 3", "x": 2520, "y": -40, "w": 1440, "h": 600},
        ],
        "notes": notes,
        "example": {
            "label": "Few-mode EDFA in a mode-group link",
            "note": "3 × 53 GBd PAM-4 in mode groups 1–3, 15 dB loss, cladding-pumped few-mode EDFA; differential modal gain",
            "describes": "Mode-group multiplexing with a few-mode erbium-doped fiber amplifier as preamplifier: per-group gain "
                         "from the overlap of signal and pump modes with the doped core, ASE beat noise at the receivers.",
            "from_standard": ["symbol rate 53.125 GBd PAM-4 (as 100G-per-lane Ethernet); not an IEEE PMD"],
            "lightstone_defaults": ["illustrative graded-index few-mode fiber and mode-group (de)multiplexers as in mgdm-3x100g-fmf",
                                    "15 dB extra loss", "EDFA: 10 m, 3e24 m^-3 Er, whole-core doping, 2 W cladding pump, "
                                    "125 GHz output filter, 1 dB insertion loss, illustrative cross sections"],
            "validated": "The amplifier model is validated against closed forms (unpumped and fully inverted gain, quantum-limit "
                         "noise figure, the saturated two-level solution, overlap integrals, beat noise; V26); the cross sections "
                         "and the link are illustrations, not compared with a measured amplifier.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: SER {', '.join(f'{x:.2e}' for x in ser)} (no amp {', '.join(f'{x:.1e}' for x in ser_none)}; "
          f"LP01 pump {', '.join(f'{x:.1e}' for x in ser01)}), gains {gtxt} dB, NF {nf:.2f} dB")


mgdm_edfa()


# EDFA from parts: one shared forward pump, a backward pump (docs/model/pump-laser.md,
# erbium-fiber.md; V26).
def edfa_parts():
    name = "edfa-pumps"
    path = OUT / f"{name}.json"
    loss = 12.0

    def build(shared=0.2, bwd=0.1, split_loss=loss, bwd_lambda=980e-9):
        g = lightstone.Graph(settings={"sps": 8, "level": "field"})
        g.add("pump", "pump_laser", power=shared, wavelength=980e-9).add("split", "splitter").wire("pump", "split")
        g.add("pump_b", "pump_laser", power=bwd, wavelength=bwd_lambda)
        for i, seed in enumerate((2731, 1234)):
            g.add(f"src{i}", "prbs13q", seed=seed).add(f"drv{i}", "driver")
            g.add(f"eml{i}", "eml", p_avg_dbm=0.0, eml={"wavelength": 1550e-9})
            g.add(f"fib{i}", "smf", length=2000.0, attenuation_db_per_km=0.25)
            g.add(f"loss{i}", "attenuator", loss_db=split_loss)
            g.add(f"edf{i}", "erbium_fiber", backward_pump=(i == 1))
            g.add(f"bpf{i}", "bandpass_filter", center=1550e-9, width=1.6e-9)
            g.add(f"pin{i}", "pin", responsivity=0.9, responsivity_wavelength=1550e-9)
            g.add(f"tia{i}", "tia").add(f"rxf{i}", "bessel_thomson").add(f"ffe{i}", "ffe", n_taps=5)
            g.add(f"ana{i}", "pam4_analyzer")
            g.chain(f"src{i}", f"drv{i}", f"eml{i}", f"fib{i}", f"loss{i}", f"edf{i}", f"bpf{i}",
                    f"pin{i}", f"tia{i}", f"rxf{i}", f"ffe{i}", f"ana{i}")
            g.wire(f"split.out{i}", f"edf{i}.pump_fwd")
            g.wire(f"src{i}", f"ffe{i}.ref").wire(f"src{i}", f"ana{i}.ref")
        g.wire("pump_b", "edf1.pump_bwd")
        return g

    def run(**kw):
        r = lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run()
        return r, [r.report(f"ana{i}")["ser"] for i in range(2)]

    cfg = build().config
    r, ser = run()
    a = [r.report(f"edf{i}") for i in range(2)]
    g = [x["channels"][0]["gain_db"] for x in a]
    nf = [x["channels"][0]["nf_db"] for x in a]
    _, ser_off = run(shared=0.0, bwd=0.0)
    r_nb, ser_nb = run(bwd=0.0)
    g_nb = r_nb.report("edf1")["channels"][0]["gain_db"]
    r_14, _ = run(bwd_lambda=1480e-9)
    g_14 = r_14.report("edf1")["channels"][0]["gain_db"]
    pos = {"pump": [1120, -330], "split": [1400, -330], "pump_b": [1960, 250]}
    for i, y in ((0, 0), (1, 380)):
        for j, k in enumerate(("src", "drv", "eml", "fib", "loss", "edf", "bpf", "pin", "tia", "rxf", "ffe", "ana")):
            pos[f"{k}{i}"] = [280 * j, y]
    notes = [
        note("note1", 0, -720, 2300, 330, f"""# An EDFA from its parts: shared and backward pumping

Two 53 GBd PAM-4 lanes at 1550 nm, each 2 km of fiber and {loss:.0f} dB of loss (a passive 1:16 split), each with its own **erbium-doped fiber** (10 m) as a preamplifier. The pumps are separate components:

- One **980 nm pump laser** (200 mW) is **split 1:2** and feeds both doped fibers through their **forward pump port** (`pump_fwd`): pump and signal enter together.
- Lane 1 also gets a second **980 nm pump** (100 mW) on its **backward pump port** (`pump_bwd`): it enters at the doped fiber's far end and travels against the signal.

Lane 0: gain {g[0]:.1f} dB, NF {nf[0]:.1f} dB. Lane 1 (forward + backward): gain {g[1]:.1f} dB, NF {nf[1]:.1f} dB. SER {", ".join(sci(x) for x in ser)}; without pumps {", ".join(sci(x) for x in ser_off)}. A bandpass filter after each amplifier removes the leftover pump light (the photodiode warns without it)."""),
        note("note2", 0, 800, 1700, 230, f"""### Try this

- **Backward pump off:** set the backward pump to 0 mW: lane 1 drops to {g_nb:.1f} dB gain, the same as lane 0.
- **1480 nm backward pump:** set its wavelength to 1480 nm: lane 1 falls to {g_14:.1f} dB. Light at 1480 nm also stimulates emission, so it can excite at most about 75 % of the ions; on top of the 980 nm pump it lowers the inversion.
- **Remove a filter:** delete a bandpass filter and wire the doped fiber straight to the photodiode: most of the detected light is now pump light.
- **Pump power:** lower the shared pump; both lanes lose gain together.
- **Remote pump:** put a long fiber between the backward pump and the doped fiber: the pump arrives with the fiber's loss at its wavelength."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "frames": [
            {"id": "frame1", "label": "Pumps", "x": 1100, "y": -380, "w": 1160, "h": 240},
            {"id": "frame2", "label": "Lane 0: forward pump", "x": -20, "y": -40, "w": 3360, "h": 260},
            {"id": "frame3", "label": "Lane 1: forward and backward pump", "x": -20, "y": 340, "w": 3360, "h": 260},
        ],
        "notes": notes,
        "example": {
            "label": "EDFA from parts: shared and backward pumps",
            "note": "pump lasers, erbium-doped fibers with forward and backward pump ports, a shared 980 nm pump",
            "describes": "Two amplified 53.125 GBd PAM-4 lanes at 1550 nm: erbium-doped fiber preamplifiers built from "
                         "separate pump lasers and doped fibers, one 980 nm pump shared by both, a backward pump on one.",
            "from_standard": ["symbol rate 53.125 GBd PAM-4 (as 100G-per-lane Ethernet); not an IEEE PMD"],
            "lightstone_defaults": ["12 dB passive loss per lane", "doped fiber: 10 m, 3e24 m^-3 Er, illustrative cross sections",
                                    "pumps 200 mW at 980 nm (split 1:2) and 100 mW at 980 nm backward", "1.6 nm bandpass after each amplifier"],
            "validated": "The amplifier model and the pump parts are validated against closed forms and against the all-in-one "
                         "EDFA (V26 E1-E9); the link is an illustration.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: SER {', '.join(f'{x:.2e}' for x in ser)} (no pumps {', '.join(f'{x:.1e}' for x in ser_off)}), "
          f"gain {g[0]:.2f} / {g[1]:.2f} dB, NF {nf[0]:.2f} / {nf[1]:.2f} dB, lane 1 without bwd {g_nb:.2f} dB, 1480 bwd {g_14:.2f} dB")


edfa_parts()


# PMD made visible: the same transmitter over 10 km without and with strong PMD
# (docs/model/smf.md, "PMD"; V27).
def pmd_link():
    name = "pmd-10km"
    path = OUT / f"{name}.json"
    coef, length = 5.0, 10000.0
    disp = {"zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0}

    def build(seed, coef=coef):
        g = lightstone.Graph(settings={"sps": 8, "level": "field"})
        g.add("src", "prbs13q").add("drv", "driver")
        g.add("eml", "eml", stokes=[1.0, 0.0, 1.0, 0.0], eml={"wavelength": 1310e-9})
        g.add("split", "splitter").chain("src", "drv", "eml", "split")
        for i, lab in enumerate(("a", "b")):
            fib = {"length": length, "dispersion": disp}
            if lab == "b":
                fib["pmd"] = {"ps_per_sqrt_km": coef, "sections": 100, "seed": seed}
            g.add(f"fib_{lab}", "smf", **fib).wire(f"split.out{i}", f"fib_{lab}")
            g.add(f"poi_{lab}", "poincare_analyzer").wire(f"fib_{lab}", f"poi_{lab}")
            g.add(f"pin_{lab}", "pin", responsivity=0.8, responsivity_wavelength=1310e-9)
            g.add(f"tia_{lab}", "tia").add(f"rxf_{lab}", "bessel_thomson").add(f"ffe_{lab}", "ffe", n_taps=5)
            g.add(f"ana_{lab}", "pam4_analyzer")
            g.chain(f"fib_{lab}", f"pin_{lab}", f"tia_{lab}", f"rxf_{lab}", f"ffe_{lab}", f"ana_{lab}")
            g.wire("src", f"ffe_{lab}.ref").wire("src", f"ana_{lab}.ref")
            g.add(f"eye_{lab}", "eye_diagram", width=300, height=200).wire(f"rxf_{lab}", f"eye_{lab}").wire("src", f"eye_{lab}.ref")
        return g

    def run(seed, **kw):
        return lightstone.Graph(json.loads(json.dumps(build(seed, **kw).config))).run()

    # One fiber realization with a large DGD and the launch split close to 50/50 that the
    # 5-tap equalizer still recovers (BER below the KP4 limit by a margin).
    best = None
    for seed in range(1, 41):
        rr = run(seed)
        c = rr.report("poi_b")["contributions"][0]
        gam = 0.5 * (1 + sum(a * b for a, b in zip(c["stokes"], c["psp"])))
        score = c["dgd"] * gam * (1 - gam)
        if rr.report("ana_b")["ber"] < 1e-6 and (best is None or score > best[0]):
            best = (score, seed, c["dgd"], gam)
    _, seed, dgd, gam = best
    cfg = build(seed).config
    r = run(seed)
    ser = [r.report(f"ana_{x}")["ser"] for x in "ab"]
    ui = 1 / 53.125e9
    eq_text = "The 5-tap equalizer after the eye removes much of it (the two copies are linear ISI):"
    pos = {"src": [0, 190], "drv": [280, 190], "eml": [560, 190], "split": [840, 190]}
    for lab, y in (("a", 0), ("b", 380)):
        for j, k in enumerate(("fib", "pin", "tia", "rxf", "ffe", "ana")):
            pos[f"{k}_{lab}"] = [1120 + 280 * j, y]
        pos[f"poi_{lab}"] = [1120, y + 170]
        pos[f"eye_{lab}"] = [1960, y + 170]
    sizes = {"poi_a": [300, 300], "poi_b": [300, 300]}
    notes = [
        note("note1", 0, -420, 2600, 360, f"""# Polarization-mode dispersion, made visible

One EML at 1310 nm, split into two 10 km fibers with zero chromatic dispersion at 1310 nm, so that only polarization matters. Fiber **a** has no PMD. Fiber **b** is old fiber with **{coef:.0f} ps/√km** of PMD: a chain of randomly oriented birefringent sections, mean differential group delay {coef * (length / 1000) ** 0.5:.1f} ps over the span. This particular fiber (seed {seed}) has a DGD of **{dgd * 1e12:.1f} ps = {dgd / ui:.2f} symbols**.

**On the Poincaré sphere of fiber b** the coloured arc is the output polarization across the signal's spectrum (blue to red: −26 … +26 GHz around the carrier). Without PMD all frequencies leave in the same state, a point (fiber a). With PMD the state turns with frequency around the **principal states of polarization**, the green dashed axis. The launch here splits {100 * gam:.0f} % / {100 * (1 - gam):.0f} % between the two principal states, so the receiver sees two copies of the signal {dgd * 1e12:.1f} ps apart.

**The eyes** (before the equalizer) show it: fiber a's eye is open, fiber b's is smeared by the second copy. {eq_text} SER {sci(ser[0])} (a) and {sci(ser[1])} (b). [What is validated]({DOCS}/examples.md)"""),
        note("note2", 0, 980, 1800, 230, """### Try this

- **Launch on a principal state:** set the EML's polarization to the PSP shown in fiber b's analyzer (or rotate it with a polarization controller): the arc shrinks to a point and the eye opens.
- **Another fiber:** change the PMD seed of fiber b: each seed is another fiber with another DGD (Maxwell distributed around the mean). Seed 35, for example, has 23.7 ps (1.26 symbols): too much for the equalizer.
- **Less PMD:** 0.1 ps/√km (modern fiber): DGD below 1 ps, nothing to see at 53 GBd.
- **Fullscreen:** open fiber b's analyzer with ↗ Scope for the large sphere and the explanation."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "sizes": sizes,
        "frames": [
            {"id": "frame1", "label": "Fiber a: no PMD", "x": 1100, "y": -40, "w": 1720, "h": 400},
            {"id": "frame2", "label": "Fiber b: 5 ps/√km PMD", "x": 1100, "y": 340, "w": 1720, "h": 400},
        ],
        "notes": notes,
        "example": {
            "label": "PMD made visible (10 km, old fiber)",
            "note": "one EML, two 10 km fibers without and with strong PMD; Poincaré arc, principal states, eyes",
            "describes": "Polarization-mode dispersion at 53.125 GBd PAM-4: the frequency-dependent output polarization on the "
                         "Poincaré sphere, the principal states and the DGD, and the eye with and without PMD.",
            "from_standard": ["symbol rate 53.125 GBd PAM-4 (as 100G-per-lane Ethernet); not an IEEE PMD"],
            "lightstone_defaults": [f"PMD {coef:.0f} ps/√km (old installed fiber; modern fiber 0.02-0.1), 100 sections, seed {seed}",
                                    "zero chromatic dispersion at 1310 nm", "launch at +45° (s2 = 1)", "EML and receiver defaults"],
            "validated": "The PMD model is validated (V27: one section exact, Maxwell statistics, field model vs first order); "
                         "the fiber realization and the link are illustrations.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: seed {seed}, DGD {dgd * 1e12:.2f} ps ({dgd / ui:.2f} UI), split {gam:.2f}, SER {ser[0]:.1e} / {ser[1]:.1e}")


pmd_link()


# Coherent QPSK / 16-QAM, single polarization (docs/model/coherent-receiver.md; V28).
def coherent_link():
    name = "coherent-32gbd"
    path = OUT / f"{name}.json"
    length = 80e3
    disp = {"zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0}

    def build(fmt="qpsk", extra=0.0, rx=None):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("src", "qam_source", format=fmt).add("tx", "coherent_transmitter")
        g.add("fib", "smf", length=length, attenuation_db_per_km=0.2, dispersion=disp)
        g.add("att", "attenuator", loss_db=extra).add("amp", "edfa", insertion_loss_db=1.0)
        g.add("rx", "coherent_receiver", **(rx or {}))
        g.add("osa", "optical_spectrum_analyzer", start=1546e-9, stop=1554e-9, points=801, rbw=0.02e-9)
        g.chain("src", "tx", "fib", "att", "amp", "rx").wire("src", "rx.ref").wire("amp", "osa")
        return g

    def run(**kw):
        r = lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run()
        return r.report("rx")

    cfg = build().config
    q = run()
    q16 = run(fmt="16qam")
    q16l = run(fmt="16qam", extra=20.0)
    ql = run(extra=20.0)
    qcd = run(rx={"cd_compensation_ps_nm": 0.0})
    dl = q["cd_compensated_ps_nm"]
    pos = {"src": [0, 0], "tx": [280, 0], "fib": [560, 0], "att": [840, 0], "amp": [1120, 0], "rx": [1400, 0], "osa": [1400, 330]}
    sizes = {"rx": [320, 380]}
    notes = [
        note("note1", 0, -420, 1900, 360, f"""# Coherent transmission: 32 GBd QPSK over 80 km

A **coherent transmitter** (a narrow-linewidth laser and an IQ modulator, 100 kHz linewidth) sends **QPSK**: 2 bits per symbol in the phase of the light, 64 Gb/s on one polarization. After **80 km** of standard single-mode fiber (0.2 dB/km, {dl:.0f} ps/nm of dispersion at 1550 nm) an **EDFA** preamplifies and a **coherent receiver** mixes the light with a local oscillator laser (LO). The receiver's digital signal processing then does the rest:

- **compensates the chromatic dispersion** of the whole span digitally, with no dispersion-compensating fiber;
- **finds the frequency offset** between the two lasers and **tracks the carrier phase** (Viterbi–Viterbi);
- **equalizes** and decides the symbols.

The **constellation** on the receiver shows the four QPSK points: SNR {q['snr_db']:.1f} dB, EVM {q['evm_percent']:.1f} %, OSNR {q['osnr_db']:.1f} dB, BER {sci(q['ber'])}. The OSA shows the 32 GBd signal on the ASE of the amplifier. [What is validated]({DOCS}/examples.md)"""),
        note("note2", 0, 760, 1700, 260, f"""### Try this

- **16-QAM:** set the QAM source to 16-QAM (4 bits per symbol, 128 Gb/s): SNR {q16['snr_db']:.1f} dB, BER {sci(q16['ber'])}. With 20 dB more loss (the attenuator, OSNR {q16l['osnr_db']:.1f} dB) 16-QAM has BER {sci(q16l['ber'])}, QPSK still {sci(ql['ber'])}: 16-QAM needs about 7 dB more OSNR.
- **No CD compensation:** set *CD compensation* on the receiver to off: BER {sci(qcd['ber'])}, each symbol is smeared over about {abs(dl) * (1550e-9 ** 2 / 2.998e8 * 1.1 * 32e9 * 1e9) * 1e-12 * 32e9:.0f} symbols (|D·L| times the signal's spectral width of (1 + β)·32 GHz).
- **Laser linewidth:** raise the transmitter's and the LO's linewidth to 5 MHz and watch the constellation rotate apart; try the phase-recovery window.
- **Frequency offset:** give the LO a 2 GHz offset: the DSP finds and removes it."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "sizes": sizes,
        "frames": [{"id": "frame1", "label": "Coherent link, one polarization", "x": -20, "y": -40, "w": 1780, "h": 760}],
        "notes": notes,
        "example": {
            "label": "Coherent 32 GBd QPSK / 16-QAM, 80 km",
            "note": "IQ transmitter, 80 km SMF, EDFA, coherent receiver with DSP (CD compensation, phase recovery); constellation",
            "describes": "Single-polarization coherent transmission at 32 GBd: QPSK (or 16-QAM) from an IQ modulator, 80 km of "
                         "standard single-mode fiber, an EDFA preamplifier and an intradyne coherent receiver with digital CD "
                         "compensation, frequency and carrier phase recovery and a constellation display.",
            "from_standard": ["32 GBd, as 100G coherent (OIF 100G DP-QPSK, here one polarization)", "G.652 fiber dispersion"],
            "lightstone_defaults": ["transmitter 0 dBm, 100 kHz linewidth, 25 GHz modulator bandwidth, RRC roll-off 0.1, drive swing Vpp/(2 Vpi) = 0.3",
                                    "fiber 0.2 dB/km", "EDFA defaults (10 m, 100 mW at 980 nm)",
                                    "receiver: LO 13 dBm, 100 kHz, 0.9 A/W, matched filter, 7-tap equalizer"],
            "validated": "The coherent model is validated against closed forms (noise-free recovery, SNR from the noise PSD, BER "
                         "vs SNR for QPSK and 16-QAM, the OSNR relation; V28); the link is an illustration.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: QPSK SNR {q['snr_db']:.2f} dB BER {q['ber']:.1e} OSNR {q['osnr_db']:.1f}; 16-QAM {q16['snr_db']:.2f} dB "
          f"BER {q16['ber']:.1e}, +20 dB {q16l['ber']:.1e} (QPSK {ql['ber']:.1e}); no CD comp {qcd['ber']:.2f}")


coherent_link()


# The same coherent link from its parts: laser + IQ DAC + IQ modulator, laser (LO) + coherent
# front end + coherent DSP (docs/model/laser.md, iq-dac.md, iq-modulator.md, coherent-frontend.md,
# coherent-dsp.md; V28 C4).
def coherent_parts_link():
    name = "coherent-parts-32gbd"
    path = OUT / f"{name}.json"
    length = 80e3
    disp = {"zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0}

    def build(fmt="qpsk", extra=0.0, lo=None, dac=None):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("src", "qam_source", format=fmt).add("dac", "iq_dac", **(dac or {}))
        g.add("las", "laser", power_dbm=16.0).add("mod", "iq_modulator")
        g.add("fib", "smf", length=length, attenuation_db_per_km=0.2, dispersion=disp)
        g.add("att", "attenuator", loss_db=extra).add("amp", "edfa", insertion_loss_db=1.0)
        g.add("lo", "laser", **{"power_dbm": 13.0, "seed": 21, **(lo or {})})
        g.add("fe", "coherent_frontend").add("dsp", "coherent_dsp")
        g.add("esa", "electrical_spectrum_analyzer")
        g.add("osa", "optical_spectrum_analyzer", start=1546e-9, stop=1554e-9, points=801, rbw=0.02e-9)
        g.wire("src", "dac").wire("las", "mod").wire("dac.i", "mod.i").wire("dac.q", "mod.q")
        g.chain("mod", "fib", "att", "amp").wire("amp", "fe.sig").wire("lo", "fe.lo")
        g.wire("fe.i", "dsp.i").wire("fe.q", "dsp.q").wire("src", "dsp.ref")
        g.wire("dac.i", "esa").wire("amp", "osa")
        return g

    def run(**kw):
        r = lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run()
        return r.report("dsp"), r.report("fe"), r

    cfg = build().config
    q, fe, r = run()
    p_mod = 10 * math.log10(r.report("mod")["levels"][0] / 1e-3)
    q16, _, _ = run(fmt="16qam")
    qoff, _, _ = run(lo={"frequency_offset": 2e9})
    qsw, _, _ = run(fmt="16qam", dac={"v_pp": 4.8})
    pos = {"src": [0, 0], "dac": [280, 0], "las": [280, 300], "mod": [560, 0], "fib": [840, 0], "att": [1120, 0],
           "amp": [1400, 0], "fe": [1680, 0], "lo": [1680, 300], "dsp": [1960, 0], "esa": [560, 300], "osa": [1400, 300]}
    sizes = {"dsp": [320, 380]}
    pm = f", {p_mod:.1f} dBm into the fiber"
    notes = [
        note("note1", 0, -460, 2280, 400, f"""# Coherent transmission from its parts: 32 GBd QPSK over 80 km

The same link as *Coherent 32 GBd*, built from the parts a real transponder is made of:

- **Transmitter:** a narrow-linewidth **laser** (16 dBm, 100 kHz) feeds a nested Mach–Zehnder **IQ modulator** (V<sub>π</sub> 3 V, 5 dB insertion loss){pm}. An **IQ DAC** turns the QAM symbols into the two drive voltages, with root-raised-cosine pulses (roll-off 0.1) and 25 GHz bandwidth. The electrical spectrum analyzer shows the I drive: flat up to 14.4 GHz and nothing above 17.6 GHz, (1 ∓ β)·R<sub>s</sub>/2 of the RRC pulses.
- **Receiver:** a second **laser** is the local oscillator (LO, 13 dBm). The **coherent front end** (90° hybrid, balanced photodiodes, TIAs) mixes signal and LO and outputs the in-phase and quadrature photocurrents. Received {fe['received_power_dbm']:.1f} dBm, OSNR {fe['osnr_db']:.1f} dB.
- **DSP:** compensates {q['cd_compensated_ps_nm']:.0f} ps/nm of dispersion, removes the frequency offset, recovers the carrier phase, equalizes and decides: SNR {q['snr_db']:.1f} dB, EVM {q['evm_percent']:.1f} %, BER {sci(q['ber'])}.

The parts give the same result as the combined transmitter and receiver (V28 C4). [Model docs]({DOCS}/model/coherent-dsp.md)"""),
        note("note2", 0, 620, 1700, 260, f"""### Try this

- **16-QAM:** set the QAM source to 16-QAM: SNR {q16['snr_db']:.1f} dB, BER {sci(q16['ber'])}.
- **Drive harder:** with 16-QAM, raise the DAC's V<sub>pp</sub> from 1.8 V to 4.8 V (peaks at 0.8 V<sub>π</sub>): more power, but the sine of the modulator compresses the outer points; SNR {qsw['snr_db']:.1f} dB.
- **Detune the LO:** give the LO laser a +2 GHz frequency offset: the signal then sits 2 GHz below the LO, the DSP estimates {qoff['frequency_offset_estimate'] / 1e9:.2f} GHz and removes it (SNR {qoff['snr_db']:.1f} dB).
- **LO polarization:** turn the LO's polarization (its Stokes vector) to vertical: the front end then sees no signal, as a real single-polarization receiver."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "sizes": sizes,
        "frames": [
            {"id": "frame1", "label": "Transmitter", "x": -20, "y": -40, "w": 820, "h": 620},
            {"id": "frame2", "label": "Receiver", "x": 1640, "y": -40, "w": 680, "h": 620},
        ],
        "notes": notes,
        "example": {
            "label": "Coherent 32 GBd from parts (laser, IQ DAC, IQ modulator, front end, DSP)",
            "note": "Coherent link built from its parts: lasers, IQ DAC and modulator, 90° hybrid front end, DSP",
            "describes": "The coherent 32 GBd link built from separate parts: a narrow-linewidth laser, an IQ DAC and a nested "
                         "Mach–Zehnder IQ modulator; 80 km of SMF and an EDFA; a second laser as local oscillator, a coherent "
                         "front end (90° hybrid, balanced photodiodes) and the coherent DSP.",
            "from_standard": ["32 GBd, as 100G coherent (OIF 100G DP-QPSK, here one polarization)", "G.652 fiber dispersion"],
            "lightstone_defaults": ["laser 16 dBm, 100 kHz; LO 13 dBm, 100 kHz", "IQ DAC 1.8 Vpp, 25 GHz, RRC 0.1",
                                    "IQ modulator Vpi 3 V, 5 dB insertion loss", "fiber 0.2 dB/km", "EDFA defaults",
                                    "front end 0.9 A/W, 15 pA/rtHz; DSP: matched filter, 7-tap equalizer"],
            "validated": "The parts reproduce the combined transmitter and receiver (V28 C4), which are validated against closed "
                         "forms (V28 C1–C3); the link is an illustration.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: QPSK SNR {q['snr_db']:.2f} dB BER {q['ber']:.1e} OSNR {fe['osnr_db']:.1f} rx {fe['received_power_dbm']:.1f} dBm"
          f"{pm}; 16-QAM {q16['snr_db']:.2f} dB BER {q16['ber']:.1e}; Vpp 4.8 V {qsw['snr_db']:.2f} dB; "
          f"offset est {qoff['frequency_offset_estimate'] / 1e9:.3f} GHz SNR {qoff['snr_db']:.2f}")


def coherent_bias_link():
    """The coherent parts link with isolators and a bias controller: locked vs. open loop."""
    name = "coherent-bias-32gbd"
    path = OUT / f"{name}.json"
    disp = {"zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0}

    def build(fmt="qpsk", bc=None):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("src", "qam_source", format=fmt).add("dac", "iq_dac")
        g.add("las", "laser", power_dbm=16.0).add("iso1", "optical_isolator")
        g.add("mod", "iq_modulator", bias_ports=True).add("bc", "bias_controller", **(bc or {}))
        g.add("fib", "smf", length=80e3, attenuation_db_per_km=0.2, dispersion=disp)
        g.add("att", "attenuator", loss_db=0.0).add("amp", "edfa", insertion_loss_db=1.0)
        g.add("lo", "laser", power_dbm=13.0, seed=21).add("iso2", "optical_isolator")
        g.add("fe", "coherent_frontend").add("dsp", "coherent_dsp")
        g.add("osa", "optical_spectrum_analyzer", start=1546e-9, stop=1554e-9, points=801, rbw=0.02e-9)
        g.wire("src", "dac").wire("las", "iso1").wire("iso1", "mod").wire("dac.i", "mod.i").wire("dac.q", "mod.q")
        g.wire("bc.bias_i", "mod.bias_i").wire("bc.bias_q", "mod.bias_q").wire("bc.bias_quad", "mod.bias_quad")
        g.chain("mod", "fib", "att", "amp").wire("amp", "fe.sig").wire("lo", "iso2").wire("iso2", "fe.lo")
        g.wire("fe.i", "dsp.i").wire("fe.q", "dsp.q").wire("src", "dsp.ref").wire("mod", "osa")
        return g

    def run(**kw):
        r = lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run()
        return r.report("dsp"), r

    cfg = build().config
    locked, _ = run()
    openloop, _ = run(bc={"locked": False})
    open16, _ = run(fmt="16qam", bc={"locked": False})
    locked16, _ = run(fmt="16qam")
    pos = {"src": [0, 0], "dac": [280, 0], "las": [0, 300], "iso1": [280, 300], "bc": [560, 600], "mod": [560, 0],
           "osa": [840, 300], "fib": [840, 0], "att": [1120, 0], "amp": [1400, 0], "fe": [1680, 0], "lo": [1400, 300],
           "iso2": [1680, 300], "dsp": [1960, 0]}
    notes = [
        note("note1", 0, -460, 2280, 360, f"""# Coherent link with isolators and a bias controller

The coherent link from its parts, with the two pieces a real transmitter needs and the first link left out:

- **Optical isolators** after the transmitter laser and after the local oscillator (0.5 dB loss, 30 dB isolation). The simulation has no reflections, so they only cost 0.5 dB here. In a real lab they protect the lasers from light reflected by connectors and modulator facets, which can destabilize or destroy a laser. The 3D bench warns when a laser has no isolator at its output.
- **Bias controller** for the IQ modulator. The modulator has three bias points (I, Q and the quadrature phase between them) that drift with temperature and charge. The controller holds them at their nulls; *locked*, it leaves a residual of 10 mV each. The *bias ports* of the modulator take the controller's output: the net deviation of each bias point from its optimum.

Locked, the link gives SNR {locked['snr_db']:.1f} dB, BER {sci(locked['ber'])}. [Model docs]({DOCS}/model/bias-controller.md)"""),
        note("note2", 0, 760, 1700, 300, f"""### Try this

- **Open loop:** turn *Locked* off in the bias controller. The three bias points have drifted by 0.3 V, −0.24 V and 0.45 V (10 %, 8 % and 15 % of V<sub>π</sub>): the OSA shows the carrier leaking through the modulator, and the constellation is sheared and shifted: SNR {openloop['snr_db']:.1f} dB, BER {sci(openloop['ber'])} (QPSK).
- **16-QAM:** the same drift costs more: SNR {open16['snr_db']:.1f} dB open loop against {locked16['snr_db']:.1f} dB locked.
- **No controller node:** set the modulator's *bias ports* off and give it static bias errors (× V<sub>π</sub>) instead: the same model in one node.
- **Remove an isolator:** delete *iso1* and wire the laser to the modulator: the result is 0.5 dB better and the 3D bench warns that the laser is unprotected. Nothing in the simulation shows the danger; a real laser would."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "sizes": {"dsp": [320, 380]},
        "frames": [
            {"id": "frame1", "label": "Transmitter", "x": -20, "y": -40, "w": 1100, "h": 920},
            {"id": "frame2", "label": "Receiver", "x": 1380, "y": -40, "w": 900, "h": 620},
        ],
        "notes": notes,
        "example": {
            "label": "Coherent 32 GBd with isolators and a bias controller",
            "note": "Coherent link with optical isolators and a bias controller for the IQ modulator (locked or open loop)",
            "describes": "The coherent 32 GBd link from its parts, with an optical isolator after each laser and a bias "
                         "controller that holds the three bias points of the IQ modulator at their nulls, or leaves them drifted (open loop).",
            "from_standard": ["32 GBd, as 100G coherent (OIF 100G DP-QPSK, here one polarization)", "G.652 fiber dispersion"],
            "lightstone_defaults": ["laser 16 dBm, 100 kHz; LO 13 dBm, 100 kHz", "isolators 0.5 dB, 30 dB isolation",
                                    "bias controller: locked, 10 mV residual; open loop: drift 0.3 / -0.24 / 0.45 V",
                                    "IQ modulator Vpi 3 V, 5 dB insertion loss", "fiber 0.2 dB/km", "EDFA defaults"],
            "validated": "Bias errors and the controller are checked against the closed form of the carrier leakage (V29); "
                         "the link is an illustration.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: locked SNR {locked['snr_db']:.2f} dB BER {locked['ber']:.1e}; open loop {openloop['snr_db']:.2f} dB "
          f"BER {openloop['ber']:.1e}; 16-QAM locked {locked16['snr_db']:.2f} open {open16['snr_db']:.2f}")


coherent_parts_link()
coherent_bias_link()

# SWDM4 (hand-made layout, examples/graphs/links/swdm4-wdm-link.json): only its notes are generated.
path = OUT / "swdm4-wdm-link.json"
cfg = json.loads(path.read_text())
cfg["layout"]["notes"] = notes_swdm4(lightstone.Graph(cfg).run())
path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
print("swdm4-wdm-link: notes")


# Fiber launch with cameras: a free-space laser beam focused into single-mode fiber by a lens on
# a 3-axis stage, and a second launch into OM4 multimode fiber; cameras image both end faces
# (docs/model/fiber-launch.md, camera.md; V29, V30). The single-mode stage starts slightly
# misaligned, as on a real bench; the multimode launch is offset, which fills the core with
# higher-order modes and their speckle.
def fiber_launch_link():
    import math
    name = "fiber-launch-1550"
    path = OUT / f"{name}.json"
    start = {"x": 1.5e-6, "y": 0.0, "z": 40e-6}
    mm_launch = {"x": 10e-6}

    def build(fl, mm=None):
        g = lightstone.Graph(settings={"baud": 10e9, "sps": 8, "level": "power"})
        g.add("las", "laser", power_dbm=10.0, linewidth=100e3)
        g.add("fl", "fiber_launch", **fl)
        g.add("fib", "smf", length=2.0)
        g.add("pm", "power_meter")
        g.add("cam", "camera", sensor="ingaas", magnification=20.0, nd_db=60.0)
        g.chain("las", "fl", "fib", "pm").wire("fib", "cam")
        g.add("las_mm", "laser", power_dbm=10.0, linewidth=100e3, seed=8)
        g.add("fl_mm", "fiber_launch", **(mm if mm is not None else mm_launch))
        g.add("fib_mm", "mmf", type="om4", length=2.0)
        g.add("pm_mm", "power_meter")
        g.add("cam_mm", "camera", sensor="ingaas", magnification=8.0, nd_db=60.0, frames=16, strain=2e-4)
        g.chain("las_mm", "fl_mm", "fib_mm", "pm_mm").wire("fib_mm", "cam_mm")
        return g

    def run(fl, mm=None):
        return lightstone.Graph(json.loads(json.dumps(build(fl, mm).config))).run()

    dbm = lambda r, pm="pm": 10 * math.log10(r.report(pm)["average_power"] / 1e-3)  # noqa: E731
    r = run(start)
    p_start = dbm(r)
    rb = run({})
    p_best = dbm(rb)
    w0 = rb.report("fl")["sources"][0]["waist"]
    zr = rb.report("fl")["sources"][0]["rayleigh_range"]
    gf_best = rb.report("fib")["guided_fraction"]
    t_lens = rb.report("fl")["transmission"]
    p_x2 = dbm(run({"x": 2e-6}))
    p_z100 = dbm(run({"z": 100e-6}))
    p_f6 = dbm(run({"focal_length": 6e-3}))
    c_sm = rb.report("cam")
    c_mm = r.report("cam_mm")
    c_mm0 = run(start, {}).report("cam_mm")
    p_mm = dbm(r, "pm_mm")
    cfg = build(start).config
    pos = {"las": [0, 0], "fl": [300, 0], "fib": [600, 0], "pm": [900, -60], "cam": [900, 60],
           "las_mm": [0, 330], "fl_mm": [300, 330], "fib_mm": [600, 330], "pm_mm": [900, 270], "cam_mm": [900, 390]}
    sizes = {"cam": [250, 230], "cam_mm": [250, 230]}
    um = lambda v: f"{v * 1e6:.1f}"  # noqa: E731
    notes = [
        note("note1", 0, -460, 1300, 380, f"""# Fiber launch with cameras: free-space laser into single-mode and multimode fiber

**Top: single-mode.** A laser beam (10 dBm at 1550 nm, collimated, 2 mm) is focused by an **11 mm lens** onto a **G.652 fiber** in a **3-axis stage** (X, Y across the beam, Z along it), like a Thorlabs NanoMax fiber launch. The spot is **{2 * w0 * 1e6:.1f} µm**, close to the fiber's mode field: perfectly aligned, **{100 * gf_best:.0f} %** of the beam couples. The stage starts **misaligned** (X = 1.5 µm, Z = 40 µm): the power meter reads **{p_start:.2f} dBm**, aligned **{p_best:.2f} dBm** ({10 * math.log10(t_lens):.2f} dB lens loss). **Align it:** select `fl`, turn X and Z to 0, and follow the **alignment map**. The InGaAs camera `cam` shows the single-mode spot, D4σ {um(c_sm["d4sigma"][0])} µm.

**Bottom: multimode.** The same launch into **2 m of OM4** with the stage **10 µm off-centre**: the light fills the 50 µm core with higher-order modes, and the narrow laser makes them interfere: the camera `cam_mm` shows **speckle** (contrast {c_mm["speckle_contrast"]:.2f}), D4σ {um(c_mm["d4sigma"][0])} µm. Centred, only the low-order modes light up (D4σ {um(c_mm0["d4sigma"][0])} µm). The camera plays a **speckle movie**: the fiber is stretched by 200 µε and back (like touching it), which shifts the modes' phases and moves the pattern (correlation {c_mm["frame_correlation"]:.2f} between the first and the middle frame). [Fiber launch]({DOCS}/model/fiber-launch.md) · [Camera]({DOCS}/model/camera.md)"""),
        note("note2", 0, 690, 1300, 250, f"""### Try this

- **Tolerances:** single-mode fiber is unforgiving: 2 µm of lateral offset cost {p_best - p_x2:.1f} dB, 100 µm of focus error {p_best - p_z100:.1f} dB (Rayleigh range {zr * 1e6:.0f} µm). Multimode fiber guides an offset spot too ({p_mm:.2f} dBm here), but excites more modes.
- **Wrong lens:** a 6 mm lens makes a spot about half the mode size: {p_best - p_f6:.1f} dB less, even aligned.
- **Speckle:** move `fl_mm`'s stage X and watch the pattern change; set the movie's strain to 0 and the pattern stands still, or sweep the laser instead (a few hundred GHz moves it over 2 m, much less over 1 km); give `las_mm` a broad spectrum (linewidth 400 GHz) and use 1 km of fiber: the speckle averages out, as with a VCSEL. A polarizer on the camera (`cam_mm`) raises the contrast toward 1; a new *fiber realization* draws other mode phases.
- **3D bench:** turn the stages' micrometers and watch the camera monitors."""),
    ]
    cfg["layout"] = {
        "positions": pos,
        "sizes": sizes,
        "notes": notes,
        "frames": [{"id": "frame1", "label": "Single-mode launch", "x": -20, "y": -100, "w": 1210, "h": 300},
                   {"id": "frame2", "label": "Multimode launch", "x": -20, "y": 230, "w": 1210, "h": 400}],
        "example": {
            "label": "Fiber launch with cameras: laser into single-mode and multimode fiber",
            "note": "Lens + 3-axis stage into G.652 (starts misaligned) and into OM4; cameras show the spot and the speckle",
            "describes": "A collimated 1550 nm laser beam focused by an 11 mm lens into single-mode fiber on a 3-axis stage, and "
                         "a second one into OM4 multimode fiber with an offset launch; power meters and InGaAs cameras at the fiber ends.",
            "from_standard": ["G.652 single-mode fiber", "OM4 multimode fiber (minimum spec)"],
            "lightstone_defaults": ["lens f = 11 mm, input beam 2 mm, 0.2 dB lens loss, 5 mm clear aperture",
                                    "lasers 10 dBm at 1550 nm, 100 kHz", "cameras: 128 px, 5 µm pitch, 20× / 8×, 60 dB ND filter (10 mW would saturate), auto exposure", "speckle movie: 16 frames, 200 µε fiber strain"],
            "validated": "The launch coupling is validated against the closed forms for Gaussian beams (V29); the camera's spot "
                         "size, power and speckle statistics (V30). The speckle pattern is one random realization of the fiber.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: start {p_start:.2f} dBm, aligned {p_best:.2f} dBm, spot {2 * w0 * 1e6:.2f} µm, z_R {zr * 1e6:.0f} µm, "
          f"x 2 µm −{p_best - p_x2:.2f} dB, z 100 µm −{p_best - p_z100:.2f} dB, f 6 mm −{p_best - p_f6:.2f} dB; "
          f"SM cam D4σ {um(c_sm['d4sigma'][0])} µm; MM {p_mm:.2f} dBm, speckle {c_mm['speckle_contrast']:.2f}, "
          f"D4σ {um(c_mm['d4sigma'][0])} µm (centred {um(c_mm0['d4sigma'][0])} µm)")


fiber_launch_link()


# Kerr nonlinearity (V31): one 32 GBd 16-QAM channel over 80 km with the fiber's nonlinearity
# switched on, and the launch power where it starts to cost SNR. docs/model/smf.md.
def nonlinear_link():
    name = "nonlinear-80km"
    path = OUT / f"{name}.json"
    p_launch = 8.0

    def build(p=p_launch, nl=True):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("src", "qam_source", format="16qam").add("tx", "coherent_transmitter", p_avg_dbm=p)
        g.add("fib", "smf", length=80e3, attenuation_db_per_km=0.2, nonlinear=nl)
        g.add("amp", "edfa", insertion_loss_db=1.0)
        g.add("rx", "coherent_receiver")
        g.add("osa", "optical_spectrum_analyzer", start=1549e-9, stop=1551e-9, points=801, rbw=0.01e-9)
        g.chain("src", "tx", "fib", "amp", "rx").wire("src", "rx.ref").wire("amp", "osa")
        return g

    def run(**kw):
        return lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run()

    r = run()
    on, off = r.report("rx"), run(nl=False).report("rx")
    nl = r.report("fib")["nonlinear"]
    phi = nl["sources"][0]["phi_nl_mean"]
    rows = []
    for p in (-4, 0, 4, 8, 12):
        a, b = run(p=p).report("rx")["snr_db"], run(p=p, nl=False).report("rx")["snr_db"]
        rows.append(f"| {p:+d} dBm | {b:.1f} dB | {a:.1f} dB |")
    cfg = build().config
    pos = {"src": [0, 0], "tx": [280, 0], "fib": [560, 0], "amp": [840, 0], "rx": [1120, 0], "osa": [1120, 330]}
    sizes = {"rx": [320, 380]}
    table = "\n".join(rows)
    notes = [
        note("note1", 0, -470, 1500, 410, f"""# Fiber nonlinearity: self-phase modulation over 80 km

At high power the glass's refractive index grows with the light's intensity (the **Kerr effect**), so the signal shifts its own phase where it is strong: **self-phase modulation**. Together with dispersion this distorts the signal. The fiber `fib` has its **Kerr nonlinearity switched on** (inspector → *Kerr nonlinearity*): γ = {nl['gamma_per_w_km']:.2f} /(W·km) from the mode's effective area {nl['effective_area'] * 1e12:.0f} µm².

At **{p_launch:+.0f} dBm** launch power the mean nonlinear phase is **{phi:.2f} rad**: the 16-QAM constellation smears and the SNR drops from **{off['snr_db']:.1f} dB** (linear fiber) to **{on['snr_db']:.1f} dB**. **Switch it off** in `fib` and the constellation is clean again.

| Launch power | SNR, linear | SNR, nonlinear |
|---|---|---|
{table}

Without the nonlinearity more power is always better. With it, the SNR has an **optimum launch power**: the basic trade-off of every long link. [Model]({DOCS}/model/smf.md) · [Validation V31]({DOCS}/validation.md)"""),
        note("note2", 0, 760, 1300, 200, """### Try this

- Sweep the transmitter's power (Sweep panel, `tx` → `p_avg_dbm`, −4 … +14 dBm) with the nonlinearity on and off: the SNR curve bends over.
- Watch the OSA at high power: the spectrum broadens a little.
- QPSK (`src` → format) tolerates more nonlinear phase than 16-QAM."""),
    ]
    cfg["layout"] = {
        "positions": pos, "sizes": sizes, "notes": notes,
        "example": {
            "label": "Fiber nonlinearity: 32 GBd 16-QAM over 80 km, SPM on",
            "note": "Kerr nonlinearity of the fiber switched on: launch power against SNR",
            "describes": "A coherent 32 GBd 16-QAM channel over one 80 km span with the fiber's Kerr nonlinearity (self-phase modulation), EDFA and coherent receiver.",
            "from_standard": ["G.652 single-mode fiber"],
            "lightstone_defaults": ["γ from n₂ = 2.6 × 10⁻²⁰ m²/W and the mode solver's effective area, Manakov factor 8/9", "0.2 dB/km, 1550 nm", f"launch {p_launch:+.0f} dBm"],
            "validated": "The split-step is validated against exact SPM, the fundamental soliton, Gaussian SPM broadening and the P³ growth of the nonlinear interference (V31); not against the GN model or measurements yet.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: {p_launch:+.0f} dBm, SNR {off['snr_db']:.2f} → {on['snr_db']:.2f} dB, φ_NL {phi:.3f} rad")


nonlinear_link()


# Kerr nonlinearity with WDM (V31): three 32 GBd QPSK channels 50 GHz apart into one nonlinear
# 80 km span; the centre channel is filtered and received. Its neighbours add cross-phase
# modulation and four-wave mixing. docs/model/smf.md (eq:ssfm-wdm).
def nonlinear_wdm_link():
    name = "nonlinear-wdm-3ch"
    path = OUT / f"{name}.json"
    c = 299_792_458.0
    nu0 = c / 1550e-9
    p_ch = 6.0

    def build(nl=True, side=p_ch, spacing=50e9):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("cmb", "combiner", inputs=3)
        for i, k in enumerate((-1, 0, 1)):
            g.add(f"s{i}", "qam_source", format="qpsk", seed=11 + i)
            g.add(f"tx{i}", "coherent_transmitter", p_avg_dbm=p_ch if k == 0 else side,
                  wavelength=c / (nu0 + k * spacing), seed=3 + i)
            g.chain(f"s{i}", f"tx{i}").wire(f"tx{i}", f"cmb.in{i}")
        g.add("fib", "smf", length=80e3, attenuation_db_per_km=0.2, nonlinear=nl)
        g.add("amp", "edfa", insertion_loss_db=1.0)
        g.add("osa", "optical_spectrum_analyzer", start=1548.8e-9, stop=1551.2e-9, points=1201, rbw=0.01e-9)
        g.add("bpf", "bandpass_filter", center=1550e-9, width=0.3e-9, order=4)
        g.add("rx", "coherent_receiver", lo_wavelength=1550e-9)
        g.chain("cmb", "fib", "amp", "bpf", "rx").wire("s1", "rx.ref").wire("amp", "osa")
        return g

    def snr(**kw):
        return lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run().report("rx")["snr_db"]

    on, off = snr(), snr(nl=False)
    alone = snr(side=-40.0)
    cfg = build().config
    pos = {"s0": [0, -160], "tx0": [280, -160], "s1": [0, 0], "tx1": [280, 0], "s2": [0, 160], "tx2": [280, 160],
           "cmb": [560, 0], "fib": [840, 0], "amp": [1120, 0], "bpf": [1400, 0], "rx": [1680, 0], "osa": [1400, 260]}
    sizes = {"rx": [320, 380], "osa": [420, 300]}
    notes = [
        note("note1", 0, -640, 1900, 400, f"""# Fiber nonlinearity with WDM: three channels, 50 GHz apart

Three coherent 32 GBd QPSK channels at **{p_ch:+.0f} dBm each**, 50 GHz apart around 1550 nm, share one **80 km** span with the **Kerr nonlinearity on**. A bandpass filter selects the centre channel for the coherent receiver.

In the fiber the channels interact: a neighbour's power shifts the centre channel's phase (**cross-phase modulation**, twice as strong as self-phase modulation), and the three carriers **mix into new frequencies** (four-wave mixing), visible on the OSA as small tones beside the channels. Lightstone propagates all three together on one grid.

| Centre channel | SNR |
|---|---|
| linear fiber | {off:.1} dB |
| Kerr effect, neighbours off (−40 dBm) | {alone:.1} dB |
| Kerr effect, neighbours on | **{on:.1} dB** |

[Model]({DOCS}/model/smf.md) · [Validation V31]({DOCS}/validation.md)"""),
        note("note2", 0, 480, 1500, 180, """### Try this

- Set `tx0` and `tx2` to −40 dBm: only self-phase modulation remains.
- Move the neighbours to 150 GHz (their `wavelength` ±1.2 nm): walk-off weakens XPM and FWM.
- Switch the nonlinearity off in `fib`: what is left is ASE and linear crosstalk through the filter."""),
    ]
    cfg["layout"] = {
        "positions": pos, "sizes": sizes, "notes": notes,
        "example": {
            "label": "Fiber nonlinearity with WDM: 3 × 32 GBd QPSK, 50 GHz, XPM and FWM",
            "note": "Three channels in one nonlinear 80 km span: cross-phase modulation and four-wave mixing",
            "describes": "Three coherent 32 GBd QPSK channels 50 GHz apart through one 80 km span with the Kerr nonlinearity, EDFA, channel filter, coherent receiver on the centre channel and an OSA.",
            "from_standard": ["G.652 single-mode fiber", "50 GHz DWDM grid spacing (ITU-T G.694.1)"],
            "lightstone_defaults": ["γ from n₂ and the mode solver's effective area, Manakov factor 8/9", "0.2 dB/km", f"{p_ch:+.0f} dBm per channel"],
            "validated": "XPM and FWM are validated against closed forms and an independent NumPy split-step (V31); not against the GN model or measurements yet.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: linear {off:.2f}, SPM only {alone:.2f}, WDM {on:.2f} dB")


nonlinear_wdm_link()


# Dual polarization (V32): DP-QPSK at 32 GBd over 80 km of fiber with a random polarization
# rotation and PMD; the coherent receiver's 2×2 MIMO equalizer separates X and Y.
def dp_link():
    name = "dp-qpsk-80km-pmd"
    path = OUT / f"{name}.json"
    fib = {"length": 80e3, "attenuation_db_per_km": 0.2,
           "rotation": {"seed": 5}, "pmd": {"ps_per_sqrt_km": 0.5, "sections": 50, "seed": 5}}

    def build(dual=True, taps=11):
        g = lightstone.Graph(settings={"baud": 32e9, "sps": 8, "level": "field"})
        g.add("src", "qam_source", format="qpsk", dual_polarization=dual)
        g.add("tx", "coherent_transmitter")
        g.add("fib", "smf", **fib)
        g.add("amp", "edfa", insertion_loss_db=1.0)
        g.add("rx", "coherent_receiver", mimo_taps=taps)
        g.chain("src", "tx", "fib", "amp", "rx").wire("src", "rx.ref")
        return g

    def run(**kw):
        return lightstone.Graph(json.loads(json.dumps(build(**kw).config))).run().report("rx")

    r = run()
    one = run(taps=1)
    conv = r["mimo"]["convergence_db"]
    cfg = build().config
    pos = {"src": [0, 0], "tx": [280, 0], "fib": [560, 0], "amp": [840, 0], "rx": [1120, 0]}
    sizes = {"rx": [340, 400]}
    notes = [
        note("note1", 0, -470, 1500, 410, f"""# Dual polarization: DP-QPSK with a 2×2 MIMO equalizer

The QAM source sends **independent symbols on two polarizations** (*Dual polarization* in `src`): the coherent transmitter puts X and Y on one laser through two IQ modulators, so 32 GBd QPSK carries **128 Gb/s**. The 80 km fiber has a random **polarization rotation** and **PMD** (mean DGD {0.5 * 80 ** 0.5:.1f} ps): at the receiver X and Y are mixed, frequency dependent.

The coherent receiver splits the light into two polarization branches and **unmixes them with a 2×2 MIMO equalizer**: four FIR filters adapted blind by the constant-modulus algorithm. In the inspector: the **convergence curve** (error per 64 symbols, {conv[0]:.1f} → {conv[-1]:.1f} dB) and both constellations (**X / Y**).

| 2×2 MIMO | SNR |
|---|---|
| 11 taps | **{r['snr_db']:.1f} dB** (X {r['per_polarization'][0]['snr_db']:.1f}, Y {r['per_polarization'][1]['snr_db']:.1f} dB), BER {sci(r['ber'])} |
| 1 tap (undoes the rotation, not the PMD) | {one['snr_db']:.1f} dB |

Without the MIMO, a receiver along one polarization would see the other one as noise. [Model]({DOCS}/model/coherent-receiver.md) · [Validation V32]({DOCS}/validation.md)"""),
        note("note2", 0, 760, 1300, 200, """### Try this

- Change the fiber's rotation seed: the MIMO converges to another unmixing matrix, still error-free.
- Raise the PMD (`fib` → pmd → ps/√km 2): set `rx` → `mimo_taps` 3 and watch the SNR fall.
- 16-QAM (`src` → format): the MIMO switches from CMA to the radius-directed equalizer after the first pass."""),
    ]
    cfg["layout"] = {
        "positions": pos, "sizes": sizes, "notes": notes,
        "example": {
            "label": "Dual polarization: DP-QPSK 32 GBd, 80 km with PMD, 2×2 MIMO",
            "note": "Two polarizations mixed by rotation and PMD, unmixed by a blind 2×2 MIMO equalizer",
            "describes": "A dual-polarization 32 GBd QPSK link over 80 km G.652 with a random polarization rotation and PMD, EDFA and a polarization-diverse coherent receiver with a 2×2 MIMO equalizer.",
            "from_standard": ["G.652 single-mode fiber"],
            "lightstone_defaults": ["PMD 0.5 ps/√km, 50 sections (old fiber)", "MIMO 11 taps, CMA, step 10⁻³, 3 passes", "transmitter 0 dBm, 100 kHz"],
            "validated": "The MIMO is validated against rotation, PMD and the 3 dB SNR of two polarizations (V32); not against a measured transceiver.",
        },
    }
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{name}: DP {r['snr_db']:.2f} (1 tap {one['snr_db']:.2f}) dB, BER {r['ber']}")


dp_link()
