//! Spectrum analyzers (docs/model/optical-spectrum-analyzer.md, electrical-spectrum-analyzer.md): the ESA's noise PSD integrates to
//! the mean σ², its signal PSD to the waveform variance (Parseval); the OSA shows each source
//! at its wavelength with its power.

use lightstone_analysis::nodes;
use lightstone_core::component::Report;
use lightstone_core::graph::GraphEngine;
use lightstone_core::signal::{Level, Resolution};
use lightstone_core::system::{lane_graph, LaneConfig};
use serde_json::{json, Value};

fn data(e: &GraphEngine, node: &str) -> Value {
    match e.report(node) {
        Some(Report::Data { value, .. }) => value.as_ref().clone(),
        other => panic!("{node}: no data report: {other:?}"),
    }
}

fn lane() -> LaneConfig {
    let mut l = LaneConfig::default();
    l.tx.sps = 8;
    l
}

#[test]
fn esa_integrates_to_signal_and_noise_power() {
    let mut g = lane_graph(&lane(), Resolution::Mode, Level::Power);
    // Full span so the integrals cover 0 … fs/2.
    g.node(
        "esa",
        "electrical_spectrum_analyzer",
        json!({ "stop_rel": 4.0, "points": 4000 }),
    )
    .wire("rxf.out", "esa.in");
    let mut e = GraphEngine::with_registry(g, nodes::registry());
    e.run().unwrap();
    let v = data(&e, "esa");
    let y = match e.output("rxf", "out") {
        Some(lightstone_core::component::Signal::Electrical(x)) => x.clone(),
        _ => panic!(),
    };
    let sp = e.spectral();
    let m = y.materialize(&sp, e.grid().fs());
    let mean = m.noiseless.iter().sum::<f64>() / m.noiseless.len() as f64;
    let var =
        m.noiseless.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / m.noiseless.len() as f64;
    let s2 = m.sigma.iter().map(|s| s * s).sum::<f64>() / m.sigma.len() as f64;
    let (sr, nr) = (
        v["signal_rms"].as_f64().unwrap(),
        v["noise_rms"].as_f64().unwrap(),
    );
    println!(
        "signal rms {sr:.6} vs {:.6}, noise rms {nr:.6} vs {:.6}, dc {}",
        var.sqrt(),
        s2.sqrt(),
        v["dc"]
    );
    assert!((sr / var.sqrt() - 1.0).abs() < 1e-9);
    assert!((nr / s2.sqrt() - 1.0).abs() < 1e-9);
    assert!((v["dc"].as_f64().unwrap() / mean - 1.0).abs() < 1e-12);
    assert_eq!(v["unit"], "V");
    // Thermal noise alone has the receive filter's shape: exactly −3.01 dB at f_3dB.
    let mut l = lane();
    l.rx.rin_noise = false;
    l.rx.shot_noise = false;
    let mut g = lane_graph(&l, Resolution::Mode, Level::Power);
    let f3 = 0.5 * 53.125e9;
    g.node(
        "esa",
        "electrical_spectrum_analyzer",
        json!({ "stop_rel": 4.0, "points": 4000 }),
    )
    .wire("rxf.out", "esa.in");
    let mut e = GraphEngine::with_registry(g, nodes::registry());
    e.run().unwrap();
    let v = data(&e, "esa");
    let f: Vec<f64> = serde_json::from_value(v["frequency"].clone()).unwrap();
    let nd: Vec<f64> = serde_json::from_value(v["noise_db"].clone()).unwrap();
    let i = f.iter().position(|&q| q >= f3).unwrap();
    let interp = nd[i - 1] + (nd[i] - nd[i - 1]) * (f3 - f[i - 1]) / (f[i] - f[i - 1]);
    let drop = nd[0] - interp;
    // nd[0] is the first display bin (≈ 53 MHz), where |H|² = 1 to 1e-4 dB.
    println!("thermal noise PSD at f_3dB: −{drop:.4} dB");
    assert!((drop - 3.0103).abs() < 0.01, "{drop}");
}

