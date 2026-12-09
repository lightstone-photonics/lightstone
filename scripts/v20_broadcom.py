"""Validation V20 (docs/validation.md, Section 4) as an editor example graph.

    python scripts/v20_broadcom.py        # writes examples/graphs/validation/v20-broadcom.json

The graph is the V20 link of tests/python/test_v20_broadcom.py (Broadcom's 50 GBd VCSEL fitted to
the digitized S21, 75 m of OM4-class fiber with EMB 4700 MHz·km at 853 nm, PRBS15Q) with the RIN
at which Lightstone gives the measured 3.7 dB (ER 4 dB), and notes that explain it.
"""

import json
import warnings
from pathlib import Path

import lightstone as ls

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "examples/graphs/validation/v20-broadcom.json"
DECK = "https://www.ieee802.org/3/100GSR/public/Jan20/ingham_100GSR_01_0120.pdf"
DOC = ("https://github.com/lightstone-photonics/lightstone/blob/main/docs/validation.md"
       "#4-v20-tdecq-against-a-published-measurement-broadcom-75-m-om4")
# As in test_v20_broadcom.py: fiber below the optimum, 2nd-order fit of the S21, implied RIN at ER 4 dB.
ALPHA, FR, ZETA, ER, RIN = 2.009813, 22.21e9, 0.554, 4.0, -138.6


def graph(rin_on=True):
    g = ls.Graph.reference(lane_config={"tx": {"sps": 8}, "rx": {"ffe_taps": 0}})
    for n in ("pin", "tia", "rxf", "rx"):  # TDECQ measures the optical signal; no receiver needed
        g.remove(n)
    g.settings["pattern_length"] = 32767
    g.set("src", pattern="prbs15q")
    g.set("vcsel", er_db=ER, rin_enabled=rin_on,
          vcsel={"wavelength": 853e-9, "spectral_width_rms": 0.56e-9, "resonance_freq": FR, "damping": ZETA, "rin_db_hz": RIN})
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # OM4 preset → custom fiber
        g.set("el1", profile={"kind": "graded", "alpha": ALPHA}, length=75.0, grid_points_per_radius=300)
    g.add("tq", "tdecq").wire("el1", "tq").wire("src", "tq.ref")
    return g


def main():
    g = graph().run()
    t = g.report("tq")["tdecq_db"]
    emb = g.report("el1")["emb_length"] / 1e9
    isi = graph(rin_on=False).run().report("tq")["tdecq_db"]
    intro = f"""# Reproducing Broadcom's 3.7 dB TDECQ after 75 m OM4

Broadcom measured a 50 GBd PAM-4 VCSEL after 75 m of "worst-case" OM4 and reported **TDECQ 3.7 dB** ([Murty, Ingham, 802.3 100GSR, Jan 2020]({DECK})): 53.125 GBd, PRBS15Q, 853 nm, 0.56 nm RMS, 26.6 GHz reference receiver, 5-tap equalizer.

**Known, set from the deck:** the VCSEL's frequency response (digitized from slide 3 and fitted: resonance {FR / 1e9:.2f} GHz, damping {ZETA}), wavelength, spectral width, pattern, fiber EMB ≈ 4700 MHz·km (here {emb:.0f} MHz·km at 853 nm, 75 m).

**Unknown:** the VCSEL's RIN, the extinction ratio, jitter, the fiber's exact index profile.
"""
    result = f"""## Result

| | TDECQ |
|---|---|
| Measured (Broadcom) | 3.7 dB |
| Lightstone, no RIN (bandwidth only) | {isi:.2f} dB |
| Lightstone, RIN {RIN} dB/Hz, ER {ER:.0f} dB | **{t:.2f} dB** |

Fiber and VCSEL bandwidth explain {isi:.1f} dB. The rest is noise: the measurement implies a RIN of **about −139 dB/Hz** at ER 4 dB, a normal value for a VCSEL.

This is a **consistency check, not a validation**: the RIN was chosen to give 3.7 dB. What could have failed: the bandwidth alone could have exceeded 3.7 dB, or the needed RIN could have been unrealistic. Neither happened.

Try it: switch RIN off in the VCSEL (TDECQ drops to {isi:.2f} dB), or change the fiber length. Details: [validation V20]({DOC}). A real prediction test is the Marvell example (Menu → Validation).
"""
    cfg = g.config
    cfg["layout"] = {
        "positions": {"src": [0, 0], "drv": [290, 0], "vcsel": [580, 0], "el0": [870, 0], "el1": [1160, 0], "tq": [1450, -20]},
        "frames": [
            {"id": "frame1", "label": "Transmitter (Broadcom 50 GBd VCSEL, fitted)", "x": -20, "y": -40, "w": 860, "h": 140},
            {"id": "frame2", "label": "Channel: 75 m OM4, EMB 4700 MHz·km", "x": 850, "y": -40, "w": 570, "h": 140},
            {"id": "frame3", "label": "Scope", "x": 1430, "y": -60, "w": 260, "h": 200},
        ],
        "notes": [
            {"id": "note1", "x": -20, "y": -260, "w": 1710, "h": 200, "text": intro},
            {"id": "note2", "x": -20, "y": 170, "w": 1100, "h": 280, "text": result},
        ],
        "example": {
            "label": "Broadcom VCSEL, 75 m OM4 (validation V20)",
            "note": "the measured TDECQ of 3.7 dB with the VCSEL response from the deck; consistency check, with notes",
            "describes": "The link of Murty, Ingham (Broadcom), IEEE 802.3 100GSR, Jan 2020: their 50 GBd VCSEL "
                         "(S21 fitted), 75 m of worst-case OM4 and a TDECQ node set like their scope.",
            "from_standard": ["TDECQ: 4th-order Bessel-Thomson reference receiver at 26.5625 GHz, 5-tap equalizer"],
            "lightstone_defaults": ["from the deck: VCSEL S21 (fitted), 853 nm, 0.56 nm, PRBS15Q, EMB 4700 MHz km",
                                    f"chosen: RIN {RIN} dB/Hz so that TDECQ = 3.7 dB; ER {ER:.0f} dB and the index profile are assumed"],
            "validated": "Consistency check V20 (tests/python/test_v20_broadcom.py): bandwidth alone gives "
                         f"{isi:.1f} dB, below the measurement; the implied RIN is realistic.",
        },
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{OUT.relative_to(ROOT)}: TDECQ {t:.3f} dB (no RIN {isi:.3f} dB), EMB {emb:.0f} MHz·km")


if __name__ == "__main__":
    main()
