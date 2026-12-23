// Three.js scene of the illustrative 3D bench (docs/bench-3d.md): an optical table with the
// graph's parts at their places, an instrument shelf behind it, and cables along the paths of
// `layout.js`. Every part is a group with `userData.nodeId`, so clicks select the node.
// Loaded on demand (dynamic import), so three.js is only fetched when the bench is opened.
// The models are typical shapes, not real products; panel lettering names the function and
// the setting from the graph, no brands.
import * as THREE from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { labEnvironment, lab, finish } from './realism.js';
import { benchLayout, glow, SHELF_Y, CONTROLS, controlsOf } from './layout.js';
export { CONTROLS };
import * as S from './screens.js';
import * as X from './textures.js';
import { drawCamera } from '../graph/cameraImage.js';
import { LUT } from '../colormap.js';

// ---- materials -------------------------------------------------------------------------------
const std = (color, metalness = 0.2, roughness = 0.6, extra = {}) => new THREE.MeshPhysicalMaterial({ color, metalness, roughness, ...extra });

function palette() {
  return {
    black: std(0x1c1e23, 0.35, 0.55),
    anod: std(0x24272e, 0.6, 0.42),
    alu: std(0xc3c8d0, 0.9, 0.28),
    brushed: std(0xa9aeb6, 0.85, 0.38),
    steel: std(0x8e949e, 0.95, 0.25),
    darksteel: std(0x3c4048, 0.9, 0.35),
    gold: std(0xd9ab45, 1.0, 0.24),
    brass: std(0xc89b3c, 1.0, 0.3),
    ptfe: std(0xf2f2ee, 0.0, 0.5),
    panel: std(0xd2d6dc, 0.25, 0.5),
    key: std(0x9aa1ab, 0.2, 0.5),
    keydark: std(0x2c3038, 0.2, 0.55),
    dark: std(0x30343c, 0.35, 0.55),
    body: std(0x575d67, 0.45, 0.5),
    bezel: std(0x15171b, 0.3, 0.5),
    pcb: std(0x1d6a3c, 0.1, 0.65),
    glass: std(0xcfeeff, 0.0, 0.03, { transparent: true, opacity: 0.32 }),
    rubber: std(0x0e0f11, 0.0, 0.92),
    led: std(0x30ff70, 0, 0.4, { emissive: 0x30ff70, emissiveIntensity: 1.5 }),
    ledAmber: std(0xffb020, 0, 0.4, { emissive: 0xffb020, emissiveIntensity: 1.2 }),
    ledOff: std(0x24302a, 0, 0.5),
    red: std(0xb7312c, 0.2, 0.45),
    blue: std(0x2b62c8, 0.2, 0.45),
    apc: std(0x2f9e52, 0.2, 0.45),
    table: std(0x2b2e34, 0.6, 0.45),
    edge: std(0x121317, 0.1, 0.85),
    shelf: std(0x8d939c, 0.75, 0.38),
    floor: std(0x16181c, 0.0, 0.95),
    jacketY: std(0xf2c81e, 0.05, 0.55),
  };
}

const JACKET = { singlemode: 0xf2c81e, multimode: 0x2fc2c9, electrical: 0x15161a, data: 0x8c93a3, bias: 0x8e5bd9, unknown: 0x777777 };
const RADIUS = { optical: 0.0016, electrical: 0.0026, data: 0.002, unknown: 0.002 };
const GLOW_COLOR = new THREE.Color('#f08a5d');

// ---- primitives (box: origin at the bottom centre; cylinders centred) --------------------------
function shade(m) {
  m.castShadow = m.receiveShadow = true;
  return m;
}
function box(w, h, d, mat, x = 0, y = 0, z = 0) {
  const m = shade(new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat));
  m.position.set(x, y + h / 2, z);
  return m;
}
function rbox(w, h, d, mat, r = 0.004, x = 0, y = 0, z = 0) {
  const rr = Math.max(0.0002, Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4, d / 2 - 1e-4));
  const m = shade(new THREE.Mesh(new RoundedBoxGeometry(w, h, d, 3, rr), mat));
  m.position.set(x, y + h / 2, z);
  return m;
}
/** Cylinder along y (axis 'y'), x or z, centred at (x, y, z); r1 ≠ r0 gives a cone. */
function cyl(r, len, mat, x = 0, y = 0, z = 0, axis = 'y', seg = 24, r1 = r) {
  const m = shade(new THREE.Mesh(new THREE.CylinderGeometry(r1, r, len, seg), mat));
  if (axis === 'x') m.rotation.z = -Math.PI / 2;
  if (axis === 'z') m.rotation.x = Math.PI / 2;
  m.position.set(x, y, z);
  return m;
}
function texture(canvas, repeat) {
  if (!canvas) return null;
  const t = new THREE.CanvasTexture(canvas);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  if (repeat) {
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    t.repeat.set(...repeat);
  }
  return t;
}
/** Screen material: self-lit picture. */
function screenMat(canvas) {
  const t = texture(canvas);
  if (!t) return std(0x0a1410, 0.1, 0.4);
  return new THREE.MeshStandardMaterial({ map: t, emissive: 0xffffff, emissiveMap: t, emissiveIntensity: 0.9, roughness: 0.25, metalness: 0 });
}
/** A flat decal (printed text, sticker) of w × h facing +z (rotate for other faces). */
function decal(canvas, w, h, x, y, z, rot = [0, 0, 0], opts = {}) {
  const t = texture(canvas);
  if (!t) return new THREE.Group();
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshStandardMaterial({ map: t, transparent: !opts.opaque, roughness: 0.6, metalness: 0, depthWrite: !!opts.opaque, polygonOffset: true, polygonOffsetFactor: -2 }));
  m.position.set(x, y, z);
  m.rotation.set(...rot);
  m.receiveShadow = true;
  return m;
}
function screen(canvas, w, h, x, y, z) {
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), screenMat(canvas));
  m.position.set(x, y, z);
  return m;
}
function canvasFor(w, h, draw) {
  const c = S.makeCanvas(w, h);
  if (c) draw(c.getContext('2d'), w, h);
  return c;
}

// ---- small hardware (shared geometries per bench) ----------------------------------------------
function hardware(M) {
  const G = {
    screwHead: new THREE.CylinderGeometry(0.0045, 0.0045, 0.004, 16),
    screwHex: new THREE.CylinderGeometry(0.0021, 0.0021, 0.0012, 6),
    key: new RoundedBoxGeometry(0.011, 0.0065, 0.004, 2, 0.0012),
    softkey: new RoundedBoxGeometry(0.012, 0.0055, 0.004, 2, 0.001),
    ridge: new THREE.BoxGeometry(0.0015, 0.0018, 1),
    slot: new THREE.BoxGeometry(0.003, 1, 0.0006),
    hex6: new THREE.CylinderGeometry(0.0045, 0.0045, 0.004, 6),
    pin: new THREE.CylinderGeometry(0.00035, 0.00035, 0.007, 6),
    fin: new THREE.BoxGeometry(1, 1, 0.0016),
    pulse: new THREE.SphereGeometry(1, 8, 6),
  };
  /** Socket-head cap screw standing at (x, y, z) on a surface. */
  const screw = (x, y, z) => {
    const g = new THREE.Group();
    const h = shade(new THREE.Mesh(G.screwHead, M.darksteel));
    h.position.y = 0.002;
    const s = new THREE.Mesh(G.screwHex, M.black);
    s.position.y = 0.0036;
    g.add(h, s);
    g.position.set(x, y, z);
    return g;
  };
  /** Rotary knob facing +z with grip ridges and an indicator, turned to `frac` (0 … 1 of 270°). */
  const knob = (r, depth, x, y, z, frac = 0.5) => {
    const g = new THREE.Group();
    g.add(cyl(r, depth, M.black, 0, 0, depth / 2, 'z', 32));
    g.add(cyl(r * 0.78, 0.0015, M.brushed, 0, 0, depth + 0.0007, 'z', 32));
    const n = 18;
    for (let i = 0; i < n; i++) {
      const m = shade(new THREE.Mesh(G.ridge, M.black));
      const a = (i / n) * 2 * Math.PI;
      m.scale.set(1, 1, depth * 0.95);
      m.rotation.z = a;
      m.position.set(Math.cos(a) * r, Math.sin(a) * r, depth / 2);
      g.add(m);
    }
    g.add(box(0.0012, r * 0.6, 0.0006, M.panel, 0, r * 0.15, depth + 0.0016));
    g.position.set(x, y, z);
    g.rotation.z = (0.75 - 1.5 * Math.max(0, Math.min(1, frac))) * Math.PI;
    return g;
  };
  return { G, screw, knob };
}

// ---- connectors -------------------------------------------------------------------------------
/** A jack on a part: FC/APC bulkhead adapter (optical), SMA (electrical), USB-style (data). */
function jack(M, H, domain, p, dir, edgeLaunch = false) {
  const g = new THREE.Group();
  // Built along +z, then turned to `dir`.
  if (domain === 'optical') {
    g.add(box(0.013, 0.013, 0.0022, M.alu, 0, -0.0065, 0));
    g.add(cyl(0.0042, 0.011, M.alu, 0, 0, 0.0055, 'z', 20));
    g.add(cyl(0.0032, 0.004, M.apc, 0, 0, 0.0115, 'z', 16));
  } else if (domain === 'electrical') {
    if (edgeLaunch) g.add(box(0.008, 0.0016, 0.007, M.gold, 0, -0.0035, -0.002));
    const nut = shade(new THREE.Mesh(H.G.hex6, M.gold));
    nut.rotation.x = Math.PI / 2;
    nut.position.z = 0.002;
    g.add(nut);
    g.add(cyl(0.0032, 0.008, M.gold, 0, 0, 0.007, 'z', 20));
    g.add(cyl(0.0012, 0.0082, M.ptfe, 0, 0, 0.0072, 'z', 12));
  } else {
    g.add(box(0.012, 0.0045, 0.008, M.steel, 0, -0.00225, 0.004));
  }
  g.position.set(...p);
  g.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), new THREE.Vector3(...dir));
  return g;
}

// ---- building blocks ----------------------------------------------------------------------------
const nm = (v) => `${(v * 1e9).toFixed(2)} nm`;

/**
 * A bench-top instrument facing +z: rounded body, recessed screen with softkeys, keypad and a
 * rotary knob, power switch, printed name, side vents, handles and tilt feet.
 * opts: { name, sub, body, screenFrac, keypad }.
 */
