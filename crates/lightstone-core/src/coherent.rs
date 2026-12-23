//! Coherent transmission, single polarization: QPSK and 16-QAM (docs/model/qam-source.md,
//! coherent-transmitter.md, coherent-receiver.md; design-document Section 20; validation V28).
//! The combined transmitter and receiver also exist as parts with the same code: `laser`,
//! `iq_dac`, `iq_modulator` (laser.md, iq-dac.md, iq-modulator.md) and `coherent_frontend`,
//! `coherent_dsp` (coherent-frontend.md, coherent-dsp.md).
//!
//! `eq:coh-tx` — E(t) = A·[f(d_I(t)) + j f(d_Q(t))]·e^{jφ(t)}, d = RRC or NRZ drive (levels in
//! [−1, 1]) through a 4th-order Bessel–Thomson filter, f(d) = sin(π/2·x·d)/sin(π/2·x) the
//! nested-MZM transfer with drive swing x = V_pp/(2V_π) (f(d) = d for x → 0), φ a Wiener
//! process of variance 2πΔν·t (laser linewidth Δν), A setting the average power.
//!
//! `eq:coh-rx` — after the channel (field model per mode bin: dispersion phase, delay, Jones
//! transfer T(ω) with PMD, loss), the signal component along the LO polarization ê_LO beats
//! with the LO in a 90° hybrid and balanced photodiodes: i_I + j i_Q = R·√P_LO·(ê_LO†E_s)·
//! e^{−j(2πΔf t + φ_LO)} + noise. Shot noise of the LO: one-sided PSD q·R·P_LO per quadrature;
//! thermal noise i_n² per quadrature; ASE: complex field noise of density S per polarization.
//! The DSP undoes chromatic dispersion, frequency offset and phase, and equalizes (LS FFE).

use crate::component::*;
use crate::components::{forward_of, one_optical, optical};
use crate::dsp::{freq, BesselThomson4};
use crate::rng::Rng;
use crate::signal::*;
use crate::tx::TxOutput;
use crate::units::{db_to_lin, dbm_to_w, C0, Q_E};
use num_complex::Complex64 as C;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::sync::Arc;

/// Modulation format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    #[default]
    Qpsk,
    #[serde(rename = "16qam")]
    Qam16,
}

