// Screens and front panels of the 3D bench's instruments (docs/bench-3d.md): drawn on a 2D
// canvas from the run's reports, used as textures. The drawings show the same results as the
// editor's nodes (constellation, optical and electrical spectra, eye, Poincaré sphere,
// readouts); nothing here is invented data.
import { EYE_LUT, eyeIndex, CH_COLORS } from '../colormap.js';

const BG = '#06110d';
const INK = '#d8f5e6';
const DIM = '#5f7d70';

/** A canvas of w × h px, or null outside a browser (Node tests). */
export function makeCanvas(w, h) {
  if (typeof document === 'undefined') return null;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

function frame(g, w, h, title) {
  g.fillStyle = BG;
  g.fillRect(0, 0, w, h);
  g.strokeStyle = '#1d3a2e';
  g.lineWidth = 1;
  for (let i = 1; i < 10; i++) {
    g.beginPath(); g.moveTo((i * w) / 10, 26); g.lineTo((i * w) / 10, h); g.stroke();
  }
  for (let i = 1; i < 8; i++) {
    g.beginPath(); g.moveTo(0, 26 + (i * (h - 26)) / 8); g.lineTo(w, 26 + (i * (h - 26)) / 8); g.stroke();
  }
  g.fillStyle = '#0d2219';
  g.fillRect(0, 0, w, 24);
  g.fillStyle = INK;
  g.font = '15px ui-monospace, monospace';
  g.textBaseline = 'middle';
  g.fillText(title, 8, 12);
}

function text(g, s, x, y, size = 14, color = INK, align = 'left') {
  g.fillStyle = color;
  g.font = `${size}px ui-monospace, monospace`;
  g.textAlign = align;
  g.textBaseline = 'middle';
  g.fillText(s, x, y);
  g.textAlign = 'left';
}

/** Readout screen: a main value and rows (catalog.js `display`), or plain lines. */
export function drawReadout(g, w, h, title, disp, lines = []) {
  frame(g, w, h, title);
  let y = 60;
  if (disp?.main) {
    text(g, disp.main.label, 12, y, 15, DIM);
    text(g, `${disp.main.value} ${disp.main.unit ?? ''}`.trim(), 12, y + 36, 34, '#9dffc8');
    y += 84;
    for (const [k, v] of disp.rows ?? []) {
      text(g, k, 12, y, 15, DIM);
      text(g, String(v), w - 12, y, 15, INK, 'right');
      y += 24;
    }
  }
  for (const l of lines) {
    text(g, l, 12, y, 16);
    y += 26;
  }
}

/** Constellation density (coherent report: density, density_bins, density_extent, constellation). */
export function drawConstellation(g, w, h, r) {
  frame(g, w, h, `${r.format ?? ''} · BER ${r.ber === 0 ? '0' : Number(r.ber).toExponential(1)} · SNR ${Number(r.snr_db).toFixed(1)} dB`);
  const nb = r.density_bins, d = r.density;
  if (!nb || !d?.length) return;
  const side = Math.min(w, h - 30) - 10;
  const x0 = (w - side) / 2, y0 = 28 + (h - 28 - side) / 2;
  const img = g.createImageData(nb, nb);
  let max = 1;
  for (const c of d) if (c > max) max = c;
  for (let i = 0; i < nb * nb; i++) {
    const c = d[i];
    const o = i * 4;
    if (c > 0) {
      const k = eyeIndex(c, max) * 3;
      img.data[o] = EYE_LUT[k]; img.data[o + 1] = EYE_LUT[k + 1]; img.data[o + 2] = EYE_LUT[k + 2]; img.data[o + 3] = 255;
    } else img.data[o + 3] = 0;
  }
  const tmp = makeCanvas(nb, nb);
  tmp.getContext('2d').putImageData(img, 0, 0);
  g.imageSmoothingEnabled = false;
  g.strokeStyle = '#2f5a47';
  g.beginPath(); g.moveTo(x0 + side / 2, y0); g.lineTo(x0 + side / 2, y0 + side); g.moveTo(x0, y0 + side / 2); g.lineTo(x0 + side, y0 + side / 2); g.stroke();
  g.drawImage(tmp, x0, y0, side, side);
  const ext = r.density_extent ?? 1.5;
  g.strokeStyle = '#5ce1ff';
  g.lineWidth = 1.5;
  for (const [re, im] of r.constellation ?? []) {
    const px = x0 + ((re + ext) / (2 * ext)) * side, py = y0 + ((ext - im) / (2 * ext)) * side;
    g.beginPath(); g.moveTo(px - 5, py); g.lineTo(px + 5, py); g.moveTo(px, py - 5); g.lineTo(px, py + 5); g.stroke();
  }
}

/** Optical spectrum (OSA report: wavelength [m], power_dbm). */
export function drawOsa(g, w, h, r) {
  const n = r.wavelength?.length ?? 0;
  frame(g, w, h, n ? `OSA · peak ${Number(r.peak?.power_dbm).toFixed(1)} dBm @ ${(r.peak?.wavelength * 1e9).toFixed(2)} nm` : 'OSA');
  if (!n) return;
  const top = Math.ceil((r.peak.power_dbm + 2) / 10) * 10, bot = top - 60;
  const X = (i) => (i / (n - 1)) * w, Y = (v) => 26 + ((top - Math.max(bot, v)) / (top - bot)) * (h - 46);
  g.strokeStyle = '#ffd84d';
  g.lineWidth = 2;
  g.beginPath();
  r.power_dbm.forEach((v, i) => (i ? g.lineTo(X(i), Y(v)) : g.moveTo(X(i), Y(v))));
  g.stroke();
  text(g, `${(r.wavelength[0] * 1e9).toFixed(0)} nm`, 6, h - 10, 13, DIM);
  text(g, `${(r.wavelength[n - 1] * 1e9).toFixed(0)} nm`, w - 6, h - 10, 13, DIM, 'right');
  text(g, '10 dB/div', w / 2, h - 10, 13, DIM, 'center');
}

/** Electrical spectrum (ESA report: frequency, signal_db, noise_db). */
export function drawEsa(g, w, h, r) {
  const n = r.frequency?.length ?? 0;
  frame(g, w, h, n ? `ESA · SNR ${Number(r.snr_db).toFixed(1)} dB` : 'ESA');
  if (!n) return;
  const all = [...r.signal_db, ...r.noise_db].filter(isFinite);
  const top = Math.ceil(Math.max(...all) / 10) * 10, bot = top - 80;
  const X = (i) => (i / (n - 1)) * w, Y = (v) => 26 + ((top - Math.max(bot, v)) / (top - bot)) * (h - 46);
  const line = (ys, color) => {
    g.strokeStyle = color;
    g.lineWidth = 2;
    g.beginPath();
    ys.forEach((v, i) => (i ? g.lineTo(X(i), Y(v)) : g.moveTo(X(i), Y(v))));
    g.stroke();
  };
  line(r.noise_db, '#3d5a73');
  line(r.signal_db, CH_COLORS[0]);
  text(g, `0–${(r.frequency[n - 1] / 1e9).toFixed(0)} GHz · 10 dB/div`, w / 2, h - 10, 13, DIM, 'center');
}

/** Eye diagram (counts row-major, row 0 = top; report width, height). */
export function drawEye(g, w, h, r, counts) {
  frame(g, w, h, `Eye · ${r?.span_ui ?? 2} UI`);
  const ew = r?.width, eh = r?.height;
  if (!counts?.length || !ew || !eh) return;
  let max = 1;
  for (const c of counts) if (c > max) max = c;
  const img = g.createImageData(ew, eh);
  for (let i = 0; i < ew * eh; i++) {
    const c = counts[i];
    const o = i * 4;
    if (c > 0) {
      const k = eyeIndex(c, max) * 3;
      img.data[o] = EYE_LUT[k]; img.data[o + 1] = EYE_LUT[k + 1]; img.data[o + 2] = EYE_LUT[k + 2]; img.data[o + 3] = 255;
    }
  }
  const tmp = makeCanvas(ew, eh);
  tmp.getContext('2d').putImageData(img, 0, 0);
  g.drawImage(tmp, 0, 28, w, h - 30);
}

/** Poincaré sphere seen along s3 (s1 right, s2 up): one dot per source (report contributions). */
export function drawPoincare(g, w, h, r) {
  frame(g, w, h, `Polarimeter · DOP ${Number(r.dop ?? 0).toFixed(3)}`);
  const R = Math.min(w, h - 30) / 2 - 12, cx = w / 2, cy = 28 + (h - 28) / 2;
  g.strokeStyle = '#2f5a47';
  g.lineWidth = 1.5;
  g.beginPath(); g.arc(cx, cy, R, 0, 2 * Math.PI); g.stroke();
  g.beginPath(); g.ellipse(cx, cy, R, R * 0.3, 0, 0, 2 * Math.PI); g.stroke();
  (r.contributions ?? []).forEach((c, i) => {
    const s = c.stokes ?? [1, 0, 0, 0];
    const s0 = s[0] || 1;
    g.fillStyle = CH_COLORS[i % CH_COLORS.length];
    g.beginPath(); g.arc(cx + (R * s[1]) / s0, cy - (R * s[2]) / s0, 6, 0, 2 * Math.PI); g.fill();
  });
}

/** Laptop screen of a data source: the ideal constellation (QAM) or the pattern name. */
export function drawData(g, w, h, kind, params) {
  g.fillStyle = '#0f1726';
  g.fillRect(0, 0, w, h);
  text(g, kind === 'qam_source' ? 'QAM symbol source' : 'Pattern generator', 14, 22, 16, '#cfe0ff');
  if (kind === 'qam_source') {
    const m = params.format === '16qam' ? 4 : 2;
    const side = Math.min(w, h) * 0.6, x0 = (w - side) / 2, y0 = 44 + (h - 44 - side) / 2;
    g.fillStyle = '#5ce1ff';
    for (let i = 0; i < m; i++) for (let j = 0; j < m; j++) {
      g.beginPath(); g.arc(x0 + ((i + 0.5) * side) / m, y0 + ((j + 0.5) * side) / m, 6, 0, 2 * Math.PI); g.fill();
    }
    text(g, params.format === '16qam' ? '16-QAM · 4 bit/symbol' : 'QPSK · 2 bit/symbol', 14, h - 18, 15, '#9fb4d8');
  } else {
    const lv = params.levels ?? 4;
    text(g, lv === 2 ? 'NRZ · PRBS13' : `PAM-4 · ${(params.pattern ?? 'prbs13q').toUpperCase()}`, 14, 60, 20, '#ffd84d');
  }
}

/** Front panel of a laser source: wavelength and power from the parameters. */
export function drawLaserPanel(g, w, h, lines) {
  g.fillStyle = '#071018';
  g.fillRect(0, 0, w, h);
  lines.forEach((l, i) => text(g, l, 10, 22 + i * 30, i === 0 ? 22 : 17, i === 0 ? '#7dff8a' : '#bfe8c8'));
}

/** Label plate (sprite above a part): node id and kind label. */
export function drawLabel(g, w, h, id, label, accent) {
  g.clearRect(0, 0, w, h);
  g.fillStyle = 'rgba(16,19,28,0.86)';
  const r = 10;
  g.beginPath();
  g.moveTo(r, 0); g.lineTo(w - r, 0); g.quadraticCurveTo(w, 0, w, r); g.lineTo(w, h - r); g.quadraticCurveTo(w, h, w - r, h);
  g.lineTo(r, h); g.quadraticCurveTo(0, h, 0, h - r); g.lineTo(0, r); g.quadraticCurveTo(0, 0, r, 0);
  g.fill();
  g.strokeStyle = accent ?? '#39425a';
  g.lineWidth = 3;
  g.stroke();
  // Shrink the kind label until it fits the plate.
  let size = 30;
  g.font = `${size}px ui-monospace, monospace`;
  while (size > 14 && g.measureText(label).width > w - 24) {
    size--;
    g.font = `${size}px ui-monospace, monospace`;
  }
  text(g, id, 14, h * 0.3, 36, '#ffffff');
  text(g, label, 14, h * 0.74, size, '#c3cbdb');
}

/**
 * Warning sign above a part: 'laser' (laser hazard symbol with the class), 'warning'
 * (amber triangle) or 'error' (red disc).
 */
export function drawSign(g, w, h, level, text = '') {
  g.clearRect(0, 0, w, h);
  const cx = w / 2;
  if (level === 'error') {
    g.fillStyle = '#d93a3a';
    g.beginPath(); g.arc(cx, h * 0.42, h * 0.38, 0, 2 * Math.PI); g.fill();
    g.strokeStyle = '#ffffff'; g.lineWidth = h * 0.05; g.stroke();
    g.fillStyle = '#ffffff';
    g.font = `bold ${h * 0.5}px Arial, sans-serif`;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    g.fillText('!', cx, h * 0.44);
    return;
  }
  // Triangle (ISO 7010 style): yellow with black border.
  const top = h * 0.06, base = h * 0.8, half = (base - top) / Math.sqrt(3);
  g.lineJoin = 'round';
  g.fillStyle = level === 'laser' ? '#ffd400' : '#ffb020';
  g.strokeStyle = '#111111';
  g.lineWidth = h * 0.07;
  g.beginPath(); g.moveTo(cx, top); g.lineTo(cx + half * 1.15, base); g.lineTo(cx - half * 1.15, base); g.closePath();
  g.fill(); g.stroke();
  g.fillStyle = '#111111';
  if (level === 'laser') {
    // Laser symbol: a sunburst with a beam to the right (ISO 7010 W004).
    const sy = base - (base - top) * 0.36, r = h * 0.075;
    g.beginPath(); g.arc(cx - h * 0.04, sy, r, 0, 2 * Math.PI); g.fill();
    g.lineWidth = h * 0.028;
    g.strokeStyle = '#111111';
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * 2 * Math.PI;
      const r1 = r * 1.5, r2 = r * (i % 2 ? 2.2 : 2.7);
      g.beginPath(); g.moveTo(cx - h * 0.04 + r1 * Math.cos(a), sy + r1 * Math.sin(a)); g.lineTo(cx - h * 0.04 + r2 * Math.cos(a), sy + r2 * Math.sin(a)); g.stroke();
    }
    g.lineWidth = h * 0.035;
    g.beginPath(); g.moveTo(cx - h * 0.04, sy); g.lineTo(cx + half * 0.85, sy); g.stroke();
  } else {
    g.font = `bold ${h * 0.46}px Arial, sans-serif`;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    g.fillText('!', cx, base - (base - top) * 0.36);
  }
  if (text) {
    g.font = `bold ${h * 0.16}px Arial, sans-serif`;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    g.fillStyle = '#111111';
    g.fillRect(cx - w * 0.3, h * 0.83, w * 0.6, h * 0.16);
    g.fillStyle = level === 'laser' ? '#ffd400' : '#ffb020';
    g.fillText(text, cx, h * 0.915);
  }
}

/** Power tag on a cable of the followed light path. */
export function drawTag(g, w, h, s) {
  g.clearRect(0, 0, w, h);
  g.fillStyle = 'rgba(16,19,28,0.9)';
  g.strokeStyle = '#f08a5d';
  g.lineWidth = 4;
  const r = h / 2 - 3;
  g.beginPath();
  g.moveTo(r + 3, 3); g.lineTo(w - r - 3, 3); g.arc(w - r - 3, h / 2, r, -Math.PI / 2, Math.PI / 2); g.lineTo(r + 3, h - 3); g.arc(r + 3, h / 2, r, Math.PI / 2, 1.5 * Math.PI);
  g.fill(); g.stroke();
  g.fillStyle = '#ffd7b8';
  g.font = `bold ${h * 0.5}px ui-monospace, monospace`;
  g.textAlign = 'center'; g.textBaseline = 'middle';
  g.fillText(s, w / 2, h / 2 + 1);
}