function instrument(M, H, w, h, d, drawScreen, opts = {}) {
  const g = new THREE.Group();
  const body = opts.body ?? M.body;
  g.add(rbox(w, h, d, body, 0.008));
  // Front frame and panel.
  const f = d / 2;
  g.add(rbox(w + 0.006, h + 0.006, 0.012, M.bezel, 0.004, 0, -0.003, f - 0.004));
  g.add(box(w * 0.97, h * 0.93, 0.002, M.dark, 0, h * 0.035 - 0.003, f + 0.002));
  const sw = w * (opts.screenFrac ?? 0.6), sh = h * 0.58;
  const sx = -w / 2 + w * 0.05 + sw / 2, sy = h * 0.48;
  // Recessed screen: bezel frame around it.
  const fr = 0.006;
  g.add(box(sw + 2 * fr, fr, 0.004, M.bezel, sx, sy + sh / 2, f + 0.003));
  g.add(box(sw + 2 * fr, fr, 0.004, M.bezel, sx, sy - sh / 2 - fr, f + 0.003));
  g.add(box(fr, sh, 0.004, M.bezel, sx - sw / 2 - fr / 2, sy - sh / 2, f + 0.003));
  g.add(box(fr, sh, 0.004, M.bezel, sx + sw / 2 + fr / 2, sy - sh / 2, f + 0.003));
  const c = canvasFor(640, Math.round((640 * sh) / sw), drawScreen);
  const sm = screen(c, sw, sh, sx, sy, f + 0.0032);
  g.add(sm);
  opts.onScreen?.(c, sm);
  // Softkeys: a column right of the screen and a row below it.
  for (let i = 0; i < 6; i++) {
    const k = shade(new THREE.Mesh(H.G.softkey, M.keydark));
    k.position.set(sx + sw / 2 + fr + 0.011, sy + sh / 2 - 0.008 - (i * (sh - 0.01)) / 5.5, f + 0.005);
    g.add(k);
  }
  for (let i = 0; i < 6; i++) {
    const k = shade(new THREE.Mesh(H.G.softkey, M.keydark));
    k.position.set(sx - sw / 2 + 0.012 + (i * (sw - 0.024)) / 5, sy - sh / 2 - fr - 0.008, f + 0.005);
    g.add(k);
  }
  // Keypad and knob on the right panel.
  const px0 = sx + sw / 2 + fr + 0.028, px1 = w / 2 - 0.016;
  if (px1 - px0 > 0.03) {
    const cols = 3, rows = opts.keypad ?? 4;
    for (let i = 0; i < cols; i++) for (let j = 0; j < rows; j++) {
      const k = shade(new THREE.Mesh(H.G.key, j === 0 ? M.key : M.panel));
      k.position.set(px0 + ((px1 - px0) * (i + 0.5)) / cols, h * 0.82 - j * 0.014, f + 0.005);
      g.add(k);
    }
    const kn = H.knob(Math.min(0.016, (px1 - px0) * 0.3), 0.012, (px0 + px1) / 2, h * 0.82 - rows * 0.014 - 0.024, f + 0.003, opts.knobFrac ?? 0.5);
    if (opts.control) kn.userData.control = opts.control;
    g.add(kn);
  }
  // Power switch and LED, bottom left.
  g.add(rbox(0.014, 0.01, 0.006, M.keydark, 0.002, -w / 2 + 0.02, 0.012, f + 0.001));
  g.add(cyl(0.0022, 0.002, M.led, -w / 2 + 0.036, 0.019, f + 0.004, 'z', 12));
  // Printed name, top left, and the setting.
  // Between the screen's top bezel and the top of the panel.
  const name = X.printed([{ text: opts.name ?? '', bold: true }, ...(opts.sub ? [{ text: opts.sub, bold: false, color: '#b8c0cc' }] : [])], { w: 512, h: 96, fg: '#eef1f5' });
  const top = sy + sh / 2 + fr, room = h * 0.955 - top;
  const nw = Math.min(w * 0.55, 0.22, (room * 0.9 * 512) / 96);
  g.add(decal(name, nw, nw * (96 / 512), -w / 2 + w * 0.05 + nw / 2, top + room / 2, f + 0.0032));
  // Side vents.
  const vt = texture(X.vents(12, 4));
  if (vt) {
    for (const s of [-1, 1]) {
      const v = new THREE.Mesh(new THREE.PlaneGeometry(d * 0.6, h * 0.35), new THREE.MeshStandardMaterial({ map: vt, transparent: true, roughness: 0.8, polygonOffset: true, polygonOffsetFactor: -2 }));
      v.position.set(s * (w / 2 + 0.0005), h * 0.55, -d * 0.1);
      v.rotation.y = s * Math.PI / 2;
      g.add(v);
    }
  }
  // Handles with brackets on both sides, near the front.
  for (const s of [-1, 1]) {
    const pts = [[0, h * 0.28, 0], [s * 0.018, h * 0.36, 0], [s * 0.022, h * 0.5, 0], [s * 0.018, h * 0.64, 0], [0, h * 0.72, 0]].map((q) => new THREE.Vector3(...q));
    const tube = shade(new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 16, 0.004, 8), M.dark));
    tube.position.set(s * (w / 2 + 0.002), 0, f - 0.03);
    g.add(tube);
    for (const yy of [h * 0.28, h * 0.72]) g.add(box(0.006, 0.014, 0.014, M.anod, s * (w / 2 + 0.002), yy - 0.007, f - 0.03));
  }
  // Feet: rubber pads at the back, tilt feet at the front.
  for (const sx2 of [-1, 1]) {
    g.add(box(0.03, 0.007, 0.03, M.rubber, sx2 * (w / 2 - 0.03), -0.007, -d / 2 + 0.03));
    const foot = box(0.026, 0.006, 0.03, M.rubber, 0, 0, 0);
    foot.position.set(sx2 * (w / 2 - 0.03), -0.009, d / 2 - 0.025);
    foot.rotation.x = 0.35;
    g.add(foot);
  }
  return g;
}

/** Fiber spool lying flat: flanges with spokes, wound fiber, hub, printed label on the winding. */
function spool(M, H, color, r, h, lines) {
  const g = new THREE.Group();
  const tex = texture(X.winding(`#${new THREE.Color(color).getHexString()}`), [6, Math.max(1, h / 0.01)]);
  const wind = tex ? new THREE.MeshStandardMaterial({ map: tex, roughness: 0.5, metalness: 0.05 }) : std(color, 0.05, 0.55);
  g.add(cyl(r * 0.9, h - 0.007, wind, 0, h / 2, 0, 'y', 48));
  for (const y of [0.0018, h - 0.0018]) {
    const ring = shade(new THREE.Mesh(new THREE.CylinderGeometry(r, r, 0.0035, 48, 1, true), M.alu));
    ring.position.y = y;
    g.add(ring);
    const flange = shade(new THREE.Mesh(new THREE.RingGeometry(r * 0.62, r, 48), new THREE.MeshStandardMaterial({ color: 0xc3c8d0, metalness: 0.9, roughness: 0.3, side: THREE.DoubleSide })));
    flange.rotation.x = -Math.PI / 2;
    flange.position.y = y + 0.00175;
    g.add(flange);
    const f2 = flange.clone();
    f2.position.y = y - 0.00175;
    g.add(f2);
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * 2 * Math.PI;
      const sp = box(r * 0.3, 0.0035, r * 0.12, M.alu, 0, 0, 0);
      sp.position.set(Math.cos(a) * r * 0.47, y - 0.00175, Math.sin(a) * r * 0.47);
      sp.rotation.y = -a;
      g.add(sp);
    }
  }
  g.add(cyl(r * 0.34, h + 0.003, M.anod, 0, h / 2, 0, 'y', 32));
  g.add(cyl(r * 0.12, h + 0.004, M.black, 0, h / 2, 0, 'y', 24));
  // Label sticker on the winding, facing the viewer.
  const lab = X.printed(lines, { w: 512, h: 160, bg: '#f4f5f2', fg: '#15171b', border: '#c8cbd0' });
  g.add(decal(lab, r * 0.9, r * 0.9 * (160 / 512), 0, h / 2, r * 0.9 + 0.0006, [0, 0, 0], { opaque: true }));
  // Fiber ends leaving the spool towards the connectors.
  return g;
}

/** Contact shadow under a part (soft dark blob on the table). */
function contact(sh, w, d) {
  if (!sh) return null;
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w * 1.35 + 0.02, d * 1.35 + 0.02), sh);
  m.rotation.x = -Math.PI / 2;
  m.position.y = 0.0006;
  m.renderOrder = -1;
  return m;
}

/** Fiber collimator on a mini post at (x, y): barrel with a lens. */
function collimator(M, x, y, toward = 1) {
  const g = new THREE.Group();
  g.add(cyl(0.0048, 0.026, M.alu, 0, 0, 0, 'x', 20));
  g.add(cyl(0.0035, 0.002, M.glass, toward * 0.0135, 0, 0, 'x', 16));
  g.add(cyl(0.0022, 0.01, M.black, -toward * 0.017, 0, 0, 'x', 12, 0.0016));
  g.position.set(x, y, 0);
  return g;
}

/** Post, post holder and base for free-space optics, top at height `top`. */
function post(M, H, x, top, z = 0) {
  const g = new THREE.Group();
  g.add(rbox(0.024, 0.005, 0.034, M.anod, 0.002, 0, 0, 0));
  g.add(H.screw(0, 0.005, 0.011));
  g.add(cyl(0.0063, top * 0.45, M.anod, 0, 0.005 + top * 0.225, 0, 'y', 24));
  g.add(cyl(0.0042, top * 0.55, M.steel, 0, 0.005 + top * 0.45 + top * 0.25, 0, 'y', 20));
  g.add(cyl(0.0022, 0.008, M.darksteel, 0.0068, 0.005 + top * 0.4, 0, 'x', 10)); // thumbscrew
  g.position.set(x, 0, z);
  return g;
}

/**
 * Handheld optical power meter standing on its kickstand: a rubber bumper, a large backlit LCD
 * with the reading in big digits, softkeys and a navigation pad; the fiber adapter (the input
 * jack) at the bottom of the front, the sensor port on top. Origin: bottom centre, front at +d/2.
 */
function powerMeter(M, H, w, h, d, watts) {
  const g = new THREE.Group();
  const bd = 0.04, zc = d / 2 - bd / 2, f = d / 2;
  // Boxes by their centre (rbox and box take the bottom).
  const rc = (bw, bh, bdd, mat, r, x, yc, z) => rbox(bw, bh, bdd, mat, r, x, yc - bh / 2, z);
  const bc = (bw, bh, bdd, mat, x, yc, z) => box(bw, bh, bdd, mat, x, yc - bh / 2, z);
  g.add(rc(w, h, bd, M.body, 0.012, 0, h / 2, zc));
  // Rubber bumper: bands at top and bottom, grips on the sides.
  for (const y of [0.014, h - 0.014]) g.add(rc(w + 0.01, 0.028, bd + 0.008, M.rubber, 0.01, 0, y, zc));
  for (const s of [-1, 1]) g.add(rc(0.008, h * 0.62, bd * 0.85, M.rubber, 0.003, s * (w / 2 + 0.002), h / 2, zc));
  // Front panel.
  g.add(rc(w * 0.92, h * 0.8, 0.003, M.dark, 0.001, 0, h / 2, f - 0.0005));
  // Display: 4:3, near the top, in a bezel.
  const sw = w * 0.8, sh = sw * 0.75, sy = h - 0.032 - sh / 2;
  g.add(rc(sw + 0.01, sh + 0.01, 0.003, M.bezel, 0.001, 0, sy, f + 0.0008));
  const c = canvasFor(480, 360, (x, cw, ch) => S.drawPowerMeter(x, cw, ch, watts));
  g.add(screen(c, sw, sh, 0, sy, f + 0.0026));
  // Name, softkeys, navigation pad and power key.
  const ly = sy - sh / 2 - 0.011;
  g.add(decal(X.printed([{ text: 'OPTICAL POWER METER', bold: true }], { w: 512, h: 64, fg: '#e8ebf0', align: 'center' }), sw * 0.8, sw * 0.1, 0, ly, f + 0.0012));
  for (let i = 0; i < 4; i++) {
    const k = shade(new THREE.Mesh(H.G.softkey, M.keydark));
    k.position.set(-sw / 2 + (sw * (i + 0.5)) / 4, ly - 0.012, f + 0.002);
    g.add(k);
  }
  const ny = ly - 0.04;
  g.add(cyl(0.014, 0.003, M.keydark, w * 0.18, ny, f + 0.001, 'z', 32));
  g.add(cyl(0.006, 0.004, M.key, w * 0.18, ny, f + 0.002, 'z', 24));
  for (const [dx, dy] of [[0, 1], [0, -1], [1, 0], [-1, 0]]) g.add(bc(0.004, 0.004, 0.003, M.key, w * 0.18 + dx * 0.0105, ny + dy * 0.0105, f + 0.0025));
  g.add(rc(0.016, 0.01, 0.004, M.key, 0.002, -w * 0.22, ny + 0.008, f + 0.001));
  g.add(cyl(0.0035, 0.003, M.red, -w * 0.22, ny - 0.01, f + 0.002, 'z', 16)); // power key
  g.add(cyl(0.0018, 0.002, M.led, -w * 0.22 + 0.012, ny - 0.01, f + 0.002, 'z', 10));
  // Sensor port (D-sub) on top.
  g.add(rc(0.032, 0.007, 0.013, M.steel, 0.002, 0, h + 0.003, zc));
  for (const s of [-1, 1]) g.add(cyl(0.0022, 0.006, M.steel, s * 0.021, h + 0.003, zc, 'y', 10));
  // Kickstand from the back down to the shelf.
  const top = [h * 0.7, zc - bd / 2], foot = [0.002, -d / 2 + 0.003];
  const len = Math.hypot(top[0] - foot[0], top[1] - foot[1]);
  const ks = bc(w * 0.55, len, 0.004, M.dark, 0, (top[0] + foot[0]) / 2, (top[1] + foot[1]) / 2);
  ks.rotation.x = Math.atan2(top[1] - foot[1], top[0] - foot[0]);
  g.add(ks);
  return g;
}

