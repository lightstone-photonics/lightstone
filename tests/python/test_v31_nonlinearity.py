"""V31: Kerr nonlinearity of single-mode fiber (docs/model/smf.md). The closed-form checks
(N1-N7) are Rust tests; here the example graph through Python: switching the nonlinearity on
costs SNR at high launch power, nothing at low power, and the SNR has an optimum launch power."""

import json
import math
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/nonlinear-80km.json").read_text())


def run(p_dbm=None, nonlinear=True):
    g = ls.Graph(json.loads(json.dumps(EX)))
    if p_dbm is not None:
        g.set("tx", p_avg_dbm=p_dbm)
    g.set("fib", nonlinear=nonlinear)
    return g.run()


def test_v31_switch_and_report():
    on, off = run(), run(nonlinear=False)
    assert off.report("rx")["snr_db"] - on.report("rx")["snr_db"] > 5.0
    nl = on.report("fib")["nonlinear"]
    assert 1.0 < nl["gamma_per_w_km"] < 1.6
    s = nl["sources"][0]
    leff = (1 - math.exp(-0.2 * math.log(10) / 10 * 80)) / (0.2 * math.log(10) / 10)  # km
    assert abs(s["phi_nl_mean"] / (8 / 9 * nl["gamma_per_w_km"] * s["launch_power"] * leff) - 1) < 1e-6
    assert "nonlinear" not in off.report("fib") or off.report("fib")["nonlinear"] is None


def test_v31_optimum_launch_power():
    snr = {p: run(p).report("rx")["snr_db"] for p in (-4, 0, 4, 8)}
    assert abs(snr[-4] - run(-4, nonlinear=False).report("rx")["snr_db"]) < 0.3
    best = max(snr, key=snr.get)
    assert best in (0, 4) and snr[8] < snr[best] - 3.0


WDM = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/nonlinear-wdm-3ch.json").read_text())


def test_v31_wdm_neighbours_cost_snr():
    def snr(side=None):
        g = ls.Graph(json.loads(json.dumps(WDM)))
        if side is not None:
            g.set("tx0", p_avg_dbm=side)
            g.set("tx2", p_avg_dbm=side)
        r = g.run()
        return r.report("rx")["snr_db"], r.report("fib")["nonlinear"]
    wdm, nl = snr()
    alone, _ = snr(-40.0)
    assert wdm < alone - 0.7
    assert nl["sources"][0]["joint"]["channels"] == 3
