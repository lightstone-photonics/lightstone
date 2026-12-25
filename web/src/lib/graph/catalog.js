import { CH_COLORS } from '../colormap.js';
// Component catalog of the graph editor: palette groups, labels, model docs, parameter
// sliders (paths into node params, SI values; display = SI / scale) and result summaries.

export const GROUPS = [
  { name: 'Sources', kinds: ['prbs13q'] },
  { name: 'Transmitter', kinds: ['driver', 'vcsel', 'eml'] },
  { name: 'Fiber', kinds: ['mmf', 'smf', 'fmf', 'custom_fiber'] },
  { name: 'Optical', kinds: ['connector', 'fiber_launch', 'attenuator', 'optical_isolator', 'splitter', 'combiner', 'probe'] },
  { name: 'WDM', kinds: ['wdm_mux', 'wdm_demux', 'bandpass_filter'] },
  { name: 'Mode groups', kinds: ['mode_mux', 'mode_demux'] },
  { name: 'Amplifier', kinds: ['edfa', 'erbium_fiber', 'pump_laser'] },
  { name: 'Coherent', kinds: ['qam_source', 'coherent_transmitter', 'coherent_receiver', 'laser', 'iq_dac', 'iq_modulator', 'bias_controller', 'coherent_frontend', 'coherent_dsp'] },
  { name: 'Polarization', kinds: ['polarizer', 'waveplate', 'polarization_controller', 'pbs', 'pbc'] },
  { name: 'Receiver', kinds: ['pin', 'tia', 'bessel_thomson', 'ffe', 'receiver_output'] },
  { name: 'Analysis', kinds: ['pam4_analyzer', 'eye_diagram', 'tdecq', 'power_meter', 'camera', 'poincare_analyzer', 'optical_spectrum_analyzer', 'electrical_spectrum_analyzer'] },
  { name: 'Custom', kinds: ['rust_example'] },
];

export const LABEL = {
  prbs13q: 'PRBS pattern',
  driver: 'Driver',
  vcsel: 'VCSEL',
  eml: 'EML (1310 nm laser)',
  connector: 'Connector',
  fiber_launch: 'Fiber launch system',
  mmf: 'Multimode fiber',
  smf: 'Single-mode fiber',
  custom_fiber: 'Custom fiber',
  attenuator: 'Attenuator',
  optical_isolator: 'Optical isolator',
  bias_controller: 'Bias controller (IQ modulator)',
  splitter: 'Splitter',
  combiner: 'Combiner',
  probe: 'Probe',
  pin: 'PIN photodiode',
  tia: 'TIA',
  bessel_thomson: 'Bessel–Thomson filter',
  ffe: 'FFE equalizer',
  receiver_output: 'Receiver output',
  pam4_analyzer: 'PAM-4 / NRZ analyzer',
  eye_diagram: 'Eye diagram',
  tdecq: 'TDECQ',
  power_meter: 'Power meter',
  camera: 'Camera (beam profiler)',
  bandpass_filter: 'Optical bandpass filter',
  wdm_mux: 'WDM multiplexer',
  fmf: 'Few-mode fiber',
  edfa: 'Erbium-doped fiber amplifier',
  qam_source: 'QAM symbol source',
  coherent_transmitter: 'Coherent transmitter (IQ modulator)',
  coherent_receiver: 'Coherent receiver with DSP',
  laser: 'Narrow-linewidth laser',
  iq_dac: 'IQ DAC and driver',
  iq_modulator: 'IQ modulator (nested MZM)',
  coherent_frontend: 'Coherent front end (90° hybrid)',
  coherent_dsp: 'Coherent DSP',
  erbium_fiber: 'Erbium-doped fiber',
  pump_laser: 'Pump laser',
  mode_mux: 'Mode-group multiplexer',
  mode_demux: 'Mode-group demultiplexer',
  wdm_demux: 'WDM demultiplexer',
  optical_spectrum_analyzer: 'Optical spectrum analyzer',
  electrical_spectrum_analyzer: 'Electrical spectrum analyzer',
  rust_example: 'Example (Rust): gain & delay',
  polarizer: 'Polarizer',
  waveplate: 'Waveplate',
  polarization_controller: 'Polarization controller (paddles)',
  pbs: 'Polarization beam splitter',
  pbc: 'Polarization beam combiner',
  poincare_analyzer: 'Poincaré analyzer',
};

/** Shorter names in the palette, where the group heading already says what they are. */
export const PALETTE_LABEL = {
  fiber_launch: 'Fiber launch (lens + stage)', camera: 'Camera (CMOS / InGaAs)', mmf: 'Multimode', smf: 'Single-mode', fmf: 'Few-mode', custom_fiber: 'Custom', mode_mux: 'Multiplexer (photonic lantern)', mode_demux: 'Demultiplexer', edfa: 'EDFA (single- or few-mode)', erbium_fiber: 'Doped fiber (no pump)', pump_laser: 'Pump laser (980/1480 nm)', qam_source: 'QAM symbols (QPSK, 16-QAM)', coherent_transmitter: 'IQ transmitter (all in one)', coherent_receiver: 'Receiver + DSP (all in one)', laser: 'Laser (CW, LO)', iq_dac: 'IQ DAC', iq_modulator: 'IQ modulator', bias_controller: 'Bias controller (auto-bias)', coherent_frontend: 'Front end (hybrid + photodiodes)', coherent_dsp: 'DSP (constellation)', eml: 'EML', wdm_mux: 'Multiplexer', wdm_demux: 'Demultiplexer', bandpass_filter: 'Bandpass filter',
  optical_spectrum_analyzer: 'Optical spectrum', electrical_spectrum_analyzer: 'Electrical spectrum',
  rust_example: 'Rust example (gain & delay)',
  pbs: 'Beam splitter (PBS)', pbc: 'Beam combiner (PBC)', poincare_analyzer: 'Poincaré sphere',
};

/** Short id prefix for new nodes. */
export const PREFIX = {
  prbs13q: 'src', driver: 'drv', vcsel: 'vcsel', eml: 'eml', connector: 'con', fiber_launch: 'fl', mmf: 'fib', smf: 'fib', custom_fiber: 'fib', attenuator: 'att',
  splitter: 'spl', combiner: 'cmb', probe: 'prb', pin: 'pin', tia: 'tia', bessel_thomson: 'rxf',
  ffe: 'ffe', receiver_output: 'rx', pam4_analyzer: 'ana', eye_diagram: 'eye', tdecq: 'tq', power_meter: 'pm', camera: 'cam',
  bandpass_filter: 'bpf', wdm_mux: 'mux', wdm_demux: 'dmx', fmf: 'fmf', mode_mux: 'mgm', mode_demux: 'mgd', edfa: 'amp', erbium_fiber: 'edf', pump_laser: 'pump', qam_source: 'qam', coherent_transmitter: 'ctx', coherent_receiver: 'crx', laser: 'las', iq_dac: 'dac', iq_modulator: 'iqm', bias_controller: 'bias', optical_isolator: 'iso', coherent_frontend: 'fe', coherent_dsp: 'dsp', optical_spectrum_analyzer: 'osa', electrical_spectrum_analyzer: 'esa',
  rust_example: 'ex',
  polarizer: 'pol', waveplate: 'wp', polarization_controller: 'fpc', pbs: 'pbs', pbc: 'pbc', poincare_analyzer: 'poi',
};

/** Model document (docs/model/<id>.md) of each kind: one doc per component (docs/architecture.md, 5.1). */
export const DOC = {
  prbs13q: 'prbs-pattern', driver: 'driver', vcsel: 'vcsel', eml: 'eml', connector: 'connector', fiber_launch: 'fiber-launch', mmf: 'mmf', smf: 'smf', custom_fiber: 'custom-fiber',
  attenuator: 'attenuator', splitter: 'splitter', combiner: 'combiner', probe: 'probe', power_meter: 'power-meter', camera: 'camera',
  pin: 'pin', tia: 'tia', bessel_thomson: 'bessel-thomson', ffe: 'ffe', receiver_output: 'receiver-output',
  pam4_analyzer: 'pam4-analysis', eye_diagram: 'eye-diagram', tdecq: 'tdecq',
  bandpass_filter: 'bandpass-filter', wdm_mux: 'wdm-mux', wdm_demux: 'wdm-demux', fmf: 'fmf', mode_mux: 'mode-mux', mode_demux: 'mode-demux', edfa: 'edfa', erbium_fiber: 'erbium-fiber', pump_laser: 'pump-laser', qam_source: 'qam-source', coherent_transmitter: 'coherent-transmitter', coherent_receiver: 'coherent-receiver',
  laser: 'laser', iq_dac: 'iq-dac', iq_modulator: 'iq-modulator', bias_controller: 'bias-controller', optical_isolator: 'optical-isolator', coherent_frontend: 'coherent-frontend', coherent_dsp: 'coherent-dsp',
  optical_spectrum_analyzer: 'optical-spectrum-analyzer', electrical_spectrum_analyzer: 'electrical-spectrum-analyzer',
  rust_example: 'rust-example',
  polarizer: 'polarizer', waveplate: 'waveplate', polarization_controller: 'polarization-controller', pbs: 'pbs', pbc: 'pbc', poincare_analyzer: 'poincare-analyzer',
};