/**
 * A desktop monitor of w × d footprint and height h on a stand, showing `canvas` (3:2). The
 * group's origin is the centre of the stand's base; the screen faces +z.
 */
function monitor(M, w, h, d, canvas) {
  const g = new THREE.Group();
  const sw = w * 0.94, sh = (sw * 2) / 3; // 3:2 panel
  const cy = h - sh / 2 - 0.012; // panel centre height
  // Base plate and neck.
  g.add(rbox(w * 0.42, 0.008, d * 0.75, M.dark, 0.003, 0, 0, 0));
  g.add(rbox(0.04, cy - 0.02, 0.016, M.dark, 0.004, 0, 0.006, -d * 0.12));
  // Panel: housing, bezel and screen, slightly tilted back.
  const panel = new THREE.Group();
  panel.add(rbox(sw + 0.014, sh + 0.016, 0.018, M.dark, 0.004, 0, -(sh + 0.016) / 2, 0));
  panel.add(rbox(sw + 0.006, sh + 0.008, 0.002, M.bezel, 0.002, 0, -(sh + 0.008) / 2, 0.009));
  const scr = screen(canvas, sw, sh, 0, 0, 0.0102);
  if (scr.material.map) scr.material.map.anisotropy = 4;
  panel.add(scr);
  panel.add(cyl(0.0018, 0.002, M.led, sw / 2 - 0.006, -sh / 2 - 0.0055, 0.0105, 'z', 10)); // power LED
  panel.position.set(0, cy, -d * 0.12 + 0.012);
  panel.rotation.x = -0.08;
  g.add(panel);
  g.userData.screen = scr;
  return g;
}

/**
 * A laptop of w × d footprint with its lid (height h) open, showing `canvas` (3:2). The group's
 * origin is the centre of the base on the table.
 */
function laptop(M, w, h, d, canvas) {
  const g = new THREE.Group();
  const kb = texture(X.keyboard());
  const deck = kb ? new THREE.MeshStandardMaterial({ map: kb, roughness: 0.55, metalness: 0.3 }) : M.dark;
  const base = shade(new THREE.Mesh(new RoundedBoxGeometry(w, 0.014, d, 3, 0.004), [M.dark, M.dark, deck, M.dark, M.dark, M.dark]));
  base.position.y = 0.007;
  g.add(base);
  const lid = new THREE.Group();
  lid.add(rbox(w, h * 0.9, 0.007, M.dark, 0.003, 0, 0, 0));
  const scr = screen(canvas, w * 0.9, h * 0.78, 0, h * 0.46, 0.0037);
  if (scr.material.map) scr.material.map.anisotropy = 4;
  lid.add(scr);
  g.userData.screen = scr;
  lid.position.set(0, 0.014, -d / 2 + 0.004);
  lid.rotation.x = -0.28;
  g.add(lid);
  g.add(cyl(0.004, w * 0.7, M.black, 0, 0.014, -d / 2 + 0.004, 'x', 12)); // hinge
  return g;
}

/**
 * Beam-profiler software on the camera's monitor (480 × 320): the camera image (square, nearest-neighbour)
 * on the left, the readouts on the right. `r` is the camera report (or nothing before a run).
 */
function drawProfiler(x, cw, ch, r, id = '') {
  x.fillStyle = '#10141d';
  x.fillRect(0, 0, cw, ch);
  // Title bar: the camera's name, large enough to read on the bench.
  x.fillStyle = '#1f2636';
  x.fillRect(0, 0, cw, 38);
  x.textBaseline = 'middle';
  x.fillStyle = '#f6a03a';
  x.font = 'bold 24px sans-serif';
  x.fillText(id || 'camera', 8, 19);
  const iw = x.measureText(id || 'camera').width;
  x.fillStyle = '#c9d3e6';
  x.font = '15px sans-serif';
  x.fillText(`Beam profiler · ${r?.sensor === 'ingaas' ? 'InGaAs' : 'CMOS'} camera`, 20 + iw, 20);
  const top = 44;
  const s = ch - top - 6;
  if (!r?.image) {
    x.fillStyle = '#000';
    x.fillRect(6, top, s, s);
    x.fillStyle = '#8a93a8';
    x.font = '13px sans-serif';
    x.fillText('No image yet', 6 + s / 2 - 40, top + s / 2);
    return;
  }
  const img = S.makeCanvas(r.pixels, r.pixels);
  drawCamera(img, r, { mode: 'color', lut: LUT, scaleBar: true });
  x.imageSmoothingEnabled = false;
  x.drawImage(img, 6, top, s, s);
  const um = (v) => (v * 1e6).toFixed(1);
  const rows = [
    ['Power', `${(10 * Math.log10(r.power / 1e-3)).toFixed(2)} dBm`],
    ['D4σ x', `${um(r.d4sigma[0])} µm`],
    ['D4σ y', `${um(r.d4sigma[1])} µm`],
    ['Centroid', `${um(r.centroid[0])}, ${um(r.centroid[1])} µm`],
    ['Speckle', r.speckle_contrast.toFixed(2)],
    ['Exposure', r.exposure >= 1e-3 ? `${(r.exposure * 1e3).toFixed(2)} ms` : `${(r.exposure * 1e6).toFixed(1)} µs`],
    ['λ', `${(r.wavelength * 1e9).toFixed(0)} nm`],
  ];
  const x0 = 14 + s;
  x.font = '13px sans-serif';
  rows.forEach(([k, v], i) => {
    const y = top + 14 + i * 26;
    x.fillStyle = '#8a93a8';
    x.fillText(k, x0, y);
    x.fillStyle = '#b9d7ff';
    x.fillText(v, x0, y + 12);
  });
  if (r.saturated_pixels) {
    x.fillStyle = '#ff6b6b';
    x.fillText(`${r.saturated_pixels} px saturated`, x0, ch - 14);
  }
}

/** A visible collimated beam between x0 and x1 at height y (brightness from the power). */
function beam(x0, x1, y, k) {
  const m = new THREE.Mesh(new THREE.CylinderGeometry(0.0009, 0.0009, Math.abs(x1 - x0), 10),
    new THREE.MeshBasicMaterial({ color: GLOW_COLOR, transparent: true, opacity: 0.15 + 0.65 * k, blending: THREE.AdditiveBlending, depthWrite: false }));
  m.rotation.z = Math.PI / 2;
  m.position.set((x0 + x1) / 2, y, 0);
  return m;
}

/** Evaluation board: PCB with traces and silkscreen, standoffs. pads: [u, v] (0…1). */
function board(M, H, w, d, pads, labels) {
  const g = new THREE.Group();
  const c = X.pcb(pads, labels);
  const t = texture(c);
  const top = t ? new THREE.MeshStandardMaterial({ map: t, roughness: 0.55, metalness: 0.15 }) : M.pcb;
  const slab = shade(new THREE.Mesh(new THREE.BoxGeometry(w, 0.0016, d), [M.pcb, M.pcb, top, M.pcb, M.pcb, M.pcb]));
  slab.position.y = 0.0068;
  g.add(slab);
  for (const sx of [-1, 1]) for (const sz of [-1, 1]) {
    g.add(cyl(0.0022, 0.006, M.brass, sx * (w / 2 - 0.004), 0.003, sz * (d / 2 - 0.004), 'y', 6));
    const sc = H.screw(sx * (w / 2 - 0.004), 0.0076, sz * (d / 2 - 0.004));
    sc.scale.setScalar(0.6);
    g.add(sc);
  }
  return g;
}

/** Butterfly laser package with 14 pins and a fiber boot, on top of `y`. */
function butterfly(M, H, y, len = 0.03) {
  const g = new THREE.Group();
  g.add(rbox(len, 0.009, 0.013, M.gold, 0.0008, 0, y, 0));
  g.add(box(len * 0.9, 0.0008, 0.012, M.brushed, 0, y + 0.009, 0));
  for (let i = 0; i < 7; i++) for (const s of [-1, 1]) {
    const p = shade(new THREE.Mesh(H.G.pin, M.gold));
    p.rotation.x = Math.PI / 2;
    p.position.set(-len * 0.38 + (i * len * 0.76) / 6, y + 0.003, s * 0.01);
    g.add(p);
  }
  for (const s of [-1, 1]) g.add(box(0.006, 0.0012, 0.022, M.gold, s * (len / 2 + 0.002), y, 0));
  g.add(cyl(0.0024, 0.016, M.black, len / 2 + 0.008, y + 0.0045, 0, 'x', 12, 0.0013));
  return g;
}

// ---- controls ----------------------------------------------------------------------------------
const fracOf = (c, v) => ((v ?? c.def) - c.min) / (c.max - c.min);
/** Mark `obj` as the control of part `p` (paddle index `i` for the controller). */
function ctl(obj, p, i = null) {
  const list = controlsOf(p.kind, p.params, p.id);
  const c = list[i ?? 0];
  if (c) obj.userData.control = c;
  return obj;
}

