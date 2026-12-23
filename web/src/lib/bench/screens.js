// Screens and front panels of the 3D bench's instruments (docs/bench-3d.md): drawn on a 2D
// canvas from the run's reports, used as textures. The drawings show the same results as the
// editor's nodes (constellation, optical and electrical spectra, eye, Poincaré sphere,
// readouts); nothing here is invented data.
import { EYE_LUT, eyeIndex, CH_COLORS } from '../colormap.js';
import { dbRange } from '../view2d.js';
import { siu } from '../scope.js';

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

// ---- handheld optical power meter: a backlit LCD with large digits ---------------------------------
/**
 * Power meter screen: the reading in large digits (dBm), the same in W below, an auto range (the
 * decade above the reading) with a bar of the reading in it. `watts`: the power meter's average
 * power, or null before a run.
 */
export function drawPowerMeter(g, w, h, watts) {
  const LCD = '#dfe7de', INKP = '#10161a', DIMP = '#56635c';
  g.fillStyle = LCD;
  g.fillRect(0, 0, w, h);
  const sans = (px, bold = true) => `${bold ? 'bold ' : ''}${px}px system-ui, "Helvetica Neue", Arial, sans-serif`;
  const put = (s, x, y, font, color = INKP, align = 'left') => {
    g.font = font;
    g.fillStyle = color;
    g.textAlign = align;
    g.textBaseline = 'alphabetic';
    g.fillText(s, x, y);
  };
  // Status bar.
  g.fillStyle = '#2c3a33';
  g.fillRect(0, 0, w, h * 0.12);
  put('POWER', w * 0.03, h * 0.09, sans(h * 0.07), LCD);
  put('RANGE AUTO', w * 0.97, h * 0.09, sans(h * 0.07, false), LCD, 'right');
  if (!(watts > 0)) {
    put('– – –', w / 2, h * 0.55, sans(h * 0.3), DIMP, 'center');
    return;
  }
  const dbm = 10 * Math.log10(watts / 1e-3);
  // Large digits, the unit beside them.
  const main = dbm.toFixed(2);
  let fs = h * 0.42;
  g.font = sans(fs);
  while (g.measureText(main).width > w * 0.62 && fs > 10) g.font = sans((fs *= 0.92));
  put(main, w * 0.7, h * 0.56, sans(fs), INKP, 'right');
  put('dBm', w * 0.72, h * 0.56, sans(h * 0.12), INKP);
  // The reading in watts, with an SI prefix.
  put(siu(watts, 'W', 4), w * 0.7, h * 0.72, sans(h * 0.12, false), INKP, 'right');
  // Range bar: the decade above the reading.
  const range = 10 ** Math.ceil(Math.log10(watts) + 1e-9);
  const bx = w * 0.04, by = h * 0.77, bw = w * 0.92, bh = h * 0.07;
  g.strokeStyle = INKP;
  g.lineWidth = Math.max(1, h / 160);
  g.strokeRect(bx, by, bw, bh);
  g.fillStyle = INKP;
  g.fillRect(bx, by, bw * Math.min(1, watts / range), bh);
  for (let i = 1; i < 10; i++) g.fillRect(bx + (bw * i) / 10, by + bh, Math.max(1, h / 200), bh * 0.4);
  put('0', bx, h * 0.94, sans(h * 0.06, false), DIMP);
  put(siu(range, 'W'), bx + bw, h * 0.94, sans(h * 0.06, false), DIMP, 'right');
  g.textAlign = 'left';
}

// ---- scope-style analyzer screens: the same look as the graph-mode views --------------------------
// (ElectricalScope, ScopeEye, ConstellationView, OsaView): black plot area, dotted 10 × 8
// graticule with centre ticks, grey frame, axis readouts every second division, the channel
// colours of the editor.
const SC = { bg: '#05070a', plot: '#000', grid: 'rgba(170,170,170,0.28)', tick: 'rgba(190,190,190,0.45)', frame: '#5b6378', label: '#aab3c5' };
const SANS = (px, bold = false) => `${bold ? 'bold ' : ''}${px}px system-ui, "Helvetica Neue", Arial, sans-serif`;