/** Signal type of a port type string ('data', 'electrical', 'electrical (current)', 'optical'). */
export const domain = (ty) => (ty.startsWith('electrical') ? 'electrical' : ty);

/** Can an output of type `from` drive an input of type `to`? (mirrors PortType::connects_to) */
export function connects(from, to) {
  if (domain(from) !== domain(to)) return false;
  if (domain(from) !== 'electrical') return true;
  const q = (t) => (t === 'electrical' ? null : t.slice('electrical ('.length, -1));
  const [a, b] = [q(from), q(to)];
  return b === null || (a !== null && a === b);
}

// `def`: value shown when the parameter is absent (the engine omits some defaults, e.g. the driver's rlm).
const s = (path, label, unit, min, max, step, digits, scale, def) => ({ path, label, unit, min, max, step, digits, scale, def });

export const SPECS = {
  driver: [
    s('rj_rms', 'Random jitter (RMS)', 'ps', 0, 2, 0.01, 2, 1e-12),
    s('dcd', 'Duty-cycle distortion (p-p)', 'ps', 0, 20, 0.1, 1, 1e-12),
    s('sj_amplitude', 'Sinusoidal jitter (peak)', 'ps', 0, 20, 0.1, 1, 1e-12),
    s('sj_frequency', 'SJ frequency', 'MHz', 1, 2000, 1, 0, 1e6),
    s('cdr_corner', 'Clock recovery corner', 'MHz', 0, 20, 0.1, 1, 1e6),
    s('rlm', 'Level mismatch R_LM (PAM-4)', '', 0.6, 1, 0.005, 3, undefined, 1),
  ],
  rust_example: [
    s('gain', 'Gain g', '', 0, 2, 0.01, 2),
    s('delay', 'Delay τ', 'ps', 0, 20, 0.1, 1, 1e-12),
  ],
  tdecq: [
    s('ffe_taps', 'Reference FFE taps (1 = none)', '', 1, 15, 2, 0),
    s('threshold_adjust', 'Threshold adjustment (± of OMA)', '%', 0, 5, 0.1, 1, 0.01),
  ],
  pam4_analyzer: [s('clock_rj_rms_ui', 'Receiver clock jitter (RMS)', 'mUI', 0, 50, 0.5, 1, 1e-3)],
  vcsel: [
    s('p_avg_dbm', 'Average power', 'dBm', -8, 4, 0.1, 1),
    s('er_db', 'Extinction ratio', 'dB', 2, 8, 0.1, 1),
    s('vcsel.resonance_freq', 'Resonance f_r', 'GHz', 12, 40, 0.5, 1, 1e9),
    s('vcsel.damping', 'Damping ζ', '', 0.3, 1.5, 0.01, 2),
    s('vcsel.rin_db_hz', 'RIN', 'dB/Hz', -155, -125, 1, 0),
    s('vcsel.spectral_width_rms', 'Spectral width (RMS)', 'nm', 0, 0.65, 0.01, 2, 1e-9),
    s('vcsel.wavelength', 'Wavelength', 'nm', 840, 950, 1, 0, 1e-9),
    s('beam_radius', 'VCSEL mode waist w', 'µm', 2, 10, 0.1, 1, 1e-6),
  ],
  eml: [
    s('p_avg_dbm', 'Average power', 'dBm', -8, 6, 0.1, 1),
    s('er_db', 'Extinction ratio', 'dB', 3, 10, 0.1, 1),
    s('eml.bandwidth', 'Modulator bandwidth', 'GHz', 15, 80, 0.5, 1, 1e9),
    s('eml.chirp_alpha', 'Chirp α', '', -2, 3, 0.05, 2),
    s('eml.rin_db_hz', 'RIN', 'dB/Hz', -160, -130, 1, 0),
    s('eml.wavelength', 'Wavelength', 'nm', 1260, 1625, 0.5, 1, 1e-9),
    s('eml.linewidth', 'Linewidth', 'MHz', 0, 20, 0.1, 1, 1e6),
    s('beam_radius', 'Beam waist w', 'µm', 2, 8, 0.1, 1, 1e-6),
  ],
  smf: [
    s('length', 'Span length', 'km', 0, 120, 0.01, 2, 1e3),
    s('attenuation_db_per_km', 'Attenuation', 'dB/km', 0, 1, 0.01, 2),
    s('extra_loss_db', 'Extra loss', 'dB', 0, 10, 0.1, 1),
    s('dispersion.zero_dispersion_wavelength', 'Zero-dispersion λ₀', 'nm', 1290, 1330, 0.5, 1, 1e-9),
    s('dispersion.dispersion_slope', 'Dispersion slope S₀', 'ps/(nm²·km)', 0.07, 0.1, 0.001, 3, 1e3),
  ],
  connector: [
    s('offset', 'Radial offset', 'µm', 0, 25, 0.25, 2, 1e-6),
    s('tilt', 'Tilt', 'mrad', 0, 150, 1, 0, 1e-3),
    s('loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2),
  ],
  // A multimode preset (mmf) shows the same sliders; changing anything but length, attenuation
  // (≤ 3.5 dB/km) and extra loss converts it to a custom fiber (FIBER_PHYSICS).
  custom_fiber: [
    s('length', 'Span length', 'm', 0, 400, 1, 0),
    s('attenuation_db_per_km', 'Attenuation', 'dB/km', 0, 5, 0.1, 1),
    s('extra_loss_db', 'Extra loss', 'dB', 0, 3, 0.1, 1),
    s('profile.alpha', 'Profile α', '', 1.9, 2.2, 0.0005, 4),
    s('core_radius', 'Core radius', 'µm', 2, 50, 0.25, 2, 1e-6),
    s('na', 'NA (at 850 nm)', '', 0.08, 0.3, 0.005, 3),
    s('grid_points_per_radius', 'Solver grid / radius', '', 300, 1200, 100, 0),
    s('domain_factor', 'Solver domain', '× a', 1.5, 3, 0.1, 1),
  ],
  attenuator: [s('loss_db', 'Attenuation', 'dB', 0, 20, 0.1, 1)],
  camera: [
    s('magnification', 'Objective magnification', '×', 1, 40, 0.5, 1, undefined, 8),
    s('pixel_pitch', 'Pixel pitch', 'µm', 1.5, 30, 0.1, 1, 1e-6, 5),
    s('nd_db', 'ND filter', 'dB', 0, 60, 0.5, 1, undefined, 0),
    s('read_noise', 'Read noise', 'e⁻', 0, 50, 0.5, 1, undefined, 5),
    s('seed', 'Fiber realization (speckle)', '', 1, 50, 1, 0, undefined, 1),
    s('frames', 'Speckle movie: frames (1: still image)', '', 1, 48, 1, 0, undefined, 1),
    s('strain', 'Movie: fiber strain (stretch or touch)', 'µε', 0, 500, 1, 0, 1e-6, 0),
    s('sweep_hz', 'Movie: laser frequency sweep', 'GHz', 0, 500, 1, 0, 1e9, 0),
  ],
  fiber_launch: [
    s('x', 'Stage X', 'µm', -10, 10, 0.05, 2, 1e-6, 0),
    s('y', 'Stage Y', 'µm', -10, 10, 0.05, 2, 1e-6, 0),
    s('z', 'Stage Z (behind the focus)', 'µm', -300, 300, 1, 0, 1e-6, 0),
    s('tilt_x', 'Tilt X', 'mrad', -60, 60, 0.5, 1, 1e-3, 0),
    s('tilt_y', 'Tilt Y', 'mrad', -60, 60, 0.5, 1, 1e-3, 0),
    s('focal_length', 'Lens focal length', 'mm', 2, 40, 0.1, 1, 1e-3, 11),
    s('beam_diameter', 'Input beam diameter (1/e²)', 'mm', 0.3, 6, 0.05, 2, 1e-3, 2),
    s('insertion_loss_db', 'Lens loss', 'dB', 0, 2, 0.05, 2, undefined, 0.2),
  ],
  optical_isolator: [
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2, undefined, 0.5),
    s('isolation_db', 'Isolation (backward)', 'dB', 10, 60, 1, 0, undefined, 30),
  ],
  polarizer: [
    s('angle', 'Transmission axis', '°', -90, 90, 0.5, 1, Math.PI / 180),
    s('extinction_db', 'Extinction ratio', 'dB', 10, 60, 1, 0, undefined, 40),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2),
  ],
  waveplate: [
    s('retardance', 'Retardance', 'waves', 0, 1, 0.01, 2, undefined, 0.5),
    s('angle', 'Slow axis', '°', -90, 90, 0.5, 1, Math.PI / 180),
  ],
  // Paddle controller: three paddles (the editor shows three; more or fewer via JSON).
  polarization_controller: [
    s('angles.0', 'Paddle 1 angle', '°', -90, 90, 0.5, 1, Math.PI / 180, 0),
    s('angles.1', 'Paddle 2 angle', '°', -90, 90, 0.5, 1, Math.PI / 180, 0),
    s('angles.2', 'Paddle 3 angle', '°', -90, 90, 0.5, 1, Math.PI / 180, 0),
    s('loops.0', 'Paddle 1 loops', '', 0, 12, 1, 0, undefined, 3),
    s('loops.1', 'Paddle 2 loops', '', 0, 12, 1, 0, undefined, 6),
    s('loops.2', 'Paddle 3 loops', '', 0, 12, 1, 0, undefined, 3),
    s('loop_diameter', 'Loop diameter', 'mm', 10, 80, 1, 0, 1e-3, 56),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2),
  ],
  pbs: [
    s('angle', 'x axis', '°', -90, 90, 0.5, 1, Math.PI / 180),
    s('extinction_db', 'Extinction ratio', 'dB', 10, 60, 1, 0, undefined, 40),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2),
  ],
  poincare_analyzer: [s('symbols', 'Trajectory length', 'symbols', 8, 1024, 8, 0, undefined, 64)],
  splitter: [s('excess_loss_db', 'Excess loss', 'dB', 0, 3, 0.05, 2)],
  combiner: [s('excess_loss_db', 'Excess loss', 'dB', 0, 3, 0.05, 2)],
  probe: [
    s('tap_ratio', 'Tap ratio (realistic)', '', 0, 0.5, 0.01, 2),
    s('insertion_loss_db', 'Insertion loss (realistic)', 'dB', 0, 2, 0.05, 2),
  ],
  pin: [
    s('responsivity', 'Responsivity', 'A/W', 0.3, 1.0, 0.01, 2),
    s('responsivity_wavelength', 'at wavelength', 'nm', 800, 1600, 1, 0, 1e-9, 850e-9),
  ],
  tia: [
    s('transimpedance', 'Transimpedance Z', 'Ω', 200, 3000, 10, 0),
    s('noise_density', 'Noise density', 'pA/√Hz', 5, 200, 0.5, 1, 1e-12),
  ],
  bessel_thomson: [s('f3db_rel', 'Bandwidth', '× baud', 0.3, 1.0, 0.01, 2)],
  ffe: [s('n_taps', 'Taps', '', 1, 15, 1, 0)],
  eye_diagram: [],
  bandpass_filter: [
    s('center', 'Centre wavelength', 'nm', 820, 1625, 0.5, 1, 1e-9),
    s('width', 'Width (−3 dB)', 'nm', 1, 60, 0.5, 1, 1e-9),
    s('order', 'Edge steepness (order)', '', 1, 8, 1, 0),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 5, 0.05, 2),
    s('isolation_db', 'Isolation', 'dB', 5, 60, 0.5, 1),
  ],
  wdm_mux: [
    s('width', 'Passband width (−3 dB)', 'nm', 4, 30, 0.5, 1, 1e-9),
    s('order', 'Edge steepness (order)', '', 1, 8, 1, 0),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 5, 0.05, 2),
    s('isolation_db', 'Isolation (crosstalk floor)', 'dB', 5, 60, 0.5, 1),
  ],
  fmf: [
    s('length', 'Span length', 'km', 0, 40, 0.01, 2, 1e3),
    s('attenuation_db_per_km', 'Attenuation', 'dB/km', 0, 1, 0.01, 2),
    s('extra_loss_db', 'Extra loss', 'dB', 0, 10, 0.1, 1),
    s('crosstalk_db_per_km', 'Group coupling (per km, each neighbour)', 'dB/km', -60, -10, 0.5, 1, undefined, -60),
  ],
  edfa: [
    s('pump_power', 'Pump power', 'mW', 0, 3000, 5, 0, 1e-3, 100),
    s('pump_wavelength', 'Pump wavelength', 'nm', 965, 1495, 0.5, 1, 1e-9, 980),
    s('pump_group', 'Pump mode group (1 = LP01)', '', 1, 4, 1, 0, undefined, 1),
    s('length', 'Doped fiber length', 'm', 1, 40, 0.1, 1, undefined, 10),
    s('er_density', 'Er³⁺ density', '10²⁴ m⁻³', 0.1, 10, 0.05, 2, 1e24, 3),
    s('doping_radius', 'Doping radius (× core)', '', 0.1, 1.5, 0.01, 2, undefined, 1),
    s('doping_inner_radius', 'Doping inner radius (× core, ring)', '', 0, 0.9, 0.01, 2, undefined, 0),
    s('filter_bandwidth', 'Output filter bandwidth', 'GHz', 10, 1000, 5, 0, 1e9, 125),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 3, 0.05, 2, undefined, 1),
  ],
  coherent_transmitter: [
    s('p_avg_dbm', 'Average power', 'dBm', -10, 10, 0.1, 1, undefined, 0),
    s('wavelength', 'Wavelength', 'nm', 1500, 1625, 0.01, 2, 1e-9, 1550),
    s('linewidth', 'Laser linewidth', 'kHz', 0, 10000, 10, 0, 1e3, 100),
    s('bandwidth', 'Driver/modulator bandwidth', 'GHz', 5, 100, 0.5, 1, 1e9, 25),
    s('drive_swing', 'Drive swing (Vpp/2Vπ, 0 = linear)', '', 0, 1.5, 0.01, 2, undefined, 0.3),
    s('rolloff', 'RRC roll-off', '', 0, 1, 0.01, 2, undefined, 0.1),
    s('bias_error_i', 'Bias error I', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
    s('bias_error_q', 'Bias error Q', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
    s('bias_error_quad', 'Quadrature error', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
  ],
  coherent_receiver: [
    s('lo_power_dbm', 'LO power', 'dBm', -5, 20, 0.1, 1, undefined, 13),
    s('lo_wavelength', 'LO wavelength', 'nm', 1500, 1625, 0.01, 2, 1e-9, 1550),
    s('lo_frequency_offset', 'LO frequency offset', 'MHz', -4000, 4000, 10, 0, 1e6, 0),
    s('lo_linewidth', 'LO linewidth', 'kHz', 0, 10000, 10, 0, 1e3, 100),
    s('responsivity', 'Responsivity', 'A/W', 0.3, 1.2, 0.01, 2, undefined, 0.9),
    s('rolloff', 'Matched filter roll-off', '', 0, 1, 0.01, 2, undefined, 0.1),
    s('noise_density', 'Thermal noise (per quadrature)', 'pA/√Hz', 0, 100, 0.5, 1, 1e-12, 15),
    s('cpr_window', 'Phase recovery window', 'symbols', 1, 256, 1, 0, undefined, 32),
    s('ffe_taps', 'Equalizer taps', '', 1, 31, 2, 0, undefined, 7),
  ],
  laser: [
    s('power_dbm', 'Power', 'dBm', -10, 20, 0.1, 1, undefined, 13),
    s('wavelength', 'Wavelength', 'nm', 1500, 1625, 0.01, 2, 1e-9, 1550),
    s('frequency_offset', 'Frequency offset', 'MHz', -4000, 4000, 10, 0, 1e6, 0),
    s('linewidth', 'Linewidth', 'kHz', 0, 10000, 10, 0, 1e3, 100),
  ],
  iq_dac: [
    s('v_pp', 'Drive voltage (peak to peak)', 'V', 0, 6, 0.05, 2, undefined, 1.8),
    s('bandwidth', 'DAC/driver bandwidth', 'GHz', 5, 100, 0.5, 1, 1e9, 25),
    s('rolloff', 'RRC roll-off', '', 0, 1, 0.01, 2, undefined, 0.1),
  ],
  iq_modulator: [
    s('v_pi', 'Half-wave voltage Vπ', 'V', 0.5, 8, 0.05, 2, undefined, 3),
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 15, 0.1, 1, undefined, 5),
    s('bias_error_i', 'Bias error I', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
    s('bias_error_q', 'Bias error Q', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
    s('bias_error_quad', 'Quadrature error', '× Vπ', -0.5, 0.5, 0.005, 3, undefined, 0),
  ],
  bias_controller: [
    s('lock_residual_v', 'Lock residual (locked)', 'mV', 0, 200, 1, 0, 1e-3, 10),
    s('drift_i_v', 'Drift I (unlocked)', 'V', -2, 2, 0.01, 2, undefined, 0.3),
    s('drift_q_v', 'Drift Q (unlocked)', 'V', -2, 2, 0.01, 2, undefined, -0.24),
    s('drift_quad_v', 'Drift quadrature (unlocked)', 'V', -2, 2, 0.01, 2, undefined, 0.45),
  ],
  coherent_frontend: [
    s('responsivity', 'Responsivity', 'A/W', 0.3, 1.2, 0.01, 2, undefined, 0.9),
    s('noise_density', 'Thermal noise (per quadrature)', 'pA/√Hz', 0, 100, 0.5, 1, 1e-12, 15),
  ],
  coherent_dsp: [
    s('rolloff', 'Matched filter roll-off', '', 0, 1, 0.01, 2, undefined, 0.1),
    s('cpr_window', 'Phase recovery window', 'symbols', 1, 256, 1, 0, undefined, 32),
    s('ffe_taps', 'Equalizer taps', '', 1, 31, 2, 0, undefined, 7),
  ],
  pump_laser: [
    s('power', 'Pump power', 'mW', 0, 5000, 5, 0, 1e-3, 100),
    s('wavelength', 'Wavelength', 'nm', 965, 1495, 0.5, 1, 1e-9, 980),
    s('group', 'Launch into mode group (1 = LP01)', '', 1, 4, 1, 0, undefined, 1),
  ],
  mode_mux: [
    s('insertion_loss_db', 'Insertion loss', 'dB', 0, 5, 0.05, 2, undefined, 1),
    s('crosstalk_db', 'Crosstalk (each adjacent group)', 'dB', -40, -6, 0.5, 1, undefined, -20),
  ],
  optical_spectrum_analyzer: [
    s('start', 'Start', 'nm', 780, 1680, 1, 0, 1e-9),
    s('stop', 'Stop', 'nm', 800, 1700, 1, 0, 1e-9),
    s('rbw', 'Resolution bandwidth', 'nm', 0.02, 2, 0.01, 2, 1e-9),
  ],
  electrical_spectrum_analyzer: [
    s('stop_rel', 'Stop frequency', '× baud', 0.2, 4, 0.05, 2),
    s('points', 'Points', '', 50, 2000, 10, 0),
  ],
};
SPECS.wdm_demux = SPECS.wdm_mux;
SPECS.mode_demux = SPECS.mode_mux;
// The doped fiber: the EDFA's fiber parameters without its pump.
SPECS.erbium_fiber = SPECS.edfa.filter((x) => !x.path.startsWith('pump_')).map((x) => (x.path === 'insertion_loss_db' ? { ...x, def: 0 } : x));
SPECS.pbc = SPECS.pbs;

SPECS.mmf = SPECS.custom_fiber;

/** Multimode fiber types of the `mmf` preset (values come from the engine, fiber_presets). */
export const MMF_TYPES = ['om3', 'om4', 'om5'];
/** Parameters an `mmf` preset owns; everything else is fiber physics. */
export const MMF_KEYS = ['type', 'length', 'attenuation_db_per_km', 'extra_loss_db', 'crosstalk_db_per_km'];
/** Cabled attenuation limit of OM3/OM4/OM5 at 850 nm [dB/km]. */
export const MMF_MAX_ATTENUATION = 3.5;

/** True if setting `path` = `value` on an mmf preset changes its physics (→ custom fiber). */
export function isFiberPhysics(path, value) {
  if (path === 'attenuation_db_per_km') return value > MMF_MAX_ATTENUATION;
  return !MMF_KEYS.includes(path.split('.')[0]);
}

/** Boolean switches per kind: [parameter, label, default when the parameter is absent]. */
export const SWITCHES = {
  qam_source: [['dual_polarization', 'Dual polarization (X and Y; the coherent receiver uses a 2×2 MIMO equalizer)', false]],
  smf: [['nonlinear', 'Kerr nonlinearity (self-phase modulation; Field level)', false]],
  vcsel: [['rin_enabled', 'RIN noise', true]],
  eml: [['rin_enabled', 'RIN noise', true]],
  probe: [['realistic', 'Realistic tap (ratio and insertion loss)']],
  pin: [['shot_noise', 'Shot noise', true]],
  tia: [['thermal_noise', 'Thermal noise', true]],
  bessel_thomson: [['enabled', 'Filter enabled', true]],
  ffe: [['noise_aware', 'Noise-aware adaptation', true]],
  edfa: [['cladding_pump', 'Cladding pump (uniform over the cladding)', false], ['ase', 'ASE (spontaneous emission noise)', true]],
  erbium_fiber: [['forward_pump', 'Forward pump port (pump light entering with the signals)', true], ['backward_pump', 'Backward pump port (pump light entering at the output end)', false], ['ase', 'ASE (spontaneous emission noise)', true]],
  camera: [['polarizer', 'Polarizer in front of the camera', false]],
  pump_laser: [['cladding', 'Cladding pump (multimode diode into the inner cladding)', false]],
  iq_modulator: [['bias_ports', 'Bias ports (bias_i, bias_q, bias_quad from a bias controller)', false]],
  bias_controller: [['locked', 'Locked (closed loop; off: the drift stays)', true]],
  coherent_frontend: [['shot_noise', 'LO shot noise', true], ['thermal_noise', 'Thermal noise', true]],
  coherent_dsp: [['matched_filter', 'Matched RRC filter (else Bessel–Thomson)', true], ['frequency_recovery', 'Frequency-offset recovery', true]],
  coherent_receiver: [['matched_filter', 'Matched RRC filter (else Bessel–Thomson)', true], ['frequency_recovery', 'Frequency-offset recovery', true], ['shot_noise', 'LO shot noise', true], ['thermal_noise', 'Thermal noise', true]],
};

const fmt = (v, d = 2) => (v === null || v === undefined || !isFinite(v) ? '—' : Number(v).toFixed(d));

/** Retardance in waves of one paddle of a fiber polarization controller at `lambda` [m]:
 *  Γ = π·a·N·d²/(λ·D) (eq:pc-bend, docs/model/polarization-controller.md; as polarization.rs). */
export function paddleRetardance(loops, params = {}, lambda = 1310e-9) {
  const a = params.bend_coefficient ?? 0.133, d = params.cladding_diameter ?? 125e-6, D = params.loop_diameter ?? 0.056;
  return (Math.PI * a * loops * d * d) / (lambda * D);
}
const exp = (v) => (v === null || v === undefined ? '—' : v === 0 ? '0' : Number(v).toExponential(1));
const dbm = (w) => (w > 0 ? `${(10 * Math.log10(w / 1e-3)).toFixed(2)} dBm` : '—');
const mhzkm = (v) => (v ? `${(v / 1e9).toFixed(0)} MHz·km` : '—');
const nm = (v, d = 1) => (v === null || v === undefined ? '—' : `${(v * 1e9).toFixed(d)} nm`);

/** Channel plan of a WDM node as text, e.g. "4 ch · 850…940 nm". */
export function channelText(channels) {
  const c = channels ?? [850e-9, 880e-9, 910e-9, 940e-9];
  if (!c.length) return 'no channels';
  return `${c.length} ch · ${(c[0] * 1e9).toFixed(0)}${c.length > 1 ? `…${(c.at(-1) * 1e9).toFixed(0)}` : ''} nm`;
}

/** Value with an SI prefix, e.g. si(3.2e-4, 'A') = "320 µA". */
export function si(v, unit = '', digits = 3) {
  if (v === null || v === undefined || !isFinite(v)) return '—';
  if (v === 0) return `0${unit ? ' ' + unit : ''}`;
  if (!unit) return Math.abs(v) < 1e-3 || Math.abs(v) >= 1e4 ? v.toExponential(digits - 1) : String(+v.toPrecision(digits));
  const p = [[1e9, 'G'], [1e6, 'M'], [1e3, 'k'], [1, ''], [1e-3, 'm'], [1e-6, 'µ'], [1e-9, 'n'], [1e-12, 'p'], [1e-15, 'f']];
  const [s, pre] = p.find(([s]) => Math.abs(v) >= s * 0.9995) ?? p.at(-1);
  return `${+(v / s).toPrecision(digits)} ${pre}${unit}`.trim();
}

const QUANTITY_UNIT = { current: 'A', voltage: 'V', dimensionless: '' };

/**
 * Port summary of a run (results `ports` section) as short text:
 * optical "−1.23 dBm"; electrical "mean 1.2 mV · swing 40 mV · noise 1.1 mV rms";
 * data "8191 symbols".
 */
/**
 * Plain-language signal type of a port type string ('optical', 'data', 'electrical',
 * 'electrical (voltage)', …): { domain, label, detail }.
 */
export function portKind(ty) {
  const q = ty.startsWith('electrical (') ? ty.slice('electrical ('.length, -1) : null;
  if (ty === 'optical') return { domain: 'optical', label: 'Optical', detail: 'optical power, per fiber mode [W]' };
  if (ty === 'data') return { domain: 'data', label: 'Data', detail: 'symbol stream (PAM-4 or NRZ), no noise' };
  const QD = { voltage: 'voltage [V]', current: 'current [A]', dimensionless: 'drive signal (dimensionless)' };
  return { domain: 'electrical', label: 'Electrical', detail: q ? QD[q] ?? q : 'any: voltage, current or drive' };
}

export function portText(s) {
  if (!s) return '';
  switch (s.type) {
    case 'optical':
      return dbm(s.average_power);
    case 'electrical': {
      const u = QUANTITY_UNIT[s.quantity] ?? '';
      return `mean ${si(s.mean, u)} · swing ${si(s.swing, u)} · noise ${si(s.noise_rms, u)} rms${s.gaussian_exact ? '' : ' (non-Gaussian)'}`;
    }
    case 'data':
      return `${s.symbols} symbols`;
    default:
      return '';
  }
}

/** Configured transmitter jitter of a driver, e.g. "RJ 0.3 ps · DCD 2 ps · SJ 5 ps @ 100 MHz". */
export function jitterText(p) {
  if (!p) return '';
  const ps = (v) => `${+(v * 1e12).toPrecision(3)} ps`;
  const parts = [];
  if (p.rj_rms > 0) parts.push(`RJ ${ps(p.rj_rms)}`);
  if (p.dcd > 0) parts.push(`DCD ${ps(p.dcd)}`);
  if (p.sj_amplitude > 0) parts.push(`SJ ${ps(p.sj_amplitude)} @ ${si(p.sj_frequency ?? 100e6, 'Hz')}`);
  return parts.length ? parts.join(' · ') : 'no jitter';
}

/**
 * SER and BER of an analyzer report as text. A 0 is shown as what it means: below the
 * method's floor (semi-analytic: 2·Q(9) ≈ 2e-19; counted: 1/N), or exactly 0 without noise.
 */
export function errorRates(r) {
  if (!r || r.ser === null || r.ser === undefined) return { ser: '—', ber: '—' };
  const counted = r.ser_method === 'monte_carlo';
  if (r.ser > 0) return { ser: exp(r.ser) + (counted ? ' (counted)' : ''), ber: exp(r.ber) };
  if (!counted && r.noise_rms === 0) return { ser: '0 (no noise)', ber: '0 (no noise)' };
  const floor = r.ser_floor ?? (counted ? r.ser_resolution : null);
  if (!floor) return { ser: '0', ber: '0' };
  // NRZ: BER = SER; PAM-4: BER ≈ SER/2.
  const ber = r.level_mean?.length === 2 ? floor : floor / 2;
  return { ser: `< ${exp(floor)}${counted ? ' (counted)' : ''}`, ber: `< ${exp(ber)}` };
}

/**
 * Pre-FEC BER limit of 100G-per-lane PAM-4 Ethernet: links run RS(544,514) "KP4" FEC, and
 * the PMDs are specified for BER ≤ 2.4 × 10⁻⁴ before it (IEEE 802.3, e.g. Clauses 138, 167).
 */
export const KP4_BER_LIMIT = 2.4e-4;

/** Margin of a PAM-4 analyzer result to the KP4 limit: `{ ok, text }`, or null for NRZ. */
export function fecMargin(r) {
  if (!r || r.level_mean?.length !== 4 || r.ber === null || r.ber === undefined) return null;
  const counted = r.ser_method === 'monte_carlo';
  const floor = r.ser_floor ?? (counted ? r.ser_resolution : null);
  const ber = r.ber > 0 ? r.ber : floor ? floor / 2 : 0;
  if (ber === 0) return { ok: true, text: 'OK (no errors)' };
  const m = KP4_BER_LIMIT / ber;
  const f = (x) => (x >= 100 ? x.toExponential(0).replace('e+', 'e') : x.toFixed(x >= 10 ? 0 : 1));
  if (m >= 1) return { ok: true, text: `OK ×${f(m)}${r.ber > 0 ? '' : '+'}` };
  return { ok: false, text: `FAIL ×${f(1 / m)} over` };
}

/**
 * Instrument display for measuring nodes (shown like the readout of a real instrument):
 * { main: { label, value, unit }, rows: [[label, value]] }, or null for other kinds or
 * before the first run.
 */
export function display(kind, params, r) {
  if (!r) return null;
  switch (kind) {
    case 'poincare_analyzer':
      return {
        main: { label: 'DOP', value: fmt(r.dop, 3), unit: '' },
        rows: [
          ['s₁ s₂ s₃', (r.stokes ?? []).map((x) => fmt(x, 2)).join(' ')],
          ['Sources', String((r.contributions ?? []).length)],
          ['P', dbm(r.average_power)],
        ],
      };
    case 'camera':
      return {
        main: { label: 'D4σ', value: fmt((r.d4sigma?.[0] ?? 0) * 1e6, 1), unit: 'µm' },
        rows: [
          ['P', `${fmt(10 * Math.log10(r.power / 1e-3), 2)} dBm`],
          ['Speckle', fmt(r.speckle_contrast, 2)],
          ['Exp.', r.exposure >= 1e-3 ? `${fmt(r.exposure * 1e3, 2)} ms` : `${fmt(r.exposure * 1e6, 1)} µs`],
          ...(r.saturated_pixels ? [['Sat.', `${r.saturated_pixels} px`]] : []),
          ...(r.movie?.length ? [['Movie', `${r.movie.length + 1} fr · corr ${fmt(r.frame_correlation, 2)}`]] : []),
        ],
      };
    case 'power_meter': {
      const w = r.average_power;
      return {
        main: { label: 'AVG POWER', value: w > 0 ? (10 * Math.log10(w / 1e-3)).toFixed(2) : '—', unit: 'dBm' },
        rows: [['P', si(w, 'W')]],
      };
    }
    case 'pam4_analyzer': {
      const e = errorRates(r);
      const nrz = r.level_mean?.length === 2;
      const fec = fecMargin(r);
      return {
        main: { label: `${nrz ? 'NRZ' : 'PAM-4'} SER${nrz ? '' : ' · pre-FEC'}${r.ser_method === 'monte_carlo' ? ' (counted)' : ''}`, value: e.ser.replace(' (counted)', ''), unit: '' },
        rows: [
          ['BER', e.ber],
          ...(fec ? [['KP4 2.4e-4', fec.text]] : []),
          ['Q', fmt(r.q_min, 2)],
          ['EH', `${r.eye_height.map((x) => (x * 1e3).toFixed(0)).join('/')} mV`],
          ['EW', `${r.eye_width.map((x) => x.toFixed(2)).join('/')} UI`],
        ],
      };
    }
    case 'coherent_receiver':
    case 'coherent_dsp':
      return {
        main: { label: 'BER', value: r.ber === 0 ? '0' : r.ber.toExponential(1), unit: '' },
        rows: [
          ['SNR', `${fmt(r.snr_db, 1)} dB`],
          ['EVM', `${fmt(r.evm_percent, 1)} %`],
          ['OSNR', r.osnr_db === null || r.osnr_db === undefined ? '—' : `${fmt(r.osnr_db, 1)} dB`],
          ['Format', r.format],
        ],
      };
    case 'optical_spectrum_analyzer':
      return {
        main: { label: 'PEAK', value: fmt(r.peak?.power_dbm), unit: 'dBm' },
        rows: [
          ['λ', nm(r.peak?.wavelength, 2)],
          ['Total', `${fmt(r.total_power_dbm)} dBm`],
          ['Sources', String(r.sources?.length ?? 0)],
          ['RBW', nm(r.rbw, 2)],
        ],
      };
    case 'electrical_spectrum_analyzer':
      return {
        main: { label: 'SNR', value: fmt(r.snr_db, 1), unit: 'dB' },
        rows: [
          ['Signal', `${si(r.signal_rms, r.unit === '1' ? '' : r.unit)} rms`],
          ['Noise', `${si(r.noise_rms, r.unit === '1' ? '' : r.unit)} rms`],
          ...(r.transfer ?? []).map((t, j) => [`CH${j + 2}/CH1`, t.f3db ? `−3 dB ${si(t.f3db, 'Hz')}` : `${fmt(t.gain_lf_db, 1)} dB`]),
          ['RBW', si(r.rbw, 'Hz')],
        ],
      };
    case 'tdecq':
      return {
        main: { label: 'TDECQ', value: r.tdecq_db === null ? 'CLOSED' : fmt(r.tdecq_db), unit: r.tdecq_db === null ? '' : 'dB' },
        // The measurement chain inside the node: reference receiver → fiber emulation → equalizer.
        rows: [
          ['Ref Rx', r.ref_rx_f3db ? `BT4 ${fmt(r.ref_rx_f3db / 1e9, 1)} GHz` : 'BT4'],
          ['Fiber em.', params.fiber_emulation ? `${fmt(params.fiber_emulation / 1e9, 1)} GHz` : 'off'],
          ['EQ', r.taps.length === 1 ? 'none' : `${r.taps.length} taps · ${params.precursors ?? (r.taps.length - 1) / 2} pre${params.threshold_adjust > 0 ? ` · ±${fmt(100 * params.threshold_adjust, 0)} %` : ''}`],
          ['C_eq', `${fmt(r.ceq_db)} dB`],
          ['OMA', r.oma_outer > 0 ? `${(10 * Math.log10(r.oma_outer / 1e-3)).toFixed(2)} dBm` : '—'],
          ...(r.amplitude?.overshoot ? [['Overshoot', `${(100 * r.amplitude.overshoot[1]).toFixed(1)} %`]] : []),
        ],
      };
    default:
      return null;
  }
}

/**
 * Trace for the node thumbnail of a spectrum analyzer: { x, traces: [{ y, color }], range,
 * xlabel }, or null.
 */
export function trace(kind, r) {
  if (!r) return null;
  if (kind === 'optical_spectrum_analyzer' && r.power_dbm?.length) {
    const top = Math.ceil((r.peak.power_dbm + 2) / 10) * 10;
    return {
      x: r.wavelength,
      traces: [{ y: r.power_dbm, color: '#f08a5d' }],
      range: [top - 60, top],
      xlabel: `${(r.wavelength[0] * 1e9).toFixed(0)}–${(r.wavelength.at(-1) * 1e9).toFixed(0)} nm · 10 dB/div`,
    };
  }
  if (kind === 'electrical_spectrum_analyzer' && r.signal_db?.length) {
    // CH1 signal and noise (dim); further channels: their signal in the channel colour.
    const ch = r.channels ?? [];
    const sig = [r.signal_db, ...ch.slice(1).map((c) => c.signal_db)];
    const all = [...sig.flat(), ...r.noise_db].filter(isFinite);
    const top = Math.ceil(Math.max(...all) / 10) * 10;
    return {
      x: r.frequency,
      traces: [{ y: r.noise_db, color: CH_COLORS[0], dim: true }, ...sig.map((y, i) => ({ y, color: CH_COLORS[i] }))],
      range: [top - 80, top],
      xlabel: `0–${(r.frequency.at(-1) / 1e9).toFixed(0)} GHz · 10 dB/div · ${sig.length > 1 ? `${sig.length} ch` : 'signal / noise'}`,
    };
  }
  return null;
}

/** One-line result shown on the node. */
export function badge(kind, params, r) {
  switch (kind) {
    case 'prbs13q':
      return (params.levels ?? 4) === 2 ? 'NRZ (PRBS13)' : params.pattern === 'ssprq' ? 'PAM-4 (SSPRQ, unverified)' : params.pattern === 'prbs15q' ? 'PAM-4 (PRBS15Q)' : 'PAM-4 (PRBS13Q)';
    case 'mmf':
      return `${fmt(params.length ?? 100, 0)} m · ${(params.type ?? 'om4').toUpperCase()}${r?.emb_length ? ` · EMB ${mhzkm(r.emb_length)}` : ''}${params.crosstalk_db_per_km !== undefined && params.crosstalk_db_per_km !== null ? ` · XT ${fmt(params.crosstalk_db_per_km, 0)} dB/km` : ''}`;
    case 'smf': {
      const d = params.dispersion;
      const disp = !d ? 'D from fiber' : `λ₀ ${fmt(d.zero_dispersion_wavelength * 1e9, 0)} nm`;
      const pmd = params.pmd ? ` · PMD ${fmt(params.pmd.ps_per_sqrt_km, 2)} ps/√km` : '';
      // Kerr nonlinearity: the mean nonlinear phase of the strongest signal (eq:nlse).
      const phi = Math.max(0, ...(r?.nonlinear?.sources ?? []).map((x) => x.phi_nl_mean));
      const nl = params.nonlinear ? ` · NL${r?.nonlinear?.sources?.length ? ` φ ${fmt(phi, 2)} rad` : ''}` : '';
      return `${fmt((params.length ?? 2000) / 1e3, 2)} km · G.652 · ${disp}${pmd}${nl}`;
    }
    case 'fmf': {
      const x = params.crosstalk_db_per_km;
      return `${fmt((params.length ?? 2000) / 1e3, 2)} km · FMF · ${x === undefined || x === null ? 'no group coupling' : `${fmt(x, 1)} dB/km`}`;
    }
    case 'qam_source':
      return `${params.dual_polarization ? 'DP-' : ''}${params.format === '16qam' ? '16-QAM' : 'QPSK'}, random symbols`;
    case 'coherent_transmitter':
      return `${fmt(params.p_avg_dbm ?? 0, 1)} dBm · ${nm(params.wavelength ?? 1550e-9, 1)} · Δν ${fmt((params.linewidth ?? 100e3) / 1e3, 0)} kHz`;
    case 'laser':
      return `${fmt(params.power_dbm ?? 13, 1)} dBm · ${nm(params.wavelength ?? 1550e-9, 2)}${params.frequency_offset ? ` ${params.frequency_offset > 0 ? '+' : '−'}${fmt(Math.abs(params.frequency_offset) / 1e6, 0)} MHz` : ''} · Δν ${fmt((params.linewidth ?? 100e3) / 1e3, 0)} kHz`;
    case 'iq_dac':
      return `${fmt(params.v_pp ?? 1.8, 2)} Vpp · ${fmt((params.bandwidth ?? 25e9) / 1e9, 0)} GHz · ${params.pulse === 'nrz' ? 'NRZ' : `RRC ${fmt(params.rolloff ?? 0.1, 2)}`}`;
    case 'bias_controller':
      return params.locked === false
        ? `open loop · drift ${fmt(params.drift_i_v ?? 0.3, 2)} / ${fmt(params.drift_q_v ?? -0.24, 2)} / ${fmt(params.drift_quad_v ?? 0.45, 2)} V`
        : `locked · residual ${fmt((params.lock_residual_v ?? 0.01) * 1e3, 0)} mV`;
    case 'optical_isolator':
      return `${fmt(params.insertion_loss_db ?? 0.5, 2)} dB · isolation ${fmt(params.isolation_db ?? 30, 0)} dB`;
    case 'iq_modulator':
      if (params.bias_error_i || params.bias_error_q || params.bias_error_quad || params.bias_ports) {
        const e = [params.bias_error_i, params.bias_error_q, params.bias_error_quad].map((x) => fmt(x ?? 0, 3));
        return [r ? `${dbm(r.average_power)} out · Vπ ${fmt(params.v_pi ?? 3, 2)} V` : `Vπ ${fmt(params.v_pi ?? 3, 2)} V · IL ${fmt(params.insertion_loss_db ?? 5, 1)} dB`, params.bias_ports ? 'bias from ports' : `bias ${e.join(' / ')} Vπ`];
      }
      return r ? `${dbm(r.average_power)} out · Vπ ${fmt(params.v_pi ?? 3, 2)} V` : `Vπ ${fmt(params.v_pi ?? 3, 2)} V · IL ${fmt(params.insertion_loss_db ?? 5, 1)} dB`;
    case 'coherent_frontend':
      return r
        ? [`Rx ${fmt(r.received_power_dbm, 1)} dBm · LO ${fmt(r.lo_power_dbm, 1)} dBm`, r.osnr_db === null || r.osnr_db === undefined ? `${fmt(params.responsivity ?? 0.9, 2)} A/W` : `OSNR ${fmt(r.osnr_db, 1)} dB`]
        : `${fmt(params.responsivity ?? 0.9, 2)} A/W`;
    case 'coherent_dsp':
    case 'coherent_receiver':
      return r ? `BER ${r.ber === 0 ? '0' : r.ber.toExponential(1)} · SNR ${fmt(r.snr_db, 1)} dB` : `LO ${fmt(params.lo_power_dbm ?? 13, 1)} dBm`;
    case 'pump_laser':
      return `${fmt((params.power ?? 0.1) * 1e3, 0)} mW · ${nm(params.wavelength ?? 980e-9, 0)} · ${params.cladding ? 'cladding' : `group ${params.group ?? 1}`}`;
    case 'erbium_fiber':
    case 'edfa': {
      const pump = kind === 'edfa'
        ? `${fmt((params.pump_power ?? 0.1) * 1e3, 0)} mW ${params.cladding_pump ? 'cladding' : `LP g${params.pump_group ?? 1}`}`
        : r ? `pump ${fmt((r.pump_power ?? 0) * 1e3, 0)} mW in · ${fmt((r.pump_remaining ?? 0) * 1e3, 0)} mW out` : `${fmt(params.length ?? 10, 1)} m doped fiber`;
      if (!r?.channels?.length) return pump;
      const c = r.channels[0];
      const dmg = (r.groups ?? []).length > 1 ? ` · DMG ${fmt(r.gain_spread_db, 1)} dB` : '';
      return [`G ${fmt(c.gain_db, 1)} dB · NF ${fmt(c.nf_db, 1)} dB${dmg}`, pump];
    }
    case 'mode_mux':
    case 'mode_demux':
      return `groups ${(params.groups ?? [1, 2, 3]).join(' / ')} · ${fmt(params.crosstalk_db ?? -20, 1)} dB · ${fmt(params.insertion_loss_db ?? 1, 1)} dB IL`;
    case 'eml':
      return r
        ? `${dbm(r.average_power)} · ${fmt(r.vcsel_bandwidth / 1e9, 0)} GHz · α ${fmt(params.eml?.chirp_alpha ?? 0, 2)}`
        : `${fmt(params.p_avg_dbm ?? 1, 1)} dBm · ${nm(params.eml?.wavelength ?? 1310e-9, 0)}`;
    case 'custom_fiber':
      return `${fmt(params.length, 0)} m · custom${r?.emb_length ? ` · EMB ${mhzkm(r.emb_length)}` : ''}`;
    case 'fiber_launch': {
      const w0 = r?.sources?.[0]?.waist;
      const pos = `x ${fmt((params.x ?? 0) * 1e6, 2)} · y ${fmt((params.y ?? 0) * 1e6, 2)} · z ${fmt((params.z ?? 0) * 1e6, 0)} µm`;
      const head = `f ${fmt((params.focal_length ?? 11e-3) * 1e3, 1)} mm${w0 ? ` · spot ${fmt(2 * w0 * 1e6, 1)} µm` : ''}`;
      if (!(r?.coupled > 0)) return [head, pos];
      const eta = r.coupled * (r.transmission ?? 1);
      return [`coupled ${fmt(100 * eta, 1)} % · ${fmt(10 * Math.log10(eta), 2)} dB`, head, pos];
    }
    case 'connector':
      return `Δx ${fmt((params.offset ?? 0) * 1e6, 1)} µm · ${fmt(params.loss_db, 2)} dB`;
    case 'attenuator':
      return `${fmt(params.loss_db, 1)} dB`;
    case 'rust_example':
      return `g ${fmt(params.gain ?? 1, 2)} · τ ${fmt((params.delay ?? 0) * 1e12, 1)} ps`;
    case 'vcsel':
      return r ? `${dbm(r.average_power)} · ${fmt(r.vcsel_bandwidth / 1e9, 1)} GHz` : `${fmt(params.p_avg_dbm, 1)} dBm`;
    case 'pin':
      return r ? `Rx ${dbm(r.average_power)}` : '';
    case 'bessel_thomson':
      return `${fmt(params.f3db_rel, 2)} × baud`;
    case 'tia':
      return params.clip ? 'clipping (nonlinear)' : `${fmt(params.transimpedance, 0)} Ω`;
    case 'power_meter':
      return r ? dbm(r.average_power) : '';
    case 'polarizer':
      return `${fmt(((params.angle ?? 0) * 180) / Math.PI, 1)}° · ER ${fmt(params.extinction_db ?? 40, 0)} dB`;
    case 'waveplate': {
      const g = params.retardance ?? 0.5;
      const name = Math.abs(g - 0.5) < 1e-9 ? 'λ/2' : Math.abs(g - 0.25) < 1e-9 ? 'λ/4' : `${fmt(g, 2)} λ`;
      return `${name} at ${fmt(((params.angle ?? 0) * 180) / Math.PI, 1)}°`;
    }
    case 'pbs':
    case 'pbc':
      return `x at ${fmt(((params.angle ?? 0) * 180) / Math.PI, 1)}° · ER ${fmt(params.extinction_db ?? 40, 0)} dB`;
    case 'polarization_controller': {
      // Paddle angles, and the retardance per paddle at 1310 nm (eq:pc-bend; it scales as 1/λ).
      const loops = params.loops ?? [3, 6, 3];
      const ang = (params.angles ?? loops.map(() => 0)).map((a) => fmt((a * 180) / Math.PI, 0)).join(' / ');
      const g = loops.map((n) => fmt(paddleRetardance(n, params, 1310e-9), 2)).join(' · ');
      return [`${ang}°`, `${g} λ @1310`];
    }
    case 'pam4_analyzer':
      return r
        ? [
            `SER ${errorRates(r).ser}${r.level_mean?.length === 4 ? ' (pre-FEC)' : ''}`,
            `BER ${errorRates(r).ber} · Q ${fmt(r.q_min, 1)}${fecMargin(r) ? ` · KP4 ${fecMargin(r).text}` : ''}`,
            `EH ${r.eye_height.map((x) => (x * 1e3).toFixed(0)).join(' / ')} mV`,
            `EW ${r.eye_width.map((x) => x.toFixed(2)).join(' / ')} UI`,
          ]
        : '';
    case 'ffe':
      return r ? `${r.taps.length} taps${r.adapted ? ', adapted' : ''}` : '';
    case 'splitter':
      return (params.ratios ?? []).map((x) => fmt(x, 2)).join(' : ');
    case 'driver': {
      const extra = [];
      if (params.tx_fir?.length > 1) extra.push(`FIR ${params.tx_fir.map((x) => fmt(x, 2)).join(' / ')}`);
      if (params.rlm != null && params.rlm !== 1) extra.push(`R_LM ${fmt(params.rlm, 3)}`);
      const j = jitterText(params);
      return extra.length ? `${extra.join(' · ')} · ${j}` : j;
    }
    case 'tdecq': {
      const p = [];
      if (params.fiber_emulation) p.push(`f_A ${fmt(params.fiber_emulation / 1e9, 1)} GHz`);
      if ((params.ffe_taps ?? 5) !== 5) p.push(`${params.ffe_taps} taps`);
      if (params.threshold_adjust > 0) p.push(`±${fmt(100 * params.threshold_adjust, 1)} % th`);
      return [r ? (r.tdecq_db === null ? 'eye closed' : `${fmt(r.tdecq_db)} dB`) : '', p.join(' · ')].filter(Boolean);
    }
    case 'bandpass_filter':
      return `${nm(params.center ?? 850e-9, 0)} · ${nm(params.width ?? 22e-9, 0)} wide · ${fmt(params.insertion_loss_db ?? 0.5, 1)} dB`;
    case 'wdm_mux':
    case 'wdm_demux':
      return `${channelText(params.channels)} · ${fmt(params.insertion_loss_db ?? 1, 1)} dB`;
    case 'receiver_output':
      return r
        ? [`μ ${si(r.mean, 'V')} · σ ${si(r.sigma_rms, 'V')} rms`, r.gaussian_exact ? 'Gaussian, σ(t) exact' : 'non-Gaussian (counted SER)']
        : '';
    case 'eye_diagram':
      return r ? `${si(r.v_min, 'V', 2)} … ${si(r.v_max, 'V', 2)} · ${fmt(r.phase, 2)} UI` : '';
    default:
      return '';
  }
}

/** Live values for the math panel: [label, value] rows. */
export function liveValues(kind, r) {
  if (!r) return [];
  switch (r.type) {
    case 'transmitter':
      return [
        [`Levels P₀…P${'₀₁₂₃'[r.levels.length - 1] ?? r.levels.length - 1}`, r.levels.map((x) => (x * 1e3).toFixed(3)).join(', ') + ' mW'],
        ['Average power', dbm(r.average_power)],
        ['Source −3 dB bandwidth', `${fmt(r.vcsel_bandwidth / 1e9, 1)} GHz`],
      ];
    case 'fiber_span':
      return [
        ['Guided LP modes', String(r.modes)],
        ['V-number', fmt(r.v_number, 2)],
        ...(r.emb_length ? [['Modal bandwidth, this launch', mhzkm(r.emb_length)], ['OFL bandwidth', mhzkm(r.ofl_bandwidth_length)], ['Guided fraction', fmt(r.guided_fraction, 4)]]
          : r.guided_fraction != null ? [['Coupled into the fiber', `${fmt(100 * r.guided_fraction, 1)} %`]] : []),
      ];
    case 'detection':
      return [
        ['Detected power', dbm(r.average_power)],
        ...r.channels.map((c, i) => [`Source ${i + 1}: transmission / RMS delay spread`, `${fmt(-10 * Math.log10(c.transmission))} dB / ${fmt(c.rms_delay_spread * 1e12)} ps`]),
      ];
    case 'filter':
      return [['Noise bandwidth B_n', `${fmt(r.noise_bandwidth / 1e9, 1)} GHz`]];
    case 'receiver':
      return [['Noise statistics', r.gaussian_exact ? 'Gaussian, σ(t) exact' : 'after a nonlinear block (counted SER)'], ['Mean (noiseless)', si(r.mean, 'V')], ['RMS noise σ', `${fmt(r.sigma_rms * 1e3)} mV`]];
    case 'power_meter':
      return [['Average power', dbm(r.average_power)]];
    case 'pam4_analysis':
      return [
        ['SER', `${errorRates(r).ser.replace(' (counted)', '')} (${r.ser_method === 'monte_carlo' ? 'counted' : 'semi-analytic'})`],
        [r.level_mean.length === 2 ? 'BER = SER (NRZ)' : 'BER ≈ SER/2 (Gray)', errorRates(r).ber],
        ['Q-factor (worst level pair)', fmt(r.q_min, 2)],
        ['Eye heights (10⁻³)', r.eye_height.map((x) => (x * 1e3).toFixed(1)).join(' / ') + ' mV'],
        ['Eye widths', r.eye_width.map((x) => x.toFixed(2)).join(' / ') + ' UI'],
        ['Sampling phase', `${fmt(r.phase, 3)} UI`],
      ];
    case 'wdm':
      return r.ports.flatMap((pt) => pt.sources.map((x) => [`${pt.port} (${nm(pt.center, 0)}): ${x.source} at ${nm(x.wavelength, 0)}`, `${fmt(x.transmission_db, 2)} dB${x.in_band ? '' : ' (out of band)'}`]));
    case 'optical_spectrum':
      return [
        ['Total power', `${fmt(r.total_power_dbm)} dBm`],
        ['Peak', `${fmt(r.peak.power_dbm)} dBm at ${nm(r.peak.wavelength, 2)} (per ${nm(r.rbw, 2)} RBW)`],
        ...r.sources.map((x) => [`${x.source}: ${nm(x.wavelength, 1)}, σ ${nm(x.spectral_width_rms, 2)}`, `${fmt(x.power_dbm)} dBm`]),
        ['Model', 'Gaussian line per source; no mode structure or modulation sidebands'],
      ];
    case 'electrical_spectrum':
      return [
        ['Signal (AC) / noise', `${si(r.signal_rms, r.unit === '1' ? '' : r.unit)} / ${si(r.noise_rms, r.unit === '1' ? '' : r.unit)} rms`],
        ['SNR', `${fmt(r.snr_db, 1)} dB`],
        ['DC', si(r.dc, r.unit === '1' ? '' : r.unit)],
        ['Resolution bandwidth', si(r.rbw, 'Hz')],
      ];
    case 'tdecq':
      return [
        ['TDECQ', r.tdecq_db === null ? 'eye closed' : `${fmt(r.tdecq_db)} dB`],
        ['C_eq', `${fmt(r.ceq_db)} dB`],
        ['Reference FFE taps', r.taps.map((x) => x.toFixed(3)).join(', ')],
        ...(r.amplitude ? [
          ['R_LM', fmt(r.amplitude.rlm, 3)],
          ['Overshoot / undershoot (1e-2)', `${(100 * r.amplitude.overshoot[0]).toFixed(1)} / ${(100 * r.amplitude.undershoot[0]).toFixed(1)} %`],
          ['Overshoot / undershoot (3e-3)', `${(100 * r.amplitude.overshoot[1]).toFixed(1)} / ${(100 * r.amplitude.undershoot[1]).toFixed(1)} %`],
        ] : []),
      ];
    case 'ffe':
      return [
        ['Taps', r.taps.map((x) => x.toFixed(3)).join(', ')],
        ['Main cursor', String(r.main)],
        ...(r.adapted ? [['Design phase', `${fmt(r.phase, 3)} UI`], ['MSE', exp(r.mse)]] : [['Taps', 'fixed']]),
      ];
    case 'eye_diagram':
      return [['Sampling phase', `${fmt(r.phase, 3)} UI`], ['Range', `${fmt(r.v_min * 1e3, 0)} … ${fmt(r.v_max * 1e3, 0)} mV`]];
    default:
      return [];
  }
}

/** Zones of the system view, used to suggest frames: zone of each kind. */
export const ZONES = ['Transmitter', 'Channel', 'Receiver front end', 'Data recovery'];
export const ZONE_OF = {
  prbs13q: 'Transmitter', driver: 'Transmitter', vcsel: 'Transmitter', eml: 'Transmitter',
  connector: 'Channel', fiber_launch: 'Channel', mmf: 'Channel', smf: 'Channel', custom_fiber: 'Channel', attenuator: 'Channel', splitter: 'Channel', combiner: 'Channel', probe: 'Channel', power_meter: 'Channel', camera: 'Channel',
  pin: 'Receiver front end', tia: 'Receiver front end', bessel_thomson: 'Receiver front end',
  ffe: 'Data recovery', receiver_output: 'Data recovery', pam4_analyzer: 'Data recovery', eye_diagram: 'Data recovery', tdecq: 'Data recovery',
  bandpass_filter: 'Channel', wdm_mux: 'Channel', wdm_demux: 'Channel', fmf: 'Channel', mode_mux: 'Channel', mode_demux: 'Channel', edfa: 'Channel', erbium_fiber: 'Channel', pump_laser: 'Channel', qam_source: 'Transmitter', coherent_transmitter: 'Transmitter', coherent_receiver: 'Data recovery', laser: 'Transmitter', iq_dac: 'Transmitter', iq_modulator: 'Transmitter', bias_controller: 'Transmitter', optical_isolator: 'Channel', coherent_frontend: 'Receiver front end', coherent_dsp: 'Data recovery', polarizer: 'Channel', waveplate: 'Channel', polarization_controller: 'Channel', pbs: 'Channel', pbc: 'Channel', poincare_analyzer: 'Channel', optical_spectrum_analyzer: 'Channel', electrical_spectrum_analyzer: 'Data recovery',
};
