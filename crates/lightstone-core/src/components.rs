//! Built-in graph components. The physics is the validated code of the `tx`, `modes`,
//! `coupling`, `fiber` and `rx` modules, arranged as nodes.
//!
//! | kind | inputs → outputs |
//! |---|---|
//! | `prbs13q` | → `out` (data) |
//! | `driver` | `in` (data) → `out` (electrical, normalized drive 0…1) |
//! | `vcsel` | `in` (drive) → `out` (optical) |
//! | `connector`, `attenuator`, `optical_isolator`, `fiber` (`mmf`, `smf`, `fmf`, `custom_fiber`) | `in` → `out` (optical) |
//! | `mode_mux`, `mode_demux` | `in0` … → `out` / `in` → `out0` … (mode groups, `sdm`) |
//! | `splitter` | `in` → `out0` … `outN−1` (optical) |
//! | `combiner` | `in0` … `inN−1` → `out` (optical) |
//! | `bandpass_filter` | `in` → `out` (optical, wavelength-selective) |
//! | `wdm_mux`, `wdm_demux` | `in0` … → `out` / `in` → `out0` … (optical, per-channel passbands) |
//! | `probe` | `in` → `out`, `tap` (optical; ideal or realistic tap) |
//! | `power_meter` | `in` (optical, monitor) |
//! | `bias_controller` | → `bias_i`, `bias_q`, `bias_quad` (voltages: bias errors for an `iq_modulator` with `bias_ports`) |
//! | `pin` | `in` (optical) → `out` (current) |
//! | `tia` | `in` (current) → `out` (voltage); nonlinear with `clip` |
//! | `bessel_thomson` | `in` → `out` (electrical) |
//! | `ffe` | `in` (electrical), `ref` (data) → `out` (electrical): receiver equalizer |
//! | `receiver_output` | `in` (electrical): materializes waveforms and σ(t) (formerly `decision`) |
//!
//! Custom kinds are registered through [`crate::custom`].

use crate::component::*;
use crate::config::{
    DispersionSpec, EmlConfig, FiberConfig, JitterConfig, LaunchConfig, MmfType, SmfType, TxConfig,
    VcselConfig, MMF_MAX_ATTENUATION_DB_PER_KM, SMF_MAX_ATTENUATION_DB_PER_KM,
};
use crate::coupling::{Coupling, ModeCoupling};
use crate::dsp::{freq, BesselThomson4};
use crate::graph::{NodeInfo, Registry};
use crate::modes::{ModeSet, SolverParams};
use crate::prbs::PRBS13_DEFAULT_SEED;
use crate::rng::Rng;
use crate::signal::*;
use crate::system::{AttenuatorConfig, ConnectorConfig};
use crate::tx::{self, TxOutput, VcselResponse};
use crate::units::{attenuation_transmission, db_to_lin, dbm_to_w, Q_E};
use num_complex::Complex64;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Seed XOR used by the transmitter noise stream (unchanged from the pre-graph engine).
pub const TX_SEED_XOR: u64 = 0x7458_0000_0000_0001;
/// Seed XOR used by the driver's random-jitter stream.
pub const JITTER_SEED_XOR: u64 = 0x4a54_0000_0000_0003;
/// Seed XOR used by the receiver noise stream.
pub const RX_SEED_XOR: u64 = 0x5258_0000_0000_0002;
/// Random-stream order of receiver noise terms sharing one seed.
const THERMAL_ORDER: u32 = 0;
const SHOT_ORDER: u32 = 1;
const SIG_ASE_ORDER: u32 = 2;
const ASE_ASE_ORDER: u32 = 3;

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub(crate) fn default_seed(info: &NodeInfo, xor: u64) -> u64 {
    info.settings.seed ^ xor ^ fnv(info.id)
}

pub(crate) fn parse<T: DeserializeOwned + Default>(v: &serde_json::Value) -> Result<T, String> {
    if v.is_null() {
        return Ok(T::default());
    }
    serde_json::from_value(v.clone()).map_err(|e| format!("invalid parameters: {e}"))
}

pub(crate) fn optical() -> PortType {
    PortType::Optical
}

pub(crate) fn one_optical(sig: OpticalSignal) -> Output {
    Output::signals(vec![Signal::Optical(Arc::new(OpticalWave::forward(sig)))])
}

fn one_electrical(e: ElectricalSignal) -> Output {
    Output::signals(vec![Signal::Electrical(Arc::new(e))])
}

/// Default parameters of a built-in kind, as JSON (for editors: new nodes start with
/// explicit values). `None` for unknown kinds.
pub fn default_params(kind: &str) -> Option<serde_json::Value> {
    let v = |x: serde_json::Result<serde_json::Value>| x.expect("serializable");
    Some(match kind {
        "prbs13q" => v(serde_json::to_value(PrbsParams::default())),
        "power_meter" | "receiver_output" => serde_json::json!({}),
        "driver" => v(serde_json::to_value(DriverParams::default())),
        "vcsel" => v(serde_json::to_value(VcselParams::default())),
        "eml" => v(serde_json::to_value(EmlParams::default())),
        "connector" => v(serde_json::to_value(ConnectorConfig::default())),
        "attenuator" => v(serde_json::to_value(AttenuatorConfig::default())),
        "optical_isolator" => v(serde_json::to_value(IsolatorParams::default())),
        "custom_fiber" => v(serde_json::to_value(FiberConfig::default())),
        "mmf" => v(serde_json::to_value(MmfParams::default())),
        "smf" => v(serde_json::to_value(SmfParams::default())),
        "fmf" => v(serde_json::to_value(crate::sdm::FmfParams::default())),
        "edfa" => v(serde_json::to_value(crate::edfa::EdfaParams::default())),
        "qam_source" => v(serde_json::to_value(
            crate::coherent::QamSourceParams::default(),
        )),
        "coherent_transmitter" => v(serde_json::to_value(
            crate::coherent::CoherentTxParams::default(),
        )),
        "coherent_receiver" => v(serde_json::to_value(
            crate::coherent::CoherentRxParams::default(),
        )),
        "laser" => v(serde_json::to_value(crate::coherent::LaserParams::default())),
        "iq_dac" => v(serde_json::to_value(crate::coherent::IqDacParams::default())),
        "bias_controller" => v(serde_json::to_value(
            crate::coherent::BiasControllerParams::default(),
        )),
        "iq_modulator" => v(serde_json::to_value(
            crate::coherent::IqModulatorParams::default(),
        )),
        "coherent_frontend" => v(serde_json::to_value(
            crate::coherent::CoherentFrontendParams::default(),
        )),
        "coherent_dsp" => v(serde_json::to_value(
            crate::coherent::CoherentDspParams::default(),
        )),
        "erbium_fiber" => crate::edfa::ErbiumFiberParams::default_json(),
        "fiber_launch" => v(serde_json::to_value(
            crate::launch::FiberLaunchParams::default(),
        )),
        "camera" => v(serde_json::to_value(crate::camera::CameraParams::default())),
        "pump_laser" => v(serde_json::to_value(crate::edfa::PumpLaserParams::default())),
        "mode_mux" | "mode_demux" => v(serde_json::to_value(
            crate::sdm::ModeGroupMuxParams::default(),
        )),
        "splitter" => v(serde_json::to_value(SplitterParams::default())),
        "combiner" => v(serde_json::to_value(CombinerParams::default())),
        "probe" => v(serde_json::to_value(ProbeParams::default())),
        "pin" => v(serde_json::to_value(PinParams::default())),
        "tia" => v(serde_json::to_value(TiaParams::default())),
        "bessel_thomson" => v(serde_json::to_value(BtParams::default())),
        "ffe" => v(serde_json::to_value(crate::ffe::FfeParams::default())),
        "bandpass_filter" => v(serde_json::to_value(crate::wdm::BandpassParams::default())),
        "wdm_mux" | "wdm_demux" => v(serde_json::to_value(crate::wdm::WdmParams::default())),
        "polarizer" | "pbs" | "pbc" => v(serde_json::to_value(
            crate::polarization::PolarizerParams::default(),
        )),
        "waveplate" => v(serde_json::to_value(
            crate::polarization::WaveplateParams::default(),
        )),
        "polarization_controller" => v(serde_json::to_value(
            crate::polarization::PolarizationControllerParams::default(),
        )),
        "poincare_analyzer" => v(serde_json::to_value(
            crate::polarization::PoincareParams::default(),
        )),
        crate::example::KIND => v(serde_json::to_value(
            crate::example::RustExampleParams::default(),
        )),
        _ => return None,
    })
}

/// Full fiber parameters (a `custom_fiber` configuration) of a fiber node of kind `mmf` or
/// `custom_fiber`; `None` for other kinds or invalid parameters.
pub fn fiber_config(kind: &str, params: &serde_json::Value) -> Option<FiberConfig> {
    match crate::graph::canonical_kind(kind) {
        "mmf" => MmfParams::fiber(params).ok(),
        "smf" => SmfParams::fiber(params).ok(),
        "fmf" => crate::sdm::FmfParams::fiber(params).ok(),
        "custom_fiber" => serde_json::from_value(params.clone()).ok(),
        _ => None,
    }
}

