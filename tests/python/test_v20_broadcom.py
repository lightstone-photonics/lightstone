"""V20: TDECQ against a published measurement (Broadcom, 75 m worst-case OM4).

Source: R. Murty, J. Ingham (Broadcom), "Technical feasibility of 100 Gb/s per lane MMF PMDs
using VCSELs", IEEE 802.3 100GSR Study Group, Jan 2020 (ingham_100GSR_01_0120.pdf).
Slide 4: TDECQ 3.7 dB after 75 m of "worst-case" OM4 (estimated EMB ≈ 4700 MHz·km), PAM-4,
53.125 GBd, PRBS15Q, 853 nm, 0.56 nm RMS, 4th-order Bessel–Thomson reference receiver at
26.6 GHz, 5-tap T-spaced FFE, SER target 4.8e-4. Slide 3: the VCSEL's S21 (digitized here,
`data/broadcom_vcsel_s21.csv`).

Not published: RIN, extinction ratio, jitter, the fiber's index profile and the k factor (MPN).
V20 is therefore a consistency check, not a pass/fail comparison of one number:

1. The VCSEL model: the digitized S21 is fitted by Lightstone's 2nd-order response (and, as
   an alternative, 2nd order × a parasitic pole).
2. The fiber: two OM4-class profiles on either side of the optimum whose computed EMB at
   853 nm with the default launch is 4700 MHz·km.
3. ISI alone (no RIN) gives 2.2–2.5 dB: a lower bound below the measured 3.7 dB.
4. RIN closes the gap. The RIN at which Lightstone gives 3.7 dB (the *implied RIN*) is printed
   for ER 3/4/5 dB; at ER 4 dB it is −139 ± 0.5 dB/Hz for both profiles and both VCSEL models,
   next to Lightstone's default of −140 dB/Hz. The deck states only that low RIN is a target.

`pytest -s tests/python/test_v20_broadcom.py` prints the tables (docs/validation.md, V20).
"""

import math
import warnings
from pathlib import Path

import numpy as np
import pytest
from scipy.optimize import brentq, least_squares

import lightstone as ls

MEASURED_DB = 3.7
WAVELENGTH, WIDTH = 853e-9, 0.56e-9
LENGTH = 75.0
# Index exponents whose EMB at 853 nm (default launch) is 4700 MHz·km (found with brentq).
ALPHA = {"α below": 2.009813, "α above": 2.076290}
# Fits to the digitized S21 (test_v20_s21_fit reproduces them).
FIT2 = dict(fr=22.21e9, z=0.554)
FIT3 = dict(fr=24.01e9, z=0.468, fp=30.9e9)

S21 = np.loadtxt(Path(__file__).parent / "data" / "broadcom_vcsel_s21.csv", delimiter=",", comments="#", skiprows=7)


@ls.component("v20_parasitic_pole", inputs={"in": "drive"}, outputs={"out": "drive"}, linear=True, domain="frequency")
def _pole(f, ctx):
    """1st-order low-pass (parasitic pole of the VCSEL chip), H = 1/(1 + j f/fp)."""
    return 1 / (1 + 1j * f / ctx.params["fp"])


def h2_db(f, fr, z, fp=None):
    h = fr**2 / (fr**2 - f**2 + 2j * z * fr * f)
    if fp is not None:
        h = h / (1 + 1j * f / fp)
    return 20 * np.log10(np.abs(h))


def graph(alpha, rin=-140.0, er=4.0, rin_on=True, vcsel=FIT2, length=LENGTH):
    g = ls.Graph.reference(lane_config={"tx": {"sps": 8}, "rx": {"ffe_taps": 0}})
    g.settings["pattern_length"] = 32767
    g.set("src", pattern="prbs15q")
    g.set("vcsel", er_db=er, rin_enabled=rin_on,
          vcsel={"wavelength": WAVELENGTH, "spectral_width_rms": WIDTH, "resonance_freq": vcsel["fr"],
                 "damping": vcsel["z"], "rin_db_hz": rin})
    if "fp" in vcsel:
        g.insert("vcsel", "pp", "v20_parasitic_pole", fp=vcsel["fp"])
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # preset → custom fiber
        g.set("el1", profile={"kind": "graded", "alpha": alpha}, length=length, grid_points_per_radius=300)
    return g


def tdecq(g):
    g.add("tq", "tdecq").wire("el1", "tq").wire("src", "tq.ref")
    g.run()
    return g.report("tq")


def implied_rin(alpha, er=4.0, vcsel=FIT2):
    """RIN [dB/Hz] at which TDECQ = 3.7 dB (a closed eye counts as above)."""
    f = lambda r: (tdecq(graph(alpha, rin=r, er=er, vcsel=vcsel))["tdecq_db"] or 99.0) - MEASURED_DB
    return brentq(f, -146.0, -134.0, xtol=0.05)


