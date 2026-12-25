//! Link configuration. All fields are SI unless the name says otherwise
//! (`*_dbm`, `*_db`, `*_db_per_km`, `*_db_hz` are the only engineering-unit fields).

use serde::{Deserialize, Serialize};

/// Transmitter / pattern settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TxConfig {
    /// Symbol rate \[Bd\].
    pub baud: f64,
    /// Samples per symbol (integer oversampling).
    pub sps: usize,
    /// Number of pattern periods (8191 symbols each).
    pub pattern_periods: usize,
    /// PRBS13 seed (13-bit, nonzero).
    pub prbs_seed: u16,
    /// Average launched optical power \[dBm\].
    pub p_avg_dbm: f64,
    /// Outer extinction ratio P_{M−1}/P₀ \[dB\].
    pub er_db: f64,
    /// Alphabet size M: 4 = PAM-4 (PRBS13Q), 2 = NRZ (PRBS13).
    pub levels: u8,
    /// Transmitter jitter (all zero: none).
    pub jitter: JitterConfig,
}

/// Transmitter jitter at the driver (`eq:tx-jitter`). Times in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JitterConfig {
    /// RMS random jitter per edge \[s\] (Gaussian, independent edges), modeled as an
    /// equivalent slope noise.
    pub rj_rms: f64,
    /// Duty-cycle distortion, peak-to-peak \[s\]: rising edges dcd/2 early, falling edges
    /// dcd/2 late (high pulses dcd longer).
    pub dcd: f64,
    /// Sinusoidal jitter amplitude (peak) \[s\].
    pub sj_amplitude: f64,
    /// Sinusoidal jitter frequency \[Hz\], rounded to a multiple of 1/record length.
    pub sj_frequency: f64,
    /// Clock-recovery corner frequency \[Hz\]: sinusoidal jitter is referenced to the
    /// recovered clock (first-order tracking), i.e. multiplied by the jitter transfer
    /// 1 − H_CDR(f) = jf/(f_c + jf). 0 = no clock recovery.
    pub cdr_corner: f64,
}

impl Default for JitterConfig {
    fn default() -> Self {
        Self {
            rj_rms: 0.0,
            dcd: 0.0,
            sj_amplitude: 0.0,
            sj_frequency: 100e6,
            cdr_corner: 4e6,
        }
    }
}

impl JitterConfig {
    /// True if no jitter is configured.
    pub fn is_zero(&self) -> bool {
        self.rj_rms == 0.0 && self.dcd == 0.0 && self.sj_amplitude == 0.0
    }
}

impl Default for TxConfig {
    fn default() -> Self {
        Self {
            baud: 53.125e9,
            sps: 16,
            pattern_periods: 1,
            prbs_seed: crate::prbs::PRBS13_DEFAULT_SEED,
            p_avg_dbm: 0.0,
            er_db: 4.0,
            levels: 4,
            jitter: JitterConfig::default(),
        }
    }
}

/// VCSEL source model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VcselConfig {
    /// Center wavelength \[m\].
    pub wavelength: f64,
    /// RMS spectral width \[m\].
    pub spectral_width_rms: f64,
    /// Relaxation-oscillation (resonance) frequency \[Hz\].
    pub resonance_freq: f64,
    /// Damping ratio ζ of the 2nd-order response (dimensionless).
    pub damping: f64,
    /// Relative intensity noise \[dB/Hz\].
    pub rin_db_hz: f64,
}

impl Default for VcselConfig {
    fn default() -> Self {
        Self {
            wavelength: 850e-9,
            spectral_width_rms: 0.4e-9,
            resonance_freq: 28e9,
            damping: 0.7,
            rin_db_hz: -140.0,
        }
    }
}

/// Electro-absorption modulated laser (component `eml`, docs/model/eml.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmlConfig {
    /// Center wavelength \[m\].
    pub wavelength: f64,
    /// −3 dB bandwidth of the modulator response (2nd-order Butterworth) \[Hz\].
    pub bandwidth: f64,
    /// Transient chirp (linewidth-enhancement) factor α of the modulator:
    /// Δν(t) = α/(4π)·d ln P/dt (`eq:eml-chirp`).
    pub chirp_alpha: f64,
    /// Relative intensity noise \[dB/Hz\].
    pub rin_db_hz: f64,
    /// Laser linewidth (FWHM) \[Hz\]; enters only the optical spectrum and the coherence
    /// descriptor.
    pub linewidth: f64,
}

