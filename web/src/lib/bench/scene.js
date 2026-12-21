// Three.js scene of the illustrative 3D bench (docs/bench-3d.md): an optical table with the
// graph's parts at their places, an instrument shelf behind it, and cables along the paths of
// `layout.js`. Every part is a group with `userData.nodeId`, so clicks select the node.
// Loaded on demand (dynamic import), so three.js is only fetched when the bench is opened.
import * as THREE from 'three';
import { benchLayout, glow, SHELF_Y } from './layout.js';
import * as S from './screens.js';

// ---- materials -------------------------------------------------------------------------------
const std = (color, metalness = 0.2, roughness = 0.6, extra = {}) => new THREE.MeshStandardMaterial({ color, metalness, roughness, ...extra });

function palette() {
  return {
    black: std(0x1c1e23, 0.35, 0.55),
    anod: std(0x2a2e36, 0.5, 0.45),
    alu: std(0xb9bec7, 0.85, 0.32),
    steel: std(0x8e949e, 0.9, 0.3),
    gold: std(0xd6a843, 1.0, 0.28),
    panel: std(0xcfd3d9, 0.25, 0.55),
    dark: std(0x3a3f48, 0.3, 0.6),
    body: std(0x5b616b, 0.3, 0.55),
    pcb: std(0x1d6a3c, 0.1, 0.7),
    glass: std(0xbfe6ff, 0.0, 0.05, { transparent: true, opacity: 0.35 }),
    rubber: std(0x111111, 0.0, 0.9),
    led: std(0x30ff70, 0, 0.4, { emissive: 0x30ff70, emissiveIntensity: 1.2 }),
    red: std(0xb7312c, 0.2, 0.5),
    blue: std(0x2b62c8, 0.2, 0.5),
    green: std(0x2f9e52, 0.2, 0.5),
    table: std(0x2b2e34, 0.55, 0.5),
    shelf: std(0x8d939c, 0.7, 0.4),
    floor: std(0x15171b, 0.0, 0.95),
  };
}

const JACKET = { singlemode: 0xf2c81e, multimode: 0x2fc2c9, electrical: 0x15161a, data: 0x8c93a3, unknown: 0x777777 };
const RADIUS = { optical: 0.0016, electrical: 0.0026, data: 0.002, unknown: 0.002 };
const GLOW_COLOR = new THREE.Color('#f08a5d');

// ---- primitives (origin at the bottom centre unless noted) -----------------------------------
function box(w, h, d, mat, x = 0, y = 0, z = 0) {
  const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat);
  m.position.set(x, y + h / 2, z);
  m.castShadow = m.receiveShadow = true;
  return m;
}
/** Cylinder along y (axis 'y'), x or z, centred at (x, y, z). */
function cyl(r, len, mat, x = 0, y = 0, z = 0, axis = 'y', seg = 24) {
  const m = new THREE.Mesh(new THREE.CylinderGeometry(r, r, len, seg), mat);
  if (axis === 'x') m.rotation.z = Math.PI / 2;
  if (axis === 'z') m.rotation.x = Math.PI / 2;
  m.position.set(x, y, z);
  m.castShadow = m.receiveShadow = true;
  return m;
}

function texMat(canvas, extra = {}) {
  if (!canvas) return std(0x0a1410, 0.1, 0.4);
  const t = new THREE.CanvasTexture(canvas);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  return new THREE.MeshStandardMaterial({ map: t, emissive: 0xffffff, emissiveMap: t, emissiveIntensity: 0.85, roughness: 0.35, metalness: 0, ...extra });
}
/** A flat screen (plane) of w × h facing +z, centred at (x, y, z). */
function screen(canvas, w, h, x, y, z) {
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), texMat(canvas));
  m.position.set(x, y, z);
  return m;
}
function canvasFor(w, h, draw) {
  const c = S.makeCanvas(w, h);
  if (c) draw(c.getContext('2d'), w, h);
  return c;
}

