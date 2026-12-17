"""V26: erbium-doped fiber amplifier (docs/model/edfa.md). The closed-form checks (E1–E5) are Rust
tests (`graph_tests.rs`, `edfa`); here the amplifier through Python: gain saturation and noise
figure of a single-mode EDFA, and the differential modal gain of a few-mode EDFA against the pump
mode, on the example graph."""

import json
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/fm-edfa-mgdm.json").read_text())


def single_mode(dbm, **amp):
    g = ls.Graph(settings={"sps": 8})
    g.add("s", "prbs13q").add("d", "driver").add("e", "eml", p_avg_dbm=dbm, eml={"wavelength": 1550e-9})
    g.add("pig", "smf", length=1.0).add("amp", "edfa", **amp)
    g.add("pin", "pin", responsivity=1.0, responsivity_wavelength=1550e-9)
    return g.chain("s", "d", "e", "pig", "amp", "pin").run().report("amp")


def test_v26_single_mode_saturation_and_nf():
    print("\nV26 single-mode EDFA (10 m, 100 mW at 980 nm): input / gain / NF")
    prev = None
    for dbm in (-30, -20, -10, 0, 5):
        c = single_mode(dbm)["channels"][0]
        print(f"     {dbm:4d} dBm  {c['gain_db']:6.2f} dB  NF {c['nf_db']:.2f} dB")
        assert 3.0 < c["nf_db"] < 6.0
        if prev is not None:
            assert c["gain_db"] < prev + 1e-9  # saturation: gain falls with input power
        prev = c["gain_db"]
    # Output power cannot exceed the pump power converted at the quantum ratio λp/λs.
    r = single_mode(5, pump_power=0.1)
    out = r["channels"][0]["output_power"]
    assert out < 0.1 * 980 / 1550


def run(amp):
    g = ls.Graph(json.loads(json.dumps(EX)))
    g.set("amp", **amp)
    r = g.run()
    return r, [r.report(f"ana{i}")["ser"] for i in range(3)]


def test_v26_few_mode_gain_vs_pump_mode():
    r, ser = run({})
    clad = r.report("amp")
    assert clad["gain_spread_db"] < 1.5 and max(ser) < 1e-4
    r, ser = run({"cladding_pump": False, "pump_power": 0.3})
    core = r.report("amp")
    g = {x["group"]: x["gain_db"] for x in core["groups"]}
    assert g[1] > g[2] > g[3]  # LP01 pump: the lowest group gains most
    assert core["gain_spread_db"] > 10.0
    assert ser[2] > ser[0]
