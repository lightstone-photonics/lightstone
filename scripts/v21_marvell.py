"""Validation V21 (docs/validation.md, Section 5): extract the Marvell deck's chart data and
calibrate the transmitter. Not run in CI (≈ 2–3 min per calibration).

    python scripts/v21_marvell.py extract ghiasi_802.3db_01_092321.pdf   # slides 9/10 → JSON
    python scripts/v21_marvell.py calibrate 28e9 0.7 0.5                  # f_r, ζ, C₋₁/C₁
    python scripts/v21_marvell.py example                                 # examples/graphs/validation/v21-marvell.json

The PDF is public: https://www.ieee802.org/3/db/public/September-09-September-29-2021/ghiasi_802.3db_01_092321.pdf

Extraction: the charts on slides 9 and 10 are vector graphics; each data marker is drawn after a
`cm` translation to its glyph corner. The first translation of a series is the start of the
connecting line (the first point's centre), which gives the corner → centre offset. Axes are
calibrated from the gridlines and tick labels of the same page. `extract` prints the values;
they are stored by hand in tests/python/data/marvell_ghiasi_tdecq.json together with the
values typed from the slide-6 results table.

Calibration (back-to-back only): Tx FIR strength [−r·c, 1, −c] → overshoot at 3e-3; driver R_LM →
R_LM; RIN → F1. Overshoot and R_LM are the expected values for the waveform's Gaussian noise
(TDECQ node, `amplitude_method` "gaussian"), so they do not depend on the noise seed. Two rounds
of coordinate iteration.
"""

import json
import sys
from pathlib import Path

import numpy as np
from scipy.optimize import brentq

DATA = json.loads((Path(__file__).resolve().parents[1] / "tests/python/data/marvell_ghiasi_tdecq.json").read_text())
FA = {"F1": None, "F2": 33.6e9, "F3": 20.7e9, "F4": 18.0e9}


# --- extraction -------------------------------------------------------------------------------

def extract(pdf):
    import pypdf
    from pypdf.generic import ContentStream

    r = pypdf.PdfReader(pdf)

    def translations(page, scale):
        out = []
        for args, op in ContentStream(r.pages[page].get_contents(), r).operations:
            if op == b"cm":
                a = [float(x) for x in args]
                if abs(abs(a[0]) - scale) < 1e-4 * scale:
                    out.append((a[4], a[5]))
        return out

    def series(points, n):
        res = []
        for i in range(0, len(points) - n, n + 1):
            (lx, ly), (cx, cy) = points[i], points[i + 1]
            res.append([(x + lx - cx, y + ly - cy) for x, y in points[i + 1:i + n + 1]])
        return res

    p9 = translations(8, 5.064479e-05)
    i = next(k for k, (x, _) in enumerate(p9) if abs(x - 311.0927) < 1e-3)
    s9 = series(p9[i:i + 28], 6)
    db9 = lambda y: 2.0 + (y - 93.45825) * 3.0 / (304.7458 - 93.45825)  # gridlines 2 … 5 dB
    print("slide 9, taps 5…10:")
    for name, s in zip(("F1", "F2", "F3", "F4"), s9):
        print(f"  {name}", [round(db9(y), 3) for _, y in s])

    p10 = translations(9, 4.451e-05)
    i = next(k for k, (x, _) in enumerate(p10) if abs(x - 375.34) < 0.01)
    s10 = series(p10[i:i + 54], 8)
    os_pct = lambda x: 12 + (x - 357.96) / 17.19  # 12 % at the axis, 2 % per 34.38 pt
    db10 = lambda y: (y - 79.6) * 4.5 / (293.84 - 79.6)  # 0 … 4.5 dB
    print("slide 10, overshoot %", [round(os_pct(x), 1) for x, _ in s10[0]])
    for name, s in zip(("F2_th2", "F3_th2", "F4_th2", "F2_th1", "F3_th1", "F4_th1"), s10):
        print(f"  {name}", [round(db10(y), 3) for _, y in s])


# --- calibration ------------------------------------------------------------------------------