/**
 * Draw the scope frame and return the plot rectangle { L, T, pw, ph }.
 * opts: { left, right, top, bottom (margins in px), font, xLabels, yLabels (strings at the even
 * divisions), divx, divy, ticks }
 */
function scopeFrame(g, w, h, o = {}) {
  const f = o.font ?? 13;
  const L = o.left ?? 66, T = o.top ?? 8, pw = w - L - (o.right ?? 12), ph = h - T - (o.bottom ?? 28);
  const dx = o.divx ?? 10, dy = o.divy ?? 8;
  g.fillStyle = SC.bg;
  g.fillRect(0, 0, w, h);
  g.fillStyle = SC.plot;
  g.fillRect(L, T, pw, ph);
  g.lineWidth = 1;
  g.strokeStyle = SC.grid;
  g.setLineDash([1, 3]);
  for (let i = 1; i < dx; i++) { const x = Math.round(L + (i / dx) * pw) + 0.5; g.beginPath(); g.moveTo(x, T); g.lineTo(x, T + ph); g.stroke(); }
  for (let i = 1; i < dy; i++) { const y = Math.round(T + (i / dy) * ph) + 0.5; g.beginPath(); g.moveTo(L, y); g.lineTo(L + pw, y); g.stroke(); }
  g.setLineDash([]);
  if (o.ticks !== false) {
    g.strokeStyle = SC.tick;
    for (let i = 0; i <= dx * 5; i++) { const x = Math.round(L + (i / (dx * 5)) * pw) + 0.5, len = i % 5 ? 3 : 6; g.beginPath(); g.moveTo(x, T + ph / 2 - len); g.lineTo(x, T + ph / 2 + len); g.stroke(); }
    for (let i = 0; i <= dy * 5; i++) { const y = Math.round(T + (i / (dy * 5)) * ph) + 0.5, len = i % 5 ? 3 : 6; g.beginPath(); g.moveTo(L + pw / 2 - len, y); g.lineTo(L + pw / 2 + len, y); g.stroke(); }
  }
  g.strokeStyle = SC.frame;
  g.strokeRect(L + 0.5, T + 0.5, pw - 1, ph - 1);
  g.fillStyle = SC.label;
  g.font = SANS(f);
  g.textBaseline = 'alphabetic';
  (o.xLabels ?? []).forEach((s, k, a) => {
    const i = (k / (a.length - 1)) * dx;
    g.textAlign = k === 0 ? 'left' : k === a.length - 1 ? 'right' : 'center';
    g.fillText(s, L + (i / dx) * pw, T + ph + f + 6);
  });
  g.textAlign = 'right';
  (o.yLabels ?? []).forEach((s, k, a) => {
    const i = (k / (a.length - 1)) * dy;
    g.fillText(s, L - 6, T + (i / dy) * ph + f * 0.35);
  });
  g.textAlign = 'left';
  return { L, T, pw, ph };
}

/** Clip drawing to the plot rectangle (call g.restore() afterwards). */
function clipTo(g, { L, T, pw, ph }) {
  g.save();
  g.beginPath();
  g.rect(L, T, pw, ph);
  g.clip();
}

/** "Nice" tick values (1, 2, 2.5, 5 × 10ⁿ) inside [lo, hi], as the SVG plot of the OSA view. */
function niceTicks(lo, hi, n = 5) {
  if (!(hi > lo)) return [lo];
  const raw = (hi - lo) / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((x) => x >= raw) ?? raw;
  const out = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9 * step; v += step) out.push(+v.toPrecision(12));
  return out;
}