// ---- connectors -------------------------------------------------------------------------------
/** A connector at a part's port: FC/APC bulkhead (optical), SMA jack (electrical), USB (data). */
function jack(M, domain, p, dir) {
  const g = new THREE.Group();
  const axis = dir[0] !== 0 ? 'x' : 'z';
  const s = dir[0] + dir[2];
  if (domain === 'optical') {
    g.add(cyl(0.006, 0.01, M.alu, 0, 0, 0, axis));
    g.add(cyl(0.0035, 0.01, M.green, axis === 'x' ? s * 0.008 : 0, 0, axis === 'z' ? s * 0.008 : 0, axis));
  } else if (domain === 'electrical') {
    g.add(cyl(0.0042, 0.009, M.gold, 0, 0, 0, axis, 6));
  } else {
    g.add(box(axis === 'x' ? 0.008 : 0.012, 0.006, axis === 'x' ? 0.012 : 0.008, M.steel, 0, -0.003, 0));
  }
  g.position.set(...p);
  return g;
}

// ---- parts -------------------------------------------------------------------------------------
const nm = (v) => `${(v * 1e9).toFixed(2)} nm`;
const dbmOf = (w) => (w > 0 ? `${(10 * Math.log10(w / 1e-3)).toFixed(1)} dBm` : '—');

/** A bench-top instrument: body, front bezel with the screen on the left, knobs on the right. */
function instrument(M, w, h, d, drawScreen, opts = {}) {
  const g = new THREE.Group();
  g.add(box(w, h, d, opts.body ?? M.body));
  g.add(box(w * 0.98, h * 0.94, 0.006, M.dark, 0, h * 0.03, d / 2));
  const sw = w * (opts.screenFrac ?? 0.62), sh = h * 0.72;
  const c = canvasFor(512, Math.round((512 * sh) / sw), drawScreen);
  g.add(screen(c, sw, sh, -w / 2 + sw / 2 + w * 0.03, h * 0.53, d / 2 + 0.0035));
  // Knobs and keys right of the screen.
  const kx0 = -w / 2 + sw + w * 0.08, kx1 = w / 2 - w * 0.05;
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) {
    g.add(box(0.014, 0.009, 0.005, M.panel, kx0 + ((kx1 - kx0) * i) / 2, h * 0.55 + j * 0.025, d / 2 + 0.006));
  }
  g.add(cyl(0.011, 0.012, M.black, (kx0 + kx1) / 2, h * 0.36, d / 2 + 0.01, 'z'));
  g.add(cyl(0.003, 0.004, M.led, kx1, h * 0.88, d / 2 + 0.006, 'z', 12));
  // Feet and handle.
  for (const sx of [-1, 1]) for (const sz of [-1, 1]) g.add(box(0.03, 0.008, 0.03, M.rubber, sx * (w / 2 - 0.03), -0.008, sz * (d / 2 - 0.03)));
  for (const sx of [-1, 1]) g.add(box(0.012, 0.03, 0.03, M.anod, sx * (w / 2 + 0.006), h * 0.7, d / 2 - 0.02));
  return g;
}

function spool(M, color, r, h, labelText) {
  const g = new THREE.Group();
  const wind = std(color, 0.05, 0.55);
  g.add(cyl(r, 0.004, M.alu, 0, 0.002, 0));
  g.add(cyl(r * 0.92, h - 0.008, wind, 0, h / 2, 0, 'y', 40));
  g.add(cyl(r, 0.004, M.alu, 0, h - 0.002, 0));
  g.add(cyl(r * 0.35, h + 0.002, M.anod, 0, h / 2, 0));
  if (labelText) {
    const c = canvasFor(256, 64, (ctx, w2, h2) => { ctx.fillStyle = '#e9ecf1'; ctx.fillRect(0, 0, w2, h2); ctx.fillStyle = '#1b1d22'; ctx.font = 'bold 34px sans-serif'; ctx.textAlign = 'center'; ctx.textBaseline = 'middle'; ctx.fillText(labelText, w2 / 2, h2 / 2); });
    const m = new THREE.Mesh(new THREE.PlaneGeometry(r * 0.62, r * 0.16), texMat(c, { emissiveIntensity: 0.25 }));
    m.rotation.x = -Math.PI / 2;
    m.position.set(0, h + 0.0015, 0);
    g.add(m);
  }
  return g;
}