// ---- parts -------------------------------------------------------------------------------------
/** 3D model of a part. ctx: { M, H, report, eyes, display, inPower, settings, shadowMat }. */
function partModel(p, ctx) {
  const { M, H } = ctx;
  const r = ctx.report;
  const { w, d, h } = p;
  const q = p.params;
  const k = glow(ctx.inPower);
  switch (p.kind) {
    case 'laser': {
      const lam = 2.998e8 / (2.998e8 / (q.wavelength ?? 1550e-9) + (q.frequency_offset ?? 0));
      const g = new THREE.Group();
      g.add(rbox(w, h, d, M.body, 0.006));
      // Heat-sink fins along both sides.
      for (const s of [-1, 1]) for (let i = 0; i < 9; i++) {
        const f = shade(new THREE.Mesh(H.G.fin, M.brushed));
        f.scale.set(0.006, h * 0.7, 1);
        f.rotation.y = Math.PI / 2;
        f.position.set(s * (w / 2 + 0.003), h * 0.45, -d / 2 + 0.02 + (i * (d - 0.04)) / 8);
        g.add(f);
      }
      const f = d / 2;
      g.add(box(w * 0.96, h * 0.86, 0.003, M.dark, 0, h * 0.07, f));
      const c = canvasFor(320, 120, (x, cw, ch) => S.drawLaserPanel(x, cw, ch, [nm(lam), `${(q.power_dbm ?? 13).toFixed(1)} dBm · Δν ${((q.linewidth ?? 100e3) / 1e3).toFixed(0)} kHz`, (q.frequency_offset ?? 0) ? `offset ${((q.frequency_offset) / 1e6).toFixed(0)} MHz` : 'EMISSION ON']));
      g.add(box(w * 0.46, h * 0.5, 0.003, M.bezel, -w * 0.2, h * 0.28, f + 0.002));
      g.add(screen(c, w * 0.42, h * 0.42, -w * 0.2, h * 0.53, f + 0.0036));
      // LED row with labels, key switch, enable button, tuning knob.
      ['POWER', 'TEC', 'EMISSION'].forEach((t, i) => {
        g.add(cyl(0.0022, 0.002, i === 2 ? M.ledAmber : M.led, w * 0.07 + i * 0.022, h * 0.78, f + 0.003, 'z', 12));
        g.add(decal(X.printed([{ text: t, size: 40 }], { w: 256, h: 64, align: 'center' }), 0.02, 0.005, w * 0.07 + i * 0.022, h * 0.7, f + 0.0018));
      });
      g.add(cyl(0.0055, 0.006, M.brushed, w * 0.08, h * 0.38, f + 0.004, 'z', 20));
      g.add(box(0.0062, 0.0012, 0.002, M.black, w * 0.08, h * 0.38 - 0.0006, f + 0.0072));
      g.add(rbox(0.014, 0.009, 0.005, M.red, 0.0015, w * 0.2, h * 0.32, f + 0.0015));
      g.add(ctl(H.knob(0.009, 0.009, w * 0.37, h * 0.45, f + 0.0015, fracOf(CONTROLS.laser, q.power_dbm)), p));
      g.add(decal(X.printed([{ text: 'TUNABLE LASER', bold: true }], { w: 512, h: 72 }), w * 0.38, w * 0.38 * (72 / 512), -w * 0.22, h * 0.9, f + 0.0018));
      for (const sx of [-1, 1]) g.add(box(0.02, 0.005, 0.02, M.rubber, sx * (w / 2 - 0.02), -0.005, 0));
      return g;
    }
    case 'pump_laser': {
      const g = new THREE.Group();
      g.add(rbox(w, 0.01, d, M.alu, 0.002));
      for (let i = 0; i < 8; i++) {
        const fin = shade(new THREE.Mesh(H.G.fin, M.alu));
        fin.scale.set(w * 0.92, 0.016, 1);
        fin.position.set(0, 0.018, -d / 2 + 0.01 + (i * (d - 0.02)) / 7);
        g.add(fin);
      }
      g.add(rbox(0.05, 0.006, 0.03, M.anod, 0.001, 0, 0.026, 0)); // TEC plate
      g.add(butterfly(M, H, 0.032, 0.03));
      for (const sx of [-1, 1]) g.add(H.screw(sx * 0.02, 0.032, 0.011));
      g.add(decal(X.printed([{ text: `${((q.wavelength ?? 980e-9) * 1e9).toFixed(0)} nm PUMP`, bold: true }, `${((q.power ?? 0.1) * 1e3).toFixed(0)} mW`], { w: 384, h: 128, bg: '#b7312c', fg: '#ffffff' }), 0.04, 0.0133, 0, 0.0325, 0.0152, [-Math.PI / 2, 0, 0], { opaque: true }));
      return g;
    }
    case 'eml':
    case 'vcsel': {
      const g = board(M, H, w, d, [[0.02, 0.5], [0.98, 0.5]], [[p.kind === 'eml' ? 'EML TOSA EVB' : 'VCSEL EVB', 0.5, 0.15, 26]]);
      g.add(cyl(0.0055, 0.022, M.gold, 0.012, 0.0145, 0, 'x', 24));
      g.add(rbox(0.016, 0.01, 0.016, M.gold, 0.001, -0.008, 0.0084, 0));
      g.add(cyl(0.0024, 0.014, M.black, 0.03, 0.0145, 0, 'x', 12, 0.0014));
      return g;
    }
    case 'driver':
    case 'tia':
    case 'receiver_output':
    case 'ffe': {
      const name = { driver: 'DRIVER EVB', tia: 'TIA EVB', receiver_output: 'RX OUT', ffe: 'FFE / CDR EVB' }[p.kind];
      const g = board(M, H, w, d, [[0.02, 0.5], [0.98, 0.5]], [[name, 0.5, 0.15, 26]]);
      g.add(rbox(w * 0.32, 0.0018, d * 0.32, M.black, 0.0004, 0, 0.0076, 0));
      g.add(decal(X.printed([{ text: p.kind === 'driver' ? 'DRV' : p.kind === 'tia' ? 'TIA' : 'DSP', size: 60 }], { w: 128, h: 96, align: 'center', fg: '#9aa1ab' }), w * 0.2, w * 0.15, 0, 0.0096, 0, [-Math.PI / 2, 0, 0]));
      return g;
    }
    case 'bessel_thomson': {
      const g = new THREE.Group();
      g.add(cyl(0.0052, w * 0.7, M.gold, 0, 0.009, 0, 'x', 24));
      for (const s of [-1, 1]) {
        const n = shade(new THREE.Mesh(H.G.hex6, M.gold));
        n.rotation.z = Math.PI / 2;
        n.position.set(s * w * 0.33, 0.009, 0);
        g.add(n);
      }
      g.add(rbox(0.012, 0.004, 0.012, M.anod, 0.001));
      g.add(decal(X.printed([{ text: 'LPF', size: 60 }], { w: 128, h: 64, align: 'center', fg: '#1b1d22' }), 0.012, 0.006, 0, 0.0145, 0, [-Math.PI / 2, 0, 0]));
      return g;
    }
    case 'iq_modulator': {
      const g = new THREE.Group();
      g.add(rbox(w, 0.006, d, M.anod, 0.002));
      for (const sx of [-1, 1]) for (const sz of [-1, 1]) g.add(H.screw(sx * (w / 2 - 0.008), 0.006, sz * (d / 2 - 0.008)));
      const L = w * 0.8;
      g.add(rbox(L, 0.012, 0.024, M.gold, 0.0015, 0, 0.006, 0));
      // Mounting tabs and the ridged lid.
      for (const sx of [-1, 1]) {
        g.add(box(0.008, 0.002, 0.032, M.gold, sx * (L / 2 - 0.01), 0.006, 0));
        g.add(H.screw(sx * (L / 2 - 0.01), 0.008, 0.013));
      }
      g.add(box(L * 0.92, 0.0015, 0.02, M.brushed, 0, 0.018, 0));
      for (let i = 0; i < 6; i++) g.add(box(L * 0.9, 0.0008, 0.0012, M.alu, 0, 0.0195, -0.008 + i * 0.0032));
      // RF inputs (SMA with hex nuts) and DC bias pins along the front side.
      for (let i = 0; i < 3; i++) {
        const nut = shade(new THREE.Mesh(H.G.hex6, M.gold));
        nut.rotation.x = Math.PI / 2;
        nut.position.set(-L * 0.25 + i * L * 0.17, 0.012, 0.0145);
        g.add(nut);
        g.add(cyl(0.0032, 0.009, M.gold, -L * 0.25 + i * L * 0.17, 0.012, 0.02, 'z', 20));
        g.add(cyl(0.0011, 0.0092, M.ptfe, -L * 0.25 + i * L * 0.17, 0.012, 0.0201, 'z', 10));
      }
      for (let i = 0; i < 6; i++) {
        const pn = shade(new THREE.Mesh(H.G.pin, M.gold));
        pn.position.set(L * 0.2 + i * 0.003, 0.012, 0.0125);
        pn.rotation.x = Math.PI / 2;
        g.add(pn);
      }
      // Fiber boots with strain relief at both ends.
      for (const sx of [-1, 1]) g.add(cyl(0.0032, 0.022, M.black, sx * (L / 2 + 0.011), 0.012, 0, 'x', 14, sx > 0 ? 0.0014 : 0.0032));
      g.add(decal(X.printed([{ text: 'IQ MODULATOR', bold: true }, `Vπ ${(q.v_pi ?? 3).toFixed(1)} V · IL ${(q.insertion_loss_db ?? 5).toFixed(1)} dB`], { w: 512, h: 128, bg: '#f1f2ee', fg: '#15171b' }), L * 0.42, L * 0.42 * 0.25, -L * 0.18, 0.0198, 0, [-Math.PI / 2, 0, 0], { opaque: true }));
      return g;
    }
    case 'coherent_transmitter':
      return instrument(M, H, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'Coherent transmitter', null,
        [nm(q.wavelength ?? 1550e-9), `${(q.p_avg_dbm ?? 0).toFixed(1)} dBm`, `Δν ${((q.linewidth ?? 100e3) / 1e3).toFixed(0)} kHz`]), { name: 'COHERENT TRANSMITTER', sub: 'laser · DAC · IQ modulator', screenFrac: 0.5, keypad: 3 });
    case 'smf':
    case 'mmf':
    case 'fmf':
    case 'custom_fiber':
    case 'erbium_fiber': {
      const L = q.length ?? (p.kind === 'smf' || p.kind === 'fmf' ? 2000 : 100);
      const color = p.kind === 'erbium_fiber' ? 0xe86bd1 : p.kind === 'smf' ? 0xf2c81e : p.kind === 'fmf' ? 0x7dd96b : p.kind === 'mmf' && q.type === 'om5' ? 0x7ad957 : 0x2fc2c9;
      const len = p.kind === 'erbium_fiber' ? `${(q.length ?? 10).toFixed(0)} m` : L >= 1000 ? `${(L / 1e3).toFixed(L >= 1e4 ? 0 : 1)} km` : `${L.toFixed(0)} m`;
      const type = { smf: 'G.652.D SMF', mmf: (q.type ?? 'om4').toUpperCase() + ' MMF', fmf: 'FEW-MODE FIBER', custom_fiber: 'CUSTOM FIBER', erbium_fiber: 'Er-DOPED FIBER' }[p.kind];
      const rr = p.kind === 'erbium_fiber' ? 0.055 : L >= 1000 ? 0.08 : 0.06;
      return spool(M, H, color, rr, L >= 1000 ? h : h * 0.65, [{ text: type, bold: true }, `${len} · ${(q.attenuation_db_per_km ?? 0).toFixed(2)} dB/km`]);
    }
    case 'attenuator': {
      const g = new THREE.Group();
      g.add(rbox(w, h * 0.72, d, M.panel, 0.004));
      g.add(ctl(H.knob(0.011, 0.01, w * 0.2, h * 0.38, d / 2, fracOf(CONTROLS.attenuator, q.loss_db)), p));
      const c = canvasFor(160, 60, (x, cw, ch) => S.drawLaserPanel(x, cw, ch, [`${(q.loss_db ?? 0).toFixed(1)} dB`]));
      g.add(box(w * 0.42, h * 0.3, 0.002, M.bezel, -w * 0.18, h * 0.22, d / 2));
      g.add(screen(c, w * 0.38, h * 0.24, -w * 0.18, h * 0.37, d / 2 + 0.0012));
      g.add(decal(X.printed([{ text: 'VARIABLE ATTENUATOR', bold: true }], { w: 512, h: 64, fg: '#1b1d22' }), w * 0.8, w * 0.1, 0, h * 0.62, d / 2 + 0.0008));
      for (const sx of [-1, 1]) g.add(box(0.012, 0.004, 0.012, M.rubber, sx * (w / 2 - 0.012), -0.004, 0));
      return g;
    }
    case 'optical_isolator': {
      // A fiber isolator module: an anodized body with the direction of light printed on top.
      const g = new THREE.Group();
      g.add(rbox(w, h, d, M.anod, 0.004));
      for (const sx of [-1, 1]) g.add(cyl(0.0042, 0.012, M.alu, sx * (w / 2 - 0.004), h / 2, 0, 'x', 16));
      const il = (q.insertion_loss_db ?? 0.5).toFixed(1), iso = (q.isolation_db ?? 30).toFixed(0);
      g.add(decal(X.printed([{ text: 'ISOLATOR  ▶▶▶', bold: true }, `${iso} dB isol. · ${il} dB IL`], { w: 512, h: 128, bg: '#f1f2ee', fg: '#15171b' }), w * 0.8, w * 0.8 * 0.25, 0, h + 0.0008, 0, [-Math.PI / 2, 0, 0], { opaque: true }));
      return g;
    }
    case 'bias_controller': {
      // A small bench unit: state on its display, knob and LEDs; the outputs are on its back.
      const g = new THREE.Group();
      const locked = q.locked !== false;
      const mv = (v) => `${((v ?? 0) * 1e3).toFixed(0)} mV`;
      const lines = locked
        ? ['AUTO-BIAS · LOCKED', `residual ${mv(q.lock_residual_v ?? 0.01)}`, 'dither 1 kHz']
        : ['OPEN LOOP · DRIFT', `I ${(q.drift_i_v ?? 0.3).toFixed(2)} V  Q ${(q.drift_q_v ?? -0.24).toFixed(2)} V`, `quad ${(q.drift_quad_v ?? 0.45).toFixed(2)} V`];
      g.add(rbox(w, h, d, M.body, 0.004));
      g.add(box(w * 0.96, h * 0.88, 0.002, M.dark, 0, h * 0.06, d / 2 + 0.0015));
      const sw = w * 0.6, sh = h * 0.36, sx = -w / 2 + 0.012 + sw / 2, sy = h * 0.6;
      g.add(box(sw + 0.008, sh + 0.008, 0.003, M.bezel, sx, sy - sh / 2 - 0.004, d / 2 + 0.002));
      const c = canvasFor(320, Math.round((320 * sh) / sw), (x, cw, ch) => S.drawLaserPanel(x, cw, ch, lines));
      g.add(screen(c, sw, sh, sx, sy, d / 2 + 0.0036));
      const nw = w * 0.62;
      g.add(decal(X.printed([{ text: 'MZM BIAS CONTROLLER', bold: true }, { text: 'I · Q · quadrature', bold: false, color: '#b8c0cc' }], { w: 512, h: 96, fg: '#eef1f5' }), nw, nw * (96 / 512), -w / 2 + 0.012 + nw / 2, h * 0.2, d / 2 + 0.0026));
      g.add(H.knob(0.012, 0.011, w / 2 - 0.032, h * 0.6, d / 2 + 0.003, 0.55));
      for (let i = 0; i < 3; i++) g.add(cyl(0.0022, 0.002, i === 2 && !locked ? M.ledAmber : M.led, w / 2 - 0.044 + i * 0.012, h * 0.24, d / 2 + 0.004, 'z', 12));
      return g;
    }
    case 'camera': {
      // A camera body with an objective on a post, looking at the fiber end (input on the left).
      // Its display, a monitor with the beam-profiler software, stands on the shelf
      // (`p.display` from the layout), connected by a USB cable; the software's title names
      // the camera.
      const g = new THREE.Group();
      const cx = -w / 2 + 0.04, cy = 0.075;
      g.add(post(M, H, cx, cy - 0.022, 0));
      g.add(rbox(0.045, 0.04, 0.045, M.black, 0.004, cx + 0.01, cy - 0.02, 0));
      g.add(cyl(0.012, 0.028, M.black, cx - 0.024, cy, 0, 'x', 28));
      g.add(cyl(0.013, 0.004, M.brushed, cx - 0.036, cy, 0, 'x', 28));
      g.add(cyl(0.006, 0.002, M.glass, cx - 0.039, cy, 0, 'x', 20));
      g.add(cyl(0.0024, 0.003, M.led, cx + 0.02, cy + 0.012, 0.0226, 'z', 12));
      const sens = r?.sensor === 'ingaas' ? 'InGaAs' : 'CMOS';
      g.add(decal(X.printed([{ text: `${sens} CAMERA`, bold: true }, `${(q.magnification ?? 8).toFixed(0)}× objective`], { w: 384, h: 128, fg: '#e8ebf0' }), 0.04, 0.0133, cx + 0.01, cy, 0.0228));
      const dp = p.display;
      if (dp) {
        const c = canvasFor(480, 320, (x, cw, ch) => drawProfiler(x, cw, ch, r, p.id));
        const pc = monitor(M, dp.w, dp.h, dp.d, c);
        // The speckle movie plays on the monitor (eq:camera-drift).
        const frames = r?.image && r.movie?.length ? [r.image, ...r.movie] : null;
        if (frames && c) {
          let last = -1;
          ctx.live?.(p.id, { canvas: c, mesh: pc.userData.screen, mode: 'cursor', period: frames.length / (r.movie_fps || 8),
            draw: (x, cw, ch, ph) => {
              const i = Math.min(frames.length - 1, Math.floor(ph * frames.length));
              if (i === last) return;
              last = i;
              drawProfiler(x, cw, ch, { ...r, image: frames[i] }, p.id);
            } });
        }
        pc.position.set(dp.x - p.x, dp.y - p.y, dp.z - p.z);
        pc.userData.noBounds = true;
        g.add(pc);
        const usb = new THREE.CatmullRomCurve3(dp.cable.map(([a, b, c]) => new THREE.Vector3(a - p.x, b - p.y, c - p.z)), false, 'centripetal');
        const cord = shade(new THREE.Mesh(new THREE.TubeGeometry(usb, 96, 0.0018, 8, false), M.black));
        cord.userData.noBounds = true;
        g.add(cord);
      }
      return g;
    }
    case 'fiber_launch': {
      // A 3-axis flexure stage with micrometers, a lens on a post in front of it, the fiber
      // chuck on the stage, and the converging beam between them. Positions exaggerated
      // 1000× (µm shown as mm) so turning a micrometer visibly moves the chuck.
      const g = new THREE.Group();
      const sx = -w * 0.08;
      g.add(rbox(w * 0.62, 0.008, d * 0.9, M.anod, 0.002, sx + 0.02, 0, 0)); // base
      g.add(rbox(0.05, 0.045, 0.05, M.brushed, 0.003, sx + 0.025, 0.008, 0)); // flexure block
      for (const sxx of [-1, 1]) for (const szz of [-1, 1]) g.add(H.screw(sx + 0.025 + sxx * 0.02, 0.053, szz * 0.02));
      const top = 0.06;
      // Micrometers: Z along the beam (behind), X across (front), Y up (top).
      const mic = (len, axis, x, y, z, frac) => {
        const m = new THREE.Group();
        m.add(cyl(0.006, len * 0.6, M.alu, 0, 0, 0, axis, 20));
        const th = cyl(0.0085, len * 0.4, M.brushed, axis === 'x' ? len * 0.5 : 0, axis === 'y' ? len * 0.5 : 0, axis === 'z' ? len * 0.5 : 0, axis, 24);
        th.rotation[axis === 'x' ? 'x' : 'y'] = frac * 6 * Math.PI;
        m.add(th);
        m.position.set(x, y, z);
        return m;
      };
      const fr = (path, v) => { const c = CONTROLS.fiber_launch.find((x) => x.path === path); return ((v ?? 0) - c.min) / (c.max - c.min); };
      g.add(ctl(mic(0.03, 'x', sx + 0.065, 0.03, 0, fr('z', q.z)), p, 2)); // Z: along the beam (+x on the table)
      g.add(ctl(mic(0.03, 'z', sx + 0.025, 0.03, 0.035, fr('x', q.x)), p, 0)); // X: across, towards the viewer
      g.add(ctl(mic(0.025, 'y', sx + 0.025, 0.054, -0.012, fr('y', q.y)), p, 1)); // Y: up
      // Fiber chuck on the stage, moved by the stage position (×1000).
      const chuck = new THREE.Group();
      chuck.add(rbox(0.026, 0.014, 0.026, M.anod, 0.002, 0, 0, 0));
      chuck.add(cyl(0.0045, 0.022, M.alu, -0.012, 0.007, 0, 'x', 20));
      chuck.add(cyl(0.0032, 0.004, M.apc, -0.024, 0.007, 0, 'x', 16));
      chuck.position.set(sx + 0.025 + (q.z ?? 0) * 100, 0.053 + (q.y ?? 0) * 1000, (q.x ?? 0) * 1000);
      g.add(chuck);
      // Lens mount on a post, with the two tilt screws.
      const lx = -w / 2 + 0.018;
      g.add(post(M, H, lx, top - 0.012));
      const mount = new THREE.Group();
      mount.add(rbox(0.008, 0.032, 0.032, M.anod, 0.002, 0, -0.016, 0));
      mount.add(cyl(0.0075, 0.009, M.black, 0.002, 0, 0, 'x', 24));
      mount.add(cyl(0.0068, 0.0012, M.glass, 0.007, 0, 0, 'x', 24));
      mount.position.set(lx, top + 0.0, 0);
      mount.rotation.z = (q.tilt_x ?? 0) * 5;
      mount.rotation.y = (q.tilt_y ?? 0) * 5;
      g.add(mount);
      g.add(ctl(cyl(0.002, 0.012, M.darksteel, lx - 0.008, top + 0.012, 0.012, 'x', 10), p, 3));
      g.add(ctl(cyl(0.002, 0.012, M.darksteel, lx - 0.008, top - 0.012, -0.012, 'x', 10), p, 4));
      // The beam: a cone from the lens aperture to the focus at the fiber.
      const k = glow(ctx.inPower);
      const L = (sx + 0.025 - 0.024) - (lx + 0.007);
      const cone = new THREE.Mesh(new THREE.CylinderGeometry(0.0006, 0.005, Math.max(0.01, L), 20, 1, true),
        new THREE.MeshBasicMaterial({ color: 0xf08a5d, transparent: true, opacity: 0.12 + 0.5 * k, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide }));
      cone.rotation.z = Math.PI / 2;
      cone.position.set(lx + 0.007 + L / 2, top + 0.0, 0);
      g.add(cone);
      g.add(decal(X.printed([{ text: 'FIBER LAUNCH', bold: true }, `f ${((q.focal_length ?? 11e-3) * 1e3).toFixed(1)} mm · 3-axis stage`], { w: 512, h: 128, fg: '#e8ebf0' }), 0.05, 0.0125, sx + 0.02, 0.0085, d * 0.36, [-Math.PI / 2, 0, 0]));
      return g;
    }
    case 'connector': {
      const g = new THREE.Group();
      g.add(box(0.014, 0.014, 0.003, M.alu, 0, 0.002, 0));
      g.add(cyl(0.0045, w * 0.8, M.alu, 0, 0.009, 0, 'x', 20));
      for (const s of [-1, 1]) g.add(cyl(0.0034, 0.003, M.apc, s * w * 0.42, 0.009, 0, 'x', 16));
      return g;
    }
    case 'splitter':
    case 'combiner':
    case 'probe':
    case 'wdm_mux':
    case 'wdm_demux':
    case 'bandpass_filter': {
      const g = new THREE.Group();
      g.add(rbox(w, h * 0.45, d, M.black, 0.002));
      const n = p.kind.startsWith('wdm') ? 2 : 1;
      for (let i = 0; i < n; i++) {
        g.add(cyl(0.0028, w * 0.7, M.steel, 0, h * 0.45 + 0.0029, (i - (n - 1) / 2) * 0.011, 'x', 16));
        for (const s of [-1, 1]) g.add(cyl(0.0018, 0.008, M.black, s * (w * 0.35 + 0.004), h * 0.45 + 0.0029, (i - (n - 1) / 2) * 0.011, 'x', 10, 0.0012));
      }
      const t = { splitter: `${(q.ratios ?? [0.5, 0.5]).map((v) => Math.round(100 * v)).join(':')} COUPLER`, combiner: 'COMBINER', probe: 'TAP', wdm_mux: 'WDM MUX', wdm_demux: 'WDM DEMUX', bandpass_filter: 'BANDPASS' }[p.kind];
      g.add(decal(X.printed([{ text: t, bold: true }], { w: 512, h: 96, fg: '#d8dce3' }), w * 0.7, w * 0.13, 0, h * 0.45 + 0.0004, d * 0.28, [-Math.PI / 2, 0, 0]));
      return g;
    }
    case 'mode_mux':
    case 'mode_demux': {
      // Photonic lantern: a taper from a fiber bundle to the few-mode fiber, in a V-groove holder.
      const g = new THREE.Group();
      g.add(rbox(w, h * 0.5, d, M.anod, 0.002));
      g.add(cyl(0.004, w * 0.5, M.glass, 0, h * 0.5 + 0.004, 0, 'x', 24, 0.0012));
      g.add(cyl(0.0042, w * 0.15, M.steel, (p.kind === 'mode_mux' ? -1 : 1) * w * 0.32, h * 0.5 + 0.004, 0, 'x', 16));
      g.add(decal(X.printed([{ text: 'PHOTONIC LANTERN', bold: true }], { w: 512, h: 72, fg: '#d8dce3' }), w * 0.75, w * 0.1, 0, h * 0.5 + 0.0004, d * 0.32, [-Math.PI / 2, 0, 0]));
      return g;
    }
    case 'edfa': {
      // 19-inch style unit: front panel with rack ears and handles.
      const ch0 = r?.channels?.[0];
      const g = instrument(M, H, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'EDFA', null,
        [ch0 ? `Gain ${ch0.gain_db.toFixed(1)} dB` : 'Erbium amplifier', ch0 ? `NF ${ch0.nf_db.toFixed(1)} dB` : '', `pump ${((q.pump_power ?? 0.1) * 1e3).toFixed(0)} mW · ${((q.pump_wavelength ?? 980e-9) * 1e9).toFixed(0)} nm`]),
      { name: 'ERBIUM-DOPED FIBER AMPLIFIER', sub: q.cladding_pump ? 'cladding pumped' : 'core pumped', screenFrac: 0.45, keypad: 3, body: M.dark,
        knobFrac: fracOf(CONTROLS.edfa, q.pump_power), control: { node: p.id, ...CONTROLS.edfa } });
      for (const s of [-1, 1]) {
        g.add(box(0.012, h, 0.003, M.brushed, s * (w / 2 + 0.008), 0, d / 2 - 0.001));
        for (const yy of [h * 0.25, h * 0.75]) g.add(cyl(0.0022, 0.004, M.black, s * (w / 2 + 0.008), yy, d / 2 + 0.001, 'z', 12));
      }
      return g;
    }
    case 'polarizer':
    case 'waveplate': {
      const g = new THREE.Group();
      const top = h * 0.75;
      g.add(post(M, H, 0, top - 0.02));
      // Rotation mount with a graduated ring; the optic turned to its set angle.
      const mount = new THREE.Group();
      mount.add(rbox(0.006, 0.042, 0.042, M.anod, 0.002, 0, -0.021, 0));
      const ringTex = texture(X.graduated());
      const face = new THREE.Mesh(new THREE.CircleGeometry(0.019, 48), ringTex ? new THREE.MeshStandardMaterial({ map: ringTex, roughness: 0.5 }) : M.anod);
      face.rotation.y = Math.PI / 2;
      face.position.x = 0.0031;
      face.rotation.z = q.angle ?? 0;
      mount.add(face);
      const optic = cyl(0.0105, 0.0022, p.kind === 'polarizer' ? std(0x6c7a8a, 0.1, 0.1, { transparent: true, opacity: 0.6 }) : M.glass, 0.0036, 0, 0, 'x', 32);
      mount.add(optic);
      mount.add(box(0.002, 0.011, 0.0015, M.red, 0.0045, 0.0105, 0));
      mount.position.set(0, top, 0);
      g.add(ctl(mount, p));
      for (const s of [-1, 1]) {
        g.add(post(M, H, s * (w / 2 - 0.016), top - 0.02, 0));
        g.add(collimator(M, s * (w / 2 - 0.016), top, -s));
      }
      g.add(beam(-w / 2 + 0.03, w / 2 - 0.03, top, k));
      return g;
    }
    case 'pbs':
    case 'pbc': {
      const g = new THREE.Group();
      const top = 0.045;
      g.add(post(M, H, 0, top - 0.016));
      g.add(rbox(0.034, 0.006, 0.034, M.anod, 0.002, 0, top - 0.017, 0)); // platform
      for (const [sx, sz] of [[0.012, 0.012], [-0.012, 0.012]]) g.add(cyl(0.0018, 0.012, M.darksteel, sx, top - 0.017, sz, 'y', 10)); // kinematic adjusters
      g.add(box(0.022, 0.022, 0.022, M.glass, 0, top - 0.011, 0));
      const diag = new THREE.Mesh(new THREE.PlaneGeometry(0.031, 0.022), std(0xa8d8ff, 0.3, 0.1, { transparent: true, opacity: 0.45, side: THREE.DoubleSide }));
      diag.position.set(0, top, 0);
      diag.rotation.y = Math.PI / 4;
      g.add(diag);
      for (const s of [-1, 1]) {
        g.add(post(M, H, s * (w / 2 - 0.014), top - 0.016, 0));
        g.add(collimator(M, s * (w / 2 - 0.014), top, -s));
      }
      g.add(beam(-w / 2 + 0.028, w / 2 - 0.028, top, k));
      return g;
    }
    case 'polarization_controller': {
      const g = new THREE.Group();
      g.add(rbox(w, 0.008, d * 0.6, M.anod, 0.002));
      for (const sx of [-1, 1]) g.add(H.screw(sx * (w / 2 - 0.008), 0.008, 0));
      const angles = q.angles ?? [0, 0, 0];
      const loops = q.loops ?? [3, 6, 3];
      const n = Math.max(1, loops.length);
      const fiber = std(0xf2c81e, 0.05, 0.55);
      for (let i = 0; i < n; i++) {
        const x = -w / 2 + ((i + 1) * w) / (n + 1);
        g.add(box(0.008, 0.012, 0.01, M.anod, x, 0.008, 0));
        const holder = new THREE.Group();
        const paddle = shade(new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.005, 40), std(i === 1 ? 0x3a3f48 : 0x2b62c8, 0.2, 0.45)));
        paddle.rotation.z = Math.PI / 2;
        paddle.position.y = 0.03;
        holder.add(paddle);
        // The fiber loops in the paddle (count from the parameters).
        for (let j = 0; j < (loops[i] ?? 3); j++) {
          const t = new THREE.Mesh(new THREE.TorusGeometry(0.022, 0.0009, 6, 40), fiber);
          t.rotation.y = Math.PI / 2;
          t.position.set(0.0032 + j * 0.0013, 0.03, 0);
          holder.add(t);
        }
        holder.position.set(x, 0.016, 0);
        holder.rotation.x = angles[i] ?? 0;
        g.add(ctl(holder, p, i));
        g.add(cyl(0.0025, 0.012, M.steel, x, 0.046, 0, 'x', 12));
      }
      g.add(cyl(0.0011, w * 0.98, fiber, 0, 0.014, 0, 'x', 8));
      return g;
    }
    case 'pin': {
      const g = new THREE.Group();
      g.add(rbox(w, h, d, M.anod, 0.003));
      g.add(decal(X.printed([{ text: 'PIN PHOTODIODE', bold: true }, `${(q.responsivity ?? 0.6).toFixed(2)} A/W`], { w: 384, h: 128, fg: '#e8ebf0' }), w * 0.8, w * 0.27, 0, h + 0.0004, 0, [-Math.PI / 2, 0, 0]));
      for (const sx of [-1, 1]) g.add(H.screw(sx * (w / 2 - 0.006), 0, d / 2 + 0.004));
      return g;
    }
    case 'coherent_frontend': {
      const g = board(M, H, w, d, [[0.02, 0.35], [0.02, 0.65], [0.98, 0.4], [0.98, 0.6]],
        [['COHERENT RX EVB', 0.5, 0.1, 26], ['SIG', 0.09, 0.22, 20], ['LO', 0.09, 0.8, 20], ['I', 0.92, 0.25, 22], ['Q', 0.92, 0.78, 22]]);
      g.add(rbox(w * 0.42, 0.011, d * 0.46, M.gold, 0.0012, 0, 0.0076, 0));
      g.add(box(w * 0.38, 0.0012, d * 0.42, M.brushed, 0, 0.0186, 0));
      g.add(decal(X.printed([{ text: 'ICR', bold: true }, '90° hybrid · BPD · TIA'], { w: 384, h: 128, fg: '#2a2d33' }), w * 0.34, w * 0.11, 0, 0.0199, 0, [-Math.PI / 2, 0, 0]));
      // Fiber pigtails from the package to the input side.
      const fiber = std(0xf2c81e, 0.05, 0.55);
      for (const sz of [-0.16, 0.16]) {
        const pts = [[-w * 0.21, 0.013, sz * d * 0.5], [-w * 0.3, 0.016, sz * d * 0.9], [-w * 0.42, 0.012, sz * d * 1.2], [-w * 0.5, 0.012, sz * d * 1.1]].map((v) => new THREE.Vector3(...v));
        g.add(shade(new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 20, 0.0009, 6), fiber)));
        g.add(cyl(0.0022, 0.012, M.black, -w * 0.21 - 0.004, 0.013, sz * d * 0.5, 'x', 10, 0.0012));
      }
      return g;
    }
    // ---- instruments on the shelf -----------------------------------------------------------
    case 'optical_spectrum_analyzer':
      return instrument(M, H, w, h, d, (x, cw, ch) => (r?.wavelength ? S.drawOsa(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'OSA', null, ['no result'])),
        { onScreen: (c, m) => r?.wavelength && c && ctx.live?.(p.id, { canvas: c, mesh: m, mode: 'sweep', draw: (x, cw, ch, sweep) => S.drawOsa(x, cw, ch, r, sweep) }), name: 'OPTICAL SPECTRUM ANALYZER', sub: `${((q.start ?? 1500e-9) * 1e9).toFixed(0)}–${((q.stop ?? 1600e-9) * 1e9).toFixed(0)} nm · RBW ${((q.rbw ?? 0.1e-9) * 1e9).toFixed(2)} nm` });
    case 'electrical_spectrum_analyzer':
      return instrument(M, H, w, h, d, (x, cw, ch) => (r?.frequency ? S.drawEsa(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'ESA', null, ['no result'])),
        { onScreen: (c, m) => r?.frequency && c && ctx.live?.(p.id, { canvas: c, mesh: m, mode: 'sweep', draw: (x, cw, ch, ph) => S.drawEsa(x, cw, ch, r, ph) }), name: 'ELECTRICAL SPECTRUM ANALYZER', sub: `0–${((ctx.settings?.baud ?? 53.125e9) * (q.stop_rel ?? 1) / 1e9).toFixed(0)} GHz` });
    case 'eye_diagram':
      return instrument(M, H, w, h, d, (x, cw, ch) => S.drawEye(x, cw, ch, r, ctx.eyes?.[p.id]),
        // Live: the streamed last symbols (rolling persistence) if the bench streams this eye,
        // else the build-up animation of the run's whole eye.
        { onScreen: (c, m) => ctx.eyes?.[p.id] && c && ctx.live?.(p.id, { canvas: c, mesh: m, mode: 'acq', build: 12, period: 16,
          draw: (x, cw, ch, ph) => {
            const st = ctx.streamOf?.(p.id);
            return st ? S.drawEye(x, cw, ch, r, st, 1) : S.drawEye(x, cw, ch, r, ctx.eyes[p.id], ph * ph);
          } }), body: M.dark, name: 'SAMPLING OSCILLOSCOPE', sub: `eye diagram · ${((ctx.settings?.baud ?? 53.125e9) / 1e9).toFixed(2)} GBd` });
    case 'pam4_analyzer':
    case 'tdecq':
      return instrument(M, H, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, p.kind === 'tdecq' ? 'TDECQ' : 'PAM-4 / NRZ analysis', ctx.display),
        { body: M.dark, name: p.kind === 'tdecq' ? 'TDECQ ANALYZER' : 'BIT-ERROR ANALYZER', sub: p.kind === 'tdecq' ? 'IEEE 802.3 method' : 'SER · BER · eye' });
    case 'coherent_dsp':
    case 'coherent_receiver':
      return instrument(M, H, w, h, d, (x, cw, ch) => (r?.density ? S.drawConstellation(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'Real-time scope + DSP', null, ['no result'])),
        { onScreen: (c, m) => r?.density && c && ctx.live?.(p.id, { canvas: c, mesh: m, mode: 'acq', draw: (x, cw, ch, ph) => S.drawConstellation(x, cw, ch, r, ph) }), body: M.dark, screenFrac: 0.62, name: p.kind === 'coherent_dsp' ? 'REAL-TIME SCOPE + COHERENT DSP' : 'COHERENT RECEIVER + DSP', sub: `${((ctx.settings?.baud ?? 32e9) / 1e9).toFixed(0)} GBd · ${r?.format ?? 'QAM'}` });
    case 'poincare_analyzer':
      return instrument(M, H, w, h, d, (x, cw, ch) => (r ? S.drawPoincare(x, cw, ch, r) : S.drawReadout(x, cw, ch, 'Polarimeter', null, ['no result'])),
        { onScreen: (c, m) => r?.trajectory?.s1?.length > 1 && c && ctx.live?.(p.id, { canvas: c, mesh: m, mode: 'cursor', period: Math.max(4, Math.min(20, r.trajectory.s1.length / (r.trajectory.sps ?? 8) / 6)), draw: (x, cw, ch, ph) => S.drawPoincare(x, cw, ch, r, ph * (r.trajectory.s1.length - 1)) }), screenFrac: 0.64, name: 'POLARIMETER', sub: 'Stokes · DOP', keypad: 3 });
    case 'power_meter':
      return powerMeter(M, H, w, h, d, r?.average_power ?? null);
    case 'iq_dac':
      return instrument(M, H, w, h, d, (x, cw, ch) => S.drawReadout(x, cw, ch, 'Arbitrary waveform generator', null,
        ['2 channels: I, Q', `${(q.v_pp ?? 1.8).toFixed(2)} Vpp · ${((q.bandwidth ?? 25e9) / 1e9).toFixed(0)} GHz`, q.pulse === 'nrz' ? 'NRZ' : `RRC β = ${(q.rolloff ?? 0.1).toFixed(2)}`]),
      { name: 'ARBITRARY WAVEFORM GENERATOR', sub: `2 ch · ${((q.bandwidth ?? 25e9) / 1e9).toFixed(0)} GHz`, knobFrac: fracOf(CONTROLS.iq_dac, q.v_pp), control: { node: p.id, ...CONTROLS.iq_dac } });
    case 'prbs13q':
      return instrument(M, H, w, h, d, (x, cw, ch) => S.drawData(x, cw, ch, p.kind, q), { screenFrac: 0.55, name: 'PATTERN GENERATOR', sub: (q.levels ?? 4) === 2 ? 'NRZ' : 'PAM-4', keypad: 3 });
    case 'qam_source': {
      // A laptop: the symbols are files on a computer.
      return laptop(M, w, h, d, canvasFor(480, 320, (x, cw, ch) => S.drawData(x, cw, ch, p.kind, q)));
    }
    default: {
      const g = new THREE.Group();
      g.add(rbox(w, h, d, M.panel, 0.003));
      return g;
    }
  }
}