/** Constellation density (coherent report: density, density_bins, density_extent, constellation). */
export function drawConstellation(g, w, h, r, acq = 1) {
  g.fillStyle = SC.bg;
  g.fillRect(0, 0, w, h);
  const nb = r.density_bins, d = r.density;
  const side = Math.min(w * 0.64, h - 12);
  const x0 = w - side - 8, y0 = (h - side) / 2;
  // Readouts on the left, like the results of the graph view.
  const ber = r.ber === 0 ? '0' : Number(r.ber).toExponential(1);
  const rows = [[r.format ?? '', '', '#e6ebf5'], ['BER', ber, '#ffd84d'], ['SNR', `${Number(r.snr_db).toFixed(1)} dB`, '#5ce1ff']];
  if (isFinite(r.evm)) rows.push(['EVM', `${(100 * r.evm).toFixed(1)} %`, SC.label]);
  rows.forEach(([a, b, c], i) => {
    const y = i === 0 ? 30 : 62 + (i - 1) * 56;
    g.font = SANS(i === 0 ? 20 : 14, i === 0);
    g.fillStyle = i === 0 ? c : SC.label;
    g.fillText(a, 12, y);
    if (b) { g.font = SANS(22, true); g.fillStyle = c; g.fillText(b, 12, y + 26); }
  });
  g.fillStyle = SC.plot;
  g.fillRect(x0, y0, side, side);
  if (!nb || !d?.length) return;
  // Density with the colour table of the eye scope, scaled to the 99.5 % quantile.
  const nz = Array.from(d).filter((x) => x > 0).sort((a, b) => a - b);
  const top = nz.length ? nz[Math.min(nz.length - 1, Math.floor(0.995 * nz.length))] : 1;
  const img = g.createImageData(nb, nb);
  // Acquisition: the cloud builds up from its dense cores (acq 0 → 1), as hits accumulate on a scope.
  const floor = acq >= 1 ? 0 : 0.01 * top;
  for (let i = 0; i < nb * nb; i++) {
    if (!d[i] || d[i] * acq <= floor) continue;
    const ci = eyeIndex((1000 * Math.min(d[i] * acq, top)) / top, 1000) * 3;
    img.data[4 * i] = EYE_LUT[ci]; img.data[4 * i + 1] = EYE_LUT[ci + 1]; img.data[4 * i + 2] = EYE_LUT[ci + 2]; img.data[4 * i + 3] = 255;
  }
  const tmp = makeCanvas(nb, nb);
  tmp.getContext('2d').putImageData(img, 0, 0);
  g.imageSmoothingEnabled = true;
  g.drawImage(tmp, x0, y0, side, side);
  const ext = r.density_extent ?? 1.5;
  const px = (v) => x0 + ((v + ext) / (2 * ext)) * side, py = (v) => y0 + ((ext - v) / (2 * ext)) * side;
  // Graticule every 0.5 and the I/Q axes.
  g.lineWidth = 1;
  g.strokeStyle = SC.grid;
  g.setLineDash([1, 3]);
  for (let v = -Math.floor(ext * 2) / 2; v <= ext; v += 0.5) {
    g.beginPath(); g.moveTo(Math.round(px(v)) + 0.5, y0); g.lineTo(Math.round(px(v)) + 0.5, y0 + side); g.stroke();
    g.beginPath(); g.moveTo(x0, Math.round(py(v)) + 0.5); g.lineTo(x0 + side, Math.round(py(v)) + 0.5); g.stroke();
  }
  g.setLineDash([]);
  g.strokeStyle = 'rgba(190,190,190,0.55)';
  g.beginPath(); g.moveTo(px(0), y0); g.lineTo(px(0), y0 + side); g.moveTo(x0, py(0)); g.lineTo(x0 + side, py(0)); g.stroke();
  g.strokeStyle = 'rgba(92,225,255,0.9)';
  g.lineWidth = 1.6;
  for (const [re, im] of r.constellation ?? []) {
    g.beginPath(); g.moveTo(px(re) - 6, py(im)); g.lineTo(px(re) + 6, py(im)); g.moveTo(px(re), py(im) - 6); g.lineTo(px(re), py(im) + 6); g.stroke();
  }
  g.fillStyle = SC.label;
  g.font = SANS(13);
  g.fillText('I', x0 + side - 12, py(0) - 4);
  g.fillText('Q', px(0) + 5, y0 + 14);
  g.strokeStyle = SC.frame;
  g.lineWidth = 1;
  g.strokeRect(x0 + 0.5, y0 + 0.5, side - 1, side - 1);
}

