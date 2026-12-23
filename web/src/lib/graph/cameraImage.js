// Drawing of a camera report's image (docs/model/camera.md), shared by the editor's camera view
// and the 3D bench's camera monitor. `canvas` is drawn at the sensor's resolution.

/**
 * Draw the grey levels of `report` (image, pixels, max_dn, half_field) on `canvas`.
 * opts: { mode: 'color' | 'gray', lut: 256×3 colour table, scaleBar: true for a 10 µm bar }.
 */
export function drawCamera(canvas, report, { mode = 'color', lut, scaleBar = true } = {}) {
  const n = report.pixels;
  if (canvas.width !== n) canvas.width = n;
  if (canvas.height !== n) canvas.height = n;
  const g = canvas.getContext('2d');
  const img = g.createImageData(n, n);
  const max = report.max_dn || 1;
  for (let i = 0; i < n * n; i++) {
    const t = Math.max(0, Math.min(1, report.image[i] / max));
    const o = i * 4;
    if (mode === 'gray' || !lut) {
      const v = Math.round(255 * t);
      img.data[o] = img.data[o + 1] = img.data[o + 2] = v;
    } else {
      const k = Math.round(255 * t) * 3;
      img.data[o] = lut[k]; img.data[o + 1] = lut[k + 1]; img.data[o + 2] = lut[k + 2];
    }
    img.data[o + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  if (scaleBar && report.half_field > 0) {
    // 10 µm scale bar at the bottom left (or 5 µm on a small field).
    const bar = report.half_field > 20e-6 ? 10e-6 : 5e-6;
    const len = (bar / (2 * report.half_field)) * n;
    g.fillStyle = '#ffffff';
    g.fillRect(Math.round(n * 0.06), Math.round(n * 0.92), Math.max(1, Math.round(len)), Math.max(1, Math.round(n / 96)));
  }
}
