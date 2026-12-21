"""V28: coherent transmission, single polarization (docs/model/coherent-receiver.md). The closed-form
checks (C0-C3) are Rust tests (`graph_tests.rs`, `coherent`); here BER against OSNR for QPSK and
16-QAM through Python, against the theory for Gaussian noise, on the example link."""

import json
import math
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/coherent-32gbd.json").read_text())


def run(fmt="qpsk", extra=0.0, **rx):
    g = ls.Graph(json.loads(json.dumps(EX)))
    g.set("src", format=fmt)
    g.set("att", loss_db=extra)
    if rx:
        g.set("rx", **rx)
    return g.run().report("rx")


def test_v28_example_numbers():
    r = run()
    assert r["ber"] == 0 and r["snr_db"] > 20
    assert abs(r["cd_compensated_ps_nm"] - 92 / 4 * (1550e-9 - 1310e-9 ** 4 / 1550e-9 ** 3) * 80e3 * 1e3) < 1


def test_v28_ber_vs_osnr():
    print("\nV28 coherent, 32 GBd: OSNR / SNR / BER counted / BER from SNR")
    q = lambda x: 0.5 * math.erfc(x / math.sqrt(2))  # noqa: E731
    for fmt, losses in (("qpsk", (20, 24, 27)), ("16qam", (12, 16, 19))):
        prev = 0.0
        for loss in losses:
            r = run(fmt, loss)
            snr = 10 ** (r["snr_db"] / 10)
            theory = q(math.sqrt(snr)) if fmt == "qpsk" else (
                0.75 * q(math.sqrt(snr / 5)) + 0.5 * q(3 * math.sqrt(snr / 5)) - 0.25 * q(5 * math.sqrt(snr / 5)))
            print(f"     {fmt:5}  OSNR {r['osnr_db']:5.1f} dB  SNR {r['snr_db']:5.2f} dB  BER {r['ber']:.2e}  from SNR {theory:.2e}")
            assert abs(theory - r["ber_from_snr"]) < 1e-12 + 1e-9 * theory
            assert r["ber"] >= prev
            prev = r["ber"]
        assert prev > 1e-4  # the last point is noise-limited


def test_v28_16qam_needs_more_osnr_than_qpsk():
    a, b = run("qpsk", 19.0), run("16qam", 19.0)
    assert abs(a["osnr_db"] - b["osnr_db"]) < 0.01
    assert b["ber"] > 100 * max(a["ber"], 1e-7)


PARTS = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/coherent-parts-32gbd.json").read_text())


def test_v28_parts_example():
    """The parts example: front-end report, DSP result, and the DAC's RRC drive spectrum."""
    r = ls.Graph(json.loads(json.dumps(PARTS))).run()
    dsp, fe = r.report("dsp"), r.report("fe")
    assert dsp["ber"] == 0 and dsp["snr_db"] > 25
    assert abs(dsp["osnr_db"] - fe["osnr_db"]) < 1e-9
    assert abs(dsp["received_power_dbm"] - fe["received_power_dbm"]) < 1e-9
    assert abs(dsp["cd_compensated_ps_nm"] - fe["dl_ps_nm"]) < 1e-9


def test_v28_parts_lo_polarization_and_offset():
    g = ls.Graph(json.loads(json.dumps(PARTS)))
    g.set("lo", frequency_offset=1e9)
    d = g.run().report("dsp")
    assert abs(d["frequency_offset_estimate"] + 1e9) < 5e6 and d["ber"] == 0
    g = ls.Graph(json.loads(json.dumps(PARTS)))
    g.set("lo", stokes=[1, -1, 0, 0])  # orthogonal to the signal: nothing to detect
    fe = g.run().report("fe")
    assert fe["power_along_lo_dbm"] < -60 and fe["received_power_dbm"] > 0