/** Fiber collimator (small cylinder along x) at height y. */
const collimator = (M, x, y) => cyl(0.0045, 0.03, M.alu, x, y, 0, 'x');

function postMount(M, w, h, optic) {
  const g = new THREE.Group();
  g.add(box(0.03, 0.006, 0.03, M.anod));
  g.add(cyl(0.006, h * 0.6, M.steel, 0, h * 0.3, 0));
  g.add(optic);
  g.add(collimator(M, -w / 2 + 0.015, h * 0.75));
  g.add(collimator(M, w / 2 - 0.015, h * 0.75));
  g.add(box(0.018, 0.006, 0.018, M.anod, -w / 2 + 0.015, 0, 0));
  g.add(box(0.018, 0.006, 0.018, M.anod, w / 2 - 0.015, 0, 0));
  g.add(cyl(0.004, h * 0.75 - 0.004, M.steel, -w / 2 + 0.015, (h * 0.75) / 2, 0));
  g.add(cyl(0.004, h * 0.75 - 0.004, M.steel, w / 2 - 0.015, (h * 0.75) / 2, 0));
  return g;
}

function fusedTube(M, w, d, h, n = 1) {
  const g = new THREE.Group();
  g.add(box(w, h * 0.4, d, M.black));
  for (let i = 0; i < n; i++) g.add(cyl(0.0028, w * 0.75, M.steel, 0, h * 0.4 + 0.003, (i - (n - 1) / 2) * 0.01, 'x'));
  return g;
}