/// Two channels across the receive filter (TIA output → Bessel–Thomson output): the
/// transfer function CH2/CH1 is the filter's own H(f) (`eq:esa-transfer`), and CH1 alone
/// gives the same report as a single-channel analyzer.
#[test]
fn esa_transfer_function_of_the_receive_filter() {
    let mut g = lane_graph(&lane(), Resolution::Mode, Level::Power);
    g.node("esa1", "electrical_spectrum_analyzer", json!({}))
        .wire("tia.out", "esa1.in");
    g.node(
        "esa",
        "electrical_spectrum_analyzer",
        json!({ "channels": 2 }),
    )
    .wire("tia.out", "esa.in")
    .wire("rxf.out", "esa.in2");
    let mut e = GraphEngine::with_registry(g, nodes::registry());
    e.run().unwrap();
    let one = data(&e, "esa1");
    let v = data(&e, "esa");
    for k in [
        "signal_db",
        "noise_db",
        "signal_rms",
        "noise_rms",
        "snr_db",
        "dc",
        "frequency",
    ] {
        assert_eq!(v[k], one[k], "{k}");
    }
    assert_eq!(v["channels"].as_array().unwrap().len(), 2);
    let t = &v["transfer"][0];
    assert_eq!(t["port"], "in2");
    assert_eq!(t["unit"], "V/V");
    let f: Vec<f64> = serde_json::from_value(v["frequency"].clone()).unwrap();
    let g_db: Vec<Option<f64>> = serde_json::from_value(t["gain_db"].clone()).unwrap();
    let gd: Vec<Option<f64>> = serde_json::from_value(t["group_delay"].clone()).unwrap();
    let baud = 53.125e9;
    let bt = lightstone_core::dsp::BesselThomson4::new(0.5 * baud);
    let (mut worst_db, mut worst_gd, mut worst_gd_hi, mut checked) = (0f64, 0f64, 0f64, 0);
    for (i, &fi) in f.iter().enumerate() {
        // Away from the NRZ-hold nulls at multiples of the symbol rate.
        let r = (fi / baud).fract();
        if fi > 1.2 * baud || !(0.05..0.95).contains(&r) {
            continue;
        }
        let (Some(gm), Some(gdm)) = (g_db[i], gd[i]) else {
            continue;
        };
        let ga = 20.0 * bt.response(fi).norm().log10();
        // Analytic group delay by a central difference of the phase.
        let h = 1e6;
        let ph = |x: f64| bt.response(x).arg();
        let mut dp = ph(fi + h) - ph(fi - h);
        dp -= (2.0 * std::f64::consts::PI) * (dp / (2.0 * std::f64::consts::PI)).round();
        let gda = -dp / (2.0 * std::f64::consts::PI * 2.0 * h);
        worst_db = worst_db.max((gm - ga).abs());
        // The group delay is a phase difference over ±3 display bins; the weighting by the
        // PRBS line powers within a bin makes it scatter by < 0.1 ps where the filter's own
        // group delay changes fast (above f_3dB).
        if fi <= 0.5 * baud {
            worst_gd = worst_gd.max((gdm - gda).abs());
        } else {
            worst_gd_hi = worst_gd_hi.max((gdm - gda).abs());
        }
        checked += 1;
    }
    let f3 = t["f3db"].as_f64().unwrap();
    let tau0 = t["delay"].as_f64().unwrap();
    println!(
        "{checked} bins: |H| within {worst_db:.4} dB, group delay within {:.3} ps (≤ f_3dB) / \
         {:.3} ps (to 1.2 baud); f3dB {:.3} GHz, delay {:.3} ps (BT DC group delay {:.3} ps)",
        worst_gd * 1e12,
        worst_gd_hi * 1e12,
        f3 / 1e9,
        tau0 * 1e12,
        bt.dc_group_delay() * 1e12
    );
    assert!(checked > 200, "{checked}");
    assert!(worst_db < 0.02, "{worst_db} dB");
    assert!(worst_gd < 0.01e-12, "{} ps", worst_gd * 1e12);
    assert!(worst_gd_hi < 0.15e-12, "{} ps", worst_gd_hi * 1e12);
    assert!((f3 / (0.5 * baud) - 1.0).abs() < 0.005, "{f3}");
    assert!(t["gain_lf_db"].as_f64().unwrap().abs() < 0.01);
    assert!((tau0 - bt.dc_group_delay()).abs() < 1e-12, "{tau0}");
}

#[test]
fn osa_shows_each_source() {
    let mut g = lane_graph(&lane(), Resolution::Mode, Level::Power);
    g.node("osa", "optical_spectrum_analyzer", json!({}))
        .wire("el1.out", "osa.in");
    let mut e = GraphEngine::with_registry(g, nodes::registry());
    e.run().unwrap();
    let v = data(&e, "osa");
    let pw = match e.output("el1", "out") {
        Some(lightstone_core::component::Signal::Optical(o)) => o.forward.average_power(),
        _ => panic!(),
    };
    assert!((v["total_power"].as_f64().unwrap() / pw - 1.0).abs() < 1e-12);
    let peak = v["peak"]["wavelength"].as_f64().unwrap();
    assert!((peak - 850e-9).abs() <= 0.1e-9, "{peak}");
    // Peak power per RBW: P·(Φ(+½RBW/σ) − Φ(−½RBW/σ)) for σ = 0.4 nm, RBW = 0.1 nm.
    let frac = 1.0 - 2.0 * lightstone_analysis::stats::q_func(0.05 / 0.4);
    let want = 10.0 * (pw * frac / 1e-3).log10();
    let got = v["peak"]["power_dbm"].as_f64().unwrap();
    assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    // The trace integrates to the total power (RBW / point spacing = 0.5).
    let tr: Vec<f64> = serde_json::from_value(v["power_dbm"].clone()).unwrap();
    let sum: f64 = tr.iter().map(|d| 1e-3 * 10f64.powf(d / 10.0)).sum::<f64>() * (0.2 / 0.1);
    assert!((sum / pw - 1.0).abs() < 1e-3, "{}", sum / pw);
}
