// Procedural textures of the 3D bench (docs/bench-3d.md): printed labels, PCB with traces and
// silkscreen, fiber winding, keyboard, graduated rings, vents and soft contact shadows. Drawn
// on 2D canvases; outside a browser (Node tests) every function returns null.
import { makeCanvas } from './screens.js';

const font = (px, bold = false) => `${bold ? 'bold ' : ''}${px}px "Helvetica Neue", Arial, sans-serif`;

/**
 * Printed text (panel lettering, stickers): `lines` = [text, …] or [{ text, size, bold, color }].
 * opts: { w, h, bg (null = transparent), fg, align, pad }.
 */
export function printed(lines, opts = {}) {
  const w = opts.w ?? 512, h = opts.h ?? 128;
  const c = makeCanvas(w, h);
  if (!c) return null;
  const g = c.getContext('2d');
  if (opts.bg) {
    g.fillStyle = opts.bg;
    g.fillRect(0, 0, w, h);
  }
  if (opts.border) {
    g.strokeStyle = opts.border;
    g.lineWidth = Math.max(2, h * 0.04);
    g.strokeRect(g.lineWidth / 2, g.lineWidth / 2, w - g.lineWidth, h - g.lineWidth);
  }
  const L = lines.map((l) => (typeof l === 'string' ? { text: l } : l));
  const sizes = L.map((l, i) => l.size ?? (i === 0 ? h * 0.42 : h * 0.26));
  const total = sizes.reduce((a, b) => a + b * 1.15, 0);
  let y = (h - total) / 2;
  const pad = opts.pad ?? w * 0.04;
  g.textBaseline = 'top';
  L.forEach((l, i) => {
    let s = sizes[i];
    g.font = font(s, l.bold ?? i === 0);
    while (s > 8 && g.measureText(l.text).width > w - 2 * pad) {
      s -= 1;
      g.font = font(s, l.bold ?? i === 0);
    }
    g.fillStyle = l.color ?? opts.fg ?? '#e8ebf0';
    g.textAlign = opts.align ?? 'left';
    const x = g.textAlign === 'center' ? w / 2 : g.textAlign === 'right' ? w - pad : pad;
    g.fillText(l.text, x, y + (sizes[i] - s) / 2);
    y += sizes[i] * 1.15;
  });
  return c;
}

/**
 * Printed circuit board: solder mask, gold traces from `pads` ([u, v] in 0…1, u along the
 * board's width, v along its depth) to the centre, silkscreen `labels` ([text, u, v]).
 */
export function pcb(pads = [], labels = [], opts = {}) {
  const w = opts.w ?? 512, h = opts.h ?? 384;
  const c = makeCanvas(w, h);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = opts.mask ?? '#1b5e35';
  g.fillRect(0, 0, w, h);
  // Ground pour pattern and mounting holes.
  g.fillStyle = 'rgba(255,255,255,0.035)';
  for (let x = 6; x < w; x += 14) for (let y = 6; y < h; y += 14) g.fillRect(x, y, 3, 3);
  g.fillStyle = '#c9a54a';
  for (const [u, v] of [[0.04, 0.06], [0.96, 0.06], [0.04, 0.94], [0.96, 0.94]]) {
    g.beginPath(); g.arc(u * w, v * h, 9, 0, 2 * Math.PI); g.fill();
    g.fillStyle = '#0b0f0c';
    g.beginPath(); g.arc(u * w, v * h, 5, 0, 2 * Math.PI); g.fill();
    g.fillStyle = '#c9a54a';
  }
  // Traces: 50 Ω microstrips (gold) from each pad to the centre, with a 45° bend.
  g.strokeStyle = '#d6b25a';
  g.lineWidth = opts.trace ?? 7;
  g.lineCap = 'round';
  for (const [u, v] of pads) {
    const x0 = u * w, y0 = v * h, cx = w / 2, cy = h / 2;
    const mx = x0 + (cx - x0) * 0.6;
    g.beginPath(); g.moveTo(x0, y0); g.lineTo(mx, y0); g.lineTo(cx + (x0 < cx ? -40 : 40), cy + (y0 - cy) * 0.3); g.stroke();
  }
  // Small passives.
  g.fillStyle = '#20232a';
  for (let i = 0; i < 10; i++) g.fillRect(w * (0.12 + 0.075 * i), h * 0.82, 12, 6);
  g.fillStyle = '#b8bcc4';
  for (let i = 0; i < 10; i++) { g.fillRect(w * (0.12 + 0.075 * i) - 2, h * 0.82, 3, 6); g.fillRect(w * (0.12 + 0.075 * i) + 11, h * 0.82, 3, 6); }
  // Silkscreen.
  g.fillStyle = '#f2f2ec';
  for (const [t, u, v, size] of labels) {
    g.font = font(size ?? 22, true);
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillText(t, u * w, v * h);
  }
  return c;
}

