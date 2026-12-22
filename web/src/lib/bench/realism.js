// Realism layer of the 3D bench (prototype): a lab around the table, an image-based light that
// looks like a lab (ceiling panels, windows), brushed-metal surface detail, and post-processing
// (ambient occlusion, depth of field, bloom, vignette). Illustrative, like the rest of the bench.
import * as THREE from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { RectAreaLightUniformsLib } from 'three/examples/jsm/lights/RectAreaLightUniformsLib.js';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { Pass, FullScreenQuad } from 'three/examples/jsm/postprocessing/Pass.js';
import { BokehPass } from 'three/examples/jsm/postprocessing/BokehPass.js';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';
import { ShaderPass } from 'three/examples/jsm/postprocessing/ShaderPass.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { makeCanvas } from './screens.js';

export const FLOOR_Y = -0.76;
const CEIL_Y = 2.45;

// ---- small deterministic noise -------------------------------------------------------------------
function rng(seed) {
  let s = seed >>> 0;
  return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 4294967296);
}

function tex(canvas, repeat, srgb = true) {
  if (!canvas) return null;
  const t = new THREE.CanvasTexture(canvas);
  if (srgb) t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 8;
  if (repeat) {
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    t.repeat.set(...repeat);
  }
  return t;
}

/** Grey noise canvas: fine streaks along x (brushed) or isotropic speckle; values in [lo, hi]. */
function noiseCanvas(size, { streak = 0, lo = 0.55, hi = 1, seed = 1, scratches = 0 } = {}) {
  const c = makeCanvas(size, size);
  if (!c) return null;
  const g = c.getContext('2d');
  const r = rng(seed);
  const img = g.createImageData(size, size);
  const row = new Float32Array(size);
  for (let y = 0; y < size; y++) {
    row[y] = r();
  }
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const v = streak ? row[y] * 0.75 + r() * 0.25 : r();
      const k = Math.round(255 * (lo + (hi - lo) * v));
      const i = (y * size + x) * 4;
      img.data[i] = img.data[i + 1] = img.data[i + 2] = k;
      img.data[i + 3] = 255;
    }
  }
  g.putImageData(img, 0, 0);
  g.lineWidth = 1;
  for (let i = 0; i < scratches; i++) {
    g.strokeStyle = `rgba(255,255,255,${0.05 + r() * 0.12})`;
    const x = r() * size, y = r() * size, l = 8 + r() * 60, a = r() * Math.PI;
    g.beginPath();
    g.moveTo(x, y);
    g.lineTo(x + Math.cos(a) * l, y + Math.sin(a) * l);
    g.stroke();
  }
  return c;
}

let maps_ = null;
/** Shared surface-detail maps: brushed metal, bead-blasted metal, painted-surface orange peel. */
export function surfaceMaps() {
  if (maps_) return maps_;
  const brushed = tex(noiseCanvas(256, { streak: 1, lo: 0.6, hi: 1, seed: 3, scratches: 90 }), [3, 3], false);
  const blasted = tex(noiseCanvas(256, { lo: 0.78, hi: 1, seed: 5, scratches: 30 }), [4, 4], false);
  const peel = tex(noiseCanvas(128, { lo: 0.8, hi: 1, seed: 9 }), [2, 2], false);
  maps_ = { brushed, blasted, peel };
  return maps_;
}