/// Register all built-in components.
pub fn register_builtins(r: &mut Registry) {
    r.register_builtin("prbs13q", |p, i| Ok(Box::new(Prbs::new(p, i)?)));
    r.register_builtin("driver", |p, i| Ok(Box::new(Driver::new(p, i)?)));
    r.register_builtin("vcsel", |p, i| Ok(Box::new(Vcsel::new(p, i)?)));
    r.register_builtin("eml", |p, i| Ok(Box::new(Eml::new(p, i)?)));
    r.register_builtin("connector", |p, _| Ok(Box::new(Connector(parse(p)?))));
    r.register_builtin("attenuator", |p, _| Ok(Box::new(Attenuator(parse(p)?))));
    r.register_builtin("optical_isolator", |p, _| {
        let p: IsolatorParams = parse(p)?;
        p.check()?;
        Ok(Box::new(OpticalIsolator(p)))
    });
    r.register_builtin("custom_fiber", |p, _| Ok(Box::new(Fiber(parse(p)?))));
    r.register_builtin("mmf", |p, _| Ok(Box::new(Fiber(MmfParams::fiber(p)?))));
    r.register_builtin("smf", |p, _| Ok(Box::new(Fiber(SmfParams::fiber(p)?))));
    r.register_builtin("fmf", |p, _| {
        Ok(Box::new(Fiber(crate::sdm::FmfParams::fiber(p)?)))
    });
    r.register_builtin("edfa", |p, _| {
        let p: crate::edfa::EdfaParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::edfa::Edfa(p)))
    });
    r.register_builtin("erbium_fiber", |json, _| {
        let mut p: crate::edfa::ErbiumFiberParams = parse(json)?;
        // A bare doped fiber has no insertion loss unless given (the `edfa` default is 1 dB).
        if json.get("insertion_loss_db").is_none() {
            p.fiber.insertion_loss_db = 0.0;
        }
        p.fiber.check()?;
        Ok(Box::new(crate::edfa::ErbiumFiber(p)))
    });
    r.register_builtin("camera", |p, _| {
        let p: crate::camera::CameraParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::camera::Camera(p)))
    });
    r.register_builtin("fiber_launch", |p, _| {
        let p: crate::launch::FiberLaunchParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::launch::FiberLaunch(p)))
    });
    r.register_builtin("pump_laser", |p, _| {
        let p: crate::edfa::PumpLaserParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::edfa::PumpLaser(p)))
    });
    {
        use crate::coherent::*;
        r.register_builtin("qam_source", |p, _| Ok(Box::new(QamSource(parse(p)?))));
        r.register_builtin("coherent_transmitter", |p, _| {
            let p: CoherentTxParams = parse(p)?;
            p.check()?;
            Ok(Box::new(CoherentTx(p)))
        });
        r.register_builtin("coherent_receiver", |p, _| {
            let p: CoherentRxParams = parse(p)?;
            p.check()?;
            Ok(Box::new(CoherentRx(p)))
        });
        r.register_builtin("laser", |p, _| {
            let p: LaserParams = parse(p)?;
            p.check()?;
            Ok(Box::new(Laser(p)))
        });
        r.register_builtin("iq_dac", |p, _| {
            let p: IqDacParams = parse(p)?;
            p.check()?;
            Ok(Box::new(IqDac(p)))
        });
        r.register_builtin("bias_controller", |p, _| {
            let p: BiasControllerParams = parse(p)?;
            p.check()?;
            Ok(Box::new(BiasController(p)))
        });
        r.register_builtin("iq_modulator", |p, _| {
            let p: IqModulatorParams = parse(p)?;
            p.check()?;
            Ok(Box::new(IqModulator(p)))
        });
        r.register_builtin("coherent_frontend", |p, _| {
            let p: CoherentFrontendParams = parse(p)?;
            p.check()?;
            Ok(Box::new(CoherentFrontend(p)))
        });
        r.register_builtin("coherent_dsp", |p, _| {
            let p: CoherentDspParams = parse(p)?;
            p.check()?;
            Ok(Box::new(CoherentDsp(p)))
        });
    }
    r.register_builtin("mode_mux", |p, _| {
        let p: crate::sdm::ModeGroupMuxParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::sdm::ModeGroupMux(p)))
    });
    r.register_builtin("mode_demux", |p, _| {
        let p: crate::sdm::ModeGroupMuxParams = parse(p)?;
        p.check()?;
        Ok(Box::new(crate::sdm::ModeGroupDemux(p)))
    });
    r.register_builtin("splitter", |p, _| Ok(Box::new(Splitter::new(p)?)));
    r.register_builtin("combiner", |p, _| Ok(Box::new(Combiner::new(p)?)));
    r.register_builtin("probe", |p, _| Ok(Box::new(Probe(parse(p)?))));
    r.register_builtin("power_meter", |_, _| Ok(Box::new(PowerMeter)));
    r.register_builtin("pin", |p, i| Ok(Box::new(Pin::new(p, i)?)));
    r.register_builtin("tia", |p, i| Ok(Box::new(Tia::new(p, i)?)));
    r.register_builtin("bessel_thomson", |p, _| Ok(Box::new(Bt(parse(p)?))));
    r.register_builtin("ffe", |p, _| Ok(Box::new(crate::ffe::Ffe::new(parse(p)?)?)));
    r.register_builtin("bandpass_filter", |p, _| {
        Ok(Box::new(crate::wdm::Bandpass::new(p)?))
    });
    r.register_builtin("wdm_mux", |p, _| Ok(Box::new(crate::wdm::WdmMux::new(p)?)));
    r.register_builtin("wdm_demux", |p, _| {
        Ok(Box::new(crate::wdm::WdmDemux::new(p)?))
    });
    r.register_builtin("receiver_output", |_, _| Ok(Box::new(ReceiverOutput)));
    {
        use crate::polarization::*;
        r.register_builtin("polarizer", |p, _| {
            let p: PolarizerParams = parse(p)?;
            p_check(&p)?;
            Ok(Box::new(Polarizer(p)))
        });
        r.register_builtin("waveplate", |p, _| Ok(Box::new(Waveplate(parse(p)?))));
        r.register_builtin("polarization_controller", |p, _| {
            let p: PolarizationControllerParams = parse(p)?;
            p.check()?;
            Ok(Box::new(PolarizationController(p)))
        });
        r.register_builtin("pbs", |p, _| {
            let p: PolarizerParams = parse(p)?;
            p_check(&p)?;
            Ok(Box::new(Pbs(p)))
        });
        r.register_builtin("pbc", |p, _| {
            let p: PolarizerParams = parse(p)?;
            p_check(&p)?;
            Ok(Box::new(Pbc(p)))
        });
        r.register_builtin("poincare_analyzer", |p, _| {
            Ok(Box::new(PoincareAnalyzer(parse(p)?)))
        });
    }
    // Example component written in Rust (docs/model/rust-example.md).
    r.register_builtin(crate::example::KIND, |p, _| {
        Ok(Box::new(crate::example::RustExample::new(p)?))
    });
}

// ---------------------------------------------------------------------------------------------
// Pattern and driver
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct PrbsParams {
    seed: Option<u16>,
    /// Alphabet size: 4 = PAM-4 (PRBS13Q), 2 = NRZ (PRBS13).
    levels: u8,
    /// `"prbs13q"` (default; PRBS13 for NRZ), `"prbs15q"` (PAM-4 only, 32 767 symbols; needs
    /// `settings.pattern_length = 32767`) or `"ssprq"` (PAM-4 only, 65 535 symbols; needs
    /// `settings.pattern_length = 65535`).
    pattern: String,
}

impl Default for PrbsParams {
    fn default() -> Self {
        Self {
            seed: None,
            levels: 4,
            pattern: "prbs13q".into(),
        }
    }
}

/// Pattern source (node kind `prbs13q`): PRBS13Q for PAM-4 or PRBS13 for NRZ.
struct Prbs {
    seed: u16,
    levels: u8,
    pattern: String,
}

impl Prbs {
    fn new(p: &serde_json::Value, _: &NodeInfo) -> Result<Self, String> {
        let p: PrbsParams = parse(p)?;
        let seed = p.seed.unwrap_or(PRBS13_DEFAULT_SEED);
        if seed & 0x1FFF == 0 {
            return Err("PRBS13 seed must be nonzero (13 bits).".into());
        }
        crate::prbs::named_pattern(&p.pattern, p.levels, seed)?;
        Ok(Self {
            seed,
            levels: p.levels,
            pattern: p.pattern,
        })
    }
}

impl Component for Prbs {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", PortType::Data)]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, _: &[Signal]) -> Result<Output, String> {
        let one = crate::prbs::named_pattern(&self.pattern, self.levels, self.seed)?;
        if !ctx.grid.n_symbols.is_multiple_of(one.len()) {
            return Err(format!(
                "The pattern has {} symbols, but the simulation grid has {} \
                 (settings.pattern_length = {}); set pattern_length to {}.",
                one.len(),
                ctx.grid.n_symbols,
                ctx.settings.pattern_length,
                one.len()
            ));
        }
        let periods = ctx.grid.n_symbols / one.len();
        let mut s = Vec::with_capacity(ctx.grid.n_symbols);
        for _ in 0..periods {
            s.extend_from_slice(&one);
        }
        Ok(Output::signals(vec![Signal::Data(Arc::new(DataSignal {
            symbols: Arc::new(s),
            levels: self.levels,
            qam: false,
            symbols_y: None,
        }))]))
    }
}

/// Driver parameters (node kind `driver`): transmitter jitter and the seed of its random
/// part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DriverParams {
    #[serde(flatten)]
    pub jitter: JitterConfig,
    #[serde(with = "crate::seed::opt")]
    pub seed: Option<u64>,
    /// Transmitter FIR (pre-emphasis, `eq:tx-fir`): T-spaced taps, e.g. \[c₋₁, c₀, c₁\] as in
    /// a SerDes. Normalized to Σc = 1 (the settled levels keep their values). Empty = none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tx_fir: Vec<f64>,
    /// Index of the main tap in `tx_fir`; `None` = the largest tap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_fir_main: Option<usize>,
    /// Level separation mismatch R_LM of PAM-4 (`eq:tx-rlm`): the inner drive levels move
    /// towards the middle, 0.5 ∓ R_LM/6. 1 = equally spaced (default); ignored for NRZ.
    #[serde(skip_serializing_if = "is_one")]
    pub rlm: f64,
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

impl Default for DriverParams {
    fn default() -> Self {
        Self {
            jitter: JitterConfig::default(),
            seed: None,
            tx_fir: Vec::new(),
            tx_fir_main: None,
            rlm: 1.0,
        }
    }
}

impl DriverParams {
    /// T-spaced FIR transfer function H(f) = Σ c_k e^{−j2πf(k − main)T} / Σc, or `None`.
    pub fn fir_response(&self, baud: f64) -> Option<impl Fn(f64) -> Complex64 + '_> {
        if self.tx_fir.is_empty() {
            return None;
        }
        let main = self.fir_main();
        let sum: f64 = self.tx_fir.iter().sum();
        Some(move |f: f64| {
            self.tx_fir
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    Complex64::from_polar(
                        c / sum,
                        -2.0 * std::f64::consts::PI * f * (k as f64 - main as f64) / baud,
                    )
                })
                .sum()
        })
    }

    fn fir_main(&self) -> usize {
        self.tx_fir_main.unwrap_or_else(|| {
            self.tx_fir
                .iter()
                .enumerate()
                .fold(
                    (0, f64::MIN),
                    |m, (i, &c)| if c.abs() > m.1 { (i, c.abs()) } else { m },
                )
                .0
        })
    }
}

/// RJ above this fraction of a UI makes the first-order slope-noise model questionable.
const RJ_WARN_UI: f64 = 0.05;

/// Driver: maps the symbols to the normalized drive levels k/(M−1) (PAM-4: 0, ⅓, ⅔, 1;
/// NRZ: 0, 1) as a band-limited NRZ-hold waveform (`eq:tx-nrz`), with optional transmitter
/// jitter (`eq:tx-jitter`): deterministic edge shifts (DCD, SJ) in the spectrum
/// (`eq:tx-edge-shift`) and random jitter as an equivalent slope-noise term.
struct Driver {
    p: DriverParams,
    seed: u64,
}

impl Driver {
    fn new(p: &serde_json::Value, info: &NodeInfo) -> Result<Self, String> {
        let p: DriverParams = parse(p)?;
        let j = &p.jitter;
        for (name, v) in [
            ("rj_rms", j.rj_rms),
            ("dcd", j.dcd),
            ("sj_amplitude", j.sj_amplitude),
            ("cdr_corner", j.cdr_corner),
        ] {
            if !(v >= 0.0 && v.is_finite()) {
                return Err(format!("{name} must be ≥ 0."));
            }
        }
        if j.sj_amplitude > 0.0 && !(j.sj_frequency > 0.0 && j.sj_frequency.is_finite()) {
            return Err("sj_frequency must be > 0.".into());
        }
        if !p.tx_fir.is_empty() {
            if p.tx_fir.len() > 7 || p.tx_fir.iter().any(|c| !c.is_finite()) {
                return Err("tx_fir must have 1 … 7 finite taps.".into());
            }
            let sum: f64 = p.tx_fir.iter().sum();
            if sum.abs() < 1e-3 * p.tx_fir.iter().map(|c| c.abs()).sum::<f64>().max(1e-300) {
                return Err(
                    "tx_fir taps must not sum to zero (they are normalized to Σc = 1).".into(),
                );
            }
            if p.tx_fir_main.is_some_and(|m| m >= p.tx_fir.len()) {
                return Err("tx_fir_main must index a tap of tx_fir.".into());
            }
        }
        if !(p.rlm > 0.0 && p.rlm <= 1.0) {
            return Err("rlm must be in (0, 1] (1 = equally spaced levels).".into());
        }
        let seed = p
            .seed
            .unwrap_or_else(|| default_seed(info, JITTER_SEED_XOR));
        Ok(Self { p, seed })
    }
}

/// Deterministic jitter of a pattern: edge shifts τₙ \[UI\] at every symbol boundary, the SJ
/// frequency actually used (rounded to the record's frequency grid) and warnings.
#[derive(Clone, Debug)]
pub struct DeterministicJitter {
    pub tau: Vec<f64>,
    pub sj_frequency: Option<f64>,
    pub warnings: Vec<String>,
}