/** Fiber winding around a spool (wraps horizontally): fine helical turns in the jacket colour. */
export function winding(color = '#f2c81e') {
  const c = makeCanvas(256, 128);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = color;
  g.fillRect(0, 0, 256, 128);
  for (let y = 0; y < 128; y += 2) {
    g.fillStyle = `rgba(0,0,0,${0.08 + 0.1 * ((y / 2) % 3 === 0)})`;
    g.fillRect(0, y, 256, 1);
  }
  g.fillStyle = 'rgba(255,255,255,0.12)';
  for (let y = 1; y < 128; y += 4) g.fillRect(0, y, 256, 1);
  return c;
}

/** Laptop keyboard: key grid on a dark deck. */
export function keyboard() {
  const c = makeCanvas(512, 256);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = '#2a2d33';
  g.fillRect(0, 0, 512, 256);
  g.fillStyle = '#15171b';
  const rows = [14, 14, 13, 12];
  rows.forEach((n, r) => {
    const kw = 480 / 14;
    for (let i = 0; i < n; i++) g.fillRect(16 + i * kw + r * 6, 14 + r * 38, kw - 5, 32);
  });
  g.fillRect(120, 14 + 4 * 38, 270, 32); // space bar
  g.strokeStyle = '#3a3e46';
  g.lineWidth = 2;
  g.strokeRect(186, 200, 140, 50); // trackpad (lower part)
  return c;
}

/** Graduated ring of a rotation mount: 360° scale with numbers every 30°. */
export function graduated() {
  const c = makeCanvas(256, 256);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = '#1f2228';
  g.fillRect(0, 0, 256, 256);
  g.strokeStyle = '#e8ebf0';
  g.fillStyle = '#e8ebf0';
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.font = font(16, true);
  for (let a = 0; a < 360; a += 5) {
    const t = (a * Math.PI) / 180, r0 = a % 30 === 0 ? 100 : 110;
    g.lineWidth = a % 30 === 0 ? 3 : 1.5;
    g.beginPath(); g.moveTo(128 + r0 * Math.cos(t), 128 + r0 * Math.sin(t)); g.lineTo(128 + 122 * Math.cos(t), 128 + 122 * Math.sin(t)); g.stroke();
    if (a % 30 === 0) g.fillText(String(a), 128 + 84 * Math.cos(t), 128 + 84 * Math.sin(t));
  }
  return c;
}

/** Ventilation grille: rows of slots (alpha: slots opaque dark, panel transparent). */
export function vents(cols = 10, rows = 4) {
  const c = makeCanvas(256, 128);
  if (!c) return null;
  const g = c.getContext('2d');
  g.clearRect(0, 0, 256, 128);
  g.fillStyle = 'rgba(8,9,11,0.95)';
  const sw = 256 / cols, sh = 128 / rows;
  for (let i = 0; i < cols; i++) for (let j = 0; j < rows; j++) g.fillRect(i * sw + sw * 0.3, j * sh + sh * 0.15, sw * 0.4, sh * 0.7);
  return c;
}

/** Soft contact shadow: a radial dark falloff (alpha). */
export function contactShadow() {
  const c = makeCanvas(128, 128);
  if (!c) return null;
  const g = c.getContext('2d');
  const gr = g.createRadialGradient(64, 64, 10, 64, 64, 64);
  gr.addColorStop(0, 'rgba(0,0,0,0.55)');
  gr.addColorStop(0.6, 'rgba(0,0,0,0.25)');
  gr.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = gr;
  g.fillRect(0, 0, 128, 128);
  return c;
}

/** Breadboard top: M6 holes on a 25 mm grid (one cell; repeated). */
export function holes(base = '#2d3036') {
  const c = makeCanvas(64, 64);
  if (!c) return null;
  const g = c.getContext('2d');
  g.fillStyle = base;
  g.fillRect(0, 0, 64, 64);
  const gr = g.createRadialGradient(32, 32, 2, 32, 32, 9);
  gr.addColorStop(0, '#07080a');
  gr.addColorStop(0.75, '#121418');
  gr.addColorStop(1, '#3a3e45');
  g.fillStyle = gr;
  g.beginPath(); g.arc(32, 32, 8.5, 0, 2 * Math.PI); g.fill();
  return c;
}
