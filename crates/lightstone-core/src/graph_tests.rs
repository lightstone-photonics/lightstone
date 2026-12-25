//! Graph engine tests (docs/architecture.md, 7.5, signal-spec 8.6 / 9.7 / 11.3).

use crate::component::{Report, Signal};
use crate::graph::{GraphConfig, GraphEngine};
use crate::signal::{Level, Resolution};
use crate::system::{element_node, lane_graph, LaneConfig, LaneEngine};
use crate::units::db_to_lin;
use serde_json::json;

fn rel_max(a: &[f64], b: &[f64]) -> f64 {
    let s = b.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    a.iter()
        .zip(b)
        .fold(0.0f64, |m, (x, y)| m.max((x - y).abs()))
        / s
}

/// Reference lane at 8 samples/UI without the receiver FFE (engine-mechanics tests).
fn fast_lane() -> LaneConfig {
    let mut l = LaneConfig::default();
    l.tx.sps = 8;
    l.rx.ffe_taps = 0;
    for e in l.elements.iter_mut() {
        if let crate::system::Element::Fiber(f) = e {
            f.grid_points_per_radius = 300;
        }
    }
    l
}

/// Transmitter + connector + 100 m fiber, ending at node `fib.out`.
fn tx_fiber(g: &mut GraphConfig, fiber_params: serde_json::Value) {
    g.settings.sps = 8;
    g.node("src", "prbs13q", json!({}))
        .node("drv", "driver", json!({}))
        .node("vcsel", "vcsel", json!({}))
        .node("con", "connector", json!({}))
        .node("fib", "custom_fiber", fiber_params)
        .wire("src.out", "drv.in")
        .wire("drv.out", "vcsel.in")
        .wire("vcsel.out", "con.in")
        .wire("con.out", "fib.in");
}

fn receiver(g: &mut GraphConfig, from: &str) {
    g.node("pin", "pin", json!({}))
        .node("tia", "tia", json!({}))
        .node("rxf", "bessel_thomson", json!({}))
        .node("rx", "receiver_output", json!({}))
        .wire(from, "pin.in")
        .wire("pin.out", "tia.in")
        .wire("tia.out", "rxf.in")
        .wire("rxf.out", "rx.in");
}

fn fiber100() -> serde_json::Value {
    json!({ "length": 100.0, "grid_points_per_radius": 300 })
}

fn meter(e: &GraphEngine, node: &str) -> f64 {
    match e.report(node) {
        Some(Report::PowerMeter { average_power }) => *average_power,
        other => panic!("{node}: no power meter report: {other:?}"),
    }
}

fn receiver_out(e: &GraphEngine) -> std::sync::Arc<crate::signal::MaterializedElectrical> {
    match e.report("rx") {
        Some(Report::Receiver(m)) => m.clone(),
        other => panic!("no receiver report: {other:?}"),
    }
}

#[test]
fn graph_json_roundtrip() {
    let g = lane_graph(&LaneConfig::default(), Resolution::ModeGroup, Level::Stokes);
    let s = serde_json::to_string(&g).unwrap();
    let back: GraphConfig = serde_json::from_str(&s).unwrap();
    assert_eq!(g, back);
    assert!(s.contains("\"resolution\":\"mode_group\""), "{s}");
}

/// G3: splitter conserves energy (outputs = (1 − excess loss) × input).
#[test]
fn g3_splitter_energy() {
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    g.node("pm_in", "power_meter", json!({}))
        .node(
            "spl",
            "splitter",
            json!({ "ratios": [0.3, 0.6], "excess_loss_db": 0.5 }),
        )
        .node("pm0", "power_meter", json!({}))
        .node("pm1", "power_meter", json!({}))
        .wire("fib.out", "pm_in.in")
        .wire("fib.out", "spl.in")
        .wire("spl.out0", "pm0.in")
        .wire("spl.out1", "pm1.in");
    let mut e = GraphEngine::new(g);
    e.run().unwrap();
    let (pin, p0, p1) = (meter(&e, "pm_in"), meter(&e, "pm0"), meter(&e, "pm1"));
    let expect = 0.9 * db_to_lin(-0.5) * pin;
    assert!(
        ((p0 + p1) / expect - 1.0).abs() < 1e-12,
        "{p0} + {p1} vs {expect}"
    );
    assert!((p0 / p1 - 0.5).abs() < 1e-12);
}