/// Edge shifts of the configured DCD and SJ (`eq:tx-jitter`).
pub fn deterministic_jitter(
    j: &JitterConfig,
    symbols: &[u8],
    baud: f64,
) -> Result<DeterministicJitter, String> {
    let ns = symbols.len();
    let mut tau = vec![0.0; ns];
    let mut warnings = Vec::new();
    if j.dcd > 0.0 {
        let half = 0.5 * j.dcd * baud;
        for (i, t) in tau.iter_mut().enumerate() {
            let prev = symbols[(i + ns - 1) % ns];
            *t = match symbols[i].cmp(&prev) {
                std::cmp::Ordering::Greater => -half,
                std::cmp::Ordering::Less => half,
                std::cmp::Ordering::Equal => 0.0,
            };
        }
    }
    let mut f_used = None;
    if j.sj_amplitude > 0.0 {
        let f_rec = baud / ns as f64;
        let bins = (j.sj_frequency / f_rec).round().max(1.0);
        let f = bins * f_rec;
        if f >= 0.5 * baud {
            return Err("sj_frequency must be below half the symbol rate.".into());
        }
        if (f - j.sj_frequency).abs() > 1e-3 * j.sj_frequency {
            warnings.push(format!(
                "SJ frequency rounded to {:.4} MHz (multiple of the record's frequency \
                 resolution {:.4} MHz; more pattern periods give a finer grid).",
                f * 1e-6,
                f_rec * 1e-6
            ));
        }
        // Jitter relative to the recovered clock: × jf/(f_c + jf).
        let h = if j.cdr_corner > 0.0 {
            Complex64::new(0.0, f) / Complex64::new(j.cdr_corner, f)
        } else {
            Complex64::new(1.0, 0.0)
        };
        let a = j.sj_amplitude * baud * h.norm();
        let ph = h.arg();
        for (i, t) in tau.iter_mut().enumerate() {
            *t += a * (2.0 * std::f64::consts::PI * bins * i as f64 / ns as f64 + ph).sin();
        }
        f_used = Some(f);
    }
    Ok(DeterministicJitter {
        tau,
        sj_frequency: f_used,
        warnings,
    })
}

impl Component for Driver {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", PortType::Data)]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "out",
            PortType::Electrical(Some(Quantity::Dimensionless)),
        )]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let d = inputs[0].as_data()?;
        if d.symbols.len() != ctx.grid.n_symbols {
            return Err("symbol count does not match the simulation grid".into());
        }
        if !(d.levels == 2 || d.levels == 4) {
            return Err(format!(
                "the driver maps NRZ (2) or PAM-4 (4) symbols, got {} levels",
                d.levels
            ));
        }
        let mut levels = tx::drive_levels(d.levels);
        if d.levels == 4 && self.p.rlm != 1.0 {
            // eq:tx-rlm: inner levels 0.5 ∓ R_LM/6 (R_LM = 3·ES with ES = (L₁ − ½)/(L₀ − ½)).
            levels[1] = 0.5 - self.p.rlm / 6.0;
            levels[2] = 0.5 + self.p.rlm / 6.0;
        }
        let (sps, baud) = (ctx.grid.sps, ctx.grid.baud);
        let j = &self.p.jitter;
        let mut warnings = Vec::new();
        let (base, tau) = if j.dcd > 0.0 || j.sj_amplitude > 0.0 {
            let dj = deterministic_jitter(j, &d.symbols, baud)?;
            warnings.extend(dj.warnings);
            let tau = dj.tau;
            // Edges must keep their order: consecutive edge times strictly increasing.
            let ed = tx::edges(&d.symbols, &levels, sps, &tau);
            let ns = d.symbols.len() as f64;
            for (a, b) in ed.iter().zip(ed.iter().cycle().skip(1)) {
                let ta = a.symbol as f64 + tau[a.symbol];
                let mut tb = b.symbol as f64 + tau[b.symbol];
                if b.symbol <= a.symbol {
                    tb += ns;
                }
                if tb <= ta {
                    return Err(
                        "Deterministic jitter larger than the edge spacing: edges would cross. \
                         Reduce dcd or sj_amplitude."
                            .into(),
                    );
                }
            }
            (
                tx::shifted_nrz_spectrum(&d.symbols, &levels, sps, &tau, &ctx.spectral),
                tau,
            )
        } else {
            (
                tx::nrz_spectrum(&d.symbols, &levels, sps),
                vec![0.0; d.symbols.len()],
            )
        };
        let mut noise = Vec::new();
        if j.rj_rms > 0.0 {
            // Equivalent slope noise: an edge Δ shifted by a Gaussian τ adds −Δ·τ·δ(t − tₑ),
            // a band-limited impulse at the edge's exact position. As per-sample white noise:
            // weight a = Δ·σ_RJ/Δt, strength S = 2a²/fs (variance a² for an impulse on the
            // grid); both trains are placed at the fractional positions spectrally.
            let fs = ctx.grid.fs();
            let sigma_ui = j.rj_rms * baud;
            if sigma_ui > RJ_WARN_UI {
                warnings.push(format!(
                    "RJ of {:.3} UI RMS: the slope-noise model assumes jitter much smaller than \
                     the edge rise time.",
                    sigma_ui
                ));
            }
            let mut rng = Rng::new(self.seed);
            let ed = tx::edges(&d.symbols, &levels, sps, &tau);
            let mut w = Vec::with_capacity(ed.len());
            let mut s = Vec::with_capacity(ed.len());
            for e in &ed {
                let a = e.step * sigma_ui * sps as f64;
                w.push((e.position, -a * rng.normal()));
                s.push((e.position, 2.0 * a * a / fs));
            }
            let mut s_spec = tx::impulse_train_spectrum(&s, &ctx.spectral);
            // Keep the strength's DC exact (Σ S); its Nyquist bin is not used.
            s_spec[0] = Complex64::new(s.iter().map(|x| x.1).sum(), 0.0);
            noise.push(NoiseTerm {
                kind: NoiseKind::Jitter,
                strength: Strength::Varying {
                    spectrum: Arc::new(s_spec),
                    waveform: None,
                },
                filter: None,
                gain: 1.0,
                realization: Realization::Given(Arc::new(tx::impulse_train_spectrum(
                    &w,
                    &ctx.spectral,
                ))),
            });
        }
        // eq:tx-fir: the T-spaced pre-emphasis acts on the drive waveform, jitter included.
        let mut base = base;
        if let Some(h) = self.p.fir_response(baud) {
            let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
            let hf: Vec<Complex64> = (0..n).map(|k| h(freq(k, n, fs))).collect();
            for (c, h) in base.iter_mut().zip(&hf) {
                *c *= h;
            }
            let hf = Arc::new(hf);
            for t in noise.iter_mut() {
                t.filter = Some(match &t.filter {
                    Some(f) => Arc::new(f.iter().zip(hf.iter()).map(|(a, b)| a * b).collect()),
                    None => hf.clone(),
                });
            }
        }
        let mut out = one_electrical(ElectricalSignal {
            quantity: Quantity::Dimensionless,
            base: Arc::new(base),
            filter: None,
            gain: 1.0,
            noise,
            gaussian_exact: true,
            symbol_levels: Some(d.levels),
            coherent: None,
        });
        out.warnings = warnings;
        Ok(out)
    }
}

// ---------------------------------------------------------------------------------------------
// VCSEL
// ---------------------------------------------------------------------------------------------

/// VCSEL parameters (node kind `vcsel`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VcselParams {
    pub p_avg_dbm: f64,
    pub er_db: f64,
    pub vcsel: VcselConfig,
    pub beam_radius: f64,
    pub vcsel_mode_groups: u32,
    pub rin_enabled: bool,
    #[serde(with = "crate::seed::opt")]
    pub seed: Option<u64>,
    /// Emitted normalized Stokes vector; default unpolarized.
    pub stokes: [f64; 4],
}

impl Default for VcselParams {
    fn default() -> Self {
        let t = TxConfig::default();
        let l = LaunchConfig::default();
        Self {
            p_avg_dbm: t.p_avg_dbm,
            er_db: t.er_db,
            vcsel: VcselConfig::default(),
            beam_radius: l.beam_radius,
            vcsel_mode_groups: l.vcsel_mode_groups,
            rin_enabled: true,
            seed: None,
            stokes: [1.0, 0.0, 0.0, 0.0],
        }
    }
}

struct Vcsel {
    p: VcselParams,
    seed: u64,
}

impl Vcsel {
    fn new(p: &serde_json::Value, info: &NodeInfo) -> Result<Self, String> {
        let p: VcselParams = parse(p)?;
        if p.stokes[0].is_nan() || p.stokes[0] <= 0.0 {
            return Err("stokes[0] must be positive (normalized Stokes vector)".into());
        }
        let seed = p.seed.unwrap_or_else(|| default_seed(info, TX_SEED_XOR));
        Ok(Self { p, seed })
    }
}

impl Component for Vcsel {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "in",
            PortType::Electrical(Some(Quantity::Dimensionless)),
        )]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        // Output power is clipped at 0 W.
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.p;
        emit(
            ctx,
            inputs[0].as_electrical()?,
            &Emitter {
                p_avg_dbm: p.p_avg_dbm,
                er_db: p.er_db,
                response: VcselResponse::from_config(&p.vcsel),
                rin_db_hz: p.rin_enabled.then_some(p.vcsel.rin_db_hz),
                seed: self.seed,
                wavelength: p.vcsel.wavelength,
                spectral_width_rms: p.vcsel.spectral_width_rms,
                beam_radius: p.beam_radius,
                mode_groups: p.vcsel_mode_groups,
                stokes: p.stokes,
                chirp: None,
                name: "VCSEL",
            },
        )
    }
}

/// What a laser source emits (shared by `vcsel` and `eml`).
struct Emitter {
    p_avg_dbm: f64,
    er_db: f64,
    response: VcselResponse,
    /// RIN \[dB/Hz\]; `None` = off.
    rin_db_hz: Option<f64>,
    seed: u64,
    wavelength: f64,
    spectral_width_rms: f64,
    beam_radius: f64,
    mode_groups: u32,
    stokes: [f64; 4],
    chirp: Option<f64>,
    name: &'static str,
}

/// Drive → optical power with M levels (`eq:tx-levels`), the source's intensity response,
/// RIN and drive noise; one free-space contribution.
fn emit(ctx: &mut ProcessCtx, drive: &ElectricalSignal, e: &Emitter) -> Result<Output, String> {
    let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
    let sp = &ctx.spectral;
    let levels = tx::power_levels_m(
        dbm_to_w(e.p_avg_dbm),
        db_to_lin(e.er_db),
        drive.symbol_levels.unwrap_or(4),
    );
    let (p_lo, p_hi) = (levels[0], levels[levels.len() - 1]);
    let span = (p_hi - p_lo) * drive.gain;
    let mut spec: Vec<Complex64> = drive.spectrum_unscaled().iter().map(|c| c * span).collect();
    spec[0] += p_lo * n as f64;
    let resp = e.response;
    let h_v: Vec<Complex64> = (0..n).map(|k| resp.response(freq(k, n, fs))).collect();
    for (c, h) in spec.iter_mut().zip(&h_v) {
        *c *= h;
    }
    let mut power = sp.inverse_real(spec);
    for p in power.iter_mut() {
        *p = p.max(0.0);
    }
    let rin_lin = e.rin_db_hz.map_or(0.0, db_to_lin);
    let rin: Vec<f64> = if e.rin_db_hz.is_some() {
        let mut rng = Rng::new(e.seed);
        let half = 0.5 * fs;
        power
            .iter()
            .map(|&p| (rin_lin * half).sqrt() * p * rng.normal())
            .collect()
    } else {
        vec![0.0; n]
    };
    let (power_spec, rin_spec) = sp.forward_pair(&power, &rin);
    let sq: Vec<f64> = power.iter().map(|p| p * p).collect();
    let power_sq_spec = sp.forward(&sq);
    let tx = Arc::new(TxOutput {
        symbols: vec![],
        levels,
        sample_rate: fs,
        power,
        rin,
        vcsel_bandwidth: resp.bandwidth_3db(),
    });
    let s0 = e.stokes[0];
    // Drive noise (transmitter jitter) becomes optical power noise: × span × H_source.
    let mut tx_noise = Vec::new();
    let mut warnings = Vec::new();
    for t in &drive.noise {
        match &t.realization {
            Realization::Given(r) => {
                let filter: Vec<Complex64> = match &t.filter {
                    Some(f) => f.iter().zip(&h_v).map(|(a, b)| a * b).collect(),
                    None => h_v.clone(),
                };
                tx_noise.push(SourceNoise {
                    kind: t.kind,
                    strength: t.strength.clone(),
                    filter: Arc::new(filter),
                    gain: t.gain * (p_hi - p_lo),
                    realization: r.clone(),
                });
            }
            Realization::Generate { .. } => warnings.push(format!(
                "Drive noise generated before the {} is not modeled and was ignored.",
                e.name
            )),
        }
    }
    let source = Arc::new(SourceInfo {
        node: ctx.node.to_string(),
        tx: tx.clone(),
        power_spec: Arc::new(power_spec),
        rin_spec: Arc::new(rin_spec),
        power_sq_spec: Arc::new(power_sq_spec),
        rin_lin,
        wavelength: e.wavelength,
        spectral_width_rms: e.spectral_width_rms,
        spectrum_shape: SpectrumShape::Gaussian,
        beam_radius: e.beam_radius,
        vcsel_mode_groups: e.mode_groups,
        stokes: [1.0, e.stokes[1] / s0, e.stokes[2] / s0, e.stokes[3] / s0],
        ase: None,
        pump: None,
        field: None,
        tx_noise,
        chirp: e.chirp,
    });
    let mut out = one_optical(OpticalSignal {
        level: ctx.settings.level,
        resolution: ctx.settings.resolution,
        contributions: vec![Contribution {
            source,
            prop: Propagation::FreeSpace {
                offset: 0.0,
                tilt: 0.0,
                factor: 1.0,
                launch_groups: None,
                beam: None,
            },
            h_extra: None,
            jones: None,
            pmd: None,
        }],
    });
    out.report = Some(Report::Transmitter { tx });
    out.warnings = warnings;
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// EML
// ---------------------------------------------------------------------------------------------

/// EML parameters (node kind `eml`, docs/model/eml.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmlParams {
    pub p_avg_dbm: f64,
    pub er_db: f64,
    pub eml: EmlConfig,
    /// Gaussian beam waist at the fiber facet \[m\] (≈ the SMF mode field radius).
    pub beam_radius: f64,
    pub rin_enabled: bool,
    #[serde(with = "crate::seed::opt")]
    pub seed: Option<u64>,
    /// Emitted normalized Stokes vector; default linearly polarized (a laser).
    pub stokes: [f64; 4],
}