impl Default for EmlConfig {
    fn default() -> Self {
        Self {
            wavelength: 1310e-9,
            bandwidth: 40e9,
            chirp_alpha: 0.0,
            rin_db_hz: -145.0,
            linewidth: 2e6,
        }
    }
}

/// Launch / connector geometry at the fiber input facet.
///
/// The VCSEL near field is modeled as an incoherent, equal-power mixture of its lowest
/// `vcsel_mode_groups` Laguerre–Gauss transverse mode groups (group q contains the LG_pl with
/// 2p + |l| = q − 1). `vcsel_mode_groups = 1` is a single-mode Gaussian beam.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchConfig {
    /// Gaussian waist w of the VCSEL mode basis at the facet (1/e² intensity radius of LG00) \[m\].
    pub beam_radius: f64,
    /// Number of excited VCSEL transverse mode groups (≥ 1).
    pub vcsel_mode_groups: u32,
    /// Radial offset of the beam relative to the fiber axis (along x) \[m\].
    pub offset: f64,
    /// Tilt angle of the beam in the x–z plane, measured in air \[rad\].
    pub tilt: f64,
    /// Offset of the beam along y \[m\] (fiber launch stage).
    pub offset_y: f64,
    /// Tilt angle in the y–z plane, in air \[rad\].
    pub tilt_y: f64,
    /// Distance from the beam's waist to the facet along the beam \[m\]: the facet sits
    /// `defocus` behind the focus (0 = waist at the facet, `beam_radius` is the waist).
    pub defocus: f64,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            beam_radius: 4.0e-6,
            vcsel_mode_groups: 4,
            offset: 0.0,
            tilt: 0.0,
            offset_y: 0.0,
            tilt_y: 0.0,
            defocus: 0.0,
        }
    }
}

/// Refractive-index profile shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Profile {
    /// Power-law graded index n²(r) = n₁²(1 − 2Δ (r/a)^α) in the core.
    Graded { alpha: f64 },
    /// Step index.
    Step,
}

/// Core glass and how the index profile changes with wavelength.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreMaterial {
    /// GeO₂-doped silica core, fused-silica cladding (real OM3/OM4/OM5 fibers). The NA fixes
    /// the GeO₂ fraction at the core centre at 850 nm; the core and cladding indices follow
    /// their own Sellmeier equations, so Δ and the NA change with wavelength (profile
    /// dispersion). `eq:material-germania`
    #[default]
    GermaniaDoped,
    /// Both indices follow fused silica with Δ fixed from the NA at the source wavelength
    /// (no profile dispersion). The model of versions ≤ 0.11.
    FixedDelta,
}

/// Reference wavelength of `attenuation_db_per_km` and of the photodiode responsivity \[m\].
pub const REFERENCE_WAVELENGTH: f64 = 850e-9;

/// Share of the 850 nm attenuation that scales like Rayleigh scattering, λ⁻⁴
/// (`eq:fiber-attenuation-spectrum`). Fixed by the OM5 cabled limits of TIA-568.3-D,
/// 3.0 dB/km at 850 nm and 2.3 dB/km at 953 nm; it then predicts 1.44 dB/km at 1300 nm
/// (limit 1.5).
pub const RAYLEIGH_FRACTION: f64 = 0.635_534_3;

/// How the fiber attenuation depends on wavelength.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttenuationSpectrum {
    /// α(λ) = α₈₅₀·[1 + f·((850 nm/λ)⁴ − 1)]: Rayleigh scattering (share f) plus a
    /// wavelength-independent part (`eq:fiber-attenuation-spectrum`).
    #[default]
    Rayleigh,
    /// The same attenuation at every wavelength (versions ≤ 0.15).
    Flat,
}

impl FiberConfig {
    /// Attenuation \[dB/km\] at `wavelength` \[m\]; exactly `attenuation_db_per_km` at 850 nm.
    pub fn attenuation_at(&self, wavelength: f64) -> f64 {
        match self.attenuation_spectrum {
            AttenuationSpectrum::Flat => self.attenuation_db_per_km,
            AttenuationSpectrum::Rayleigh => {
                let r = (REFERENCE_WAVELENGTH / wavelength).powi(4);
                self.attenuation_db_per_km * (1.0 + RAYLEIGH_FRACTION * (r - 1.0))
            }
        }
    }
}

