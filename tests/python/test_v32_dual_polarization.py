"""V32: dual-polarization coherent transmission with a 2×2 MIMO equalizer
(docs/model/coherent-receiver.md). The closed-form checks (D1-D6, X4) are Rust tests; here the
example graph through Python: both polarizations error-free after rotation and PMD, the MIMO
converges, and fewer taps cannot undo the PMD."""

import json
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/dp-qpsk-80km-pmd.json").read_text())


def run(**rx):
    g = ls.Graph(json.loads(json.dumps(EX)))
    if rx:
        g.set("rx", **rx)
    return g.run().report("rx")


def test_v32_example_unmixes_both_polarizations():
    r = run()
    assert r["polarizations"] == 2 and r["format"] == "DP-QPSK"
    assert r["ber"] == 0.0 and all(p["ber"] == 0.0 for p in r["per_polarization"])
    c = r["mimo"]["convergence_db"]
    assert c[0] > c[-1] + 10.0
    assert len(r["density_y"]) == len(r["density"])


def test_v32_taps_matter_with_pmd():
    assert run(mimo_taps=1)["snr_db"] < run()["snr_db"] - 5.0


def test_v32_switched_off_is_single_polarization():
    g = ls.Graph(json.loads(json.dumps(EX)))
    g.set("src", dual_polarization=False)
    r = g.run().report("rx")
    assert r.get("polarizations") is None and r["format"] == "QPSK"