/** 3D model of a part. `ctx`: { M, report, eyes, display, portValues }. */
function partModel(p, ctx) {
  const { M } = ctx;
  const r = ctx.report;
  const { w, d, h } = p;
  const q = p.params;
  switch (p.kind) {
    case 'laser': {
      const lam = 2.998e8 / (2.998e8 / (q.wavelength ?? 1550e-9) + (q.frequency_offset ?? 0));
      const g = new THREE.Group();
      g.add(box(w, h, d, M.body));
      const c = canvasFor(256, 96, (x, cw, ch) => S.drawLaserPanel(x, cw, ch, [nm(lam), `${(q.power_dbm ?? 13).toFixed(1)} dBm · Δν ${((q.linewidth ?? 100e3) / 1e3).toFixed(0)} kHz`, 'EMISSION']));
      g.add(box(w * 0.98, h * 0.9, 0.004, M.dark, 0, h * 0.05, d / 2));
      g.add(screen(c, w * 0.5, h * 0.6, -w * 0.18, h * 0.5, d / 2 + 0.0025));
      g.add(cyl(0.004, 0.004, M.led, w * 0.18, h * 0.7, d / 2 + 0.004, 'z', 12));
      g.add(cyl(0.007, 0.008, M.black, w * 0.32, h * 0.45, d / 2 + 0.005, 'z'));
      g.add(box(0.02, 0.008, 0.02, M.panel, w * 0.18, h * 0.3, d / 2 + 0.002));
      return g;
    }
    case 'pump_laser': {
      const g = new THREE.Group();
      g.add(box(w, 0.012, d, M.alu));
      for (let i = 0; i < 6; i++) g.add(box(w * 0.9, 0.018, 0.003, M.alu, 0, 0.012, -d / 2 + 0.01 + (i * (d - 0.02)) / 5));
      g.add(box(0.03, 0.009, 0.02, M.gold, 0, 0.03, 0));
      for (let i = 0; i < 7; i++) for (const s of [-1, 1]) g.add(box(0.001, 0.001, 0.008, M.gold, -0.012 + i * 0.004, 0.034, s * 0.014));
      g.add(box(w * 0.35, 0.002, 0.012, M.red, -w * 0.25, 0.031, d * 0.3));
      return g;
    }
    case 'eml':
    case 'vcsel': {
      const g = new THREE.Group();
      g.add(box(w, 0.008, d, M.pcb));
      g.add(cyl(0.006, 0.03, M.gold, 0.01, 0.016, 0, 'x'));
      g.add(box(0.016, 0.012, 0.016, M.gold, -0.015, 0.008, 0));
      return g;
    }
    case 'driver':
    case 'tia':
    case 'receiver_output':
    case 'ffe': {
      const g = new THREE.Group();
      g.add(box(w, 0.004, d, M.pcb));
      g.add(box(w * 0.4, 0.004, d * 0.4, M.black, 0, 0.004, 0));
      return g;
    }
    case 'bessel_thomson':
      return (() => { const g = new THREE.Group(); g.add(cyl(0.005, w, M.gold, 0, 0.008, 0, 'x')); g.add(box(0.01, 0.003, 0.01, M.anod)); return g; })();
    case 'iq_modulator': {
      const g = new THREE.Group();
      g.add(box(w, 0.006, d, M.anod));
      g.add(box(w * 0.82, 0.012, 0.022, M.gold, 0, 0.006, 0));
      g.add(box(w * 0.8, 0.002, 0.018, M.alu, 0, 0.018, 0));
      for (let i = 0; i < 3; i++) g.add(cyl(0.004, 0.012, M.gold, -w * 0.25 + i * w * 0.18, 0.024, 0.006));
      for (const s of [-1, 1]) g.add(cyl(0.003, 0.02, M.black, s * (w * 0.41 + 0.008), 0.012, 0, 'x'));
      return g;
    }
    case 'coherent_transmitter': {
      return instrument(M, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'Coherent transmitter', null,
        [nm(q.wavelength ?? 1550e-9), `${(q.p_avg_dbm ?? 0).toFixed(1)} dBm`, `Δν ${((q.linewidth ?? 100e3) / 1e3).toFixed(0)} kHz`]), { screenFrac: 0.55 });
    }
    case 'smf':
    case 'mmf':
    case 'fmf':
    case 'custom_fiber':
    case 'erbium_fiber': {
      const L = q.length ?? (p.kind === 'smf' || p.kind === 'fmf' ? 2000 : 100);
      const color = p.kind === 'erbium_fiber' ? 0xe86bd1 : p.kind === 'smf' ? 0xf2c81e : p.kind === 'fmf' ? 0x7dd96b : 0x2fc2c9;
      const label = p.kind === 'erbium_fiber' ? `Er ${(q.length ?? 10).toFixed(0)} m` : L >= 1000 ? `${(L / 1e3).toFixed(L >= 1e4 ? 0 : 1)} km` : `${L.toFixed(0)} m`;
      // Short fibers are a small coil, km spans a full spool.
      const rr = p.kind === 'erbium_fiber' ? 0.06 : L >= 1000 ? 0.08 : 0.06;
      return spool(M, color, rr, L >= 1000 ? h : h * 0.6, label);
    }
    case 'attenuator': {
      const g = new THREE.Group();
      g.add(box(w, h * 0.7, d, M.panel));
      g.add(cyl(0.012, 0.012, M.black, w * 0.15, h * 0.7 + 0.006, 0));
      const c = canvasFor(128, 48, (x, cw, ch) => S.drawLaserPanel(x, cw, ch, [`${(q.loss_db ?? 0).toFixed(1)} dB`]));
      const s = new THREE.Mesh(new THREE.PlaneGeometry(w * 0.4, h * 0.25), texMat(c));
      s.position.set(-w * 0.2, h * 0.38, d / 2 + 0.001);
      g.add(s);
      return g;
    }
    case 'connector':
      return (() => { const g = new THREE.Group(); g.add(cyl(0.006, w * 0.8, M.alu, 0, 0.008, 0, 'x')); g.add(box(0.012, 0.003, 0.012, M.anod)); return g; })();
    case 'splitter':
    case 'combiner':
    case 'probe':
    case 'wdm_mux':
    case 'wdm_demux':
    case 'bandpass_filter':
      return fusedTube(M, w, d, h, p.kind.startsWith('wdm') ? 2 : 1);
    case 'mode_mux':
    case 'mode_demux': {
      const g = fusedTube(M, w, d, h, 1);
      g.add(cyl(0.007, 0.03, M.gold, 0, h * 0.4 + 0.004, 0, 'x'));
      return g;
    }
    case 'edfa': {
      const ch0 = r?.channels?.[0];
      return instrument(M, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'EDFA', null,
        [ch0 ? `G ${ch0.gain_db.toFixed(1)} dB` : 'Erbium amplifier', ch0 ? `NF ${ch0.nf_db.toFixed(1)} dB` : '', `pump ${((q.pump_power ?? 0.1) * 1e3).toFixed(0)} mW`]), { screenFrac: 0.5 });
    }
    case 'polarizer':
    case 'waveplate': {
      const ring = new THREE.Group();
      const torus = new THREE.Mesh(new THREE.TorusGeometry(0.016, 0.004, 12, 32), M.anod);
      torus.rotation.y = Math.PI / 2;
      ring.add(torus);
      const disc = cyl(0.013, 0.002, M.glass, 0, 0, 0, 'x');
      ring.add(disc);
      ring.position.set(0, h * 0.75, 0);
      ring.rotation.x = q.angle ?? 0;
      return postMount(M, w, h, ring);
    }
    case 'pbs':
    case 'pbc': {
      const g = new THREE.Group();
      g.add(box(0.04, 0.01, 0.04, M.anod));
      const cube = box(0.022, 0.022, 0.022, M.glass, 0, 0.01, 0);
      g.add(cube);
      const diag = new THREE.Mesh(new THREE.PlaneGeometry(0.03, 0.022), std(0xa8d8ff, 0.3, 0.1, { transparent: true, opacity: 0.5, side: THREE.DoubleSide }));
      diag.position.set(0, 0.021, 0);
      diag.rotation.y = Math.PI / 4;
      g.add(diag);
      g.add(collimator(M, -w / 2 + 0.015, 0.021));
      g.add(collimator(M, w / 2 - 0.015, 0.021));
      return g;
    }
    case 'polarization_controller': {
      const g = new THREE.Group();
      g.add(box(w, 0.008, d * 0.6, M.anod));
      const angles = q.angles ?? [0, 0, 0];
      const n = Math.max(1, (q.loops ?? [3, 6, 3]).length);
      for (let i = 0; i < n; i++) {
        const x = -w / 2 + ((i + 1) * w) / (n + 1);
        g.add(cyl(0.003, 0.03, M.steel, x, 0.023, 0));
        const paddle = new THREE.Mesh(new THREE.CylinderGeometry(0.028, 0.028, 0.006, 32), std([0x2b62c8, 0x3a3f48, 0x2b62c8][i % 3], 0.2, 0.5));
        paddle.rotation.z = Math.PI / 2;
        const holder = new THREE.Group();
        holder.add(paddle);
        holder.position.set(x, 0.06, 0);
        holder.rotation.x = angles[i] ?? 0;
        g.add(holder);
      }
      g.add(cyl(0.0012, w * 0.95, std(0xf2c81e, 0, 0.6), 0, 0.03, 0, 'x'));
      return g;
    }
    case 'pin': {
      const g = new THREE.Group();
      g.add(box(w, h, d, M.anod));
      g.add(cyl(0.005, 0.012, M.alu, -w / 2 - 0.004, h / 2, 0, 'x'));
      return g;
    }
    case 'coherent_frontend': {
      const g = new THREE.Group();
      g.add(box(w, 0.003, d, M.pcb));
      g.add(box(w * 0.45, 0.012, d * 0.45, M.gold, 0, 0.003, 0));
      g.add(box(w * 0.42, 0.001, d * 0.42, M.alu, 0, 0.015, 0));
      for (let i = 0; i < 6; i++) g.add(box(0.008, 0.004, 0.008, M.black, -w * 0.35 + i * w * 0.14, 0.003, d * 0.38));
      return g;
    }
    // ---- instruments on the shelf -----------------------------------------------------------
    case 'optical_spectrum_analyzer':
      return instrument(M, w, h, d, (x, cw, ch) => (r?.wavelength ? S.drawOsa(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'OSA', null, ['no result'])));
    case 'electrical_spectrum_analyzer':
      return instrument(M, w, h, d, (x, cw, ch) => (r?.frequency ? S.drawEsa(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'ESA', null, ['no result'])));
    case 'eye_diagram':
      return instrument(M, w, h, d, (x, cw, ch) => S.drawEye(x, cw, ch, r, ctx.eyes?.[p.id]), { body: M.dark });
    case 'pam4_analyzer':
    case 'tdecq':
      return instrument(M, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, p.kind === 'tdecq' ? 'TDECQ' : 'PAM-4 / NRZ analysis', ctx.display), { body: M.dark });
    case 'coherent_dsp':
    case 'coherent_receiver':
      return instrument(M, w, h, d, (x, cw, ch) => (r?.density ? S.drawConstellation(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'Real-time scope + DSP', null, ['no result'])), { body: M.dark, screenFrac: 0.66 });
    case 'poincare_analyzer':
      return instrument(M, w, h, d, (x, cw, ch) => (r ? S.drawPoincare(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'Polarimeter', null, ['no result'])), { screenFrac: 0.5 });
    case 'power_meter':
      return instrument(M, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'Power meter', null, [r ? dbmOf(r.average_power) : '—']), { screenFrac: 0.55 });
    case 'iq_dac':
      return instrument(M, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'Arbitrary waveform generator', null,
        ['2 channels: I, Q', `${(q.v_pp ?? 1.8).toFixed(2)} Vpp · ${((q.bandwidth ?? 25e9) / 1e9).toFixed(0)} GHz`, q.pulse === 'nrz' ? 'NRZ' : `RRC β = ${(q.rolloff ?? 0.1).toFixed(2)}`]));
    case 'prbs13q':
      return instrument(M, w, h, d, (x, cw, ch) => S.drawData(x, cw, ch, p.kind, q), { screenFrac: 0.6 });
    case 'qam_source': {
      // A laptop: the symbols are files on a computer.
      const g = new THREE.Group();
      g.add(box(w, 0.015, d, M.dark));
      const lid = new THREE.Group();
      lid.add(box(w, h * 0.9, 0.008, M.dark, 0, 0, 0));
      const c = canvasFor(384, 256, (x, cw, ch) => S.drawData(x, cw, ch, p.kind, q));
      lid.add(screen(c, w * 0.9, h * 0.8, 0, h * 0.45, 0.0045));
      lid.position.set(0, 0.015, -d / 2 + 0.005);
      lid.rotation.x = -0.25;
      g.add(lid);
      g.add(box(w * 0.85, 0.001, d * 0.5, M.black, 0, 0.015, d * 0.1));
      return g;
    }
    default: {
      const g = new THREE.Group();
      g.add(box(w, h, d, M.panel));
      return g;
    }
  }
}