/** Give the palette its real-world finish: grain on metals, clearcoat on painted surfaces. */
export function finish(M) {
  const m = surfaceMaps();
  const grain = (mat, map, bump = 0.0006) => {
    if (!mat || !map) return;
    mat.roughnessMap = map;
    mat.bumpMap = map;
    mat.bumpScale = bump;
    mat.needsUpdate = true;
  };
  for (const k of ['alu', 'brushed', 'steel', 'shelf']) grain(M[k], m.brushed);
  for (const k of ['anod', 'darksteel', 'table', 'gold', 'brass']) grain(M[k], m.blasted, 0.0004);
  for (const k of ['panel', 'body', 'black', 'dark', 'key', 'keydark', 'bezel']) {
    const mat = M[k];
    if (!mat) continue;
    mat.clearcoat = k === 'bezel' || k === 'black' ? 0.9 : 0.35;
    mat.clearcoatRoughness = 0.28;
    grain(mat, m.peel, 0.0003);
  }
  if (M.glass) {
    M.glass.clearcoat = 1;
    M.glass.clearcoatRoughness = 0.02;
    M.glass.opacity = 0.18;
    M.glass.ior = 1.5;
  }
  if (M.rubber) M.rubber.roughness = 0.97;
  if (M.pcb) {
    M.pcb.clearcoat = 0.6;
    M.pcb.clearcoatRoughness = 0.35;
  }
}

// ---- lab: image-based light ----------------------------------------------------------------------
function panelGrid(root, w, d, y, nx, nz, level, fw = 1.2, fd = 0.6) {
  const mat = new THREE.MeshBasicMaterial({ color: new THREE.Color().setScalar(level), toneMapped: false });
  for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) {
    const p = new THREE.Mesh(new THREE.PlaneGeometry(fw, fd), mat);
    p.rotation.x = Math.PI / 2;
    p.position.set(((i + 0.5) / nx - 0.5) * w, y, ((j + 0.5) / nz - 0.5) * d);
    root.add(p);
  }
}

/** A lab as light: white walls, grey floor, ceiling panels, a window wall. Prefiltered once per renderer. */
const envs = new WeakMap();
export function labEnvironment(renderer) {
  if (!renderer) return null;
  if (envs.has(renderer)) return envs.get(renderer);
  const s = new THREE.Scene();
  const W = 9, D = 9, H = 3.2;
  const wall = (c) => new THREE.MeshBasicMaterial({ color: c, side: THREE.BackSide });
  const room = new THREE.Mesh(new THREE.BoxGeometry(W, H, D), [wall(0x8d9096), wall(0x8d9096), wall(0x9a9da2), wall(0x2c2e32), wall(0x85888d), wall(0x909398)]);
  s.add(room);
  panelGrid(s, W * 0.7, D * 0.7, H / 2 - 0.02, 3, 4, 5);
  // Window wall (+x): bright daylight panes.
  const win = new THREE.MeshBasicMaterial({ color: new THREE.Color(0.75, 0.9, 1.15).multiplyScalar(3), toneMapped: false });
  for (let i = 0; i < 3; i++) {
    const p = new THREE.Mesh(new THREE.PlaneGeometry(1.6, 1.4), win);
    p.rotation.y = -Math.PI / 2;
    p.position.set(W / 2 - 0.02, 0.2, (i - 1) * 2.4);
    s.add(p);
  }
  // Dark equipment racks and a door break up the walls.
  const dark = new THREE.MeshBasicMaterial({ color: 0x1d1f23 });
  const rack = new THREE.Mesh(new THREE.BoxGeometry(0.9, 2.2, 0.9), dark);
  rack.position.set(-W / 2 + 0.6, -H / 2 + 1.1, -2);
  s.add(rack);
  const pm = new THREE.PMREMGenerator(renderer);
  const t = pm.fromScene(s, 0.02).texture;
  pm.dispose();
  envs.set(renderer, t);
  return t;
}

// ---- lab: the room around the bench --------------------------------------------------------------
function paintTexture(base, seed, grid = 0) {
  const c = makeCanvas(512, 512);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = base;
  g.fillRect(0, 0, 512, 512);
  const r = rng(seed);
  for (let i = 0; i < 9000; i++) {
    g.fillStyle = `rgba(${r() < 0.5 ? '255,255,255' : '0,0,0'},${0.012 + r() * 0.02})`;
    g.fillRect(r() * 512, r() * 512, 1 + r() * 2, 1 + r() * 2);
  }
  if (grid) {
    g.strokeStyle = 'rgba(0,0,0,0.22)';
    g.lineWidth = 2;
    for (let i = 0; i <= 512; i += 512 / grid) {
      g.beginPath(); g.moveTo(i, 0); g.lineTo(i, 512); g.stroke();
      g.beginPath(); g.moveTo(0, i); g.lineTo(512, i); g.stroke();
    }
  }
  return c;
}