/// Multimode fiber.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FiberConfig {
    /// Fiber length \[m\].
    pub length: f64,
    /// Core radius \[m\].
    pub core_radius: f64,
    /// Numerical aperture: at 850 nm for a germania-doped core, at the source wavelength
    /// for `fixed_delta`.
    pub na: f64,
    pub profile: Profile,
    /// Core glass (dispersion model).
    pub core_material: CoreMaterial,
    /// Attenuation at 850 nm \[dB/km\] (all modes). At other wavelengths it follows
    /// `attenuation_spectrum`.
    pub attenuation_db_per_km: f64,
    /// Wavelength dependence of the attenuation.
    pub attenuation_spectrum: AttenuationSpectrum,
    /// Additional lumped loss, e.g. connectors \[dB\].
    pub extra_loss_db: f64,
    /// Radial grid points per core radius used by the mode solver.
    pub grid_points_per_radius: usize,
    /// Computational domain radius / core radius.
    pub domain_factor: f64,
    /// Chromatic dispersion from the IEEE 802.3 / ITU-T formula instead of the mode solver
    /// (`eq:smf-dispersion`); `None` = from the mode solver (all fibers before v0.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dispersion: Option<DispersionSpec>,
    /// Fixed random rotation of the polarization over the span (birefringence, `eq:pol-fiber`);
    /// `None` = polarization kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<RotationSpec>,
    /// Distributed power coupling between adjacent principal mode groups (`eq:fmf-coupling`);
    /// `None` = no coupling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_coupling: Option<ModeCouplingSpec>,
    /// Polarization-mode dispersion (`eq:pmd-sections`); `None` = no PMD. Single-mode only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmd: Option<crate::pmd::PmdSpec>,
    /// Kerr nonlinearity (`eq:nlse`, split-step at the `Field` level); `None` = linear fiber.
    /// Single-mode only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kerr: Option<KerrSpec>,
}

/// Kerr nonlinearity of a fiber span (docs/model/fiber-nonlinearity.md).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KerrSpec {
    /// Nonlinear coefficient γ \[1/(W·km)\]; `None`: 2π n₂/(λ A_eff) from the mode solver.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
    /// Nonlinear refractive index \[m²/W\].
    pub n2: f64,
}

impl Default for KerrSpec {
    fn default() -> Self {
        Self {
            gamma: None,
            n2: crate::nonlinear::N2_SILICA,
        }
    }
}

impl KerrSpec {
    pub fn check(&self) -> Result<(), String> {
        if self
            .gamma
            .is_some_and(|g| !(g.is_finite() && (0.0..=100.0).contains(&g)))
        {
            return Err("Nonlinear coefficient γ must be 0 … 100 /(W·km).".into());
        }
        if !(self.n2.is_finite() && self.n2 >= 0.0 && self.n2 < 1e-17) {
            return Err("n₂ must be 0 … 1e-17 m²/W.".into());
        }
        Ok(())
    }
}

/// Distributed coupling between adjacent mode groups (coupled-power model, first order).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeCouplingSpec {
    /// Power moved from a group into each adjacent group per km \[dB\] (e.g. −30: 0.1 %/km).
    pub crosstalk_db_per_km: f64,
}

impl ModeCouplingSpec {
    /// Coupling coefficient κ \[1/m\]: fraction moved into each adjacent group per metre.
    pub fn kappa(&self) -> f64 {
        10f64.powf(self.crosstalk_db_per_km / 10.0) / 1000.0
    }
}

/// A fixed polarization rotation drawn from `seed`: uniformly distributed over all rotations
/// of the Poincaré sphere (Haar measure on SU(2)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationSpec {
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl FiberConfig {
    /// Jones matrix of the span's polarization rotation, if any.
    pub fn rotation_jones(&self) -> Option<crate::signal::Jones> {
        self.rotation.map(|r| {
            let mut rng = crate::rng::Rng::new(r.seed ^ 0x9E37_79B9_7F4A_7C15);
            let q: [f64; 4] = std::array::from_fn(|_| rng.normal());
            let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            let [a, b, c, d] = q.map(|x| x / n);
            use num_complex::Complex64 as C;
            [[C::new(a, b), C::new(c, d)], [C::new(-c, d), C::new(a, -b)]]
        })
    }
}

/// Chromatic dispersion of a single-mode fiber from its zero-dispersion wavelength λ₀ and the
/// slope S₀ there: D(λ) = S₀/4·(λ − λ₀⁴/λ³) (IEEE 802.3, ITU-T G.652; `eq:smf-dispersion`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DispersionSpec {
    /// λ₀ \[m\].
    pub zero_dispersion_wavelength: f64,
    /// S₀ \[s/m³\] (0.092 ps/(nm²·km) = 92 s/m³).
    pub dispersion_slope: f64,
}