// ---- table, shelf, floor -----------------------------------------------------------------------
function holesTexture() {
  const c = S.makeCanvas(64, 64);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = '#2b2e34';
  g.fillRect(0, 0, 64, 64);
  g.fillStyle = '#121418';
  g.beginPath(); g.arc(32, 32, 7, 0, 2 * Math.PI); g.fill();
  const t = new THREE.CanvasTexture(c);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

function furniture(M, layout) {
  const g = new THREE.Group();
  const { table: t, shelf } = layout;
  const tw = t.x1 - t.x0, td = t.z1 - t.z0;
  const holes = holesTexture();
  const top = holes ? new THREE.MeshStandardMaterial({ map: holes, metalness: 0.55, roughness: 0.5 }) : M.table;
  if (holes) holes.repeat.set(tw / 0.025, td / 0.025); // M6 holes on a 25 mm grid
  const slab = new THREE.Mesh(new THREE.BoxGeometry(tw, 0.06, td), [M.table, M.table, top, M.table, M.table, M.table]);
  slab.position.set((t.x0 + t.x1) / 2, -0.03, (t.z0 + t.z1) / 2);
  slab.receiveShadow = true;
  g.add(slab);
  for (const sx of [t.x0 + 0.08, t.x1 - 0.08]) for (const sz of [t.z0 + 0.08, t.z1 - 0.08]) g.add(box(0.1, 0.7, 0.1, M.anod, sx, -0.76, sz));
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(40, 40), M.floor);
  floor.rotation.x = -Math.PI / 2;
  floor.position.y = -0.76;
  floor.receiveShadow = true;
  g.add(floor);
  if (shelf) {
    const sw = shelf.x1 - shelf.x0, sd = shelf.z1 - shelf.z0;
    g.add(box(sw, 0.02, sd, M.shelf, (shelf.x0 + shelf.x1) / 2, SHELF_Y - 0.02, (shelf.z0 + shelf.z1) / 2));
    for (const sx of [shelf.x0 + 0.02, shelf.x1 - 0.02]) for (const sz of [shelf.z0 + 0.02, shelf.z1 - 0.02]) g.add(box(0.03, SHELF_Y + 0.76, 0.03, M.alu, sx, -0.76, sz));
  }
  return g;
}

