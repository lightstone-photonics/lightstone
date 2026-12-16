"""V23: single-mode IM/DD at the field level (option B) and the error of the small-signal model.

At `settings.level = "field"` a chirped narrow-linewidth source (EML) is propagated as a complex
envelope E = √P·exp(j α/2 · ln P) through the fiber's dispersion, Ẽ_out = Ẽ·exp(jπλ²f²DL/c), and
detected as |E_out|² (docs/model/smf.md, `eq:smf-field`). The `power` level uses the small-signal
transfer cos θ − α sin θ (option A, V22). Noise is linearized around the signal in both.

1. V23b: the detected power equals an independent NumPy implementation of the field model
   (from the transmitted power waveform) to rounding.
2. V23c: TDECQ of the 400GBASE-FR4 lane with both models: the small-signal error is small at
   2 km in the O-band and grows with dispersion and chirp (10 km). Printed as a table.
(V23a, the small-signal limit, is a Rust test: `graph_tests.rs`, `single_mode`.)
"""

import json
from pathlib import Path

import numpy as np
import pytest

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/400g-fr4-lane.json").read_text())
C0 = 299792458.0
IEEE_MIN = {"zero_dispersion_wavelength": 1324e-9, "dispersion_slope": 92.0}


def fr4(level, alpha=0.0, length=2000.0, er=5.0, lam=1271e-9, rin=True, linewidth=2e6):
    g = ls.Graph(json.loads(json.dumps(EX)))
    g.settings["level"] = level
    g.set("eml", er_db=er, rin_enabled=rin,
          eml={**g.params("eml")["eml"], "wavelength": lam, "chirp_alpha": alpha, "linewidth": linewidth})
    g.set("el1", length=length)
    return g.run()


def test_v23b_field_model_matches_numpy():
    alpha, length, lam = 1.5, 10e3, 1271e-9
    # Linewidth 0: no spectral broadening term, only the field propagation.
    g = fr4("field", alpha, length, rin=False, linewidth=0.0)
    p = np.asarray(g.report("eml")["power"])
    det = g.report("pin")
    t = det["channels"][0]["transmission"]
    fs = g.settings["baud"] * g.settings["sps"]
    f = np.fft.fftfreq(p.size, 1 / fs)
    dl = IEEE_MIN["dispersion_slope"] / 4 * (lam - IEEE_MIN["zero_dispersion_wavelength"] ** 4 / lam ** 3) * length
    floor = 1e-9 * p.max()
    e = np.sqrt(np.maximum(p, 0)) * np.exp(1j * alpha / 2 * np.log(np.maximum(p, floor)))
    ref = t * np.abs(np.fft.ifft(np.fft.fft(e) * np.exp(1j * np.pi * lam**2 * f**2 * dl / C0))) ** 2
    got = np.asarray(det["p_det"])
    err = np.max(np.abs(got - ref)) / ref.max()
    print(f"\nV23b field model vs NumPy: max |Δ| / P_max = {err:.1e}")
    assert err < 1e-9


CASES = [(2000.0, 5.0), (10000.0, 5.0), (10000.0, 8.0), (20000.0, 5.0)]


@pytest.fixture(scope="module")
def error_map():
    rows = {}
    for length, er in CASES:
        for alpha in (-0.5, 0.0, 1.0, 2.0):
            a = fr4("power", alpha, length, er=er).report("tq")["tdecq_db"]
            b = fr4("field", alpha, length, er=er).report("tq")["tdecq_db"]
            rows[(length, er, alpha)] = (a, b)
    return rows


def test_v23c_small_signal_error_on_tdecq(error_map):
    fmt = lambda v: "closed" if v is None else f"{v:5.2f}"  # noqa: E731
    print("\nV23c FR4 lane, 1271 nm, 802.3 worst-case λ0: TDECQ [dB], small-signal (A) / field (B)")
    print("     length  D·L [ps/nm]  ER    " + "   ".join(f"α {a:+.1f}      " for a in (-0.5, 0.0, 1.0, 2.0)))
    for length, er in CASES:
        cells = [f"{fmt(error_map[(length, er, al)][0])} / {fmt(error_map[(length, er, al)][1])}" for al in (-0.5, 0.0, 1.0, 2.0)]
        print(f"     {length / 1e3:4.0f} km  {-10.4 * length / 2000:7.0f}     {er:.0f} dB  " + "   ".join(cells))
    # 2 km (the FR reach): both models agree within 0.05 dB for every chirp.
    for al in (-0.5, 0.0, 1.0, 2.0):
        a, b = error_map[(2000.0, 5.0, al)]
        assert abs(a - b) < 0.05, al
    # Without chirp the small-signal model stays within 0.05 dB up to 10 km.
    for er in (5.0, 8.0):
        a, b = error_map[(10000.0, er, 0.0)]
        assert abs(a - b) < 0.05
    # Strong chirp with long fiber: the small-signal model fails (too optimistic by > 1 dB).
    a, b = error_map[(20000.0, 5.0, 2.0)]
    assert b - a > 1.0