function signTexture(kind) {
  const c = makeCanvas(256, 256);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = kind === 'laser' ? '#f4c20d' : '#1f6f43';
  g.fillRect(0, 0, 256, 256);
  g.strokeStyle = '#111';
  g.lineWidth = 8;
  g.strokeRect(8, 8, 240, 240);
  g.fillStyle = '#111';
  if (kind === 'laser') {
    g.beginPath(); g.moveTo(128, 34); g.lineTo(224, 190); g.lineTo(32, 190); g.closePath(); g.stroke();
    g.font = 'bold 120px sans-serif'; g.textAlign = 'center'; g.fillText('!', 128, 168);
    g.font = 'bold 26px sans-serif'; g.fillText('LASER RADIATION', 128, 228);
  } else {
    g.fillStyle = '#fff';
    g.font = 'bold 40px sans-serif'; g.textAlign = 'center'; g.fillText('EXIT', 128, 150);
  }
  return c;
}

/**
 * The lab around the table: floor, walls, ceiling with light panels and ducts, a second bench,
 * an equipment rack, shelving, a door, windows and signs. Everything is far from the table so
 * depth of field softens it.
 */
export function lab(layout) {
  const g = new THREE.Group();
  const t = layout.table, sh = layout.shelf;
  const cx = (t.x0 + t.x1) / 2;
  const back = Math.min(t.z0, sh ? sh.z0 : t.z0) - 1.7;
  const front = t.z1 + 5.5;
  const left = t.x0 - 3.4, right = t.x1 + 3.4;
  const W = right - left, D = front - back, ccz = (front + back) / 2, ccx = (left + right) / 2;
  const mat = (o) => new THREE.MeshPhysicalMaterial(o);

  // Floor: grey epoxy, polished enough to mirror the lights.
  const ft = tex(paintTexture('#6c7076', 11, 0), [W / 2, D / 2]);
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(W, D), mat({ map: ft, roughness: 0.28, metalness: 0, clearcoat: 0.6, clearcoatRoughness: 0.2 }));
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(ccx, FLOOR_Y, ccz);
  floor.receiveShadow = true;
  g.add(floor);
  // Walls and ceiling.
  const wt = tex(paintTexture('#d7d9dc', 21), [W / 3, 1]);
  const wallM = mat({ map: wt, roughness: 0.85 });
  const backWall = new THREE.Mesh(new THREE.PlaneGeometry(W, CEIL_Y - FLOOR_Y), wallM);
  backWall.position.set(ccx, (CEIL_Y + FLOOR_Y) / 2, back);
  const leftWall = new THREE.Mesh(new THREE.PlaneGeometry(D, CEIL_Y - FLOOR_Y), wallM);
  leftWall.rotation.y = Math.PI / 2;
  leftWall.position.set(left, (CEIL_Y + FLOOR_Y) / 2, ccz);
  const rightWall = leftWall.clone();
  rightWall.rotation.y = -Math.PI / 2;
  rightWall.position.x = right;
  const ceil = new THREE.Mesh(new THREE.PlaneGeometry(W, D), mat({ color: 0xe8e9eb, roughness: 0.9 }));
  ceil.rotation.x = Math.PI / 2;
  ceil.position.set(ccx, CEIL_Y, ccz);
  for (const m of [backWall, leftWall, rightWall]) { m.receiveShadow = true; g.add(m); }
  g.add(ceil);
  // Skirting board.
  const skirt = mat({ color: 0x40444a, roughness: 0.6 });
  const sk = new THREE.Mesh(new THREE.BoxGeometry(W, 0.1, 0.02), skirt);
  sk.position.set(ccx, FLOOR_Y + 0.05, back + 0.01);
  g.add(sk);

  // Ceiling light panels (also the visible sources) and two rect lights for specular highlights.
  RectAreaLightUniformsLib.init();
  const lm = new THREE.MeshBasicMaterial({ color: new THREE.Color().setScalar(9), toneMapped: false });
  const frame = mat({ color: 0xb9bcc1, roughness: 0.5, metalness: 0.5 });
  for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) {
    const px = cx + (i - 1.5) * 1.9, pz = (t.z0 + t.z1) / 2 + (j - 1.2) * 1.6;
    const p = new THREE.Mesh(new THREE.PlaneGeometry(1.2, 0.6), lm);
    p.rotation.x = Math.PI / 2;
    p.position.set(px, CEIL_Y - 0.003, pz);
    const f = new THREE.Mesh(new THREE.BoxGeometry(1.26, 0.03, 0.66), frame);
    f.position.set(px, CEIL_Y - 0.012, pz);
    g.add(f, p);
  }
  for (const dx of [-0.7, 0.7]) {
    const rl = new THREE.RectAreaLight(0xfff4e6, 2.5, 1.2, 0.6);
    rl.position.set(cx + dx * 1.2, CEIL_Y - 0.05, (t.z0 + t.z1) / 2 + 0.2);
    rl.lookAt(cx + dx * 1.2, 0, (t.z0 + t.z1) / 2 + 0.2);
    g.add(rl);
  }
  // Ventilation duct and cable tray along the ceiling.
  const duct = new THREE.Mesh(new THREE.CylinderGeometry(0.22, 0.22, W, 24), mat({ color: 0xc9ccd0, metalness: 0.8, roughness: 0.4 }));
  duct.rotation.z = Math.PI / 2;
  duct.position.set(ccx, CEIL_Y - 0.3, back + 0.7);
  g.add(duct);
  const tray = new THREE.Mesh(new THREE.BoxGeometry(W, 0.06, 0.3), mat({ color: 0x8e939b, metalness: 0.8, roughness: 0.45 }));
  tray.position.set(ccx, CEIL_Y - 0.25, back + 1.3);
  g.add(tray);

  // Windows on the right wall: daylight panes in aluminium frames, blinds half drawn.
  const day = new THREE.MeshBasicMaterial({ color: new THREE.Color(0.75, 0.88, 1.1).multiplyScalar(5), toneMapped: false });
  for (let i = 0; i < 3; i++) {
    const wz = back + 3.2 + i * 2.6, wy = 0.55;
    const pane = new THREE.Mesh(new THREE.PlaneGeometry(1.7, 1.3), day);
    pane.rotation.y = -Math.PI / 2;
    pane.position.set(right - 0.01, wy, wz);
    g.add(pane);
    for (const [w, h, y, z] of [[1.78, 0.05, wy + 0.65, wz], [1.78, 0.05, wy - 0.65, wz], [0.05, 1.3, wy, wz - 0.865], [0.05, 1.3, wy, wz + 0.865], [0.03, 1.3, wy, wz]]) {
      const fr = new THREE.Mesh(new THREE.BoxGeometry(0.05, h, w > 0.1 ? w : 0.03), frame);
      fr.position.set(right - 0.03, y, z);
      g.add(fr);
    }
  }

  // Door and signs on the back wall.
  const door = new THREE.Mesh(new THREE.BoxGeometry(0.04, 2.0, 0.95), mat({ color: 0x8f6a45, roughness: 0.55 }));
  door.rotation.y = Math.PI / 2;
  door.position.set(left + 2.2, FLOOR_Y + 1.0, back + 0.03);
  const handle = new THREE.Mesh(new THREE.CylinderGeometry(0.012, 0.012, 0.14, 12), mat({ color: 0xc7cbd1, metalness: 1, roughness: 0.2 }));
  handle.rotation.x = Math.PI / 2;
  handle.position.set(left + 2.55, FLOOR_Y + 1.0, back + 0.08);
  g.add(door, handle);
  const laserSign = new THREE.Mesh(new THREE.PlaneGeometry(0.3, 0.3), new THREE.MeshStandardMaterial({ map: tex(signTexture('laser')), roughness: 0.4 }));
  laserSign.position.set(left + 3.1, FLOOR_Y + 1.5, back + 0.011);
  g.add(laserSign);
  const exit = new THREE.Mesh(new THREE.PlaneGeometry(0.34, 0.17), new THREE.MeshBasicMaterial({ map: tex(signTexture('exit')), toneMapped: false }));
  exit.position.set(left + 2.2, FLOOR_Y + 2.25, back + 0.011);
  g.add(exit);

  // A second, farther optical table with a few parts on it, and a rack.
  const far = new THREE.Group();
  const steel = mat({ color: 0xaeb3ba, metalness: 0.85, roughness: 0.4, roughnessMap: surfaceMaps().brushed });
  const tb = new THREE.Mesh(new RoundedBoxGeometry(2.4, 0.2, 1.2, 3, 0.01), steel);
  tb.position.y = -0.1;
  far.add(tb);
  for (const [x, z] of [[-1.05, -0.5], [1.05, -0.5], [-1.05, 0.5], [1.05, 0.5]]) {
    const leg = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.56, 0.12), mat({ color: 0x23262b, roughness: 0.6, metalness: 0.4 }));
    leg.position.set(x, -0.48, z);
    far.add(leg);
  }
  const r = rng(7);
  const parts = [0x2b2f36, 0x3a3f48, 0xb9bec6, 0x1f5b34];
  for (let i = 0; i < 9; i++) {
    const b = new THREE.Mesh(new RoundedBoxGeometry(0.1 + r() * 0.2, 0.05 + r() * 0.12, 0.1 + r() * 0.2, 3, 0.006), mat({ color: parts[i % 4], metalness: 0.5, roughness: 0.4, clearcoat: 0.3 }));
    b.position.set(-1 + r() * 2, b.geometry.parameters.height / 2, -0.4 + r() * 0.8);
    far.add(b);
    if (i % 3 === 0) {
      const post = new THREE.Mesh(new THREE.CylinderGeometry(0.0127, 0.0127, 0.12, 20), mat({ color: 0xc8ccd2, metalness: 1, roughness: 0.25 }));
      post.position.set(-1 + r() * 2, 0.06, -0.4 + r() * 0.8);
      far.add(post);
    }
  }
  far.position.set(left + 4.6, 0, back + 1.4);
  for (const o of far.children) o.castShadow = o.receiveShadow = true;
  g.add(far);

  const rackG = new THREE.Group();
  const rackFrame = mat({ color: 0x1a1c20, roughness: 0.5, metalness: 0.5 });
  const rk = new THREE.Mesh(new RoundedBoxGeometry(0.62, 1.9, 0.8, 2, 0.01), rackFrame);
  rk.position.y = 0.95 + FLOOR_Y;
  rackG.add(rk);
  for (let i = 0; i < 9; i++) {
    const u = new THREE.Mesh(new RoundedBoxGeometry(0.52, 0.08, 0.02, 2, 0.003), mat({ color: i % 3 === 0 ? 0x30343b : 0xc3c7cd, metalness: 0.7, roughness: 0.35, clearcoat: 0.3 }));
    u.position.set(0, FLOOR_Y + 0.25 + i * 0.17, 0.41);
    rackG.add(u);
    const led = new THREE.Mesh(new THREE.SphereGeometry(0.004, 8, 8), new THREE.MeshBasicMaterial({ color: i % 2 ? 0x30ff70 : 0xffb020, toneMapped: false }));
    led.position.set(0.2, FLOOR_Y + 0.25 + i * 0.17, 0.425);
    rackG.add(led);
  }
  rackG.position.set(right - 1.2, 0, back + 0.7);
  g.add(rackG);

  // Shelving with boxes and a trolley on the left.
  const shelf = new THREE.Group();
  const post = mat({ color: 0x9aa0a8, metalness: 0.8, roughness: 0.4 });
  for (const [x, z] of [[-0.5, -0.2], [0.5, -0.2], [-0.5, 0.2], [0.5, 0.2]]) {
    const p = new THREE.Mesh(new THREE.BoxGeometry(0.04, 1.9, 0.04), post);
    p.position.set(x, FLOOR_Y + 0.95, z);
    shelf.add(p);
  }
  const card = [0xb88d5a, 0xa57b4a, 0xc9a06a, 0x3a5f8f, 0xd9d9d6];
  for (let lvl = 0; lvl < 4; lvl++) {
    const pl = new THREE.Mesh(new THREE.BoxGeometry(1.1, 0.025, 0.46), post);
    pl.position.y = FLOOR_Y + 0.25 + lvl * 0.52;
    shelf.add(pl);
    let x = -0.45;
    while (x < 0.38) {
      const w = 0.16 + r() * 0.16, h = 0.12 + r() * 0.3;
      const b = new THREE.Mesh(new THREE.BoxGeometry(w, h, 0.3 + r() * 0.1), mat({ color: card[Math.floor(r() * card.length)], roughness: 0.85 }));
      b.position.set(x + w / 2, FLOOR_Y + 0.25 + lvl * 0.52 + h / 2 + 0.0125, 0);
      shelf.add(b);
      x += w + 0.03;
    }
  }
  shelf.position.set(left + 0.4, 0, back + 3.8);
  shelf.rotation.y = Math.PI / 2;
  for (const o of shelf.children) o.castShadow = o.receiveShadow = true;
  g.add(shelf);
  return g;
}


