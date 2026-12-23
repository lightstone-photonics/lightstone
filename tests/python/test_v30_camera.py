"""V30: camera at a fiber's end face (docs/model/camera.md). The closed-form checks (C1-C4) are
Rust tests; here the example graph through Python: a smooth single-mode spot of the mode field
diameter, speckle behind the multimode fiber, and the image power equal to the power meter's."""

import json
from pathlib import Path

import lightstone as ls

EX = json.loads((Path(__file__).resolve().parents[2] / "examples/graphs/links/fiber-launch-1550.json").read_text())


def run(**cam_mm):
    g = ls.Graph(json.loads(json.dumps(EX)))
    if cam_mm:
        g.set("cam_mm", **cam_mm)
    return g.run()


def test_v30_single_mode_spot_and_multimode_speckle():
    r = run()
    sm, mm = r.report("cam"), r.report("cam_mm")
    # G.652 at 1550 nm: mode field diameter about 10.4 µm (Gaussian fit), D4σ slightly larger.
    assert 10.5e-6 < sm["d4sigma"][0] < 11.6e-6
    assert sm["speckle_contrast"] < 0.05
    assert mm["speckle_contrast"] > 0.3
    assert mm["d4sigma"][0] > 2 * sm["d4sigma"][0]
    assert len(sm["image"]) == sm["pixels"] ** 2
    # The example's 60 dB ND filter keeps both images below saturation.
    assert sm["saturated_pixels"] == 0 and mm["saturated_pixels"] == 0
    for cam, pm in (("cam", "pm"), ("cam_mm", "pm_mm")):
        p = r.report(pm)["average_power"]
        assert abs(r.report(cam)["power"] / p - 1) < 0.02, cam


def test_v30_polarizer_and_seed():
    a = run().report("cam_mm")
    pol = run(polarizer=True).report("cam_mm")
    other = run(seed=99).report("cam_mm")
    # One polarization: half the power, higher contrast (fully developed: about √2 times).
    assert abs(pol["power"] / a["power"] - 0.5) < 0.01
    assert pol["speckle_contrast"] > 1.15 * a["speckle_contrast"]
    # Another fiber realization: another pattern with the same power (the modes are orthogonal).
    assert other["image"] != a["image"]
    assert abs(other["power"] / a["power"] - 1) < 0.01


def test_v30_speckle_movie():
    r = run()
    mm, sm = r.report("cam_mm"), r.report("cam")
    # The example's multimode camera: 16 frames, the fiber stretched by 200 µε: the pattern moves.
    assert len(mm["movie"]) == 15 and all(len(f) == mm["pixels"] ** 2 for f in mm["movie"])
    assert mm["frame_correlation"] < 0.8
    assert sm["movie"] == []
    # Without strain the movie stands still.
    still = run(strain=0.0).report("cam_mm")
    assert still["frame_correlation"] > 0.999999
