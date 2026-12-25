"""Example graphs in examples/graphs/ (links/ and validation/): they run, and the start-page example
(links/100g-sr-lane.json) stays the reference link (the engine's lane preset, as the browser builds
it) plus its analysis nodes."""

import json
from pathlib import Path

import pytest

import lightstone

EXAMPLES = Path(__file__).resolve().parents[2] / "examples" / "graphs"


def load(name):
    return json.loads((EXAMPLES / name).read_text())


def test_start_page_example_is_reference_link_plus_analysis():
    """links/100g-sr-lane.json = Graph.reference() at 8 samples/UI (the browser preset) + `ana` and
    `eye` after the FFE and `tq` at the fiber output. Fails when a default of the reference link
    changes: run scripts/make_examples.py then."""
    ex = load("links/100g-sr-lane.json")
    ref = lightstone.Graph.reference(lane_config={"tx": {"sps": 8}}).config
    extra = {"ana", "eye", "tq"}
    assert ex["settings"] == ref["settings"]
    assert [n for n in ex["nodes"] if n["id"] not in extra] == ref["nodes"]
    wires = lambda g: sorted((w["from"], w["to"]) for w in g["wires"])  # noqa: E731
    assert [w for w in wires(ex) if w[1].split(".")[0] not in extra] == wires(ref)
    assert {n["id"]: n["kind"] for n in ex["nodes"] if n["id"] in extra} == {"ana": "pam4_analyzer", "eye": "eye_diagram", "tq": "tdecq"}
    assert sorted(w for w in wires(ex) if w[1].split(".")[0] in extra) == sorted(
        [("ffe.out", "ana.in"), ("src.out", "ana.ref"), ("ffe.out", "eye.in"), ("src.out", "eye.ref"),
         ("el1.out", "tq.in"), ("src.out", "tq.ref")])


def test_examples_have_notes_with_their_numbers():
    """Every example has text notes; the generated numbers in them are the graph's own results."""
    for p in sorted(EXAMPLES.rglob("*.json")):
        assert json.loads(p.read_text())["layout"].get("notes"), p.name
    ex = load("links/100g-sr-lane.json")
    g = lightstone.Graph(ex).run()
    text = ex["layout"]["notes"][0]["text"]
    assert f"TDECQ {g.report('tq')['tdecq_db']:.2f} dB" in text
    m, e = f"{g.report('ana')['ser']:.1e}".split("e")
    assert f"{m}e{int(e)}" in text


@pytest.mark.parametrize("name", sorted(str(p.relative_to(EXAMPLES)) for p in EXAMPLES.rglob("*.json")))
def test_example_runs_and_channels_meet_kp4(name):
    g = lightstone.Graph.from_json((EXAMPLES / name).read_text()).run()
    kinds = {n["id"]: n["kind"] for n in g.config["nodes"]}
    analyzers = [i for i, k in kinds.items() if k in ("pam4_analyzer", "coherent_receiver", "coherent_dsp")]
    if not analyzers and any(k == "power_meter" for k in kinds.values()) and not any(k == "tdecq" for k in kinds.values()):
        # Power-only examples (fiber launch): every power meter reads light.
        assert all(g.report(i)["average_power"] > 0 for i, k in kinds.items() if k == "power_meter"), name
        return
    if not analyzers:
        # Transmitter-only examples (e.g. the V21 validation graph) measure TDECQ instead.
        tq = [i for i, k in kinds.items() if k == "tdecq"]
        assert tq and all(g.report(i)["tdecq_db"] is not None for i in tq), name
        return
    for a in analyzers:
        assert g.report(a)["ber"] < 2.4e-4, (name, a)


def test_large_seeds_survive_javascript():
    """Seeds above 2^53 are written as strings (JavaScript numbers would round them), and a
    graph gives the same noise realization with the seed as a string or as a number."""
    cfg = lightstone.Graph.reference(lane_config={"tx": {"sps": 8}}).config
    drv = next(n for n in cfg["nodes"] if n["id"] == "drv")
    assert isinstance(drv["params"]["seed"], str) and int(drv["params"]["seed"]) > 2**53
    as_numbers = json.loads(json.dumps(cfg))
    for n in as_numbers["nodes"]:
        for k in ("seed", "noise_seed"):
            if isinstance(n["params"].get(k), str):
                n["params"][k] = int(n["params"][k])
    a = lightstone.Graph(cfg).run().receiver().signal
    b = lightstone.Graph(as_numbers).run().receiver().signal
    assert (a == b).all()
    rounded = json.loads(json.dumps(as_numbers))
    for n in rounded["nodes"]:
        for k in ("seed", "noise_seed"):
            if isinstance(n["params"].get(k), int) and n["params"][k] > 2**53:
                n["params"][k] = int(float(n["params"][k]))  # what JSON.parse did before
    c = lightstone.Graph(rounded).run().receiver().signal
    assert not (a == c).all()


@pytest.mark.parametrize("name", ["links/100g-sr-lane.json", "links/25g-sr-nrz.json", "links/200g-lane-preview.json",
                                  "links/400g-fr4-lane.json", "links/polmux-2x100g.json", "links/mgdm-3x100g-fmf.json", "links/fm-edfa-mgdm.json", "links/edfa-pumps.json", "links/pmd-10km.json", "links/coherent-32gbd.json", "links/nonlinear-80km.json", "links/nonlinear-wdm-3ch.json", "links/dp-qpsk-80km-pmd.json",
                                  "validation/v20-broadcom.json", "validation/v21-marvell.json"])
def test_link_type_examples_document_source_and_validation(name):
    ex = load(name)["layout"]["example"]
    for k in ("label", "note", "describes", "from_standard", "lightstone_defaults", "validated"):
        assert ex.get(k), (name, k)
    if "preview" in name:
        assert "not validated" in ex["label"] and ex["validated"].startswith("No")


def test_tdecq_fiber_emulation_after_a_fiber_warns():
    """Fiber emulation stands for the fiber: on a TDECQ node after a real fiber it counts the
    channel twice, and the node says so; at the transmitter output it does not."""
    g = lightstone.Graph(load("links/100g-sr-lane.json"))
    g.set("tq", fiber_emulation=18e9).run()
    assert any(n == "tq" and "counted twice" in m for n, m in g.warnings())
    assert g.report("tq")["ref_rx_f3db"] == pytest.approx(26.5625e9)
    v = lightstone.Graph(load("validation/v21-marvell.json")).run()
    assert not [w for w in v.warnings() if w[0].startswith("F")]
