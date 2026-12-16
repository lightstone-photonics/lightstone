"""V24: polarization optics and polarization multiplexing (docs/model/polarizer.md, waveplate.md,
pbs.md, pbc.md, poincare-analyzer.md). The exact checks (P1–P4, crosstalk sin²φ sample by
sample) are Rust tests (`graph_tests.rs`, `polarization`); here the same through Python on the
polmux example: the SER of both channels against the misalignment of the polarization
controller, and the Poincaré analyzer's states."""

import json
import math
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/polmux-2x100g.json").read_text())


def run(rotation_deg=None, fiber_rotation=None):
    g = ls.Graph(json.loads(json.dumps(EX)))
    if rotation_deg is not None:
        g.set("pc", angle=math.radians(rotation_deg) / 2)  # a half-wave plate rotates by twice its angle
    if fiber_rotation is not None:
        g.set("fib", rotation={"seed": fiber_rotation})
    return g.run()


def test_v24_example_numbers():
    g = ls.Graph(EX).run()
    text = EX["layout"]["notes"][0]["text"]
    assert "misaligned by 8°" in text and "1.9 %" in text
    tx = g.report("poi_tx")
    s = [c["stokes"] for c in tx["contributions"]]
    assert abs(s[0][0] - 1) < 1e-9 and abs(s[1][0] + 1) < 1e-9  # X and Y on the s1 axis
    assert tx["dop"] < 0.01  # equal powers
    assert all(g.report(f"ana{i}")["ser"] < 1e-12 for i in (1, 2))


def test_v24_ser_vs_misalignment():
    print("\nV24 polmux: SER of channel X / Y vs. rotation before the PBS")
    ser = {}
    for deg in (0, 8, 20, 30, 45):
        g = run(deg)
        ser[deg] = [g.report(f"ana{i}")["ser"] for i in (1, 2)]
        print(f"     {deg:2d}°  crosstalk {100 * math.sin(math.radians(deg)) ** 2:5.1f} %   SER {ser[deg][0]:.1e} / {ser[deg][1]:.1e}")
    assert ser[0][0] < 1e-12 and ser[45][0] > 0.3
    assert ser[20][0] < ser[30][0] < ser[45][0]


def test_v24_fiber_rotation_moves_states_unitarily():
    a, b = run(fiber_rotation=None).report("poi_rx"), run(fiber_rotation=7).report("poi_rx")
    for c in b["contributions"]:
        assert abs(math.dist(c["stokes"], (0, 0, 0)) - 1) < 1e-9  # still fully polarized
    sa, sb = (x["contributions"][0]["stokes"] for x in (a, b))
    assert math.dist(sa, sb) > 0.1
    # The two channels stay orthogonal (antipodal on the sphere).
    s1, s2 = (c["stokes"] for c in b["contributions"])
    assert math.dist(s1, [-x for x in s2]) < 1e-9
