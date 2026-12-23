"""V29: fiber launch (docs/model/fiber-launch.md). The closed-form checks (L1-L6) are Rust tests;
here the example graph through Python: aligning the stage raises the power to the expected value,
and the tolerances along and across the beam."""

import json
import math
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/fiber-launch-1550.json").read_text())


def dbm(**fl):
    g = ls.Graph(json.loads(json.dumps(EX)))
    if fl:
        g.set("fl", **fl)
    return 10 * math.log10(g.run().report("pm")["average_power"] / 1e-3)


def test_v29_example_starts_misaligned_and_aligns():
    start = dbm()
    aligned = dbm(x=0.0, y=0.0, z=0.0)
    assert aligned - start > 0.5
    # 10 dBm, 0.2 dB lens, 99 % coupled into G.652, 2 m of fiber.
    assert 9.6 < aligned < 9.9


def test_v29_tolerances():
    best = dbm(x=0.0, z=0.0)
    assert 0.5 < best - dbm(x=2e-6, z=0.0) < 0.7  # Gaussian offset loss
    assert 2.2 < best - dbm(x=0.0, z=100e-6) < 2.7  # focus error over 1.7 Rayleigh ranges
    assert abs(dbm(x=0.0, z=60e-6) - dbm(x=0.0, z=-60e-6)) < 1e-6  # symmetric about the focus