// ---- table, shelf, floor -----------------------------------------------------------------------
function furniture(M, H, layout) {
  const g = new THREE.Group();
  const { table: t, shelf } = layout;
  const tw = t.x1 - t.x0, td = t.z1 - t.z0;
  const cx = (t.x0 + t.x1) / 2, cz = (t.z0 + t.z1) / 2;
  const ht = texture(X.holes('#a3a9b2'), [tw / 0.025, td / 0.025]); // M6 holes on a 25 mm grid
  const top = ht ? new THREE.MeshPhysicalMaterial({ map: ht, metalness: 0.85, roughness: 0.34, roughnessMap: M.brushed.roughnessMap, bumpMap: M.brushed.roughnessMap, bumpScale: 0.0004, clearcoat: 0.15, clearcoatRoughness: 0.4 }) : M.table;
  const slab = new THREE.Mesh(new THREE.BoxGeometry(tw, 0.05, td), [M.table, M.table, top, M.table, M.table, M.table]);
  slab.position.set(cx, -0.025, cz);
  slab.receiveShadow = true;
  g.add(slab);
  // Honeycomb core below the top skin, and the black damping strip around the edge.
  g.add(box(tw - 0.01, 0.16, td - 0.01, M.anod, cx, -0.21, cz));
  for (const [w, d, x, z] of [[tw + 0.012, 0.006, cx, t.z1 + 0.003], [tw + 0.012, 0.006, cx, t.z0 - 0.003], [0.006, td, t.x0 - 0.003, cz], [0.006, td, t.x1 + 0.003, cz]]) {
    g.add(box(w, 0.21, d, M.edge, x, -0.21, z));
  }
  // Legs with pneumatic isolators (bellows between leg and top).
  for (const sx of [t.x0 + 0.12, t.x1 - 0.12]) for (const sz of [t.z0 + 0.12, t.z1 - 0.12]) {
    g.add(box(0.14, 0.46, 0.14, M.anod, sx, -0.76, sz));
    g.add(cyl(0.06, 0.04, M.brushed, sx, -0.28, sz, 'y', 32));
    for (let i = 0; i < 2; i++) {
      const b = shade(new THREE.Mesh(new THREE.TorusGeometry(0.052, 0.008, 10, 32), M.rubber));
      b.rotation.x = Math.PI / 2;
      b.position.set(sx, -0.255 + i * 0.012, sz);
      g.add(b);
    }
    g.add(box(0.2, 0.01, 0.2, M.anod, sx, -0.76, sz));
  }
  g.add(lab(layout));
  if (shelf) {
    const sw = shelf.x1 - shelf.x0, sd = shelf.z1 - shelf.z0;
    g.add(box(sw, 0.02, sd, M.shelf, (shelf.x0 + shelf.x1) / 2, SHELF_Y - 0.02, (shelf.z0 + shelf.z1) / 2));
    g.add(box(sw, 0.03, 0.02, M.alu, (shelf.x0 + shelf.x1) / 2, SHELF_Y - 0.05, shelf.z1 - 0.01));
    // Aluminium-profile uprights with a slot.
    for (const sx of [shelf.x0 + 0.02, shelf.x1 - 0.02]) for (const sz of [shelf.z0 + 0.02, shelf.z1 - 0.02]) {
      g.add(box(0.04, SHELF_Y + 0.76, 0.04, M.alu, sx, -0.76, sz));
      g.add(box(0.008, SHELF_Y + 0.76, 0.042, M.darksteel, sx, -0.76, sz));
    }
  }
  return g;
}

