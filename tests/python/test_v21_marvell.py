"""V21: calibrate on back-to-back numbers, predict the fiber-emulation TDECQs (Marvell, 802.3db).

Source: A. Ghiasi, A. Nachum, R. Bemra (Marvell), "53 Gbaud VCSEL MMF System Measurements",
IEEE 802.3db, Sept 2021 (ghiasi_802.3db_01_092321). A 100G SR VCSEL with a 3-tap Tx FIR,
SSPRQ, FlexDCA TDECQ with 9-tap MMSE FFE (3 precursors) and 2 % threshold adjustment, through
the 802.3db fiber emulation filters F1 = none, F2 = 33.6 GHz (50 m SR), F3 = 20.7 GHz (VR),
F4 = 18.0 GHz (100 m SR). Extracted values: `data/marvell_ghiasi_tdecq.json`.

Method (prediction, not a fit of the compared numbers):
1. Calibration uses only back-to-back quantities of one acquisition (slide 6): overshoot at
   3e-3 (22 %) → Tx FIR strength; R_LM 0.938 → driver level mismatch (from the noise-free
   waveform, as a pattern-averaged scope measures it); F1 = 2.12 dB → RIN. ER 3.1 dB is
   estimated from the screenshot's scale. Nine calibrations (VCSEL f_r 22/28/34 GHz,
   ζ 0.5/0.7/0.9, C₋₁/C₁ = 0, 0.5, 1) span the unknowns; this test runs the central one
   (f_r 28 GHz, ζ 0.7, C₋₁/C₁ = 0.5). The parameters below are its result
   (`scripts/v21_marvell.py calibrate 28e9 0.7 0.5`).
2. Predicted, nothing adjusted: F2–F4 at 9 taps, TDECQ vs taps, overshoot at 1e-2.
3. The three published values at the same setting (slide-6 table, slide 9 and slide 10 at
   22 %, 9 taps) differ by up to 0.31 dB: that is the measurement's own repeatability.

Result (all nine calibrations, against the mean of the published values): F2 −0.07…+0.05 dB;
F3 +0.07…+0.28 dB and F4 +0.28…+0.52 dB high (too pessimistic for the narrow filters). Not reproduced: the flat TDECQ vs overshoot of slide 10 (the authors
re-optimized the driver per point; Lightstone with one fixed VCSEL is much steeper).
`pytest -s tests/python/test_v21_marvell.py` prints the tables.
"""

import json
from pathlib import Path

import numpy as np
import pytest

import lightstone as ls

D = json.loads((Path(__file__).parent / "data" / "marvell_ghiasi_tdecq.json").read_text())
FA = {"F1": None, "F2": 33.6e9, "F3": 20.7e9, "F4": 18.0e9}
# Central calibration (fr 28 GHz, ζ 0.7, C₋₁ = C₁/2) to os3, R_LM and F1 of the slide-6 table.
CAL = dict(fr=28e9, z=0.7, pre=0.0855322, post=0.1710644, rlm=0.94215, rin=-136.354, er=3.1)