/** Optical spectrum (OSA report: wavelength [m], power_dbm), drawn like the OSA view's plot. */
export function drawOsa(g, w, h, r, sweep = 1) {
  const n = r.wavelength?.length ?? 0;
  g.fillStyle = '#0b0e16';
  g.fillRect(0, 0, w, h);
  if (!n) return;
  const s = w / 420;
  const M = { l: 50 * s, r: 10 * s, t: 10 * s, b: 46 * s };
  const pw = w - M.l - M.r, ph = h - M.t - M.b;
  const top = Math.ceil((r.peak.power_dbm + 2) / 10) * 10, bot = top - 60;
  const x0 = r.wavelength[0] * 1e9, x1 = r.wavelength[n - 1] * 1e9;
  const sx = (x) => M.l + ((x - x0) / (x1 - x0)) * pw, sy = (y) => M.t + (1 - (y - bot) / (top - bot)) * ph;
  const fmt = (v) => (Math.abs(v) >= 1e6 || (Math.abs(v) < 0.01 && v !== 0) ? v.toExponential(0) : String(+v.toPrecision(Math.abs(v) >= 1000 ? 6 : 3)));
  g.strokeStyle = '#2a3145';
  g.lineWidth = 1;
  g.strokeRect(M.l + 0.5, M.t + 0.5, pw, ph);
  g.font = SANS(9.5 * s * 1.15);
  g.fillStyle = '#aab3c5';
  g.strokeStyle = '#1c2232';
  for (const t of niceTicks(x0, x1, Math.max(5, Math.round(pw / (110 * s))))) {
    g.beginPath(); g.moveTo(sx(t), M.t); g.lineTo(sx(t), M.t + ph); g.stroke();
    g.textAlign = 'center';
    g.fillText(fmt(t), sx(t), M.t + ph + 15 * s);
  }
  for (const t of niceTicks(bot, top, Math.max(4, Math.round(ph / (140 * s))))) {
    g.beginPath(); g.moveTo(M.l, sy(t)); g.lineTo(M.l + pw, sy(t)); g.stroke();
    g.textAlign = 'right';
    g.fillText(fmt(t), M.l - 6 * s, sy(t) + 3.5 * s);
  }
  clipTo(g, { L: M.l, T: M.t, pw, ph });
  g.lineWidth = 1.8 * s;
  g.lineJoin = 'round';
  // The previous sweep stays on the screen (dim); the sweep line redraws it column by column.
  const last = Math.max(1, Math.round(sweep * (n - 1)));
  const strokeTo = (from, to, color) => {
    g.strokeStyle = color;
    g.beginPath();
    let pen = false;
    for (let i = from; i <= to && i < n; i++) {
      const v = r.power_dbm[i];
      if (!isFinite(v)) continue;
      const X = sx(r.wavelength[i] * 1e9), Y = sy(Math.max(bot, Math.min(top, v)));
      if (pen) g.lineTo(X, Y); else g.moveTo(X, Y);
      pen = true;
    }
    g.stroke();
  };
  if (sweep < 1) strokeTo(last, n - 1, 'rgba(240,138,93,0.4)');
  strokeTo(0, last, '#f08a5d');
  if (sweep < 1) {
    g.strokeStyle = 'rgba(255,255,255,0.35)';
    g.lineWidth = 1;
    g.beginPath(); g.moveTo(sx(r.wavelength[last] * 1e9), M.t); g.lineTo(sx(r.wavelength[last] * 1e9), M.t + ph); g.stroke();
  }
  g.restore();
  g.fillStyle = '#c9d1e0';
  g.font = SANS(10.5 * s * 1.1);
  g.textAlign = 'center';
  g.fillText(`wavelength [nm] · 10 dB/div${r.rbw ? ` · RBW ${(r.rbw * 1e9).toFixed(2)} nm` : ''}`, M.l + pw / 2, h - 19 * s);
  g.fillStyle = '#ffd7b8';
  g.fillText(`Peak ${Number(r.peak.power_dbm).toFixed(2)} dBm at ${(r.peak.wavelength * 1e9).toFixed(2)} nm${isFinite(r.total_power_dbm) ? ` · total ${Number(r.total_power_dbm).toFixed(2)} dBm` : ''}`, M.l + pw / 2, h - 5 * s);
  g.textAlign = 'left';
}