impl Default for EmlParams {
    fn default() -> Self {
        Self {
            p_avg_dbm: 1.0,
            er_db: 5.0,
            eml: EmlConfig::default(),
            beam_radius: 4.6e-6,
            rin_enabled: true,
            seed: None,
            stokes: [1.0, 1.0, 0.0, 0.0],
        }
    }
}

/// Electro-absorption modulated laser: a narrow-linewidth source whose intensity follows the
/// drive through a 2nd-order Butterworth modulator response, with transient chirp α.
struct Eml {
    p: EmlParams,
    seed: u64,
}

impl Eml {
    fn new(p: &serde_json::Value, info: &NodeInfo) -> Result<Self, String> {
        let p: EmlParams = parse(p)?;
        if p.stokes[0].is_nan() || p.stokes[0] <= 0.0 {
            return Err("stokes[0] must be positive (normalized Stokes vector)".into());
        }
        if p.eml.bandwidth.is_nan() || p.eml.bandwidth <= 0.0 {
            return Err("eml.bandwidth must be positive (Hz)".into());
        }
        if p.eml.linewidth.is_nan() || p.eml.linewidth < 0.0 || !p.eml.chirp_alpha.is_finite() {
            return Err("eml.linewidth must be ≥ 0 and eml.chirp_alpha finite".into());
        }
        let seed = p.seed.unwrap_or_else(|| default_seed(info, TX_SEED_XOR));
        Ok(Self { p, seed })
    }
}

impl Component for Eml {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "in",
            PortType::Electrical(Some(Quantity::Dimensionless)),
        )]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.p;
        let lam = p.eml.wavelength;
        // RMS width of a Lorentzian line is undefined; the FWHM/2 as an RMS-equivalent width
        // only feeds the optical spectrum and the coherence descriptor (`eq:eml-linewidth`).
        let width = lam * lam / crate::units::C0 * p.eml.linewidth / 2.0;
        emit(
            ctx,
            inputs[0].as_electrical()?,
            &Emitter {
                p_avg_dbm: p.p_avg_dbm,
                er_db: p.er_db,
                // 2nd-order Butterworth: f_r = f_3dB, ζ = 1/√2 (`eq:eml-response`).
                response: VcselResponse {
                    resonance_freq: p.eml.bandwidth,
                    damping: std::f64::consts::FRAC_1_SQRT_2,
                },
                rin_db_hz: p.rin_enabled.then_some(p.eml.rin_db_hz),
                seed: self.seed,
                wavelength: lam,
                spectral_width_rms: width,
                beam_radius: p.beam_radius,
                mode_groups: 1,
                stokes: p.stokes,
                chirp: Some(p.eml.chirp_alpha),
                name: "EML",
            },
        )
    }
}

// ---------------------------------------------------------------------------------------------
// Optical path
// ---------------------------------------------------------------------------------------------

pub(crate) fn forward_of(s: &Signal) -> Result<&OpticalSignal, String> {
    Ok(&s.as_optical()?.forward)
}

struct Connector(ConnectorConfig);

impl Component for Connector {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let c = &self.0;
        if c.loss_db < 0.0 {
            return Err("Connector loss must be ≥ 0 dB.".into());
        }
        let t = db_to_lin(-c.loss_db);
        let mut s = forward_of(&inputs[0])?.clone();
        for k in s.contributions.iter_mut() {
            match &mut k.prop {
                Propagation::FreeSpace {
                    offset,
                    tilt,
                    factor,
                    beam,
                    ..
                } => {
                    // The last connector before the fiber defines the launch (lateral offset
                    // and tilt; a fiber launch's focus and waist stay).
                    *offset = c.offset;
                    *tilt = c.tilt;
                    if let Some(b) = beam.as_mut() {
                        b.offset_y = 0.0;
                        b.tilt_y = 0.0;
                    }
                    *factor *= t;
                }
                Propagation::Guided { .. } => {
                    if c.offset != 0.0 || c.tilt != 0.0 {
                        return Err(
                            "Offset/tilt between fibers redistributes power between modes \
                                    (mode coupling), which is not modeled yet. Set offset and tilt \
                                    to 0 or move the connector before the first fiber."
                                .into(),
                        );
                    }
                    k.scale(t);
                }
            }
        }
        Ok(one_optical(s))
    }
}

struct Attenuator(AttenuatorConfig);

impl Component for Attenuator {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        if self.0.loss_db < 0.0 {
            return Err("Attenuation must be ≥ 0 dB.".into());
        }
        Ok(one_optical(
            forward_of(&inputs[0])?.scaled(db_to_lin(-self.0.loss_db)),
        ))
    }
}

/// Parameters of the optical isolator (`optical_isolator`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IsolatorParams {
    /// Forward insertion loss \[dB\] (typical fiber isolator: 0.3 … 1 dB).
    pub insertion_loss_db: f64,
    /// Isolation of backward light \[dB\] (typical single stage 30 dB, two stages 50 dB). Not used
    /// in the simulation, which has no backward light; shown on the node and used by the
    /// bench's missing-isolator check.
    pub isolation_db: f64,
}

impl Default for IsolatorParams {
    fn default() -> Self {
        Self {
            insertion_loss_db: 0.5,
            isolation_db: 30.0,
        }
    }
}

impl IsolatorParams {
    pub fn check(&self) -> Result<(), String> {
        // NaN fails too (it is not ≥ 0).
        let ok = |v: f64| v >= 0.0;
        if !ok(self.insertion_loss_db) || !ok(self.isolation_db) {
            return Err("Insertion loss and isolation must be ≥ 0 dB.".into());
        }
        Ok(())
    }
}

/// Optical isolator (`optical_isolator`): passes light from `in` to `out` with its insertion
/// loss. Backward light is not simulated (no component reflects), so the isolation only
/// documents the part and feeds the bench's check for lasers and amplifiers without protection.
struct OpticalIsolator(IsolatorParams);

impl Component for OpticalIsolator {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        Ok(one_optical(
            forward_of(&inputs[0])?.scaled(db_to_lin(-self.0.insertion_loss_db)),
        ))
    }
}

/// Same fiber geometry and solver grid: modes can be mapped by their LP label.
fn same_geometry(a: &SolverParams, b: &SolverParams) -> bool {
    a.core_radius == b.core_radius
        && a.na == b.na
        && a.grid_points_per_radius == b.grid_points_per_radius
        && a.domain_factor == b.domain_factor
}

/// Mode bins after the launch at the chosen resolution.
fn launch_bins(
    set: &ModeSet,
    powers: &[f64],
    factor: f64,
    level: Level,
    resolution: Resolution,
    stokes: &[f64; 4],
) -> Vec<ModeBin> {
    match resolution {
        Resolution::Mode => set
            .modes
            .iter()
            .zip(powers)
            .map(|(m, &p)| ModeBin {
                group: m.group,
                members: vec![Member {
                    l: m.l,
                    m: m.m,
                    frac: 1.0,
                }],
                state: BinState::new(level, p * factor, stokes),
                delay: 0.0,
                slope: 0.0,
                spread: 0.0,
                coupled: false,
            })
            .collect(),
        Resolution::ModeGroup => {
            let mut groups: BTreeMap<u32, Vec<(u32, u32, f64)>> = BTreeMap::new();
            for (m, &p) in set.modes.iter().zip(powers) {
                groups.entry(m.group).or_default().push((m.l, m.m, p));
            }
            groups
                .into_iter()
                .map(|(g, ms)| {
                    let total: f64 = ms.iter().map(|x| x.2).sum();
                    let k = ms.len() as f64;
                    let members = ms
                        .iter()
                        .map(|&(l, m, p)| Member {
                            l,
                            m,
                            frac: if total > 0.0 { p / total } else { 1.0 / k },
                        })
                        .collect();
                    ModeBin {
                        group: g,
                        members,
                        state: BinState::new(level, total * factor, stokes),
                        delay: 0.0,
                        slope: 0.0,
                        spread: 0.0,
                        coupled: false,
                    }
                })
                .collect()
        }
    }
}