impl DispersionSpec {
    /// D(λ) \[s/m²\] (1 ps/(nm·km) = 10⁻⁶ s/m²).
    pub fn at(&self, wavelength: f64) -> f64 {
        let l0 = self.zero_dispersion_wavelength;
        self.dispersion_slope / 4.0 * (wavelength - l0.powi(4) / wavelength.powi(3))
    }

    /// The IEEE 802.3 worst cases for single-mode fiber: (λ₀ = 1324 nm, most negative D),
    /// (λ₀ = 1300 nm, most positive D), with S₀ = 0.092 ps/(nm²·km) (802.3cu).
    pub const IEEE_MIN: DispersionSpec = DispersionSpec {
        zero_dispersion_wavelength: 1324e-9,
        dispersion_slope: 92.0,
    };
    pub const IEEE_MAX: DispersionSpec = DispersionSpec {
        zero_dispersion_wavelength: 1300e-9,
        dispersion_slope: 92.0,
    };
}

/// Standard single-mode fiber types (component `smf`, docs/model/smf.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmfType {
    /// ITU-T G.652 (OS2), the standard single-mode fiber of IEEE 802.3 SMF PMDs.
    #[default]
    G652,
}

/// Maximum attenuation accepted by the `smf` preset \[dB/km\] (cabled OS2 ≤ 0.5 at 1310 nm;
/// higher values belong in `extra_loss_db` or a custom fiber).
pub const SMF_MAX_ATTENUATION_DB_PER_KM: f64 = 1.0;

impl SmfType {
    pub fn name(self) -> &'static str {
        match self {
            SmfType::G652 => "G.652",
        }
    }

    /// The preset's fiber: a step-index germania-doped core (a = 4.1 µm, NA 0.115 at 850 nm),
    /// single-mode above ≈ 1250 nm; 2 km, 0.4 dB/km at every wavelength (O-band value).
    pub fn config(self) -> FiberConfig {
        FiberConfig {
            length: 2000.0,
            core_radius: 4.1e-6,
            na: 0.115,
            profile: Profile::Step,
            core_material: CoreMaterial::GermaniaDoped,
            attenuation_db_per_km: 0.4,
            attenuation_spectrum: AttenuationSpectrum::Flat,
            extra_loss_db: 0.0,
            grid_points_per_radius: 300,
            domain_factor: 5.0,
            dispersion: None,
            rotation: None,
            mode_coupling: None,
            pmd: None,
            kerr: None,
        }
    }
}

/// Few-mode fiber types (component `fmf`, docs/model/fmf.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FmfType {
    /// Graded-index few-mode fiber for mode-group multiplexing (illustrative design, not a
    /// product): six principal mode groups at 1550 nm, groups 1–3 within ≈ 30 ps/km.
    #[default]
    Graded,
}

/// Maximum attenuation accepted by the `fmf` preset \[dB/km\].
pub const FMF_MAX_ATTENUATION_DB_PER_KM: f64 = 1.0;

impl FmfType {
    pub fn name(self) -> &'static str {
        match self {
            FmfType::Graded => "graded-index FMF",
        }
    }

    /// The preset's fiber: germania-doped graded core, a = 18 µm, NA 0.16 (at 850 nm),
    /// α = 1.90 (lowest delay spread of groups 1–3 at 1550 nm: LP11 +21, LP02 +8, LP21
    /// +27 ps/km relative to LP01); 2 km, 0.25 dB/km at every wavelength (C-band value).
    pub fn config(self) -> FiberConfig {
        FiberConfig {
            length: 2000.0,
            core_radius: 18e-6,
            na: 0.16,
            profile: Profile::Graded { alpha: 1.90 },
            core_material: CoreMaterial::GermaniaDoped,
            attenuation_db_per_km: 0.25,
            attenuation_spectrum: AttenuationSpectrum::Flat,
            extra_loss_db: 0.0,
            grid_points_per_radius: 300,
            domain_factor: 3.0,
            dispersion: None,
            rotation: None,
            mode_coupling: None,
            pmd: None,
            kerr: None,
        }
    }
}

/// Standard multimode fiber types (component `mmf`, docs/model/mmf.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MmfType {
    Om3,
    #[default]
    Om4,
    Om5,
}

/// Version of the preset calibration table. A saved `mmf` node means the preset values of
/// the version it was saved with; bump when a calibration changes.
pub const MMF_PRESET_VERSION: u32 = 1;

/// Maximum cabled attenuation of OM3/OM4/OM5 at 850 nm \[dB/km\] (TIA-568 / ISO 11801).
pub const MMF_MAX_ATTENUATION_DB_PER_KM: f64 = 3.5;

impl MmfType {
    pub const ALL: [MmfType; 3] = [MmfType::Om3, MmfType::Om4, MmfType::Om5];