/** Electrical spectrum (ESA report: frequency, channels[] or signal_db/noise_db), as the Spectrum tab. */
export function drawEsa(g, w, h, r, sweep = 1) {
  const freqs = r.frequency ?? [];
  const n = freqs.length;
  const chans = r.channels ?? [{ signal_db: r.signal_db, noise_db: r.noise_db, snr_db: r.snr_db }];
  if (!n || !chans[0]?.signal_db) {
    g.fillStyle = SC.bg;
    g.fillRect(0, 0, w, h);
    return;
  }
  const [lo, hi] = dbRange(chans.flatMap((c) => [c.signal_db, c.noise_db]), 100);
  const fmax = freqs[n - 1];
  const P = scopeFrame(g, w, h, {
    xLabels: [0, 2, 4, 6, 8, 10].map((i) => siu((i / 10) * fmax, 'Hz')),
    yLabels: [0, 2, 4, 6, 8].map((i) => `${+(hi - (i / 8) * (hi - lo)).toFixed(1)} dB`),
  });
  const X = (i) => P.L + (freqs[i] / fmax) * P.pw, Y = (v) => P.T + ((hi - v) / (hi - lo)) * P.ph;
  clipTo(g, P);
  g.lineJoin = 'round';
  // The previous sweep stays on the screen (dim); the sweep line redraws it from the left.
  const last = Math.round(sweep * (n - 1));
  const trace = (ys, color, alpha, width, dash, from = 0, to = n - 1) => {
    g.strokeStyle = color;
    g.globalAlpha = alpha;
    g.lineWidth = width;
    g.setLineDash(dash ?? []);
    g.beginPath();
    let pen = false;
    const step = Math.max(1, Math.floor(n / (2 * P.pw)));
    for (let i = from; i <= to; i += step) {
      const v = ys[i];
      if (v === null || v === undefined || !isFinite(v)) { pen = false; continue; }
      if (pen) g.lineTo(X(i), Y(v)); else g.moveTo(X(i), Y(v));
      pen = true;
    }
    g.stroke();
  };
  chans.forEach((c, i) => {
    if (sweep < 1) {
      if (c.noise_db) trace(c.noise_db, CH_COLORS[i % 4], 0.2, 1.6, [4, 3], last);
      trace(c.signal_db, CH_COLORS[i % 4], 0.4, 2, [], last);
    }
    if (c.noise_db) trace(c.noise_db, CH_COLORS[i % 4], 0.45, 1.6, [4, 3], 0, sweep < 1 ? last : n - 1);
    trace(c.signal_db, CH_COLORS[i % 4], 1, 2, [], 0, sweep < 1 ? last : n - 1);
  });
  if (sweep < 1) {
    g.globalAlpha = 1;
    g.setLineDash([]);
    g.strokeStyle = 'rgba(255,255,255,0.35)';
    g.lineWidth = 1;
    g.beginPath(); g.moveTo(X(last), P.T); g.lineTo(X(last), P.T + P.ph); g.stroke();
  }
  g.globalAlpha = 1;
  g.setLineDash([]);
  g.restore();
  // SNR of each channel in its colour, inside the plot (top right, where the roll-off leaves room).
  g.font = SANS(13, true);
  chans.forEach((c, i) => {
    if (!isFinite(c.snr_db)) return;
    g.fillStyle = CH_COLORS[i % 4];
    g.textAlign = 'right';
    g.fillText(`CH${i + 1}  SNR ${Number(c.snr_db).toFixed(1)} dB`, P.L + P.pw - 8, P.T + 18 + i * 17);
    g.textAlign = 'left';
  });
}