/// Add one span's delay, chromatic slope and loss to every mode bin (`eq:system-modal-path`),
/// and the first-order coupling between adjacent mode groups if the fiber has
/// `mode_coupling` (`eq:fmf-coupling`).
fn propagate_span(
    mode_bins: &mut Vec<ModeBin>,
    set: &ModeSet,
    f: &FiberConfig,
    wavelength: f64,
    reference_delay: &mut f64,
) -> Result<(), String> {
    let index: HashMap<(u32, u32), usize> = set
        .modes
        .iter()
        .enumerate()
        .map(|(k, m)| ((m.l, m.m), k))
        .collect();
    let tref = set.modes[0].group_delay;
    // D·L per unit mode fraction: from the 802.3 formula if given, else from the mode solver.
    let formula = f.dispersion.map(|d| d.at(wavelength) * f.length);
    let t = attenuation_transmission(f.attenuation_at(wavelength), f.length)
        * db_to_lin(-f.extra_loss_db);
    // Per group: its modes with power fractions by orientation (light coupled into a group
    // spreads over its modes), and the group's span delay and D·L.
    let mut groups: BTreeMap<u32, Vec<Member>> = BTreeMap::new();
    for m in &set.modes {
        groups.entry(m.group).or_default().push(Member {
            l: m.l,
            m: m.m,
            frac: m.orientations() as f64,
        });
    }
    let span = |members: &[Member]| -> (f64, f64) {
        let mut d = 0.0;
        let mut s = 0.0;
        for mm in members {
            if let Some(&j) = index.get(&(mm.l, mm.m)) {
                let md = &set.modes[j];
                d += mm.frac * ((md.group_delay - tref) * f.length);
                s += mm.frac * formula.unwrap_or(md.chromatic_slope * f.length);
            }
        }
        (d, s)
    };
    for ms in groups.values_mut() {
        let tot: f64 = ms.iter().map(|m| m.frac).sum();
        ms.iter_mut().for_each(|m| m.frac /= tot);
    }
    let kappa_l = f.mode_coupling.map_or(0.0, |c| c.kappa() * f.length);
    let mut coupled_bins = Vec::new();
    for b in mode_bins.iter_mut() {
        let lost: f64 = b
            .members
            .iter()
            .filter(|mm| !index.contains_key(&(mm.l, mm.m)))
            .map(|mm| mm.frac)
            .sum();
        let (d, s) = span(&b.members);
        let keep = 1.0 - lost;
        // First-order coupling into the adjacent guided groups (direct bins only).
        let neighbours: Vec<u32> = if kappa_l > 0.0 && !b.coupled && keep > 0.0 {
            [b.group.wrapping_sub(1), b.group + 1]
                .into_iter()
                .filter(|h| *h >= 1 && groups.contains_key(h))
                .collect()
        } else {
            vec![]
        };
        let out_frac = kappa_l * neighbours.len() as f64;
        if out_frac > 0.2 {
            return Err(format!(
                "Mode-group coupling of {:.1} % in one span exceeds the first-order model \
                 (≤ 20 %): reduce crosstalk_db_per_km or the length.",
                100.0 * out_frac
            ));
        }
        for h in neighbours {
            let hm = &groups[&h];
            let (dh, sh) = span(hm);
            let mut state = b.state.clone();
            state.scale(t * keep * kappa_l);
            coupled_bins.push(ModeBin {
                group: h,
                members: hm.clone(),
                state,
                // Light coupled at z travels τ_a·z + τ_h·(L − z): a box between the two.
                delay: b.delay + 0.5 * (d + dh),
                slope: b.slope + 0.5 * (s + sh),
                spread: (d - dh).abs(),
                coupled: true,
            });
        }
        b.delay += d;
        b.slope += s;
        b.state.scale(t * keep * (1.0 - out_frac));
        if lost > 0.0 {
            b.members.retain(|mm| index.contains_key(&(mm.l, mm.m)));
            if keep > 0.0 {
                b.members.iter_mut().for_each(|mm| mm.frac /= keep);
            }
        }
    }
    mode_bins.extend(coupled_bins);
    *reference_delay += tref * f.length;
    Ok(())
}

/// Launch by mode group (a mode-group multiplexer before the first fiber): each group's power
/// fraction spread over its modes by their orientations. Returns the coupling (in `set.modes`
/// order) and the fraction aimed at groups the fiber does not guide.
fn group_launch(set: &ModeSet, groups: &[(u32, f64)]) -> (Coupling, f64) {
    let mut orient: HashMap<u32, f64> = HashMap::new();
    for m in &set.modes {
        *orient.entry(m.group).or_default() += m.orientations() as f64;
    }
    let share = |g: u32| groups.iter().filter(|x| x.0 == g).map(|x| x.1).sum::<f64>();
    let nan = Complex64::new(f64::NAN, f64::NAN);
    let modes: Vec<ModeCoupling> = set
        .modes
        .iter()
        .map(|m| ModeCoupling {
            l: m.l,
            m: m.m,
            c_cos: nan,
            c_sin: nan,
            power: share(m.group) * m.orientations() as f64 / orient[&m.group],
        })
        .collect();
    let guided: f64 = modes.iter().map(|m| m.power).sum();
    let total: f64 = groups.iter().map(|x| x.1).sum();
    (
        Coupling {
            modes,
            guided_fraction: guided,
            domain_fraction: 1.0,
        },
        (total - guided).max(0.0),
    )
}

/// Standard multimode fiber (node kind `mmf`): a preset type plus length and losses. The
/// physics (geometry, profile, material, solver) is fixed by the preset; to change it, use a
/// `custom_fiber` (the editor converts automatically).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MmfParams {
    #[serde(rename = "type")]
    pub fiber_type: MmfType,
    pub length: f64,
    pub attenuation_db_per_km: f64,
    pub extra_loss_db: f64,
    /// Power moved into each adjacent mode group per km \[dB\] (`eq:fmf-coupling`); `None` =
    /// no coupling (the calibrated presets).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crosstalk_db_per_km: Option<f64>,
}

impl Default for MmfParams {
    fn default() -> Self {
        let c = MmfType::Om4.config();
        Self {
            fiber_type: MmfType::Om4,
            length: c.length,
            attenuation_db_per_km: c.attenuation_db_per_km,
            extra_loss_db: c.extra_loss_db,
            crosstalk_db_per_km: None,
        }
    }
}

impl MmfParams {
    /// The fiber configuration of an `mmf` node's parameters.
    pub fn fiber(p: &serde_json::Value) -> Result<FiberConfig, String> {
        let m: MmfParams = serde_json::from_value(p.clone()).map_err(|e| {
            format!(
                "{e}. A multimode fiber (mmf) only takes type, length, attenuation_db_per_km, \
                 extra_loss_db and crosstalk_db_per_km; use a custom_fiber to change its physics"
            )
        })?;
        if !(0.0..=MMF_MAX_ATTENUATION_DB_PER_KM).contains(&m.attenuation_db_per_km) {
            return Err(format!(
                "{} attenuation must be 0 … {MMF_MAX_ATTENUATION_DB_PER_KM} dB/km (cabled \
                 limit); use a custom_fiber for other values",
                m.fiber_type.name()
            ));
        }
        if let Some(x) = m.crosstalk_db_per_km {
            if !(-80.0..=-5.0).contains(&x) {
                return Err("crosstalk_db_per_km must be −80 … −5 dB/km.".into());
            }
        }
        Ok(FiberConfig {
            length: m.length,
            attenuation_db_per_km: m.attenuation_db_per_km,
            extra_loss_db: m.extra_loss_db,
            mode_coupling: m
                .crosstalk_db_per_km
                .map(|x| crate::config::ModeCouplingSpec {
                    crosstalk_db_per_km: x,
                }),
            ..m.fiber_type.config()
        })
    }
}

/// Standard single-mode fiber (node kind `smf`): a preset type plus length, losses and the
/// dispersion model. Without `dispersion` the chromatic dispersion is the mode solver's for the
/// preset's step-index core; with it, the IEEE 802.3 formula D(λ) = S₀/4·(λ − λ₀⁴/λ³).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmfParams {
    #[serde(rename = "type")]
    pub fiber_type: SmfType,
    pub length: f64,
    pub attenuation_db_per_km: f64,
    pub extra_loss_db: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dispersion: Option<DispersionSpec>,
    /// Fixed random polarization rotation of the span (`eq:pol-fiber`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<crate::config::RotationSpec>,
    /// Polarization-mode dispersion (`eq:pmd-sections`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmd: Option<crate::pmd::PmdSpec>,
    /// Kerr nonlinearity (`eq:nlse`): self-phase modulation by split-step at the `Field` level.
    pub nonlinear: bool,
    /// Nonlinear coefficient γ \[1/(W·km)\]; `None`: from n₂ and the mode's effective area.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
}

impl Default for SmfParams {
    fn default() -> Self {
        let c = SmfType::G652.config();
        Self {
            fiber_type: SmfType::G652,
            length: c.length,
            attenuation_db_per_km: c.attenuation_db_per_km,
            extra_loss_db: c.extra_loss_db,
            dispersion: None,
            rotation: None,
            pmd: None,
            nonlinear: false,
            gamma: None,
        }
    }
}

impl SmfParams {
    /// The fiber configuration of an `smf` node's parameters.
    pub fn fiber(p: &serde_json::Value) -> Result<FiberConfig, String> {
        let m: SmfParams = serde_json::from_value(p.clone()).map_err(|e| {
            format!(
                "{e}. A single-mode fiber (smf) takes type, length, attenuation_db_per_km, \
                 extra_loss_db and dispersion; use a custom_fiber to change its core"
            )
        })?;
        if !(0.0..=SMF_MAX_ATTENUATION_DB_PER_KM).contains(&m.attenuation_db_per_km) {
            return Err(format!(
                "{} attenuation must be 0 … {SMF_MAX_ATTENUATION_DB_PER_KM} dB/km; put \
                 connector or splice loss into extra_loss_db",
                m.fiber_type.name()
            ));
        }
        if let Some(d) = m.dispersion {
            if !(d.zero_dispersion_wavelength > 1.0e-6 && d.zero_dispersion_wavelength < 1.7e-6)
                || !(d.dispersion_slope > 0.0 && d.dispersion_slope < 1000.0)
            {
                return Err(
                    "dispersion: zero_dispersion_wavelength must be 1000 … 1700 nm \
                            and dispersion_slope 0 … 1 ps/(nm²·km) (in s/m³: 0 … 1000)"
                        .into(),
                );
            }
        }
        Ok(FiberConfig {
            length: m.length,
            attenuation_db_per_km: m.attenuation_db_per_km,
            extra_loss_db: m.extra_loss_db,
            dispersion: m.dispersion,
            rotation: m.rotation,
            pmd: m.pmd,
            kerr: m.nonlinear.then_some(crate::config::KerrSpec {
                gamma: m.gamma,
                ..Default::default()
            }),
            ..m.fiber_type.config()
        })
    }
}

/// Fiber span: `custom_fiber` (all parameters), `mmf` and `smf` (presets).
struct Fiber(FiberConfig);