// ---- cables -------------------------------------------------------------------------------------
function cable(M, c, showLight) {
  const pts = c.points.map((p) => new THREE.Vector3(...p));
  const curve = new THREE.CatmullRomCurve3(pts, false, 'centripetal');
  const len = curve.getLength();
  const r = RADIUS[c.domain] ?? 0.002;
  const color = JACKET[c.jacket] ?? JACKET.unknown;
  const k = c.domain === 'optical' && showLight ? glow(c.power) : 0;
  const mat = new THREE.MeshStandardMaterial({
    color, roughness: c.domain === 'electrical' ? 0.45 : 0.6, metalness: 0.05,
    emissive: k > 0 ? GLOW_COLOR : 0x000000, emissiveIntensity: k > 0 ? 0.25 + 2.2 * k : 0,
  });
  const mesh = new THREE.Mesh(new THREE.TubeGeometry(curve, Math.max(24, Math.round(len * 120)), r, 8, false), mat);
  mesh.castShadow = true;
  mesh.userData = { cable: `${c.from} → ${c.to}`, power: c.power, domain: c.domain };
  const g = new THREE.Group();
  g.add(mesh);
  // Boots at both ends.
  for (const [a, b] of [[pts[0], pts[1]], [pts.at(-1), pts.at(-2)]]) {
    const dir = new THREE.Vector3().subVectors(b, a).normalize();
    const boot = new THREE.Mesh(new THREE.CylinderGeometry(r * 2.1, r * 2.1, 0.016, 12), c.domain === 'optical' ? M.blue : c.domain === 'electrical' ? M.gold : M.steel);
    boot.position.copy(a).addScaledVector(dir, 0.01);
    boot.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
    g.add(boot);
  }
  return g;
}