def run(fr, z, pre, post, rin, rlm, er=3.1, fas=FA, th=0.02, taps=9):
    import lightstone as ls

    g = ls.Graph(settings={"sps": 8, "pattern_length": 65535})
    g.add("src", "prbs13q", pattern="ssprq", levels=4)
    g.add("drv", "driver", rlm=rlm, **({"tx_fir": [-pre, 1.0, -post]} if pre or post else {}))
    g.add("vcsel", "vcsel", er_db=er, rin_enabled=rin is not None,
          vcsel={"resonance_freq": fr, "damping": z, "rin_db_hz": rin if rin is not None else -150.0})
    g.chain("src", "drv", "vcsel")
    for k, fa in fas.items():
        o = dict(ffe_taps=taps, precursors=3 if taps >= 7 else taps // 2, threshold_adjust=th)
        if fa:
            o["fiber_emulation"] = fa
        g.add(k, "tdecq", **o).wire("vcsel", k).wire("src", f"{k}.ref")
    g.run()
    return {k: g.report(k) for k in fas}


def solve(f, lo, hi, xtol):
    a, b = f(lo), f(hi)
    if a * b > 0:
        return lo if abs(a) < abs(b) else hi
    return brentq(f, lo, hi, xtol=xtol)


def calibrate(fr, z, ratio, er=3.1):
    m = DATA["screenshot"]
    b2b = {"F1": None}
    rin, rlm, post = -137.0, 0.945, 0.2
    for _ in range(2):
        post = solve(lambda p: run(fr, z, ratio * p, p, rin, rlm, er, b2b, 0.0)["F1"]["amplitude"]["overshoot"][1]
                     - m["overshoot_3e-3"], 0.0, min(0.5, 0.8 / (1 + ratio)), 2e-3)
        rlm = solve(lambda r: run(fr, z, ratio * post, post, None, r, er, b2b, 0.0)["F1"]["amplitude"]["rlm"] - m["rlm"],
                    0.85, 1.0, 2e-3)
        rin = solve(lambda x: (run(fr, z, ratio * post, post, x, rlm, er, b2b)["F1"]["tdecq_db"] or 99.0) - m["F1"],
                    -150.0, -128.0, 0.1)
    r = run(fr, z, ratio * post, post, rin, rlm, er)
    a = r["F1"]["amplitude"]
    print(json.dumps(dict(fr=fr, z=z, er=er, pre=ratio * post, post=post, rlm=rlm, rin=rin,
                          **{k: r[k]["tdecq_db"] for k in FA}, os2=a["overshoot"][0], os3=a["overshoot"][1],
                          taps={k: r[k]["taps"] for k in FA})))
    for k in FA:
        print(f"  {k}: TDECQ {r[k]['tdecq_db']:.3f} dB, taps {np.round(r[k]['taps'], 3).tolist()}")
    print(f"  overshoot 1e-2 / 3e-3: {a['overshoot'][0]:.3f} / {a['overshoot'][1]:.3f}")


# --- example graph for the editor -------------------------------------------------------------

# Central calibration (f_r 28 GHz, ζ 0.7, C₋₁ = C₁/2), as in tests/python/test_v21_marvell.py.
CAL = dict(fr=28e9, z=0.7, pre=0.0817440, post=0.1634880, rlm=0.941937, rin=-136.501, er=3.1)
DOC = ("https://github.com/lightstone-photonics/lightstone/blob/main/docs/validation.md"
       "#5-v21-calibration-and-prediction-against-a-published-measurement-marvell-8023db")


def example():
    """examples/graphs/validation/v21-marvell.json: the calibrated transmitter, four TDECQ nodes and notes."""
    import lightstone as ls

    c = CAL
    g = ls.Graph(settings={"sps": 8, "pattern_length": 65535})
    g.add("src", "prbs13q", pattern="ssprq", levels=4)
    g.add("drv", "driver", rlm=c["rlm"], tx_fir=[-c["pre"], 1.0, -c["post"]])
    g.add("vcsel", "vcsel", er_db=c["er"], rin_enabled=True,
          vcsel={"resonance_freq": c["fr"], "damping": c["z"], "rin_db_hz": c["rin"]})
    g.chain("src", "drv", "vcsel")
    for k, fa in FA.items():
        o = dict(ffe_taps=9, precursors=3, threshold_adjust=0.02)
        if fa:
            o["fiber_emulation"] = fa
        g.add(k, "tdecq", **o).wire("vcsel", k).wire("src", f"{k}.ref")
    g.run()
    t = {k: g.report(k)["tdecq_db"] for k in FA}
    amp = g.report("F1")["amplitude"]
    m = DATA["screenshot"]
    s9 = DATA["slide9_tdecq_vs_taps_22pct_overshoot"]
    s10 = DATA["slide10_tdecq_vs_overshoot_3e-3"]
    pub = {k: [m[k], s9[k][s9["taps"].index(9)]] + ([s10[f"{k}_th2"][s10["overshoot_pct"].index(22.0)]] if k != "F1" else [])
           for k in FA}
    rows = "\n".join(
        f"| {k} {lbl} | **{t[k]:.2f}** | {' / '.join(f'{x:.2f}' for x in pub[k])} | {t[k] - np.mean(pub[k]):+.2f} |"
        for k, lbl in [("F1", "back-to-back"), ("F2", "33.6 GHz · 50 m"), ("F3", "20.7 GHz · VR"), ("F4", "18 GHz · 100 m")])
    intro = f"""# Predicting a published 100G VCSEL measurement

Marvell measured a 53 GBd PAM-4 VCSEL transmitter on a Keysight sampling scope and reported TDECQ through the IEEE 802.3db **fiber emulation filters** ([Ghiasi, Nachum, Bemra, 802.3db, Sept 2021](https://www.ieee802.org/3/db/public/September-09-September-29-2021/ghiasi_802.3db_01_092321.pdf)).

**1. Calibrate on back-to-back only.** The unpublished transmitter values are set so that three back-to-back numbers of the measurement are reproduced:
- Tx FIR strength → overshoot at 3e-3 = 21.85 % (here {100 * amp['overshoot'][1]:.1f} %)
- driver level mismatch → R_LM = 0.938
- VCSEL RIN → TDECQ back-to-back (**F1**) = 2.12 dB (RIN {c['rin']:.1f} dB/Hz)

**2. Predict.** TDECQ through the 33.6, 20.7 and 18 GHz filters (**F2–F4**) is computed with nothing else adjusted. Scope settings as in the measurement: SSPRQ, 9-tap MMSE equalizer with 3 precursors, 2 % threshold adjustment.

*The first run takes about 20 s in the browser (65 535-symbol SSPRQ, four TDECQ analyses); a change recomputes only the nodes after it.*
"""
    result = f"""## Result

| TDECQ [dB] | Lightstone | Published (table / slide 9 / slide 10) | Δ to mean |
|---|---|---|---|
{rows}

The three published values at the same setting differ by up to 0.3 dB: that is how well the measurement repeats.

- **50 m (33.6 GHz): predicted within 0.1 dB.**
- 20.7 and 18 GHz: Lightstone is 0.1–0.5 dB **pessimistic**, more for narrower filters.

Nine calibrations with different VCSEL bandwidths and FIR shapes move the predictions by only ±0.12 dB.
"""
    caveats = f"""## What this does not show

- One transmitter from one deck; it is a prediction from three calibrated numbers, not a validation of every model.
- The published TDECQ vs. overshoot is nearly flat; Lightstone's is steep (the authors re-optimized the driver at each point, so it is not a clean comparison).
- ER (3.1 dB) is estimated from the screenshot's scale; chart values were read from the PDF's vector graphics by us.

Change a value on the left: the TDECQ nodes update live. Details, all nine calibrations and the tests: [validation V21]({DOC}). For comparison, the Broadcom example (Menu → Validation) is a consistency check only.
"""
    cfg = g.config
    pos = {"src": [0, 40], "drv": [290, 40], "vcsel": [580, 40], "F1": [940, 0], "F2": [940, 160], "F3": [940, 320], "F4": [940, 480]}
    cfg["layout"] = {
        "positions": pos,
        "frames": [
            {"id": "frame1", "label": "Calibrated transmitter", "x": -20, "y": -10, "w": 880, "h": 140},
            {"id": "frame2", "label": "Scope: TDECQ through the 802.3db fiber emulation", "x": 920, "y": -40, "w": 300, "h": 650},
        ],
        "notes": [
            {"id": "note1", "x": -20, "y": -360, "w": 1240, "h": 310, "text": intro},
            {"id": "note2", "x": -20, "y": 150, "w": 880, "h": 330, "text": result},
            {"id": "note3", "x": -20, "y": 500, "w": 880, "h": 230, "text": caveats},
        ],
        "example": {
            "label": "Marvell VCSEL measurement (validation V21)",
            "note": "calibrated on back-to-back data, TDECQ predicted through the 802.3db fiber emulation; with notes",
            "describes": "The transmitter of Ghiasi, Nachum, Bemra (Marvell), IEEE 802.3db, Sept 2021: SSPRQ, a driver with a "
                         "3-tap Tx FIR and level mismatch, a VCSEL, and four TDECQ nodes set like the authors' scope.",
            "from_standard": ["TDECQ: 4th-order Bessel-Thomson reference receiver at 26.5625 GHz", "fiber emulation filters "
                              "33.6 / 18.0 GHz (802.3db Table 167-12) and 20.7 GHz (VR)"],
            "lightstone_defaults": ["calibrated: Tx FIR strength, driver R_LM, VCSEL RIN (to back-to-back overshoot, R_LM, TDECQ)",
                                    "assumed: VCSEL f_r 28 GHz, damping 0.7, C-1 = C1/2, ER 3.1 dB (from the screenshot's scale)"],
            "validated": "Validation V21 (tests/python/test_v21_marvell.py): predicted F2 within 0.1 dB, F3 and F4 "
                         "0.1-0.5 dB pessimistic against the published values.",
        },
    }
    path = Path(__file__).resolve().parents[1] / "examples/graphs/validation/v21-marvell.json"
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"{path.name}: " + ", ".join(f"{k} {v:.2f} dB" for k, v in t.items()))


if __name__ == "__main__":
    if sys.argv[1] == "extract":
        extract(sys.argv[2])
    elif sys.argv[1] == "example":
        example()
    else:
        calibrate(float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]))