impl Format {
    pub fn points(self) -> usize {
        match self {
            Format::Qpsk => 4,
            Format::Qam16 => 16,
        }
    }
    pub fn bits(self) -> u32 {
        self.points().trailing_zeros()
    }
    pub fn from_levels(m: u8) -> Option<Self> {
        match m {
            4 => Some(Format::Qpsk),
            16 => Some(Format::Qam16),
            _ => None,
        }
    }
    /// Levels per axis (√M).
    pub fn per_axis(self) -> usize {
        match self {
            Format::Qpsk => 2,
            Format::Qam16 => 4,
        }
    }
    /// Gray-coded amplitude levels per axis, index = Gray position, normalized so that the
    /// constellation has unit mean energy.
    fn axis_levels(self) -> Vec<f64> {
        match self {
            Format::Qpsk => vec![-1.0 / 2f64.sqrt(), 1.0 / 2f64.sqrt()],
            Format::Qam16 => [-3.0, -1.0, 1.0, 3.0]
                .iter()
                .map(|x| x / 10f64.sqrt())
                .collect(),
        }
    }
    /// Symbol → (I index, Q index): the low bits pick I, the high bits Q; each axis Gray
    /// coded (00 → 0, 01 → 1, 11 → 2, 10 → 3 for 16-QAM).
    pub fn indices(self, s: u8) -> (usize, usize) {
        let h = self.bits() / 2;
        let mask = (1u8 << h) - 1;
        let gray_to_pos = |g: u8| -> usize {
            // Inverse Gray code.
            let mut b = g;
            let mut s = g >> 1;
            while s > 0 {
                b ^= s;
                s >>= 1;
            }
            b as usize
        };
        (gray_to_pos(s & mask), gray_to_pos((s >> h) & mask))
    }
    pub fn point(self, s: u8) -> C {
        let lv = self.axis_levels();
        let (i, q) = self.indices(s);
        C::new(lv[i], lv[q])
    }
    /// Nearest symbol to `z` (per axis decisions).
    pub fn decide(self, z: C) -> u8 {
        let lv = self.axis_levels();
        let near = |x: f64| -> usize {
            (0..lv.len())
                .min_by(|&a, &b| (lv[a] - x).abs().partial_cmp(&(lv[b] - x).abs()).unwrap())
                .unwrap()
        };
        let (i, q) = (near(z.re), near(z.im));
        let h = self.bits() / 2;
        let gray = |p: usize| (p ^ (p >> 1)) as u8;
        gray(i) | (gray(q) << h)
    }
    /// Theoretical BER at SNR = E_s/N₀ (Gray mapping, AWGN): QPSK Q(√SNR); 16-QAM
    /// ¾Q(√(SNR/5)) + ½Q(3√(SNR/5)) − ¼Q(5√(SNR/5)).
    pub fn ber_theory(self, snr: f64) -> f64 {
        let q = |x: f64| 0.5 * libm::erfc(x / 2f64.sqrt());
        match self {
            Format::Qpsk => q(snr.sqrt()),
            Format::Qam16 => {
                let a = (snr / 5.0).sqrt();
                0.75 * q(a) + 0.5 * q(3.0 * a) - 0.25 * q(5.0 * a)
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// QAM source
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QamSourceParams {
    pub format: Format,
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl Default for QamSourceParams {
    fn default() -> Self {
        Self {
            format: Format::Qpsk,
            seed: 1,
        }
    }
}

/// Random QAM symbols (`qam_source`), uniform over the constellation, one per grid symbol.
pub struct QamSource(pub QamSourceParams);

impl Component for QamSource {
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
        let m = self.0.format.points() as u64;
        let mut rng = Rng::new(self.0.seed ^ 0x5141_4D53_4545_4421);
        let s: Vec<u8> = (0..ctx.grid.n_symbols)
            .map(|_| (rng.next_u64() % m) as u8)
            .collect();
        Ok(Output::signals(vec![Signal::Data(Arc::new(DataSignal {
            symbols: Arc::new(s),
            levels: m as u8,
            qam: true,
        }))]))
    }
}

/// Pulse shape of the transmitter's drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pulse {
    /// Root-raised-cosine (Nyquist) pulses from a DAC, roll-off `rolloff`.
    #[default]
    Rrc,
    /// Rectangular symbols (a binary driver), band-limited only by `bandwidth`.
    Nrz,
}

/// Root-raised-cosine amplitude response at `f` for symbol rate `rs` and roll-off `b`
/// (H(0) = 1; RRC·RRC = raised cosine, zero ISI at the symbol centres).
pub fn rrc(f: f64, rs: f64, b: f64) -> f64 {
    let x = f.abs() / rs;
    let (lo, hi) = (0.5 * (1.0 - b), 0.5 * (1.0 + b));
    if x <= lo {
        1.0
    } else if x >= hi || b <= 0.0 {
        0.0
    } else {
        (0.5 * (1.0 + (PI / b * (x - lo)).cos())).sqrt()
    }
}

fn qam_of(d: &DataSignal) -> Result<Format, String> {
    match (d.qam, Format::from_levels(d.levels)) {
        (true, Some(f)) => Ok(f),
        _ => Err("Expected QAM symbols from a QAM source (qam_source).".into()),
    }
}

/// Wiener phase of linewidth `dnu` on the grid, made periodic (Brownian bridge).
fn phase_noise(n: usize, fs: f64, dnu: f64, seed: u64) -> Vec<f64> {
    let mut phi = vec![0.0; n];
    if dnu <= 0.0 {
        return phi;
    }
    let sd = (2.0 * PI * dnu / fs).sqrt();
    let mut rng = Rng::new(seed);
    for k in 1..n {
        phi[k] = phi[k - 1] + sd * rng.normal();
    }
    let end = phi[n - 1] + sd * rng.normal();
    for (k, p) in phi.iter_mut().enumerate() {
        *p -= end * k as f64 / n as f64;
    }
    phi
}

// ---------------------------------------------------------------------------------------------
// Laser, IQ DAC, IQ modulator and the combined coherent transmitter
// ---------------------------------------------------------------------------------------------

/// Seed offset of a laser's phase noise (`laser`, and the laser of `coherent_transmitter`).
pub const LASER_PHASE_SEED: u64 = 0x5458_5048_4153_4521;
/// Seed offset of the LO phase noise of the combined `coherent_receiver`. A `laser` with seed
/// `s ^ LO_PHASE_SEED ^ LASER_PHASE_SEED` reproduces the LO of a receiver with seed `s`.
pub const LO_PHASE_SEED: u64 = 0x4C4F_5048_4153_4521;

/// Field of a CW laser, √P·e^{jφ(t)} with φ a Wiener process of linewidth `dnu`
/// (`eq:laser-field`). `seed` is the final seed of the phase noise.
pub fn laser_field(n: usize, fs: f64, power: f64, dnu: f64, seed: u64) -> Vec<C> {
    let a = power.max(0.0).sqrt();
    phase_noise(n, fs, dnu, seed)
        .into_iter()
        .map(|p| C::from_polar(a, p))
        .collect()
}

/// Field transmission of one Mach–Zehnder modulator biased at its null, at drive voltage V
/// (`v_over_vpi` = V/V_π): sin(π/2·V/V_π) (`eq:iq-mzm`).
pub fn mzm(v_over_vpi: f64) -> f64 {
    (0.5 * PI * v_over_vpi).sin()
}

/// Static bias errors of the IQ modulator, as fractions of V_π: how far the bias points of the
/// I and Q child modulators sit from their nulls, and the error of the quadrature phase
/// (a phase shifter with the same V_π: 90° + π·`quad`). All zero = perfectly biased.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiasError {
    pub i: f64,
    pub q: f64,
    pub quad: f64,
}

impl BiasError {
    pub fn is_zero(&self) -> bool {
        self.i == 0.0 && self.q == 0.0 && self.quad == 0.0
    }
}

/// Field of the nested modulator without the common factor: `mzm(v_i + e_i) + j·e^{jδ}·mzm(v_q + e_q)`
/// with δ = π·`quad` (`eq:iq-bias`); exactly `mzm(v_i) + j·mzm(v_q)` without bias errors.
pub fn iq_field(vi_over_vpi: f64, vq_over_vpi: f64, b: &BiasError) -> C {
    let (i, q) = (mzm(vi_over_vpi + b.i), mzm(vq_over_vpi + b.q));
    if b.quad == 0.0 {
        C::new(i, q)
    } else {
        C::new(i, 0.0) + C::new(0.0, 1.0) * C::from_polar(1.0, PI * b.quad) * q
    }
}

/// Normalized drive waveforms d_I(t), d_Q(t) of QAM symbols (`eq:iq-dac`): per axis the levels
/// −1 … 1 at the symbol centres, shaped by RRC pulses (or rectangular symbols) and a
/// 4th-order Bessel–Thomson response of −3 dB bandwidth `bandwidth`.
fn iq_drive(
    d: &DataSignal,
    pulse: Pulse,
    rolloff: f64,
    bandwidth: f64,
    grid: &TimeGrid,
    sp: &crate::dsp::Spectral,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let fmt = qam_of(d)?;
    let (n, fs, sps) = (grid.n(), grid.fs(), grid.sps);
    if d.symbols.len() * sps != n {
        return Err("The QAM source does not match the simulation grid.".into());
    }
    let per = fmt.per_axis();
    let lv: Vec<f64> = (0..per)
        .map(|k| -1.0 + 2.0 * k as f64 / (per - 1) as f64)
        .collect();
    let (iq_i, iq_q): (Vec<u8>, Vec<u8>) = d
        .symbols
        .iter()
        .map(|&s| {
            let (i, q) = fmt.indices(s);
            (i as u8, q as u8)
        })
        .unzip();
    let bt = BesselThomson4::new(bandwidth);
    let rs = grid.baud;
    let drive = |idx: &[u8]| -> Vec<f64> {
        let mut s = match pulse {
            Pulse::Nrz => crate::tx::nrz_spectrum(idx, &lv, sps),
            Pulse::Rrc => {
                // Impulses at the symbol centres k·T, shaped by the RRC (unit DC gain per
                // symbol: the pulse peak sampled at k·T ≈ the level).
                let mut u = vec![0.0; n];
                for (k, &i) in idx.iter().enumerate() {
                    u[k * sps] = lv[i as usize] * sps as f64;
                }
                let mut s = sp.forward(&u);
                for (k, x) in s.iter_mut().enumerate() {
                    *x *= rrc(freq(k, n, fs), rs, rolloff);
                }
                s
            }
        };
        for (k, x) in s.iter_mut().enumerate() {
            *x *= bt.response(freq(k, n, fs));
        }
        sp.inverse_real(s)
    };
    Ok((drive(&iq_i), drive(&iq_q)))
}

/// A new optical signal with one coherent source of field `e` (centre wavelength `lam`, RMS
/// line width `width` for the OSA and the power model), and the transmitter report.
#[allow(clippy::too_many_arguments)]
fn field_output(
    ctx: &ProcessCtx,
    e: Vec<C>,
    lam: f64,
    width: f64,
    stokes: [f64; 4],
    symbols: Vec<u8>,
    bandwidth: f64,
    prop: Propagation,
) -> Output {
    let n = e.len();
    let sp = &ctx.spectral;
    let power: Vec<f64> = e.iter().map(|z| z.norm_sqr()).collect();
    let pw = power.iter().sum::<f64>() / n.max(1) as f64;
    let sq: Vec<f64> = power.iter().map(|x| x * x).collect();
    let s0 = stokes[0].max(1e-300);
    let tx = Arc::new(TxOutput {
        symbols,
        levels: vec![pw],
        sample_rate: ctx.grid.fs(),
        power: power.clone(),
        rin: vec![0.0; n],
        vcsel_bandwidth: bandwidth,
    });
    let source = Arc::new(SourceInfo {
        node: ctx.node.to_string(),
        tx: tx.clone(),
        power_spec: Arc::new(sp.forward(&power)),
        rin_spec: Arc::new(vec![C::new(0.0, 0.0); n]),
        power_sq_spec: Arc::new(sp.forward(&sq)),
        rin_lin: 0.0,
        wavelength: lam,
        spectral_width_rms: width,
        spectrum_shape: SpectrumShape::Gaussian,
        beam_radius: 5.2e-6,
        vcsel_mode_groups: 1,
        stokes: [1.0, stokes[1] / s0, stokes[2] / s0, stokes[3] / s0],
        tx_noise: vec![],
        chirp: None,
        ase: None,
        pump: None,
        field: Some(Arc::new(e)),
    });
    let mut out = one_optical(OpticalSignal {
        level: ctx.settings.level,
        resolution: ctx.settings.resolution,
        contributions: vec![Contribution {
            source,
            prop,
            h_extra: None,
            jones: None,
            pmd: None,
        }],
    });
    out.report = Some(Report::Transmitter { tx });
    out
}

fn launch() -> Propagation {
    Propagation::FreeSpace {
        offset: 0.0,
        tilt: 0.0,
        factor: 1.0,
        launch_groups: None,
        beam: None,
    }
}

/// RMS width of a modulated coherent signal's spectrum ≈ 0.4·baud (for the OSA).
fn modulated_width(lam: f64, baud: f64) -> f64 {
    lam * lam / C0 * 0.4 * baud
}

fn check_stokes(s: &[f64; 4]) -> Result<(), String> {
    if s[0].is_nan() || s[0] <= 0.0 {
        return Err("stokes[0] must be positive (normalized Stokes vector).".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaserParams {
    pub power_dbm: f64,
    pub wavelength: f64,
    /// Optical frequency minus c/λ \[Hz\] (e.g. the frequency offset of an LO).
    pub frequency_offset: f64,
    /// Linewidth Δν (FWHM) \[Hz\].
    pub linewidth: f64,
    /// Emitted Stokes vector (default linear H).
    pub stokes: [f64; 4],
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl Default for LaserParams {
    fn default() -> Self {
        Self {
            power_dbm: 13.0,
            wavelength: 1550e-9,
            frequency_offset: 0.0,
            linewidth: 100e3,
            stokes: [1.0, 1.0, 0.0, 0.0],
            seed: 7,
        }
    }
}

impl LaserParams {
    pub fn check(&self) -> Result<(), String> {
        if !(self.wavelength > 1.0e-6 && self.wavelength < 1.7e-6) {
            return Err("Wavelength 1000 … 1700 nm.".into());
        }
        if self.linewidth.is_nan() || self.linewidth < 0.0 || !self.power_dbm.is_finite() {
            return Err("Linewidth ≥ 0 and a finite power.".into());
        }
        if self.frequency_offset.is_nan() || self.frequency_offset.abs() >= 1e12 {
            return Err("Frequency offset within ±1 THz (else change the wavelength).".into());
        }
        check_stokes(&self.stokes)
    }
}

/// Narrow-linewidth CW laser (`laser`, `eq:laser-field`): the light source of an IQ modulator,
/// or the local oscillator of a coherent front end.
pub struct Laser(pub LaserParams);

impl Component for Laser {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, _: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
        let e = laser_field(
            n,
            fs,
            dbm_to_w(p.power_dbm),
            p.linewidth,
            p.seed ^ LASER_PHASE_SEED,
        );
        // The frequency offset moves the carrier: c/λ' = c/λ + f_off.
        let lam = C0 / (C0 / p.wavelength + p.frequency_offset);
        // A Lorentzian line has no RMS width; FWHM/2 as for the EML (`eq:eml-linewidth`).
        let width = (lam * lam / C0 * 0.5 * p.linewidth).max(1e-16);
        Ok(field_output(
            ctx,
            e,
            lam,
            width,
            p.stokes,
            vec![],
            0.0,
            launch(),
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IqDacParams {
    /// Peak-to-peak drive voltage of the nominal outer levels \[V\].
    pub v_pp: f64,
    /// −3 dB bandwidth of DAC and driver (4th-order Bessel–Thomson) \[Hz\].
    pub bandwidth: f64,
    pub pulse: Pulse,
    pub rolloff: f64,
}

impl Default for IqDacParams {
    fn default() -> Self {
        Self {
            v_pp: 1.8,
            bandwidth: 25e9,
            pulse: Pulse::Rrc,
            rolloff: 0.1,
        }
    }
}

impl IqDacParams {
    pub fn check(&self) -> Result<(), String> {
        if self.v_pp.is_nan() || self.v_pp < 0.0 || self.bandwidth.is_nan() || self.bandwidth <= 0.0
        {
            return Err("Drive voltage ≥ 0 V and bandwidth > 0.".into());
        }
        if !(0.0..=1.0).contains(&self.rolloff) {
            return Err("Roll-off 0 … 1.".into());
        }
        Ok(())
    }
}

/// DAC and driver of a coherent transmitter (`iq_dac`, `eq:iq-dac`): QAM symbols to the drive
/// voltages of the I and Q modulators.
pub struct IqDac(pub IqDacParams);

impl Component for IqDac {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", PortType::Data)]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        let v = PortType::Electrical(Some(Quantity::Voltage));
        vec![PortSpec::new("i", v), PortSpec::new("q", v)]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let d = inputs[0].as_data()?;
        let (di, dq) = iq_drive(d, p.pulse, p.rolloff, p.bandwidth, &ctx.grid, &ctx.spectral)?;
        let sp = &ctx.spectral;
        let out = |x: Vec<f64>| {
            let v: Vec<f64> = x.iter().map(|d| d * 0.5 * p.v_pp).collect();
            Signal::Electrical(Arc::new(ElectricalSignal::from_waveforms(
                Quantity::Voltage,
                &v,
                &v,
                sp,
            )))
        };
        Ok(Output::signals(vec![out(di), out(dq)]))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IqModulatorParams {
    /// Half-wave voltage of each child MZM \[V\].
    pub v_pi: f64,
    pub insertion_loss_db: f64,
    /// Static bias errors in units of V_π (0 = at the nulls and exactly in quadrature): the I
    /// and Q bias points and the quadrature phase.
    pub bias_error_i: f64,
    pub bias_error_q: f64,
    pub bias_error_quad: f64,
    /// Add the ports `bias_i`, `bias_q`, `bias_quad` (voltages \[V\], e.g. from a
    /// `bias_controller`): their DC values are bias errors on top of the static ones.
    pub bias_ports: bool,
}

impl Default for IqModulatorParams {
    fn default() -> Self {
        Self {
            v_pi: 3.0,
            insertion_loss_db: 5.0,
            bias_error_i: 0.0,
            bias_error_q: 0.0,
            bias_error_quad: 0.0,
            bias_ports: false,
        }
    }
}

impl IqModulatorParams {
    pub fn check(&self) -> Result<(), String> {
        if self.v_pi.is_nan() || self.v_pi <= 0.0 || self.insertion_loss_db.is_nan() {
            return Err("V_π > 0 and an insertion loss in dB.".into());
        }
        if self.insertion_loss_db < 0.0 {
            return Err("Insertion loss ≥ 0 dB.".into());
        }
        check_bias(self.bias_error_i, self.bias_error_q, self.bias_error_quad)
    }
}

/// Bias errors are fractions of V_π; beyond ±2 V_π the transfer function wraps around.
fn check_bias(i: f64, q: f64, quad: f64) -> Result<(), String> {
    if [i, q, quad].iter().any(|x| !x.is_finite() || x.abs() > 2.0) {
        return Err("Bias errors in units of V_π, between −2 and 2.".into());
    }
    Ok(())
}

/// Nested Mach–Zehnder IQ modulator (`iq_modulator`, `eq:iq-mzm`): the laser light at `in`,
/// the drive voltages at `i` and `q`.
pub struct IqModulator(pub IqModulatorParams);

impl Component for IqModulator {
    fn inputs(&self) -> Vec<PortSpec> {
        let v = PortType::Electrical(Some(Quantity::Voltage));
        let mut ports = vec![
            PortSpec::new("in", optical()),
            PortSpec::new("i", v),
            PortSpec::new("q", v),
        ];
        if self.0.bias_ports {
            ports.extend([
                PortSpec::new("bias_i", v),
                PortSpec::new("bias_q", v),
                PortSpec::new("bias_quad", v),
            ]);
        }
        ports
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let s = forward_of(&inputs[0])?;
        let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
        let [c] = s.contributions.as_slice() else {
            return Err("The IQ modulator needs the light of one laser (`laser`) at `in`.".into());
        };
        let Some(e_in) = &c.source.field else {
            return Err(
                "The IQ modulator needs a narrow-linewidth laser (`laser`) at `in`.".into(),
            );
        };
        let Propagation::FreeSpace { factor, .. } = &c.prop else {
            return Err(
                "Connect the laser to the modulator directly (attenuators and polarization \
                 elements may sit between them), not through a fiber."
                    .into(),
            );
        };
        // Pending attenuation and polarization elements between laser and modulator.
        let (t, stokes) = c.free_space_polarization();
        let a = (factor * t * db_to_lin(-p.insertion_loss_db)).sqrt();
        let sp = &ctx.spectral;
        let vi = inputs[1].as_electrical()?.materialize(sp, fs).signal;
        let vq = inputs[2].as_electrical()?.materialize(sp, fs).signal;
        // Static bias errors, plus the DC values wired to the bias ports (volts → × V_π).
        let mut bias = BiasError {
            i: p.bias_error_i,
            q: p.bias_error_q,
            quad: p.bias_error_quad,
        };
        if p.bias_ports {
            let dc = |k: usize| -> Result<f64, String> {
                let v = inputs[k].as_electrical()?.materialize(sp, fs).signal;
                Ok(v.iter().sum::<f64>() / v.len().max(1) as f64 / p.v_pi)
            };
            bias.i += dc(3)?;
            bias.q += dc(4)?;
            bias.quad += dc(5)?;
        }
        check_bias(bias.i, bias.q, bias.quad)?;
        // Parent MZM: each child gets half the power and the outputs add with 90° (½ in field).
        let e: Vec<C> = (0..n)
            .map(|k| e_in[k] * (0.5 * a) * iq_field(vi[k] / p.v_pi, vq[k] / p.v_pi, &bias))
            .collect();
        let lam = c.source.wavelength;
        Ok(field_output(
            ctx,
            e,
            lam,
            modulated_width(lam, ctx.grid.baud),
            stokes,
            vec![],
            0.0,
            launch(),
        ))
    }
}

/// Bias controller of an IQ modulator (`bias_controller`): the three bias errors it leaves, as
/// DC voltages for the `bias_i`, `bias_q`, `bias_quad` ports of an `iq_modulator`
/// (`bias_ports: true`). The bias points of a lithium-niobate or InP modulator drift with
/// temperature and charge; a controller dithers the bias voltages and holds them at the
/// nulls, and an unlocked (open-loop) bias is left wherever the drift took it. At the
/// time scale of the symbols the drift is static, so the model gives the net deviation of
/// the applied bias from the optimum: the residual of the lock when `locked`, else the drift.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BiasControllerParams {
    /// Hold the bias points at their nulls (closed loop). Off: open loop, the drift stays.
    pub locked: bool,
    /// Residual error of the lock on each bias point \[V\] (typical a few mV to 1 % of V_π).
    pub lock_residual_v: f64,
    /// Open-loop drift of the I, Q and quadrature bias points since they were set \[V\]
    /// (illustrative: 8–15 % of V_π, as after hours without re-biasing).
    pub drift_i_v: f64,
    pub drift_q_v: f64,
    pub drift_quad_v: f64,
}

impl Default for BiasControllerParams {
    fn default() -> Self {
        Self {
            locked: true,
            lock_residual_v: 0.01,
            drift_i_v: 0.3,
            drift_q_v: -0.24,
            drift_quad_v: 0.45,
        }
    }
}

impl BiasControllerParams {
    pub fn check(&self) -> Result<(), String> {
        let v = [
            self.lock_residual_v,
            self.drift_i_v,
            self.drift_q_v,
            self.drift_quad_v,
        ];
        if v.iter().any(|x| !x.is_finite()) || self.lock_residual_v < 0.0 {
            return Err("Residual ≥ 0 V and finite drifts.".into());
        }
        Ok(())
    }

    /// The bias errors [V] it leaves at the I, Q and quadrature points.
    pub fn errors(&self) -> [f64; 3] {
        if self.locked {
            // The residual of the dither lock: fixed small errors of alternating sign.
            [
                self.lock_residual_v,
                -self.lock_residual_v,
                self.lock_residual_v,
            ]
        } else {
            [self.drift_i_v, self.drift_q_v, self.drift_quad_v]
        }
    }
}

pub struct BiasController(pub BiasControllerParams);

impl Component for BiasController {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        let v = PortType::Electrical(Some(Quantity::Voltage));
        vec![
            PortSpec::new("bias_i", v),
            PortSpec::new("bias_q", v),
            PortSpec::new("bias_quad", v),
        ]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, ctx: &mut ProcessCtx, _: &[Signal]) -> Result<Output, String> {
        let e = self.0.errors();
        let n = ctx.grid.n();
        let sp = &ctx.spectral;
        let out = |v: f64| {
            let w = vec![v; n];
            Signal::Electrical(Arc::new(ElectricalSignal::from_waveforms(
                Quantity::Voltage,
                &w,
                &w,
                sp,
            )))
        };
        let mut o = Output::signals(vec![out(e[0]), out(e[1]), out(e[2])]);
        o.report = Some(Report::Data {
            kind: "bias_controller".into(),
            value: Arc::new(serde_json::json!({
                "locked": self.0.locked,
                "bias_error_v": e,
            })),
        });
        Ok(o)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoherentTxParams {
    pub p_avg_dbm: f64,
    pub wavelength: f64,
    /// Laser linewidth Δν (FWHM) \[Hz\].
    pub linewidth: f64,
    /// −3 dB bandwidth of driver and modulator (4th-order Bessel–Thomson) \[Hz\].
    pub bandwidth: f64,
    /// Drive swing x = V_pp/(2V_π) of each MZM (0 = linear; 1: the outer levels reach full
    /// transmission).
    pub drive_swing: f64,
    /// Pulse shape of the drive.
    pub pulse: Pulse,
    /// Roll-off of the root-raised-cosine pulses.
    pub rolloff: f64,
    /// Static bias errors in units of V_π (as `iq_modulator`; ignored for drive swing 0).
    pub bias_error_i: f64,
    pub bias_error_q: f64,
    pub bias_error_quad: f64,
    /// Emitted Stokes vector (default linear H).
    pub stokes: [f64; 4],
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl Default for CoherentTxParams {
    fn default() -> Self {
        Self {
            p_avg_dbm: 0.0,
            wavelength: 1550e-9,
            linewidth: 100e3,
            bandwidth: 25e9,
            drive_swing: 0.3,
            pulse: Pulse::Rrc,
            rolloff: 0.1,
            bias_error_i: 0.0,
            bias_error_q: 0.0,
            bias_error_quad: 0.0,
            stokes: [1.0, 1.0, 0.0, 0.0],
            seed: 7,
        }
    }
}

impl CoherentTxParams {
    pub fn check(&self) -> Result<(), String> {
        check_bias(self.bias_error_i, self.bias_error_q, self.bias_error_quad)?;
        if self.bandwidth.is_nan()
            || self.bandwidth <= 0.0
            || self.linewidth < 0.0
            || !(0.0..=1.9).contains(&self.drive_swing)
        {
            return Err("Bandwidth > 0, linewidth ≥ 0, drive swing 0 … 1.9 (V_pp/2V_π).".into());
        }
        if !(self.wavelength > 1.0e-6 && self.wavelength < 1.7e-6) {
            return Err("Wavelength 1000 … 1700 nm.".into());
        }
        if !(0.0..=1.0).contains(&self.rolloff) {
            return Err("Roll-off 0 … 1.".into());
        }
        check_stokes(&self.stokes)
    }
}

/// Coherent transmitter (`coherent_transmitter`, `eq:coh-tx`): laser, IQ DAC and IQ modulator
/// in one node, set to an average output power.
pub struct CoherentTx(pub CoherentTxParams);

impl Component for CoherentTx {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", PortType::Data)]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let d = inputs[0].as_data()?;
        let (n, fs) = (ctx.grid.n(), ctx.grid.fs());
        let (di, dq) = iq_drive(d, p.pulse, p.rolloff, p.bandwidth, &ctx.grid, &ctx.spectral)?;
        let x = p.drive_swing;
        // MZM transfer at drive d (V = d·V_pp/2), normalized to 1 at d = 1.
        let bias = BiasError {
            i: p.bias_error_i,
            q: p.bias_error_q,
            quad: p.bias_error_quad,
        };
        let f = |v: f64, eps: f64| {
            if x < 1e-9 {
                v
            } else {
                (0.5 * PI * (x * v + eps)).sin() / (0.5 * PI * x).sin()
            }
        };
        let laser = laser_field(n, fs, 1.0, p.linewidth, p.seed ^ LASER_PHASE_SEED);
        let mut e: Vec<C> = (0..n)
            .map(|k| {
                let (i, q) = (f(di[k], bias.i), f(dq[k], bias.q));
                let z = if bias.quad == 0.0 || x < 1e-9 {
                    C::new(i, q)
                } else {
                    C::new(i, 0.0) + C::new(0.0, 1.0) * C::from_polar(1.0, PI * bias.quad) * q
                };
                z * laser[k]
            })
            .collect();
        let pw = dbm_to_w(p.p_avg_dbm);
        let mean = e.iter().map(|z| z.norm_sqr()).sum::<f64>() / n as f64;
        let a = (pw / mean.max(1e-300)).sqrt();
        e.iter_mut().for_each(|z| *z *= a);
        let lam = p.wavelength;
        Ok(field_output(
            ctx,
            e,
            lam,
            modulated_width(lam, ctx.grid.baud),
            p.stokes,
            d.symbols.to_vec(),
            p.bandwidth,
            launch(),
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// Coherent front end, coherent DSP and the combined coherent receiver
// ---------------------------------------------------------------------------------------------

/// Carrier phase recovery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cpr {
    /// Viterbi–Viterbi (4th power) for QPSK, blind phase search for 16-QAM.
    #[default]
    Auto,
    ViterbiViterbi,
    BlindPhaseSearch,
    /// No phase tracking (a constant phase only).
    Off,
}

/// Optical front end: 90° hybrid, balanced photodiodes and TIAs (`coherent_frontend`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoherentFrontendParams {
    pub responsivity: f64,
    /// Input-referred thermal noise per quadrature \[A/√Hz\].
    pub noise_density: f64,
    pub shot_noise: bool,
    pub thermal_noise: bool,
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl Default for CoherentFrontendParams {
    fn default() -> Self {
        Self {
            responsivity: 0.9,
            noise_density: 15e-12,
            shot_noise: true,
            thermal_noise: true,
            seed: 11,
        }
    }
}

impl CoherentFrontendParams {
    pub fn check(&self) -> Result<(), String> {
        if self.responsivity.is_nan()
            || self.responsivity <= 0.0
            || self.noise_density.is_nan()
            || self.noise_density < 0.0
        {
            return Err("Responsivity > 0, noise density ≥ 0.".into());
        }
        Ok(())
    }
}

/// Digital signal processing of a coherent receiver (`coherent_dsp`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoherentDspParams {
    /// Receive filter: matched root-raised-cosine (roll-off `rolloff`), or a 4th-order
    /// Bessel–Thomson with −3 dB at `f3db_rel` × baud.
    pub matched_filter: bool,
    pub rolloff: f64,
    pub f3db_rel: f64,
    /// Chromatic-dispersion compensation: `None` = ideal (the accumulated D·L of the received
    /// light, from the front end), else the value in ps/nm (0 = off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cd_compensation_ps_nm: Option<f64>,
    /// Estimate and remove the frequency offset (4th power).
    pub frequency_recovery: bool,
    pub cpr: Cpr,
    /// Averaging window of the phase estimate \[symbols\].
    pub cpr_window: usize,
    /// Test phases of the blind phase search.
    pub bps_phases: usize,
    /// Taps of the complex LS feed-forward equalizer (1 = gain only).
    pub ffe_taps: usize,
}

impl Default for CoherentDspParams {
    fn default() -> Self {
        Self {
            matched_filter: true,
            rolloff: 0.1,
            f3db_rel: 0.7,
            cd_compensation_ps_nm: None,
            frequency_recovery: true,
            cpr: Cpr::Auto,
            cpr_window: 32,
            bps_phases: 32,
            ffe_taps: 7,
        }
    }
}

impl CoherentDspParams {
    pub fn check(&self) -> Result<(), String> {
        if self.f3db_rel.is_nan() || self.f3db_rel <= 0.0 || !(0.0..=1.0).contains(&self.rolloff) {
            return Err("Filter bandwidth > 0 and roll-off 0 … 1.".into());
        }
        if self.cpr_window == 0 || self.bps_phases < 4 || self.ffe_taps == 0 || self.ffe_taps > 63 {
            return Err("CPR window ≥ 1, ≥ 4 test phases, 1 … 63 equalizer taps.".into());
        }
        Ok(())
    }
}

/// Combined coherent receiver: LO, front end and DSP in one node (`coherent_receiver`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoherentRxParams {
    pub lo_power_dbm: f64,
    pub lo_wavelength: f64,
    /// LO frequency minus the nominal LO frequency c/λ_LO \[Hz\].
    pub lo_frequency_offset: f64,
    pub lo_linewidth: f64,
    /// LO polarization (Stokes); the receiver detects the signal component along it.
    pub lo_stokes: [f64; 4],
    #[serde(flatten)]
    pub frontend: CoherentFrontendParams,
    #[serde(flatten)]
    pub dsp: CoherentDspParams,
}

impl Default for CoherentRxParams {
    fn default() -> Self {
        Self {
            lo_power_dbm: 13.0,
            lo_wavelength: 1550e-9,
            lo_frequency_offset: 0.0,
            lo_linewidth: 100e3,
            lo_stokes: [1.0, 1.0, 0.0, 0.0],
            frontend: CoherentFrontendParams::default(),
            dsp: CoherentDspParams::default(),
        }
    }
}

impl CoherentRxParams {
    pub fn check(&self) -> Result<(), String> {
        self.frontend.check()?;
        self.dsp.check()?;
        if self.lo_linewidth.is_nan() || self.lo_linewidth < 0.0 {
            return Err("LO linewidth ≥ 0.".into());
        }
        check_stokes(&self.lo_stokes)
    }
}

/// Unit Jones vector of a (normalized) Stokes vector: its strongest polarized part.
fn jones_of(s: &[f64; 4]) -> [C; 2] {
    let s0 = s[0].max(1e-300);
    let j = jones_decomposition(1.0, &[1.0, s[1] / s0, s[2] / s0, s[3] / s0])
        .into_iter()
        .max_by(|a, b| {
            (a[0].norm_sqr() + a[1].norm_sqr())
                .partial_cmp(&(b[0].norm_sqr() + b[1].norm_sqr()))
                .unwrap()
        })
        .unwrap();
    let nrm = (j[0].norm_sqr() + j[1].norm_sqr()).sqrt().max(1e-300);
    [j[0] / nrm, j[1] / nrm]
}

/// Received complex baseband along the LO polarization \[√W\], before the LO: the coherent
/// signals (`s`) and the ASE (`ase`) separately; the accumulated D·L of the strongest signal, the
/// signal power along the LO polarization and in total, and the ASE density per polarization.
struct Received {
    s: Vec<C>,
    ase: Vec<C>,
    dl: f64,
    p_sig: f64,
    p_total: f64,
    ase_psd: f64,
}

/// The channel acting on the received fields (`eq:coh-rx`), projected on the LO polarization
/// `lo` (unit Jones vector) and mixed to baseband at the LO frequency `nu_lo`.
fn receive_field(
    c_all: &OpticalSignal,
    lo: [C; 2],
    nu_lo: f64,
    grid: &TimeGrid,
    sp: &crate::dsp::Spectral,
    seed: u64,
) -> Result<Received, String> {
    let (n, fs) = (grid.n(), grid.fs());
    let mut total = vec![C::new(0.0, 0.0); n];
    let mut ase = vec![C::new(0.0, 0.0); n];
    let (mut dl, mut best) = (0.0, -1.0);
    let (mut p_sig, mut p_total) = (0.0, 0.0);
    let mut ase_psd = 0.0;
    let mut n_ase = 0u64;
    for c in &c_all.contributions {
        if let Some(info) = c.source.ase {
            // ASE: complex white field noise along the LO polarization (density S per
            // polarization) within the amplifier's filter bandwidth; one realization per
            // amplifier.
            if let Propagation::Guided { mode_bins, .. } = &c.prop {
                if ((C0 / c.source.wavelength) - nu_lo).abs() > 0.5 * fs {
                    continue;
                }
                let mut psd = 0.0;
                for b in mode_bins {
                    let m: u32 = b
                        .members
                        .iter()
                        .map(|mm| if mm.l == 0 { 1 } else { 2 })
                        .sum();
                    psd += c.bin_power(b) / (2.0 * m.max(1) as f64 * info.bandwidth);
                }
                ase_psd += psd;
                let bo = info.bandwidth;
                let mut rng = Rng::new(
                    seed ^ 0x4153_455F_4E4F_4953 ^ n_ase.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                );
                n_ase += 1;
                let sd = (0.5 * psd * fs).sqrt();
                let mut w: Vec<C> = (0..n)
                    .map(|_| C::new(sd * rng.normal(), sd * rng.normal()))
                    .collect();
                sp.forward_complex(&mut w);
                for (k, x) in w.iter_mut().enumerate() {
                    if freq(k, n, fs).abs() > 0.5 * bo {
                        *x = C::new(0.0, 0.0);
                    }
                }
                sp.inverse_complex(&mut w);
                for (t, x) in ase.iter_mut().zip(&w) {
                    *t += x;
                }
            }
            continue;
        }
        let Some(field) = &c.source.field else {
            continue;
        };
        let df = C0 / c.source.wavelength - nu_lo;
        if df.abs() > 0.5 * fs {
            continue;
        }
        let Propagation::Guided {
            mode_bins,
            reference_delay,
            ..
        } = &c.prop
        else {
            return Err("The coherent receiver needs light from a fiber at its input.".into());
        };
        let ch = c.channel(None);
        let mean = ch.mean_delay - reference_delay;
        let mut e0: Vec<C> = field.to_vec();
        sp.forward_complex(&mut e0);
        let lam = c.source.wavelength;
        let tr: Vec<Option<Jones>> = (0..n)
            .map(|k| c.pol_transfer(2.0 * PI * freq(k, n, fs)))
            .collect();
        let tr0 = c.pol_transfer(0.0);
        for b in mode_bins {
            let pw = c.bin_power(b);
            if pw > best {
                best = pw;
                dl = b.slope;
            }
            let p_mean = c.source.tx.power.iter().sum::<f64>() / n as f64;
            p_total += pw * p_mean;
            for v in c.bin_vectors(b) {
                // Power along the LO polarization (at the carrier frequency).
                let o = match &tr0 {
                    Some(j) => jones_apply(j, &v),
                    None => v,
                };
                p_sig += (lo[0].conj() * o[0] + lo[1].conj() * o[1]).norm_sqr() * p_mean;
                let mut x: Vec<C> = (0..n)
                    .map(|k| {
                        let f = freq(k, n, fs);
                        let ph =
                            PI * lam * lam * f * f * b.slope / C0 - 2.0 * PI * f * (b.delay - mean);
                        let o = match &tr[k] {
                            Some(j) => jones_apply(j, &v),
                            None => v,
                        };
                        let proj = lo[0].conj() * o[0] + lo[1].conj() * o[1];
                        e0[k] * proj * C::from_polar(1.0, ph)
                    })
                    .collect();
                sp.inverse_complex(&mut x);
                for (k, (t, y)) in total.iter_mut().zip(&x).enumerate() {
                    *t += y * C::from_polar(1.0, 2.0 * PI * df * k as f64 / fs);
                }
            }
        }
    }
    if best < 0.0 {
        return Err(
            "No coherent signal within the receiver's bandwidth of the LO (check the \
                    LO wavelength)."
                .into(),
        );
    }
    Ok(Received {
        s: total,
        ase,
        dl,
        p_sig,
        p_total,
        ase_psd,
    })
}

/// LO, 90° hybrid and balanced photodiodes (`eq:coh-frontend`): i_I + j i_Q = R·E_s·E_LO* + n,
/// with E_LO(t) the LO field along its polarization (power `p_lo`). Returns the currents without
/// any noise, with ASE and electrical noise, and the electrical noise PSD per quadrature.
fn detect(
    rec: &Received,
    e_lo: &[C],
    p_lo: f64,
    fe: &CoherentFrontendParams,
    fs: f64,
) -> (Vec<C>, Vec<C>, f64) {
    let r = fe.responsivity;
    let clean: Vec<C> = rec
        .s
        .iter()
        .zip(e_lo)
        .map(|(z, l)| z * r * l.conj())
        .collect();
    let mut noisy: Vec<C> = rec
        .s
        .iter()
        .zip(&rec.ase)
        .zip(e_lo)
        .map(|((z, a), l)| (z + a) * r * l.conj())
        .collect();
    // Electrical noise per quadrature: one-sided PSD, per-sample variance S·fs/2.
    let s_shot = if fe.shot_noise { Q_E * r * p_lo } else { 0.0 };
    let s_th = if fe.thermal_noise {
        fe.noise_density * fe.noise_density
    } else {
        0.0
    };
    let s_el = s_shot + s_th;
    let mut rng = Rng::new(fe.seed ^ 0x5258_4E4F_4953_4521);
    let sd = (0.5 * s_el * fs).sqrt();
    if sd > 0.0 {
        for z in noisy.iter_mut() {
            *z += C::new(sd * rng.normal(), sd * rng.normal());
        }
    }
    (clean, noisy, s_el)
}

/// The LO light at a front end's `lo` input: field along its polarization, unit Jones vector,
/// optical frequency and power.
struct Lo {
    field: Vec<C>,
    jones: [C; 2],
    nu: f64,
    power: f64,
}

fn lo_of(s: &OpticalSignal) -> Result<Lo, String> {
    let lasers: Vec<&Contribution> = s
        .contributions
        .iter()
        .filter(|c| c.source.field.is_some())
        .collect();
    let [c] = lasers.as_slice() else {
        return Err(
            "The `lo` input needs the light of one narrow-linewidth laser (`laser`).".into(),
        );
    };
    let field = c.source.field.as_ref().unwrap();
    // Relative Stokes vector after the elements between the laser and the front end.
    let st = c.stokes_bins().into_iter().fold([0.0; 4], |a, b| {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
    });
    if st[0] <= 0.0 {
        return Err("No LO light reaches the front end.".into());
    }
    let n = field.len().max(1) as f64;
    let p0 = field.iter().map(|z| z.norm_sqr()).sum::<f64>() / n;
    let a = st[0].sqrt();
    Ok(Lo {
        field: field.iter().map(|z| z * a).collect(),
        jones: jones_of(&st),
        nu: C0 / c.source.wavelength,
        power: p0 * st[0],
    })
}

/// Complex least squares: taps w (len `l`, main tap at `l/2`) minimizing Σ|Σ_j w_j y_{k+m−j} − x_k|².
fn ls_ffe(y: &[C], x: &[C], l: usize) -> Vec<C> {
    let n = y.len();
    let m = l / 2;
    let at = |i: i64| y[i.rem_euclid(n as i64) as usize];
    let mut a = vec![vec![C::new(0.0, 0.0); l]; l];
    let mut b = vec![C::new(0.0, 0.0); l];
    for k in 0..n as i64 {
        let v: Vec<C> = (0..l).map(|j| at(k + m as i64 - j as i64)).collect();
        for i in 0..l {
            for j in 0..l {
                a[i][j] += v[i].conj() * v[j];
            }
            b[i] += v[i].conj() * x[k as usize];
        }
    }
    // Gaussian elimination with partial pivoting (complex).
    for c in 0..l {
        let p = (c..l)
            .max_by(|&i, &j| a[i][c].norm().partial_cmp(&a[j][c].norm()).unwrap())
            .unwrap();
        a.swap(c, p);
        b.swap(c, p);
        let d = a[c][c];
        if d.norm() < 1e-300 {
            continue;
        }
        let (top, rest) = a.split_at_mut(c + 1);
        let pivot = &top[c];
        for (i, row) in rest.iter_mut().enumerate() {
            let f = row[c] / d;
            for (x, &p) in row[c..].iter_mut().zip(&pivot[c..]) {
                *x -= f * p;
            }
            let t = b[c];
            b[c + 1 + i] -= f * t;
        }
    }
    let mut w = vec![C::new(0.0, 0.0); l];
    for r in (0..l).rev() {
        let mut s = b[r];
        for k in r + 1..l {
            s -= a[r][k] * w[k];
        }
        w[r] = if a[r][r].norm() > 1e-300 {
            s / a[r][r]
        } else {
            C::new(0.0, 0.0)
        };
    }
    w
}

fn apply_ffe(y: &[C], w: &[C]) -> Vec<C> {
    let n = y.len();
    let m = w.len() / 2;
    (0..n)
        .map(|k| {
            w.iter()
                .enumerate()
                .map(|(j, t)| t * y[(k + n + m - j) % n])
                .sum()
        })
        .collect()
}

/// Carrier phase per symbol (unwrapped in steps of π/2): Viterbi–Viterbi or blind phase search,
/// averaged over `win` symbols.
fn carrier_phase(y: &[C], fmt: Format, cpr: Cpr, win: usize, tests: usize) -> Vec<f64> {
    let n = y.len();
    let half = (win / 2) as i64;
    let mode = match cpr {
        Cpr::Auto => match fmt {
            Format::Qpsk => Cpr::ViterbiViterbi,
            Format::Qam16 => Cpr::BlindPhaseSearch,
        },
        c => c,
    };
    let raw: Vec<f64> = match mode {
        Cpr::Off => {
            let s: C = y.iter().map(|z| -z.powu(4)).sum();
            vec![0.25 * s.arg(); n]
        }
        Cpr::ViterbiViterbi | Cpr::Auto => {
            let p4: Vec<C> = y.iter().map(|z| -z.powu(4)).collect();
            (0..n as i64)
                .map(|k| {
                    let s: C = (-half..=half)
                        .map(|d| p4[(k + d).rem_euclid(n as i64) as usize])
                        .sum();
                    0.25 * s.arg()
                })
                .collect()
        }
        Cpr::BlindPhaseSearch => {
            let phases: Vec<f64> = (0..tests)
                .map(|b| (b as f64 / tests as f64 - 0.5) * 0.5 * PI)
                .collect();
            let dist: Vec<Vec<f64>> = phases
                .iter()
                .map(|&ph| {
                    let r = C::from_polar(1.0, -ph);
                    y.iter()
                        .map(|z| {
                            let w = z * r;
                            (w - fmt.point(fmt.decide(w))).norm_sqr()
                        })
                        .collect()
                })
                .collect();
            (0..n as i64)
                .map(|k| {
                    let (mut bi, mut bv) = (0, f64::INFINITY);
                    for (i, d) in dist.iter().enumerate() {
                        let s: f64 = (-half..=half)
                            .map(|j| d[(k + j).rem_euclid(n as i64) as usize])
                            .sum();
                        if s < bv {
                            bv = s;
                            bi = i;
                        }
                    }
                    phases[bi]
                })
                .collect()
        }
    };
    // Unwrap in steps of π/2 (the 4-fold symmetry).
    let q = 0.5 * PI;
    let mut out = raw.clone();
    for k in 1..n {
        let mut d = raw[k] - out[k - 1];
        d -= q * (d / q).round();
        out[k] = out[k - 1] + d;
    }
    out
}

/// The DSP chain on the complex photocurrent `i_c` = i_I + j i_Q (`coherent-dsp.md`): CD
/// compensation, frequency recovery, receive filter, timing, alignment, carrier phase, LS FFE,
/// decisions and metrics. `info`: what the front end reported about the optical side.
fn run_dsp(
    mut i_c: Vec<C>,
    info: Option<&CoherentInfo>,
    d: &DataSignal,
    p: &CoherentDspParams,
    grid: &TimeGrid,
    sp: &crate::dsp::Spectral,
) -> Result<Output, String> {
    let fmt = qam_of(d)?;
    let (n, fs, sps, ns) = (grid.n(), grid.fs(), grid.sps, grid.n_symbols);
    if i_c.len() != n || d.symbols.len() != ns {
        return Err("The reference symbols do not match the simulation grid.".into());
    }
    let mut warnings = Vec::new();
    // Field units (÷ R√P_LO) if the front end is known; the scale does not matter otherwise.
    let gain = info.map_or(1.0, |c| c.gain);
    let lam = info.map_or(1550e-9, |c| c.wavelength);
    // Chromatic-dispersion compensation (frequency domain).
    sp.forward_complex(&mut i_c);
    let dl = match (p.cd_compensation_ps_nm, info) {
        (Some(v), _) => v * 1e-3,
        (None, Some(c)) => c.dl,
        (None, None) => {
            warnings.push(
                "No front-end information on `i`/`q` (connect a coherent front end directly): \
                 ideal CD compensation is not possible, set a value in ps/nm."
                    .to_string(),
            );
            0.0
        }
    };
    for (k, z) in i_c.iter_mut().enumerate() {
        let f = freq(k, n, fs);
        *z *= C::from_polar(1.0 / gain, -PI * lam * lam * f * f * dl / C0);
    }
    let bt = BesselThomson4::new(p.f3db_rel * grid.baud);
    let h_rx = |f: f64| {
        if p.matched_filter {
            C::new(rrc(f, grid.baud, p.rolloff), 0.0)
        } else {
            bt.response(f)
        }
    };
    // Frequency offset: 4th-power spectrum peak of the filtered signal (|Δf| < baud/8),
    // removed before the receive filter.
    let mut f_est = 0.0;
    if p.frequency_recovery {
        let mut z4: Vec<C> = i_c
            .iter()
            .enumerate()
            .map(|(k, z)| z * C::new((1.0 - (freq(k, n, fs) / grid.baud).abs()).max(0.0), 0.0))
            .collect();
        sp.inverse_complex(&mut z4);
        z4.iter_mut().for_each(|z| *z = z.powu(4));
        sp.forward_complex(&mut z4);
        let lim = 0.5 * grid.baud;
        let (mut bk, mut bv) = (0usize, -1.0);
        for (k, z) in z4.iter().enumerate() {
            if freq(k, n, fs).abs() <= lim && z.norm() > bv {
                bv = z.norm();
                bk = k;
            }
        }
        f_est = 0.25 * freq(bk, n, fs);
        // A frequency shift by f_est is a shift of the spectrum by f_est/Δf bins
        // (fractional: in the time domain).
        sp.inverse_complex(&mut i_c);
        for (k, z) in i_c.iter_mut().enumerate() {
            *z *= C::from_polar(1.0, -2.0 * PI * f_est * k as f64 / fs);
        }
        sp.forward_complex(&mut i_c);
    }
    let mut bn = 0.0;
    for (k, z) in i_c.iter_mut().enumerate() {
        let h = h_rx(freq(k, n, fs));
        bn += h.norm_sqr();
        *z *= h;
    }
    bn *= fs / n as f64;
    // Timing: the delay (a fraction of a sample, by a phase ramp) of the largest mean power
    // at the symbol-spaced samples.
    let spec = i_c;
    let power_at = |tau: f64| -> (f64, Vec<C>) {
        let mut x: Vec<C> = spec
            .iter()
            .enumerate()
            .map(|(k, z)| z * C::from_polar(1.0, 2.0 * PI * freq(k, n, fs) * tau))
            .collect();
        sp.inverse_complex(&mut x);
        let y: Vec<C> = (0..ns).map(|k| x[k * sps]).collect();
        (y.iter().map(|z| z.norm_sqr()).sum::<f64>(), y)
    };
    let ts = 1.0 / fs;
    let mut coarse = (0..sps)
        .map(|o| (o as f64 * ts, power_at(o as f64 * ts).0))
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .unwrap()
        .0;
    // Golden-section refinement within ±1 sample.
    let (mut a, mut b) = (coarse - ts, coarse + ts);
    let g = 0.5 * (5f64.sqrt() - 1.0);
    for _ in 0..20 {
        let (c1, c2) = (b - g * (b - a), a + g * (b - a));
        if power_at(c1).0 > power_at(c2).0 {
            b = c2;
        } else {
            a = c1;
        }
    }
    coarse = 0.5 * (a + b);
    let (_, y) = power_at(coarse);
    let phase = coarse / ts;
    let x: Vec<C> = d.symbols.iter().map(|&q| fmt.point(q)).collect();
    // Symbol alignment: the shift with the largest |correlation| (phase-insensitive).
    let mut yf = y.clone();
    let mut xf = x.clone();
    let spn = crate::dsp::Spectral::new(ns);
    spn.forward_complex(&mut yf);
    spn.forward_complex(&mut xf);
    let mut xc: Vec<C> = yf.iter().zip(&xf).map(|(a, b)| a * b.conj()).collect();
    spn.inverse_complex(&mut xc);
    let shift = (0..ns)
        .max_by(|&a, &b| xc[a].norm().partial_cmp(&xc[b].norm()).unwrap())
        .unwrap();
    let y: Vec<C> = (0..ns).map(|k| y[(k + shift) % ns]).collect();
    // Amplitude normalization, carrier phase, π/2 ambiguity (data-aided), equalizer.
    let rms = (y.iter().map(|z| z.norm_sqr()).sum::<f64>() / ns as f64)
        .sqrt()
        .max(1e-300);
    // The residual frequency offset (within ±baud/(8·symbols), the FFT resolution of the
    // estimate) is tracked by the carrier phase recovery.
    let y: Vec<C> = y.iter().map(|z| z / rms).collect();
    let theta = carrier_phase(&y, fmt, p.cpr, p.cpr_window, p.bps_phases);
    let y: Vec<C> = y
        .iter()
        .zip(&theta)
        .map(|(z, t)| z * C::from_polar(1.0, -t))
        .collect();
    let rot = (0..4)
        .map(|q| C::from_polar(1.0, 0.5 * PI * q as f64))
        .max_by(|a, b| {
            let c = |r: &C| {
                y.iter()
                    .zip(&x)
                    .map(|(z, t)| (z * r * t.conj()).re)
                    .sum::<f64>()
            };
            c(a).partial_cmp(&c(b)).unwrap()
        })
        .unwrap();
    let y: Vec<C> = y.iter().map(|z| z * rot).collect();
    let w = ls_ffe(&y, &x, p.ffe_taps);
    let z = apply_ffe(&y, &w);
    // Unbiased scale: the least-squares (MMSE) fit shrinks the constellation by
    // SNR/(1 + SNR); undo it so that decisions and the SNR estimate are unbiased.
    let g: C = z.iter().zip(&x).map(|(a, b)| a * b.conj()).sum::<C>()
        / x.iter().map(|b| b.norm_sqr()).sum::<f64>().max(1e-300);
    let z: Vec<C> = z.iter().map(|a| a / g).collect();
    // Metrics.
    let err: f64 = z
        .iter()
        .zip(&x)
        .map(|(a, b)| (a - b).norm_sqr())
        .sum::<f64>()
        / ns as f64;
    let es = x.iter().map(|a| a.norm_sqr()).sum::<f64>() / ns as f64;
    let snr = es / err.max(1e-300);
    let (mut sym_err, mut bit_err) = (0usize, 0u32);
    for (zz, &q) in z.iter().zip(d.symbols.iter()) {
        let dec = fmt.decide(*zz);
        if dec != q {
            sym_err += 1;
            bit_err += (dec ^ q).count_ones();
        }
    }
    let bits = ns as f64 * fmt.bits() as f64;
    let db = |x: f64| 10.0 * x.log10();
    // Analytic SNR of the receiver noise and ASE in the receive filter (per symbol energy),
    // and the OSNR (0.1 nm at 1550 nm = 12.5 GHz, both polarizations of ASE).
    let (snr_noise, osnr) = match info {
        Some(c) => {
            let noise_var = c.s_el / (c.gain * c.gain) * 0.5 * bn * 2.0 + c.ase_psd * bn;
            let s = (noise_var > 0.0).then(|| db(c.p_sig / noise_var));
            let o = (c.ase_psd > 0.0).then(|| db(c.p_total / (2.0 * c.ase_psd * 12.5e9)));
            (s, o)
        }
        None => (None, None),
    };
    // Constellation density (unit mean energy, ±1.5).
    let nb = 160usize;
    let ext = 1.5;
    let mut dens = vec![0u32; nb * nb];
    for zz in &z {
        let u = ((zz.re + ext) / (2.0 * ext) * nb as f64).floor();
        let v = ((ext - zz.im) / (2.0 * ext) * nb as f64).floor();
        if u >= 0.0 && v >= 0.0 && (u as usize) < nb && (v as usize) < nb {
            dens[v as usize * nb + u as usize] += 1;
        }
    }
    let value = serde_json::json!({
        "format": match fmt { Format::Qpsk => "QPSK", Format::Qam16 => "16-QAM" },
        "symbols": ns,
        "ser": sym_err as f64 / ns as f64,
        "ber": bit_err as f64 / bits,
        "bit_errors": bit_err,
        "snr_db": db(snr),
        "evm_percent": 100.0 / snr.sqrt(),
        "ber_from_snr": fmt.ber_theory(snr),
        "snr_noise_db": snr_noise,
        "osnr_db": osnr,
        "received_power_dbm": info.map(|c| 10.0 * (c.p_total / 1e-3).log10()),
        "lo_power_dbm": info.map(|c| 10.0 * (c.lo_power / 1e-3).log10()),
        "cd_compensated_ps_nm": dl * 1e3,
        "frequency_offset_estimate": f_est,
        "sample_delay_samples": phase,
        "taps": w.iter().map(|t| [t.re, t.im]).collect::<Vec<_>>(),
        "density": dens,
        "density_bins": nb,
        "density_extent": ext,
        "constellation": (0..fmt.points() as u8).map(|q| { let c = fmt.point(q); [c.re, c.im] }).collect::<Vec<_>>(),
    });
    Ok(Output {
        report: Some(Report::Data {
            kind: "coherent".into(),
            value: Arc::new(value),
        }),
        warnings,
        ..Default::default()
    })
}

/// Coherent front end (`coherent_frontend`, `eq:coh-frontend`): 90° hybrid, balanced
/// photodiodes and TIAs; the signal at `sig`, the LO laser at `lo`, the photocurrents at `i`
/// and `q`.
pub struct CoherentFrontend(pub CoherentFrontendParams);

impl Component for CoherentFrontend {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![
            PortSpec::new("sig", optical()),
            PortSpec::new("lo", optical()),
        ]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        let i = PortType::Electrical(Some(Quantity::Current));
        vec![PortSpec::new("i", i), PortSpec::new("q", i)]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let fe = &self.0;
        let s = forward_of(&inputs[0])?;
        let lo = lo_of(forward_of(&inputs[1])?)?;
        let grid = ctx.grid;
        let fs = grid.fs();
        let sp = &ctx.spectral;
        let rec = receive_field(s, lo.jones, lo.nu, &grid, sp, fe.seed)?;
        let (clean, noisy, s_el) = detect(&rec, &lo.field, lo.power, fe, fs);
        let gain = fe.responsivity * lo.power.sqrt();
        let info = Arc::new(CoherentInfo {
            frontend: ctx.node.to_string(),
            dl: rec.dl,
            wavelength: C0 / lo.nu,
            p_sig: rec.p_sig,
            p_total: rec.p_total,
            ase_psd: rec.ase_psd,
            s_el,
            gain,
            lo_power: lo.power,
        });
        let out = |part: fn(&C) -> f64| {
            let a: Vec<f64> = clean.iter().map(part).collect();
            let b: Vec<f64> = noisy.iter().map(part).collect();
            let mut e = ElectricalSignal::from_waveforms(Quantity::Current, &a, &b, sp);
            e.coherent = Some(info.clone());
            Signal::Electrical(Arc::new(e))
        };
        let db = |x: f64| 10.0 * x.log10();
        let value = serde_json::json!({
            "received_power_dbm": db(rec.p_total / 1e-3),
            "power_along_lo_dbm": db(rec.p_sig.max(1e-30) / 1e-3),
            "lo_power_dbm": db(lo.power / 1e-3),
            "osnr_db": (rec.ase_psd > 0.0).then(|| db(rec.p_total / (2.0 * rec.ase_psd * 12.5e9))),
            "signal_current_rms": gain * rec.p_sig.sqrt() / 2f64.sqrt(),
            "noise_psd": s_el,
            "dl_ps_nm": rec.dl * 1e3,
            "frequency_difference": C0 / rec_wavelength(s, lo.nu) - lo.nu,
        });
        let mut o = Output::signals(vec![out(|z| z.re), out(|z| z.im)]);
        o.report = Some(Report::Data {
            kind: "coherent_frontend".into(),
            value: Arc::new(value),
        });
        Ok(o)
    }
}

/// Wavelength of the strongest coherent signal near the LO (for the report).
fn rec_wavelength(s: &OpticalSignal, nu_lo: f64) -> f64 {
    s.contributions
        .iter()
        .filter(|c| c.source.field.is_some() && c.source.ase.is_none())
        .min_by(|a, b| {
            let d = |c: &&Contribution| (C0 / c.source.wavelength - nu_lo).abs();
            d(a).partial_cmp(&d(b)).unwrap()
        })
        .map_or(C0 / nu_lo, |c| c.source.wavelength)
}

/// Coherent DSP (`coherent_dsp`): the photocurrents of a front end at `i` and `q`, the
/// transmitted symbols at `ref`; reports the constellation and the error rates.
pub struct CoherentDsp(pub CoherentDspParams);

impl Component for CoherentDsp {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![
            PortSpec::monitor("i", PortType::Electrical(None)),
            PortSpec::monitor("q", PortType::Electrical(None)),
            PortSpec::new("ref", PortType::Data),
        ]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let (ei, eq) = (inputs[0].as_electrical()?, inputs[1].as_electrical()?);
        let d = inputs[2].as_data()?;
        let grid = ctx.grid;
        let fs = grid.fs();
        let sp = &ctx.spectral;
        let info = match (&ei.coherent, &eq.coherent) {
            (Some(a), Some(b)) if a.frontend != b.frontend => {
                return Err("`i` and `q` come from different coherent front ends.".into())
            }
            (Some(a), Some(_)) => Some(a.clone()),
            _ => None,
        };
        let vi = ei.materialize(sp, fs).signal;
        let vq = eq.materialize(sp, fs).signal;
        let i_c: Vec<C> = vi.iter().zip(&vq).map(|(a, b)| C::new(*a, *b)).collect();
        run_dsp(i_c, info.as_deref(), d, &self.0, &grid, sp)
    }
}

/// Coherent receiver with DSP (`coherent_receiver`, `eq:coh-rx`): LO, front end and DSP in one
/// node. Same model as `laser` + `coherent_frontend` + `coherent_dsp`.
pub struct CoherentRx(pub CoherentRxParams);

impl Component for CoherentRx {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![
            PortSpec::monitor("in", optical()),
            PortSpec::new("ref", PortType::Data),
        ]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Nonlinear
    }
    fn process(&self, ctx: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let p = &self.0;
        let s = forward_of(&inputs[0])?;
        let d = inputs[1].as_data()?;
        let grid = ctx.grid;
        let (n, fs) = (grid.n(), grid.fs());
        let sp = &ctx.spectral;
        let seed = p.frontend.seed;
        let nu_lo = C0 / p.lo_wavelength + p.lo_frequency_offset;
        let rec = receive_field(s, jones_of(&p.lo_stokes), nu_lo, &grid, sp, seed)?;
        let p_lo = dbm_to_w(p.lo_power_dbm);
        let e_lo = laser_field(n, fs, p_lo, p.lo_linewidth, seed ^ LO_PHASE_SEED);
        let (_, noisy, s_el) = detect(&rec, &e_lo, p_lo, &p.frontend, fs);
        let info = CoherentInfo {
            frontend: ctx.node.to_string(),
            dl: rec.dl,
            wavelength: p.lo_wavelength,
            p_sig: rec.p_sig,
            p_total: rec.p_total,
            ase_psd: rec.ase_psd,
            s_el,
            gain: p.frontend.responsivity * p_lo.sqrt(),
            lo_power: p_lo,
        };
        run_dsp(noisy, Some(&info), d, &p.dsp, &grid, sp)
    }
}