// ---- labels -------------------------------------------------------------------------------------
function labelSprite(id, text, accent) {
  const c = S.makeCanvas(320, 84);
  if (!c) return null;
  S.drawLabel(c.getContext('2d'), 320, 84, id, text, accent);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: t, depthTest: false, transparent: true }));
  sp.scale.set(0.22, 0.058, 1);
  sp.renderOrder = 10;
  return sp;
}

/**
 * Build the bench scene.
 * opts: { ports, portValues, reports, eyes, displayOf(kind, params, report), labelOf(kind),
 *         showLight, showLabels, selected }
 * Returns { scene, layout, pickables, bounds: THREE.Box3, select(id), dispose() }.
 */
export function createBench(graph, opts = {}) {
  const layout = benchLayout(graph, opts.ports ?? {}, opts.portValues ?? {});
  const M = palette();
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x0b0d12);
  scene.fog = new THREE.Fog(0x0b0d12, 6, 18);
  scene.add(new THREE.HemisphereLight(0xdde6ff, 0x20232a, 0.9));
  const sun = new THREE.DirectionalLight(0xffffff, 2.2);
  const t = layout.table;
  const cx = (t.x0 + t.x1) / 2, cz = (t.z0 + t.z1) / 2;
  sun.position.set(cx - 1.2, 3, cz + 2.2);
  sun.target.position.set(cx, 0, cz);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  const span = Math.max(t.x1 - t.x0, t.z1 - t.z0) * 0.75 + 0.6;
  Object.assign(sun.shadow.camera, { left: -span, right: span, top: span, bottom: -span, near: 0.5, far: 8 });
  sun.shadow.bias = -0.0005;
  scene.add(sun, sun.target);
  const fill = new THREE.DirectionalLight(0x9fb7ff, 0.6);
  fill.position.set(cx + 2, 1.5, cz - 1);
  scene.add(fill);
  scene.add(furniture(M, layout));

  const pickables = [];
  const groups = {};
  for (const p of layout.parts) {
    const report = opts.reports?.[p.id];
    const display = opts.displayOf ? opts.displayOf(p.kind, p.params, report) : null;
    const g = new THREE.Group();
    const model = partModel(p, { M, report, eyes: opts.eyes, display });
    g.add(model);
    g.position.set(p.x, p.y, p.z);
    g.userData.nodeId = p.id;
    // Connectors (in world coordinates relative to the group).
    for (const [key, at] of Object.entries(p.pos ?? {})) {
      const [side, name] = key.split(':');
      const list = side === 'in' ? opts.ports?.[p.id]?.inputs : opts.ports?.[p.id]?.outputs;
      const ty = (list ?? []).find((x) => x.name === name)?.type ?? 'optical';
      const dom = ty.startsWith('electrical') ? 'electrical' : ty === 'data' ? 'data' : 'optical';
      const j = jack(M, dom, [at[0] - p.x, at[1] - p.y, at[2] - p.z], p.dir[key]);
      g.add(j);
    }
    if (opts.showLabels !== false) {
      const sp = labelSprite(p.id, opts.labelOf ? opts.labelOf(p.kind) : p.kind, p.modelled ? '#39425a' : '#f6a03a');
      if (sp) {
        sp.position.set(0, p.h + 0.06, 0);
        g.add(sp);
      }
    }
    scene.add(g);
    pickables.push(g);
    groups[p.id] = g;
  }
  for (const c of layout.cables) scene.add(cable(M, c, opts.showLight !== false));

  // Selection marker: a box outline around the selected part.
  let marker = null;
  function select(id) {
    if (marker) {
      scene.remove(marker);
      marker.geometry.dispose();
      marker.material.dispose();
      marker = null;
    }
    const g = groups[id];
    if (!g) return;
    const b = new THREE.Box3();
    for (const ch of g.children) if (!ch.isSprite) b.expandByObject(ch);
    b.expandByScalar(0.008);
    marker = new THREE.Box3Helper(b, new THREE.Color('#f6a03a'));
    marker.material.depthTest = false;
    marker.renderOrder = 11;
    scene.add(marker);
  }
  if (opts.selected) select(opts.selected);

  const bounds = new THREE.Box3();
  for (const g of pickables) bounds.expandByObject(g);
  bounds.expandByPoint(new THREE.Vector3(t.x0, 0, t.z0)).expandByPoint(new THREE.Vector3(t.x1, 0, t.z1));

  function dispose() {
    scene.traverse((o) => {
      o.geometry?.dispose?.();
      const ms = Array.isArray(o.material) ? o.material : o.material ? [o.material] : [];
      for (const m of ms) {
        m.map?.dispose?.();
        m.emissiveMap?.dispose?.();
        m.dispose?.();
      }
    });
    for (const m of Object.values(M)) m.dispose();
  }
  return { scene, layout, pickables, bounds, select, dispose };
}

/** The node id under a ray (THREE.Raycaster), or null. */
export function pick(raycaster, pickables) {
  const hits = raycaster.intersectObjects(pickables, true);
  for (const h of hits) {
    let o = h.object;
    while (o && !o.userData?.nodeId) o = o.parent;
    if (o) return o.userData.nodeId;
  }
  return null;
}

export { THREE };