impl Component for Fiber {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        if self.0.kerr.is_some() {
            Linearity::Nonlinear
        } else {
            Linearity::Linear
        }
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let f = &self.0;
        if f.length < 0.0 {
            return Err("Fiber length must be ≥ 0 m.".into());
        }
        let mut s = forward_of(&inputs[0])?.clone();
        let (level, resolution) = (s.level, s.resolution);
        let mut report: Option<Report> = None;
        let mut warnings: Vec<String> = Vec::new();
        let mut kerr_meta: Option<(crate::config::KerrSpec, Arc<crate::modes::ModeSet>)> = None;
        if let Some(k) = &f.kerr {
            k.check()?;
        }
        // Signals for the joint nonlinear span: (contribution, D·L before, power before,
        // arrival time before).
        let mut kerr_pending: Vec<(usize, f64, f64, f64)> = Vec::new();
        for (ci, c) in s.contributions.iter_mut().enumerate() {
            // Cladding pump light (double-clad fiber): not in a core mode; only the span loss.
            if c.source.pump.is_some_and(|p| p.cladding) {
                c.scale(
                    attenuation_transmission(f.attenuation_at(c.source.wavelength), f.length)
                        * db_to_lin(-f.extra_loss_db),
                );
                continue;
            }
            let sp = SolverParams::from_fiber(f, c.source.wavelength);
            let set = ctx.shared.modes(&sp);
            let mut launch_report = None;
            let (mut mode_bins, mut reference_delay) = match &c.prop {
                Propagation::FreeSpace {
                    offset,
                    tilt,
                    factor,
                    launch_groups,
                    beam,
                } => {
                    let launch = match beam {
                        // A fiber launch system's focused beam (`eq:launch-focus`).
                        Some(b) => LaunchConfig {
                            beam_radius: b.waist,
                            vcsel_mode_groups: c.source.vcsel_mode_groups,
                            offset: *offset,
                            tilt: *tilt,
                            offset_y: b.offset_y,
                            tilt_y: b.tilt_y,
                            defocus: b.defocus,
                        },
                        None => LaunchConfig {
                            beam_radius: c.source.beam_radius,
                            vcsel_mode_groups: c.source.vcsel_mode_groups,
                            offset: *offset,
                            tilt: *tilt,
                            ..LaunchConfig::default()
                        },
                    };
                    let (cpl, emb) = match launch_groups {
                        // Mode-group multiplexer: power by group, split over the group's modes.
                        Some(lg) => {
                            let (cpl, missing) = group_launch(&set, lg);
                            if missing > 1e-9 && warnings.is_empty() {
                                warnings.push(format!(
                                    "{:.1} % of the multiplexed light is launched into mode \
                                     groups this fiber does not guide at {:.0} nm; it is lost.",
                                    100.0 * missing,
                                    c.source.wavelength * 1e9
                                ));
                            }
                            (Arc::new(cpl), None)
                        }
                        None => ctx.shared.coupling(&set, &sp, &launch),
                    };
                    let ofl = ctx.shared.ofl(&set, &sp);
                    let powers: Vec<f64> = cpl.modes.iter().map(|m| m.power).collect();
                    // Polarization elements before the fiber are folded into the launched state.
                    let (t_pol, stokes) = c.free_space_polarization();
                    let mode_bins =
                        launch_bins(&set, &powers, *factor * t_pol, level, resolution, &stokes);
                    launch_report = Some(Arc::new(LaunchReport {
                        launch: launch.clone(),
                        modes: set.clone(),
                        coupling: cpl,
                        emb_length: emb,
                        ofl_bandwidth_length: ofl,
                        by_group: launch_groups.is_some(),
                    }));
                    (mode_bins, 0.0)
                }
                Propagation::Guided {
                    solver,
                    mode_bins,
                    reference_delay,
                    ..
                } => {
                    if !same_geometry(solver, &sp) {
                        return Err("All fiber spans in a path must share core radius, NA and \
                                    solver grid (modes are mapped by their LP label)."
                            .into());
                    }
                    (mode_bins.clone(), *reference_delay)
                }
            };
            // Kerr nonlinearity: the state before the span (dispersion so far, power).
            let kerr_pre = match f.kerr {
                Some(_) if set.modes.len() == 1 && mode_bins.len() == 1 => {
                    let p0 = match &c.prop {
                        Propagation::FreeSpace { .. } => mode_bins[0].state.power(),
                        Propagation::Guided { .. } => c.bin_power(&mode_bins[0]),
                    };
                    Some((mode_bins[0].slope, p0, reference_delay + mode_bins[0].delay))
                }
                Some(_) => {
                    warnings.push(format!(
                        "The Kerr nonlinearity is modeled for single-mode fiber; this fiber \
                         guides {} modes at {:.0} nm, so it is linear here.",
                        set.modes.len(),
                        c.source.wavelength * 1e9
                    ));
                    None
                }
                None => None,
            };
            propagate_span(
                &mut mode_bins,
                &set,
                f,
                c.source.wavelength,
                &mut reference_delay,
            )?;
            if matches!(c.prop, Propagation::FreeSpace { .. }) {
                c.jones = None;
                c.pmd = None;
            }
            c.prop = Propagation::Guided {
                basis: set.clone(),
                solver: sp,
                mode_bins,
                reference_delay,
            };
            // Polarization-mode dispersion: random birefringent sections (`eq:pmd-sections`).
            if let Some(p) = &f.pmd {
                p.check()?;
                if set.modes.len() > 1 || set.modes[0].l != 0 {
                    return Err(format!(
                        "PMD is modeled for single-mode fiber; this fiber guides {} modes at \
                         {:.0} nm.",
                        set.modes.len(),
                        c.source.wavelength * 1e9
                    ));
                }
                if p.mean_dgd(f.length) > 0.0 {
                    c.apply_pmd(p.sections(f.length));
                }
            }
            // Fiber birefringence: a fixed random rotation of the polarization (`smf`).
            if let Some(j) = f.rotation_jones() {
                c.apply_jones(&j);
            }
            if let (Some(k), Some((slope0, p0, t0))) = (f.kerr, kerr_pre) {
                kerr_pending.push((ci, slope0, p0, t0));
                kerr_meta = Some((k, set.clone()));
            }
            if ci == 0 {
                report = Some(Report::FiberSpan {
                    basis: set,
                    launch: launch_report,
                    nonlinear: None,
                });
            }
        }
        if let Some((k, set)) = kerr_meta {
            let kerr_sources = kerr_spans(
                ctx,
                &mut s.contributions,
                &kerr_pending,
                f,
                &k,
                &set,
                level,
                &mut warnings,
            )?;
            let a_eff = crate::nonlinear::effective_area(&set);
            let lam = set.wavelength;
            let gamma = k
                .gamma
                .unwrap_or_else(|| crate::nonlinear::gamma(k.n2, lam, a_eff) * 1e3);
            if let Some(Report::FiberSpan { nonlinear, .. }) = &mut report {
                *nonlinear = Some(Arc::new(serde_json::json!({
                    "gamma_per_w_km": gamma,
                    "effective_area": a_eff,
                    "n2": k.n2,
                    "manakov": crate::nonlinear::MANAKOV,
                    "sources": kerr_sources,
                })));
            }
        }
        warnings.dedup();
        let mut out = one_optical(s);
        out.report = report;
        out.warnings = warnings;
        Ok(out)
    }
}