// ---- ambient occlusion (screen space, depth based; three r188 has no WebGL AO pass) ---------------
const AO_VERT = 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }';
const AO_FRAG = `
  precision highp float;
  uniform sampler2D tDepth; uniform mat4 projection; uniform mat4 projInv; uniform vec2 res;
  uniform float radius; uniform float bias; varying vec2 vUv;
  vec3 viewPos(vec2 uv){
    float d = texture2D(tDepth, uv).x;
    vec4 v = projInv * vec4(uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
    return v.xyz / v.w;
  }
  float ign(vec2 p){ return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }
  void main(){
    float d0 = texture2D(tDepth, vUv).x;
    if (d0 >= 0.99999) { gl_FragColor = vec4(1.0); return; }
    vec3 p = viewPos(vUv);
    vec3 px = viewPos(vUv + vec2(1.0 / res.x, 0.0)), nx = viewPos(vUv - vec2(1.0 / res.x, 0.0));
    vec3 py = viewPos(vUv + vec2(0.0, 1.0 / res.y)), ny = viewPos(vUv - vec2(0.0, 1.0 / res.y));
    vec3 dx = abs(px.z - p.z) < abs(nx.z - p.z) ? px - p : p - nx;
    vec3 dy = abs(py.z - p.z) < abs(ny.z - p.z) ? py - p : p - ny;
    vec3 n = normalize(cross(dx, dy));
    if (dot(n, -p) < 0.0) n = -n;
    float ang = ign(gl_FragCoord.xy) * 6.2831853;
    float occ = 0.0;
    const int N = 20;
    for (int i = 0; i < N; i++) {
      float fi = (float(i) + 0.5) / float(N);
      float a = ang + float(i) * 2.399963;
      float r = mix(0.1, 1.0, fi * fi) * radius;
      vec3 t = normalize(abs(n.y) < 0.99 ? cross(n, vec3(0.0, 1.0, 0.0)) : cross(n, vec3(1.0, 0.0, 0.0)));
      vec3 b = cross(n, t);
      vec3 dir = normalize(t * cos(a) * sqrt(1.0 - fi * 0.6) + b * sin(a) * sqrt(1.0 - fi * 0.6) + n * (0.25 + fi * 0.75));
      vec3 sp = p + dir * r;
      vec4 c = projection * vec4(sp, 1.0);
      vec2 suv = c.xy / c.w * 0.5 + 0.5;
      if (suv.x < 0.0 || suv.y < 0.0 || suv.x > 1.0 || suv.y > 1.0) continue;
      float sd = texture2D(tDepth, suv).x;
      if (sd >= 0.99999) continue;
      vec3 q = viewPos(suv);
      float range = smoothstep(0.0, 1.0, radius / max(abs(p.z - q.z), 1e-4));
      occ += (q.z >= sp.z + bias ? 1.0 : 0.0) * range;
    }
    float ao = 1.0 - occ / float(N);
    gl_FragColor = vec4(vec3(ao), 1.0);
  }`;