/// G4: an ideal probe leaves the signal bit-identical; a realistic probe reduces it by
/// exactly its through transmission, and the tap carries the tap ratio.
#[test]
fn g4_probe() {
    let build = |probe: Option<serde_json::Value>| {
        let mut g = GraphConfig::default();
        tx_fiber(&mut g, fiber100());
        match probe {
            None => receiver(&mut g, "fib.out"),
            Some(p) => {
                g.node("prb", "probe", p)
                    .node("pm", "power_meter", json!({}))
                    .wire("fib.out", "prb.in")
                    .wire("prb.tap", "pm.in");
                receiver(&mut g, "prb.out");
            }
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        e
    };
    let plain = build(None);
    let ideal = build(Some(json!({})));
    assert_eq!(receiver_out(&plain).signal, receiver_out(&ideal).signal);
    assert_eq!(receiver_out(&plain).sigma, receiver_out(&ideal).sigma);

    let real = build(Some(
        json!({ "realistic": true, "tap_ratio": 0.05, "insertion_loss_db": 0.3 }),
    ));
    let through = 0.95 * db_to_lin(-0.3);
    let det = |e: &GraphEngine| match e.report("pin") {
        Some(Report::Detection(d)) => d.channels[0].transmission,
        _ => panic!(),
    };
    assert!((det(&real) / det(&plain) / through - 1.0).abs() < 1e-12);
    let tap = meter(&real, "pm");
    let full = meter(&ideal, "pm");
    assert!((tap / full / 0.05 - 1.0).abs() < 1e-12);
}

/// P1 (`Stokes` = `Power`, bit-identical) and F1 (`Field` = `Power` to rounding).
#[test]
fn p1_f1_representation_levels() {
    let run = |level| LaneEngine::with_representation(fast_lane(), Resolution::Mode, level).run();
    let p = run(Level::Power);
    let s = run(Level::Stokes);
    let f = run(Level::Field);
    assert_eq!(p.rx.signal, s.rx.signal);
    assert_eq!(p.rx.sigma, s.rx.sigma);
    assert!(rel_max(&f.rx.noiseless, &p.rx.noiseless) < 1e-12);
    assert!(rel_max(&f.rx.sigma, &p.rx.sigma) < 1e-12);
    assert!(rel_max(&f.rx.signal, &p.rx.signal) < 1e-12);
}

/// B1: with backward waves enabled (all empty today) results are identical.
#[test]
fn b1_backward_waves_reserved() {
    let mut g = lane_graph(&fast_lane(), Resolution::Mode, Level::Power);
    let mut a = GraphEngine::new(g.clone());
    a.run().unwrap();
    g.settings.backward_waves = true;
    let mut b = GraphEngine::new(g);
    b.run().unwrap();
    assert_eq!(receiver_out(&a).signal, receiver_out(&b).signal);
    match a.output("pin", "out") {
        Some(Signal::Electrical(_)) => {}
        _ => panic!(),
    }
    if let Some(Signal::Optical(w)) = b.output(&element_node(1), "out") {
        assert!(w.backward.is_none());
    } else {
        panic!("fiber output missing");
    }
}

#[test]
fn validation_rules() {
    let issues = |g: GraphConfig| GraphEngine::new(g).validate();
    // Unknown kind.
    let mut g = GraphConfig::default();
    g.node("x", "teleporter", json!({}));
    assert!(issues(g)[0].message.contains("unknown component kind"));
    // Type mismatch: data into an optical input.
    let mut g = GraphConfig::default();
    g.node("src", "prbs13q", json!({}))
        .node("att", "attenuator", json!({}))
        .wire("src.out", "att.in");
    assert!(issues(g)
        .iter()
        .any(|i| i.message.contains("cannot connect data")));
    // Unconnected input.
    let mut g = GraphConfig::default();
    g.node("att", "attenuator", json!({}));
    assert!(issues(g)
        .iter()
        .any(|i| i.message.contains("not connected")));
    // Loop.
    let mut g = GraphConfig::default();
    g.node("a", "attenuator", json!({}))
        .node("b", "attenuator", json!({}))
        .wire("a.out", "b.in")
        .wire("b.out", "a.in");
    assert!(issues(g).iter().any(|i| i.message.contains("loop")));
    // Optical fan-out to two components needs a splitter …
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    g.node("a", "attenuator", json!({}))
        .node("b", "attenuator", json!({}))
        .node("pa", "power_meter", json!({}))
        .node("pb", "power_meter", json!({}))
        .wire("fib.out", "a.in")
        .wire("fib.out", "b.in")
        .wire("a.out", "pa.in")
        .wire("b.out", "pb.in");
    assert!(issues(g)
        .iter()
        .any(|i| i.message.contains("Insert a splitter")));
    // … but a monitor tap is fine, and electrical outputs fan out freely.
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    receiver(&mut g, "fib.out");
    g.node("pm", "power_meter", json!({}))
        .node("dec2", "receiver_output", json!({}))
        .wire("fib.out", "pm.in")
        .wire("rxf.out", "dec2.in");
    assert!(issues(g).is_empty());
}

#[test]
fn offset_connector_between_fibers_is_an_error() {
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    g.node("c2", "connector", json!({ "offset": 3e-6 }))
        .node("pm", "power_meter", json!({}))
        .wire("fib.out", "c2.in")
        .wire("c2.out", "pm.in");
    let err = GraphEngine::new(g).run().unwrap_err();
    assert!(err.to_string().contains("mode coupling"), "{err}");
}

/// Only nodes downstream of a change are recomputed.
#[test]
fn caching_recomputes_downstream_only() {
    let mut lane = fast_lane();
    let mut e = GraphEngine::new(lane_graph(&lane, Resolution::Mode, Level::Power));
    e.run().unwrap();
    let all = e.computed_last_run();
    assert_eq!(all, 9);
    e.run().unwrap();
    assert_eq!(e.computed_last_run(), 0);
    if let crate::system::Element::Fiber(f) = &mut lane.elements[1] {
        f.length = 50.0;
    }
    e.set_graph(lane_graph(&lane, Resolution::Mode, Level::Power));
    e.run().unwrap();
    // fiber, pin, tia, filter, receiver output
    assert_eq!(e.computed_last_run(), 5);
}

/// Two VCSELs combined into one fiber add incoherently at the detector.
#[test]
fn combiner_adds_sources_incoherently() {
    let base = |g: &mut GraphConfig, k: &str, wl: f64, seed: u64| {
        g.node(
            &format!("src{k}"),
            "prbs13q",
            json!({ "seed": 0x0AAB + seed }),
        )
        .node(&format!("drv{k}"), "driver", json!({}))
        .node(
            &format!("v{k}"),
            "vcsel",
            json!({ "vcsel": { "wavelength": wl }, "seed": seed }),
        )
        .wire(&format!("src{k}.out"), &format!("drv{k}.in"))
        .wire(&format!("drv{k}.out"), &format!("v{k}.in"));
    };
    let detected = |g: GraphConfig| {
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        match e.report("pin") {
            Some(Report::Detection(d)) => (
                d.channels.len(),
                d.p_det.iter().sum::<f64>() / d.p_det.len() as f64,
            ),
            _ => panic!(),
        }
    };
    let single = |k: &str, wl: f64, seed: u64| {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        base(&mut g, k, wl, seed);
        g.node("fib", "custom_fiber", fiber100())
            .wire(&format!("v{k}.out"), "fib.in");
        receiver(&mut g, "fib.out");
        detected(g).1
    };
    let mut g = GraphConfig::default();
    g.settings.sps = 8;
    base(&mut g, "a", 850e-9, 1);
    base(&mut g, "b", 880e-9, 2);
    g.node("cmb", "combiner", json!({}))
        .node("fib", "custom_fiber", fiber100())
        .wire("va.out", "cmb.in0")
        .wire("vb.out", "cmb.in1")
        .wire("cmb.out", "fib.in");
    receiver(&mut g, "fib.out");
    let (n, both) = detected(g);
    assert_eq!(n, 2);
    let sum = single("a", 850e-9, 1) + single("b", 880e-9, 2);
    assert!((both / sum - 1.0).abs() < 1e-12, "{both} vs {sum}");
}

/// Partial-coherence validity check: warns only with a finite detector and coherent modes.
#[test]
fn coherence_check() {
    let warn = |rd: Option<f64>, width: f64| {
        let mut l = fast_lane();
        l.rx.detector_radius = rd;
        l.vcsel.spectral_width_rms = width;
        let mut e = LaneEngine::new(l);
        e.run();
        !e.graph_engine().warnings().is_empty()
    };
    assert!(!warn(None, 1e-15));
    assert!(warn(Some(15e-6), 1e-15));
}

/// Materialized per-mode-bin waveforms sum to the lazily computed detected power.
#[test]
fn materialize_matches_lazy() {
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    receiver(&mut g, "fib.out");
    let mut e = GraphEngine::new(g);
    e.run().unwrap();
    let grid = e.grid();
    let sp = e.spectral();
    let Some(Signal::Optical(w)) = e.output("fib", "out") else {
        panic!()
    };
    let m = w.forward.contributions[0].materialize(&grid, &sp, w.forward.level);
    let mut sum = vec![0.0; grid.n()];
    for b in &m.mode_bins {
        sum.iter_mut().zip(b).for_each(|(s, x)| *s += x);
    }
    let Some(Report::Detection(d)) = e.report("pin") else {
        panic!()
    };
    assert!(rel_max(&sum, &d.p_det) < 1e-10);
}

/// Mode-group mode bins conserve power and give a similar delay spread.
#[test]
fn mode_group_resolution_conserves_power() {
    let m = LaneEngine::with_representation(fast_lane(), Resolution::Mode, Level::Power).run();
    let g = LaneEngine::with_representation(fast_lane(), Resolution::ModeGroup, Level::Power).run();
    assert!((m.metrics.transmission / g.metrics.transmission - 1.0).abs() < 1e-12);
    let (a, b) = (m.metrics.rms_delay_spread, g.metrics.rms_delay_spread);
    assert!(b <= a * 1.0001 && b > 0.5 * a, "mode {a:e} group {b:e}");
}

// ---------------------------------------------------------------------------------------------
// Step 2: engine-applied H(f), custom components, nonlinear blocks
// ---------------------------------------------------------------------------------------------

mod step2 {
    use super::*;
    use crate::component::{check_transfer, PortSpec, PortType};
    use crate::custom::{
        register_custom, transfer_from_impulse, CustomBehavior, CustomCtx, CustomSpec, Domain,
        ImpulseResponse, TapSpacing, Waveform,
    };
    use crate::dsp::BesselThomson4;
    use crate::signal::Quantity;
    use num_complex::Complex64;
    use std::rc::Rc;

    struct BtBehavior;
    impl CustomBehavior for BtBehavior {
        fn transfer(&self, ctx: &CustomCtx, f: &[f64]) -> Result<Vec<Complex64>, String> {
            let rel = ctx.params["f3db_rel"].as_f64().unwrap_or(0.5);
            let bt = BesselThomson4::new(rel * ctx.grid.baud);
            Ok(f.iter().map(|&x| bt.response(x)).collect())
        }
    }

    struct Gain(f64);
    impl CustomBehavior for Gain {
        fn transfer(&self, _: &CustomCtx, f: &[f64]) -> Result<Vec<Complex64>, String> {
            Ok(vec![Complex64::new(self.0, 0.0); f.len()])
        }
    }

    struct Clipper(f64, f64);
    impl CustomBehavior for Clipper {
        fn process(&self, _: &CustomCtx, inputs: Vec<Waveform>) -> Result<Vec<Waveform>, String> {
            let clip = |v: Vec<f64>| v.into_iter().map(|x| x.clamp(self.0, self.1)).collect();
            match inputs.into_iter().next() {
                Some(Waveform::Electrical {
                    quantity,
                    noiseless,
                    noisy,
                    sigma,
                    gaussian_exact,
                }) => Ok(vec![Waveform::Electrical {
                    quantity,
                    noiseless: clip(noiseless),
                    noisy: clip(noisy),
                    sigma,
                    gaussian_exact,
                }]),
                _ => Err("expected an electrical input".into()),
            }
        }
    }

    fn spec(ty: PortType, linear: bool) -> CustomSpec {
        CustomSpec {
            inputs: vec![PortSpec::new("in", ty)],
            outputs: vec![PortSpec::new("out", ty)],
            linear,
            domain: if linear {
                Domain::Frequency
            } else {
                Domain::Time
            },
            doc: String::new(),
        }
    }

    fn engine(g: GraphConfig) -> GraphEngine {
        let mut e = GraphEngine::new(g);
        let r = e.registry_mut();
        let el = PortType::Electrical(None);
        register_custom(r, "my_bt", spec(el, true), Rc::new(BtBehavior)).unwrap();
        register_custom(
            r,
            "my_att",
            spec(PortType::Optical, true),
            Rc::new(Gain(0.5)),
        )
        .unwrap();
        register_custom(r, "my_clip", spec(el, false), Rc::new(Clipper(0.3, 0.6))).unwrap();
        register_custom(r, "wide_clip", spec(el, false), Rc::new(Clipper(-1e3, 1e3))).unwrap();
        e.run().unwrap();
        e
    }

    /// Lane graph with node `id` replaced by `kind` (same id, same wires).
    fn lane_with(id: &str, kind: &str, params: serde_json::Value) -> GraphConfig {
        let mut g = lane_graph(&fast_lane(), Resolution::Mode, Level::Power);
        let n = g.nodes.iter_mut().find(|n| n.id == id).unwrap();
        n.kind = kind.into();
        n.params = params;
        g
    }

    /// Lane graph with an extra SISO node `id` of `kind` inserted before node `before`.
    fn lane_insert(before: &str, id: &str, kind: &str, params: serde_json::Value) -> GraphConfig {
        let mut g = lane_graph(&fast_lane(), Resolution::Mode, Level::Power);
        let w = g
            .wires
            .iter_mut()
            .find(|w| w.to == format!("{before}.in"))
            .unwrap();
        let from = std::mem::replace(&mut w.from, format!("{id}.out"));
        g.node(id, kind, params).wire(&from, &format!("{id}.in"));
        g
    }

    fn assert_close(a: &[f64], b: &[f64], tol: f64, what: &str) {
        let r = rel_max(a, b);
        assert!(r < tol, "{what}: relative difference {r:e}");
    }

    /// A linear custom electrical component with H(f) is applied by the engine and matches the
    /// built-in Bessel–Thomson filter, including the noise (σ and realization).
    #[test]
    fn linear_custom_electrical_matches_builtin() {
        let base = engine(lane_graph(&fast_lane(), Resolution::Mode, Level::Power));
        let custom = engine(lane_with("rxf", "my_bt", json!({ "f3db_rel": 0.5 })));
        let (a, b) = (receiver_out(&base), receiver_out(&custom));
        assert!(b.gaussian_exact);
        assert_close(&b.noiseless, &a.noiseless, 1e-12, "noiseless");
        assert_close(&b.sigma, &a.sigma, 1e-12, "sigma");
        assert_close(&b.signal, &a.signal, 1e-12, "signal");
    }

    /// A linear custom optical component (H = T) matches the built-in attenuator, at the
    /// receiver and at a power meter.
    #[test]
    fn linear_custom_optical_matches_attenuator() {
        let att = |kind: &str| {
            let mut g = lane_insert(
                "pin",
                "att",
                kind,
                json!({ "loss_db": 10.0 * 2f64.log10() }),
            );
            g.node("pm", "power_meter", json!({}))
                .wire("att.out", "pm.in");
            engine(g)
        };
        let (a, b) = (att("attenuator"), att("my_att"));
        let (ra, rb) = (receiver_out(&a), receiver_out(&b));
        assert_close(&rb.noiseless, &ra.noiseless, 1e-12, "noiseless");
        assert_close(&rb.sigma, &ra.sigma, 1e-12, "sigma");
        assert_close(&rb.signal, &ra.signal, 1e-12, "signal");
        assert!((meter(&b, "pm") / meter(&a, "pm") - 1.0).abs() < 1e-12);
    }

    /// TIA clipping: a nonlinear block. With limits far outside the signal it reproduces the
    /// linear TIA to rounding but flags the noise as non-Gaussian; with active limits the
    /// waveform is clipped. A custom nonlinear clipper after a linear TIA gives the same result
    /// as the built-in clipping TIA.
    #[test]
    fn tia_clipping_is_nonlinear() {
        let lin = engine(lane_graph(&fast_lane(), Resolution::Mode, Level::Power));
        let tia = |clip: [f64; 2]| {
            let mut g = lane_graph(&fast_lane(), Resolution::Mode, Level::Power);
            let n = g.nodes.iter_mut().find(|n| n.id == "tia").unwrap();
            n.params["clip"] = json!(clip);
            engine(g)
        };
        let wide = tia([-1e3, 1e3]);
        let (a, b) = (receiver_out(&lin), receiver_out(&wide));
        assert!(a.gaussian_exact && !b.gaussian_exact);
        // Equal to rounding except in the Nyquist FFT bin (filters are complex at +fs/2, and
        // materializing before the receive filter drops that FFT bin's imaginary part).
        assert_close(&b.noiseless, &a.noiseless, 1e-9, "noiseless");
        assert_close(&b.signal, &a.signal, 1e-9, "signal");
        assert!(wide
            .warnings()
            .iter()
            .any(|(n, w)| n == "rx" && w.contains("Monte Carlo")));
        assert!(lin.warnings().is_empty());

        let hard = tia([0.3, 0.6]);
        let custom = engine(lane_insert("rxf", "clp", "my_clip", json!({})));
        let (h, c) = (receiver_out(&hard), receiver_out(&custom));
        assert_eq!(h.signal, c.signal);
        assert_eq!(h.noiseless, c.noiseless);
        assert!(hard
            .warnings()
            .iter()
            .any(|(n, w)| n == "tia" && w.contains("clipped")));
        // Clipping limits the swing to 0.3 V; the Bessel–Thomson filter after it adds its
        // step-response overshoot (≈ 0.9 %).
        let swing = c.noiseless.iter().cloned().fold(f64::MIN, f64::max)
            - c.noiseless.iter().cloned().fold(f64::MAX, f64::min);
        assert!(swing < 0.3 * 1.02, "swing {swing}");

        let wide_custom = engine(lane_insert("rxf", "clp", "wide_clip", json!({})));
        assert_close(
            &receiver_out(&wide_custom).signal,
            &a.signal,
            1e-9,
            "wide custom",
        );
    }

    #[test]
    fn transfer_and_spec_checks() {
        let n = 8;
        let mut h = vec![Complex64::new(1.0, 0.0); n];
        assert!(check_transfer(&h, n).is_ok());
        h[1] = Complex64::new(1.0, 0.5); // H(−f) ≠ H(f)*
        assert!(check_transfer(&h, n)
            .unwrap_err()
            .contains("real impulse response"));
        assert!(check_transfer(&h[..4], n).is_err());

        let mut r = crate::graph::Registry::builtin();
        let opt = PortType::Optical;
        let err = register_custom(&mut r, "x", spec(opt, false), Rc::new(Gain(1.0)));
        assert!(err.unwrap_err().contains("not supported yet"));
        let err = register_custom(&mut r, "tia", spec(opt, true), Rc::new(Gain(1.0)));
        assert!(err.unwrap_err().contains("built-in"));
        let mixed = CustomSpec {
            inputs: vec![PortSpec::new("in", opt)],
            outputs: vec![PortSpec::new(
                "out",
                PortType::Electrical(Some(Quantity::Current)),
            )],
            linear: true,
            domain: Domain::Frequency,
            doc: String::new(),
        };
        assert!(register_custom(&mut r, "x", mixed, Rc::new(Gain(1.0))).is_err());
        // A nonlinear component cannot be described by H(f).
        let mut nl = spec(PortType::Electrical(None), false);
        nl.domain = Domain::Frequency;
        let err = register_custom(&mut r, "x", nl, Rc::new(Gain(1.0)));
        assert!(err.unwrap_err().contains("time domain"));

        // Wrong-length transfer function is reported at the node.
        struct Short;
        impl CustomBehavior for Short {
            fn transfer(&self, _: &CustomCtx, _: &[f64]) -> Result<Vec<Complex64>, String> {
                Ok(vec![Complex64::new(1.0, 0.0); 3])
            }
        }
        let mut e = GraphEngine::new(lane_with("rxf", "short", json!({})));
        let el = PortType::Electrical(None);
        register_custom(e.registry_mut(), "short", spec(el, true), Rc::new(Short)).unwrap();
        let err = e.run().unwrap_err();
        assert_eq!(err.0[0].node.as_deref(), Some("rxf"));
        assert!(err.to_string().contains("simulation grid"), "{err}");
    }

    // -- linear components in the time domain (impulse response, FIR taps) -----------------

    /// Gaussian impulse response, h(t) = exp(−t²/2σ²)/(√(2π)σ), ∫h dt = 1.
    struct GaussT;
    impl CustomBehavior for GaussT {
        fn impulse(&self, ctx: &CustomCtx, t: &[f64]) -> Result<ImpulseResponse, String> {
            let s = ctx.params["sigma"].as_f64().unwrap();
            let a = 1.0 / ((2.0 * std::f64::consts::PI).sqrt() * s);
            Ok(ImpulseResponse::Continuous(
                t.iter()
                    .map(|t| a * (-t * t / (2.0 * s * s)).exp())
                    .collect(),
            ))
        }
    }

    /// The same filter in the frequency domain, H(f) = exp(−2π²σ²f²).
    struct GaussF;
    impl CustomBehavior for GaussF {
        fn transfer(&self, ctx: &CustomCtx, f: &[f64]) -> Result<Vec<Complex64>, String> {
            let s = ctx.params["sigma"].as_f64().unwrap();
            let k = 2.0 * std::f64::consts::PI.powi(2) * s * s;
            Ok(f.iter()
                .map(|f| Complex64::new((-k * f * f).exp(), 0.0))
                .collect())
        }
    }

    struct Fir(Vec<f64>, TapSpacing);
    impl CustomBehavior for Fir {
        fn impulse(&self, _: &CustomCtx, _: &[f64]) -> Result<ImpulseResponse, String> {
            Ok(ImpulseResponse::Taps {
                taps: self.0.clone(),
                spacing: self.1,
            })
        }
    }

    fn time_spec() -> CustomSpec {
        let el = PortType::Electrical(None);
        CustomSpec {
            domain: Domain::Time,
            ..spec(el, true)
        }
    }

    fn grid8() -> (crate::signal::TimeGrid, crate::dsp::Spectral) {
        let s = crate::signal::Settings {
            sps: 8,
            ..Default::default()
        };
        let g = crate::signal::TimeGrid::new(&s);
        (g, crate::dsp::Spectral::new(g.n()))
    }

    /// `eq:custom-impulse`: a sampled Gaussian h(t) gives the analytic H(f); taps give their
    /// DFT (identity, one-sample delay, symbol-spaced FIR).
    #[test]
    fn impulse_to_transfer_is_exact() {
        let (g, sp) = grid8();
        let (n, fs) = (g.n(), g.fs());
        let sigma = 5e-12;
        let a = 1.0 / ((2.0 * std::f64::consts::PI).sqrt() * sigma);
        let h: Vec<f64> = (0..n)
            .map(|k| {
                let t = crate::dsp::time(k, n, fs);
                a * (-t * t / (2.0 * sigma * sigma)).exp()
            })
            .collect();
        let (hf, w) = transfer_from_impulse(&ImpulseResponse::Continuous(h), &g, &sp).unwrap();
        assert!(w.is_empty(), "{w:?}");
        let kk = 2.0 * std::f64::consts::PI.powi(2) * sigma * sigma;
        // Sampling aliases: the DFT of the sampled h equals Σₘ H(f − m·fs) exactly.
        let err = (0..n)
            .map(|k| {
                let f = crate::dsp::freq(k, n, fs);
                let exact: f64 = (-2..=2)
                    .map(|m| (-kk * (f - m as f64 * fs).powi(2)).exp())
                    .sum();
                (hf[k] - Complex64::new(exact, 0.0)).norm()
            })
            .fold(0.0, f64::max);
        assert!(err < 1e-12, "Gaussian: max |ΔH| = {err:e}");

        let taps = |c: Vec<f64>, s| ImpulseResponse::Taps {
            taps: c,
            spacing: s,
        };
        let (one, _) =
            transfer_from_impulse(&taps(vec![1.0], TapSpacing::Sample), &g, &sp).unwrap();
        assert!(one
            .iter()
            .all(|h| (h - Complex64::new(1.0, 0.0)).norm() < 1e-15));
        // [0, 1] at sample spacing: one-sample delay, H = e^{−j2πk/N}.
        let (d, _) =
            transfer_from_impulse(&taps(vec![0.0, 1.0], TapSpacing::Sample), &g, &sp).unwrap();
        let w = 2.0 * std::f64::consts::PI / n as f64;
        assert!((0..n).all(|k| (d[k] - Complex64::from_polar(1.0, -w * k as f64)).norm() < 1e-12));
        // Symbol spacing: H(f) = Σ cᵢ e^{−j2πf·iT} (except the Nyquist FFT bin, where H is real).
        let c = vec![-0.1, 1.2, -0.1];
        let (hs, _) = transfer_from_impulse(&taps(c.clone(), TapSpacing::Symbol), &g, &sp).unwrap();
        let t_sym = 1.0 / g.baud;
        let err = (0..n)
            .filter(|&k| k != n / 2)
            .map(|k| {
                let f = crate::dsp::freq(k, n, fs);
                let exact: Complex64 = c
                    .iter()
                    .enumerate()
                    .map(|(i, ci)| {
                        ci * Complex64::from_polar(
                            1.0,
                            -2.0 * std::f64::consts::PI * f * i as f64 * t_sym,
                        )
                    })
                    .sum();
                (hs[k] - exact).norm()
            })
            .fold(0.0, f64::max);
        assert!(err < 1e-12, "symbol-spaced taps: {err:e}");
        assert!((hs[0].re - 1.0).abs() < 1e-15, "DC gain = Σc");
    }

    /// A time-domain component in the graph equals the same filter described in the frequency
    /// domain, including σ(t); noise stays exactly Gaussian.
    #[test]
    fn time_domain_component_matches_frequency_domain() {
        let run = |kind: &str| {
            let mut e = GraphEngine::new(lane_insert("rx", "g", kind, json!({ "sigma": 8e-12 })));
            let el = PortType::Electrical(None);
            let r = e.registry_mut();
            register_custom(r, "gauss_t", time_spec(), Rc::new(GaussT)).unwrap();
            register_custom(r, "gauss_f", spec(el, true), Rc::new(GaussF)).unwrap();
            e.run().unwrap();
            e
        };
        let (t, f) = (run("gauss_t"), run("gauss_f"));
        let (a, b) = (receiver_out(&t), receiver_out(&f));
        assert!(a.gaussian_exact);
        assert_close(&a.noiseless, &b.noiseless, 1e-12, "noiseless");
        assert_close(&a.sigma, &b.sigma, 1e-12, "sigma");
        assert_close(&a.signal, &b.signal, 1e-12, "signal");
        assert!(t.warnings().is_empty(), "{:?}", t.warnings());
    }

    #[test]
    fn impulse_response_checks() {
        let (g, sp) = grid8();
        let n = g.n();
        // Not decayed: exponential with a 1 µs time constant wraps around the 154 ns period.
        let h: Vec<f64> = (0..n)
            .map(|k| {
                let t = crate::dsp::time(k, n, g.fs());
                if t >= 0.0 {
                    (-t / 1e-6).exp() / 1e-6
                } else {
                    0.0
                }
            })
            .collect();
        let (_, w) = transfer_from_impulse(&ImpulseResponse::Continuous(h), &g, &sp).unwrap();
        assert!(w[0].contains("has not decayed"), "{w:?}");
        // A jump at t = 0 (one-sided exponential, τ = 20 ps) is not band-limited: aliasing.
        let h: Vec<f64> = (0..n)
            .map(|k| {
                let t = crate::dsp::time(k, n, g.fs());
                if t >= 0.0 {
                    (-t / 20e-12).exp() / 20e-12
                } else {
                    0.0
                }
            })
            .collect();
        let (_, w) = transfer_from_impulse(&ImpulseResponse::Continuous(h), &g, &sp).unwrap();
        assert!(w.len() == 1 && w[0].contains("aliases"), "{w:?}");
        let bad = |ir| transfer_from_impulse(&ir, &g, &sp).unwrap_err();
        assert!(bad(ImpulseResponse::Continuous(vec![1.0; 3])).contains("simulation grid"));
        assert!(bad(ImpulseResponse::Taps {
            taps: vec![],
            spacing: TapSpacing::Sample
        })
        .contains("empty"));
        assert!(bad(ImpulseResponse::Taps {
            taps: vec![f64::NAN],
            spacing: TapSpacing::Symbol
        })
        .contains("NaN"));
        assert!(bad(ImpulseResponse::Taps {
            taps: vec![0.1; 9000],
            spacing: TapSpacing::Symbol
        })
        .contains("do not fit"));

        // The warning reaches the node; a symbol-spaced FIR runs through the graph.
        struct Slow;
        impl CustomBehavior for Slow {
            fn impulse(&self, ctx: &CustomCtx, t: &[f64]) -> Result<ImpulseResponse, String> {
                let tau = ctx.params["tau"].as_f64().unwrap();
                Ok(ImpulseResponse::Continuous(
                    t.iter()
                        .map(|t| {
                            if *t >= 0.0 {
                                (-t / tau).exp() / tau
                            } else {
                                0.0
                            }
                        })
                        .collect(),
                ))
            }
        }
        let mut e = GraphEngine::new(lane_insert("rx", "s", "slow", json!({ "tau": 1e-6 })));
        register_custom(e.registry_mut(), "slow", time_spec(), Rc::new(Slow)).unwrap();
        e.run().unwrap();
        assert!(e
            .warnings()
            .iter()
            .any(|(n, w)| n == "s" && w.contains("has not decayed")));

        let fir = Fir(vec![-0.1, 1.2, -0.1], TapSpacing::Symbol);
        let mut e = GraphEngine::new(lane_insert("rx", "fir", "fir3", json!({})));
        register_custom(e.registry_mut(), "fir3", time_spec(), Rc::new(fir)).unwrap();
        e.run().unwrap();
        assert!(receiver_out(&e).gaussian_exact);
    }
}

/// `outputs` lists every output port of a node; `result_key` changes with the node or
/// anything upstream and stays put for unaffected nodes.
#[test]
fn outputs_and_result_keys() {
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    g.node("spl", "splitter", json!({ "ratios": [0.5, 0.5] }))
        .wire("fib.out", "spl.in");
    let mut e = GraphEngine::new(g.clone());
    e.run().unwrap();
    let names: Vec<&str> = e.outputs("spl").into_iter().map(|(p, _)| p).collect();
    assert_eq!(names, ["out0", "out1"]);
    assert!(matches!(e.outputs("src")[0].1, Signal::Data(_)));
    assert!(e.outputs("nope").is_empty());
    let (k_src, k_spl) = (e.result_key("src").unwrap(), e.result_key("spl").unwrap());
    let mut g2 = g.clone();
    g2.nodes.iter_mut().find(|n| n.id == "fib").unwrap().params["length"] = json!(50.0);
    e.set_graph(g2);
    e.run().unwrap();
    assert_eq!(e.result_key("src"), Some(k_src), "upstream of the change");
    assert_ne!(e.result_key("spl"), Some(k_spl), "downstream of the change");
}

/// A kind renamed in v0.12 (`decision` → `receiver_output`) still loads and gives the same
/// results.
#[test]
fn renamed_kind_still_loads() {
    let mut g = GraphConfig::default();
    tx_fiber(&mut g, fiber100());
    receiver(&mut g, "fib.out");
    let mut old = g.clone();
    old.nodes.iter_mut().find(|n| n.id == "rx").unwrap().kind = "decision".into();
    let mut a = GraphEngine::new(g);
    let mut b = GraphEngine::new(old);
    a.run().unwrap();
    b.run().unwrap();
    assert_eq!(
        b.graph().nodes.iter().find(|n| n.id == "rx").unwrap().kind,
        "receiver_output"
    );
    match (a.report("rx"), b.report("rx")) {
        (Some(Report::Receiver(x)), Some(Report::Receiver(y))) => assert_eq!(x.signal, y.signal),
        _ => panic!("no receiver report"),
    }
}

/// Fiber presets: an `mmf` node equals a `custom_fiber` with the preset's values; the
/// calibration puts the EMB at the type minimum; the reference lane uses the OM4 preset; an
/// old `fiber` kind still loads as `custom_fiber`; physics parameters on `mmf` are rejected.
#[test]
fn mmf_presets() {
    use crate::config::{MmfType, MMF_MAX_ATTENUATION_DB_PER_KM};
    let run = |kind: &str, params: serde_json::Value| {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.node("src", "prbs13q", json!({}))
            .node("drv", "driver", json!({}))
            .node("vcsel", "vcsel", json!({}))
            .node("con", "connector", json!({}))
            .node("fib", kind, params)
            .wire("src.out", "drv.in")
            .wire("drv.out", "vcsel.in")
            .wire("vcsel.out", "con.in")
            .wire("con.out", "fib.in");
        receiver(&mut g, "fib.out");
        let mut e = GraphEngine::new(g);
        e.run().map(|_| e)
    };
    for (t, min_emb) in [
        (MmfType::Om3, 2000e9),
        (MmfType::Om4, 4700e9),
        (MmfType::Om5, 4700e9),
    ] {
        let a = run("mmf", json!({ "type": t, "length": 50.0 })).unwrap();
        let mut c = t.config();
        c.length = 50.0;
        let b = run("custom_fiber", serde_json::to_value(&c).unwrap()).unwrap();
        let (Some(Report::Receiver(x)), Some(Report::Receiver(y))) =
            (a.report("rx"), b.report("rx"))
        else {
            panic!("no receiver")
        };
        assert_eq!(
            x.signal, y.signal,
            "{t:?}: preset = custom with the preset's values"
        );
        let Some(Report::FiberSpan {
            launch: Some(l), ..
        }) = a.report("fib")
        else {
            panic!("no launch report")
        };
        let emb = l.emb_length.unwrap();
        assert!(emb >= min_emb && emb < 1.02 * min_emb, "{t:?}: EMB {emb:e}");
    }
    assert!(run(
        "mmf",
        json!({ "type": "om4", "profile": { "kind": "step" } })
    )
    .is_err());
    assert!(run(
        "mmf",
        json!({ "attenuation_db_per_km": MMF_MAX_ATTENUATION_DB_PER_KM + 0.1 })
    )
    .is_err());
    assert!(run(
        "fiber",
        serde_json::to_value(crate::config::FiberConfig::default()).unwrap()
    )
    .is_ok());
    let g = lane_graph(&LaneConfig::default(), Resolution::Mode, Level::Power);
    let el1 = g.nodes.iter().find(|n| n.id == "el1").unwrap();
    assert_eq!(
        (el1.kind.as_str(), el1.params["type"].as_str()),
        ("mmf", Some("om4"))
    );
    let mut lane = LaneConfig::default();
    if let crate::system::Element::Fiber(f) = &mut lane.elements[1] {
        f.grid_points_per_radius = 300;
    }
    let g = lane_graph(&lane, Resolution::Mode, Level::Power);
    assert_eq!(
        g.nodes.iter().find(|n| n.id == "el1").unwrap().kind,
        "custom_fiber"
    );
}

// ---------------------------------------------------------------------------------------------
// Transmitter jitter (`docs/model/driver.md`, `eq:tx-jitter`)
// ---------------------------------------------------------------------------------------------

/// Back-to-back lane without RIN and receiver noise: only the driver's jitter is random.
fn jitter_b2b(driver: serde_json::Value) -> GraphEngine {
    let mut g = GraphConfig::default();
    g.settings.sps = 8;
    g.node("src", "prbs13q", json!({}))
        .node("drv", "driver", driver)
        .node("vcsel", "vcsel", json!({ "rin_enabled": false }))
        .node("pin", "pin", json!({ "shot_noise": false }))
        .node("tia", "tia", json!({ "thermal_noise": false }))
        .node("rxf", "bessel_thomson", json!({}))
        .node("rx", "receiver_output", json!({}))
        .wire("src.out", "drv.in")
        .wire("drv.out", "vcsel.in")
        .wire("vcsel.out", "pin.in")
        .wire("pin.out", "tia.in")
        .wire("tia.out", "rxf.in")
        .wire("rxf.out", "rx.in");
    let mut e = GraphEngine::new(g);
    e.run().expect("jitter lane runs");
    e
}

/// V16a: the random-jitter slope-noise model against exact random edge shifts. The receiver
/// σ(t) of RJ = 0.3 ps (0.016 UI) at 53.125 GBd must match the variance of the waveform over
/// Monte Carlo realizations in which every edge is shifted by an independent Gaussian τ
/// (exact edge-shift spectrum through the same VCSEL and receive filter), phase by phase
/// within the UI. Also with DCD (edges off the sample grid). The realization the engine
/// draws has the predicted variance.
#[test]
fn v16a_random_jitter_matches_edge_shifts() {
    use crate::config::VcselConfig;
    use crate::dsp::{freq, BesselThomson4, Spectral};
    use crate::prbs::{pattern, PRBS13_DEFAULT_SEED};
    use crate::rng::Rng;
    use crate::tx::{self, VcselResponse};
    use num_complex::Complex64;

    let rj = 0.3e-12;
    for dcd in [0.0, 2e-12] {
        let e = jitter_b2b(json!({ "rj_rms": rj, "dcd": dcd }));
        let m = receiver_out(&e);
        let grid = e.grid();
        let (n, sps, fs, baud) = (grid.n(), grid.sps, grid.fs(), grid.baud);
        let sp = Spectral::new(n);
        let syms = pattern(4, PRBS13_DEFAULT_SEED).unwrap();
        let lv = tx::drive_levels(4);
        let tau0 = crate::components::deterministic_jitter(
            &crate::config::JitterConfig {
                dcd,
                ..Default::default()
            },
            &syms,
            baud,
        )
        .unwrap()
        .tau;
        let vr = VcselResponse::from_config(&VcselConfig::default());
        let bt = BesselThomson4::new(0.5 * baud);
        let h: Vec<Complex64> = (0..n)
            .map(|k| vr.response(freq(k, n, fs)) * bt.response(freq(k, n, fs)))
            .collect();
        let through = |x: Vec<Complex64>| -> Vec<f64> {
            sp.inverse_real(x.iter().zip(&h).map(|(a, b)| a * b).collect())
        };
        let x0 = through(tx::shifted_nrz_spectrum(&syms, &lv, sps, &tau0, &sp));
        // Linear map of the engine's receiver waveform onto the filtered drive.
        let mx = x0.iter().sum::<f64>() / n as f64;
        let my = m.noiseless.iter().sum::<f64>() / n as f64;
        let cov: f64 = x0
            .iter()
            .zip(&m.noiseless)
            .map(|(a, b)| (a - mx) * (b - my))
            .sum();
        let var: f64 = x0.iter().map(|a| (a - mx) * (a - mx)).sum();
        let gain = cov / var;
        let fit = x0
            .iter()
            .zip(&m.noiseless)
            .map(|(a, b)| (b - my - gain * (a - mx)).abs())
            .fold(0.0, f64::max);
        assert!(
            fit < 1e-9 * gain,
            "receiver waveform is a linear map of the drive"
        );

        let k_runs = 24;
        let sigma_ui = rj * baud;
        let mut rng = Rng::new(11);
        let mut var_mc = vec![0.0; sps];
        for _ in 0..k_runs {
            let tau: Vec<f64> = tau0.iter().map(|t| t + sigma_ui * rng.normal()).collect();
            let x = through(tx::shifted_nrz_spectrum(&syms, &lv, sps, &tau, &sp));
            for (i, (a, b)) in x.iter().zip(&x0).enumerate() {
                var_mc[i % sps] += (a - b) * (a - b);
            }
        }
        let mut var_pred = vec![0.0; sps];
        for (i, s) in m.sigma.iter().enumerate() {
            var_pred[i % sps] += (s / gain).powi(2) * k_runs as f64;
        }
        for p in 0..sps {
            let r = var_mc[p] / var_pred[p];
            println!("dcd {dcd:e}: phase {p}/{sps}: MC/model {r:.4}");
            assert!(
                (r - 1.0).abs() < 0.03,
                "dcd {dcd}: phase {p}/{sps}: MC/model {r:.4}"
            );
        }
        // The engine's own realization has the predicted variance (averaged over seeds; one
        // realization of ≈ 6000 PAM-4 edges spreads by ≈ 2.5 %).
        let mut ratio = 0.0;
        let seeds = 6;
        for seed in 0..seeds {
            let e = jitter_b2b(json!({ "rj_rms": rj, "dcd": dcd, "seed": seed }));
            let m = receiver_out(&e);
            let dev: f64 = m
                .signal
                .iter()
                .zip(&m.noiseless)
                .map(|(a, b)| (a - b).powi(2))
                .sum();
            let pred: f64 = m.sigma.iter().map(|s| s * s).sum();
            ratio += dev / pred / seeds as f64;
        }
        println!("dcd {dcd:e}: realization/model {ratio:.4}");
        assert!((ratio - 1.0).abs() < 0.03, "realization/model {ratio}");
    }
}

/// Zero jitter parameters give the unjittered drive bit for bit; DCD moves the mean exactly.
#[test]
fn jitter_zero_is_identity_and_dcd_shifts_mean() {
    let a = receiver_out(&jitter_b2b(json!({})));
    let b = receiver_out(&jitter_b2b(
        json!({ "rj_rms": 0.0, "dcd": 0.0, "sj_amplitude": 0.0 }),
    ));
    assert_eq!(a.noiseless, b.noiseless);
    assert!(b.sigma.iter().all(|s| *s == 0.0));
    let c = jitter_b2b(json!({ "dcd": 4e-12, "sj_amplitude": 1e-12, "sj_frequency": 1e9 }));
    assert!(c
        .warnings()
        .iter()
        .any(|w| w.1.contains("SJ frequency rounded")),);
    let bad = {
        let mut g = GraphConfig::default();
        g.node("src", "prbs13q", json!({}))
            .node("drv", "driver", json!({ "dcd": 30e-12 }))
            .node("o", "receiver_output", json!({}))
            .wire("src.out", "drv.in")
            .wire("drv.out", "o.in");
        let mut e = GraphEngine::new(g);
        e.run()
    };
    assert!(bad.is_err(), "DCD above one UI must be rejected");
}

/// SJ: frequency on the record grid, amplitude reduced by the clock recovery's jitter transfer
/// |jf/(f_c + jf)|, DCD as ±DCD/2 by edge direction.
#[test]
fn sinusoidal_jitter_and_clock_recovery() {
    use crate::components::deterministic_jitter;
    use crate::config::JitterConfig;
    let syms = crate::prbs::pattern(4, crate::prbs::PRBS13_DEFAULT_SEED).unwrap();
    let baud = 53.125e9;
    let f_rec = baud / syms.len() as f64;
    for (f, fc) in [(4e6, 4e6), (100e6, 4e6), (100e6, 0.0)] {
        let j = JitterConfig {
            sj_amplitude: 1e-12,
            sj_frequency: f,
            cdr_corner: fc,
            ..Default::default()
        };
        let dj = deterministic_jitter(&j, &syms, baud).unwrap();
        let (tau, used) = (dj.tau, dj.sj_frequency.unwrap());
        assert!((used / f_rec - (f / f_rec).round().max(1.0)).abs() < 1e-9);
        let h = if fc > 0.0 {
            used / (fc * fc + used * used).sqrt()
        } else {
            1.0
        };
        let peak = tau.iter().fold(0.0f64, |m, t| m.max(t.abs()));
        let expect = 1e-12 * baud * h;
        assert!(
            (peak - expect).abs() < 1e-3 * expect,
            "{f}/{fc}: {peak} vs {expect}"
        );
    }
    let tau = deterministic_jitter(
        &JitterConfig {
            dcd: 4e-12,
            ..Default::default()
        },
        &syms,
        baud,
    )
    .unwrap()
    .tau;
    let half = 2e-12 * baud;
    for i in 1..syms.len() {
        let want = match syms[i].cmp(&syms[i - 1]) {
            std::cmp::Ordering::Greater => -half,
            std::cmp::Ordering::Less => half,
            std::cmp::Ordering::Equal => 0.0,
        };
        assert_eq!(tau[i], want);
    }
}

// ---------------------------------------------------------------------------------------------
// Wavelength dependence and WDM (docs/model/wdm-mux.md, wdm-demux.md)
// ---------------------------------------------------------------------------------------------

mod wdm {
    use super::*;
    use crate::wdm::{Passband, SWDM4_CHANNELS};

    /// Transmitter `i` (pattern, driver, VCSEL at `l`) with fixed seeds, ending at `vcsel{i}`.
    fn tx(g: &mut GraphConfig, i: usize, l: f64) {
        let (s, d, v) = (format!("src{i}"), format!("drv{i}"), format!("vcsel{i}"));
        let seed = [2731, 1, 77, 4001][i];
        g.node(&s, "prbs13q", json!({ "seed": seed }))
            .node(&d, "driver", json!({}))
            .node(
                &v,
                "vcsel",
                json!({ "seed": 100 + i, "vcsel": { "wavelength": l } }),
            )
            .wire(&format!("{s}.out"), &format!("{d}.in"))
            .wire(&format!("{d}.out"), &format!("{v}.in"));
    }

    /// Receiver chain after `from`, with fixed seeds.
    fn rx_chain(g: &mut GraphConfig, from: &str) {
        g.node("pin", "pin", json!({ "noise_seed": 9 }))
            .node("tia", "tia", json!({ "noise_seed": 9 }))
            .node("rxf", "bessel_thomson", json!({}))
            .node("rx", "receiver_output", json!({}))
            .wire(from, "pin.in")
            .wire("pin.out", "tia.in")
            .wire("tia.out", "rxf.in")
            .wire("rxf.out", "rx.in");
    }

    fn fiber_om5(g: &mut GraphConfig, from: &str) {
        g.node("con", "connector", json!({}))
            .node("fib", "mmf", json!({ "type": "om5", "length": 100.0 }))
            .wire(from, "con.in")
            .wire("con.out", "fib.in");
    }

    /// SWDM4 link: 4 transmitters → mux → OM5 → demux; receiver on channel `k`.
    fn swdm4(k: usize, wdm: serde_json::Value) -> GraphEngine {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        for (i, &l) in SWDM4_CHANNELS.iter().enumerate() {
            tx(&mut g, i, l);
        }
        g.node("mux", "wdm_mux", wdm.clone());
        for i in 0..4 {
            g.wire(&format!("vcsel{i}.out"), &format!("mux.in{i}"));
        }
        fiber_om5(&mut g, "mux.out");
        g.node("demux", "wdm_demux", wdm)
            .wire("fib.out", "demux.in");
        rx_chain(&mut g, &format!("demux.out{k}"));
        let mut e = GraphEngine::new(g);
        e.run().expect("SWDM4 link runs");
        e
    }

    /// Single-wavelength link of channel `k` with the same seeds (no mux/demux).
    fn single(k: usize) -> GraphEngine {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        tx(&mut g, k, SWDM4_CHANNELS[k]);
        fiber_om5(&mut g, &format!("vcsel{k}.out"));
        rx_chain(&mut g, "fib.out");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        e
    }

    /// Attenuation spectrum: exactly the 850 nm value at 850 nm, the OM5 ratio 2.3/3.0 at
    /// 953 nm by construction, and a prediction for 1300 nm within 4 % of the cabled limit
    /// (1.5 of 3.0 dB/km). Flat keeps the old behavior.
    #[test]
    fn attenuation_spectrum() {
        let f = crate::config::FiberConfig {
            attenuation_db_per_km: 3.0,
            ..Default::default()
        };
        assert_eq!(f.attenuation_at(850e-9), 3.0);
        assert!((f.attenuation_at(953e-9) - 2.3).abs() < 1e-6);
        let a1300 = f.attenuation_at(1300e-9);
        assert!((a1300 / 1.5 - 1.0).abs() < 0.04, "{a1300}");
        assert!(
            f.attenuation_at(880e-9) < 3.0 && f.attenuation_at(940e-9) < f.attenuation_at(910e-9)
        );
        let flat = crate::config::FiberConfig {
            attenuation_spectrum: crate::config::AttenuationSpectrum::Flat,
            ..f
        };
        assert_eq!(flat.attenuation_at(940e-9), 3.0);
    }

    /// V17a: an ideal mux/demux (no loss, no isolation floor) leaves every channel equal to
    /// the single-wavelength link (the other channels leak by < 10⁻⁸⁰), and the received
    /// power and current follow the wavelength-dependent attenuation and responsivity.
    #[test]
    fn v17a_ideal_wdm_equals_single_links() {
        let ideal = json!({ "insertion_loss_db": 0.0, "isolation_db": null });
        for k in [0usize, 3] {
            let a = receiver_out(&swdm4(k, ideal.clone()));
            let s = single(k);
            let b = receiver_out(&s);
            assert_close(&a.noiseless, &b.noiseless, 1e-9, "noiseless");
            assert_close(&a.sigma, &b.sigma, 1e-9, "sigma");
            assert_close(&a.signal, &b.signal, 1e-9, "signal");
            // Mean current = R₈₅₀·λ/850 nm · P_det, P_det = launch × 10^(−α(λ)L/10).
            let l = SWDM4_CHANNELS[k];
            let p_det = match s.report("pin") {
                Some(Report::Detection(d)) => d.p_det.iter().sum::<f64>() / d.p_det.len() as f64,
                _ => panic!("no detection report"),
            };
            let i_mean = b.noiseless.iter().sum::<f64>() / b.noiseless.len() as f64 / 1000.0;
            let want = 0.5 * l / 850e-9 * p_det;
            assert!((i_mean / want - 1.0).abs() < 1e-9, "{i_mean} vs {want}");
            let f = crate::config::MmfType::Om5.config();
            let tr = match s.report("pin") {
                Some(Report::Detection(d)) => d.channels[0].transmission,
                _ => unreachable!(),
            };
            let guided = tr / crate::units::attenuation_transmission(f.attenuation_at(l), 100.0);
            assert!(guided > 0.999 && guided <= 1.0, "guided fraction {guided}");
        }
    }

    /// V17b: crosstalk is exact superposition. The noiseless waveform at demux output k is
    /// Σⱼ T_k(λⱼ)·yⱼ, yⱼ the single-wavelength waveform of channel j (same fiber, same
    /// receiver); a lower isolation raises the SER of the channel.
    #[test]
    fn v17b_crosstalk_is_weighted_superposition() {
        let k = 1;
        let wdm = json!({ "insertion_loss_db": 1.0, "isolation_db": 15.0 });
        let a = receiver_out(&swdm4(k, wdm));
        let singles: Vec<Vec<f64>> = (0..4)
            .map(|j| receiver_out(&single(j)).noiseless.clone())
            .collect();
        let pb = |c: f64| Passband {
            center: c,
            width: 22e-9,
            order: 3,
            insertion_loss_db: 1.0,
            isolation_db: Some(15.0),
        };
        let demux = pb(SWDM4_CHANNELS[k]);
        let mut want = vec![0.0; a.noiseless.len()];
        for (j, y) in singles.iter().enumerate() {
            let l = SWDM4_CHANNELS[j];
            // Through mux port j (in band) and demux port k.
            let t = pb(l).transmission(l) * demux.transmission(l);
            for (w, v) in want.iter_mut().zip(y) {
                *w += t * v;
            }
        }
        assert_close(&a.noiseless, &want, 1e-9, "superposition");
    }

    /// The bandpass filter: ideal → bit-identical; a source outside the band is attenuated
    /// to the isolation floor, and a too narrow filter warns about the source spectrum.
    #[test]
    fn bandpass_filter_and_warnings() {
        let build = |bp: serde_json::Value| {
            let mut g = GraphConfig::default();
            g.settings.sps = 8;
            tx(&mut g, 0, 850e-9);
            g.node("bp", "bandpass_filter", bp)
                .node("pm", "power_meter", json!({}))
                .wire("vcsel0.out", "bp.in")
                .wire("bp.out", "pm.in");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            e
        };
        let ideal = build(json!({ "insertion_loss_db": 0.0, "isolation_db": null }));
        let p0 = meter(&ideal, "pm");
        assert!((p0 / 1e-3 - 1.0).abs() < 1e-3);
        let off =
            build(json!({ "center": 940e-9, "insertion_loss_db": 0.0, "isolation_db": 25.0 }));
        assert!((meter(&off, "pm") / p0 / db_to_lin(-25.0) - 1.0).abs() < 1e-9);
        let narrow = build(json!({ "width": 1e-9 }));
        assert!(narrow
            .warnings()
            .iter()
            .any(|(n, w)| n == "bp" && w.contains("does not reshape")));
        // Out-of-band sources at a mux port are reported.
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        tx(&mut g, 0, 850e-9);
        g.node("mux", "wdm_mux", json!({ "channels": [910e-9] }))
            .node("pm", "power_meter", json!({}))
            .wire("vcsel0.out", "mux.in0")
            .wire("mux.out", "pm.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        assert!(e
            .warnings()
            .iter()
            .any(|(n, w)| n == "mux" && w.contains("outside the port's passband")));
    }

    fn assert_close(a: &[f64], b: &[f64], tol: f64, what: &str) {
        let r = rel_max(a, b);
        assert!(r < tol, "{what}: relative difference {r:e}");
    }
}

// SSPRQ pattern source (docs/model/prbs-pattern.md, `eq:tx-ssprq`)
mod ssprq_source {
    use super::*;

    fn lane_with(pattern: &str, pattern_length: usize) -> Result<GraphEngine, String> {
        let mut g = lane_graph(&fast_lane(), Resolution::Mode, Level::Power);
        g.settings.pattern_length = pattern_length;
        for n in g.nodes.iter_mut().filter(|n| n.kind == "prbs13q") {
            n.params["pattern"] = serde_json::json!(pattern);
        }
        let mut e = GraphEngine::new(g);
        e.run().map_err(|e| e.to_string())?;
        Ok(e)
    }

    #[test]
    fn ssprq_link_runs_on_a_65535_symbol_grid() {
        let e = lane_with("ssprq", crate::prbs::SSPRQ_LEN).expect("SSPRQ link runs");
        let Some(Signal::Data(d)) = e.output("src", "out") else {
            panic!("no data output");
        };
        assert_eq!(*d.symbols, crate::prbs::ssprq());
        let Some(Signal::Electrical(rx)) = e.output("rxf", "out") else {
            panic!("no receiver output");
        };
        assert_eq!(rx.base.len(), crate::prbs::SSPRQ_LEN * 8);
    }

    #[test]
    fn prbs15q_link_runs_on_a_32767_symbol_grid() {
        let e = lane_with("prbs15q", crate::prbs::PRBS15Q_LEN).expect("PRBS15Q link runs");
        let Some(Signal::Data(d)) = e.output("src", "out") else {
            panic!("no data output");
        };
        assert_eq!(
            *d.symbols,
            crate::prbs::prbs15q(crate::prbs::PRBS15_DEFAULT_SEED)
        );
        assert!(lane_with("prbs15q", crate::signal::PATTERN_PERIOD).is_err());
    }

    #[test]
    fn ssprq_on_the_default_grid_is_an_error() {
        let err = lane_with("ssprq", crate::signal::PATTERN_PERIOD)
            .err()
            .expect("must fail");
        assert!(
            err.contains("pattern_length") && err.contains("65535"),
            "{err}"
        );
        assert!(lane_with("ssprq-typo", crate::signal::PATTERN_PERIOD).is_err());
    }
}

// Single-mode IM/DD (docs/model/eml.md, smf.md; validation V22)
mod single_mode {
    use super::*;
    use crate::config::DispersionSpec;
    use crate::units::C0;
    use num_complex::Complex64;
    use std::f64::consts::PI;

    /// EML → SMF → PIN → receiver output.
    fn link(eml: serde_json::Value, smf: serde_json::Value) -> GraphEngine {
        link_at(eml, smf, Level::Power)
    }

    fn link_at(eml: serde_json::Value, smf: serde_json::Value, level: Level) -> GraphEngine {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.settings.level = level;
        g.node("src", "prbs13q", json!({}))
            .node("drv", "driver", json!({}))
            .node("eml", "eml", eml)
            .node("fib", "smf", smf)
            .node(
                "pin",
                "pin",
                json!({ "responsivity": 0.8, "responsivity_wavelength": 1310e-9 }),
            )
            .node("rx", "receiver_output", json!({}))
            .wire("src.out", "drv.in")
            .wire("drv.out", "eml.in")
            .wire("eml.out", "fib.in")
            .wire("fib.out", "pin.in")
            .wire("pin.out", "rx.in");
        let mut e = GraphEngine::new(g);
        e.run().expect("single-mode link runs");
        e
    }

    /// V22a: the IEEE 802.3 dispersion formula with the worst-case fibers reproduces the
    /// published limits: 400GBASE-FR4, 2 km, 1264.5 … 1337.5 nm: −11.7 / +6.6 ps/nm
    /// (802.3cu, S₀ = 0.092); and the 10 km CWDM / 800 GHz table of stassar_cu_adhoc_041719
    /// (S₀ = 0.093).
    #[test]
    fn v22a_ieee_dispersion_limits() {
        let ps_nm = |d: DispersionSpec, lam: f64, km: f64| d.at(lam) * km * 1e3 * 1e3; // s/m² · m → ps/nm
        let (lo, hi) = (DispersionSpec::IEEE_MIN, DispersionSpec::IEEE_MAX);
        assert!((ps_nm(lo, 1264.5e-9, 2.0) - -11.7).abs() < 0.05);
        assert!((ps_nm(hi, 1337.5e-9, 2.0) - 6.6).abs() < 0.05);
        let s093 = |l0: f64| DispersionSpec {
            zero_dispersion_wavelength: l0,
            dispersion_slope: 93.0,
        };
        // Short wavelengths with the most negative fiber (λ₀ = 1324 nm), long ones with the most
        // positive (λ₀ = 1300 nm), as in the table.
        for (lam, l0, want) in [
            (1264.5e-9, 1324e-9, -59.4),
            (1277.5e-9, 1324e-9, -45.7),
            (1324.5e-9, 1300e-9, 22.2),
            (1337.5e-9, 1300e-9, 33.4),
            (1294.53e-9, 1324e-9, -28.4),
            (1296.59e-9, 1324e-9, -26.3),
            (1308.09e-9, 1300e-9, 7.5),
            (1310.19e-9, 1300e-9, 9.4),
        ] {
            let got = ps_nm(s093(l0), lam, 10.0);
            assert!(
                (got - want).abs() < 0.06,
                "{lam:e} λ0 {l0:e}: {got:.2} vs {want}"
            );
        }
    }

    /// The preset's own (mode-solver) dispersion is that of a G.652 fiber: λ₀ in 1300 … 1324 nm
    /// and S₀ below 0.092 ps/(nm²·km); single mode across the O-band.
    #[test]
    fn smf_preset_is_g652() {
        let f = crate::config::SmfType::G652.config();
        let d = |lam: f64| {
            let set = crate::modes::solve(&crate::modes::SolverParams::from_fiber(&f, lam));
            assert_eq!(
                set.modes.iter().filter(|m| m.l == 0).count(),
                1,
                "one LP0m mode at {lam:e}"
            );
            set.modes[0].chromatic_slope
        };
        let (d1, d2) = (d(1300e-9), d(1324e-9));
        // Zero crossing by linear interpolation; slope from the two points.
        let l0 = 1300e-9 - d1 * (24e-9) / (d2 - d1);
        let s0 = (d2 - d1) / 24e-9; // s/m³
        assert!((1300e-9..=1324e-9).contains(&l0), "λ0 = {l0:e}");
        assert!(s0 > 60.0 && s0 <= 92.0, "S0 = {s0} s/m³");
    }

    /// V22b: the detected power of EML → SMF is T·(cos θ − α sin θ)·G × the emitted power,
    /// θ = π λ² f² D L / c, for α = 0, ±1, 2 and both signs of D (exact, up to rounding). G is
    /// the laser-linewidth broadening exp(−2π²f²σ²), σ = |D L|·Δλ_rms (< 10⁻⁶ here).
    #[test]
    fn v22b_chirp_dispersion_transfer() {
        for (alpha, disp) in [
            (0.0, DispersionSpec::IEEE_MIN),
            (1.0, DispersionSpec::IEEE_MIN),
            (-1.0, DispersionSpec::IEEE_MAX),
            (2.0, DispersionSpec::IEEE_MAX),
        ] {
            let lam = 1271e-9;
            let len = 10e3;
            let e = link(
                json!({ "rin_enabled": false, "eml": { "wavelength": lam, "chirp_alpha": alpha } }),
                json!({ "length": len, "dispersion": disp }),
            );
            let grid = e.grid();
            let Some(Signal::Optical(w)) = e.output("fib", "out") else {
                panic!()
            };
            let c = &w.forward.contributions[0];
            let h = c.transfer(None, &grid);
            let t = c.transmission();
            let dl = disp.at(lam) * len;
            let (n, fs) = (grid.n(), grid.fs());
            let sigma = dl.abs() * c.source.spectral_width_rms;
            let mut worst: f64 = 0.0;
            for (k, hk) in h.iter().enumerate() {
                let f = crate::dsp::freq(k, n, fs);
                let th = PI * lam * lam * f * f * dl / C0;
                let g = (-2.0 * PI * PI * f * f * sigma * sigma).exp();
                assert!(1.0 - g < 1e-6);
                let want = Complex64::new(t * g * (th.cos() - alpha * th.sin()), 0.0);
                worst = worst.max((hk - want).norm() / t);
            }
            assert!(worst < 1e-12, "α {alpha}: {worst:e}");
            // First notch in closed form: θ = π/2 − arctan α for D > 0, and
            // |θ| = π/2 + arctan α for D < 0.
            let th1 = if dl > 0.0 {
                PI / 2.0 - alpha.atan()
            } else {
                PI / 2.0 + alpha.atan()
            };
            let f1 = (th1 * C0 / (PI * lam * lam * dl.abs())).sqrt();
            let th = PI * lam * lam * f1 * f1 * dl / C0;
            assert!((th.cos() - alpha * th.sin()).abs() < 1e-12);
        }
    }

    /// Without fiber dispersion (D·L = 0) the EML link is the back-to-back link: the
    /// transfer is the plain power transmission, and a VCSEL source is unaffected by the
    /// chirp path.
    #[test]
    fn no_dispersion_no_chirp_effect() {
        let zero = DispersionSpec {
            zero_dispersion_wavelength: 1310e-9,
            dispersion_slope: 92.0,
        };
        let e = link(
            json!({ "rin_enabled": false, "eml": { "chirp_alpha": 3.0 } }),
            json!({ "length": 2000.0, "dispersion": zero }),
        );
        let grid = e.grid();
        let Some(Signal::Optical(w)) = e.output("fib", "out") else {
            panic!()
        };
        let c = &w.forward.contributions[0];
        let h = c.transfer(None, &grid);
        let t = c.transmission();
        assert!(h
            .iter()
            .all(|x| (x - Complex64::new(t, 0.0)).norm() < 1e-12 * t));
        // 2 km at 0.4 dB/km, coupling of the 4.6 µm beam to LP01 ≈ 99 %.
        assert!((t / (db_to_lin(-0.8)) - 1.0).abs() < 0.02, "T = {t}");
        let Some(Report::Transmitter { tx }) = e.report("eml") else {
            panic!()
        };
        assert!(
            (tx.vcsel_bandwidth / 40e9 - 1.0).abs() < 1e-3,
            "Butterworth −3 dB at 40 GHz"
        );
    }

    /// Noiseless detected power spectrum at the PIN (A/W-weighted current / R).
    fn detected(e: &GraphEngine) -> Vec<Complex64> {
        let Some(Signal::Electrical(x)) = e.output("pin", "out") else {
            panic!()
        };
        x.spectrum_unscaled().to_vec()
    }

    /// V23a: the field model (`Field` level) and the small-signal model (`Power`) agree in the
    /// small-signal limit; their difference shrinks ∝ the modulation depth; the mean power is
    /// the same (dispersion is lossless); without chirp and dispersion they are identical.
    #[test]
    fn v23a_field_matches_small_signal_limit() {
        let lam = 1271e-9;
        let disp = json!({ "length": 10e3, "dispersion": DispersionSpec::IEEE_MIN });
        let err = |er: f64, alpha: f64| {
            let eml = json!({ "rin_enabled": false, "er_db": er, "eml": { "wavelength": lam, "chirp_alpha": alpha } });
            let a = detected(&link_at(eml.clone(), disp.clone(), Level::Power));
            let b = detected(&link_at(eml, disp.clone(), Level::Field));
            assert!(
                (a[0].re / b[0].re - 1.0).abs() < 1e-9,
                "mean power {} vs {}",
                a[0].re,
                b[0].re
            );
            // AC difference relative to the AC content.
            let num: f64 = a
                .iter()
                .zip(&b)
                .skip(1)
                .map(|(x, y)| (x - y).norm_sqr())
                .sum();
            let den: f64 = a.iter().skip(1).map(|x| x.norm_sqr()).sum();
            (num / den).sqrt()
        };
        for alpha in [0.0, 1.0, -1.0] {
            let (e1, e2) = (err(0.4, alpha), err(0.1, alpha));
            assert!(e1 < 0.05, "α {alpha}: {e1}");
            // Modulation depth m ∝ ER − 1: 4× smaller ER (in dB) → ≈ 4× smaller error.
            assert!(e2 < 0.35 * e1, "α {alpha}: {e1:e} → {e2:e}");
        }
        // No dispersion: both levels give the same detected power.
        let zero = json!({ "length": 2000.0, "dispersion": { "zero_dispersion_wavelength": lam, "dispersion_slope": 92.0 } });
        let eml = json!({ "rin_enabled": false, "eml": { "wavelength": lam, "chirp_alpha": 2.0 } });
        let a = detected(&link_at(eml.clone(), zero.clone(), Level::Power));
        let b = detected(&link_at(eml, zero, Level::Field));
        assert!(a
            .iter()
            .zip(&b)
            .all(|(x, y)| (x - y).norm() <= 1e-12 * a[0].norm()));
    }
}

// Polarization (signal-spec 8.6 P1–P4; docs/model/polarizer.md, waveplate.md, pbs.md, pbc.md,
// poincare-analyzer.md; validation V24)
mod polarization {
    use super::*;
    use std::f64::consts::PI;

    fn base(level: &str) -> GraphConfig {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.settings.level = serde_json::from_value(json!(level)).unwrap();
        g
    }

    /// Two EMLs with independent patterns, linear X and Y (`stokes` [1, ±1, 0, 0]), into a PBC.
    fn two_lasers(g: &mut GraphConfig) {
        g.node("s1", "prbs13q", json!({ "seed": 1 }))
            .node("s2", "prbs13q", json!({ "seed": 77 }))
            .node("d1", "driver", json!({}))
            .node("d2", "driver", json!({}))
            .node(
                "ex",
                "eml",
                json!({ "rin_enabled": false, "stokes": [1.0, 1.0, 0.0, 0.0] }),
            )
            .node(
                "ey",
                "eml",
                json!({ "rin_enabled": false, "p_avg_dbm": 2.0, "stokes": [1.0, -1.0, 0.0, 0.0] }),
            )
            .node("pbc", "pbc", json!({ "extinction_db": 300.0 }))
            .wire("s1.out", "d1.in")
            .wire("s2.out", "d2.in")
            .wire("d1.out", "ex.in")
            .wire("d2.out", "ey.in")
            .wire("ex.out", "pbc.x")
            .wire("ey.out", "pbc.y");
    }

    fn tx_power(e: &GraphEngine, id: &str) -> Vec<f64> {
        let Some(Report::Transmitter { tx }) = e.report(id) else {
            panic!()
        };
        tx.power.clone()
    }

    fn detected(e: &GraphEngine, id: &str) -> Vec<f64> {
        let Some(Report::Detection(d)) = e.report(id) else {
            panic!()
        };
        d.p_det.to_vec()
    }

    fn poincare(e: &GraphEngine, id: &str) -> serde_json::Value {
        let Some(Report::Data { value, .. }) = e.report(id) else {
            panic!()
        };
        (**value).clone()
    }

    /// V24a polmux crosstalk: a half-wave plate at φ/2 rotates the two channels by φ; behind the
    /// PBS the `x` detector sees exactly cos²φ·P_X(t) + sin²φ·P_Y(t), at both levels, with and
    /// without 2 km of fiber in between.
    #[test]
    fn v24a_polmux_crosstalk_is_sin2() {
        for (level, fiber) in [("stokes", false), ("field", false), ("field", true)] {
            for phi in [0.0, 0.2, PI / 4.0, 1.0] {
                let mut g = base(level);
                two_lasers(&mut g);
                g.node(
                    "hw",
                    "waveplate",
                    json!({ "retardance": 0.5, "angle": phi / 2.0 }),
                )
                .node("pbs", "pbs", json!({ "extinction_db": 300.0 }))
                .node(
                    "pin",
                    "pin",
                    json!({ "responsivity": 0.8, "shot_noise": false }),
                )
                .node("rx", "receiver_output", json!({}))
                .wire("hw.out", "pbs.in")
                .wire("pbs.x", "pin.in")
                .wire("pin.out", "rx.in");
                if fiber {
                    g.node(
                        "fib",
                        "smf",
                        json!({ "length": 2000.0, "attenuation_db_per_km": 0.0 }),
                    )
                    .wire("pbc.out", "fib.in")
                    .wire("fib.out", "hw.in");
                } else {
                    g.wire("pbc.out", "hw.in");
                }
                let mut e = GraphEngine::new(g);
                e.run()
                    .unwrap_or_else(|err| panic!("{level} {fiber}: {err}"));
                let (px, py, d) = (tx_power(&e, "ex"), tx_power(&e, "ey"), detected(&e, "pin"));
                let (c2, s2) = (phi.cos().powi(2), phi.sin().powi(2));
                // With the fiber: launch coupling (same for both) and the fiber's delay.
                let scale = if fiber {
                    d.iter().sum::<f64>()
                        / (c2 * px.iter().sum::<f64>() + s2 * py.iter().sum::<f64>())
                } else {
                    1.0
                };
                if !fiber {
                    let worst = px
                        .iter()
                        .zip(&py)
                        .zip(&d)
                        .map(|((a, b), x)| (x - (c2 * a + s2 * b)).abs())
                        .fold(0.0, f64::max);
                    assert!(
                        worst < 1e-12 * py.iter().fold(0.0f64, |m, v| m.max(*v)),
                        "{level} φ {phi}: {worst:e}"
                    );
                } else {
                    assert!((scale - 1.0).abs() < 0.01, "coupling {scale}");
                    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
                    let want = scale * (c2 * mean(&px) + s2 * mean(&py));
                    assert!((mean(&d) / want - 1.0).abs() < 1e-9);
                }
            }
        }
    }

    /// P2 (Malus) and the extinction floor; P1 (no polarization optics: same result at every
    /// level); polarization components refuse the `power` level.
    #[test]
    fn p1_p2_malus_and_levels() {
        let one = |level: &str, angle: Option<f64>, stokes: [f64; 4]| {
            let mut g = base(level);
            g.node("s", "prbs13q", json!({}))
                .node("d", "driver", json!({}))
                .node(
                    "e",
                    "eml",
                    json!({ "rin_enabled": false, "stokes": stokes }),
                )
                .node("pin", "pin", json!({ "shot_noise": false }))
                .node("rx", "receiver_output", json!({}))
                .wire("s.out", "d.in")
                .wire("d.out", "e.in")
                .wire("pin.out", "rx.in");
            match angle {
                Some(a) => {
                    g.node(
                        "pol",
                        "polarizer",
                        json!({ "angle": a, "extinction_db": 30.0 }),
                    )
                    .wire("e.out", "pol.in")
                    .wire("pol.out", "pin.in");
                }
                None => {
                    g.wire("e.out", "pin.in");
                }
            }
            let mut e = GraphEngine::new(g);
            e.run().map(|_| {
                let d = detected(&e, "pin");
                d.iter().sum::<f64>() / d.len() as f64
            })
        };
        let lin = [1.0, 1.0, 0.0, 0.0];
        let p0 = one("power", None, lin).unwrap();
        for l in ["stokes", "field"] {
            assert!(
                (one(l, None, lin).unwrap() / p0 - 1.0).abs() < 1e-12,
                "P1 {l}"
            );
            for th in [0.0f64, 0.3, 1.0] {
                let want = th.cos().powi(2) * (1.0 - 1e-3) + 1e-3;
                let got = one(l, Some(th), lin).unwrap() / p0;
                assert!(
                    (got - want).abs() < 1e-9,
                    "Malus {l} θ {th}: {got} vs {want}"
                );
            }
            // Unpolarized light: half.
            let un = one(l, Some(0.7), [1.0, 0.0, 0.0, 0.0]).unwrap() / p0;
            assert!((un - 0.5 * (1.0 + 1e-3)).abs() < 1e-9, "{l}: {un}");
        }
        let err = one("power", Some(0.0), lin).unwrap_err().to_string();
        assert!(err.contains("Signal level"), "{err}");
    }

    /// P5 paddle polarization controller: the bend retardance reproduces Lefèvre's example
    /// (Ø80 µm fiber, R 0.85 cm, 663 nm: 2 turns ≈ λ/2, 1 turn ≈ λ/4); the controller is
    /// unitary; λ/4 · λ/2 · λ/4 paddles take H to any target state (ψ, χ) with the angles
    /// (0, (ψ + χ)/2, ψ); the retardance scales as 1/λ.
    #[test]
    fn p5_polarization_controller() {
        use crate::polarization::{bend_retardance, PolarizationControllerParams};
        let half = bend_retardance(0.133, 2.0, 80e-6, 1.7e-2, 0.663e-6);
        assert!((half - 0.5).abs() < 0.03, "{half}");
        assert!((bend_retardance(0.133, 1.0, 80e-6, 1.7e-2, 0.663e-6) - half / 2.0).abs() < 1e-12);
        let p = PolarizationControllerParams::default();
        let (r1310, r1550) = (p.retardances(1310e-9), p.retardances(1550e-9));
        assert!(
            (r1310[1] - 0.534).abs() < 0.002 && (r1310[0] - r1310[1] / 2.0).abs() < 1e-12,
            "{r1310:?}"
        );
        assert!((r1310[1] * 1310.0 - r1550[1] * 1550.0).abs() < 1e-9);

        let lambda = 1310e-9;
        // Loop diameter for exactly 1/12 wave per loop, so 3 / 6 / 3 loops are λ/4 · λ/2 · λ/4.
        let d_exact = 12.0 * PI * 0.133 * 125e-6 * 125e-6 / lambda;
        let analyze = |angles: [f64; 3], loop_diameter: f64| {
            let mut g = base("field");
            g.node("s1", "prbs13q", json!({}))
                .node("d1", "driver", json!({}))
                .node("ex", "eml", json!({ "rin_enabled": false, "stokes": [1.0, 1.0, 0.0, 0.0], "eml": { "wavelength": lambda } }))
                .node("pc", "polarization_controller", json!({ "angles": angles, "loop_diameter": loop_diameter }))
                .node("pa", "poincare_analyzer", json!({ "symbols": 8 }))
                .wire("s1.out", "d1.in")
                .wire("d1.out", "ex.in")
                .wire("ex.out", "pc.in")
                .wire("pc.out", "pa.in");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            let r = poincare(&e, "pa");
            let s: Vec<f64> = r["stokes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            (
                s,
                r["dop"].as_f64().unwrap(),
                r["average_power"].as_f64().unwrap(),
            )
        };
        let (_, _, p0) = analyze([0.0; 3], d_exact);
        for (psi, chi) in [(0.3, 0.0), (-0.7, 0.2), (1.1, -0.35), (0.0, PI / 4.0)] {
            let (s, dop, pw) = analyze([0.0, (psi + chi) / 2.0, psi], d_exact);
            let want = [
                (2.0 * chi).cos() * (2.0 * psi).cos(),
                (2.0 * chi).cos() * (2.0 * psi).sin(),
            ];
            assert!((dop - 1.0).abs() < 1e-9 && (pw - p0).abs() < 1e-12 * p0);
            assert!(
                (s[0] - want[0]).abs() < 1e-9 && (s[1] - want[1]).abs() < 1e-9,
                "{psi} {chi}: {s:?}"
            );
            assert!(
                (s[2].abs() - (2.0 * chi).sin().abs()).abs() < 1e-9,
                "{psi} {chi}: {s:?}"
            );
        }
        // Default paddles (not exact waveplates) with all paddles at 0: H is an eigenstate.
        let (s, dop, _) = analyze([0.0; 3], 0.056);
        assert!((s[0] - 1.0).abs() < 1e-9 && (dop - 1.0).abs() < 1e-9);
        // Parameter checks.
        let bad = PolarizationControllerParams {
            angles: vec![0.0; 2],
            ..Default::default()
        };
        assert!(bad.check().is_err());
    }

    /// P3/P4 and the sphere: equal orthogonal sources give DOP 0; a quarter-wave plate at 45°
    /// turns linear 0° into circular (s₃ = ±1); a half-wave plate at θ maps linear 0° to linear
    /// 2θ; a fiber rotation keeps power and DOP; the trajectory of two PAM-4 channels on X and
    /// Y lies on the s₁ axis.
    #[test]
    fn p3_p4_poincare_analyzer() {
        let analyze = |plate: Option<(f64, f64)>, two: bool, rotation: bool| {
            let mut g = base("field");
            if two {
                two_lasers(&mut g);
                g.nodes.iter_mut().find(|n| n.id == "ey").unwrap().params["p_avg_dbm"] = json!(1.0);
            } else {
                g.node("s1", "prbs13q", json!({}))
                    .node("d1", "driver", json!({}))
                    .node(
                        "ex",
                        "eml",
                        json!({ "rin_enabled": false, "stokes": [1.0, 1.0, 0.0, 0.0] }),
                    )
                    .node("pbc", "polarizer", json!({ "extinction_db": 300.0 }))
                    .wire("s1.out", "d1.in")
                    .wire("d1.out", "ex.in")
                    .wire("ex.out", "pbc.in");
            }
            let mut last = "pbc.out".to_string();
            if let Some((r, a)) = plate {
                g.node("wp", "waveplate", json!({ "retardance": r, "angle": a }))
                    .wire(&last, "wp.in");
                last = "wp.out".into();
            }
            if rotation {
                g.node(
                    "fib",
                    "smf",
                    json!({ "length": 1000.0, "rotation": { "seed": 5 } }),
                )
                .wire(&last, "fib.in");
                last = "fib.out".into();
            }
            g.node("pa", "poincare_analyzer", json!({ "symbols": 64 }))
                .wire(&last, "pa.in");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            poincare(&e, "pa")
        };
        let v = |x: &serde_json::Value| -> Vec<f64> {
            x.as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_f64().unwrap())
                .collect()
        };
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        // Equal X and Y: DOP 0 on average; every trajectory point on the s₁ axis.
        let r = analyze(None, true, false);
        assert!(r["dop"].as_f64().unwrap() < 0.02, "{}", r["dop"]);
        let (s2, s3) = (v(&r["trajectory"]["s2"]), v(&r["trajectory"]["s3"]));
        assert!(s2.iter().chain(&s3).all(|x| x.abs() < 1e-9));
        assert!(v(&r["trajectory"]["s1"]).iter().any(|x| x.abs() > 0.05));
        // λ/4 at 45°: circular.
        let q = analyze(Some((0.25, PI / 4.0)), false, false);
        assert!(
            (v(&q["stokes"])[2].abs() - 1.0).abs() < 1e-9,
            "{}",
            q["stokes"]
        );
        // λ/2 at θ: linear at 2θ.
        let th = 0.3;
        let h = analyze(Some((0.5, th)), false, false);
        assert!(
            close(&v(&h["stokes"]), &[(4.0 * th).cos(), (4.0 * th).sin(), 0.0]),
            "{}",
            h["stokes"]
        );
        // Fiber rotation: unitary.
        let a = analyze(None, false, false);
        let b = analyze(None, false, true);
        assert!((b["dop"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        let pa = a["average_power"].as_f64().unwrap();
        let pb = b["average_power"].as_f64().unwrap();
        assert!(
            pb < pa && pb > 0.9 * pa,
            "only coupling and 0.4 dB loss: {pa} → {pb}"
        );
        assert!(
            !close(&v(&a["stokes"]), &v(&b["stokes"])),
            "the rotation moves the state"
        );
    }
}

// Mode-group division multiplexing over few-mode fiber (docs/model/fmf.md, mode-mux.md,
// mode-demux.md; validation V25, design-document Section 19)
mod sdm {
    use super::*;
    use crate::fiber::{box_spread, FiberChannel};
    use crate::sdm::ModeGroupMuxParams;
    use num_complex::Complex64;
    use serde_json::Value;
    use std::f64::consts::PI;

    const LAMBDA: f64 = 1550e-9;

    /// `n` EMLs at 1550 nm (no RIN) → mode_mux(mux) → fmf(fib) → mode_demux(demux) → one PIN
    /// per demux port.
    fn link(n: usize, mux: Value, fib: Value, demux: Value, ports: usize) -> GraphEngine {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.node("mux", "mode_mux", mux)
            .node("fib", "fmf", fib)
            .node("demux", "mode_demux", demux)
            .wire("mux.out", "fib.in")
            .wire("fib.out", "demux.in");
        for k in 0..n {
            g.node(
                &format!("s{k}"),
                "prbs13q",
                json!({ "seed": 11 + 97 * k as u64 }),
            )
            .node(&format!("d{k}"), "driver", json!({}))
            .node(
                &format!("e{k}"),
                "eml",
                json!({ "rin_enabled": false, "eml": { "wavelength": LAMBDA } }),
            )
            .wire(&format!("s{k}.out"), &format!("d{k}.in"))
            .wire(&format!("d{k}.out"), &format!("e{k}.in"))
            .wire(&format!("e{k}.out"), &format!("mux.in{k}"));
        }
        for k in 0..ports {
            g.node(&format!("pin{k}"), "pin", json!({}))
                .wire(&format!("demux.out{k}"), &format!("pin{k}.in"));
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        e
    }

    fn channels(e: &GraphEngine, pin: &str) -> Vec<FiberChannel> {
        let Some(Report::Detection(d)) = e.report(pin) else {
            panic!("no detection report at {pin}")
        };
        d.channels.clone()
    }

    fn fiber_t(length: f64) -> f64 {
        let f = crate::config::FmfType::Graded.config();
        10f64.powf(-f.attenuation_db_per_km * length / 1000.0 / 10.0)
    }

    /// Mode set of the preset at 1550 nm and the orientation-weighted group delay τ_g \[s/m\].
    fn group_delay(g: u32) -> f64 {
        let f = crate::config::FmfType::Graded.config();
        let set = crate::modes::solve(&crate::modes::SolverParams::from_fiber(&f, LAMBDA));
        let (mut num, mut den) = (0.0, 0.0);
        for m in set.modes.iter().filter(|m| m.group == g) {
            num += m.orientations() as f64 * m.group_delay;
            den += m.orientations() as f64;
        }
        num / den
    }

    /// M1: lumped crosstalk only. Receiver k gets Σ_h mux(j→h)·demux(k←h)·T of channel j
    /// (`eq:mg-mux`), exactly; the fiber's six groups are all guided at 1550 nm.
    #[test]
    fn m1_lumped_crosstalk() {
        let p = ModeGroupMuxParams::default();
        let e = link(3, json!({}), json!({ "length": 2000.0 }), json!({}), 3);
        let t = fiber_t(2000.0);
        let frac = |from: u32, to: u32| {
            p.spread(from)
                .iter()
                .find(|x| x.0 == to)
                .map_or(0.0, |x| x.1)
        };
        for k in 0..3 {
            let ch = channels(&e, &format!("pin{k}"));
            assert_eq!(ch.len(), 3, "port {k}: one channel per transmitter");
            for (j, c) in ch.iter().enumerate() {
                let want: f64 = (1..=6)
                    .map(|h| frac(p.groups[j], h) * frac(p.groups[k], h))
                    .sum::<f64>()
                    * t;
                assert!(
                    (c.transmission - want).abs() < 1e-12 * want.max(1e-12),
                    "port {k} from channel {j}: {} vs {want}",
                    c.transmission
                );
            }
            // Wanted channel ≈ (1 − n·x)²·IL², neighbours ≈ 2x·IL² (−17 dB).
            let xt = 10.0
                * (ch
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != k)
                    .map(|(_, c)| c.transmission)
                    .fold(0.0, f64::max)
                    / ch[k].transmission)
                    .log10();
            assert!(
                (-17.5..-16.5).contains(&xt),
                "port {k}: crosstalk {xt:.2} dB"
            );
        }
    }

    /// M2: distributed coupling, one group launched. At the adjacent port the channel is κL·T
    /// with a box-shaped delay spread |τ₁ − τ₂|·L around (τ₁ + τ₂)L/2, exactly; at the launched
    /// port T·(1 − κL).
    #[test]
    fn m2_distributed_coupling_box() {
        let (len, xt) = (2000.0, -20.0);
        let kl = 10f64.powf(xt / 10.0) * len / 1000.0;
        let ideal = json!({ "groups": [1], "insertion_loss_db": 0.0, "crosstalk_db": -200.0 });
        let e = link(
            1,
            ideal,
            json!({ "length": len, "crosstalk_db_per_km": xt }),
            json!({ "groups": [1, 2], "insertion_loss_db": 0.0, "crosstalk_db": -200.0 }),
            2,
        );
        let t = fiber_t(len);
        let direct = &channels(&e, "pin0")[0];
        let coupled = &channels(&e, "pin1")[0];
        assert!(
            (direct.transmission - t * (1.0 - kl)).abs() < 1e-12,
            "{}",
            direct.transmission
        );
        assert!(
            (coupled.transmission - t * kl).abs() < 1e-12,
            "{}",
            coupled.transmission
        );
        let (t1, t2) = (group_delay(1), group_delay(2));
        let big = coupled.terms.iter().map(|t| t.weight).fold(0.0, f64::max);
        let main: Vec<_> = coupled
            .terms
            .iter()
            .filter(|t| t.weight > 1e-9 * big)
            .collect();
        assert_eq!(main.len(), 1, "{:?}", coupled.terms);
        let term = main[0];
        assert!(
            (term.spread - (t2 - t1).abs() * len).abs() < 1e-18,
            "{:e}",
            term.spread
        );
        assert!(
            (coupled.mean_delay - 0.5 * (t1 + t2) * len).abs() < 1e-15,
            "{:e}",
            coupled.mean_delay
        );
        for f in [1e9, 13e9, 26.5e9, 53e9] {
            let h = coupled.response(f);
            let want = t * kl * box_spread(f, (t2 - t1).abs() * len);
            // 1e-8: the EML's chromatic Gaussian factor (σ < 1 fs) is left out of `want`.
            assert!(
                (h - Complex64::new(want, 0.0)).norm() < 1e-8 * t * kl,
                "{f:e}: {h} vs {want}"
            );
        }
    }

    /// M2b: the first-order solution against the exact two-group coupled-power equations
    /// dP/dz = [[−j2πfτ₁ − κ, κ], [κ, −j2πfτ₂ − κ]]·P (2×2 matrix exponential per frequency):
    /// the difference is O((κL)²).
    #[test]
    fn m2b_first_order_vs_exact_coupled_power() {
        let (t1, t2, l) = (4.9e-6, 4.9e-6 + 25e-15, 5000.0);
        for kl in [0.001, 0.01, 0.05] {
            let k = kl / l;
            let mut worst: f64 = 0.0;
            for i in 0..=200 {
                let f = 100e9 * i as f64 / 200.0;
                let w = 2.0 * PI * f;
                // A = [[a, k], [k, d]]; e^{AL} via eigenvalues (A symmetric complex).
                let a = Complex64::new(-k, -w * t1);
                let d = Complex64::new(-k, -w * t2);
                let m = (a + d) / 2.0;
                let q = ((a - d) * (a - d) / 4.0 + k * k).sqrt();
                let (l1, l2) = (m + q, m - q);
                // Off-diagonal element of e^{AL}: k·(e^{λ1 L} − e^{λ2 L})/(λ1 − λ2).
                let exact = k * ((l1 * l).exp() - (l2 * l).exp()) / (l1 - l2);
                let first = Complex64::from_polar(
                    kl * box_spread(f, (t2 - t1) * l),
                    -w * 0.5 * (t1 + t2) * l,
                );
                worst = worst.max((exact - first).norm());
            }
            assert!(
                worst < 1.5 * kl * kl,
                "κL = {kl}: max |exact − first order| = {worst:e}"
            );
        }
    }

    /// M3: power is conserved over all groups (first order, per span): group 2 launched, all
    /// six groups demultiplexed, no attenuation.
    #[test]
    fn m3_power_conservation() {
        let ideal =
            |g: Value| json!({ "groups": g, "insertion_loss_db": 0.0, "crosstalk_db": -200.0 });
        let e = link(
            1,
            ideal(json!([2])),
            json!({ "length": 3000.0, "attenuation_db_per_km": 0.0, "crosstalk_db_per_km": -18.0 }),
            ideal(json!([1, 2, 3, 4, 5, 6])),
            6,
        );
        let total: f64 = (0..6)
            .map(|k| {
                channels(&e, &format!("pin{k}"))
                    .iter()
                    .map(|c| c.transmission)
                    .sum::<f64>()
            })
            .sum();
        assert!((total - 1.0).abs() < 1e-12, "{total}");
        // Group 2 couples into groups 1 and 3 only (first order).
        let kl = 10f64.powf(-1.8) * 3.0;
        for (k, want) in [(0, kl), (1, 1.0 - 2.0 * kl), (2, kl), (3, 0.0)] {
            let got: f64 = channels(&e, &format!("pin{k}"))
                .iter()
                .map(|c| c.transmission)
                .sum();
            assert!(
                (got - want).abs() < 1e-12,
                "group {}: {got} vs {want}",
                k + 1
            );
        }
    }

    /// Errors: a fiber before the multiplexer, free-space light at the demultiplexer, too much
    /// coupling for the first-order model.
    #[test]
    fn m5_mmf_preset_with_group_coupling() {
        // The OM4 preset with coupling: same physics plus mode_coupling; without it unchanged.
        let with =
            crate::components::MmfParams::fiber(&json!({ "crosstalk_db_per_km": -25.0 })).unwrap();
        let without = crate::components::MmfParams::fiber(&json!({})).unwrap();
        assert_eq!(without, crate::config::MmfType::Om4.config());
        assert_eq!(with.mode_coupling.unwrap().crosstalk_db_per_km, -25.0);
        assert_eq!(crate::config::MmfType::matching(&with), None);
        assert!(
            crate::components::MmfParams::fiber(&json!({ "crosstalk_db_per_km": 0.0 })).is_err()
        );
        // Group 2 launched into 1 km of OM4 at 1550 nm with −20 dB/km: groups 1 and 3 get κL.
        let ideal =
            |g: Value| json!({ "groups": g, "insertion_loss_db": 0.0, "crosstalk_db": -200.0 });
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.node("s", "prbs13q", json!({}))
            .node("d", "driver", json!({}))
            .node("e", "eml", json!({ "rin_enabled": false, "eml": { "wavelength": LAMBDA } }))
            .node("mux", "mode_mux", ideal(json!([2])))
            .node("fib", "mmf", json!({ "length": 1000.0, "attenuation_db_per_km": 0.0, "crosstalk_db_per_km": -20.0 }))
            .node("demux", "mode_demux", ideal(json!([1, 2, 3])))
            .wire("s.out", "d.in")
            .wire("d.out", "e.in")
            .wire("e.out", "mux.in0")
            .wire("mux.out", "fib.in")
            .wire("fib.out", "demux.in");
        for k in 0..3 {
            g.node(&format!("pin{k}"), "pin", json!({}))
                .wire(&format!("demux.out{k}"), &format!("pin{k}.in"));
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let kl = 0.01;
        for (k, want) in [(0, kl), (1, 1.0 - 2.0 * kl), (2, kl)] {
            let got: f64 = channels(&e, &format!("pin{k}"))
                .iter()
                .map(|c| c.transmission)
                .sum();
            assert!(
                (got - want).abs() < 1e-12,
                "group {}: {got} vs {want}",
                k + 1
            );
        }
    }

    /// Errors: a fiber before the multiplexer, free-space light at the demultiplexer, too much
    /// coupling for the first-order model.
    #[test]
    fn m4_checks() {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.node("s", "prbs13q", json!({}))
            .node("d", "driver", json!({}))
            .node("e", "eml", json!({ "eml": { "wavelength": LAMBDA } }))
            .node("smf", "smf", json!({}))
            .node("mux", "mode_mux", json!({ "groups": [1] }))
            .wire("s.out", "d.in")
            .wire("d.out", "e.in")
            .wire("e.out", "smf.in")
            .wire("smf.out", "mux.in0");
        let mut e = GraphEngine::new(g);
        let err = format!("{:?}", e.run());
        assert!(err.contains("multiplexer directly"), "{err}");
        assert!(crate::sdm::FmfParams::fiber(&json!({ "crosstalk_db_per_km": 0.0 })).is_err());
        assert!(ModeGroupMuxParams {
            groups: vec![1, 1],
            ..Default::default()
        }
        .check()
        .is_err());
    }
}

// Erbium-doped fiber amplifier (docs/model/edfa.md; validation V26, design-document 19.5)
mod edfa {
    use super::*;
    use crate::edfa::{cross_sections, H_PLANCK};
    use crate::units::C0;
    use serde_json::Value;

    const LAMBDA: f64 = 1550e-9;

    fn data(e: &GraphEngine, id: &str) -> Value {
        let Some(Report::Data { value, .. }) = e.report(id) else {
            panic!("no report at {id}")
        };
        (**value).clone()
    }

    /// EML at 1550 nm (`dbm`) → 1 m SMF → EDFA → pin → tia → receiver_output (no receiver
    /// noise unless `rx_noise`).
    fn smf_link(dbm: f64, edfa: Value, rx_noise: bool) -> GraphEngine {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g.node("s", "prbs13q", json!({}))
            .node("d", "driver", json!({}))
            .node(
                "e",
                "eml",
                json!({ "rin_enabled": false, "p_avg_dbm": dbm, "eml": { "wavelength": LAMBDA } }),
            )
            .node("pig", "smf", json!({ "length": 1.0, "attenuation_db_per_km": 0.0 }))
            .node("amp", "edfa", edfa)
            .node(
                "pin",
                "pin",
                json!({ "responsivity": 1.0, "responsivity_wavelength": LAMBDA, "shot_noise": rx_noise }),
            )
            .node("tia", "tia", json!({ "thermal_noise": rx_noise, "transimpedance": 1000.0 }))
            .node("rx", "receiver_output", json!({}))
            .wire("s.out", "d.in")
            .wire("d.out", "e.in")
            .wire("e.out", "pig.in")
            .wire("pig.out", "amp.in")
            .wire("amp.out", "pin.in")
            .wire("pin.out", "tia.in")
            .wire("tia.out", "rx.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        e
    }

    fn smf_mode_set() -> std::sync::Arc<crate::modes::ModeSet> {
        let f = crate::config::SmfType::G652.config();
        std::sync::Arc::new(crate::modes::solve(
            &crate::modes::SolverParams::from_fiber(&f, LAMBDA),
        ))
    }

    /// E1 unpumped, small signal: transmission exp(−σ_a Γ n_t L) with Γ the mode power inside
    /// the doped core (from the mode solver), and the insertion loss.
    #[test]
    fn e1_unpumped_absorption() {
        let (nt, l) = (3e24, 4.0);
        let e = smf_link(
            -40.0,
            json!({ "pump_power": 0.0, "er_density": nt, "length": l, "insertion_loss_db": 1.0 }),
            false,
        );
        let ch = &data(&e, "amp")["channels"][0];
        let set = smf_mode_set();
        let gamma = crate::modes::power_within(&set, &set.modes[0], set.core_radius);
        let (sa, _) = cross_sections(LAMBDA);
        let want = -10.0 * (sa * gamma * nt * l) / 10f64.ln() - 1.0;
        let got = ch["gain_db"].as_f64().unwrap();
        assert!(
            (got - want).abs() < 0.02,
            "gain {got:.3} dB vs {want:.3} dB (Γ = {gamma:.4})"
        );
    }

    /// E2 full inversion (strong 980 nm pump, small signal): gain exp(σ_e Γ n_t L); the ASE per
    /// mode and polarization n_sp·hν·(G − 1) with n_sp = σ_e n₂/(σ_e n₂ − σ_a n₁) ≈ 1, so the
    /// noise figure approaches the quantum limit 2·n_sp (3 dB) plus the input loss.
    #[test]
    fn e2_full_inversion_gain_and_quantum_limit() {
        let (nt, l) = (3e24, 6.0);
        let e = smf_link(
            -40.0,
            json!({ "pump_power": 50.0, "er_density": nt, "length": l, "insertion_loss_db": 0.0, "steps": 400 }),
            false,
        );
        let r = data(&e, "amp");
        let ch = &r["channels"][0];
        let set = smf_mode_set();
        let gamma = crate::modes::power_within(&set, &set.modes[0], set.core_radius);
        let (_, se) = cross_sections(LAMBDA);
        let g_full = se * gamma * nt * l;
        let got = ch["gain_db"].as_f64().unwrap();
        let want = 10.0 * g_full / 10f64.ln();
        // Within 0.05 dB (n₂ < n_t by 1/(τ R_a); the 32-ring overlap differs from Γ by ~10⁻⁴).
        assert!(
            (want - got).abs() < 0.05,
            "gain {got:.3} dB vs fully inverted {want:.3} dB"
        );
        let g = 10f64.powf(got / 10.0);
        let psd = r["ase"][0]["groups"][0]["psd_per_mode"].as_f64().unwrap();
        let hv = H_PLANCK * C0 / LAMBDA;
        let nsp = psd / (hv * (g - 1.0));
        assert!((1.0..1.01).contains(&nsp), "n_sp {nsp}");
        let nf = ch["nf_db"].as_f64().unwrap();
        assert!(
            (nf - 10.0 * (2.0 * nsp).log10()).abs() < 0.05,
            "NF {nf:.3} dB"
        );
    }

    /// E3 saturated gain against the closed-form two-level solution for a confined doping
    /// (Saleh et al. 1990): with uniform intensities over the doped area A_d,
    /// ln(P_k(L)/P_k(0)) = (σ_a + σ_e)_k Γ_k τ/A_d · (Q_in − Q_out)/1 − α_k L, Q = Σ P/(hν), no ASE.
    #[test]
    fn e3_saturation_against_closed_form() {
        let set = smf_mode_set();
        let a = set.core_radius;
        let rho = 0.02; // doped radius / core radius: intensities uniform to < 10⁻³
        let (l, tau) = (8.0, 10e-3);
        // Same α as 3·10²⁴ m⁻³ over the whole core.
        let ad = std::f64::consts::PI * (rho * a).powi(2);
        let psi0 = set.modes[0].field[0].powi(2);
        let gamma_full = crate::modes::power_within(&set, &set.modes[0], a);
        let nt = 3e24 * gamma_full / (psi0 * ad);
        for (dbm, pump) in [(-20.0, 0.05), (0.0, 0.05), (6.0, 0.1)] {
            let e = smf_link(
                dbm,
                json!({ "pump_power": pump, "er_density": nt, "length": l, "insertion_loss_db": 0.0,
                        "doping_radius": rho, "ase": false, "steps": 1000 }),
                false,
            );
            let r = data(&e, "amp");
            let got = r["channels"][0]["gain_db"].as_f64().unwrap();
            // Closed form: lights = signal (1550) and pump (980, LP01 at 980 nm).
            let pset = crate::modes::solve(&crate::modes::SolverParams::from_fiber(
                &crate::config::SmfType::G652.config(),
                980e-9,
            ));
            let gam = |s: &crate::modes::ModeSet| s.modes[0].field[0].powi(2) * ad;
            let ps_in = r["channels"][0]["input_power"].as_f64().unwrap();
            let lights = [(LAMBDA, gam(&set), ps_in), (980e-9, gam(&pset), pump)];
            let hv = |lam: f64| H_PLANCK * C0 / lam;
            let q_in: f64 = lights.iter().map(|x| x.2 / hv(x.0)).sum();
            let out = |q_out: f64| -> Vec<f64> {
                lights
                    .iter()
                    .map(|&(lam, g, p)| {
                        let (sa, se) = cross_sections(lam);
                        p * ((sa + se) * g * tau / ad * (q_in - q_out) - sa * g * nt * l).exp()
                    })
                    .collect()
            };
            let f = |q: f64| {
                out(q)
                    .iter()
                    .zip(&lights)
                    .map(|(p, x)| p / hv(x.0))
                    .sum::<f64>()
                    - q
            };
            let (mut lo, mut hi) = (0.0, q_in * 1e3);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if f(mid) > 0.0 {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            let want = 10.0 * (out(lo)[0] / ps_in).log10();
            assert!(
                (got - want).abs() < 0.01,
                "{dbm} dBm, {pump} W: {got:.4} dB vs closed form {want:.4} dB"
            );
        }
    }

    /// E4 few-mode overlap integrals: unpumped, small signals in groups 1–3 of the few-mode
    /// fiber; each group loses exp(−σ_a Γ_g n_t L) with Γ_g its power inside the doped region
    /// (whole core, then a ring 0.5–1 × core radius), from the mode solver.
    #[test]
    fn e4_few_mode_overlap() {
        let lam = LAMBDA;
        let fset = {
            let f = crate::config::FmfType::Graded.config();
            crate::modes::solve(&crate::modes::SolverParams::from_fiber(&f, lam))
        };
        let (nt, l) = (1e24, 3.0);
        for (inner, outer) in [(0.0, 1.0), (0.5, 1.0)] {
            let mut g = GraphConfig::default();
            g.settings.sps = 8;
            let ideal =
                json!({ "groups": [1, 2, 3], "insertion_loss_db": 0.0, "crosstalk_db": -200.0 });
            g.node("mux", "mode_mux", ideal.clone())
                .node("fib", "fmf", json!({ "length": 1.0, "attenuation_db_per_km": 0.0 }))
                .node("amp", "edfa", json!({ "pump_power": 0.0, "er_density": nt, "length": l, "insertion_loss_db": 0.0,
                                            "doping_inner_radius": inner, "doping_radius": outer }))
                .wire("mux.out", "fib.in")
                .wire("fib.out", "amp.in");
            for k in 0..3 {
                g.node(&format!("s{k}"), "prbs13q", json!({ "seed": 3 + k as u64 }))
                    .node(&format!("d{k}"), "driver", json!({}))
                    .node(&format!("e{k}"), "eml", json!({ "rin_enabled": false, "p_avg_dbm": -40.0, "eml": { "wavelength": lam } }))
                    .wire(&format!("s{k}.out"), &format!("d{k}.in"))
                    .wire(&format!("d{k}.out"), &format!("e{k}.in"))
                    .wire(&format!("e{k}.out"), &format!("mux.in{k}"));
            }
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            let r = data(&e, "amp");
            let (sa, _) = cross_sections(lam);
            let a = fset.core_radius;
            for grp in 1..=3u32 {
                let (mut num, mut den) = (0.0, 0.0);
                for m in fset.modes.iter().filter(|m| m.group == grp) {
                    let w = m.orientations() as f64;
                    let inside = crate::modes::power_within(&fset, m, outer * a)
                        - if inner > 0.0 {
                            crate::modes::power_within(&fset, m, inner * a)
                        } else {
                            0.0
                        };
                    num += w * inside;
                    den += w;
                }
                let gamma = num / den;
                let want = -10.0 * sa * gamma * nt * l / 10f64.ln();
                let ch = r["channels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|c| c["group"].as_u64() == Some(grp as u64))
                    .map(|c| c["gain_db"].as_f64().unwrap())
                    .fold(f64::MIN, f64::max);
                assert!(
                    (ch - want).abs() < 0.03,
                    "doping {inner}–{outer}, group {grp}: {ch:.3} vs {want:.3} dB (Γ {gamma:.3})"
                );
            }
        }
    }

    /// E5 beat noise at the receiver: σ² = Z²·(fs/2)·(4R²S·P̄ + 2·2R²S²B_o) for one spatial
    /// mode (two polarizations), S the ASE per mode and polarization at the receiver
    /// (`eq:edfa-beat`), white noise without a receive filter; and the ASE power adds to the
    /// detected power.
    #[test]
    fn e5_ase_beat_noise() {
        let e = smf_link(
            -20.0,
            json!({ "pump_power": 0.1, "filter_bandwidth": 100e9 }),
            false,
        );
        let r = data(&e, "amp");
        let s = r["ase"][0]["groups"][0]["psd_per_mode"].as_f64().unwrap();
        let p_sig = r["channels"][0]["output_power"].as_f64().unwrap();
        let bo = 100e9;
        let Some(Report::Receiver(m)) = e.report("rx") else {
            panic!()
        };
        let fs = 53.125e9 * 8.0;
        let var: f64 = m.sigma.iter().map(|x| x * x).sum::<f64>() / m.sigma.len() as f64;
        let z = 1000.0;
        let want = z * z * 0.5 * fs * (4.0 * s * p_sig + 2.0 * 2.0 * s * s * bo);
        assert!((var / want - 1.0).abs() < 1e-6, "σ² {var:e} vs {want:e}");
        let Some(Report::Detection(d)) = e.report("pin") else {
            panic!()
        };
        let p_det = d.p_det.iter().sum::<f64>() / d.p_det.len() as f64;
        let p_ase = 2.0 * s * bo;
        assert!(
            (p_det - p_sig - p_ase).abs() < 1e-9 * p_det,
            "{p_det:e} vs {:e}",
            p_sig + p_ase
        );
    }
}

// Polarization-mode dispersion (docs/model/smf.md "PMD"; validation V27)
mod pmd {
    use super::*;
    use crate::pmd::{principal_states, PmdChain, PmdSpec};
    use std::f64::consts::PI;

    /// EML (linear at 22.5° so both principal states are excited) → smf with PMD → [pbs x] →
    /// pin; returns the detected power and the analyzer's report.
    fn run(
        level: &str,
        pmd: Option<PmdSpec>,
        pbs: bool,
        length: f64,
    ) -> (Vec<f64>, serde_json::Value) {
        let mut g = GraphConfig::default();
        g.settings.sps = 16;
        g.settings.level = serde_json::from_value(json!(level)).unwrap();
        // Zero dispersion at the source (1310 nm): the field and power models then agree
        // without PMD, and any difference is PMD.
        let mut smf = json!({ "length": length,
            "dispersion": { "zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0 } });
        if let Some(p) = pmd {
            smf["pmd"] = serde_json::to_value(p).unwrap();
        }
        let s = (PI / 4.0).sin();
        g.node("s", "prbs13q", json!({}))
            .node("d", "driver", json!({}))
            .node(
                "e",
                "eml",
                json!({ "rin_enabled": false, "stokes": [1.0, s, s, 0.0],
                                       "eml": { "chirp_alpha": 0.0 } }),
            )
            .node("f", "smf", smf)
            .node("pin", "pin", json!({ "shot_noise": false }))
            .wire("s.out", "d.in")
            .wire("d.out", "e.in")
            .wire("e.out", "f.in");
        if level != "power" {
            g.node("pa", "poincare_analyzer", json!({ "symbols": 8 }))
                .wire("f.out", "pa.in");
        }
        if pbs {
            g.node("pbs", "pbs", json!({ "extinction_db": 300.0 }))
                .wire("f.out", "pbs.in")
                .wire("pbs.x", "pin.in");
        } else {
            g.wire("f.out", "pin.in");
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Detection(d)) = e.report("pin") else {
            panic!()
        };
        let r = match e.report("pa") {
            Some(Report::Data { value, .. }) => (**value).clone(),
            _ => serde_json::Value::Null,
        };
        (d.p_det.to_vec(), r)
    }

    /// The spec giving one section of exactly `samples` samples of DGD over `length`.
    fn one_section(samples: f64, length: f64) -> PmdSpec {
        let fs = 53.125e9 * 16.0;
        let tau = samples / fs;
        // τ_s = D·√L·√(3π/8) for N = 1.
        let d = tau / (3.0 * PI / 8.0f64).sqrt() / (length / 1000.0).sqrt();
        PmdSpec {
            ps_per_sqrt_km: d * 1e12,
            sections: 1,
            seed: 7,
        }
    }

    /// Q1 one section (first-order PMD is then exact): DGD as specified; with all light
    /// collected the detected power is γ·P(t − Δτ/2) + (1 − γ)·P(t + Δτ/2) sample by sample,
    /// with γ = (1 + ŝ·p̂)/2 from the analyzer's principal state; at `stokes` (first-order terms)
    /// and at `field` (exact field model).
    #[test]
    fn q1_one_section_first_order_exact() {
        let len = 2000.0;
        let spec = one_section(2.0, len);
        for level in ["stokes", "field"] {
            let (p0, _) = run(level, None, false, len);
            let (p1, r) = run(level, Some(spec), false, len);
            let c = &r["contributions"][0];
            let dgd = c["dgd"].as_f64().unwrap();
            let fs = 53.125e9 * 16.0;
            assert!(
                (dgd * fs - 2.0).abs() < 1e-6,
                "{level}: DGD {} samples",
                dgd * fs
            );
            // γ: share of the state along the slow principal state. The output state of the
            // light and the output PSP are both after the same unitary transfer.
            let s: Vec<f64> = c["stokes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            let psp: Vec<f64> = c["psp"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            let gam = 0.5 * (1.0 + s.iter().zip(&psp).map(|(a, b)| a * b).sum::<f64>());
            assert!(gam > 0.05 && gam < 0.95, "γ {gam}");
            let n = p0.len();
            let mut worst: f64 = 0.0;
            let pmax = p0.iter().cloned().fold(0.0, f64::max);
            for i in 0..n {
                // Slow state delayed by +Δτ/2 = 1 sample, fast by −1 sample.
                let want = gam * p0[(i + n - 1) % n] + (1.0 - gam) * p0[(i + 1) % n];
                worst = worst.max((p1[i] - want).abs() / pmax);
            }
            assert!(worst < 1e-9, "{level}: max deviation {worst:e}");
        }
    }

    /// Q4 the polarization changes in time with PMD: the analyzer's trajectory moves (one section,
    /// launch between the principal states), its total power equals the detected power sample by
    /// sample, at the `field` (exact) and `stokes` (first order) levels; without PMD it is fixed.
    #[test]
    fn q4_time_varying_state() {
        let len = 2000.0;
        let spec = one_section(6.0, len);
        for level in ["field", "stokes"] {
            let (p, r) = run(level, Some(spec), false, len);
            let t = &r["trajectory"];
            let v = |k: &str| -> Vec<f64> {
                t[k].as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect()
            };
            let (s1, s2, s3, s0) = (v("s1"), v("s2"), v("s3"), v("s0"));
            let pmax = p.iter().cloned().fold(0.0, f64::max);
            let worst = s0
                .iter()
                .zip(&p)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max)
                / pmax;
            assert!(worst < 1e-9, "{level}: S0 vs detected {worst:e}");
            let spread = (0..s1.len())
                .map(|i| {
                    ((s1[i] - s1[0]).powi(2) + (s2[i] - s2[0]).powi(2) + (s3[i] - s3[0]).powi(2))
                        .sqrt()
                })
                .fold(0.0, f64::max);
            assert!(spread > 0.05, "{level}: the state does not move ({spread})");
        }
        let (_, r) = run("field", None, false, len);
        let s1: Vec<f64> = r["trajectory"]["s1"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        assert!(s1.iter().all(|x| (x - s1[0]).abs() < 1e-9));
    }

    /// Q2 statistics of the section model: over 2000 fibers (100 sections) the mean DGD is
    /// D·√L within 3 % and ⟨Δτ²⟩/⟨Δτ⟩² = 3π/8 (Maxwell) within 3 %; J(ω) unitary.
    #[test]
    fn q2_dgd_statistics_maxwell() {
        let (len, d) = (80_000.0, 0.5);
        let (mut m1, mut m2) = (0.0, 0.0);
        let n = 2000;
        for seed in 0..n {
            let spec = PmdSpec {
                ps_per_sqrt_km: d,
                sections: 100,
                seed,
            };
            let chain = PmdChain {
                sections: spec.sections(len),
            };
            let ps = principal_states(|w| chain.at(w), chain.total_tau());
            let dgd = (ps[0].1 - ps[1].1).abs();
            m1 += dgd;
            m2 += dgd * dgd;
            if seed < 5 {
                for w in [0.0, 1e11, 3e11] {
                    let j = chain.at(w);
                    let g = crate::pmd::power_metric(&j);
                    assert!((g[0][0].re - 1.0).abs() < 1e-12 && g[0][1].norm() < 1e-12);
                }
            }
        }
        m1 /= n as f64;
        m2 /= n as f64;
        let mean = d * 1e-12 * (len / 1000.0f64).sqrt();
        assert!(
            (m1 / mean - 1.0).abs() < 0.03,
            "mean DGD {m1:e} vs {mean:e}"
        );
        let ratio = m2 / (m1 * m1);
        assert!(
            (ratio / (3.0 * PI / 8.0) - 1.0).abs() < 0.03,
            "⟨Δτ²⟩/⟨Δτ⟩² = {ratio}"
        );
    }

    /// Q3 many sections, DGD ≪ symbol: the exact field model and the first-order terms agree
    /// (higher-order PMD negligible), power is conserved, and a PBS after the fiber sees the
    /// average split of the analyzer's state.
    #[test]
    fn q3_field_vs_first_order_and_pbs() {
        let len = 10_000.0;
        let spec = PmdSpec {
            ps_per_sqrt_km: 0.3,
            sections: 50,
            seed: 3,
        };
        let (pf, _) = run("field", Some(spec), false, len);
        let (ps, _) = run("stokes", Some(spec), false, len);
        let (p0, _) = run("field", None, false, len);
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!((mean(&pf) / mean(&p0) - 1.0).abs() < 1e-9);
        let pmax = pf.iter().cloned().fold(0.0, f64::max);
        let worst = pf
            .iter()
            .zip(&ps)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
            / pmax;
        assert!(worst < 2e-3, "field vs first order: {worst:e}");
        let (px, r) = run("field", Some(spec), true, len);
        let s1 = r["contributions"][0]["stokes"][0].as_f64().unwrap();
        assert!(
            (mean(&px) / mean(&p0) - 0.5 * (1.0 + s1)).abs() < 1e-3,
            "{} vs {}",
            mean(&px) / mean(&p0),
            0.5 * (1.0 + s1)
        );
        // Power level: the source's state, first-order terms; same as stokes.
        let (pp, _) = run("power", Some(spec), false, len);
        let w2 = pp
            .iter()
            .zip(&ps)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
            / pmax;
        assert!(w2 < 1e-9, "power vs stokes: {w2:e}");
    }
}

// Pump laser and erbium-doped fiber as separate components (docs/model/pump-laser.md,
// erbium-fiber.md; V26, design-document 19.8)
mod edfa_parts {
    use super::*;
    use serde_json::Value;

    const LAMBDA: f64 = 1550e-9;

    fn data(e: &GraphEngine, id: &str) -> Value {
        let Some(Report::Data { value, .. }) = e.report(id) else {
            panic!("no report at {id}")
        };
        (**value).clone()
    }

    /// Signal chain s→d→e (1550 nm, `dbm`)→pig (1 m SMF) named with `tag`.
    fn signal(g: &mut GraphConfig, tag: &str, dbm: f64) -> String {
        g.node(&format!("s{tag}"), "prbs13q", json!({}))
            .node(&format!("d{tag}"), "driver", json!({}))
            .node(
                &format!("e{tag}"),
                "eml",
                json!({ "rin_enabled": false, "p_avg_dbm": dbm, "eml": { "wavelength": LAMBDA } }),
            )
            .node(
                &format!("pig{tag}"),
                "smf",
                json!({ "length": 1.0, "attenuation_db_per_km": 0.0 }),
            )
            .wire(&format!("s{tag}.out"), &format!("d{tag}.in"))
            .wire(&format!("d{tag}.out"), &format!("e{tag}.in"))
            .wire(&format!("e{tag}.out"), &format!("pig{tag}.in"));
        format!("pig{tag}.out")
    }

    fn base() -> GraphConfig {
        let mut g = GraphConfig::default();
        g.settings.sps = 8;
        g
    }

    fn edfa(dbm: f64, amp: Value) -> Value {
        let mut g = base();
        let sig = signal(&mut g, "", dbm);
        g.node("amp", "edfa", amp).wire(&sig, "amp.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        data(&e, "amp")
    }

    /// Doped fiber with a forward pump (`fwd`: (power, wavelength)) on its `pump_fwd` port, or
    /// through a combiner into `in` (`combiner`), and/or a backward pump.
    fn parts_with(
        dbm: f64,
        fwd: Option<(f64, f64)>,
        bwd: Option<(f64, f64)>,
        combiner: bool,
    ) -> (Value, GraphEngine) {
        let mut g = base();
        let sig = signal(&mut g, "", dbm);
        g.node(
            "edf",
            "erbium_fiber",
            json!({ "backward_pump": bwd.is_some(), "forward_pump": !combiner }),
        )
        .node(
            "pin",
            "pin",
            json!({ "responsivity": 1.0, "responsivity_wavelength": LAMBDA }),
        )
        .wire("edf.out", "pin.in");
        let port = if combiner {
            g.node("cmb", "combiner", json!({}))
                .wire(&sig, "cmb.in0")
                .wire("cmb.out", "edf.in");
            "cmb.in1"
        } else {
            g.wire(&sig, "edf.in");
            "edf.pump_fwd"
        };
        let (p, l) = fwd.unwrap_or((0.0, 980e-9));
        g.node("pf", "pump_laser", json!({ "power": p, "wavelength": l }))
            .wire("pf.out", port);
        if let Some((p, l)) = bwd {
            g.node("pb", "pump_laser", json!({ "power": p, "wavelength": l }))
                .wire("pb.out", "edf.pump_bwd");
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        (data(&e, "edf"), e)
    }

    fn parts(dbm: f64, fwd: Option<(f64, f64)>, bwd: Option<(f64, f64)>) -> (Value, GraphEngine) {
        parts_with(dbm, fwd, bwd, false)
    }

    fn ch(r: &Value, k: &str) -> f64 {
        r["channels"][0][k].as_f64().unwrap()
    }

    /// E6 `pump_laser` → combiner → `erbium_fiber` equals `edfa` with the same pump (no
    /// insertion loss): gain, NF, ASE; the remaining pump leaves at the output and the
    /// photodiode warns about it.
    #[test]
    fn e6_parts_equal_edfa() {
        for dbm in [-20.0, 3.0] {
            let a = edfa(dbm, json!({ "insertion_loss_db": 0.0 }));
            // Through the forward pump port, and through a combiner into `in`: the same.
            let (c, _) = parts_with(dbm, Some((0.1, 980e-9)), None, true);
            let (b, e) = parts(dbm, Some((0.1, 980e-9)), None);
            assert!((ch(&b, "gain_db") - ch(&c, "gain_db")).abs() < 1e-12);
            for k in ["gain_db", "nf_db", "output_power"] {
                assert!(
                    (ch(&a, k) - ch(&b, k)).abs() < 1e-9 * ch(&a, k).abs().max(1.0),
                    "{dbm} dBm {k}: {} vs {}",
                    ch(&a, k),
                    ch(&b, k)
                );
            }
            let rem = b["pump_remaining"].as_f64().unwrap();
            assert!((rem - a["pump_remaining"].as_f64().unwrap()).abs() < 1e-12 && rem > 1e-3);
            assert!(
                e.warnings().iter().any(|w| w.1.contains("pump light")),
                "{:?}",
                e.warnings()
            );
        }
    }

    /// E7 forward vs backward pumping (same 100 mW): small-signal gains close, forward has the
    /// lower noise figure, backward the higher saturated output power (the textbook trends);
    /// bidirectional lies between in NF.
    #[test]
    fn e7_forward_backward() {
        let p = 0.1;
        let (fs, _) = parts(-30.0, Some((p, 980e-9)), None);
        let (bs, _) = parts(-30.0, None, Some((p, 980e-9)));
        let (ds, _) = parts(-30.0, Some((p / 2.0, 980e-9)), Some((p / 2.0, 980e-9)));
        assert!(
            (ch(&fs, "gain_db") - ch(&bs, "gain_db")).abs() < 1.5,
            "{} vs {}",
            ch(&fs, "gain_db"),
            ch(&bs, "gain_db")
        );
        assert!(
            ch(&fs, "nf_db") < ch(&bs, "nf_db"),
            "NF fwd {} bwd {}",
            ch(&fs, "nf_db"),
            ch(&bs, "nf_db")
        );
        assert!(ch(&ds, "nf_db") > ch(&fs, "nf_db") && ch(&ds, "nf_db") < ch(&bs, "nf_db"));
        let (fh, _) = parts(5.0, Some((p, 980e-9)), None);
        let (bh, _) = parts(5.0, None, Some((p, 980e-9)));
        assert!(
            ch(&bh, "output_power") > ch(&fh, "output_power"),
            "{} vs {}",
            ch(&bh, "output_power"),
            ch(&fh, "output_power")
        );
        assert!(bs["pump_backward_remaining"].as_f64().unwrap() > 0.0);
    }

    /// E8 shared pump: one 200 mW pump split 1:2 over two doped fibers gives each the gain of
    /// an `edfa` with 100 mW. E9 remote pump: a 1480 nm pump through 20 km of SMF arrives
    /// attenuated by exactly the span loss: the same as an `edfa` with that pump power.
    #[test]
    fn e8_e9_shared_and_remote_pump() {
        let mut g = base();
        g.node("pump", "pump_laser", json!({ "power": 0.2 }))
            .node("spl", "splitter", json!({}));
        g.wire("pump.out", "spl.in");
        for k in 0..2 {
            let sig = signal(&mut g, &k.to_string(), -20.0);
            g.node(&format!("c{k}"), "combiner", json!({}))
                .node(
                    &format!("edf{k}"),
                    "erbium_fiber",
                    json!({ "forward_pump": false }),
                )
                .wire(&sig, &format!("c{k}.in0"))
                .wire(&format!("spl.out{k}"), &format!("c{k}.in1"))
                .wire(&format!("c{k}.out"), &format!("edf{k}.in"));
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let a = edfa(
            -20.0,
            json!({ "insertion_loss_db": 0.0, "pump_power": 0.1 }),
        );
        for k in 0..2 {
            let b = data(&e, &format!("edf{k}"));
            assert!(
                (ch(&a, "gain_db") - ch(&b, "gain_db")).abs() < 1e-9,
                "shared pump {k}"
            );
        }
        // Remote pump.
        let mut g = base();
        let sig = signal(&mut g, "", -20.0);
        g.node(
            "pump",
            "pump_laser",
            json!({ "power": 0.3, "wavelength": 1480e-9 }),
        )
        .node(
            "span",
            "smf",
            json!({ "length": 20000.0, "attenuation_db_per_km": 0.25 }),
        )
        .node("c", "combiner", json!({}))
        .node("edf", "erbium_fiber", json!({ "forward_pump": false }))
        .wire("pump.out", "span.in")
        .wire("span.out", "c.in1")
        .wire(&sig, "c.in0")
        .wire("c.out", "edf.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let b = data(&e, "edf");
        let arrived = 0.3 * 10f64.powf(-0.5);
        let a = edfa(
            -20.0,
            json!({ "insertion_loss_db": 0.0, "pump_power": arrived, "pump_wavelength": 1480e-9 }),
        );
        assert!((b["pump_power"].as_f64().unwrap() - arrived).abs() < 1e-12);
        assert!(
            (ch(&a, "gain_db") - ch(&b, "gain_db")).abs() < 1e-9,
            "{} vs {}",
            ch(&a, "gain_db"),
            ch(&b, "gain_db")
        );
    }
}

// Coherent transmission, single polarization (docs/model/coherent-receiver.md; V28)
mod coherent {
    use super::*;
    use crate::coherent::Format;
    use serde_json::Value;

    struct Opt {
        fmt: &'static str,
        length: f64,
        att: f64,
        amp: bool,
        tx: Value,
        rx: Value,
        periods: usize,
    }

    impl Default for Opt {
        fn default() -> Self {
            Self {
                fmt: "qpsk",
                length: 80e3,
                att: 0.0,
                amp: true,
                tx: json!({}),
                rx: json!({}),
                periods: 1,
            }
        }
    }

    fn ideal_tx() -> Value {
        json!({ "linewidth": 0.0, "drive_swing": 0.0, "bandwidth": 1e14 })
    }

    fn run(o: Opt) -> Value {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.settings.level = Level::Field;
        g.settings.pattern_periods = o.periods;
        g.node("src", "qam_source", json!({ "format": o.fmt }))
            .node("tx", "coherent_transmitter", o.tx)
            .node(
                "fib",
                "smf",
                json!({ "length": o.length, "attenuation_db_per_km": 0.2,
                        "dispersion": { "zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0 } }),
            )
            .node("att", "attenuator", json!({ "loss_db": o.att }))
            .node("rx", "coherent_receiver", o.rx)
            .wire("src.out", "tx.in")
            .wire("tx.out", "fib.in")
            .wire("fib.out", "att.in")
            .wire("src.out", "rx.ref");
        if o.amp {
            g.node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
                .wire("att.out", "amp.in")
                .wire("amp.out", "rx.in");
        } else {
            g.wire("att.out", "rx.in");
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("rx") else {
            panic!()
        };
        (**value).clone()
    }

    fn f(r: &Value, k: &str) -> f64 {
        r[k].as_f64().unwrap_or_else(|| panic!("{k}: {}", r[k]))
    }

    /// C0 Gray mapping: every symbol maps to its point and back; neighbours differ in one bit.
    #[test]
    fn c0_gray_mapping() {
        for fmt in [Format::Qpsk, Format::Qam16] {
            let m = fmt.points() as u8;
            let e: f64 = (0..m).map(|s| fmt.point(s).norm_sqr()).sum::<f64>() / m as f64;
            assert!((e - 1.0).abs() < 1e-12);
            for s in 0..m {
                assert_eq!(fmt.decide(fmt.point(s)), s);
                for t in 0..m {
                    let d = (fmt.point(s) - fmt.point(t)).norm();
                    let dmin = if fmt == Format::Qpsk {
                        2f64.sqrt()
                    } else {
                        2.0 / 10f64.sqrt()
                    };
                    if (d - dmin).abs() < 1e-9 {
                        assert_eq!((s ^ t).count_ones(), 1, "{fmt:?} {s} {t}");
                    }
                }
            }
        }
    }

    /// C1 noise-free: back to back and after 80 km with ideal CD compensation, both formats:
    /// the constellation is recovered exactly (EVM < 10⁻³ %); without CD compensation it is lost.
    #[test]
    fn c1_noise_free_and_cd_compensation() {
        let quiet = json!({ "shot_noise": false, "thermal_noise": false, "lo_linewidth": 0.0 });
        for fmt in ["qpsk", "16qam"] {
            for length in [1.0, 80e3] {
                let r = run(Opt {
                    fmt,
                    length,
                    amp: false,
                    tx: ideal_tx(),
                    rx: quiet.clone(),
                    ..Default::default()
                });
                assert!(
                    f(&r, "evm_percent") < 1e-3,
                    "{fmt} {length}: EVM {}",
                    r["evm_percent"]
                );
                assert_eq!(f(&r, "ber"), 0.0);
            }
            let mut rx = quiet.clone();
            rx["cd_compensation_ps_nm"] = json!(0.0);
            let r = run(Opt {
                fmt,
                amp: false,
                tx: ideal_tx(),
                rx,
                ..Default::default()
            });
            assert!(
                f(&r, "ber") > 0.1,
                "{fmt}: no CD compensation, BER {}",
                r["ber"]
            );
        }
        // The compensated D·L: 17.45 ps/(nm·km) at 1550 nm × 80 km.
        let r = run(Opt {
            amp: false,
            tx: ideal_tx(),
            ..Default::default()
        });
        let d = 92.0 / 4.0 * (1550e-9 - 1310e-9f64.powi(4) / 1550e-9f64.powi(3)) * 80e3 * 1e3;
        assert!(
            (f(&r, "cd_compensated_ps_nm") - d).abs() < 1e-6 * d,
            "{} vs {d}",
            r["cd_compensated_ps_nm"]
        );
    }

    /// C2 AWGN (ASE-limited, ideal transmitter, no phase noise, matched filter, gain-only
    /// equalizer, 65 536 symbols): the measured SNR equals the analytic SNR of ASE, shot and
    /// thermal noise within 0.1 dB, the SNR equals 2·B_ref·OSNR/R_s, and the counted BER equals
    /// the theoretical BER at the analytic SNR within the statistical error.
    #[test]
    fn c2_awgn_snr_osnr_ber() {
        for (fmt, att) in [("qpsk", 26.0), ("16qam", 19.0)] {
            let r = run(Opt {
                fmt,
                att,
                tx: ideal_tx(),
                rx: json!({ "lo_linewidth": 0.0, "cpr": "off", "ffe_taps": 1 }),
                periods: 8,
                ..Default::default()
            });
            let (snr, snr_a) = (f(&r, "snr_db"), f(&r, "snr_noise_db"));
            assert!(
                (snr - snr_a).abs() < 0.1,
                "{fmt}: SNR {snr:.3} vs analytic {snr_a:.3} dB"
            );
            let ber_th = Format::from_levels(if fmt == "qpsk" { 4 } else { 16 })
                .unwrap()
                .ber_theory(10f64.powf(snr_a / 10.0));
            let bits = f(&r, "symbols") * if fmt == "qpsk" { 2.0 } else { 4.0 };
            let (got, want) = (f(&r, "bit_errors"), ber_th * bits);
            assert!(
                (got - want).abs() < 4.0 * want.sqrt() + 3.0,
                "{fmt}: {got} bit errors vs {want:.1} expected"
            );
            // Without receiver noise, the SNR is the OSNR relation.
            let q = run(Opt {
                fmt,
                att,
                tx: ideal_tx(),
                rx: json!({ "lo_linewidth": 0.0, "cpr": "off", "ffe_taps": 1, "shot_noise": false, "thermal_noise": false }),
                ..Default::default()
            });
            let osnr = f(&q, "osnr_db");
            let rel = osnr + 10.0 * (2.0 * 12.5e9 / 32e9f64).log10();
            assert!(
                (f(&q, "snr_noise_db") - rel).abs() < 1e-9 && (f(&q, "snr_db") - rel).abs() < 0.15,
                "{fmt}: SNR {} vs OSNR relation {rel:.3}",
                q["snr_db"]
            );
        }
    }

    /// C3 frequency offset and phase noise: a 1 GHz LO offset is estimated within 5 MHz and
    /// costs < 0.4 dB at 37 dB SNR (the residual, below the estimate's resolution, is tracked by
    /// the phase recovery); laser phase noise costs SNR that grows with the linewidth, and
    /// phase tracking beats a fixed phase.
    #[test]
    fn c3_frequency_offset_and_phase_noise() {
        let base = run(Opt {
            tx: ideal_tx(),
            rx: json!({ "lo_linewidth": 0.0 }),
            ..Default::default()
        });
        let off = run(Opt {
            tx: ideal_tx(),
            rx: json!({ "lo_linewidth": 0.0, "lo_frequency_offset": 1e9 }),
            ..Default::default()
        });
        assert!(
            (f(&off, "frequency_offset_estimate") + 1e9).abs() < 5e6,
            "{}",
            off["frequency_offset_estimate"]
        );
        assert!(
            f(&base, "snr_db") - f(&off, "snr_db") < 0.4,
            "{} vs {}",
            base["snr_db"],
            off["snr_db"]
        );
        let lw = |dnu: f64, cpr: &str| {
            let mut tx = ideal_tx();
            tx["linewidth"] = json!(dnu);
            f(
                &run(Opt {
                    tx,
                    rx: json!({ "lo_linewidth": dnu, "cpr": cpr }),
                    ..Default::default()
                }),
                "snr_db",
            )
        };
        let (a, b, c) = (lw(0.0, "auto"), lw(1e6, "auto"), lw(10e6, "auto"));
        assert!(
            a > b && b > c,
            "SNR {a:.2} / {b:.2} / {c:.2} dB for 0 / 1 / 10 MHz"
        );
        assert!(lw(1e6, "auto") > lw(1e6, "off") + 3.0);
    }

    /// C4 parts = combined: laser + IQ DAC + IQ modulator and laser (LO) + front end + DSP give
    /// the combined transmitter's and receiver's results (same seeds, same launch power), with
    /// phase noise, modulator compression, EDFA noise and receiver noise; the front end's
    /// information survives linear electrical filters.
    #[test]
    fn c4_parts_equal_combined() {
        use crate::coherent::{LASER_PHASE_SEED, LO_PHASE_SEED};
        for fmt in ["qpsk", "16qam"] {
            let mut g = GraphConfig::default();
            g.settings.baud = 32e9;
            g.settings.sps = 8;
            g.settings.level = Level::Field;
            let fiber = json!({ "length": 80e3, "attenuation_db_per_km": 0.2,
                "dispersion": { "zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0 } });
            g.node("src", "qam_source", json!({ "format": fmt }))
                .node("dac", "iq_dac", json!({ "v_pp": 2.4, "bandwidth": 25e9 }))
                .node(
                    "las",
                    "laser",
                    json!({ "power_dbm": 16.0, "linewidth": 1e6, "seed": 7 }),
                )
                .node(
                    "mod",
                    "iq_modulator",
                    json!({ "v_pi": 3.0, "insertion_loss_db": 5.0 }),
                )
                .node("fib", "smf", fiber.clone())
                .node("att", "attenuator", json!({ "loss_db": 18.0 }))
                .node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
                .node(
                    "lo",
                    "laser",
                    json!({ "power_dbm": 13.0, "linewidth": 1e6,
                    "frequency_offset": 300e6, "seed": 11 ^ LO_PHASE_SEED ^ LASER_PHASE_SEED }),
                )
                .node("fe", "coherent_frontend", json!({ "seed": 11 }))
                .node("bt", "bessel_thomson", json!({ "f3db_rel": 6.0 }))
                .node("bti", "bessel_thomson", json!({ "f3db_rel": 6.0 }))
                .node("dsp", "coherent_dsp", json!({}))
                .wire("src.out", "dac.in")
                .wire("las.out", "mod.in")
                .wire("dac.i", "mod.i")
                .wire("dac.q", "mod.q")
                .wire("mod.out", "fib.in")
                .wire("fib.out", "att.in")
                .wire("att.out", "amp.in")
                .wire("amp.out", "fe.sig")
                .wire("lo.out", "fe.lo")
                .wire("fe.i", "bti.in")
                .wire("bti.out", "dsp.i")
                .wire("fe.q", "bt.in")
                .wire("bt.out", "dsp.q")
                .wire("src.out", "dsp.ref");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            let Some(Report::Data { value, .. }) = e.report("dsp") else {
                panic!("{:?}", e.report("dsp"))
            };
            let parts = (**value).clone();
            let Some(Report::Transmitter { tx }) = e.report("mod") else {
                panic!()
            };
            let p_mod = 10.0 * (tx.levels[0] / 1e-3).log10();
            // 0 … 3 dBm: 16 dBm laser, 5 dB insertion loss and the modulation loss at
            // x = V_pp/(2V_π) = 0.4 (−7.6 dB at the outer points, |½(sin 0.2π + j sin 0.2π)|²;
            // more for 16-QAM, whose inner points carry less power).
            assert!(
                (-1.0..5.0).contains(&p_mod),
                "{fmt}: modulator output {p_mod:.2} dBm"
            );
            // The filters on `i` and `q` (6 × baud; equal, so no I/Q skew) must not hide the
            // front-end information.
            assert!(parts["osnr_db"].is_number(), "{}", parts["osnr_db"]);
            let mut b = GraphConfig::default();
            b.settings.baud = 32e9;
            b.settings.sps = 8;
            b.settings.level = Level::Field;
            b.node("src", "qam_source", json!({ "format": fmt }))
                .node(
                    "tx",
                    "coherent_transmitter",
                    json!({ "p_avg_dbm": p_mod, "linewidth": 1e6,
                    "drive_swing": 0.4, "bandwidth": 25e9, "seed": 7 }),
                )
                .node("fib", "smf", fiber)
                .node("att", "attenuator", json!({ "loss_db": 18.0 }))
                .node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
                .node(
                    "rx",
                    "coherent_receiver",
                    json!({ "lo_linewidth": 1e6,
                    "lo_frequency_offset": 300e6, "seed": 11 }),
                )
                .wire("src.out", "tx.in")
                .wire("tx.out", "fib.in")
                .wire("fib.out", "att.in")
                .wire("att.out", "amp.in")
                .wire("amp.out", "rx.in")
                .wire("src.out", "rx.ref");
            let mut e = GraphEngine::new(b);
            e.run().unwrap();
            let Some(Report::Data { value, .. }) = e.report("rx") else {
                panic!()
            };
            let comb = (**value).clone();
            for k in [
                "snr_db",
                "osnr_db",
                "snr_noise_db",
                "received_power_dbm",
                "cd_compensated_ps_nm",
            ] {
                assert!(
                    (f(&parts, k) - f(&comb, k)).abs() < 0.02,
                    "{fmt} {k}: parts {} vs combined {}",
                    parts[k],
                    comb[k]
                );
            }
            assert_eq!(parts["bit_errors"], comb["bit_errors"], "{fmt}");
            assert!((f(&parts, "frequency_offset_estimate") + 300e6).abs() < 5e6);
        }
    }

    /// C5 noise-free parts: the DSP recovers the constellation exactly (EVM < 10⁻³ %); `i` and
    /// `q` from two different front ends are refused.
    #[test]
    fn c5_parts_noise_free_and_mismatched_frontends() {
        let graph = |q_from: &str| {
            let mut g = GraphConfig::default();
            g.settings.baud = 32e9;
            g.settings.sps = 8;
            g.settings.level = Level::Field;
            g.node("src", "qam_source", json!({ "format": "16qam" }))
                .node("dac", "iq_dac", json!({ "bandwidth": 1e14 }))
                .node("las", "laser", json!({ "linewidth": 0.0 }))
                .node("mod", "iq_modulator", json!({}))
                .node("fib", "smf", json!({ "length": 80e3 }))
                .node("lo", "laser", json!({ "linewidth": 0.0 }))
                .node("spl", "splitter", json!({}))
                .node("lspl", "splitter", json!({}))
                .node(
                    "fe",
                    "coherent_frontend",
                    json!({ "shot_noise": false, "thermal_noise": false }),
                )
                .node(
                    "fe2",
                    "coherent_frontend",
                    json!({ "shot_noise": false, "thermal_noise": false }),
                )
                .node("dsp", "coherent_dsp", json!({}))
                .wire("src.out", "dac.in")
                .wire("las.out", "mod.in")
                .wire("dac.i", "mod.i")
                .wire("dac.q", "mod.q")
                .wire("mod.out", "fib.in")
                .wire("fib.out", "spl.in")
                .wire("lo.out", "lspl.in")
                .wire("spl.out0", "fe.sig")
                .wire("lspl.out0", "fe.lo")
                .wire("spl.out1", "fe2.sig")
                .wire("lspl.out1", "fe2.lo")
                .wire("fe.i", "dsp.i")
                .wire(&format!("{q_from}.q"), "dsp.q")
                .wire("src.out", "dsp.ref");
            GraphEngine::new(g)
        };
        let mut e = graph("fe");
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("dsp") else {
            panic!()
        };
        // The modulator's compression is equalized away only partly: a 16-QAM constellation
        // through sin() is not square any more. Noise-free, it is still error-free.
        assert_eq!(f(value, "ber"), 0.0);
        assert!(f(value, "snr_db") > 25.0, "{}", value["snr_db"]);
        // Default SMF: 16.4 ps/(nm·km) at 1550 nm, 80 km.
        assert!(
            (f(value, "cd_compensated_ps_nm") - 1312.0).abs() < 5.0,
            "{}",
            value["cd_compensated_ps_nm"]
        );
        let err = graph("fe2").run().unwrap_err();
        assert!(
            err.to_string().contains("different coherent front ends"),
            "{err}"
        );
    }
}

/// Optical isolator and IQ-modulator bias errors (`eq:iq-bias`): zero error = the unbiased
/// result, closed-form carrier leakage, the bias controller's outputs = static parameters,
/// and the effect on the recovered constellation.
mod bias_and_isolator {
    use super::*;
    use serde_json::Value;

    fn f(r: &Value, k: &str) -> f64 {
        r[k].as_f64().unwrap_or_else(|| panic!("{k}: {}", r[k]))
    }

    /// Laser → (isolator or attenuator) → power meter: the isolator is a lossy pass-through.
    #[test]
    fn isolator_equals_attenuator_of_the_same_loss() {
        let run = |kind: &str, params: Value| {
            let mut g = GraphConfig::default();
            g.settings.level = Level::Field;
            g.settings.baud = 32e9;
            g.settings.sps = 8;
            g.node("las", "laser", json!({ "power_dbm": 10.0 }))
                .node("x", kind, params)
                .node("pm", "power_meter", json!({}))
                .wire("las.out", "x.in")
                .wire("x.out", "pm.in");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            meter(&e, "pm")
        };
        let a = run("attenuator", json!({ "loss_db": 0.7 }));
        let b = run(
            "optical_isolator",
            json!({ "insertion_loss_db": 0.7, "isolation_db": 45.0 }),
        );
        assert!((a / b - 1.0).abs() < 1e-12, "{a} {b}");
        // 10 dBm − 0.7 dB.
        assert!((10.0 * (b / 1e-3).log10() - 9.3).abs() < 1e-9);
        // Defaults: 0.5 dB loss; negative loss is refused.
        let d = run("optical_isolator", json!({}));
        assert!((10.0 * (d / 1e-3).log10() - 9.5).abs() < 1e-9);
        let mut g = GraphConfig::default();
        g.node(
            "x",
            "optical_isolator",
            json!({ "insertion_loss_db": -1.0 }),
        );
        assert!(!GraphEngine::new(g).validate().is_empty());
    }

    /// Laser → IQ DAC at zero drive → IQ modulator → power meter.
    fn leak_graph(modulator: Value, controller: Option<Value>) -> GraphConfig {
        let mut g = GraphConfig::default();
        g.settings.level = Level::Field;
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.node("src", "qam_source", json!({ "format": "qpsk" }))
            .node("dac", "iq_dac", json!({ "v_pp": 0.0, "bandwidth": 1e14 }))
            .node(
                "las",
                "laser",
                json!({ "power_dbm": 10.0, "linewidth": 0.0 }),
            )
            .node("mod", "iq_modulator", modulator)
            .node("pm", "power_meter", json!({}))
            .wire("src.out", "dac.in")
            .wire("las.out", "mod.in")
            .wire("dac.i", "mod.i")
            .wire("dac.q", "mod.q")
            .wire("mod.out", "pm.in");
        if let Some(c) = controller {
            g.node("bc", "bias_controller", c)
                .wire("bc.bias_i", "mod.bias_i")
                .wire("bc.bias_q", "mod.bias_q")
                .wire("bc.bias_quad", "mod.bias_quad");
        }
        g
    }

    fn power(g: GraphConfig) -> f64 {
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        meter(&e, "pm")
    }

    /// Without drive the output is the carrier leakage of the bias errors:
    /// P = P_in · T_IL · ¼ · |sin(π/2·e_I) + j·e^{jδ}·sin(π/2·e_Q)|², δ = π·e_quad.
    #[test]
    fn bias_error_carrier_leakage_closed_form() {
        use std::f64::consts::PI;
        let p_in = 10e-3;
        let il = 10f64.powf(-0.5);
        for (ei, eq, ec) in [
            (0.0, 0.0, 0.0),
            (0.1, 0.0, 0.0),
            (0.1, -0.05, 0.0),
            (0.1, -0.05, 0.08),
            (0.0, 0.0, 0.3),
        ] {
            let g = leak_graph(
                json!({ "bias_error_i": ei, "bias_error_q": eq, "bias_error_quad": ec }),
                None,
            );
            let got = power(g);
            let z = num_complex::Complex64::new((0.5 * PI * ei).sin(), 0.0)
                + num_complex::Complex64::new(0.0, 1.0)
                    * num_complex::Complex64::from_polar(1.0, PI * ec)
                    * (0.5 * PI * eq).sin();
            let want = p_in * il * 0.25 * z.norm_sqr();
            assert!(
                (got - want).abs() <= 1e-9 * p_in || (got / want - 1.0).abs() < 1e-9,
                "({ei},{eq},{ec}): {got:e} vs {want:e}"
            );
        }
        // No error: all light is in the data, nothing leaks at zero drive.
        assert!(power(leak_graph(json!({}), None)) < 1e-15);
    }

    /// The `bias_controller`'s voltages on the bias ports equal the static parameters (÷ V_π);
    /// locked leaves only the residual, unlocked the drift.
    #[test]
    fn bias_controller_equals_static_parameters() {
        let vpi = 3.0;
        // Unlocked: the drift (V) reaches the modulator.
        let wired = power(leak_graph(
            json!({ "v_pi": vpi, "bias_ports": true }),
            Some(
                json!({ "locked": false, "drift_i_v": 0.6, "drift_q_v": -0.45, "drift_quad_v": 0.9 }),
            ),
        ));
        let stat = power(leak_graph(
            json!({ "v_pi": vpi, "bias_error_i": 0.6 / vpi, "bias_error_q": -0.45 / vpi, "bias_error_quad": 0.9 / vpi }),
            None,
        ));
        assert!((wired / stat - 1.0).abs() < 1e-12, "{wired:e} {stat:e}");
        assert!(wired > 1e-6, "drift leaks light: {wired:e}");
        // Locked: the residual only, orders of magnitude less leakage than the drift.
        let locked = power(leak_graph(
            json!({ "v_pi": vpi, "bias_ports": true }),
            Some(json!({ "locked": true, "lock_residual_v": 0.01 })),
        ));
        assert!(locked < wired * 1e-3, "{locked:e} vs {wired:e}");
        let stat_locked = power(leak_graph(
            json!({ "v_pi": vpi, "bias_error_i": 0.01 / vpi, "bias_error_q": -0.01 / vpi, "bias_error_quad": 0.01 / vpi }),
            None,
        ));
        assert!(
            (locked / stat_locked - 1.0).abs() < 1e-9,
            "{locked:e} vs {stat_locked:e}"
        );
        // The ports exist only with `bias_ports`: a controller wired to a plain modulator is refused.
        let mut g = leak_graph(json!({}), Some(json!({})));
        assert!(!GraphEngine::new(std::mem::take(&mut g))
            .validate()
            .is_empty());
    }

    /// Laser → DAC → modulator → front end → DSP, noise-free, 16-QAM.
    fn chain(modulator: Value, tx_bias: bool) -> Value {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.settings.level = Level::Field;
        g.node("src", "qam_source", json!({ "format": "16qam" }))
            .node("fib", "smf", json!({ "length": 1000.0 }))
            .node("lo", "laser", json!({ "linewidth": 0.0 }))
            .node(
                "fe",
                "coherent_frontend",
                json!({ "shot_noise": false, "thermal_noise": false }),
            )
            .node("dsp", "coherent_dsp", json!({}))
            .wire("lo.out", "fe.lo")
            .wire("fe.i", "dsp.i")
            .wire("fe.q", "dsp.q")
            .wire("src.out", "dsp.ref");
        if tx_bias {
            // The combined transmitter, with the same errors given as parameters.
            g.node("tx", "coherent_transmitter", modulator.clone())
                .wire("src.out", "tx.in")
                .wire("tx.out", "fib.in");
        } else {
            g.node("dac", "iq_dac", json!({ "bandwidth": 1e14 }))
                .node(
                    "las",
                    "laser",
                    json!({ "linewidth": 0.0, "power_dbm": 16.0 }),
                )
                .node("mod", "iq_modulator", modulator)
                .wire("src.out", "dac.in")
                .wire("las.out", "mod.in")
                .wire("dac.i", "mod.i")
                .wire("dac.q", "mod.q")
                .wire("mod.out", "fib.in");
        }
        g.wire("fib.out", "fe.sig");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("dsp") else {
            panic!("{:?}", e.report("dsp"))
        };
        (**value).clone()
    }

    /// Bias errors distort the recovered constellation (a quadrature error cannot be removed by
    /// a single complex equalizer tap); zero errors change nothing.
    #[test]
    fn bias_errors_degrade_the_constellation() {
        let clean = f(&chain(json!({}), false), "snr_db");
        let zero = f(
            &chain(
                json!({ "bias_error_i": 0.0, "bias_error_q": 0.0, "bias_error_quad": 0.0 }),
                false,
            ),
            "snr_db",
        );
        assert_eq!(clean, zero);
        let quad = f(&chain(json!({ "bias_error_quad": 0.1 }), false), "snr_db");
        let iq = f(
            &chain(json!({ "bias_error_i": 0.1, "bias_error_q": -0.1 }), false),
            "snr_db",
        );
        assert!(quad < clean - 3.0, "quadrature error: {quad} vs {clean}");
        assert!(iq < clean - 3.0, "I/Q bias error: {iq} vs {clean}");
        // The combined transmitter takes the same parameters and is degraded as well.
        let tx0 = f(&chain(json!({ "drive_swing": 0.3 }), true), "snr_db");
        let tx = f(
            &chain(json!({ "drive_swing": 0.3, "bias_error_quad": 0.1 }), true),
            "snr_db",
        );
        assert!(tx < tx0 - 3.0, "{tx} vs {tx0}");
    }
}

// Fiber launch system (docs/model/fiber-launch.md; V29)
mod fiber_launch {
    use super::*;
    use crate::config::LaunchConfig;
    use crate::coupling::{couple_launch, DEFAULT_ANGULAR_POINTS};
    use crate::launch::FiberLaunchParams;
    use crate::modes::{solve, SolverParams};

    fn run(launch: Value, fiber: Value) -> (f64, Option<String>) {
        let mut g = GraphConfig::default();
        g.node(
            "las",
            "laser",
            json!({ "power_dbm": 10.0, "linewidth": 0.0 }),
        )
        .node("fl", "fiber_launch", launch)
        .node("fib", "smf", fiber)
        .node("pm", "power_meter", json!({}))
        .wire("las.out", "fl.in")
        .wire("fl.out", "fib.in")
        .wire("fib.out", "pm.in");
        let mut e = GraphEngine::new(g);
        match e.run() {
            Ok(()) => {
                let Some(Report::PowerMeter { average_power }) = e.report("pm") else {
                    panic!()
                };
                (*average_power, None)
            }
            Err(err) => (0.0, Some(err.to_string())),
        }
    }
    use serde_json::Value;

    /// V29 L5: the graph's power after the launch equals P·T_lens·T_clip·η with η the overlap of
    /// the focused beam (w₀ = λf/(πw_in), stage offset, defocus, tilt) with the fiber's modes.
    #[test]
    fn l5_launch_power_matches_overlap() {
        let fiber = json!({ "length": 1.0, "attenuation_db_per_km": 0.0 });
        let f = crate::components::fiber_config("smf", &fiber).unwrap();
        let set = solve(&SolverParams::from_fiber(&f, 1550e-9));
        for l in [
            json!({}),
            json!({ "x": 2e-6, "y": -1e-6 }),
            json!({ "z": 60e-6 }),
            json!({ "tilt_x": 0.03, "z": -20e-6 }),
            json!({ "focal_length": 6e-3, "beam_diameter": 1.5e-3 }),
        ] {
            let p: FiberLaunchParams = serde_json::from_value(l.clone()).unwrap();
            let (pw, err) = run(l.clone(), fiber.clone());
            assert!(err.is_none(), "{err:?}");
            let c = couple_launch(
                &set,
                &LaunchConfig {
                    beam_radius: p.waist(1550e-9),
                    vcsel_mode_groups: 1,
                    offset: p.x,
                    tilt: p.tilt_x,
                    offset_y: p.y,
                    tilt_y: p.tilt_y,
                    defocus: p.z,
                },
                DEFAULT_ANGULAR_POINTS,
            );
            let expect = 10e-3
                * p.clip()
                * crate::units::db_to_lin(-p.insertion_loss_db)
                * c.guided_fraction;
            assert!(
                ((pw - expect) / expect).abs() < 1e-9,
                "{l}: {pw} vs {expect}"
            );
        }
        // The default lens (11 mm, 2 mm beam: w₀ = 5.4 µm) matches G.652 at 1550 nm (99 %
        // coupled); 2 µm offset costs 0.6 dB, 100 µm of focus error 2.4 dB.
        let best = run(json!({}), fiber.clone()).0;
        assert!(best > 10e-3 * 0.9, "{best}");
        let db = |a: f64| 10.0 * (best / a).log10();
        let off = db(run(json!({ "x": 2e-6 }), fiber.clone()).0);
        let foc = db(run(json!({ "z": 100e-6 }), fiber.clone()).0);
        assert!((0.5..0.7).contains(&off), "2 µm offset: {off:.2} dB");
        assert!((2.2..2.7).contains(&foc), "100 µm defocus: {foc:.2} dB");
        // ±x and ±z (matched waist) are symmetric.
        let a = run(json!({ "x": 1.5e-6 }), fiber.clone()).0;
        let b = run(json!({ "x": -1.5e-6 }), fiber.clone()).0;
        assert!(((a - b) / a).abs() < 1e-6);
    }

    /// V29 L6: a fiber launch after a fiber is refused.
    #[test]
    fn l6_free_space_only() {
        let mut g = GraphConfig::default();
        g.node("las", "laser", json!({}))
            .node("f0", "smf", json!({ "length": 1.0 }))
            .node("fl", "fiber_launch", json!({}))
            .node("f1", "smf", json!({ "length": 1.0 }))
            .node("pm", "power_meter", json!({}))
            .wire("las.out", "f0.in")
            .wire("f0.out", "fl.in")
            .wire("fl.out", "f1.in")
            .wire("f1.out", "pm.in");
        let err = GraphEngine::new(g).run().unwrap_err().to_string();
        assert!(err.contains("free-space light"), "{err}");
    }
}

// Camera at a fiber's end face (docs/model/camera.md; V30)
mod camera {
    use super::*;
    use serde_json::Value;

    /// Laser at 1310 nm → fiber launch → fiber → camera + power meter.
    fn run(
        laser: Value,
        launch: Value,
        fiber_kind: &str,
        fiber: Value,
        cam: Value,
    ) -> (Value, f64, Vec<(String, String)>) {
        let mut g = GraphConfig::default();
        g.settings.resolution = Resolution::Mode;
        g.node("las", "laser", laser)
            .node("fl", "fiber_launch", launch)
            .node("fib", fiber_kind, fiber)
            .node("pm", "power_meter", json!({}))
            .node("cam", "camera", cam)
            .wire("las.out", "fl.in")
            .wire("fl.out", "fib.in")
            .wire("fib.out", "pm.in")
            .wire("fib.out", "cam.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("cam") else {
            panic!()
        };
        let Some(Report::PowerMeter { average_power }) = e.report("pm") else {
            panic!()
        };
        ((**value).clone(), *average_power, e.warnings())
    }
    fn parabolic() -> Value {
        json!({ "length": 2.0, "attenuation_db_per_km": 0.0, "core_radius": 25e-6, "na": 0.2,
                "profile": { "kind": "graded", "alpha": 2.0 } })
    }
    fn f(v: &Value, k: &str) -> f64 {
        v[k].as_f64().unwrap_or_else(|| panic!("{k}: {}", v[k]))
    }

    /// V30 C1: a matched, centred Gaussian launch into a parabolic fiber excites only its
    /// Gaussian LP01 (w₁² = 2a²/V): the camera's D4σ is 2w₁, the image power equals the power
    /// meter's, and there is no speckle.
    #[test]
    fn c1_lp01_spot() {
        let lam = 1310e-9;
        let set = crate::modes::solve(&crate::modes::SolverParams::from_fiber(
            &crate::components::fiber_config("custom_fiber", &parabolic()).unwrap(),
            lam,
        ));
        let w1 = (2.0 * set.core_radius.powi(2) / set.v_number).sqrt();
        let f_lens = 11e-3;
        let d = 2.0 * lam * f_lens / (std::f64::consts::PI * w1);
        let (r, pm, _) = run(
            json!({ "wavelength": lam, "linewidth": 0.0 }),
            json!({ "beam_diameter": d, "focal_length": f_lens, "clear_aperture": 0.05 }),
            "custom_fiber",
            parabolic(),
            json!({ "sensor": "ingaas", "magnification": 4.0, "pixels": 192 }),
        );
        let d4 = r["d4sigma"][0].as_f64().unwrap();
        assert!(
            (d4 / (2.0 * w1) - 1.0).abs() < 0.01,
            "D4σ {d4} vs 2w₁ {}",
            2.0 * w1
        );
        assert!(
            (f(&r, "power") / pm - 1.0).abs() < 2e-3,
            "{} vs {pm}",
            f(&r, "power")
        );
        assert!(
            f(&r, "speckle_contrast") < 0.02,
            "{}",
            f(&r, "speckle_contrast")
        );
        assert!(r["centroid"][0].as_f64().unwrap().abs() < 0.2e-6);
    }

    /// V30 C2–C3: an offset launch fills the multimode core; the image keeps the power. A narrow
    /// laser gives fully developed speckle (contrast ≈ 1 behind a polarizer, ≈ 1/√2 for two
    /// scrambled polarizations); a broad spectrum over 1 km averages it away.
    #[test]
    fn c2_c3_speckle() {
        let cam = |pol: bool| json!({ "sensor": "ingaas", "magnification": 4.0, "pixels": 128, "polarizer": pol });
        let off = json!({ "x": 12e-6, "focal_length": 4e-3 });
        let narrow = json!({ "wavelength": 1310e-9, "linewidth": 100e3 });
        let (a, pm, _) = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            cam(false),
        );
        assert!(
            (f(&a, "power") / pm - 1.0).abs() < 0.01,
            "{} vs {pm}",
            f(&a, "power")
        );
        let (b, _, _) = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            cam(true),
        );
        let (ca, cb) = (f(&a, "speckle_contrast"), f(&b, "speckle_contrast"));
        assert!((0.7..1.2).contains(&cb), "polarized contrast {cb}");
        assert!(
            (ca / cb - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.2,
            "{ca} / {cb}"
        );
        // Broad source, long fiber: many independent speckle patterns average out.
        let mut long = parabolic();
        long["length"] = json!(1000.0);
        let (c, _, _) = run(
            json!({ "wavelength": 1310e-9, "linewidth": 400e9 }),
            off,
            "custom_fiber",
            long,
            cam(true),
        );
        assert!(
            f(&c, "speckle_contrast") < 0.35 * cb,
            "broad {} vs narrow {cb}",
            f(&c, "speckle_contrast")
        );
        assert!(f(&c, "spectral_samples") > 10.0);
    }

    /// V30 C4: a silicon CMOS camera does not see 1550 nm (warning); free-space light is refused.
    #[test]
    fn c4_sensor_and_input() {
        let (r, _, w) = run(
            json!({}),
            json!({}),
            "smf",
            json!({ "length": 2.0 }),
            json!({}),
        );
        assert_eq!(f(&r, "quantum_efficiency"), 0.0);
        assert!(w.iter().any(|(_, m)| m.contains("InGaAs")), "{w:?}");
        // ND filter: the readouts are of the end face (unchanged power); at 10 dBm the 10 µs
        // minimum exposure saturates without it, and 60 dB bring the auto exposure in range.
        let cam = |nd: f64| json!({ "sensor": "ingaas", "magnification": 20.0, "nd_db": nd });
        let (a, _, wa) = run(
            json!({}),
            json!({}),
            "smf",
            json!({ "length": 2.0 }),
            cam(0.0),
        );
        let (b, _, wb) = run(
            json!({}),
            json!({}),
            "smf",
            json!({ "length": 2.0 }),
            cam(60.0),
        );
        assert!((f(&a, "power") / f(&b, "power") - 1.0).abs() < 1e-12);
        assert!(f(&a, "saturated_pixels") > 0.0 && wa.iter().any(|(_, m)| m.contains("ND")));
        assert!(f(&b, "saturated_pixels") == 0.0 && wb.is_empty(), "{wb:?}");
        assert!(f(&b, "exposure") > 10e-6);
        let mut g = GraphConfig::default();
        g.node("las", "laser", json!({}))
            .node("cam", "camera", json!({}))
            .wire("las.out", "cam.in");
        let err = GraphEngine::new(g).run().unwrap_err().to_string();
        assert!(err.contains("fiber"), "{err}");
    }

    /// V30 C5: the speckle movie (`eq:camera-drift`). Without drift every frame is the still
    /// image; a laser sweep changes the pattern only when Δν·Δτ approaches 1 (so short fiber
    /// barely moves and 1 km decorrelates); stretching the fiber changes it through the modes'
    /// optical lengths; single-mode fiber has nothing to beat (its spot stays). Every frame
    /// keeps the power.
    #[test]
    fn c5_speckle_movie() {
        let narrow = json!({ "wavelength": 1310e-9, "linewidth": 100e3 });
        let off = json!({ "x": 12e-6, "focal_length": 4e-3 });
        let cam = |extra: Value| {
            let mut c = json!({ "sensor": "ingaas", "magnification": 4.0, "pixels": 96, "polarizer": true,
                                "frames": 9, "nd_db": 30.0 });
            for (k, v) in extra.as_object().unwrap() {
                c[k] = v.clone();
            }
            c
        };
        let movie = |r: &Value| -> Vec<f64> {
            let sum = |a: &Value| {
                a.as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .sum::<f64>()
            };
            let s0 = sum(&r["image"]);
            r["movie"]
                .as_array()
                .unwrap()
                .iter()
                .map(|fr| sum(fr) / s0)
                .collect()
        };
        let still = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            cam(json!({})),
        )
        .0;
        assert_eq!(r_len(&still["movie"]), 8);
        assert!(f(&still, "frame_correlation") > 0.999_999);
        // The same 200 GHz laser sweep: 2 m of fiber keeps most of the pattern, 1 km
        // (500 times the modal delays) decorrelates it.
        let sweep = cam(json!({ "sweep_hz": 200e9 }));
        let short = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            sweep.clone(),
        )
        .0;
        let mut long = parabolic();
        long["length"] = json!(1000.0);
        let swept = run(narrow.clone(), off.clone(), "custom_fiber", long, sweep).0;
        let (cs, cl) = (
            f(&short, "frame_correlation"),
            f(&swept, "frame_correlation"),
        );
        assert!(cs > 0.9 && cl < 0.6, "2 m {cs}, 1 km {cl}");
        // Strain: 1 nε leaves the 2 m pattern, 100 µε changes it; power kept in every frame.
        let tiny = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            cam(json!({ "strain": 1e-9 })),
        )
        .0;
        assert!(
            f(&tiny, "frame_correlation") > 0.99,
            "{}",
            f(&tiny, "frame_correlation")
        );
        let pulled = run(
            narrow.clone(),
            off.clone(),
            "custom_fiber",
            parabolic(),
            cam(json!({ "strain": 1e-4 })),
        )
        .0;
        assert!(
            f(&pulled, "frame_correlation") < 0.5,
            "{}",
            f(&pulled, "frame_correlation")
        );
        for p in movie(&pulled) {
            assert!((p - 1.0).abs() < 0.03, "frame power {p}");
        }
        // Single-mode fiber: one mode, no beating.
        let sm = run(json!({}), json!({}), "smf", json!({ "length": 2.0 }),
            json!({ "sensor": "ingaas", "magnification": 20.0, "nd_db": 60.0, "frames": 5, "strain": 1e-3, "sweep_hz": 1e12 })).0;
        assert!(
            f(&sm, "frame_correlation") > 0.999_999,
            "{}",
            f(&sm, "frame_correlation")
        );
    }
    fn r_len(v: &Value) -> usize {
        v.as_array().map_or(0, |a| a.len())
    }
}

// Kerr nonlinearity of single-mode fiber (docs/model/fiber-nonlinearity.md; V31). The
// split-step itself (pure SPM, soliton, SPM broadening) is tested in nonlinear.rs.
mod nonlinearity {
    use super::*;
    use serde_json::Value;

    /// 32 GBd QPSK: coherent transmitter → 80 km G.652 → EDFA → coherent receiver.
    fn coherent(p_dbm: f64, smf: Value) -> (Value, GraphEngine) {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.settings.level = Level::Field;
        let mut fib = json!({ "length": 80e3, "attenuation_db_per_km": 0.2 });
        for (k, v) in smf.as_object().unwrap() {
            fib[k] = v.clone();
        }
        g.node("src", "qam_source", json!({ "format": "qpsk" }))
            .node(
                "tx",
                "coherent_transmitter",
                json!({ "p_avg_dbm": p_dbm, "linewidth": 0.0, "drive_swing": 0.0, "bandwidth": 1e14 }),
            )
            .node("fib", "smf", fib)
            .node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
            .node("rx", "coherent_receiver", json!({}))
            .wire("src.out", "tx.in")
            .wire("tx.out", "fib.in")
            .wire("fib.out", "amp.in")
            .wire("amp.out", "rx.in")
            .wire("src.out", "rx.ref");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("rx") else {
            panic!()
        };
        ((**value).clone(), e)
    }
    fn snr(r: &Value) -> f64 {
        r["snr_db"].as_f64().unwrap()
    }
    fn nl(e: &GraphEngine) -> Value {
        let Some(Report::FiberSpan {
            nonlinear: Some(v), ..
        }) = e.report("fib")
        else {
            panic!("no nonlinear report")
        };
        (**v).clone()
    }

    /// V31 N2: switched on with γ = 0 the split-step path reproduces the linear fiber (the lazy
    /// dispersion is undone and redone exactly), for a coherent signal and for an EML at the
    /// Field level.
    #[test]
    fn n2_linear_limit() {
        let (off, _) = coherent(4.0, json!({}));
        let (zero, _) = coherent(4.0, json!({ "nonlinear": true, "gamma": 0.0 }));
        assert!(
            (snr(&off) - snr(&zero)).abs() < 1e-6,
            "{} vs {}",
            snr(&off),
            snr(&zero)
        );
        let eml = |smf: Value| {
            let mut g = GraphConfig::default();
            g.settings.sps = 8;
            g.settings.level = Level::Field;
            g.node("src", "prbs13q", json!({}))
                .node("drv", "driver", json!({}))
                .node("eml", "eml", json!({ "chirp_alpha": 1.0 }))
                .node("fib", "smf", smf)
                .node(
                    "pin",
                    "pin",
                    json!({ "responsivity": 0.8, "responsivity_wavelength": 1310e-9 }),
                )
                .node("rx", "receiver_output", json!({}))
                .wire("src.out", "drv.in")
                .wire("drv.out", "eml.in")
                .wire("eml.out", "fib.in")
                .wire("fib.out", "pin.in")
                .wire("pin.out", "rx.in");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            let Some(Report::Receiver(m)) = e.report("rx") else {
                panic!()
            };
            m.signal.clone()
        };
        let a = eml(json!({ "length": 10e3 }));
        let b = eml(json!({ "length": 10e3, "nonlinear": true, "gamma": 0.0 }));
        let peak = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let err = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        assert!(err < 1e-9 * peak, "{err} of {peak}");
    }

    /// V31 N5: the nonlinear coefficient of G.652 from the mode solver (A_eff ≈ 80 µm²,
    /// γ ≈ 1.3 /(W·km)); the reported mean nonlinear phase is (8/9)·γ·P·L_eff; at low launch
    /// power the nonlinearity does not change the SNR, at +16 dBm it costs several dB (the
    /// reason long links have an optimum launch power).
    #[test]
    fn n5_coherent_launch_power() {
        let (lo_off, _) = coherent(-4.0, json!({}));
        let (lo_on, e) = coherent(-4.0, json!({ "nonlinear": true }));
        assert!(
            (snr(&lo_off) - snr(&lo_on)).abs() < 0.1,
            "{} vs {}",
            snr(&lo_off),
            snr(&lo_on)
        );
        let r = nl(&e);
        let a_eff = r["effective_area"].as_f64().unwrap();
        let g = r["gamma_per_w_km"].as_f64().unwrap();
        assert!((70e-12..95e-12).contains(&a_eff), "A_eff {a_eff}");
        assert!((1.0..1.6).contains(&g), "γ {g}");
        let s = &r["sources"][0];
        let p = s["launch_power"].as_f64().unwrap();
        let alpha = 0.2 * std::f64::consts::LN_10 / 10.0 / 1000.0;
        let leff = crate::nonlinear::effective_length(alpha, 80e3);
        let expect = crate::nonlinear::MANAKOV * g / 1e3 * p * leff;
        let got = s["phi_nl_mean"].as_f64().unwrap();
        assert!((got / expect - 1.0).abs() < 1e-9, "{got} vs {expect}");
        assert!(
            (p / 10f64.powf(-0.4) / 1e-3 - 1.0).abs() < 0.02,
            "launch {p}"
        );
        let (hi_off, _) = coherent(16.0, json!({}));
        let (hi_on, _) = coherent(16.0, json!({ "nonlinear": true }));
        assert!(
            snr(&hi_on) < snr(&hi_off) - 3.0,
            "{} vs {}",
            snr(&hi_on),
            snr(&hi_off)
        );
    }

    /// V31 N7: the nonlinear interference of one 32 GBd 16-QAM channel over one 80 km span,
    /// separated from the ASE as 1/SNR_NLI = 1/SNR_on − 1/SNR_off, grows as P³: its SNR falls
    /// 2 dB per dB of launch power (first-order perturbation; Poggiolini 2012).
    #[test]
    fn n7_against_the_gn_model() {
        let run = |p: f64, nl: bool| {
            let mut g = GraphConfig::default();
            g.settings.baud = 32e9;
            g.settings.sps = 8;
            g.settings.level = Level::Field;
            g.node("src", "qam_source", json!({ "format": "16qam" }))
                .node("tx", "coherent_transmitter", json!({ "p_avg_dbm": p, "linewidth": 0.0, "drive_swing": 0.0, "bandwidth": 1e14 }))
                .node("fib", "smf", json!({ "length": 80e3, "attenuation_db_per_km": 0.2, "nonlinear": nl }))
                .node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
                .node("rx", "coherent_receiver", json!({}))
                .wire("src.out", "tx.in")
                .wire("tx.out", "fib.in")
                .wire("fib.out", "amp.in")
                .wire("amp.out", "rx.in")
                .wire("src.out", "rx.ref");
            let mut e = GraphEngine::new(g);
            e.run().unwrap();
            let Some(Report::Data { value, .. }) = e.report("rx") else {
                panic!()
            };
            10f64.powf(value["snr_db"].as_f64().unwrap() / 10.0)
        };
        let nli_db = |p: f64| -10.0 * (1.0 / run(p, true) - 1.0 / run(p, false)).log10();
        let (s4, s8) = (nli_db(4.0), nli_db(8.0));
        let slope = (s4 - s8) / 4.0;
        assert!(
            (slope - 2.0).abs() < 0.15,
            "SNR_NLI {s4:.2} → {s8:.2} dB: slope {slope:.2}"
        );
    }
    /// Three 32 GBd QPSK channels (`spacing` apart, the outer ones at `p_side` dBm) into one
    /// nonlinear 80 km span, EDFA, a channel filter and a coherent receiver on the centre. Returns the
    /// centre's SNR and the fiber's nonlinear report.
    fn wdm(
        p_dbm: f64,
        p_side: Option<f64>,
        spacing: f64,
        gamma: Option<f64>,
        nonlinear: bool,
    ) -> (f64, Value) {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.settings.level = Level::Field;
        let nu0 = 299_792_458.0 / 1550e-9;
        let mut fib =
            json!({ "length": 80e3, "attenuation_db_per_km": 0.2, "nonlinear": nonlinear });
        if let Some(gm) = gamma {
            fib["gamma"] = json!(gm);
        }
        g.node("cmb", "combiner", json!({ "inputs": 3 }))
            .node("fib", "smf", fib)
            .node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
            .node(
                "rx",
                "coherent_receiver",
                json!({ "lo_wavelength": 1550e-9 }),
            )
            .wire("cmb.out", "fib.in")
            .wire("fib.out", "amp.in")
            .wire("amp.out", "rx.in")
            .wire("s1.out", "rx.ref");
        for (i, k) in [-1.0f64, 0.0, 1.0].iter().enumerate() {
            let p = if *k == 0.0 {
                p_dbm
            } else {
                p_side.unwrap_or(-40.0)
            };
            let id = format!("tx{i}");
            let sid = format!("s{i}");
            g.node(&sid, "qam_source", json!({ "format": "qpsk", "seed": 11 + i as u64 }))
                .node(
                    &id,
                    "coherent_transmitter",
                    json!({ "p_avg_dbm": p, "wavelength": 299_792_458.0 / (nu0 + k * spacing),
                            "linewidth": 0.0, "drive_swing": 0.0, "bandwidth": 1e14, "seed": 3 + i as u64 }),
                )
                .wire(&format!("{sid}.out"), &format!("{id}.in"))
                .wire(&format!("{id}.out"), &format!("cmb.in{i}"));
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("rx") else {
            panic!()
        };
        let snr = value["snr_db"].as_f64().unwrap();
        let nl = match e.report("fib") {
            Some(Report::FiberSpan {
                nonlinear: Some(v), ..
            }) => (**v).clone(),
            _ => Value::Null,
        };
        (snr, nl)
    }

    /// V31 W1: three 32 GBd QPSK channels, +6 dBm each, through one 80 km span. With γ = 0 the
    /// joint path equals the linear fiber (linear crosstalk through the channel filter
    /// included). With the Kerr effect, the centre channel's nonlinear interference (separated
    /// from ASE and linear crosstalk) is SPM alone without neighbours (SNR_NLI 30.3 dB); 50 GHz
    /// neighbours add XPM and FWM (29.2 dB); at 150 GHz walk-off and phase mismatch leave
    /// almost only SPM (30.2 dB). The report counts the channels on the joint grid.
    #[test]
    fn w1_wdm_cross_phase_and_fwm() {
        let snr =
            |side: Option<f64>, sp: f64, g: Option<f64>, nl: bool| wdm(6.0, side, sp, g, nl).0;
        let lin = snr(Some(6.0), 50e9, None, false);
        let zero = snr(Some(6.0), 50e9, Some(0.0), true);
        assert!((lin - zero).abs() < 1e-3, "linear {lin} vs γ = 0 {zero}");
        // Nonlinear interference of the centre channel, separated from the ASE and the linear
        // crosstalk of the same channel plan: 1/SNR_NLI = 1/SNR_Kerr − 1/SNR_linear.
        let nli = |side: Option<f64>, sp: f64| {
            let (a, b) = (snr(side, sp, None, true), snr(side, sp, None, false));
            -10.0 * (10f64.powf(-a / 10.0) - 10f64.powf(-b / 10.0)).log10()
        };
        let alone = nli(None, 50e9);
        let near = nli(Some(6.0), 50e9);
        let far = nli(Some(6.0), 150e9);
        assert!(
            near < alone - 0.7,
            "50 GHz NLI {near:.2} dB vs SPM only {alone:.2} dB"
        );
        assert!(
            (far - alone).abs() < 0.3 && far > near + 0.7,
            "150 GHz NLI {far:.2} dB, 50 GHz {near:.2}, SPM only {alone:.2}"
        );
        let (_, r) = wdm(6.0, Some(6.0), 50e9, None, true);
        let j = &r["sources"][0]["joint"];
        assert_eq!(j["channels"].as_u64(), Some(3), "{r}");
        assert!(j["lost_fraction"].as_f64().unwrap() < 1e-3, "{r}");
    }

    /// V31 N6: the nonlinearity needs the Field level and single-mode fiber (else a warning
    /// and a linear fiber).
    #[test]
    fn n6_warnings() {
        let mut g = GraphConfig::default();
        g.node("src", "prbs13q", json!({}))
            .node("drv", "driver", json!({}))
            .node("eml", "eml", json!({}))
            .node("fib", "smf", json!({ "length": 2e3, "nonlinear": true }))
            .node("pm", "power_meter", json!({}))
            .wire("src.out", "drv.in")
            .wire("drv.out", "eml.in")
            .wire("eml.out", "fib.in")
            .wire("fib.out", "pm.in");
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        assert!(
            e.warnings().iter().any(|(_, m)| m.contains("Field level")),
            "{:?}",
            e.warnings()
        );
        let mut g = GraphConfig::default();
        g.settings.level = Level::Field;
        g.node("las", "laser", json!({ "wavelength": 1550e-9 }))
            .node("fib", "mmf", json!({ "length": 100.0 }))
            .node("pm", "power_meter", json!({}))
            .wire("las.out", "fib.in")
            .wire("fib.out", "pm.in");
        let mut cfg = g.clone();
        cfg.nodes[1].kind = "custom_fiber".into();
        let mut p = serde_json::to_value(crate::config::FiberConfig::default()).unwrap();
        p["length"] = json!(100.0);
        p["kerr"] = json!({});
        cfg.nodes[1].params = p;
        let mut e = GraphEngine::new(cfg);
        e.run().unwrap();
        assert!(
            e.warnings().iter().any(|(_, m)| m.contains("single-mode")),
            "{:?}",
            e.warnings()
        );
    }
}

// Dual-polarization coherent transmission with a 2×2 MIMO equalizer (docs/model/
// coherent-receiver.md; V32).
mod dual_polarization {
    use super::*;
    use serde_json::Value;

    struct Dp {
        dual: bool,
        fmt: &'static str,
        smf: Value,
        att: f64,
        amp: bool,
        tx: Value,
    }

    impl Default for Dp {
        fn default() -> Self {
            Self {
                dual: true,
                fmt: "qpsk",
                smf: json!({}),
                att: 0.0,
                amp: false,
                tx: json!({}),
            }
        }
    }

    fn run(o: Dp) -> Value {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.sps = 8;
        g.settings.level = Level::Field;
        let mut tx = json!({ "linewidth": 0.0, "drive_swing": 0.0, "bandwidth": 1e14 });
        for (k, v) in o.tx.as_object().unwrap() {
            tx[k] = v.clone();
        }
        let mut fib = json!({ "length": 80e3, "attenuation_db_per_km": 0.2 });
        for (k, v) in o.smf.as_object().unwrap() {
            fib[k] = v.clone();
        }
        g.node(
            "src",
            "qam_source",
            json!({ "format": o.fmt, "dual_polarization": o.dual }),
        )
        .node("tx", "coherent_transmitter", tx)
        .node("fib", "smf", fib)
        .node("att", "attenuator", json!({ "loss_db": o.att }))
        .node("rx", "coherent_receiver", json!({ "lo_linewidth": 0.0 }))
        .wire("src.out", "tx.in")
        .wire("tx.out", "fib.in")
        .wire("fib.out", "att.in")
        .wire("src.out", "rx.ref");
        if o.amp {
            g.node("amp", "edfa", json!({ "insertion_loss_db": 1.0 }))
                .wire("att.out", "amp.in")
                .wire("amp.out", "rx.in");
        } else {
            g.wire("att.out", "rx.in");
        }
        let mut e = GraphEngine::new(g);
        e.run().unwrap();
        let Some(Report::Data { value, .. }) = e.report("rx") else {
            panic!()
        };
        (**value).clone()
    }
    fn f(r: &Value, k: &str) -> f64 {
        r[k].as_f64().unwrap_or_else(|| panic!("{k}: {}", r[k]))
    }

    /// V32 D1: DP-QPSK and DP-16-QAM over 80 km, noise-free apart from the receiver's
    /// electrical noise: both polarizations error-free; without a fiber rotation the MIMO keeps
    /// X on X.
    #[test]
    fn d1_back_to_back() {
        for fmt in ["qpsk", "16qam"] {
            let r = run(Dp {
                fmt,
                ..Default::default()
            });
            assert_eq!(r["polarizations"].as_u64(), Some(2));
            assert_eq!(f(&r, "ber"), 0.0, "{fmt}: {}", r["per_polarization"]);
            assert!(f(&r, "snr_db") > 25.0, "{fmt}: {}", f(&r, "snr_db"));
            assert_eq!(r["mimo"]["swapped"].as_bool(), Some(false));
        }
    }

    /// V32 D2: a random fiber rotation and PMD (mean DGD 4.5 ps, field level) mix the
    /// polarizations; the 2×2 MIMO equalizer separates them: both error-free, the convergence
    /// curve falls by more than 10 dB from the first block.
    #[test]
    fn d2_rotation_and_pmd() {
        for seed in [2u64, 5, 9] {
            let r = run(Dp {
                smf: json!({ "rotation": { "seed": seed }, "pmd": { "ps_per_sqrt_km": 0.5, "sections": 50, "seed": seed } }),
                ..Default::default()
            });
            assert_eq!(f(&r, "ber"), 0.0, "seed {seed}: {}", r["per_polarization"]);
            assert!(f(&r, "snr_db") > 20.0, "seed {seed}: {}", f(&r, "snr_db"));
            let c: Vec<f64> = r["mimo"]["convergence_db"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            let last = c[c.len() - 4..].iter().sum::<f64>() / 4.0;
            assert!(c[0] > last + 10.0, "seed {seed}: {} → {last}", c[0]);
        }
    }

    /// V32 D3: an X/Y swap (the transmitter's X along the LO's Y) is undone by the assignment.
    #[test]
    fn d3_swap() {
        let r = run(Dp {
            tx: json!({ "stokes": [1.0, -1.0, 0.0, 0.0] }),
            ..Default::default()
        });
        assert_eq!(f(&r, "ber"), 0.0, "{}", r["per_polarization"]);
        assert_eq!(r["mimo"]["swapped"].as_bool(), Some(true));
    }

    /// V32 D4: with ASE (preamplified after 32 dB of loss), the same launch power on two
    /// polarizations leaves each half: the DP SNR is 3 dB below the single-polarization SNR
    /// (±0.5 dB), and the BER follows the Gaussian theory of the measured SNR.
    #[test]
    fn d4_noise_and_ber() {
        let base = || Dp {
            fmt: "16qam",
            att: 16.0,
            amp: true,
            ..Default::default()
        };
        let dp = run(base());
        let sp = run(Dp {
            dual: false,
            ..base()
        });
        let d = f(&sp, "snr_db") - f(&dp, "snr_db");
        assert!(
            (d - 3.0).abs() < 0.5,
            "SP {} DP {} dB",
            f(&sp, "snr_db"),
            f(&dp, "snr_db")
        );
        let (ber, th) = (f(&dp, "ber"), f(&dp, "ber_from_snr"));
        assert!(
            ber > 0.0 && (ber / th).log10().abs() < 0.3,
            "BER {ber:.2e} vs {th:.2e}"
        );
    }

    /// V32 D6: DP-QPSK through the nonlinear fiber (both polarizations on one joint field,
    /// Manakov): at −2 dBm the Kerr effect changes the SNR by less than 0.2 dB; at +12 dBm it
    /// costs more than 3 dB; the fiber reports one signal per polarization.
    #[test]
    fn d6_dual_polarization_nonlinear() {
        let snr = |p: f64, nl: bool| {
            let r = run(Dp {
                tx: json!({ "p_avg_dbm": p }),
                smf: json!({ "nonlinear": nl }),
                amp: true,
                ..Default::default()
            });
            (f(&r, "snr_db"), f(&r, "ber"))
        };
        let (lo_on, b) = snr(-2.0, true);
        let (lo_off, _) = snr(-2.0, false);
        assert!(
            (lo_on - lo_off).abs() < 0.2 && b == 0.0,
            "{lo_on} vs {lo_off}"
        );
        let (hi_on, _) = snr(12.0, true);
        let (hi_off, _) = snr(12.0, false);
        assert!(hi_on < hi_off - 3.0, "{hi_on} vs {hi_off}");
    }

    /// V32 D5: the separate coherent DSP refuses a dual-polarization reference.
    #[test]
    fn d5_parts_refuse_dual_polarization() {
        let mut g = GraphConfig::default();
        g.settings.baud = 32e9;
        g.settings.level = Level::Field;
        g.node("src", "qam_source", json!({ "dual_polarization": true }))
            .node("tx", "coherent_transmitter", json!({}))
            .node("fib", "smf", json!({ "length": 1e3 }))
            .node("lo", "laser", json!({}))
            .node("fe", "coherent_frontend", json!({}))
            .node("dsp", "coherent_dsp", json!({}))
            .wire("src.out", "tx.in")
            .wire("tx.out", "fib.in")
            .wire("fib.out", "fe.sig")
            .wire("lo.out", "fe.lo")
            .wire("fe.i", "dsp.i")
            .wire("fe.q", "dsp.q")
            .wire("src.out", "dsp.ref");
        let err = GraphEngine::new(g).run().unwrap_err().to_string();
        assert!(err.contains("coherent_receiver"), "{err}");
    }
}