/** Eye diagram (counts row-major, row 0 = top; report width, height, v_min, v_max), as the scope view. */
export function drawEye(g, w, h, r, counts, acq = 1) {
  const span = r?.span_ui ?? 2;
  const vmin = r?.v_min ?? -1, vmax = r?.v_max ?? 1;
  const P = scopeFrame(g, w, h, {
    left: 74,
    xLabels: [0, 2, 4, 6, 8, 10].map((i) => `${+(-span / 2 + (i / 10) * span).toFixed(3)} UI`),
    yLabels: [0, 2, 4, 6, 8].map((i) => siu(vmax - (i / 8) * (vmax - vmin), 'V')),
    ticks: false,
  });
  const ew = r?.width, eh = r?.height;
  if (!counts?.length || !ew || !eh) return;
  let max = 1;
  for (const c of counts) if (c > max) max = c;
  const img = g.createImageData(ew, eh);
  const floor = acq >= 1 ? 0 : 0.01 * max;
  for (let i = 0; i < ew * eh; i++) {
    const c = counts[i] * acq;
    if (c > floor) {
      const k = eyeIndex(c, max) * 3, o = i * 4;
      img.data[o] = EYE_LUT[k]; img.data[o + 1] = EYE_LUT[k + 1]; img.data[o + 2] = EYE_LUT[k + 2]; img.data[o + 3] = 255;
    }
  }
  const tmp = makeCanvas(ew, eh);
  tmp.getContext('2d').putImageData(img, 0, 0);
  g.imageSmoothingEnabled = false;
  g.drawImage(tmp, P.L, P.T, P.pw, P.ph);
  // Graticule over the picture, as on the scope.
  g.lineWidth = 1;
  g.strokeStyle = SC.grid;
  g.setLineDash([1, 3]);
  for (let i = 1; i < 10; i++) { const x = Math.round(P.L + (i / 10) * P.pw) + 0.5; g.beginPath(); g.moveTo(x, P.T); g.lineTo(x, P.T + P.ph); g.stroke(); }
  for (let i = 1; i < 8; i++) { const y = Math.round(P.T + (i / 8) * P.ph) + 0.5; g.beginPath(); g.moveTo(P.L, y); g.lineTo(P.L + P.pw, y); g.stroke(); }
  g.setLineDash([]);
  g.strokeStyle = SC.frame;
  g.strokeRect(P.L + 0.5, P.T + 0.5, P.pw - 1, P.ph - 1);
}

/**
 * Poincaré sphere as in the graph view (PoincareSphere.svelte, compact): dotted graticule globe,
 * the total polarization over time as a colour-graded persistence trace, rings for the sources,
 * a cross for the average, H/V, ±45°, R/L at the axis ends.
 */
const POI_CACHE = new WeakMap(); // report → { w, h, canvas }: the static layer is expensive
export function drawPoincare(g, w, h, r, cursor = null) {
  let c = POI_CACHE.get(r);
  if (!c || c.w !== w || c.h !== h) {
    const cv = makeCanvas(w, h);
    if (!cv) { paintPoincare(g, w, h, r); return; }
    paintPoincare(cv.getContext('2d'), w, h, r);
    c = { w, h, canvas: cv };
    POI_CACHE.set(r, c);
  }
  g.drawImage(c.canvas, 0, 0);
  const t = r.trajectory;
  if (cursor === null || !(t?.s1?.length > 1)) return;
  // The state now (white dot) and the last symbol (fading tail), as the Play button of the graph view.
  const nT = t.s1.length, sps = t.sps ?? 8, tail = Math.min(nT - 1, sps);
  const R0 = 0.42 * Math.min(w, h), cx = w / 2, cy = h / 2 - 4, lw = Math.max(1, Math.min(w, h) / 160);
  const yaw = -0.55, pitch = 0.32;
  const at = (i) => {
    const k = Math.floor(i), u = i - k, k2 = Math.min(nT - 1, k + 1);
    const f = (a) => a[k] + u * (a[k2] - a[k]);
    const [x, y, z] = [f(t.s1), f(t.s2), f(t.s3)];
    const co = Math.cos(yaw), si = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch);
    const x1 = x * co - y * si, y1 = x * si + y * co;
    return [cx + R0 * x1, cy - R0 * (z * cp - y1 * sp), -(y1 * cp + z * sp)];
  };
  for (let j = tail; j >= 0; j -= 0.5) {
    const i = cursor - j;
    if (i < 0) continue;
    const [x, y, d] = at(i);
    const a = 1 - j / (tail + 1);
    g.fillStyle = `rgba(255,255,255,${(d > 0 ? 0.9 : 0.4) * a * a})`;
    g.beginPath(); g.arc(x, y, (j === 0 ? 3.5 : 1.6) * lw, 0, 2 * Math.PI); g.fill();
  }
}