// ---- cables -------------------------------------------------------------------------------------
/** A slack loop lying on the table, inserted into a long cable's path at point `i`. */
function withSlack(points) {
  if (points.length < 5) return points;
  const a = points[2], b = points[points.length - 3];
  const span = Math.hypot(b[0] - a[0], b[2] - a[2]);
  if (span < 0.45 || a[1] > 0.02 || b[1] > 0.02) return points;
  const mid = points[3];
  const R = 0.03, out = [];
  const dir = Math.atan2(b[2] - a[2], b[0] - a[0]);
  for (let s = 0; s <= 12; s++) {
    const t = (s / 12) * 2 * Math.PI;
    // A circle tangent to the path, slightly rising so the crossing does not intersect.
    out.push([mid[0] + R * Math.sin(t) * Math.cos(dir) - R * (1 - Math.cos(t)) * Math.sin(dir), mid[1] + 0.003 * Math.sin(t / 2), mid[2] + R * Math.sin(t) * Math.sin(dir) + R * (1 - Math.cos(t)) * Math.cos(dir)]);
  }
  return [...points.slice(0, 3), ...out, ...points.slice(4)];
}

/** Connector body on a cable end at `a`, pointing from `a` along `dir` into the cable. */
function plug(M, H, domain, r, a, dir) {
  const g = new THREE.Group();
  if (domain === 'optical') {
    g.add(cyl(0.0048, 0.007, M.steel, 0, 0.0035, 0, 'y', 12)); // knurled FC nut
    g.add(cyl(0.0036, 0.008, M.blue, 0, 0.011, 0, 'y', 14)); // connector body
    g.add(cyl(0.0032, 0.016, M.blue, 0, 0.023, 0, 'y', 14, r * 1.3)); // strain-relief boot
  } else if (domain === 'electrical') {
    const n = shade(new THREE.Mesh(H.G.hex6, M.gold));
    n.scale.set(1.05, 1.4, 1.05);
    n.position.y = 0.003;
    g.add(n);
    g.add(cyl(0.0035, 0.008, M.gold, 0, 0.01, 0, 'y', 14));
    g.add(cyl(0.004, 0.014, M.rubber, 0, 0.02, 0, 'y', 14, r * 1.2));
  } else {
    g.add(box(0.012, 0.012, 0.0055, M.steel, 0, 0, 0));
    g.add(box(0.014, 0.012, 0.007, M.rubber, 0, 0.012, 0));
  }
  g.position.copy(a);
  g.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
  return g;
}

