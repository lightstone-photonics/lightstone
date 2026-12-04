"""Validation V21 (docs/validation.md, Section 5): extract the Marvell deck's chart data and
calibrate the transmitter. Not run in CI (≈ 2–3 min per calibration).

    python scripts/v21_marvell.py extract ghiasi_802.3db_01_092321.pdf   # slides 9/10 → JSON
    python scripts/v21_marvell.py calibrate 28e9 0.7 0.5                  # f_r, ζ, C₋₁/C₁

The PDF is public: https://www.ieee802.org/3/db/public/September-09-September-29-2021/ghiasi_802.3db_01_092321.pdf

Extraction: the charts on slides 9 and 10 are vector graphics; each data marker is drawn after a
`cm` translation to its glyph corner. The first translation of a series is the start of the
connecting line (the first point's centre), which gives the corner → centre offset. Axes are
calibrated from the gridlines and tick labels of the same page. `extract` prints the values;
they are stored by hand in tests/python/data/marvell_ghiasi_tdecq.json together with the
values typed from the slide-6 results table.

Calibration (back-to-back only): Tx FIR strength [−r·c, 1, −c] → overshoot at 3e-3 (noisy eye);
driver R_LM → R_LM of the noise-free waveform; RIN → F1. Two rounds of coordinate iteration.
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
    print(json.dumps(dict(fr=fr, z=z, er=er, pre=ratio * post, post=post, rlm=rlm, rin=rin)))
    for k in FA:
        print(f"  {k}: TDECQ {r[k]['tdecq_db']:.3f} dB, taps {np.round(r[k]['taps'], 3).tolist()}")
    a = r["F1"]["amplitude"]
    print(f"  overshoot 1e-2 / 3e-3: {a['overshoot'][0]:.3f} / {a['overshoot'][1]:.3f}")


if __name__ == "__main__":
    if sys.argv[1] == "extract":
        extract(sys.argv[2])
    else:
        calibrate(float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]))