/// Kerr nonlinearity of a span for all its signals together (`eq:nlse`, `eq:ssfm-wdm`): SPM,
/// cross-phase modulation and four-wave mixing. Each signal's field before the span is its
/// source's envelope with the dispersion so far (`slope0`), the power so far (`p0`) and its
/// arrival time (`t0`, the walk-off of earlier spans). After the joint split-step each signal's
/// output is referred back to the span input, and its source's envelope is replaced by it, so
/// that the linear model's propagation (dispersion, delay, loss) gives the nonlinear output.
/// Downstream components and receivers are unchanged. Returns the report entry per signal.
#[allow(clippy::too_many_arguments)]
fn kerr_spans(
    ctx: &mut ProcessCtx,
    contributions: &mut [Contribution],
    pending: &[(usize, f64, f64, f64)],
    f: &FiberConfig,
    k: &crate::config::KerrSpec,
    set: &crate::modes::ModeSet,
    level: Level,
    warnings: &mut Vec<String>,
) -> Result<Vec<serde_json::Value>, String> {
    use crate::nonlinear::*;
    use num_complex::Complex64 as Cx;
    let mut out = Vec::new();
    if pending.is_empty() {
        return Ok(out);
    }
    let any_signal = pending.iter().any(|&(ci, ..)| {
        let c = &contributions[ci];
        c.source.ase.is_none() && c.source.pump.is_none()
    });
    if level != Level::Field {
        if any_signal {
            warnings.push(
                "The Kerr nonlinearity needs the Field level (⚙ Settings → level): the fiber is \
                 linear at this level."
                    .into(),
            );
        }
        return Ok(out);
    }
    let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
    // The signals: narrow-linewidth sources with an envelope.
    struct Sig {
        ci: usize,
        slope0: f64,
        p0: f64,
        t0: f64,
        nu: f64,
        e: Vec<Cx>,
        q: f64,
        jones: [Cx; 2],
    }
    let mut sigs: Vec<Sig> = Vec::new();
    for &(ci, slope0, p0, t0) in pending {
        let c = &contributions[ci];
        if c.source.ase.is_some() || c.source.pump.is_some() {
            continue;
        }
        let e_src: Vec<Cx> = match (&c.source.field, c.source.chirp) {
            (Some(e), _) => e.to_vec(),
            (None, Some(alpha)) => {
                let p = &c.source.tx.power;
                let floor = 1e-9 * p.iter().fold(0.0f64, |a, &b| a.max(b)).max(1e-300);
                p.iter()
                    .map(|&x| Cx::from_polar(x.max(0.0).sqrt(), 0.5 * alpha * x.max(floor).ln()))
                    .collect()
            }
            _ => {
                warnings.push(format!(
                    "“{}” is a broad incoherent source: the Kerr nonlinearity is modeled for \
                     narrow-linewidth sources (laser, EML, IQ transmitter).",
                    c.source.node
                ));
                continue;
            }
        };
        if e_src.len() != n || p0 <= 0.0 {
            continue;
        }
        if c.pmd.is_some() {
            warnings.push(
                "PMD and the Kerr nonlinearity: the nonlinearity is computed without the PMD \
                 (averaged over the polarization)."
                    .into(),
            );
        }
        let Propagation::Guided { mode_bins, .. } = &c.prop else {
            continue;
        };
        let lam = c.source.wavelength;
        let mut e = e_src;
        disperse(&mut e, fs, &ctx.spectral, lam, slope0);
        let a0 = p0.sqrt();
        e.iter_mut().for_each(|z| *z *= a0);
        // This channel's dispersion of the span as quadratic phase per metre and Hz².
        let d = if f.length > 0.0 {
            (mode_bins[0].slope - slope0) / f.length
        } else {
            0.0
        };
        // Polarization at the span input: the strongest Jones vector of the bin, through the
        // polarization elements so far (one frame for all signals).
        let jones = {
            let v = c
                .bin_vectors(&mode_bins[0])
                .into_iter()
                .max_by(|a, b| {
                    (a[0].norm_sqr() + a[1].norm_sqr())
                        .partial_cmp(&(b[0].norm_sqr() + b[1].norm_sqr()))
                        .unwrap()
                })
                .unwrap_or([Cx::new(1.0, 0.0), Cx::new(0.0, 0.0)]);
            let v = match c.pol_transfer(0.0) {
                Some(j) => crate::signal::jones_apply(&j, &v),
                None => v,
            };
            let nrm = (v[0].norm_sqr() + v[1].norm_sqr()).sqrt().max(1e-300);
            [v[0] / nrm, v[1] / nrm]
        };
        sigs.push(Sig {
            ci,
            slope0,
            p0,
            t0,
            nu: C0 / lam,
            e,
            q: std::f64::consts::PI * lam * lam * d / C0,
            jones,
        });
    }
    if sigs.is_empty() {
        return Ok(out);
    }
    // Reference: the channel in the middle of the band.
    let mut order: Vec<usize> = (0..sigs.len()).collect();
    order.sort_by(|&a, &b| sigs[a].nu.partial_cmp(&sigs[b].nu).unwrap());
    let r = order[order.len() / 2];
    let (nu_ref, t_ref) = (sigs[r].nu, sigs[r].t0);
    let lam_ref = C0 / nu_ref;
    let a_eff = effective_area(set);
    let g = k
        .gamma
        .map_or_else(|| gamma(k.n2, lam_ref, a_eff), |g| g / 1e3);
    let alpha = sigs
        .iter()
        .map(|s| f.attenuation_at(C0 / s.nu))
        .sum::<f64>()
        / sigs.len() as f64
        * std::f64::consts::LN_10
        / 10.0
        / 1000.0;
    let chans: Vec<ChannelIn> = sigs
        .iter()
        .map(|s| ChannelIn {
            field: s.e.clone(),
            offset: s.nu - nu_ref,
            delay: s.t0 - t_ref,
            q: s.q,
            jones: s.jones,
        })
        .collect();
    let sp = ctx.spectral.clone();
    let gam = MANAKOV * g;
    let results: Vec<WdmOut> = match ssfm_wdm(
        &chans,
        fs,
        &sp,
        1.0 / ctx.grid.baud,
        f.length,
        alpha,
        gam,
        0.005,
        20_000,
    ) {
        Ok(w) => vec![w],
        Err(why) => {
            warnings.push(format!(
                "No joint nonlinear simulation of the {} signals ({why}): each sees only its \
                     own self-phase modulation. Cross-phase modulation and four-wave mixing are \
                     small at such channel spacings.",
                chans.len()
            ));
            let mut v = Vec::new();
            for c in &chans {
                let one = ChannelIn {
                    offset: 0.0,
                    delay: 0.0,
                    ..c.clone()
                };
                v.push(ssfm_wdm(
                    &[one],
                    fs,
                    &sp,
                    1.0 / ctx.grid.baud,
                    f.length,
                    alpha,
                    gam,
                    0.005,
                    20_000,
                )?);
            }
            v
        }
    };
    let joint = results.len() == 1;
    for (j, s) in sigs.iter().enumerate() {
        let w = if joint { &results[0] } else { &results[j] };
        let mut e = w.fields[if joint { j } else { 0 }].clone();
        if w.stats.edge_fraction > 1e-3 {
            warnings.push(
                "The nonlinearity broadened the light to the edge of the simulated bandwidth: \
                 raise the samples per symbol."
                    .into(),
            );
        }
        let bw_in = rms_bandwidth(&s.e, fs, &sp);
        let ratio = if bw_in > 0.0 {
            rms_bandwidth(&e, fs, &sp) / bw_in
        } else {
            1.0
        };
        // Back to the source's form: undo the dispersion and power before the span.
        let c = &mut contributions[s.ci];
        let lam = c.source.wavelength;
        disperse(&mut e, fs, &sp, lam, -s.slope0);
        let a = 1.0 / s.p0.sqrt();
        e.iter_mut().for_each(|z| *z *= a);
        let power: Vec<f64> = e.iter().map(|z| z.norm_sqr()).collect();
        let sq: Vec<f64> = power.iter().map(|x| x * x).collect();
        let mut tx = (*c.source.tx).clone();
        tx.power = power.clone();
        let mut src = (*c.source).clone();
        src.tx = Arc::new(tx);
        src.power_spec = Arc::new(sp.forward(&power));
        src.power_sq_spec = Arc::new(sp.forward(&sq));
        // A coherent source's width is its modulated spectrum (drawn by the OSA): it broadens.
        // An EML's width is the laser's (the modulation is in its power waveform): kept.
        if c.source.field.is_some() {
            src.spectral_width_rms *= ratio;
        }
        src.field = Some(Arc::new(e));
        let p_mean = c.source.tx.power.iter().sum::<f64>() / n.max(1) as f64 * s.p0;
        c.source = Arc::new(src);
        out.push(serde_json::json!({
            "source": c.source.node,
            "wavelength": lam,
            "launch_power": p_mean,
            "phi_nl_mean": gam * p_mean * effective_length(alpha, f.length),
            "steps": w.stats.steps,
            "bandwidth_ratio": ratio,
        }));
    }
    if joint && sigs.len() > 1 {
        let w = &results[0];
        for o in out.iter_mut() {
            o["joint"] = serde_json::json!({
                "channels": sigs.len(), "oversampling": w.factor,
                "lost_fraction": w.lost_fraction, "phi_nl_total": w.stats.phi_nl_mean,
            });
        }
    }
    Ok(out)
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct SplitterParams {
    ratios: Vec<f64>,
    excess_loss_db: f64,
}

impl Default for SplitterParams {
    fn default() -> Self {
        Self {
            ratios: vec![0.5, 0.5],
            excess_loss_db: 0.0,
        }
    }
}

/// Power splitter (polarization-independent; S-matrix phases reserved for the `Field` level).
struct Splitter(SplitterParams);

impl Splitter {
    fn new(p: &serde_json::Value) -> Result<Self, String> {
        let p: SplitterParams = parse(p)?;
        if p.ratios.len() < 2 {
            return Err("A splitter needs at least two outputs.".into());
        }
        if p.ratios.iter().any(|r| *r < 0.0) || p.ratios.iter().sum::<f64>() > 1.0 + 1e-12 {
            return Err("Split ratios must be ≥ 0 and sum to at most 1.".into());
        }
        if p.excess_loss_db < 0.0 {
            return Err("Excess loss must be ≥ 0 dB.".into());
        }
        Ok(Self(p))
    }
}

impl Component for Splitter {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        (0..self.0.ratios.len())
            .map(|i| PortSpec::new(&format!("out{i}"), optical()))
            .collect()
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        let el = db_to_lin(-self.0.excess_loss_db);
        Ok(Output::signals(
            self.0
                .ratios
                .iter()
                .map(|r| Signal::Optical(Arc::new(OpticalWave::forward(s.scaled(r * el)))))
                .collect(),
        ))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct CombinerParams {
    inputs: usize,
    excess_loss_db: f64,
}

impl Default for CombinerParams {
    fn default() -> Self {
        Self {
            inputs: 2,
            excess_loss_db: 0.0,
        }
    }
}

/// Incoherent power combiner: contributions are kept separate and add at the detector.
struct Combiner(CombinerParams);

impl Combiner {
    fn new(p: &serde_json::Value) -> Result<Self, String> {
        let p: CombinerParams = parse(p)?;
        if p.inputs < 2 {
            return Err("A combiner needs at least two inputs.".into());
        }
        if p.excess_loss_db < 0.0 {
            return Err("Excess loss must be ≥ 0 dB.".into());
        }
        Ok(Self(p))
    }
}

impl Component for Combiner {
    fn inputs(&self) -> Vec<PortSpec> {
        (0..self.0.inputs)
            .map(|i| PortSpec::new(&format!("in{i}"), optical()))
            .collect()
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let el = db_to_lin(-self.0.excess_loss_db);
        let first = forward_of(&inputs[0])?;
        let mut out = OpticalSignal {
            level: first.level,
            resolution: first.resolution,
            contributions: vec![],
        };
        for i in inputs {
            out.contributions
                .extend(forward_of(i)?.scaled(el).contributions);
        }
        Ok(one_optical(out))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct ProbeParams {
    /// `false`: ideal, lossless tap. `true`: monitor tap with ratio and insertion loss.
    realistic: bool,
    tap_ratio: f64,
    insertion_loss_db: f64,
}

impl Default for ProbeParams {
    fn default() -> Self {
        Self {
            realistic: false,
            tap_ratio: 0.02,
            insertion_loss_db: 0.0,
        }
    }
}

/// Inline probe: `out` continues the signal, `tap` feeds analyzers (signal-spec 7).
struct Probe(ProbeParams);

impl Component for Probe {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![
            PortSpec::new("out", optical()),
            PortSpec::new("tap", optical()),
        ]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let wave = inputs[0].as_optical()?;
        if !self.0.realistic {
            // Ideal tap: the through signal is the input itself (bit-identical).
            return Ok(Output::signals(vec![
                Signal::Optical(wave.clone()),
                Signal::Optical(wave.clone()),
            ]));
        }
        let p = &self.0;
        if !(0.0..=1.0).contains(&p.tap_ratio) || p.insertion_loss_db < 0.0 {
            return Err("Tap ratio must be in [0, 1] and insertion loss ≥ 0 dB.".into());
        }
        let s = &wave.forward;
        let through = (1.0 - p.tap_ratio) * db_to_lin(-p.insertion_loss_db);
        Ok(Output::signals(vec![
            Signal::Optical(Arc::new(OpticalWave::forward(s.scaled(through)))),
            Signal::Optical(Arc::new(OpticalWave::forward(s.scaled(p.tap_ratio)))),
        ]))
    }
}

/// Average optical power (monitor input; does not affect the signal).
struct PowerMeter;

impl Component for PowerMeter {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::monitor("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        Ok(Output {
            report: Some(Report::PowerMeter {
                average_power: forward_of(&inputs[0])?.average_power(),
            }),
            ..Default::default()
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Receiver
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct PinParams {
    /// Responsivity at `responsivity_wavelength` \[A/W\].
    responsivity: f64,
    /// Wavelength at which `responsivity` is given \[m\]; default 850 nm.
    #[serde(skip_serializing_if = "Option::is_none")]
    responsivity_wavelength: Option<f64>,
    /// Wavelength dependence of the responsivity.
    responsivity_spectrum: ResponsivitySpectrum,
    detector_radius: Option<f64>,
    shot_noise: bool,
    #[serde(with = "crate::seed::opt")]
    noise_seed: Option<u64>,
}

impl Default for PinParams {
    fn default() -> Self {
        Self {
            responsivity: 0.5,
            responsivity_wavelength: None,
            responsivity_spectrum: ResponsivitySpectrum::ConstantQe,
            detector_radius: None,
            shot_noise: true,
            noise_seed: None,
        }
    }
}

/// How the photodiode responsivity depends on wavelength (`eq:rx-responsivity`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponsivitySpectrum {
    /// Constant quantum efficiency: R(λ) = R₈₅₀·λ/850 nm (R = ηqλ/hc).
    #[default]
    ConstantQe,
    /// The same responsivity at every wavelength (versions ≤ 0.15).
    Flat,
}

impl ResponsivitySpectrum {
    /// R(λ)/R(850 nm); exactly 1 at 850 nm.
    pub fn relative(self, wavelength: f64) -> f64 {
        self.relative_to(wavelength, crate::config::REFERENCE_WAVELENGTH)
    }

    /// R(λ)/R(λ_ref); exactly 1 at λ_ref.
    pub fn relative_to(self, wavelength: f64, reference: f64) -> f64 {
        match self {
            Self::Flat => 1.0,
            Self::ConstantQe => wavelength / reference,
        }
    }
}

/// PIN photodiode: square-law detection in the incoherent limit, shot noise, RIN transfer.
struct Pin {
    p: PinParams,
    seed: u64,
}

impl Pin {
    fn new(p: &serde_json::Value, info: &NodeInfo) -> Result<Self, String> {
        let p: PinParams = parse(p)?;
        let seed = p
            .noise_seed
            .unwrap_or_else(|| default_seed(info, RX_SEED_XOR));
        Ok(Self { p, seed })
    }
}

/// Minimum relative mode-bin power for the partial-coherence validity check.
const COHERENCE_CHECK_REL: f64 = 0.01;

/// Beat noise of ASE at a photodiode (`eq:edfa-beat`, docs/model/edfa.md). For an ASE
/// contribution with power w_j in bin j (N_j = 2·spatial modes, flat over B_o) the density per
/// mode and polarization is S_j = w_j/(N_j B_o). Signal–ASE: S(t) = 4 R_s R_a Σ_b P_b(t)·S_{g(b)}
/// for signals within ±B_o/2 of the ASE (a signal beats with the ASE in its own modes);
/// ASE–ASE: Σ_j N_j·2 R_a² S_j² B_o (white for f ≪ B_o). Both white current noise.
fn ase_beat_noise(
    s: &OpticalSignal,
    rd: Option<f64>,
    r: f64,
    pp: &PinParams,
    grid: &TimeGrid,
    sp: &crate::dsp::Spectral,
    seed: u64,
) -> Vec<NoiseTerm> {
    let resp = |lam: f64| {
        r * pp.responsivity_spectrum.relative_to(
            lam,
            pp.responsivity_wavelength
                .unwrap_or(crate::config::REFERENCE_WAVELENGTH),
        )
    };
    let n = grid.n();
    let mut sig = vec![Complex64::new(0.0, 0.0); n];
    let mut any_sig = false;
    let mut aa = 0.0;
    for a in s.contributions.iter() {
        let Some(info) = a.source.ase else { continue };
        let Propagation::Guided { mode_bins, .. } = &a.prop else {
            continue;
        };
        let ra = resp(a.source.wavelength);
        let bo = info.bandwidth;
        // ASE density per mode and polarization per group, and the ASE–ASE term.
        let mut dens: HashMap<u32, f64> = HashMap::new();
        for b in mode_bins {
            let w = a.bin_power(b);
            let m: u32 = b
                .members
                .iter()
                .map(|mm| if mm.l == 0 { 1 } else { 2 })
                .sum();
            let nj = 2.0 * m.max(1) as f64;
            let sj = w / (nj * bo);
            *dens.entry(b.group).or_default() += sj;
            aa += nj * 2.0 * ra * ra * sj * sj * bo;
        }
        let nu_a = crate::units::C0 / a.source.wavelength;
        for c in s.contributions.iter().filter(|c| c.source.ase.is_none()) {
            let nu = crate::units::C0 / c.source.wavelength;
            if (nu - nu_a).abs() > 0.5 * bo {
                continue;
            }
            let ch = c.channel_weighted(rd, |b| dens.get(&b.group).copied().unwrap_or(0.0));
            if ch.terms.is_empty() {
                continue;
            }
            let mut h = c.channel_transfer(&ch, grid);
            if let Some(x) = &c.h_extra {
                h.iter_mut().zip(x.iter()).for_each(|(a, b)| *a *= b);
            }
            let k = 4.0 * resp(c.source.wavelength) * ra;
            for ((o, p), hh) in sig.iter_mut().zip(c.source.power_spec.iter()).zip(&h) {
                *o += p * hh * k;
            }
            any_sig = true;
        }
    }
    let mut out = Vec::new();
    if any_sig {
        let wave = sp.inverse_real(sig.clone());
        out.push(NoiseTerm {
            kind: NoiseKind::Ase,
            strength: Strength::Varying {
                spectrum: Arc::new(sig),
                waveform: Some(Arc::new(wave)),
            },
            filter: None,
            gain: 1.0,
            realization: Realization::Generate {
                seed,
                order: SIG_ASE_ORDER,
            },
        });
    }
    if aa > 0.0 {
        out.push(NoiseTerm {
            kind: NoiseKind::Ase,
            strength: Strength::Constant(aa),
            filter: None,
            gain: 1.0,
            realization: Realization::Generate {
                seed,
                order: ASE_ASE_ORDER,
            },
        });
    }
    out
}
/// γ above which interference between mode bins is considered non-negligible.
const COHERENCE_CHECK_GAMMA: f64 = 0.1;

impl Component for Pin {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "out",
            PortType::Electrical(Some(Quantity::Current)),
        )]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        let grid = ctx.grid;
        let n = grid.n();
        let sp = &ctx.spectral;
        let r = self.p.responsivity;
        let rd = self.p.detector_radius;
        // `total`: spectrum of I(t)/R₈₅₀ (each source weighted by its relative responsivity);
        // `power`: spectrum of the detected optical power, if it differs.
        let mut total = vec![Complex64::new(0.0, 0.0); n];
        let mut power: Option<Vec<Complex64>> = None;
        let mut channels = Vec::new();
        let mut noise = Vec::new();
        let mut warnings = Vec::new();
        for c in &s.contributions {
            let ch = c.channel(rd);
            let mut h = c.channel_transfer(&ch, &grid);
            if let Some(x) = &c.h_extra {
                h = h.iter().zip(x.iter()).map(|(a, b)| a * b).collect();
            }
            let rel = self.p.responsivity_spectrum.relative_to(
                c.source.wavelength,
                self.p
                    .responsivity_wavelength
                    .unwrap_or(crate::config::REFERENCE_WAVELENGTH),
            );
            if rel != 1.0 && power.is_none() {
                power = Some(total.clone());
            }
            // Noiseless detected power: field model at the `Field` level for chirped
            // narrow-line sources (`eq:smf-field`), else the power transfer h. The noise terms
            // below always use h (linearized around the signal).
            let det: Vec<Complex64> = if c.field_detection(&ch, s.level) {
                let d = c.detected_spectrum(&ch, &grid, sp, s.level);
                match &c.h_extra {
                    Some(x) => d.iter().zip(x.iter()).map(|(a, b)| a * b).collect(),
                    None => d,
                }
            } else {
                c.source
                    .power_spec
                    .iter()
                    .zip(&h)
                    .map(|(p, hh)| p * hh)
                    .collect()
            };
            if let Some(pw) = power.as_mut() {
                for (t, d) in pw.iter_mut().zip(&det) {
                    *t += d;
                }
            }
            for (t, d) in total.iter_mut().zip(&det) {
                *t += if rel == 1.0 { *d } else { d * rel };
            }
            let rc = r * rel;
            for sn in &c.source.tx_noise {
                noise.push(NoiseTerm {
                    kind: sn.kind,
                    strength: sn.strength.clone(),
                    filter: Some(Arc::new(
                        sn.filter.iter().zip(&h).map(|(a, b)| a * b).collect(),
                    )),
                    gain: sn.gain * rc,
                    realization: Realization::Given(sn.realization.clone()),
                });
            }
            if c.source.rin_lin > 0.0 {
                let rl = c.source.rin_lin;
                noise.push(NoiseTerm {
                    kind: NoiseKind::Rin,
                    strength: Strength::Varying {
                        spectrum: Arc::new(c.source.power_sq_spec.iter().map(|x| x * rl).collect()),
                        waveform: None,
                    },
                    filter: Some(Arc::new(h)),
                    gain: rc,
                    realization: Realization::Given(c.source.rin_spec.clone()),
                });
            }
            // Validity check of the incoherent model (signal-spec 9.4).
            if rd.is_some() && warnings.is_empty() {
                let big = ch.terms.iter().map(|t| t.weight).fold(0.0, f64::max);
                let sig: Vec<_> = ch
                    .terms
                    .iter()
                    .filter(|t| t.weight >= COHERENCE_CHECK_REL * big)
                    .collect();
                let mut worst: f64 = 0.0;
                for (i, a) in sig.iter().enumerate() {
                    for b in &sig[i + 1..] {
                        worst = worst.max(c.source.gamma(a.delay - b.delay));
                    }
                }
                if worst > COHERENCE_CHECK_GAMMA {
                    warnings.push(format!(
                        "The detector does not collect all light, and significantly excited \
                         modes are partially coherent (γ up to {worst:.2}). Interference between \
                         them (modal noise) is not modeled, so the power model may be optimistic."
                    ));
                }
            }
            channels.push(ch);
        }
        let i_rel = sp.inverse_real(total.clone());
        let p_det = match power {
            Some(pw) => sp.inverse_real(pw),
            None => i_rel.clone(),
        };
        if self.p.shot_noise {
            // S = 2q·I(t) = 2q·R₈₅₀·(I/R₈₅₀).
            let k = 2.0 * Q_E * r;
            noise.push(NoiseTerm {
                kind: NoiseKind::Shot,
                strength: Strength::Varying {
                    spectrum: Arc::new(total.iter().map(|x| x * k).collect()),
                    waveform: Some(Arc::new(i_rel.iter().map(|p| k * p).collect())),
                },
                filter: None,
                gain: 1.0,
                realization: Realization::Generate {
                    seed: self.seed,
                    order: SHOT_ORDER,
                },
            });
        }
        noise.extend(ase_beat_noise(s, rd, r, &self.p, &grid, sp, self.seed));
        // Remaining pump light on the detector (no pump filter after an amplifier).
        let pump_w: f64 = s
            .contributions
            .iter()
            .filter(|c| c.source.pump.is_some())
            .map(|c| c.source.power_spec[0].re / n as f64 * c.transmission())
            .sum();
        let all_w = s.average_power();
        if pump_w > 0.01 * all_w && all_w > 0.0 {
            warnings.push(format!(
                "{:.0} % of the light on the detector is pump light ({:.2} mW): add a WDM or a filter after the amplifier.",
                100.0 * pump_w / all_w,
                pump_w * 1e3
            ));
        }
        let path = match s.contributions.first().map(|c| &c.prop) {
            Some(Propagation::Guided { mode_bins, .. }) => mode_bins
                .iter()
                .flat_map(|b| {
                    b.members.iter().map(move |mm| PathEntry {
                        l: mm.l,
                        m: mm.m,
                        group: b.group,
                        delay: b.delay,
                    })
                })
                .collect(),
            _ => vec![],
        };
        let mut out = one_electrical(ElectricalSignal {
            quantity: Quantity::Current,
            base: Arc::new(total),
            filter: None,
            gain: r,
            noise,
            gaussian_exact: true,
            symbol_levels: None,
            coherent: None,
        });
        out.report = Some(Report::Detection(Arc::new(DetectionReport {
            channels,
            p_det: Arc::new(p_det),
            path,
        })));
        out.warnings = warnings;
        Ok(out)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct TiaParams {
    transimpedance: f64,
    noise_density: f64,
    thermal_noise: bool,
    #[serde(with = "crate::seed::opt")]
    noise_seed: Option<u64>,
    /// Output limits \[low, high\] \[V\]. Makes the TIA nonlinear (`eq:tia-clip`).
    clip: Option<[f64; 2]>,
}

impl Default for TiaParams {
    fn default() -> Self {
        Self {
            transimpedance: 1000.0,
            noise_density: 15e-12,
            thermal_noise: true,
            noise_seed: None,
            clip: None,
        }
    }
}

/// Transimpedance amplifier with input-referred thermal noise and optional output clipping.
struct Tia {
    p: TiaParams,
    seed: u64,
}

impl Tia {
    fn new(p: &serde_json::Value, info: &NodeInfo) -> Result<Self, String> {
        let p: TiaParams = parse(p)?;
        if let Some([lo, hi]) = p.clip {
            if lo.is_nan() || hi.is_nan() || lo >= hi {
                return Err("TIA clip limits must satisfy low < high.".into());
            }
        }
        let seed = p
            .noise_seed
            .unwrap_or_else(|| default_seed(info, RX_SEED_XOR));
        Ok(Self { p, seed })
    }
}

impl Component for Tia {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "in",
            PortType::Electrical(Some(Quantity::Current)),
        )]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new(
            "out",
            PortType::Electrical(Some(Quantity::Voltage)),
        )]
    }
    fn linearity(&self) -> Linearity {
        if self.p.clip.is_some() {
            Linearity::Nonlinear
        } else {
            Linearity::Linear
        }
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let z = self.p.transimpedance;
        let mut e = inputs[0].as_electrical()?.scale(z);
        e.quantity = Quantity::Voltage;
        if self.p.thermal_noise {
            e.noise.push(NoiseTerm {
                kind: NoiseKind::Thermal,
                strength: Strength::Constant(self.p.noise_density * self.p.noise_density),
                filter: None,
                gain: z,
                realization: Realization::Generate {
                    seed: self.seed,
                    order: THERMAL_ORDER,
                },
            });
        }
        let Some([lo, hi]) = self.p.clip else {
            return Ok(one_electrical(e));
        };
        // Nonlinear: materialize, then clip the noiseless and the noisy waveform. Noise
        // generated before the clipper is no longer Gaussian (signal-spec 6.3, case B).
        let m = e.materialize(&ctx.spectral, ctx.grid.fs());
        let clip = |v: &[f64]| -> Vec<f64> { v.iter().map(|x| x.clamp(lo, hi)).collect() };
        let (y0, y) = (clip(&m.noiseless), clip(&m.signal));
        let clipped = m.signal.iter().filter(|x| **x < lo || **x > hi).count();
        let mut out = one_electrical(ElectricalSignal::from_waveforms(
            Quantity::Voltage,
            &y0,
            &y,
            &ctx.spectral,
        ));
        if clipped > 0 {
            out.warnings.push(format!(
                "TIA output clipped in {:.3} % of samples.",
                100.0 * clipped as f64 / m.signal.len() as f64
            ));
        }
        Ok(out)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct BtParams {
    /// −3 dB frequency relative to the symbol rate.
    f3db_rel: f64,
    enabled: bool,
}

impl Default for BtParams {
    fn default() -> Self {
        Self {
            f3db_rel: 0.5,
            enabled: true,
        }
    }
}

/// 4th-order Bessel–Thomson receive filter (`eq:rx-bessel-thomson`).
struct Bt(BtParams);

impl Component for Bt {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", PortType::Electrical(None))]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", PortType::Electrical(None))]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let e = inputs[0].as_electrical()?;
        let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
        if !self.0.enabled {
            let mut out = Output::signals(vec![inputs[0].clone()]);
            out.report = Some(Report::Filter {
                noise_bandwidth: 0.5 * fs,
            });
            return Ok(out);
        }
        let bt = BesselThomson4::new(self.0.f3db_rel * ctx.grid.baud);
        let h: Spectrum = Arc::new((0..n).map(|k| bt.response(freq(k, n, fs))).collect());
        let bn = noise_bandwidth(&Some(h.clone()), fs, n);
        let mut out = one_electrical(e.apply_filter(&h));
        out.report = Some(Report::Filter {
            noise_bandwidth: bn,
        });
        Ok(out)
    }
}

/// Receiver output (kind `receiver_output`, formerly `decision`): materializes the receiver
/// waveforms and σ(t) for analysis. It is not a slicer: thresholds and errors are computed
/// by the analysis (`pam4_analyzer`).
struct ReceiverOutput;

impl Component for ReceiverOutput {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::monitor("in", PortType::Electrical(None))]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let e = inputs[0].as_electrical()?;
        let m = e.materialize(&ctx.spectral, ctx.grid.fs());
        let mut warnings = Vec::new();
        if !m.gaussian_exact {
            warnings.push(format!(
                "Noise has passed a nonlinear block, so σ(t) does not describe it and the \
                 semi-analytic SER is not valid. Use the counted (Monte Carlo) SER; it resolves \
                 SER ≳ {:.1e} with {} symbols.",
                1.0 / ctx.grid.n_symbols as f64,
                ctx.grid.n_symbols
            ));
        }
        Ok(Output {
            report: Some(Report::Receiver(Arc::new(m))),
            warnings,
            ..Default::default()
        })
    }
}