/** state: 'normal', 'on' (on the followed light path) or 'dim' (off it). */
const PULSE_SPEED = 0.12; // m/s, illustrative
function cable(M, H, c, showLight, state = 'normal') {
  const raw = c.domain === 'optical' ? withSlack(c.points) : c.points;
  const pts = raw.map((p) => new THREE.Vector3(...p));
  const r = RADIUS[c.domain] ?? 0.002;
  // The cable leaves the connectors after their bodies (≈ 3 cm along the first segment).
  const d0 = new THREE.Vector3().subVectors(pts[1], pts[0]).normalize();
  const d1 = new THREE.Vector3().subVectors(pts.at(-2), pts.at(-1)).normalize();
  const e0 = pts[0].clone().addScaledVector(d0, 0.028), e1 = pts.at(-1).clone().addScaledVector(d1, 0.028);
  const path = [e0, ...pts.slice(1, -1), e1];
  const curve = new THREE.CatmullRomCurve3(path, false, 'centripetal');
  const len = curve.getLength();
  const color = new THREE.Color(JACKET[c.jacket] ?? JACKET.unknown);
  if (state === 'dim') color.lerp(new THREE.Color(0x101114), 0.65);
  const k = c.domain === 'optical' && showLight && state !== 'dim' ? glow(c.power) : 0;
  const on = state === 'on';
  const mat = new THREE.MeshStandardMaterial({
    color, roughness: c.domain === 'electrical' ? 0.42 : 0.55, metalness: 0.05,
    emissive: k > 0 || on ? GLOW_COLOR : 0x000000, emissiveIntensity: on ? 0.9 + 2.4 * k : k > 0 ? 0.25 + 2.2 * k : 0,
  });
  const mesh = new THREE.Mesh(new THREE.TubeGeometry(curve, Math.max(32, Math.round(len * 160)), on ? r * 1.35 : r, 10, false), mat);
  mesh.castShadow = true;
  mesh.userData = { cable: { from: c.from, to: c.to, power: c.power, domain: c.domain } };
  const g = new THREE.Group();
  g.add(mesh);
  g.add(plug(M, H, c.domain, r, pts[0], d0));
  g.add(plug(M, H, c.domain, r, pts.at(-1), d1));
  g.userData.mid = curve.getPointAt(0.5);
  // Light pulses along the cord, in the direction of the light (illustrative speed; brightness = power).
  if (k > 0) {
    const n = Math.max(2, Math.round(len / 0.1));
    const pm = new THREE.MeshBasicMaterial({ color: GLOW_COLOR, transparent: true, opacity: 0.35 + 0.65 * k, depthWrite: false });
    const meshes = [];
    for (let i = 0; i < n; i++) {
      const m = new THREE.Mesh(H.G.pulse, pm);
      m.scale.setScalar(r * 1.5);
      g.add(m);
      meshes.push(m);
    }
    g.userData.pulses = { curve, len, meshes };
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

/** Image-based lighting from a neutral room (reflections on metal); once per renderer. */
const envs = new WeakMap();
export function environment(renderer) {
  return labEnvironment(renderer);
}

function spriteOf(canvas, w, h, order = 12) {
  const t = texture(canvas);
  if (!t) return null;
  const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: t, depthTest: false, transparent: true }));
  sp.scale.set(w, h, 1);
  sp.renderOrder = order;
  return sp;
}

/** Signature of a report for change detection (long arrays by length and a checksum). */
function signature(x) {
  if (!x) return '';
  return JSON.stringify(x, (k, v) => (Array.isArray(v) && v.length > 64 ? [v.length, v.reduce((a, b) => a + (+b || 0), 0)] : v));
}

/**
 * The bench scene, updated in place when the graph or the results change (only changed parts
 * are rebuilt).
 * opts: { ports, portValues, reports, eyes, settings, displayOf(kind, params, report),
 *         labelOf(kind), showLight, showLabels, selected, renderer,
 *         checks: [{ node, level, message, laserClass? }] (benchChecks),
 *         path: { wires: ['from>to'], rows } | null (lightPath, the followed light) }
 * Returns { scene, layout, pickables, bounds, update(graph, opts), select(id), hit(raycaster),
 *           scaleLabels(camera), tick(t), dispose() }.
 */
