"""Generate the link-type example graphs in examples/graphs/ (run after changing defaults).

Each graph starts from the engine's reference link (lightstone.Graph.reference), changes only
the values listed in its `layout.example` block, and adds analysis nodes. The block records the
source of each value and what is validated; the browser shows it in the examples menu and
docs/examples.md lists it. Run:  python scripts/make_examples.py
"""

import json
from pathlib import Path

import lightstone

OUT = Path(__file__).resolve().parents[1] / "examples" / "graphs"


def base(sps=8, baud=None, levels=4, ffe_taps=5):
    lane = {"tx": {"sps": sps, "levels": levels}, "rx": {"ffe_taps": ffe_taps}}
    if baud:
        lane["tx"]["baud"] = baud
    return lightstone.Graph.reference(lane_config=lane)


def finish(g, name, example, tdecq_taps=None):
    after = "ffe" if "ffe" in g.nodes() else "rxf"
    g.add("ana", "pam4_analyzer").wire(after, "ana").wire("src", "ana.ref")
    g.add("eye", "eye_diagram", width=300, height=200).wire(after, "eye").wire("src", "eye.ref")
    if tdecq_taps:
        g.add("tq", "tdecq", ffe_taps=tdecq_taps).wire("el1", "tq").wire("src", "tq.ref")
    cfg = g.config
    # Keep node positions and sizes arranged in the editor; only the example block is regenerated.
    path = OUT / f"{name}.json"
    old = json.loads(path.read_text()).get("layout", {}) if path.exists() else {}
    cfg["layout"] = {**{k: v for k, v in old.items() if k != "example"}, "example": example}
    g = lightstone.Graph(cfg).run()
    a = g.report("ana")
    t = g.report("tq")["tdecq_db"] if tdecq_taps else None
    (OUT / f"{name}.json").write_text(json.dumps(cfg, indent=2) + "\n")
    print(f"{name}: SER {a['ser']:.2e}, BER {a['ber']:.2e}" + (f", TDECQ {t:.2f} dB" if t is not None else ""))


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
}, tdecq_taps=9)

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
})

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
}, tdecq_taps=9)
