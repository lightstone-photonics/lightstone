"""V25: mode-group division multiplexing over few-mode fiber (docs/model/fmf.md, mode-mux.md,
mode-demux.md). The exact checks (M1–M3) are Rust tests (`graph_tests.rs`, `sdm`); here the same
physics through Python on the example: crosstalk between channels and the SER against the
multiplexer crosstalk and the fiber coupling."""

import json
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/mgdm-3x100g-fmf.json").read_text())


def run(**changes):
    g = ls.Graph(json.loads(json.dumps(EX)))
    for node, params in changes.items():
        g.set(node, **params)
    return g.run()


def ser(r):
    return [r.report(f"ana{i}")["ser"] for i in range(3)]


def test_v25_example_numbers():
    r = run()
    assert all(x < 1e-15 for x in ser(r))
    text = EX["layout"]["notes"][0]["text"]
    assert "mode groups" in text.lower() or "mode group" in text.lower()


def test_v25_ser_vs_mux_crosstalk():
    print("\nV25 MGDM: SER of channels 0 / 1 / 2 vs. (de)multiplexer crosstalk")
    res = {}
    for xt in (-20.0, -15.0, -12.0, -10.0):
        r = run(mux={"crosstalk_db": xt}, demux={"crosstalk_db": xt})
        res[xt] = ser(r)
        print(f"     {xt:5.1f} dB  SER {res[xt][0]:.1e} / {res[xt][1]:.1e} / {res[xt][2]:.1e}")
    # The middle channel (two neighbouring groups) is the worst; more crosstalk, more errors.
    for xt in (-15.0, -12.0, -10.0):
        assert res[xt][1] >= max(res[xt][0], res[xt][2])
    assert res[-20.0][1] < res[-15.0][1] < res[-12.0][1] < res[-10.0][1]


def test_v25_fiber_coupling_and_length():
    base = ser(run())
    longer = ser(run(fib={"length": 10000.0, "crosstalk_db_per_km": -22.0}))
    assert longer[1] > base[1]
    # Too much coupling for the first-order model: the engine refuses.
    try:
        run(fib={"length": 40000.0, "crosstalk_db_per_km": -10.0})
    except Exception as e:  # noqa: BLE001
        assert "first-order" in str(e)
    else:
        raise AssertionError("expected an error for 400 % coupling")