const BLUR_FRAG = `
  precision highp float;
  uniform sampler2D tAO; uniform sampler2D tDepth; uniform sampler2D tDiffuse; uniform vec2 res;
  uniform float strength; uniform mat4 projInv; varying vec2 vUv;
  float lin(vec2 uv){ float d = texture2D(tDepth, uv).x; vec4 v = projInv * vec4(uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0); return -v.z / v.w; }
  void main(){
    vec4 col = texture2D(tDiffuse, vUv);
    float z0 = lin(vUv);
    float sum = 0.0, w = 0.0;
    for (int i = -3; i <= 3; i++) for (int j = -3; j <= 3; j++) {
      vec2 uv = vUv + vec2(float(i), float(j)) / res;
      float z = lin(uv);
      float k = exp(-abs(z - z0) * 40.0 / max(z0, 0.2)) * exp(-float(i * i + j * j) / 8.0);
      sum += texture2D(tAO, uv).x * k; w += k;
    }
    float ao = sum / max(w, 1e-4);
    ao = pow(clamp(ao, 0.0, 1.0), strength);
    gl_FragColor = vec4(col.rgb * ao, col.a);
  }`;

class AOPass extends Pass {
  constructor(scene, camera, width, height, { radius = 0.1, bias = 0.003, strength = 2.6 } = {}) {
    super();
    this.scene = scene;
    this.camera = camera;
    this.needsSwap = true;
    const depthTexture = new THREE.DepthTexture(width, height);
    depthTexture.type = THREE.UnsignedIntType;
    this.depthRT = new THREE.WebGLRenderTarget(width, height, { depthTexture, depthBuffer: true });
    this.aoRT = new THREE.WebGLRenderTarget(width, height, { type: THREE.HalfFloatType });
    this.depthMat = new THREE.MeshBasicMaterial();
    this.aoMat = new THREE.ShaderMaterial({
      vertexShader: AO_VERT, fragmentShader: AO_FRAG, depthTest: false, depthWrite: false,
      uniforms: { tDepth: { value: depthTexture }, projection: { value: new THREE.Matrix4() }, projInv: { value: new THREE.Matrix4() }, res: { value: new THREE.Vector2(width, height) }, radius: { value: radius }, bias: { value: bias } },
    });
    this.blurMat = new THREE.ShaderMaterial({
      vertexShader: AO_VERT, fragmentShader: BLUR_FRAG, depthTest: false, depthWrite: false,
      uniforms: { tAO: { value: this.aoRT.texture }, tDepth: { value: depthTexture }, tDiffuse: { value: null }, res: { value: new THREE.Vector2(width, height) }, strength: { value: strength }, projInv: { value: new THREE.Matrix4() } },
    });
    this.quad = new FullScreenQuad(this.aoMat);
  }
  setSize(w, h) {
    this.depthRT.setSize(w, h);
    this.aoRT.setSize(w, h);
    this.aoMat.uniforms.res.value.set(w, h);
    this.blurMat.uniforms.res.value.set(w, h);
  }
  render(renderer, writeBuffer, readBuffer) {
    const { scene, camera } = this;
    camera.updateMatrixWorld();
    // Depth of everything solid (labels, glass and decals do not occlude).
    const hidden = [];
    scene.traverse((o) => {
      if (o.visible && (o.isSprite || o.isLine || o.isPoints || (o.material && (Array.isArray(o.material) ? o.material.some((m) => m.transparent) : o.material.transparent)))) {
        o.visible = false;
        hidden.push(o);
      }
    });
    const old = { ov: scene.overrideMaterial, rt: renderer.getRenderTarget(), au: renderer.shadowMap.autoUpdate, bg: scene.background, fog: scene.fog };
    scene.overrideMaterial = this.depthMat;
    scene.background = null;
    scene.fog = null;
    renderer.shadowMap.autoUpdate = false;
    renderer.setRenderTarget(this.depthRT);
    renderer.clear();
    renderer.render(scene, camera);
    scene.overrideMaterial = old.ov;
    scene.background = old.bg;
    scene.fog = old.fog;
    renderer.shadowMap.autoUpdate = old.au;
    for (const o of hidden) o.visible = true;
    // Occlusion, then a depth-aware blur multiplied into the colour.
    this.aoMat.uniforms.projection.value.copy(camera.projectionMatrix);
    this.aoMat.uniforms.projInv.value.copy(camera.projectionMatrixInverse);
    this.blurMat.uniforms.projInv.value.copy(camera.projectionMatrixInverse);
    this.quad.material = this.aoMat;
    renderer.setRenderTarget(this.aoRT);
    this.quad.render(renderer);
    this.blurMat.uniforms.tDiffuse.value = readBuffer.texture;
    this.quad.material = this.blurMat;
    renderer.setRenderTarget(this.renderToScreen ? null : writeBuffer);
    this.quad.render(renderer);
    renderer.setRenderTarget(old.rt);
  }
}