def test_v20_s21_fit():
    """The digitized S21 is fitted by the VCSEL's 2nd-order response (0–30 GHz, rms < 0.25 dB)
    and better by 2nd order × parasitic pole (rms < 0.1 dB); the parameters used below."""
    f, y = S21[:, 0] * 1e9, S21[:, 1]
    r2 = least_squares(lambda p: h2_db(f, p[0] * 1e9, p[1]) - y, [20, 0.7])
    r3 = least_squares(lambda p: h2_db(f, p[0] * 1e9, p[1], p[2] * 1e9) - y, [22, 0.6, 30])
    rms2, rms3 = (math.sqrt(np.mean(r.fun**2)) for r in (r2, r3))
    f3 = brentq(lambda x: h2_db(x, *(r2.x * [1e9, 1])) + 3, 1e9, 60e9)
    print(f"\nV20 S21 fit: 2nd order fr {r2.x[0]:.2f} GHz, ζ {r2.x[1]:.3f}, rms {rms2:.3f} dB, f3dB {f3 / 1e9:.1f} GHz;"
          f" + pole fr {r3.x[0]:.2f} GHz, ζ {r3.x[1]:.3f}, fp {r3.x[2]:.1f} GHz, rms {rms3:.3f} dB")
    assert r2.x[0] * 1e9 == pytest.approx(FIT2["fr"], rel=0.01) and r2.x[1] == pytest.approx(FIT2["z"], rel=0.02)
    assert r3.x[0] * 1e9 == pytest.approx(FIT3["fr"], rel=0.01) and r3.x[1] == pytest.approx(FIT3["z"], rel=0.02)
    assert r3.x[2] * 1e9 == pytest.approx(FIT3["fp"], rel=0.03)
    assert rms2 < 0.25 and rms3 < 0.1


@pytest.mark.parametrize("profile", ALPHA)
def test_v20_fiber_emb(profile):
    g = graph(ALPHA[profile], rin_on=False)
    g.run()
    emb = g.report("el1")["emb_length"] / 1e9
    print(f"\nV20 {profile}: α {ALPHA[profile]}, EMB {emb:.0f} MHz·km at 853 nm")
    assert emb == pytest.approx(4700, rel=0.01)


def test_v20_isi_lower_bound():
    """Without RIN the link's TDECQ is 1.0–1.6 dB below the measurement, for both profiles and
    both VCSEL fits; back-to-back it is about 1.2 dB."""
    print("\nV20 no RIN       2nd order   2nd order + pole")
    for name, a in ALPHA.items():
        t2 = tdecq(graph(a, rin_on=False))["tdecq_db"]
        t3 = tdecq(graph(a, rin_on=False, vcsel=FIT3))["tdecq_db"]
        print(f"    {name:7s} 75 m   {t2:9.2f}   {t3:16.2f} dB")
        for t in (t2, t3):
            assert 2.0 < t < MEASURED_DB - 1.0
    b2b = tdecq(graph(ALPHA["α below"], rin_on=False, length=0.5))["tdecq_db"]
    print(f"    back-to-back {b2b:.2f} dB")
    assert 1.0 < b2b < 1.4


def test_v20_implied_rin():
    """RIN at which Lightstone gives the measured 3.7 dB. At ER 4 dB: −139 ± 0.5 dB/Hz for both
    profiles and VCSEL fits. ER is not published; lower ER needs lower RIN (RIN ∝ P²)."""
    print("\nV20 implied RIN [dB/Hz] for TDECQ 3.7 dB")
    at4 = []
    for name, a in ALPHA.items():
        row = {er: implied_rin(a, er=er) for er in (3.0, 4.0, 5.0)}
        p = implied_rin(a, vcsel=FIT3)
        at4 += [row[4.0], p]
        print(f"    {name:7s}  ER 3 dB {row[3.0]:7.1f}   ER 4 dB {row[4.0]:7.1f}   ER 5 dB {row[5.0]:7.1f}   ER 4 dB, + pole {p:7.1f}")
        assert row[3.0] < row[4.0] < row[5.0]
    assert all(-139.5 <= r <= -138.5 for r in at4), at4
    # Lightstone's default RIN (−140 dB/Hz) at ER 4 dB: 0.4–0.6 dB below the measurement.
    t = [tdecq(graph(a))["tdecq_db"] for a in ALPHA.values()]
    print(f"    TDECQ at the default RIN −140 dB/Hz, ER 4 dB: {t[0]:.2f} / {t[1]:.2f} dB")
    assert all(MEASURED_DB - 0.7 < x < MEASURED_DB - 0.3 for x in t)


def test_v20_example_graph():
    """examples/graphs/validation/v20-broadcom.json (`scripts/v20_broadcom.py`): the V20 link at the
    implied RIN gives the measured 3.7 dB, and its result note quotes the graph's own numbers."""
    import json

    ex = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/validation/v20-broadcom.json").read_text())
    g = ls.Graph(ex).run()
    t = g.report("tq")["tdecq_db"]
    assert t == pytest.approx(MEASURED_DB, abs=0.05)
    assert f"**{t:.2f} dB**" in ex["layout"]["notes"][1]["text"]
    assert t == pytest.approx(tdecq(graph(ALPHA["α below"], rin=-138.6))["tdecq_db"], abs=1e-6)
