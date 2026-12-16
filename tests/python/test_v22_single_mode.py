"""V22: single-mode IM/DD at the power level (docs/validation.md, V22; docs/model/eml.md, smf.md).

V22a (802.3 dispersion limits) and V22b (exact chirp–dispersion transfer) are Rust tests
(`graph_tests.rs`, `single_mode`). Here: the same physics through Python, and the expected
qualitative behaviour of TDECQ on the 400GBASE-FR4 example (V22c, first part):

- below λ₀ (negative dispersion) a positive chirp α compresses pulses and lowers TDECQ, a
  negative α raises it; above λ₀ the signs swap;
- with α = 0 the 2 km O-band dispersion costs little (< 0.1 dB) at 53 GBd;
- the solver's G.652 dispersion lies between the two 802.3 worst cases.
"""

import json
import math
from pathlib import Path

import pytest

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/400g-fr4-lane.json").read_text())
IEEE_MIN = {"zero_dispersion_wavelength": 1324e-9, "dispersion_slope": 92.0}
IEEE_MAX = {"zero_dispersion_wavelength": 1300e-9, "dispersion_slope": 92.0}


def fr4(alpha=0.0, lam=1271e-9, disp=IEEE_MIN, length=2000.0):
    g = ls.Graph(json.loads(json.dumps(EX)))
    g.settings["level"] = "power"  # option A, the small-signal model (V23 compares with the field level)
    g.set("eml", eml={**g.params("eml")["eml"], "wavelength": lam, "chirp_alpha": alpha})
    p = {"length": length}
    if disp:
        p["dispersion"] = disp
    g.replace("el1", "smf", **p)
    return g.run()


def tdecq(g):
    return g.report("tq")["tdecq_db"]


@pytest.fixture(scope="module")
def b2b():
    return tdecq(fr4(length=0.0))


def test_v22_example_numbers():
    g = ls.Graph(EX).run()  # at the example's own level (field)
    t = tdecq(g)
    assert f"TDECQ **{t:.2f} dB**" in EX["layout"]["notes"][0]["text"]
    assert "-10.4 ps/nm" in EX["layout"]["notes"][0]["text"].replace("−", "-")
    assert g.report("el1")["modes"] == 1 and g.report("el1")["guided_fraction"] > 0.98


def test_v22c_chirp_sign_and_dispersion_sign(b2b):
    rows = {}
    for lam, disp in ((1271e-9, IEEE_MIN), (1331e-9, IEEE_MAX)):
        rows[lam] = {a: tdecq(fr4(a, lam, disp)) for a in (-1.0, 0.0, 1.0)}
    print(f"\nV22c FR4 TDECQ [dB], back-to-back {b2b:.2f}")
    for lam, r in rows.items():
        print(f"     {lam * 1e9:.0f} nm: " + "  ".join(f"α {a:+.0f}: {v:.2f}" for a, v in r.items()))
    neg, pos = rows[1271e-9], rows[1331e-9]
    assert neg[1.0] < neg[0.0] < neg[-1.0], neg  # D < 0: positive chirp helps
    assert pos[-1.0] < pos[0.0] < pos[1.0], pos  # D > 0: negative chirp helps
    assert abs(neg[0.0] - b2b) < 0.1 and abs(pos[0.0] - b2b) < 0.1


def test_v22_solver_dispersion_between_ieee_worst_cases():
    f = {"profile": {"kind": "step"}, "core_radius": 4.1e-6, "na": 0.115, "grid_points_per_radius": 300, "domain_factor": 5.0}
    for lam in (1271e-9, 1291e-9, 1311e-9, 1331e-9):
        d = ls.solve_modes(f, lam)["modes"][0]["chromatic_slope"]
        lo = 92.0 / 4 * (lam - 1324e-9 ** 4 / lam ** 3)
        hi = 92.0 / 4 * (lam - 1300e-9 ** 4 / lam ** 3)
        print(f"\nV22 {lam * 1e9:.0f} nm: D solver {d * 1e6:+.2f}, 802.3 {lo * 1e6:+.2f} … {hi * 1e6:+.2f} ps/(nm·km)")
        assert lo <= d <= hi