// ---- post-processing ------------------------------------------------------------------------------
const VignetteShader = {
  uniforms: { tDiffuse: { value: null }, strength: { value: 0.32 }, grain: { value: 0.025 }, time: { value: 0 } },
  vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.0); }',
  fragmentShader: `
    uniform sampler2D tDiffuse; uniform float strength; uniform float grain; uniform float time; varying vec2 vUv;
    float h(vec2 p){ return fract(sin(dot(p, vec2(12.9898,78.233)) + time) * 43758.5453); }
    void main(){
      vec2 uv = vUv; vec2 d = uv - 0.5;
      // Slight lateral chromatic aberration towards the corners.
      vec2 off = d * dot(d, d) * 0.012;
      vec3 c = vec3(texture2D(tDiffuse, uv + off).r, texture2D(tDiffuse, uv).g, texture2D(tDiffuse, uv - off).b);
      float v = smoothstep(0.85, 0.2, length(d) * 1.25);
      c *= mix(1.0 - strength, 1.0, v);
      c += (h(uv * 1000.0) - 0.5) * grain;
      gl_FragColor = vec4(c, 1.0);
    }`,
};

/** AO + depth of field + bloom + vignette/grain/aberration, then tone mapping. */
export function createPost(renderer, scene, camera, width, height) {
  const composer = new EffectComposer(renderer);
  composer.setPixelRatio(renderer.getPixelRatio());
  composer.setSize(width, height);
  const on = new Set((typeof location !== 'undefined' ? new URLSearchParams(location.search).get('post') ?? 'ao,dof,bloom,vig' : 'ao,dof,bloom,vig').split(','));
  composer.addPass(new RenderPass(scene, camera));
  const ao = new AOPass(scene, camera, width * renderer.getPixelRatio(), height * renderer.getPixelRatio());
  if (on.has('ao')) composer.addPass(ao);
  const dof = new BokehPass(scene, camera, { focus: 1.5, aperture: 0.012, maxblur: 0.02 });
  if (on.has('dof')) composer.addPass(dof);
  const bloom = new UnrealBloomPass(new THREE.Vector2(width, height), 0.28, 0.7, 0.92);
  if (on.has('bloom')) composer.addPass(bloom);
  composer.addPass(new OutputPass());
  const vig = new ShaderPass(VignetteShader);
  if (on.has('vig')) composer.addPass(vig);
  return {
    render(focus) {
      if (focus) dof.uniforms.focus.value = focus;
      composer.render();
    },
    setSize(w, h) {
      composer.setSize(w, h);
      ao.setSize(w * renderer.getPixelRatio(), h * renderer.getPixelRatio());
    },
    dispose() {
      composer.dispose();
    },
  };
}