    pub fn name(self) -> &'static str {
        match self {
            MmfType::Om3 => "OM3",
            MmfType::Om4 => "OM4",
            MmfType::Om5 => "OM5",
        }
    }

    /// Profile α of the minimum-spec preset (preset version 1). Calibrated with the default
    /// VCSEL launch so that the effective modal bandwidth at 850 nm sits at the type's
    /// minimum: OM3 2000, OM4 and OM5 4700 MHz·km (computed 2002, 4710, 4704). OM3 and OM4
    /// lie on the over-compensated side of the optimum (α ≈ 2.035), so their bandwidth falls
    /// at longer wavelengths, as in published OM4 data; OM5 lies on the under-compensated
    /// side and keeps its bandwidth up to 953 nm (EMB there > 10 000 MHz·km, minimum 2470).
    pub fn alpha(self) -> f64 {
        match self {
            MmfType::Om3 => 2.1231,
            MmfType::Om4 => 2.0777,
            MmfType::Om5 => 2.0109,
        }
    }

    /// The preset's full fiber configuration (length 100 m, cabled attenuation 3.5 dB/km).
    pub fn config(self) -> FiberConfig {
        FiberConfig {
            length: 100.0,
            core_radius: 25e-6,
            na: 0.20,
            profile: Profile::Graded {
                alpha: self.alpha(),
            },
            core_material: CoreMaterial::GermaniaDoped,
            attenuation_db_per_km: MMF_MAX_ATTENUATION_DB_PER_KM,
            attenuation_spectrum: AttenuationSpectrum::Rayleigh,
            extra_loss_db: 0.0,
            grid_points_per_radius: 600,
            domain_factor: 2.0,
            dispersion: None,
            rotation: None,
            mode_coupling: None,
            pmd: None,
            kerr: None,
        }
    }

    /// The preset whose physics (everything except length, attenuation and extra loss)
    /// equals `f`, if any.
    pub fn matching(f: &FiberConfig) -> Option<MmfType> {
        MmfType::ALL.into_iter().find(|t| {
            let p = t.config();
            p.core_radius == f.core_radius
                && p.na == f.na
                && p.profile == f.profile
                && p.core_material == f.core_material
                && p.attenuation_spectrum == f.attenuation_spectrum
                && p.grid_points_per_radius == f.grid_points_per_radius
                && p.domain_factor == f.domain_factor
                && p.dispersion == f.dispersion
                && p.rotation == f.rotation
                && p.mode_coupling == f.mode_coupling
                && p.pmd == f.pmd
        })
    }
}

/// Profile α of the default fiber: the OM4 preset.
pub const OM4_DEFAULT_ALPHA: f64 = 2.0777;

/// The default fiber is the OM4 preset (minimum spec, 100 m).
impl Default for FiberConfig {
    fn default() -> Self {
        MmfType::Om4.config()
    }
}

/// PIN photodiode + TIA receiver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RxConfig {
    /// Responsivity \[A/W\].
    pub responsivity: f64,
    /// Detector radius \[m\]; `None` collects all guided power.
    pub detector_radius: Option<f64>,
    /// TIA input-referred noise current density \[A/√Hz\].
    pub noise_density: f64,
    /// Transimpedance \[Ω\].
    pub transimpedance: f64,
    /// −3 dB frequency of the Bessel–Thomson filter relative to the baud rate.
    pub bt_f3db_rel: f64,
    /// Enable the receive filter (disable only for validation).
    pub filter_enabled: bool,
    pub thermal_noise: bool,
    pub shot_noise: bool,
    pub rin_noise: bool,
    /// Taps of the receiver FFE after the receive filter (T-spaced, adapted by constrained
    /// MMSE, `docs/model/ffe.md`); 0 = no equalizer. Default 5, as in the 802.3 reference
    /// receiver for TDECQ.
    pub ffe_taps: usize,
}

impl Default for RxConfig {
    fn default() -> Self {
        Self {
            responsivity: 0.5,
            detector_radius: None,
            noise_density: 15e-12,
            transimpedance: 1000.0,
            bt_f3db_rel: 0.5,
            filter_enabled: true,
            thermal_noise: true,
            shot_noise: true,
            rin_noise: true,
            ffe_taps: 5,
        }
    }
}

/// Complete link configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkConfig {
    pub tx: TxConfig,
    pub vcsel: VcselConfig,
    pub launch: LaunchConfig,
    pub fiber: FiberConfig,
    pub rx: RxConfig,
    /// Seed for all noise sources.
    pub seed: u64,
}