function paintPoincare(g, w, h, r) {
  const yaw = -0.55, pitch = 0.32;
  g.fillStyle = '#000';
  g.fillRect(0, 0, w, h);
  const R0 = 0.42 * Math.min(w, h), cx = w / 2, cy = h / 2 - 4;
  const lw = Math.max(1, Math.min(w, h) / 160);
  const project = (p, R = R0) => {
    const [x, y, z] = p;
    const c = Math.cos(yaw), sn = Math.sin(yaw);
    const x1 = x * c - y * sn, y1 = x * sn + y * c;
    const cp = Math.cos(pitch), sp = Math.sin(pitch);
    return [cx + R * x1, cy - R * (z * cp - y1 * sp), -(y1 * cp + z * sp)];
  };
  const grad = g.createRadialGradient(cx - 0.35 * R0, cy - 0.35 * R0, 0.1 * R0, cx, cy, R0);
  grad.addColorStop(0, 'rgba(60,72,100,0.22)');
  grad.addColorStop(1, 'rgba(20,26,40,0.10)');
  g.fillStyle = grad;
  g.beginPath(); g.arc(cx, cy, R0, 0, 2 * Math.PI); g.fill();
  const path = (pts, front, back, dash) => {
    g.lineWidth = lw;
    g.setLineDash(dash);
    for (let i = 1; i < pts.length; i++) {
      const a = project(pts[i - 1]), b = project(pts[i]);
      g.strokeStyle = a[2] + b[2] > 0 ? front : back;
      g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke();
    }
    g.setLineDash([]);
  };
  const ring = (f) => Array.from({ length: 73 }, (_, i) => f((i / 72) * 2 * Math.PI));
  const dot = [lw, 3 * lw];
  for (const lat of [-60, -30, 30, 60]) {
    const z = Math.sin((lat * Math.PI) / 180), q = Math.cos((lat * Math.PI) / 180);
    path(ring((t) => [q * Math.cos(t), q * Math.sin(t), z]), 'rgba(170,170,170,0.30)', 'rgba(170,170,170,0.10)', dot);
  }
  for (const lon of [30, 60, 120, 150]) {
    const a = (lon * Math.PI) / 180;
    path(ring((t) => [Math.cos(a) * Math.cos(t), Math.sin(a) * Math.cos(t), Math.sin(t)]), 'rgba(170,170,170,0.30)', 'rgba(170,170,170,0.10)', dot);
  }
  path(ring((t) => [Math.cos(t), Math.sin(t), 0]), 'rgba(190,190,190,0.55)', 'rgba(190,190,190,0.18)', []);
  path(ring((t) => [Math.cos(t), 0, Math.sin(t)]), 'rgba(190,190,190,0.40)', 'rgba(190,190,190,0.14)', []);
  path(ring((t) => [0, Math.cos(t), Math.sin(t)]), 'rgba(190,190,190,0.40)', 'rgba(190,190,190,0.14)', []);
  g.strokeStyle = 'rgba(190,190,190,0.55)';
  g.lineWidth = lw;
  g.beginPath(); g.arc(cx, cy, R0, 0, 2 * Math.PI); g.stroke();
  g.font = SANS(11);
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  for (const [a, plus, minus] of [[[1, 0, 0], 'H', 'V'], [[0, 1, 0], '+45°', '−45°'], [[0, 0, 1], 'R', 'L']]) {
    path([a.map((v) => -v), a], 'rgba(255,255,255,0.35)', 'rgba(255,255,255,0.12)', [3 * lw, 3 * lw]);
    for (const [sg, lab] of [[1, plus], [-1, minus]]) {
      const [x, y, d] = project(a.map((v) => v * sg * 1.14));
      g.fillStyle = d > 0 ? '#aab3c5' : '#5b6478';
      g.fillText(lab, x, y);
    }
  }
  g.textBaseline = 'alphabetic';
  // Persistence trace of the total polarization over time (hit histogram through the eye colour table).
  const t = r.trajectory;
  if (t?.s1?.length > 1) {
    const W = Math.round(w), H = Math.round(h);
    const hist = new Float32Array(W * H), front = new Float32Array(W * H);
    const B = Math.max(1.5, 1.7 * lw), ri = Math.ceil(B + 1);
    const splat = (x, y, f, wgt) => {
      const x0 = Math.floor(x), y0 = Math.floor(y);
      for (let dy = -ri; dy <= ri; dy++) {
        const Y = y0 + dy;
        if (Y < 0 || Y >= H) continue;
        for (let dx = -ri; dx <= ri; dx++) {
          const X = x0 + dx;
          if (X < 0 || X >= W) continue;
          const d2 = (X + 0.5 - x) ** 2 + (Y + 0.5 - y) ** 2;
          if (d2 > B * B) continue;
          const a = wgt * (1 - Math.sqrt(d2) / (B + 0.5));
          hist[Y * W + X] += a;
          if (f) front[Y * W + X] += a;
        }
      }
    };
    let prev = null;
    for (let i = 0; i < t.s1.length; i++) {
      const q = project([t.s1[i], t.s2[i], t.s3[i]]);
      if (prev) {
        const steps = Math.max(1, Math.ceil(Math.hypot(q[0] - prev[0], q[1] - prev[1]) / (0.6 * B)));
        for (let k = 0; k < steps; k++) {
          const u = (k + 0.5) / steps;
          splat(prev[0] + u * (q[0] - prev[0]), prev[1] + u * (q[1] - prev[1]), prev[2] + u * (q[2] - prev[2]) > 0, 1 / steps);
        }
      }
      prev = q;
    }
    const vals = [];
    for (let k = 0; k < hist.length; k++) if (hist[k] > 0) vals.push(hist[k]);
    vals.sort((a, b) => a - b);
    const top = vals.length ? vals[Math.min(vals.length - 1, Math.floor(0.995 * vals.length))] : 1;
    const off = makeCanvas(W, H);
    if (off) {
      const og = off.getContext('2d');
      const img = og.createImageData(W, H);
      for (let k = 0; k < W * H; k++) {
        const v = hist[k];
        if (!v) continue;
        const ci = eyeIndex((1000 * Math.min(v, top)) / top, 1000), o = k * 4;
        img.data[o] = EYE_LUT[ci * 3];
        img.data[o + 1] = EYE_LUT[ci * 3 + 1];
        img.data[o + 2] = EYE_LUT[ci * 3 + 2];
        img.data[o + 3] = Math.round(255 * Math.min(1, 0.35 + 0.65 * Math.sqrt(v / top)) * (front[k] >= 0.5 * v ? 1 : 0.35));
      }
      og.putImageData(img, 0, 0);
      g.drawImage(off, 0, 0);
    }
  }
  // Sources: rings; average of all light: a white cross.
  (r.contributions ?? []).forEach((c, i) => {
    const [x, y, d] = project(c.stokes ?? [1, 0, 0, 0]);
    g.globalAlpha = d > 0 ? 1 : 0.5;
    g.strokeStyle = CH_COLORS[i % CH_COLORS.length];
    g.lineWidth = 1.6 * lw;
    g.beginPath(); g.arc(x, y, 5 * lw, 0, 2 * Math.PI); g.stroke();
    g.globalAlpha = 1;
  });
  if (r.stokes) {
    const [x, y] = project(r.stokes), k = 5 * lw;
    g.strokeStyle = '#fff';
    g.lineWidth = 1.4 * lw;
    g.beginPath(); g.moveTo(x - k, y); g.lineTo(x + k, y); g.moveTo(x, y - k); g.lineTo(x, y + k); g.stroke();
  }
  g.textAlign = 'left';
  const f3 = (v) => (v === undefined || v === null ? '—' : (Math.abs(v) < 5e-4 ? 0 : v).toFixed(3));
  text(g, `DOP ${f3(r.dop)} · s (${(r.stokes ?? []).slice(0, 3).map(f3).join(' ')})`, 8, h - 6, 11, '#8a93a8');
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