export function createBench(graph, opts = {}) {
  const M = palette();
  finish(M);
  const H = hardware(M);
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x2a2d33);
  scene.fog = new THREE.Fog(0x6c7078, 12, 45);
  const env = environment(opts.renderer);
  if (env) {
    scene.environment = env;
    scene.environmentIntensity = 0.6;
  }
  scene.add(new THREE.HemisphereLight(0xdde6ff, 0x20232a, env ? 0.12 : 0.9));
  const sun = new THREE.DirectionalLight(0xfff1df, 1.1);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.bias = -0.0004;
  sun.shadow.normalBias = 0.002;
  sun.shadow.radius = 3;
  scene.add(sun, sun.target);
  const fill = new THREE.DirectionalLight(0x9fb7ff, 0.25);
  scene.add(fill);
  const shTex = texture(X.contactShadow());
  const shadowMat = shTex ? new THREE.MeshBasicMaterial({ map: shTex, transparent: true, depthWrite: false }) : null;
  const shared = new Set([...Object.values(M), ...Object.values(H.G), shadowMat].filter(Boolean));
  const free = (root) => root.traverse((o) => {
    if (o.geometry && !shared.has(o.geometry)) o.geometry.dispose();
    const ms = Array.isArray(o.material) ? o.material : o.material ? [o.material] : [];
    for (const m of ms) {
      if (shared.has(m)) continue;
      m.map?.dispose?.();
      m.emissiveMap?.dispose?.();
      m.dispose?.();
    }
  });

  const api = { scene, layout: null, pickables: [], bounds: new THREE.Box3() };
  let furniture_ = null, furnKey = '';
  const parts = new Map(); // id → { key, group, labels }
  let cables = new THREE.Group();
  let overlay = new THREE.Group();
  scene.add(cables, overlay);
  let groups = {};
  let labels = [];
  let selectedId = null;
  let marker = null;
  const liveScreens = new Map(); // id → { canvas, mesh, draw } screens that animate
  const streams = new Map(); // eye node id → streamed counts (latest frame)

  function update(g, o = {}) {
    const layout = benchLayout(g, o.ports ?? {}, o.portValues ?? {});
    api.layout = layout;
    const t = layout.table;
    const cx = (t.x0 + t.x1) / 2, cz = (t.z0 + t.z1) / 2;
    const fk = JSON.stringify([t, layout.shelf]);
    if (fk !== furnKey) {
      if (furniture_) {
        scene.remove(furniture_);
        free(furniture_);
      }
      furniture_ = furniture(M, H, layout);
      scene.add(furniture_);
      furnKey = fk;
      sun.position.set(cx - 1.2, 3, cz + 2.2);
      sun.target.position.set(cx, 0, cz);
      const span = Math.max(t.x1 - t.x0, t.z1 - t.z0) * 0.75 + 0.6;
      Object.assign(sun.shadow.camera, { left: -span, right: span, top: span, bottom: -span, near: 0.5, far: 8 });
      sun.shadow.camera.updateProjectionMatrix();
      fill.position.set(cx + 2, 1.5, cz - 1);
    }
    // Optical power arriving at each part (for the beams of free-space optics).
    const inPower = {};
    for (const c of layout.cables) {
      const id = c.to.slice(0, c.to.lastIndexOf('.'));
      if (c.power > 0) inPower[id] = (inPower[id] ?? 0) + c.power;
    }
    const wired = new Set((g?.wires ?? []).flatMap((w) => [w.from, w.to]));
    const settings = o.settings ?? g?.settings;
    const seen = new Set();
    groups = {};
    labels = [];
    api.pickables = [];
    for (const p of layout.parts) {
      seen.add(p.id);
      const report = o.reports?.[p.id];
      const open = Object.keys(p.pos ?? {}).filter((key) => !wired.has(`${p.id}.${key.split(':')[1]}`));
      const key = JSON.stringify([p.kind, p.params, p.x, p.y, p.z, p.pos, p.display, open, signature(report), (o.eyes?.[p.id]?.length ?? 0),
        Math.round(100 * glow(inPower[p.id])), o.showLabels !== false, o.labelOf ? o.labelOf(p.kind) : '', settings?.baud, o.ports?.[p.id]]);
      let e = parts.get(p.id);
      if (!e || e.key !== key) {
        if (e) {
          scene.remove(e.group);
          free(e.group);
        }
        const display = o.displayOf ? o.displayOf(p.kind, p.params, report) : null;
        const grp = new THREE.Group();
        liveScreens.delete(p.id);
        grp.add(partModel(p, { M, H, report, eyes: o.eyes, display, inPower: inPower[p.id], settings, live: (id, e) => liveScreens.set(id, e), streamOf: (id) => streams.get(id) }));
        const cs = p.place === 'table' ? contact(shadowMat, p.w, p.d) : null;
        if (cs) grp.add(cs);
        grp.position.set(p.x, p.y, p.z);
        grp.userData.nodeId = p.id;
        // Connectors (relative to the group); edge launchers on evaluation boards; dust caps on
        // the open ones.
        const pcbKinds = ['coherent_frontend', 'driver', 'tia', 'ffe', 'receiver_output', 'eml', 'vcsel'];
        const own = [];
        for (const [k2, at] of Object.entries(p.pos ?? {})) {
          const [side, name] = k2.split(':');
          const list = side === 'in' ? o.ports?.[p.id]?.inputs : o.ports?.[p.id]?.outputs;
          const ty = (list ?? []).find((x) => x.name === name)?.type ?? 'optical';
          const dom = ty.startsWith('electrical') ? 'electrical' : ty === 'data' ? 'data' : 'optical';
          const local = [at[0] - p.x, at[1] - p.y, at[2] - p.z];
          const j = jack(M, H, dom, local, p.dir[k2], pcbKinds.includes(p.kind));
          j.userData.jack = { node: p.id, port: name, side, type: ty };
          if (open.includes(k2) && dom !== 'data') {
            const cap = cyl(dom === 'optical' ? 0.0044 : 0.0037, 0.008, dom === 'optical' ? M.rubber : M.red, 0, 0, 0.012, 'z', 16);
            j.add(cap);
          }
          grp.add(j);
          if (p.place === 'shelf') {
            const lab = X.printed([{ text: name.toUpperCase(), size: 44 }], { w: 128, h: 48, align: 'center' });
            grp.add(decal(lab, 0.022, 0.008, local[0], local[1] - 0.012, local[2] + 0.0035));
          }
        }
        if (o.showLabels !== false) {
          const sp = labelSprite(p.id, o.labelOf ? o.labelOf(p.kind) : p.kind, p.modelled ? '#39425a' : '#f6a03a');
          if (sp) {
            sp.position.set(0, p.h + 0.06, 0);
            grp.add(sp);
            own.push(sp);
          }
        }
        e = { key, group: grp, labels: own, part: p };
        parts.set(p.id, e);
        scene.add(grp);
      }
      e.part = p;
      groups[p.id] = e.group;
      labels.push(...e.labels);
      api.pickables.push(e.group);
    }
    for (const [id, e] of parts) {
      if (!seen.has(id)) {
        scene.remove(e.group);
        free(e.group);
        liveScreens.delete(id);
        parts.delete(id);
      }
    }
    // Cables (all rebuilt: cheap), the followed light path and the warning signs.
    scene.remove(cables);
    free(cables);
    cables = new THREE.Group();
    const onPath = new Set(o.path?.wires ?? []);
    const following = onPath.size > 0;
    for (const c of layout.cables) {
      const st = !following ? 'normal' : onPath.has(`${c.from}>${c.to}`) ? 'on' : 'dim';
      cables.add(cable(M, H, c, o.showLight !== false, st));
    }
    scene.add(cables);
    scene.remove(overlay);
    free(overlay);
    overlay = new THREE.Group();
    if (following) {
      for (const cg of cables.children) {
        const u = cg.children[0].userData.cable;
        if (!onPath.has(`${u.from}>${u.to}`) || !(u.power > 0)) continue;
        const c = S.makeCanvas(256, 72);
        if (!c) continue;
        S.drawTag(c.getContext('2d'), 256, 72, `${(10 * Math.log10(u.power / 1e-3)).toFixed(1)} dBm`);
        const sp = spriteOf(c, 0.09, 0.025, 13);
        sp.position.copy(cg.userData.mid).add(new THREE.Vector3(0, 0.035, 0));
        sp.userData.tag = true;
        overlay.add(sp);
        labels.push(sp);
      }
    }
    // One sign per part, the most severe level: error > laser > warning.
    const rank = { error: 3, laser: 2, warning: 1 };
    const byNode = {};
    for (const c of o.checks ?? []) {
      (byNode[c.node] ??= []).push(c);
    }
    for (const [id, list] of Object.entries(byNode)) {
      const p = layout.parts.find((x) => x.id === id);
      if (!p) continue;
      const top = list.reduce((a, b) => (rank[b.level] > rank[a.level] ? b : a));
      const c = S.makeCanvas(160, 160);
      if (!c) continue;
      S.drawSign(c.getContext('2d'), 160, 160, top.level, top.level === 'laser' ? `CLASS ${top.laserClass}` : list.length > 1 ? `${list.length}` : '');
      const sp = spriteOf(c, 0.05, 0.05, 14);
      sp.position.set(p.x + p.w / 2 + 0.01, p.y + p.h + 0.11, p.z);
      sp.userData.sign = { node: id, checks: list };
      overlay.add(sp);
      labels.push(sp);
    }
    scene.add(overlay);
    select(selectedId ?? o.selected ?? null);
    scene.updateMatrixWorld(true);
    api.bounds = new THREE.Box3();
    for (const grp of api.pickables) for (const ch of grp.children) if (!ch.isSprite) api.bounds.expandByObject(ch);
    api.bounds.expandByPoint(new THREE.Vector3(t.x0, 0, t.z0)).expandByPoint(new THREE.Vector3(t.x1, 0, t.z1));
  }

  // Selection marker: a box outline around the selected part.
  function select(id) {
    selectedId = id;
    if (marker) {
      scene.remove(marker);
      marker.geometry.dispose();
      marker.material.dispose();
      marker = null;
    }
    const g = groups[id];
    if (!g) return;
    const b = new THREE.Box3();
    // Around the part itself: not a remote display (a camera's monitor on the shelf) or its cable.
    const visit = (o) => {
      if (o.userData.noBounds || o.isSprite || o.material === shadowMat) return;
      if (o.isMesh) b.expandByObject(o);
      else for (const c of o.children) visit(c);
    };
    for (const ch of g.children) visit(ch);
    b.expandByScalar(0.008);
    marker = new THREE.Box3Helper(b, new THREE.Color('#f6a03a'));
    marker.material.depthTest = false;
    marker.renderOrder = 11;
    scene.add(marker);
  }

  /** What is under a ray: { type: 'control' | 'jack' | 'cable' | 'sign' | 'part', … } or null. */
  function hit(raycaster) {
    const hits = raycaster.intersectObjects([overlay, ...api.pickables, cables], true);
    for (const h of hits) {
      const m = h.object.material;
      if (m === shadowMat || (m?.transparent && m?.depthWrite === false && !h.object.isSprite && !m.blending)) continue;
      if (h.object.userData?.tag) continue;
      for (let o = h.object; o; o = o.parent) {
        const u = o.userData ?? {};
        if (u.sign) return { type: 'sign', ...u.sign };
        if (u.control) return { type: 'control', control: u.control, object: o };
        if (u.jack) return { type: 'jack', jack: u.jack, object: o };
        if (u.cable) return { type: 'cable', cable: u.cable };
        if (u.nodeId) return { type: 'part', node: u.nodeId };
      }
    }
    return null;
  }

  /** Labels keep a readable size on screen: world size ∝ distance, within limits. */
  const tmp = new THREE.Vector3();
  function scaleLabels(camera) {
    for (const sp of labels) {
      const dist = camera.position.distanceTo(sp.getWorldPosition(tmp));
      if (sp.userData.sign) {
        const s = Math.max(0.025, Math.min(0.08, dist * 0.035));
        sp.scale.set(s, s, 1);
      } else if (sp.userData.tag) {
        const s = Math.max(0.045, Math.min(0.14, dist * 0.045));
        sp.scale.set(s, s * (72 / 256), 1);
      } else {
        const s = Math.max(0.04, Math.min(0.22, dist * 0.085));
        sp.scale.set(s, s * (84 / 320), 1);
      }
    }
  }

  function dispose() {
    free(scene);
    for (const m of shared) m.dispose?.();
  }

  /**
   * Live instruments (only the motion is staged, the data is the simulation result). t in seconds.
   *  sweep:  OSA and ESA redraw their stored trace with a looping 3 s sweep line.
   *  acq:    eye and constellation build up, hold, then the display clears and repeats (constellation 2.5 s + 3.5 s hold, eye 12 s + 4 s hold, as a sampling scope needs many waveforms).
   *  cursor: the polarimeter's state runs along its trajectory in a loop.
   * Optical patch cords carry small light pulses in the direction of the light.
   */
  function tick(t) {
    for (const e of liveScreens.values()) {
      let ph;
      if (e.mode === 'acq') ph = Math.min(1, (t % (e.period ?? 6)) / (e.build ?? 2.5));
      else if (e.mode === 'cursor') ph = (t % e.period) / e.period;
      else ph = (t % 3) / 3;
      e.draw(e.canvas.getContext('2d'), e.canvas.width, e.canvas.height, ph);
      if (e.mesh.material.map) e.mesh.material.map.needsUpdate = true;
    }
    for (const c of cables.children) {
      const pl = c.userData.pulses;
      if (!pl) continue;
      pl.meshes.forEach((m, i) => {
        const u = (((t * PULSE_SPEED) / pl.len + i / pl.meshes.length) % 1 + 1) % 1;
        m.position.copy(pl.curve.getPointAt(u));
      });
    }
  }

  update(graph, opts);
  /** Streamed eye of node `id` (counts as the run's eye), or null to go back to the build-up. */
  function setStream(id, counts) {
    if (counts) streams.set(id, counts);
    else streams.delete(id);
  }
  return Object.assign(api, { update, select, hit, scaleLabels, dispose, tick, setStream });
}

/** The node id under a ray (THREE.Raycaster), or null. Contact shadows are not hit targets. */
export function pick(raycaster, pickables) {
  const hits = raycaster.intersectObjects(pickables, true);
  for (const h of hits) {
    if (h.object.material?.transparent && h.object.material?.depthWrite === false && !h.object.isSprite) continue;
    let o = h.object;
    while (o && !o.userData?.nodeId) o = o.parent;
    if (o) return o.userData.nodeId;
  }
  return null;
}

export { THREE };
