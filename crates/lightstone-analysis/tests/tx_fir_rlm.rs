//! Transmitter pre-emphasis (`tx_fir`) and level mismatch (`rlm`) of the driver, seen by the
//! TDECQ node: R_LM as configured, settled levels unchanged by the FIR, overshoot growing with
//! pre-emphasis, and the TDECQ node's options (fiber emulation, precursors, threshold
//! adjustment) reachable from the graph (docs/model/driver.md, docs/model/tdecq.md).

use lightstone_analysis::nodes;
use lightstone_core::component::Report;
use lightstone_core::graph::GraphEngine;
use lightstone_core::signal::{Level, Resolution};
use lightstone_core::system::{lane_graph, Element, LaneConfig};
use serde_json::{json, Value};

/// Back-to-back lane (no fiber length), RIN off, TDECQ on the connector output.
fn run(driver: Value, tq: Value) -> Value {
    let mut l = LaneConfig::default();
    l.tx.sps = 8;
    l.rx.rin_noise = false;
    for e in l.elements.iter_mut() {
        if let Element::Fiber(f) = e {
            f.length = 1.0;
        }
    }
    let mut g = lane_graph(&l, Resolution::ModeGroup, Level::Power);
    for n in g.nodes.iter_mut() {
        if n.id == "drv" {
            for (k, v) in driver.as_object().unwrap() {
                n.params[k] = v.clone();
            }
        }
    }
    g.node("tq", "tdecq", tq)
        .wire("el1.out", "tq.in")
        .wire("src.out", "tq.ref");
    let mut e = GraphEngine::with_registry(g, nodes::registry());
    e.run().unwrap();
    match e.report("tq") {
        Some(Report::Data { value, .. }) => value.as_ref().clone(),
        r => panic!("no TDECQ report: {r:?}"),
    }
}

fn f(v: &Value, path: &[&str]) -> f64 {
    path.iter()
        .fold(v, |v, k| &v[*k])
        .as_f64()
        .unwrap_or_else(|| panic!("{path:?} in {v}"))
}

#[test]
fn rlm_is_measured_as_configured() {
    for rlm in [1.0, 0.9, 0.8] {
        let v = run(json!({ "rlm": rlm }), json!({}));
        let got = f(&v, &["amplitude", "rlm"]);
        println!("driver rlm {rlm}: measured R_LM {got:.4}");
        assert!((got - rlm).abs() < 0.01, "rlm {rlm}: {got}");
    }
}

#[test]
fn pre_emphasis_raises_overshoot_keeps_settled_levels() {
    let plain = run(json!({}), json!({}));
    let mut last = plain["amplitude"]["overshoot"][1].as_f64().unwrap();
    // OMA is measured on long runs (settled levels): the Σc = 1 normalization keeps it.
    let oma0 = f(&plain, &["oma_outer"]);
    for post in [-0.05, -0.1, -0.2] {
        let v = run(json!({ "tx_fir": [0.0, 1.0, post] }), json!({}));
        let os = v["amplitude"]["overshoot"][1].as_f64().unwrap();
        let oma = f(&v, &["oma_outer"]);
        println!(
            "post-cursor {post}: overshoot (3e-3) {:.1} %, OMA {:.4} mW (plain {:.4})",
            100.0 * os,
            oma * 1e3,
            oma0 * 1e3
        );
        assert!(os > last, "{os} <= {last}");
        assert!((oma / oma0 - 1.0).abs() < 0.01, "OMA {oma} vs {oma0}");
        last = os;
    }
    // A single tap is no FIR at all.
    let one = run(json!({ "tx_fir": [2.0] }), json!({}));
    assert!((f(&one, &["tdecq_db"]) - f(&plain, &["tdecq_db"])).abs() < 1e-9);
}

#[test]
fn tdecq_node_options_from_the_graph() {
    let base = f(&run(json!({}), json!({})), &["tdecq_db"]);
    let emu = f(
        &run(json!({}), json!({ "fiber_emulation": 18.0e9 })),
        &["tdecq_db"],
    );
    let nine = run(
        json!({}),
        json!({ "fiber_emulation": 18.0e9, "ffe_taps": 9, "precursors": 3, "threshold_adjust": 0.02 }),
    );
    println!(
        "TDECQ b2b {base:.3}, with 18 GHz fiber emulation {emu:.3}, 9 taps/3 pre/2 % {:.3} dB",
        f(&nine, &["tdecq_db"])
    );
    assert!(emu > base + 0.3);
    assert!(f(&nine, &["tdecq_db"]) <= emu + 1e-9);
    assert_eq!(nine["taps"].as_array().unwrap().len(), 9);
}

#[test]
fn invalid_parameters_are_rejected() {
    let reg = nodes::registry();
    let try_driver = |p: Value| {
        let mut l = LaneConfig::default();
        l.tx.sps = 8;
        let mut g = lane_graph(&l, Resolution::ModeGroup, Level::Power);
        for n in g.nodes.iter_mut() {
            if n.id == "drv" {
                for (k, v) in p.as_object().unwrap() {
                    n.params[k] = v.clone();
                }
            }
        }
        let mut e = GraphEngine::with_registry(g, reg.clone());
        e.run()
    };
    for bad in [
        json!({ "rlm": 0.0 }),
        json!({ "rlm": 1.2 }),
        json!({ "tx_fir": [0.5, -0.5] }),
        json!({ "tx_fir": [0.1, 0.8], "tx_fir_main": 2 }),
    ] {
        assert!(try_driver(bad.clone()).is_err(), "{bad} accepted");
    }
}