def graph(pre=CAL["pre"], post=CAL["post"], rin=CAL["rin"], taps=9, fas=FA, th=0.02):
    g = ls.Graph(settings={"sps": 8, "pattern_length": 65535})
    g.add("src", "prbs13q", pattern="ssprq", levels=4)
    g.add("drv", "driver", rlm=CAL["rlm"], tx_fir=[-pre, 1.0, -post])
    g.add("vcsel", "vcsel", er_db=CAL["er"], rin_enabled=rin is not None,
          vcsel={"resonance_freq": CAL["fr"], "damping": CAL["z"], "rin_db_hz": rin if rin is not None else -150.0})
    g.chain("src", "drv", "vcsel")
    for k, fa in fas.items():
        o = dict(ffe_taps=taps, precursors=3 if taps >= 7 else taps // 2, threshold_adjust=th)
        if fa:
            o["fiber_emulation"] = fa
        g.add(k, "tdecq", **o).wire("vcsel", k).wire("src", f"{k}.ref")
    g.run()
    return {k: g.report(k) for k in fas}


@pytest.fixture(scope="module")
def nine_taps():
    return graph()


def measured(k):
    """The three published values at 22 % overshoot, 9 taps, 2 % threshold (F1: two)."""
    s9 = D["slide9_tdecq_vs_taps_22pct_overshoot"]
    v = [D["screenshot"][k], s9[k][s9["taps"].index(9)]]
    if k != "F1":
        s10 = D["slide10_tdecq_vs_overshoot_3e-3"]
        v.append(s10[f"{k}_th2"][s10["overshoot_pct"].index(22.0)])
    return v


def test_v21_calibration(nine_taps):
    a = nine_taps["F1"]
    clean = graph(rin=None, fas={"F1": None}, th=0.0)["F1"]["amplitude"]
    print(f"\nV21 calibration: F1 {a['tdecq_db']:.3f} dB (2.12), overshoot 3e-3 {a['amplitude']['overshoot'][1]:.3f} (0.2185), "
          f"R_LM noise-free {clean['rlm']:.3f} (0.938)")
    assert a["tdecq_db"] == pytest.approx(D["screenshot"]["F1"], abs=0.05)
    assert a["amplitude"]["overshoot"][1] == pytest.approx(D["screenshot"]["overshoot_3e-3"], abs=0.005)
    assert clean["rlm"] == pytest.approx(D["screenshot"]["rlm"], abs=0.005)


def test_v21_predicted_fiber_emulation(nine_taps):
    """F2–F4 predicted within 0.5 dB of the mean of the published values; F2 within 0.1 dB."""
    print("\nV21  filter          predicted   published (table / slide 9 / slide 10)   Δ to mean")
    for k in ("F2", "F3", "F4"):
        p, m = nine_taps[k]["tdecq_db"], measured(k)
        d = p - float(np.mean(m))
        print(f"     {k} {FA[k] / 1e9:4.1f} GHz      {p:6.2f}     {' / '.join(f'{x:.2f}' for x in m):28s}      {d:+.2f} dB")
        assert abs(d) <= (0.1 if k == "F2" else 0.5), k
    os2 = nine_taps["F1"]["amplitude"]["overshoot"][0]
    print(f"     overshoot at 1e-2: predicted {os2:.3f}, published {D['screenshot']['overshoot_1e-2']:.3f}")
    assert os2 == pytest.approx(D["screenshot"]["overshoot_1e-2"], abs=0.03)


def test_v21_tdecq_vs_taps(nine_taps):
    """Slide 9: going from 5 to 7 taps (3 precursors) helps the 18 GHz case much; 7 → 9 little."""
    s9 = D["slide9_tdecq_vs_taps_22pct_overshoot"]
    t = {5: graph(taps=5), 7: graph(taps=7), 9: nine_taps}
    print("\nV21  taps   " + "   ".join(f"{k}: pred / meas" for k in FA))
    for n in (5, 7, 9):
        print(f"     {n}      " + "   ".join(f"{t[n][k]['tdecq_db']:.2f} / {s9[k][s9['taps'].index(n)]:.2f}" for k in FA))
    f4 = {n: t[n]["F4"]["tdecq_db"] for n in t}
    assert f4[5] - f4[9] > 0.2 and f4[7] - f4[9] < 0.15


def test_v21_overshoot_trend_known_gap():
    """Known disagreement (documented): with one fixed transmitter, Lightstone's TDECQ falls
    steeply with Tx FIR strength (overshoot 13 → 26 %); the published one is nearly flat
    because the driver was re-optimized per point. Pinned so a model change is noticed."""
    s10 = D["slide10_tdecq_vs_overshoot_3e-3"]
    # Tx FIR strengths giving 13 % and 26 % overshoot at 3e-3 with this calibration.
    lo, hi = (graph(pre=p / 2, post=p, fas={"F4": FA["F4"]})["F4"]["tdecq_db"] for p in (0.0854, 0.200))
    m_lo, m_hi = (s10["F4_th2"][s10["overshoot_pct"].index(x)] for x in (13.0, 26.0))
    print(f"\nV21 F4 at 13 % / 26 % overshoot: Lightstone {lo:.2f} / {hi:.2f} dB, published {m_lo:.2f} / {m_hi:.2f} dB")
    assert lo - hi > 1.5 and m_lo - m_hi < 0.5


def test_v21_example_graph_is_this_calibration(nine_taps):
    """examples/graphs/validation/v21-marvell.json (the editor example, `scripts/v21_marvell.py example`)
    is this calibrated transmitter, and the numbers in its result note are its TDECQs."""
    ex = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/validation/v21-marvell.json").read_text())
    g = ls.Graph(ex).run()
    note = next(n["text"] for n in ex["layout"]["notes"] if n["text"].startswith("## Result"))
    for k in FA:
        t = g.report(k)["tdecq_db"]
        assert t == pytest.approx(nine_taps[k]["tdecq_db"], abs=1e-9), k
        assert f"**{t:.2f}**" in note, k
