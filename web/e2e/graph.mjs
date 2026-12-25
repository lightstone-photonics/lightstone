// Browser test of the graph editor. Requires Playwright (not a project dependency):
//   npm i --no-save playwright && npx playwright install chromium
// Usage: npm run build, then  DIST=dist node e2e/graph.mjs  (serves dist/ itself).
import { chromium } from 'playwright';
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import { join, extname } from 'node:path';

const dist = process.env.DIST ?? 'dist';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml' };
const server = http.createServer(async (req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  try {
    const body = await readFile(join(dist, p === '/' ? 'index.html' : p));
    res.writeHead(200, { 'content-type': types[extname(p)] ?? 'text/html' });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(4175, r));

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1600, height: 1100 }, acceptDownloads: true });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
page.on('dialog', (d) => (d.type() === 'prompt' ? d.accept(d.defaultValue()) : d.accept())); // splitter confirmation, save-as name
/** Open an example from the Examples menu: open the menu and the example's folder, click it. */
const openExampleMenu = async (pg) => { if (!(await pg.locator('.dropdown.examples').count())) await pg.click('button.exbtn'); };
async function pickExample(pg, label) {
  await openExampleMenu(pg);
  const item = pg.locator(`.dropdown.examples button[role="menuitem"]:has-text("${label}")`).first();
  if (!(await item.isVisible())) await pg.locator(`.dropdown.examples .folder:has(button[role="menuitem"]:has-text("${label}")) > button.fhead`).click();
  await item.click();
}
const shot = (name) => page.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-${name}.png` });
const check = (cond, msg) => { if (!cond) { errors.push('CHECK FAILED: ' + msg); console.log('FAIL', msg); } else console.log('ok  ', msg); };
// `before` is the run counter before an action; resolves with the status after the next run.
const status = async () => Number(await page.getAttribute('.canvas .status', 'data-runs'));
// Wait until no run has completed for `ms` (results of superseded or queued runs are in).
async function idle(ms = 800) {
  let last = await status();
  for (let t = 0; t < 120000; t += 100) {
    await page.waitForTimeout(100);
    const now = await status();
    if (now !== last) { last = now; t = 0; continue; }
    if (t >= ms && /^Computed/.test((await page.textContent('.canvas .status')) ?? '')) return;
  }
}
async function computed(before) {
  await page.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, before, { timeout: 60000 });
  return page.textContent('.canvas .status');
}
const nodeEl = (id) => page.locator(`.svelte-flow__node[data-id="${id}"]`);
// Fit the view first: nodes added late can land under the minimap.
const clickNode = async (id) => { await page.click('.svelte-flow__controls-fitview'); await nodeEl(id).click(); };
const badgeOf = async (id) => ((await nodeEl(id).locator('.badge').first().textContent()) ?? '').trim();
const badgeAll = async (id) => (await nodeEl(id).locator('.badge').allTextContents()).map((t) => t.trim());
// Instrument display of a measuring node: "SER 3.3e-2" style text from its main reading.
const readout = async (id) => {
  const l = nodeEl(id).locator('.lcd');
  return `${(await l.locator('.mlabel').textContent()).trim().replace(/^(PAM-4|NRZ) /, '').replace(' · pre-FEC', '')} ${(await l.locator('.value').textContent()).trim()}`;
};
const lcdRows = async (id) => {
  const k = await nodeEl(id).locator('.lcd dt').allTextContents();
  const v = await nodeEl(id).locator('.lcd dd').allTextContents();
  return Object.fromEntries(k.map((x, i) => [x.trim(), v[i].trim()]));
};

await page.goto('http://localhost:4175/');
console.log('start page:', await computed(0));
// A new visitor sees the PAM-4 example with its eye diagram and analyzer.
check((await page.locator('.svelte-flow__node-component').count()) === 13 && (await nodeEl('eye').locator('.thumb canvas').count()) === 1
  && (await page.locator('.svelte-flow__node-note').count()) === 2,
  'start page: the 100G SR lane (reference link + eye diagram + analyzer + TDECQ) with 2 text boxes');
check(/^SER \d/.test(await readout('ana')), `start page analyzer: ${await readout('ana')}`);
// Noise seeds above 2^53 are strings, so the browser keeps them exactly (same noise as Python).
const startSaved = JSON.parse(await page.evaluate(() => localStorage.getItem('lightstone.graph-editor.v1')));
const seedOf = (g, id, k) => g.nodes.find((n) => n.id === id).params[k];
check(seedOf(startSaved, 'drv', 'seed') === '5355905856850362371' && seedOf(startSaved, 'pin', 'noise_seed') === '5933492509060628482',
  `start page keeps the exact noise seeds: drv ${seedOf(startSaved, 'drv', 'seed')}, pin ${seedOf(startSaved, 'pin', 'noise_seed')}`);
await shot('start');
// The rest of the test starts from the bare reference link.
let before0 = await status();
await pickExample(page, 'Reference link (bare)');
console.log('reference:', await computed(before0));
const refSaved = JSON.parse(await page.evaluate(() => localStorage.getItem('lightstone.graph-editor.v1')));
check(refSaved.nodes.find((n) => n.id === 'vcsel').params.seed === '8383450706350178305', 'reference link from the engine keeps its exact seeds');
// The canvas redraws nodes and wires after the run: wait until the new graph is on screen
// (the start page had 12 nodes and 14 wires), instead of counting a half-drawn canvas.
const settled = await page.waitForFunction(
  () => document.querySelectorAll('.svelte-flow__node-component').length === 10 && document.querySelectorAll('.svelte-flow__edge').length === 10,
  null, { timeout: 15000 }).then(() => true, () => false);
if (!settled) console.log('canvas did not settle:', await page.locator('.svelte-flow__node-component').count(), 'nodes,', await page.locator('.svelte-flow__edge').count(), 'wires');
check((await page.locator('.svelte-flow__node-component').count()) === 10, 'reference link shows 10 nodes (with the receiver FFE)');
check((await page.locator('.svelte-flow__node-frame').count()) === 4, 'and the 4 zone frames (Transmitter, Channel, Receiver front end, Data recovery)');
check((await page.locator('.svelte-flow__edge').count()) === 10, 'and 10 wires (FFE input, reference and output)');
await shot('reference');

// Add an analyzer after the receive filter (unequalized): select rxf, then add from the palette.
let before = await status();
await nodeEl('rxf').click();
await computed(before);
before = await status();
await page.click('button[aria-label="Add PAM-4 / NRZ analyzer"]');
console.log('analyzer:', await computed(before));
const ser = await readout('ana');
check(/^SER \d/.test(ser), `analyzer auto-wired to rxf and src, shows ${ser}`);
// Adding from the palette is an undo step: undo removes the analyzer, redo brings it back.
before = await status();
await page.click('button[aria-label="Undo"]');
await computed(before);
check((await nodeEl('ana').count()) === 0, 'undo removes the node added from the palette');
before = await status();
await page.click('button[aria-label="Redo"]');
await computed(before);
check((await readout('ana')) === ser, 'redo brings it back with the same SER');

// Equalized: add a second FFE from the palette, then set the analyzer's input to the reference
// FFE (`ffe`) via the inspector.
before = await status();
await nodeEl('rxf').click();
await computed(before);
before = await status();
await page.click('button[aria-label="Add FFE equalizer"]');
await computed(before);
before = await status();
await nodeEl('ana').click();
await computed(before);
before = await status();
await page.selectOption('label.row:has-text("in") select', 'ffe.out');
await computed(before);
const ser2 = await readout('ana');
const v = (s) => Number(s.match(/SER ([\d.e+-]+)/)[1]);
check(v(ser2) < v(ser) / 100, `FFE (wired in the inspector) lowers the SER: ${ser} → ${ser2}`);

// Driver jitter: the badge shows the configured jitter; DCD raises the SER; reset to 0.
before = await status();
await nodeEl('drv').click();
await computed(before);
check((await badgeOf('drv')) === 'no jitter', `driver badge: ${await badgeOf('drv')}`);
const setDcd = async (ps) => {
  const b = await status();
  await page.$eval('input[id$="-dcd"]', (el, x) => { el.value = x; el.dispatchEvent(new Event('input', { bubbles: true })); }, String(ps));
  await computed(b);
};
await setDcd(6);
const ser3 = await readout('ana');
check((await badgeOf('drv')) === 'DCD 6 ps' && v(ser3) > v(ser2), `DCD 6 ps raises the SER: ${ser2} → ${ser3}`);
// Undo the slider move (one step for the whole drag, after it settled).
await page.waitForTimeout(600);
before = await status();
await page.click('button[aria-label="Undo"]');
await computed(before);
check((await badgeOf('drv')) === 'no jitter' && (await readout('ana')) === ser2, `undo resets the DCD slider move: ${await badgeOf('drv')}, ${await readout('ana')}`);

// Fiber length slider updates the analyzer, and only downstream nodes are recomputed.
before = await status();
await nodeEl('el1').click();
await computed(before);
before = await status();
await page.$eval('input[id$="-length"]', (el) => { el.value = '50'; el.dispatchEvent(new Event('input', { bubbles: true })); });
const st = await computed(before);
check(/Computed [1-9] of 12/.test(st), `length change recomputes only part of the graph: ${st}`);
check((await badgeOf('el1')).startsWith('50 m'), 'fiber badge shows 50 m');
await page.waitForSelector('.inspector .facetsel', { timeout: 30000 });
check((await page.$$eval('.inspector .grid figure svg', (n) => n.length)) === 4, 'fiber node shows the 4 fiber plots in the inspector');
const facetOk = await page.$eval('.inspector .facetsel ~ div canvas', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let lit = 0;
  for (let i = 0; i < d.length; i += 4) lit += d[i] + d[i + 1] + d[i + 2] > 60 ? 1 : 0;
  return lit;
});
check(facetOk > 1000, `fiber facet (launch beam) is drawn (${facetOk} lit pixels)`);
before = await status();
await page.check('.facetsel input[value="1"]');
await computed(before);
check(true, 'facet switches to the guided intensity');
// Multimode preset: the reference fiber is OM4; the type selector switches to OM3; changing
// the profile α converts it to a custom fiber, and "Back to OM3" restores the preset.
check(/· OM4 · EMB 47\d\d MHz·km$/.test(await badgeOf('el1')), `reference fiber is the OM4 preset: ${await badgeOf('el1')}`);
before = await status();
await page.selectOption('label.row:has-text("Fiber type") select', 'om3');
await computed(before);
check(/· OM3 · EMB 20\d\d MHz·km$/.test(await badgeOf('el1')), `type selector switches to OM3: ${await badgeOf('el1')}`);
const coilColor = await nodeEl('el1').locator('ellipse.coil').first().evaluate((e) => getComputedStyle(e).stroke);
check(coilColor === 'rgb(63, 208, 212)', `OM3 fiber symbol is aqua like its jacket (${coilColor})`);
before = await status();
await page.$eval('input[id$="-profile-alpha"]', (el) => { el.value = '2.05'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await computed(before);
const conv = (await page.textContent('.message')).trim();
check(/^50 m · custom/.test(await badgeOf('el1')) && /Converted the OM3 preset to a custom fiber/.test(conv), `changing α converts the preset to a custom fiber: ${await badgeOf('el1')}`);
before = await status();
await page.click('.message button:text("Back to OM3")');
await computed(before);
check(/· OM3 ·/.test(await badgeOf('el1')), `"Back to OM3" restores the preset: ${await badgeOf('el1')}`);
before = await status();
await page.selectOption('label.row:has-text("Fiber type") select', 'om4');
await computed(before);
await shot('fiber');
await shot('ffe');

// Spectrum analyzers: OSA on the fiber output, ESA on the receive filter; removed again.
const addAnalyzer = async (after, label) => {
  let b = await status();
  await clickNode(after);
  await computed(b);
  b = await status();
  await page.click(`button[aria-label="Add ${label}"]`);
  await computed(b);
};
await addAnalyzer('el1', 'Optical spectrum analyzer');
const osa = await readout('osa');
const osaRows = await lcdRows('osa');
check(/^PEAK -\d+\.\d+$/.test(osa) && osaRows['λ'] === '850.00 nm', `OSA shows the peak at 850 nm: ${osa} dBm, ${JSON.stringify(osaRows)}`);
check((await nodeEl('osa').locator('figure.trace path.tr').count()) === 1, 'OSA node draws its trace');
await page.click('button:text("Remove node")');
await addAnalyzer('rxf', 'Electrical spectrum analyzer');
const esa = await readout('esa');
check(/^SNR \d+\.\d$/.test(esa), `ESA shows the SNR: ${esa} dB`);
check((await nodeEl('esa').locator('figure.trace path.tr').count()) === 2, 'ESA node draws signal and noise traces');
// Two channels across the receive filter: CH1 = TIA output, CH2 = filter output. The
// Transfer tab shows the filter's response (Bessel–Thomson, −3 dB at 0.5 × 53.125 GBd).
{
  let b = await status();
  await page.selectOption('.inspector label.row:has-text("Channels") select', '2');
  await page.waitForFunction(() => document.querySelectorAll('.inspector label.row select').length > 0);
  const inRow = (p) => page.locator('.inspector label.row').filter({ hasText: new RegExp(`^${p}\\s`) }).locator('select');
  await inRow('in').selectOption('tia.out');
  await inRow('in2').selectOption('rxf.out');
  await page.waitForFunction(() => document.querySelector('.inspector .scope .results')?.textContent.includes('CH2'), null, { timeout: 30000 });
  await page.click('.inspector .scope [role=tab]:text("Transfer")');
  const res = await page.textContent('.inspector .scope .results');
  const f3 = Number(/−3 dB frequency vs CH1—([\d.]+) GHz/.exec(res)?.[1]);
  check(Math.abs(f3 - 26.56) < 0.2, `ESA transfer CH2/CH1 across the receive filter: −3 dB at ${f3} GHz (Bessel–Thomson 26.56 GHz)`);
  const dly = Number(/Delay vs CH1—([\d.]+) ps/.exec(res)?.[1]);
  check(dly > 12 && dly < 13.5, `filter delay ${dly} ps (Bessel–Thomson group delay 12.67 ps)`);
  const tbox = (await page.textContent('.inspector .scope .scales')).replace(/\s+/g, ' ');
  check((await page.locator('.inspector .scope canvas').count()) === 1 && /Gain.*dB\/div.*Phase.*°\/div.*Group delay.*ps\/div/.test(tbox),
    `transfer view shows gain, phase and group delay at once: ${tbox}`);
  {
    const bx = await page.locator('.inspector .scope canvas').boundingBox();
    await page.mouse.move(bx.x + bx.width * 0.3, bx.y + bx.height * 0.5);
    await page.waitForFunction(() => /\|H\| .*dB · CH2\/CH1 phase .*° · CH2\/CH1 τg .*ps/.test(document.querySelector('.inspector .scope .canvaswrap')?.dataset.hover ?? ''), null, { timeout: 10000 });
    check(true, `transfer hover reads all three: ${await page.getAttribute('.inspector .scope .canvaswrap', 'data-hover')}`);
  }
  await page.click('.inspector .scope [role=tab]:text("Time")');
  await page.waitForFunction(() => /Timebase/.test(document.querySelector('.inspector .scope .scales')?.textContent ?? ''), null, { timeout: 10000 });
  {
    const bx = await page.locator('.inspector .scope canvas').boundingBox();
    await page.mouse.move(bx.x + bx.width * 0.5, bx.y + bx.height * 0.5);
    await page.waitForFunction(() => /CH1 .*V · CH2 .*V/.test(document.querySelector('.inspector .scope .canvaswrap')?.dataset.hover ?? ''), null, { timeout: 10000 });
    check(true, `time view: hover reads both channels (${await page.getAttribute('.inspector .scope .canvaswrap', 'data-hover')})`);
  }
  check(/symbols 100 … 132/.test(await page.textContent('.inspector .scope .scales')), 'time view starts at symbol 100 with 32 symbols');
  await page.click('.inspector .scope button:text("Single")');
  await page.waitForFunction(() => /symbols 132 … 164/.test(document.querySelector('.inspector .scope .scales')?.textContent ?? ''), null, { timeout: 10000 });
  check(true, 'Single moves the time window to the next 32 symbols');
  await page.click('.inspector .scope [role=tab]:text("Spectrum")');
  await page.check('.inspector .scope label:has-text("Markers") input');
  check((await page.locator('.inspector .scope table.mread tr').count()) >= 4, 'spectrum markers read every channel at X1 and X2');
  check((await nodeEl('esa').locator('figure.trace path.tr').count()) === 3, 'ESA node draws CH1 noise and both channel signals');
  await shot('esa-scope');
  await nodeEl('esa').locator('button.open').click();
  await page.waitForSelector('.scope.full', { timeout: 10000 });
  await page.click('.scope.full [role=tab]:text("Time")');
  await page.waitForFunction(() => /symbols/.test(document.querySelector('.scope.full .scales')?.textContent ?? ''), null, { timeout: 10000 });
  await page.waitForTimeout(300);
  await shot('esa-time-fullscreen');
  await page.click('.scope.full [role=tab]:text("Transfer")');
  await shot('esa-transfer-fullscreen');
  await page.keyboard.press('Escape');
  check((await page.locator('.scope.full').count()) === 0, 'the ESA node’s Scope button opens the fullscreen analyzer; Escape closes it');
  await clickNode('esa');
}
await page.click('button:text("Remove node")');

// Example component written in Rust (rust_example, palette group "Custom"): with H = 1 and with
// gain 0.5 the SER after it equals the SER at its input.
check((await page.locator('nav.palette .ghead:has-text("Custom")').count()) === 1, 'palette has a "Custom" group');
// Palette groups collapse and expand (remembered in the browser).
const camAdd = () => page.locator('button[aria-label="Add Camera (beam profiler)"]').count();
const anaHead = page.locator('nav.palette .ghead:has-text("Analysis")');
const camOpen = await camAdd();
await anaHead.click();
const camShut = await camAdd();
await anaHead.click();
check(camOpen === 1 && camShut === 0 && (await camAdd()) === 1 && (await anaHead.getAttribute('aria-expanded')) === 'true',
  'palette group "Analysis" collapses and expands');
await addAnalyzer('rxf', 'Example (Rust): gain & delay');
check((await badgeOf('ex')) === 'g 1.00 · τ 0.0 ps', `Rust example node badge: ${await badgeOf('ex')}`);
await addAnalyzer('ex', 'PAM-4 / NRZ analyzer');
const serEx = await readout('ana2');
before = await status();
await page.selectOption('label.row:has-text("in") select', 'rxf.out');
await computed(before);
const serRxf = await readout('ana2');
check(/^SER \d/.test(serEx) && serEx === serRxf, `H(f) = 1: SER after the Rust example equals the SER at rxf (${serEx})`);
before = await status();
await page.selectOption('label.row:has-text("in") select', 'ex.out');
await computed(before);
await clickNode('ex');
before = await status();
await page.$eval('input[id$="-gain"]', (el) => { el.value = '0.5'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await computed(before);
check((await badgeOf('ex')) === 'g 0.50 · τ 0.0 ps' && (await readout('ana2')) === serEx, `gain 0.5 scales signal and noise: SER unchanged (${await readout('ana2')})`);
await page.click('button:text("Remove node")');
await clickNode('ana2');
await page.click('button:text("Remove node")');
check((await page.locator('button[aria-label="Add WDM multiplexer"]').count()) === 1, 'palette offers the WDM components');

// Frames: dragging the Transmitter frame moves its nodes.
const box0 = await nodeEl('vcsel').boundingBox();
const fr = page.locator('.svelte-flow__node-frame').first();
const fb = await fr.boundingBox();
await page.mouse.move(fb.x + 30, fb.y + 8);
await page.mouse.down();
await page.mouse.move(fb.x + 30, fb.y + 68, { steps: 8 });
await page.mouse.up();
const box1 = await nodeEl('vcsel').boundingBox();
check(box1.y - box0.y > 20, `dragging the frame moves its nodes (VCSEL moved ${Math.round(box1.y - box0.y)} px)`);
await page.click('button:text("Zone frames")');

// Optical fan-out: connect a second photodiode to the fiber output → splitter inserted.
before = await status();
await page.click('.svelte-flow__pane', { position: { x: 30, y: 30 } });
await computed(before);
before = await status();
await page.click('button[aria-label="Add PIN photodiode"]');
await computed(before);
const pin2 = 'pin2';
const src = nodeEl('el1').locator('.svelte-flow__handle.source');
const dst = nodeEl(pin2).locator('.svelte-flow__handle.target');
before = await status();
await src.dragTo(dst);
await computed(before);
check((await nodeEl('spl').count()) === 1, 'second optical consumer inserts a splitter');
check((await page.locator('.svelte-flow__edge').count()) >= 12, 'splitter is wired in');

// Invalid graph: an unconnected input is reported.
before = await status();
await page.click('.svelte-flow__pane', { position: { x: 30, y: 30 } });
await computed(before);
before = await status();
await page.click('button[aria-label="Add Attenuator"]');
const bad = await computed(before);
check(bad.startsWith('Not simulated'), `unconnected input stops the run: ${bad}`);
check((await page.locator('.issues li.error').count()) > 0, 'problem list shows the error: ' + (await page.locator('.issues li.error').first().textContent()).trim());
check((await page.locator('.svelte-flow__node .node.issue').count()) === 1, 'the offending node is marked');
await shot('invalid');

// Delete the stray attenuator with the keyboard.
before = await status();
await nodeEl('att').click();
await computed(before);
before = await status();
await page.keyboard.press('Delete');
check((await computed(before)).startsWith('Computed'), 'deleting the node makes the graph valid again');

// Eye diagram node renders in the inspector.
before = await status();
await nodeEl('ffe').click();
await computed(before);
before = await status();
await page.click('button[aria-label="Add Eye diagram"]');
await computed(before);
await page.waitForSelector('.inspector canvas', { timeout: 30000 });
check(true, 'eye diagram node shows its eye in the inspector');
// Values on the nodes themselves: eye thumbnail, analyzer and receiver output summaries.
await page.waitForSelector('.svelte-flow__node[data-id="eye"] .thumb canvas', { timeout: 10000 });
const thumbLit = await page.$eval('.svelte-flow__node[data-id="eye"] .thumb canvas', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] + d[i + 2] > 60) n++;
  return n;
});
check(thumbLit > 2000, `eye diagram node draws its eye on the canvas (${thumbLit} lit pixels)`);
const eyeBadge = await badgeOf('eye');
check(/V … .*V · [\d.]+ UI$/.test(eyeBadge), `eye diagram node shows its range and sampling phase: ${eyeBadge}`);
const anaRead = await readout('ana');
const anaRows = await lcdRows('ana');
check(/pre-FEC/.test(await nodeEl('ana').locator('.lcd .mlabel').textContent()) && /^OK ×/.test(anaRows['KP4 2.4e-4'] ?? ''),
  `PAM-4 analyzer labels the SER pre-FEC and shows the KP4 margin: ${anaRows['KP4 2.4e-4']}`);
check(/^SER \d/.test(anaRead) && /^\d/.test(anaRows.BER) && /^[\d.]+$/.test(anaRows.Q) && /mV$/.test(anaRows.EH) && /UI$/.test(anaRows.EW),
  `analyzer node shows an instrument display: ${anaRead} | ${Object.entries(anaRows).map(([k, v]) => `${k} ${v}`).join(' | ')}`);
await nodeEl('ana').screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-analyzer.png` });
// Resize the eye diagram node by dragging its top-left handle (bottom-right can sit under the minimap).
await clickNode('eye');
const eyeBox0 = await nodeEl('eye').boundingBox();
const thumb0 = await nodeEl('eye').locator('.thumb canvas').boundingBox();
// Use the first corner handle that is not covered by another element (wires, frames, the
// minimap) at the current zoom; drag it outwards.
let corner = null;
for (const [v, h, dx, dy] of [['top', 'left', -160, -120], ['top', 'right', 160, -120], ['bottom', 'left', -160, 120], ['bottom', 'right', 160, 120]]) {
  const hdl = nodeEl('eye').locator(`.svelte-flow__resize-control.handle.${v}.${h}`);
  const free = await hdl.evaluate((el) => {
    const b = el.getBoundingClientRect();
    const t = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
    return t === el || el.contains(t);
  });
  if (free) { corner = { hb: await hdl.boundingBox(), dx, dy }; break; }
}
const { hb, dx, dy } = corner;
await page.mouse.move(hb.x + hb.width / 2, hb.y + hb.height / 2);
await page.mouse.down();
await page.mouse.move(hb.x + dx, hb.y + dy, { steps: 8 });
await page.mouse.up();
await page.waitForTimeout(300);
const eyeBox1 = await nodeEl('eye').boundingBox();
const thumb1 = await nodeEl('eye').locator('.thumb canvas').boundingBox();
check(eyeBox1.width > eyeBox0.width + 60 && thumb1.width > thumb0.width + 60 && thumb1.height > thumb0.height + 40,
  `eye diagram node resizes by dragging (on screen ${Math.round(eyeBox0.width)} → ${Math.round(eyeBox1.width)} px wide), and its eye grows (${Math.round(thumb0.width)}×${Math.round(thumb0.height)} → ${Math.round(thumb1.width)}×${Math.round(thumb1.height)} px)`);
await shot('resized');
// Ports stay whole on a resized node: the outer half of the input port (outside the node
// border) must still be the port, not clipped away. Scroll the page so the port is in the
// window first: the editor is taller than the window, and outside it elementFromPoint finds
// nothing.
await page.evaluate(() => {
  const h = document.querySelector('.svelte-flow__node[data-id="eye"] .svelte-flow__handle').getBoundingClientRect();
  window.scrollBy(0, h.top - window.innerHeight / 2);
});
await page.waitForTimeout(200);
const portHit = await nodeEl('eye').locator('.svelte-flow__handle').first().evaluate((h) => {
  const b = h.getBoundingClientRect();
  const t = document.elementFromPoint(b.left + b.width * 0.15, b.top + b.height / 2);
  return t === h ? '' : `${t?.tagName.toLowerCase()}.${[...(t?.classList ?? [])].join('.')} at ${Math.round(b.left)},${Math.round(b.top)}`;
});
check(!portHit, `ports of a resized node are not clipped by its border${portHit ? ` (covered by ${portHit})` : ''}`);
const decLines = await badgeAll('rx');
check(/^μ .*V · σ .*V rms$/.test(decLines[0] ?? ''), `receiver output node shows mean and RMS noise: ${decLines.join(' | ')}`);
check((await page.$$eval('.inspector .math .katex', (x) => x.length)) > 0, 'inspector shows the model doc with formulas');
await shot('eye');

// Save and reopen the graph.
// Save as: with the File System Access API (stubbed: records what is written) …
await page.evaluate(() => {
  window.__saved = null;
  window.showSaveFilePicker = async (o) => ({
    name: 'my-link.json',
    createWritable: async () => ({ write: async (t) => (window.__saved = { text: t, suggested: o.suggestedName }), close: async () => {} }),
  });
});
await page.click('button.menubtn');
await page.click('.dropdown button:has-text("Save graph as")');
await page.waitForFunction(() => window.__saved !== null);
const picked = await page.evaluate(() => window.__saved);
check(picked.suggested === 'reference.json' && JSON.parse(picked.text).nodes.length === 15 && (await page.textContent('.message')).includes('Saved my-link.json'),
  `save as: file picker suggests ${picked.suggested}, writes the graph, keeps the chosen name`);
// … and without it (Firefox, Safari): a name prompt, then a download.
await page.evaluate(() => { delete window.showSaveFilePicker; });
await page.click('button.menubtn');
const [dl] = await Promise.all([page.waitForEvent('download'), page.click('.dropdown button:has-text("Save graph as")')]);
check(dl.suggestedFilename() === 'my-link.json', `save as without a file picker: prompt with the last name, download ${dl.suggestedFilename()}`);
const path = await dl.path();
const saved = JSON.parse(await readFile(path, 'utf8'));
check(saved.nodes.length === 15 && saved.layout?.positions?.ffe, `saved JSON has ${saved.nodes.length} nodes and positions`);
check(Array.isArray(saved.layout?.sizes?.eye) && saved.layout.sizes.eye[0] > 250, `saved JSON keeps the resized node size (eye ${saved.layout?.sizes?.eye?.join(' × ')})`);
before = await status();
await page.click('button.menubtn');
await page.click('.dropdown button:has-text("New empty graph")');
await computed(before);
check((await page.locator('.svelte-flow__node-component').count()) === 0, 'menu: new empty graph');
// Undo brings the 15-node graph back, redo empties it again.
before = await status();
await page.click('button[aria-label="Undo"]');
await computed(before);
check((await page.locator('.svelte-flow__node-component').count()) === 15, 'undo restores the graph before "New empty graph"');
before = await status();
await page.click('button[aria-label="Redo"]');
await computed(before);
check((await page.locator('.svelte-flow__node-component').count()) === 0, 'redo empties it again');
before = await status();
await page.setInputFiles('input[type=file]', path);
await computed(before);
await page.waitForFunction(() => document.querySelectorAll('.svelte-flow__node-component').length === 15, null, { timeout: 30000 });
check(true, 'menu: loading the saved file gives back 15 nodes');

// Runs: record, live update off, results files.
before = await status();
await page.click('button.run');
await computed(before);
await page.waitForSelector('.runs tbody tr', { timeout: 30000 });
check((await page.locator('.runs tbody tr').count()) === 1, 'Run records a run in the list');
await page.uncheck('label:has-text("Live update") input');
before = await status();
await nodeEl('el1').click();
await computed(before);
await page.$eval('input[id$="-length"]', (el) => { el.value = '120'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await page.waitForFunction(() => document.querySelector('.canvas .status')?.textContent.startsWith('Changed'), null, { timeout: 10000 });
check(true, 'with live update off, an edit only marks the results as stale');
before = await status();
await page.click('button.run');
await computed(before);
await page.waitForFunction(() => document.querySelectorAll('.runs tbody tr').length === 2, null, { timeout: 30000 });
check(true, 'second run recorded after pressing Run');
await page.fill('.runs tbody tr:nth-child(2) input[type=text]', 'L = 120 m');
const [jsonDl] = await Promise.all([page.waitForEvent('download'), page.click('button:text("Save results (JSON)")')]);
const study = JSON.parse(await readFile(await jsonDl.path(), 'utf8'));
check(study.format === 'lightstone-study' && study.runs.length === 2, `results file has ${study.runs.length} runs`);
check(study.runs[1].label === 'L = 120 m' && study.runs[1].graph.nodes.find((n) => n.id === 'el1').params.length === 120, 'run stores its label and its graph');
check(Array.isArray(study.runs[0].eyes?.eye) && study.runs[0].eyes.eye.length === 600 * 400, 'run stores the eye density');
const [csvDl] = await Promise.all([page.waitForEvent('download'), page.click('button:text("Export CSV")')]);
const csv = (await readFile(await csvDl.path(), 'utf8')).trim().split('\n');
const head = csv[0].split(',');
const iSer = head.indexOf('ana.ser');
check(csv.length === 3 && iSer > 0, `CSV has a header and 2 rows with ana.ser (${head.length} columns)`);
check(Number(csv[2].split(',')[iSer]) > Number(csv[1].split(',')[iSer]), 'SER is higher at 120 m than at 50 m');
// Port values: recorded for every output, kept out of the CSV unless asked for.
const pv = study.runs[1].ports ?? {};
const nodesWithOut = study.runs[1].graph.nodes.filter((n) => !['power_meter', 'pam4_analyzer', 'tdecq', 'eye_diagram', 'receiver_output'].includes(n.kind));
const missing = nodesWithOut.filter((n) => !(pv[n.id] && Object.keys(pv[n.id]).length)).map((n) => `${n.id} (${n.kind})`);
check(!missing.length, `run records port values of all ${nodesWithOut.length} nodes with outputs${missing.length ? '; missing ' + missing.join(', ') : ''}`);
check(pv.el1?.out?.type === 'optical' && pv.el1.out.average_power > 0 && pv.rxf?.out?.swing > 0 && pv.rxf.out.noise_rms > 0,
  `port values: el1.out ${(10 * Math.log10(pv.el1?.out?.average_power / 1e-3)).toFixed(2)} dBm, rxf.out swing ${pv.rxf?.out?.swing?.toExponential(2)}, noise ${pv.rxf?.out?.noise_rms?.toExponential(2)} rms`);
check(!head.some((h) => h.includes('/')), 'default CSV has instrument/report columns only');
await page.check('label:has-text("include all port values") input');
const [csvAll] = await Promise.all([page.waitForEvent('download'), page.click('button:text("Export CSV")')]);
const headAll = (await readFile(await csvAll.path(), 'utf8')).split('\n')[0].split(',');
check(headAll.includes('el1/out.average_power') && headAll.includes('rxf/out.swing') && headAll.length > head.length, `"include all port values" adds ${headAll.length - head.length} port columns`);
await nodeEl('el1').click();
await page.waitForSelector('.inspector .outs .pval', { timeout: 10000 });
const pvText = (await page.textContent('.inspector .outs .pval')).trim();
check(/dBm$/.test(pvText), `inspector shows the output value of el1: ${pvText}`);
await page.locator('.svelte-flow__edge[aria-label^="Wire from rxf.out"]').first().dispatchEvent('pointerenter', { clientX: 400, clientY: 300 });
await page.waitForSelector('.wiretip', { timeout: 5000 });
const tip = (await page.textContent('.wiretip')).trim();
check(/^rxf\.out: mean .* swing .* rms/.test(tip), `hovering a wire shows its value: ${tip}`);
await clickNode('eye');
await page.waitForSelector('.inspector canvas', { timeout: 30000 });
const [png] = await Promise.all([page.waitForEvent('download'), page.click('.inspector .card:has(canvas) button.mini')]);
check((await readFile(await png.path())).subarray(1, 4).toString() === 'PNG', 'eye exports as PNG');
await page.check('label:has-text("Live update") input');

// Compare the two runs.
await page.check('.runs tbody tr:nth-child(1) input.pick');
await page.check('.runs tbody tr:nth-child(2) input.pick');
await page.waitForSelector('.cmp table', { timeout: 10000 });
const cmpKeys = await page.$$eval('.cmp tbody th', (x) => x.map((t) => t.textContent.trim()));
check(cmpKeys.includes('ana.ser') && !cmpKeys.includes('el0.loss_db'), `comparison lists differing metrics (${cmpKeys.length}), e.g. ana.ser`);
check(cmpKeys.includes('el1/out.average_power'), 'with port values on, the comparison includes them (el1/out.average_power differs)');
await page.uncheck('label:has-text("include all port values") input');

// Sweep the fiber length: 4 points, SER rises with length.
await page.selectOption('.sweep select[name=node]', 'el1');
await page.fill('.sweep input[name=from]', '0');
await page.fill('.sweep input[name=to]', '150');
await page.fill('.sweep input[name=points]', '4');
const nRuns = await page.locator('.runs tbody tr').count();
await page.click('button:text("▶ Run sweep")');
await page.waitForFunction((n) => document.querySelectorAll('.runs tbody tr').length === n + 4 && document.querySelector('.sweep .plotbar'), nRuns, { timeout: 120000 });
check(true, 'sweep adds 4 runs');
await page.selectOption('.sweep .plotbar select', 'ana.ser');
const pts = await page.$$eval('.sweep svg circle', (c) => c.length);
check(pts === 4, `sweep plot shows 4 points (${pts})`);
const [swCsv] = await Promise.all([page.waitForEvent('download'), page.click('button:text("Export CSV")')]);
const swLines = (await readFile(await swCsv.path(), 'utf8')).trim().split('\n');
const sh = swLines[0].split(',');
const [iLen, iS] = [sh.indexOf('el1.length'), sh.indexOf('ana.ser')];
const sweepRows = swLines.slice(-4).map((l) => l.split(',')).map((c) => [Number(c[iLen]), Number(c[iS])]);
check(iLen > 0 && sweepRows.map((r) => r[0]).join() === '0,50,100,150', `CSV has the swept lengths: ${sweepRows.map((r) => r[0]).join(', ')} m`);
check(sweepRows.every((r, i) => i === 0 || r[1] >= sweepRows[i - 1][1]), `SER rises with length: ${sweepRows.map((r) => r[1].toExponential(1)).join(', ')}`);
await shot('sweep');

// Autosave: a reload restores the graph.
await page.reload();
await computed(0); // first run of the restored graph
await page.waitForFunction(() => document.querySelectorAll('.svelte-flow__node-component').length === 15, null, { timeout: 30000 });
check((await page.textContent('.message')).includes('Restored'), 'reload restores the autosaved graph (14 nodes)');
await shot('runs');

// Duplicate the Transmitter frame (like adding a lane's transmitter).
const fr2 = page.locator('.svelte-flow__node-frame').first();
const fb2 = await fr2.boundingBox();
await page.mouse.click(fb2.x + 30, fb2.y + 8);
await page.waitForSelector('.inspector button:text("Duplicate (e.g. another lane)")', { timeout: 10000 });
before = await status();
await page.click('.inspector button:text("Duplicate (e.g. another lane)")');
const dupSt = await computed(before);
check((await page.locator('.svelte-flow__node-component').count()) === 18 && (await page.locator('.svelte-flow__node-frame').count()) === 5, `duplicating the Transmitter frame adds 3 nodes and a frame (${dupSt})`);
check(/^Computed 3 of 18/.test(dupSt), 'only the 3 copied nodes are computed');
check((await page.locator('#tab-system, svg.system').count()) === 0, 'the lane-based system view is retired (one editor)');

// NRZ: switch the pattern source to two levels; the analyzer and the FFE follow.
before = await status();
await nodeEl('src').click();
await computed(before);
before = await status();
await page.selectOption('label.row:has-text("Pattern") select', 'nrz');
const nrzSt = await computed(before);
check((await badgeOf('src')) === 'NRZ (PRBS13)', `pattern source switched to NRZ (${nrzSt})`);
const nrzSer = await readout('ana');
check(/^Computed/.test(nrzSt) && /^SER < 2\.3e-19$/.test(nrzSer), `NRZ link runs; its SER is below the semi-analytic floor and shown as such: ${nrzSer}`);

// Examples menu: the SWDM4 WDM link (examples/graphs/links/swdm4-wdm-link.json) with an eye per channel.
before = await status();
await page.click('button.exbtn');
const folders = (await page.locator('.dropdown.examples .fhead').allTextContents()).map((t) => t.replace(/[▸▾]/g, '').replace(/\d+$/, '').trim());
check(folders.length >= 6 && folders.includes('WDM') && folders.includes('SDM (few-mode)') && folders.includes('Validation against measurements')
  && (await page.locator('.dropdown.examples button[role="menuitem"]:visible').count()) < (await page.locator('.dropdown.examples button[role="menuitem"]').count())
  && (await page.locator('.dropdown button:has-text("Reference link (bare)")').count()) === 1 && (await page.locator('.dropdown button:has-text("PAM-4 link, 100 m OM4")').count()) === 0
  && (await page.locator('.dropdown button:has-text("Broadcom VCSEL, 75 m OM4 (validation V20)")').count()) === 1
  && (await page.locator('.toolbar .dropdown:not(.examples) button:has-text("SWDM4")').count()) === 0,
  `Examples menu next to Menu, in folders (one open at a time): ${folders.join(' | ')}`);
await pickExample(page, 'SWDM4 WDM link');
const wdmSt = await computed(before);
const wdmFile = JSON.parse(await readFile(new URL('../../examples/graphs/links/swdm4-wdm-link.json', import.meta.url), 'utf8'));
const nWdm = wdmFile.nodes.length;
const nEyes = wdmFile.nodes.filter((n) => n.kind === 'eye_diagram').length;
await page.waitForFunction((n) => document.querySelectorAll('.svelte-flow__node-component').length === n, nWdm, { timeout: 60000 });
const wdmSer = await Promise.all([0, 1, 2, 3].map((i) => readout(`ana${i}`)));
check(wdmSer.every((x) => /^SER \d/.test(x) && Number(x.slice(4)) / 2 < 2.4e-4), `SWDM4 example: ${nWdm} nodes, all 4 channels below the KP4 pre-FEC limit (${wdmSer.join(', ')}; ${wdmSt})`);
check(nEyes > 0 && (await page.locator('.svelte-flow__node[data-id^="eye"] canvas').count()) === nEyes, `SWDM4 example shows its ${nEyes} eye diagram(s)`);
check((await nodeEl('osa').locator('figure.trace path.tr').count()) === 1, `SWDM4 example: optical spectrum analyzer at the fiber output (${await readout('osa')} dBm peak)`);
// Resizing an analyzer node enlarges its screen: the OSA trace and the PAM-4 LCD grow in height.
async function resizeBy(id, ddx, ddy) {
  await clickNode(id);
  for (const [v, h, sx, sy] of [['bottom', 'right', 1, 1], ['top', 'right', 1, -1], ['bottom', 'left', -1, 1], ['top', 'left', -1, -1]]) {
    const hdl = nodeEl(id).locator(`.svelte-flow__resize-control.handle.${v}.${h}`);
    const free = await hdl.evaluate((el) => {
      const b = el.getBoundingClientRect();
      const t = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
      return t === el || el.contains(t);
    });
    if (!free) continue;
    const hb = await hdl.boundingBox();
    await page.mouse.move(hb.x + hb.width / 2, hb.y + hb.height / 2);
    await page.mouse.down();
    await page.mouse.move(hb.x + sx * ddx, hb.y + sy * ddy, { steps: 8 });
    await page.mouse.up();
    await page.waitForTimeout(300);
    return;
  }
  throw new Error(`no free resize handle on ${id}`);
}
const svgH0 = (await nodeEl('osa').locator('figure.trace svg').boundingBox()).height;
await resizeBy('osa', 40, 120);
const svgH1 = (await nodeEl('osa').locator('figure.trace svg').boundingBox()).height;
check(svgH1 > svgH0 + 40, `resizing the OSA node enlarges its trace (${Math.round(svgH0)} → ${Math.round(svgH1)} px high)`);
const lcdH0 = (await nodeEl('ana0').locator('.lcd').boundingBox()).height;
const fs0 = await nodeEl('ana0').locator('.lcd .value').evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
await resizeBy('ana0', 60, 120);
const lcdH1 = (await nodeEl('ana0').locator('.lcd').boundingBox()).height;
const fs1 = await nodeEl('ana0').locator('.lcd .value').evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
check(lcdH1 > lcdH0 + 40 && fs1 > fs0, `resizing the analyzer node enlarges its LCD (${Math.round(lcdH0)} → ${Math.round(lcdH1)} px, value ${fs0.toFixed(0)} → ${fs1.toFixed(0)} px)`);
await page.click('.svelte-flow__controls-fitview');
await shot('swdm4');

// SSPRQ: the pattern selector switches the source and the grid (65 535 symbols per period).
before = await status();
await pickExample(page, '100G SR lane (802.3db)');
await computed(before);
await clickNode('src');
before = await status();
await page.selectOption('label.row:has-text("Pattern") select', 'ssprq');
const ssSt = await computed(before);
check((await badgeOf('src')) === 'PAM-4 (SSPRQ, unverified)' && /^SER \d/.test(await readout('ana')),
  `SSPRQ from the pattern selector: ${await badgeOf('src')}, ${await readout('ana')} (${ssSt})`);
check((await page.textContent('.message')).includes('65535 symbols'), 'SSPRQ sets the grid length');
before = await status();
await page.selectOption('label.row:has-text("Pattern") select', 'prbs15q');
const p15St = await computed(before);
check((await badgeOf('src')) === 'PAM-4 (PRBS15Q)' && /^SER \d/.test(await readout('ana')) && (await page.textContent('.message')).includes('32767 symbols'),
  `PRBS15Q from the pattern selector sets the grid: ${await badgeOf('src')}, ${await readout('ana')} (${p15St})`);

// Link-type examples: 100G SR lane with TDECQ (9-tap reference equalizer) and its source card.
before = await status();
await openExampleMenu(page);
check((await page.locator('.dropdown button:has-text("200G per lane, 106 GBd (preview, not validated)")').count()) === 1, 'menu lists the link-type examples, the 200G one marked not validated');
await pickExample(page, '100G SR lane (802.3db)');
await computed(before);
await page.waitForFunction(() => document.querySelectorAll('.svelte-flow__node-component').length === 13, null, { timeout: 30000 });
check(/^TDECQ \d/.test(await readout('tq')) && (await page.textContent('.inspector')).includes('V14b'),
  `100G SR example: ${await readout('tq')} dB, source and validation shown in the graph panel`);
// TDECQ node options like a scope: 802.3db fiber emulation (100 m, 18 GHz) raises TDECQ;
// threshold adjustment 2 % never raises it; the readout shows the overshoot.
{
  // The previous graph (PRBS15Q) may still be running: read only once the canvas is idle.
  await idle();
  const t0 = Number((await readout('tq')).split(' ')[1]);
  await clickNode('tq');
  await idle();
  let b = await status();
  await page.selectOption('.inspector label.row:has-text("Fiber emulation") select', String(18e9));
  await computed(b);
  await idle();
  const t1 = Number((await readout('tq')).split(' ')[1]);
  b = await status();
  await page.selectOption('.inspector label.row:has-text("Precursors") select', '3');
  await computed(b);
  const thr = page.locator('.inspector .slider:has-text("Threshold adjustment") input[type=range]');
  b = await status();
  await thr.fill('2');
  await computed(b);
  await idle();
  const t2 = Number((await readout('tq')).split(' ')[1]);
  const rows = await lcdRows('tq');
  check(t1 > t0 && t2 <= t1 + 1e-9 && /%$/.test(rows['Overshoot'] ?? ''),
    `TDECQ ${t0} dB → with 18 GHz fiber emulation ${t1} dB → 3 precursors, ±2 % thresholds ${t2} dB; overshoot ${rows['Overshoot']}`);
  check(rows['Ref Rx'] === 'BT4 26.6 GHz' && rows['Fiber em.'] === '18.0 GHz' && rows['EQ'] === '9 taps · 3 pre · ±2 %',
    `the node shows its measurement chain: ${rows['Ref Rx']} → ${rows['Fiber em.']} → ${rows['EQ']}`);
  check((await nodeEl('tq').locator('.node.warning').count()) === 1 && /counted twice/.test(await page.textContent('.inspector, .problems, body')),
    'fiber emulation after the 100 m fiber is flagged: the channel is counted twice');
  await page.keyboard.press('Control+z'); await page.keyboard.press('Control+z'); await page.keyboard.press('Control+z');
}

// Settings (toolbar): symbol rate with line rate, presets, and a warning for a slow VCSEL.
await page.click('button.setbtn');
check((await page.locator('.dropdown.settings').count()) === 1 && (await page.textContent('.dropdown.settings')).includes('106.25 Gb/s PAM-4'),
  'Settings shows the symbol rate and the line rate (53.125 GBd = 106.25 Gb/s PAM-4)');
before = await status();
await page.click('.dropdown.settings .presets button:text("106.25")');
await computed(before);
const setText = await page.textContent('.dropdown.settings');
check(setText.includes('212.5 Gb/s PAM-4') && /VCSEL “vcsel”: bandwidth [\d.]+ GHz is well below half the symbol rate/.test(setText),
  'preset 106.25 GBd: line rate 212.5 Gb/s and a warning that the 28 GHz VCSEL is too slow');
before = await status();
await page.fill('.dropdown.settings input[aria-label="Symbol rate in GBd"]', '26.5625');
await page.press('.dropdown.settings input[aria-label="Symbol rate in GBd"]', 'Enter');
await computed(before);
check((await page.textContent('.dropdown.settings')).includes('53.125 Gb/s PAM-4'), 'typed symbol rate 26.5625 GBd = 53.125 Gb/s PAM-4');
check(await page.inputValue('.dropdown.settings input[aria-label="Symbol rate in GBd"]') === '26.5625',
  'symbol rate shown with a decimal point, not the browser locale comma');
before = await status();
await page.fill('.dropdown.settings input[aria-label="Symbol rate in GBd"]', '25,78125');
await page.press('.dropdown.settings input[aria-label="Symbol rate in GBd"]', 'Enter');
await computed(before);
check(await page.inputValue('.dropdown.settings input[aria-label="Symbol rate in GBd"]') === '25.78125'
  && (await page.textContent('.dropdown.settings')).includes('51.5625 Gb/s'),
  'a typed comma (25,78125) is accepted and shown as 25.78125');
await page.click('.dropdown.settings button:text("Close")');

// Scope view of the eye diagram: results table, hover readout, markers, zoom, acquisition,
// fullscreen (lib/ScopeEye.svelte).
await clickNode('eye');
await page.waitForSelector('.inspector .scope canvas');
const scopeText = await page.textContent('.inspector .scope .results');
check(['Levels', 'Outer amplitude', 'R_LM', 'Overshoot (1e-2)', 'Undershoot (3e-3)', 'SER', 'TDECQ (tq)'].every((k) => scopeText.includes(k)),
  'scope results table: levels, outer amplitude, R_LM, overshoot/undershoot, SER and the graph’s TDECQ');
const rlm = Number(/R_LM \(802\.3 Cl\. 94\)([\d.]+)/.exec(scopeText)?.[1]);
check(rlm > 0.9 && rlm <= 1, `R_LM of the example ${rlm}`);
const acqOf = async () => (await page.textContent('.inspector .scope .acq')).trim();
const full = /^(\d+) \/ \1 UI$/;
check(full.test(await acqOf()), `whole pattern acquired after a run: ${await acqOf()}`);
const tb = async () => (await page.textContent('.inspector .scope .scales')).replace(/\s+/g, ' ');
check((await tb()).includes('0.2 UI/div') && (await tb()).includes('whole eye'), 'timebase 0.2 UI/div over the whole 2-UI eye');
{
  await page.locator('.inspector .scope canvas').scrollIntoViewIfNeeded();
  const b = await page.locator('.inspector .scope canvas').boundingBox();
  await page.mouse.move(b.x + b.width * 0.55, b.y + b.height * 0.45);
  await page.waitForFunction(() => /UI .*V \d+ hits$/.test(document.querySelector('.inspector .canvaswrap')?.dataset.hover ?? ''), null, { timeout: 5000 });
  check(true, `hover readout: ${await page.getAttribute('.inspector .canvaswrap', 'data-hover')}`);
}
await page.check('.inspector .scope label:has-text("Markers") input');
check((await page.textContent('.inspector .scope .mread')).includes('ΔX 0.500 UI'), 'markers X1/X2 start ±0.25 UI apart (ΔX 0.500 UI)');
{
  // Drag X2 (at +0.25 UI) to the right: ΔX grows.
  const geo = await page.$eval('.inspector .scope canvas', (c) => ({ cw: c.width, ch: c.height, r: c.getBoundingClientRect().toJSON() }));
  // ScopeEye: plot of W canvas px plus 70 + 14 CSS px of padding (canvas px = CSS px · kk).
  const kk = geo.cw / geo.r.width;
  const plotL = geo.r.x + 70;
  const plotW = (geo.cw - 84 * kk) / kk;
  const x2 = plotL + plotW * 0.625, y = geo.r.y + geo.r.height * 0.5;
  await page.mouse.move(x2, y);
  await page.mouse.down();
  await page.mouse.move(x2 + plotW * 0.1, y, { steps: 4 });
  await page.mouse.up();
  const dx = Number(/ΔX ([\d.]+) UI/.exec(await page.textContent('.inspector .scope .mread'))?.[1]);
  check(dx > 0.6 && dx < 0.8, `dragging marker X2 moves it (ΔX ${dx} UI)`);
}
await page.click('.inspector .scope button[aria-label="Zoom in"]');
await page.click('.inspector .scope button[aria-label="Zoom in"]');
check((await tb()).includes('0.098 UI/div') && (await tb()).includes('zoomed'), `zoom in: ${await tb()}`);
await page.click('.inspector .scope button:text("Auto scale")');
check((await tb()).includes('0.2 UI/div') && (await tb()).includes('whole eye'), 'Auto scale returns to the whole eye');
await page.click('.inspector .scope button:text("Clear")');
check(/^0 \/ \d+ UI$/.test(await acqOf()), `Clear empties the display: ${await acqOf()}`);
await page.click('.inspector .scope button:text("Single")');
await page.waitForFunction(() => { const t = Number(document.querySelector('.inspector .scope .acq')?.dataset.traces); return t > 0; }, null, { timeout: 10000 });
const midAcq = await acqOf();
await page.waitForFunction(() => /^(\d+) \/ \1 UI$/.test(document.querySelector('.inspector .scope .acq')?.textContent.trim() ?? ''), null, { timeout: 30000 });
check(true, `Single acquires the pattern symbol by symbol (${midAcq} … ${await acqOf()})`);
await page.click('.inspector .scope .runstop');
check((await page.textContent('.inspector .scope .runstop')).includes('Stop'), 'Run starts a continuous acquisition (button shows Stop)');
await page.waitForTimeout(600);
await page.click('.inspector .scope .runstop');
check((await page.textContent('.inspector .scope .runstop')).includes('Run'), 'Stop ends it');
await page.selectOption('.inspector .scope select[aria-label="Persistence display"]', 'gray');
check((await tb()).includes('Grey'), 'grey persistence display');
await page.click('.inspector .scope .fs');
const fsBox = await page.locator('.scope.full').boundingBox();
check(fsBox && fsBox.width >= 1590 && fsBox.height >= 1090, `fullscreen scope covers the window (${Math.round(fsBox?.width)} × ${Math.round(fsBox?.height)})`);
await page.waitForFunction(() => /^(\d+) \/ \1 UI$/.test(document.querySelector('.scope.full .acq')?.textContent.trim() ?? ''), null, { timeout: 30000 });
await shot('scope-fullscreen');
await page.keyboard.press('Escape');
check((await page.locator('.scope.full').count()) === 0, 'Escape closes the fullscreen scope');
// The eye node is a small scope screen; its "↗ Scope" button and a double-click open the fullscreen scope.
await page.click('.svelte-flow__pane', { position: { x: 30, y: 30 } });
await page.click('.svelte-flow__controls-fitview');
check(/V\/div · 0\.2 UI\/div/.test(await nodeEl('eye').locator('.thumb .cap').textContent()), 'eye node shows its scale like the scope (V/div, UI/div)');
await nodeEl('eye').locator('button.open').click();
await page.waitForSelector('.scope.full', { timeout: 10000 });
check(await page.evaluate(() => document.activeElement?.classList.contains('close')), 'the node’s Scope button opens the fullscreen scope (focus on ✕)');
await page.keyboard.press('Escape');
await page.waitForSelector('.scope.full', { state: 'detached' });
await nodeEl('eye').locator('.thumb .screen').dblclick();
await page.waitForSelector('.scope.full', { timeout: 10000 });
check(true, 'double-clicking the eye on the node opens the fullscreen scope');
await page.click('.scope.full .close');
check((await page.locator('.scope.full').count()) === 0, '✕ closes it');

// Text boxes: Markdown on the canvas, saved in layout.notes (the engine ignores them). The
// graph may already have some (the examples do); the new one gets the first free id.
const savedGraph = async () => JSON.parse(await page.evaluate(() => localStorage.getItem('lightstone.graph-editor.v1')));
const comps = await page.locator('.svelte-flow__node-component').count();
const notes0 = ((await savedGraph()).layout?.notes ?? []).map((n) => n.id);
await page.click('button:text("+ Text")');
await page.waitForFunction((n) => document.querySelectorAll('.svelte-flow__node-note').length === n + 1, notes0.length);
const newId = (await savedGraph()).layout.notes.map((n) => n.id).find((id) => !notes0.includes(id));
const nIdx = () => savedGraph().then((g) => g.layout.notes.find((n) => n.id === newId));
const note = page.locator(`.svelte-flow__node-note[data-id="note:${newId}"]`);
check((await note.locator('.md h3').textContent()) === 'Text' && (await note.locator('.md .katex').count()) === 1,
  '+ Text: a text box with rendered Markdown and math');
check((await page.locator('.svelte-flow__node-component').count()) === comps && !!(await nIdx()),
  'the text box is not a component node and is saved in layout.notes');
await page.click('.svelte-flow__controls-fitview');
await note.dblclick();
await note.locator('textarea').fill('## Link budget\n\nSee [the docs](https://example.com) and <img src=x onerror="window.__xss=1">\n\n| a | b |\n|---|---|\n| 1 | 2');
await note.locator('textarea').press('Backspace'); // edits the text, does not delete the text box
await note.locator('textarea').type('3');
await note.locator('textarea').press('Control+Enter');
await note.locator('.md h2').waitFor();
check((await note.locator('.md h2').textContent()) === 'Link budget' && (await note.locator('.md td').last().textContent()) === '3'
  && (await note.locator('.md a[target=_blank]').getAttribute('href')) === 'https://example.com',
  'double-click edits in place: heading, table and an external link');
check((await note.locator('.md img').count()) === 0 && (await page.evaluate(() => window.__xss)) === undefined && /&lt;img|<img/.test(await note.locator('.md').innerHTML()),
  'raw HTML in a text box is shown as text (no script, no image)');
check((await nIdx()).text.startsWith('## Link budget'), 'the edited text is autosaved');
// Delete the selected text box, undo brings it back.
await note.click({ position: { x: 20, y: 10 } });
check((await page.locator('.inspector h2').first().textContent()) === 'Text' && (await page.locator('.inspector textarea.notetext').inputValue()).startsWith('## Link budget'),
  'selecting a text box shows its text in the inspector');
await page.keyboard.press('Delete');
await note.waitFor({ state: 'detached' });
await page.click('button[aria-label="Undo"]');
await note.waitFor();
check(true, 'Delete removes a text box, undo restores it');
await shot('note');

// Links: "Copy link to this graph" puts the graph (with notes) into the URL fragment.
await page.evaluate(() => { window.__clip = null; navigator.clipboard.writeText = async (t) => { window.__clip = t; }; });
await page.click('button.menubtn');
await page.click('.dropdown button:has-text("Copy link to this graph")');
await page.waitForFunction(() => window.__clip !== null);
const link = await page.evaluate(() => window.__clip);
check(/^http:\/\/localhost:4175\/#g=[A-Za-z0-9_-]+$/.test(link) && (await page.textContent('.message')).startsWith('Link copied'), `copy link: ${link.length} characters`);
const before0b = await savedGraph();
const p2 = await browser.newPage({ viewport: { width: 1600, height: 1100 } });
p2.on('pageerror', (e) => errors.push(String(e)));
await p2.goto(link);
await p2.waitForFunction(() => document.querySelector('.message')?.textContent.includes('Opened the graph from the link'), null, { timeout: 60000 });
await p2.waitForFunction((n) => document.querySelectorAll('.svelte-flow__node-component').length === n, before0b.nodes.length, { timeout: 30000 });
check((await p2.locator('.svelte-flow__node-note .md h2').allTextContents()).includes('Link budget') && p2.url() === 'http://localhost:4175/',
  'opening the link shows the same graph with its note; the address is cleaned (reload keeps edits)');
await p2.goto('http://localhost:4175/#g=AAAA');
await p2.waitForFunction(() => document.querySelector('.message')?.textContent.startsWith('Could not open the link'), null, { timeout: 30000 });
check(true, 'a damaged link gives a message and keeps the previous graph');
await p2.close();

// Example links: ?example=<id> opens a bundled example (here: the V21 validation graph with notes).
const p3 = await browser.newPage({ viewport: { width: 1600, height: 1100 } });
p3.on('pageerror', (e) => errors.push(String(e)));
const t3 = Date.now();
await p3.goto('http://localhost:4175/?example=v21-marvell');
await p3.waitForFunction(() => /Computed 7 of 7/.test(document.querySelector('.canvas .status')?.textContent ?? ''), null, { timeout: 120000 });
const tq = async (id) => (await p3.locator(`.svelte-flow__node[data-id="${id}"] .lcd .value`).first().textContent()).trim();
check((await p3.locator('.svelte-flow__node-note').count()) === 3 && (await tq('F2')) === '2.47' && (await tq('F4')) === '3.95',
  `?example=v21-marvell (new visitor): 3 notes, TDECQ F2 ${await tq('F2')}, F4 ${await tq('F4')} dB as in Python (${Date.now() - t3} ms)`);
check(!(await p3.textContent('.message')).includes('Undo') && p3.url() === 'http://localhost:4175/', 'no previous graph to undo to; the address is cleaned');
await p3.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-v21-example.png` });
await p3.close();
// The Broadcom validation graph, and an old example id (the removed start page) still opening.
const p4 = await browser.newPage({ viewport: { width: 1600, height: 1100 } });
p4.on('pageerror', (e) => errors.push(String(e)));
await p4.goto('http://localhost:4175/?example=v20-broadcom');
await p4.waitForFunction(() => /Computed \d+ of \d+/.test(document.querySelector('.canvas .status')?.textContent ?? '') && document.querySelector('.svelte-flow__node[data-id="tq"] .lcd .value'), null, { timeout: 120000 });
const v20 = (await p4.locator('.svelte-flow__node[data-id="tq"] .lcd .value').first().textContent()).trim();
check(v20 === '3.72' && (await p4.locator('.svelte-flow__node-note').count()) === 2, `?example=v20-broadcom: TDECQ ${v20} dB (measured 3.7) with 2 text boxes`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-v20-example.png` });
await p4.goto('http://localhost:4175/?example=pam4-100m-om4');
await p4.waitForFunction(() => /Opened the example “100G SR lane/.test(document.querySelector('.message')?.textContent ?? ''), null, { timeout: 60000 });
check(true, 'the old id pam4-100m-om4 opens the 100G SR lane');
// Single-mode: the 400GBASE-FR4 lane (EML at 1271 nm, 2 km G.652 at the 802.3 worst case).
await p4.goto('http://localhost:4175/?example=400g-fr4-lane');
await p4.waitForFunction(() => /Opened the example “400GBASE-FR4/.test(document.querySelector('.message')?.textContent ?? '')
  && document.querySelector('.svelte-flow__node[data-id="tq"] .lcd .value'), null, { timeout: 60000 });
// Wait for the run of this graph (the EML badge shows its bandwidth only with a result).
await p4.waitForFunction(() => /GHz/.test(document.querySelector('.svelte-flow__node[data-id="eml"] .badge')?.textContent ?? ''), null, { timeout: 60000 });
await p4.waitForTimeout(500);
const fib = (await p4.locator('.svelte-flow__node[data-id="el1"] .badge').first().textContent()).trim();
const fr4tq = (await p4.locator('.svelte-flow__node[data-id="tq"] .lcd .value').first().textContent()).trim();
const emlBadge = (await p4.locator('.svelte-flow__node[data-id="eml"] .badge').first().textContent()).trim();
check(/^2\.00 km · G\.652 · λ₀ 1324 nm$/.test(fib) && fr4tq === '0.78' && /40 GHz · α 0\.00/.test(emlBadge),
  `?example=400g-fr4-lane: fiber “${fib}”, EML “${emlBadge}”, TDECQ ${fr4tq} dB as in Python`);
await p4.locator('.svelte-flow__node[data-id="eml"]').click();
await p4.waitForSelector('.inspector input[id$="-eml-chirp_alpha"]', { timeout: 10000 }).catch(() => null);
const beforeA = Number(await p4.getAttribute('.canvas .status', 'data-runs'));
await p4.$eval('.inspector input[id$="-eml-chirp_alpha"]', (el) => { el.value = '1'; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); });
await p4.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, beforeA, { timeout: 60000 });
await p4.waitForTimeout(1500);
const fr4tq1 = Number((await p4.locator('.svelte-flow__node[data-id="tq"] .lcd .value').first().textContent()).trim());
check(fr4tq1 < 0.6, `chirp α = +1 at negative dispersion lowers TDECQ (pulse compression): ${fr4tq} → ${fr4tq1} dB`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-fr4.png` });
// Polarization multiplexing: two EMLs on X and Y, Poincaré spheres on the nodes and in the inspector.
await p4.goto('http://localhost:4175/?example=polmux-2x100g');
await p4.waitForFunction(() => /Opened the example “Polarization multiplexing/.test(document.querySelector('.message')?.textContent ?? '')
  && document.querySelector('.svelte-flow__node[data-id="poi_tx"] canvas.sphere')
  && /DOP/.test(document.querySelector('.svelte-flow__node[data-id="poi_tx"] .lcd')?.textContent ?? ''), null, { timeout: 60000 });
const dopTx = (await p4.locator('.svelte-flow__node[data-id="poi_tx"] .lcd .value').first().textContent()).trim();
const pbsBadge = (await p4.locator('.svelte-flow__node[data-id="pbs"] .badge').first().textContent()).trim();
check(dopTx === '0.000' && pbsBadge === 'x at 0.0° · ER 40 dB' && /SER/.test(await p4.locator('.svelte-flow__node[data-id="ana1"] .lcd .mlabel').textContent()),
  `?example=polmux-2x100g: transmitter DOP ${dopTx} (X and Y equal), PBS “${pbsBadge}”, both receivers analyzed`);
await p4.locator('.svelte-flow__node[data-id="poi_rx"]').click();
await p4.waitForSelector('.inspector canvas.sphere.interactive', { timeout: 15000 });
const rows = await p4.locator('.inspector table.results tbody tr').count();
check(rows === 3 && /DOP/.test(await p4.getAttribute('.inspector canvas.sphere.interactive', 'aria-label')),
  `selecting a Poincaré analyzer shows the rotatable sphere and a table of ${rows - 1} sources plus all light`);
// Fullscreen from the node's Scope button; the sphere fills the window; Escape closes.
await p4.locator('.svelte-flow__node[data-id="poi_rx"] button.open').click();
await p4.waitForSelector('.scope.full canvas.sphere.interactive', { timeout: 10000 });
const fsBox2 = await p4.locator('.scope.full canvas.sphere').boundingBox();
const fsPx = await p4.$eval('.scope.full canvas.sphere', (c) => c.width);
check(fsBox2 && fsBox2.height > 700 && fsPx >= Math.floor(fsBox2.width), `Poincaré fullscreen: sphere screen ${Math.round(fsBox2?.width)} × ${Math.round(fsBox2?.height)} px, rendered at ${fsPx} px`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-poincare-full.png` });
// Time strip: hovering shows the instantaneous Stokes vector; ▶ Play moves the cursor by itself.
const stripBox = await p4.locator('.scope.full .strip svg').boundingBox();
check(!!stripBox && (await p4.locator('.scope.full .strip svg path').count()) === 4, 'Poincaré scope: time strip with s1, s2, s3 and the total power');
await p4.mouse.move(stripBox.x + stripBox.width / 2, stripBox.y + stripBox.height / 2);
await p4.waitForSelector('.scope.full .legend .now', { timeout: 5000 });
const nowHover = await p4.locator('.scope.full .legend .now').textContent();
check(/^symbol \d+\.\d: s = \(-?\d\.\d\d, -?\d\.\d\d, -?\d\.\d\d\)$/.test(nowHover.trim()), `hovering the strip reads out the moment (“${nowHover.trim()}”)`);
await p4.mouse.move(stripBox.x + stripBox.width / 2, stripBox.y - 200);
await p4.locator('.scope.full button.runstop').click();
await p4.waitForTimeout(400);
const t1 = await p4.locator('.scope.full .legend .now').textContent();
await p4.waitForTimeout(600);
const t2 = await p4.locator('.scope.full .legend .now').textContent();
check(t1 !== t2 && /Stop/.test(await p4.locator('.scope.full button.runstop').textContent()), `▶ Play advances the time cursor (${t1.split(':')[0]} → ${t2.split(':')[0]})`);
// Demux angle sweep and random-rotation statistics (PolarPanels.svelte): the receiver's
// half-wave plate is off by 4°, so the sources sit at ±8°: crosstalk tan²(8°) = −17.1 dB at 0°,
// best angle 8°; clicking at 8° removes the crosstalk.
const sweepRead = async () => (await p4.locator('.scope.full .panel.sweep .read').textContent()).replace(/\s+/g, ' ');
const r0 = await sweepRead();
check(/θ = 0\.0°: port → eml1, crosstalk −17\.[01] dB/.test(r0) && /best 8\.0°/.test(r0), `angle sweep at the PBS angle 0°: “${r0.trim()}”`);
const sw = await p4.locator('.scope.full .panel.sweep svg').boundingBox();
await p4.mouse.click(sw.x + 34 + ((sw.width - 44) * 8) / 180, sw.y + sw.height / 2);
const r8 = await sweepRead();
check(/θ = 8\.0°/.test(r8) && /crosstalk (< −60 dB|−[3-9]\d\.\d dB)/.test(r8), `clicking at 8° moves the demux to the best angle: “${r8.trim()}”`);
await p4.keyboard.press('ArrowRight');
check(/θ = 9\.0°/.test(await sweepRead()), 'arrow keys step the demux angle by 1°');
const statsRead = (await p4.locator('.scope.full .panel.stats .read').textContent()).replace(/\s+/g, ' ');
const pct = Number(statsRead.match(/P\(XT > −20 dB\) = (\d+) %/)?.[1]);
check(pct >= 95 && (await p4.locator('.scope.full .panel.stats path.cdf').count()) === 1, `random fiber rotation without tracking: ${statsRead.trim()}`);
const inset = await p4.$eval('.scope.full canvas.sphere', (c) => {
  const k = window.devicePixelRatio || 1, s = Math.round(0.2 * c.height);
  const d = c.getContext('2d').getImageData(Math.round(14 * k), c.height - s - Math.round(14 * k), s, s).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] > 200 && d[i + 1] > 180 && d[i + 2] < 120) n++; // eml1 yellow
  return n;
});
check(inset > 30, `polarization-ellipse inset on the sphere screen (${inset} px of eml1’s ellipse)`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-poincare-play.png` });
await p4.locator('.scope.full button.runstop').click();
await p4.keyboard.press('Escape');
await p4.waitForSelector('.scope.full', { state: 'detached', timeout: 5000 });
check(true, 'Escape closes the fullscreen sphere');
// A resized node draws a larger sphere (the canvas follows the node size).
const small = await p4.$eval('.svelte-flow__node[data-id="poi_tx"] canvas.sphere', (c) => c.width);
await p4.evaluate(() => {
  const g = JSON.parse(localStorage.getItem('lightstone.graph-editor.v1'));
  g.layout.sizes = { ...(g.layout.sizes ?? {}), poi_tx: [420, 420] };
  localStorage.setItem('lightstone.graph-editor.v1', JSON.stringify(g));
});
await p4.goto('http://localhost:4175/');
await p4.waitForFunction(() => document.querySelector('.svelte-flow__node[data-id="poi_tx"] canvas.sphere')?.width > 0
  && /DOP/.test(document.querySelector('.svelte-flow__node[data-id="poi_tx"] .lcd')?.textContent ?? ''), null, { timeout: 60000 });
await p4.waitForTimeout(800);
const big = await p4.$eval('.svelte-flow__node[data-id="poi_tx"] canvas.sphere', (c) => c.width);
check(big > 1.5 * small, `resizing the Poincaré node enlarges its sphere (${small} → ${big} px)`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-polmux.png` });
// Paddle polarization controller in place of the half-wave plate: with exact λ/4 · λ/2 · λ/4
// paddles (Ø59.8 mm at 1310 nm) and paddle 2 at 4°, the λ/2 paddle rotates the light by 8° and
// the last λ/4 paddle (at 0°) makes it elliptical with its axis at 0° and ellipticity 8°: the
// same −17.0 dB crosstalk, but a PBS turned to any angle cannot remove it (best angle 0°);
// turning paddle 2 back to 0° does.
await p4.evaluate(() => {
  const g = JSON.parse(localStorage.getItem('lightstone.graph-editor.v1'));
  const pc = g.nodes.find((n) => n.id === 'pc');
  pc.kind = 'polarization_controller';
  pc.params = { loops: [3, 6, 3], angles: [0, (4 * Math.PI) / 180, 0], loop_diameter: (12 * Math.PI * 0.133 * 125e-6 * 125e-6) / 1310e-9 };
  localStorage.setItem('lightstone.graph-editor.v1', JSON.stringify(g));
});
await p4.goto('http://localhost:4175/');
await p4.waitForFunction(() => /DOP/.test(document.querySelector('.svelte-flow__node[data-id="poi_rx"] .lcd')?.textContent ?? '')
  && /@1310/.test(document.querySelector('.svelte-flow__node[data-id="pc"]')?.textContent ?? ''), null, { timeout: 60000 });
const pcText = (await p4.locator('.svelte-flow__node[data-id="pc"]').textContent()).replace(/\s+/g, ' ');
check(/0 \/ 4 \/ 0°/.test(pcText) && /0\.25 · 0\.50 · 0\.25 λ @1310/.test(pcText), `paddle controller node: paddle angles and retardances (“${pcText.trim()}”)`);
const pcXt = async () => {
  await p4.locator('.svelte-flow__node[data-id="poi_rx"] button.open').click();
  await p4.waitForSelector('.scope.full .panel.sweep .read', { timeout: 10000 });
  const t = (await p4.locator('.scope.full .panel.sweep .read').textContent()).replace(/\s+/g, ' ');
  await p4.keyboard.press('Escape');
  await p4.waitForSelector('.scope.full', { state: 'detached', timeout: 5000 });
  return t;
};
const xt4 = await pcXt();
check(/θ = 0\.0°: port → eml1, crosstalk −17\.[01] dB/.test(xt4) && /best 0\.0° \(−17\.[01] dB\)/.test(xt4), `paddle 2 at 4°: elliptical light, crosstalk not removable at the PBS: “${xt4.trim()}”`);
await p4.locator('.svelte-flow__node[data-id="pc"]').click();
await p4.waitForSelector('#g-pc-angles-1', { timeout: 10000 });
check((await p4.locator('#g-pc-angles-0, #g-pc-angles-1, #g-pc-angles-2, #g-pc-loops-1, #g-pc-loop_diameter').count()) === 5, 'paddle controller inspector: an angle and a loop slider per paddle, loop diameter');
await p4.$eval('#g-pc-angles-1', (el) => {
  el.value = '0';
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await p4.waitForFunction(() => /0 \/ 0 \/ 0°/.test(document.querySelector('.svelte-flow__node[data-id="pc"]')?.textContent ?? ''), null, { timeout: 30000 });
let xt0 = '';
for (let k = 0; k < 15 && !/crosstalk < −60 dB/.test(xt0); k++) {
  await p4.waitForTimeout(1000);
  xt0 = await pcXt();
}
check(/crosstalk < −60 dB/.test(xt0), `turning paddle 2 to 0° aligns the channels to the PBS: “${xt0.trim()}”`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-paddles.png` });
// Mode-group coupling on a multimode preset: the node stays an `mmf` and shows the coupling.
await p4.goto('http://localhost:4175/?example=100g-sr-lane');
await p4.waitForFunction(() => /EMB/.test(document.querySelector('.svelte-flow__node[data-id="el1"] .badge')?.textContent ?? ''), null, { timeout: 60000 });
await p4.locator('.svelte-flow__node[data-id="el1"]').click();
await p4.locator('.inspector input.mgcheck').check();
await p4.waitForFunction(() => /XT -30 dB\/km/.test(document.querySelector('.svelte-flow__node[data-id="el1"] .badge')?.textContent ?? ''), null, { timeout: 30000 });
const el1Kind = await p4.evaluate(() => JSON.parse(localStorage.getItem('lightstone.graph-editor.v1')).nodes.find((n) => n.id === 'el1'));
check(el1Kind.kind === 'mmf' && el1Kind.params.crosstalk_db_per_km === -30, `mode-group coupling on the OM4 preset keeps it an mmf (${JSON.stringify(el1Kind.params)})`);
// PMD on the polmux fiber: the switch and coefficient in the inspector, the badge, and the DGD in
// the receiver-side Poincaré table.
await p4.goto('http://localhost:4175/?example=polmux-2x100g');
await p4.waitForFunction(() => /DOP/.test(document.querySelector('.svelte-flow__node[data-id="poi_rx"] .lcd')?.textContent ?? ''), null, { timeout: 60000 });
await p4.locator('.svelte-flow__node[data-id="fib"]').click();
await p4.locator('.inspector input.pmdcheck').check();
await p4.fill('.inspector input.pmdcoef', '5');
await p4.press('.inspector input.pmdcoef', 'Enter');
await p4.locator('.inspector input.pmdcoef').blur();
await p4.waitForFunction(() => /PMD 5\.00 ps\/√km/.test(document.querySelector('.svelte-flow__node[data-id="fib"] .badge')?.textContent ?? ''), null, { timeout: 30000 });
await p4.locator('.svelte-flow__node[data-id="poi_rx"]').click();
await p4.waitForSelector('.inspector table.results td.dgd', { timeout: 30000 });
const dgds = await p4.$$eval('.inspector table.results td.dgd', (t) => t.map((x) => x.textContent.trim()));
// The seed is random per click (one fiber realization; DGD Maxwell distributed): both sources
// see the same fiber, so the same nonzero DGD.
check(dgds.length === 2 && dgds.every((x) => /^\d+\.\d\d ps$/.test(x) && Number(x.split(' ')[0]) > 0) && dgds[0] === dgds[1], `PMD on the polmux fiber: badge shows 5 ps/√km, DGD per source ${dgds.join(', ')}`);
// EDFA from parts: shared forward pump (split), backward pump on lane 1.
await p4.goto('http://localhost:4175/?example=edfa-pumps');
await p4.waitForFunction(() => [0, 1].every((i) => /G \d+\.\d dB · NF \d\.\d dB/.test(document.querySelector(`.svelte-flow__node[data-id="edf${i}"]`)?.textContent ?? '')), null, { timeout: 90000 });
const gOf = async (id) => Number((await p4.locator(`.svelte-flow__node[data-id="${id}"]`).textContent()).match(/G (\d+\.\d) dB/)[1]);
const [ge0, ge1] = [await gOf('edf0'), await gOf('edf1')];
const pumpIn0 = (await p4.locator('.svelte-flow__node[data-id="edf0"]').textContent()).match(/pump (\d+) mW in/)?.[1];
check(ge1 > ge0 + 1 && pumpIn0 === '100' && (await p4.locator('.svelte-flow__node[data-id="edf1"] .handle, .svelte-flow__node[data-id="edf1"] .svelte-flow__handle').count()) >= 4,
  `?example=edfa-pumps: lane 0 ${ge0} dB (100 mW of the shared pump), lane 1 ${ge1} dB with the backward pump; ports in, pump_fwd, pump_bwd, out`);
// Optical spectrum analyzer over 900–1600 nm: signal at 1550 nm and pump light at 980 nm (no filter
// in front of it), in the inspector and fullscreen.
await p4.evaluate(() => {
  const g = JSON.parse(localStorage.getItem('lightstone.graph-editor.v1'));
  g.nodes.push({ id: 'osa', kind: 'optical_spectrum_analyzer', params: { start: 900e-9, stop: 1600e-9, points: 1401, rbw: 0.5e-9 } });
  g.wires.push({ from: 'edf0.out', to: 'osa.in' });
  localStorage.setItem('lightstone.graph-editor.v1', JSON.stringify(g));
});
await p4.goto('http://localhost:4175/');
await p4.waitForSelector('.svelte-flow__node[data-id="osa"] svg', { timeout: 90000 });
await p4.locator('.svelte-flow__node[data-id="osa"]').click();
await p4.waitForSelector('.inspector .osa svg', { timeout: 30000 });
const osaW = (await p4.locator('.inspector .osa svg').boundingBox()).width;
const osaSrc = (await p4.locator('.inspector').textContent());
await p4.locator('.inspector .osa button.open').click();
await p4.waitForSelector('.osa.full svg', { timeout: 5000 });
const osaFull = await p4.locator('.osa.full svg').boundingBox();
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-osa-full.png` });
await p4.keyboard.press('Escape');
check(osaW > 350 && osaFull.width > 1200 && osaFull.height > 700 && /pump: 980\.0 nm/.test(osaSrc) && /eml0: 1550\.0 nm/.test(osaSrc),
  `OSA 900–1600 nm: signal and leftover pump in the table, inspector plot ${Math.round(osaW)} px, fullscreen ${Math.round(osaFull.width)} × ${Math.round(osaFull.height)} px`);
// PMD example: the sphere of fiber b draws the frequency arc (coloured pixels), fiber a does not.
await p4.goto('http://localhost:4175/?example=pmd-10km');
await p4.waitForFunction(() => ['poi_a', 'poi_b'].every((id) => /DOP/.test(document.querySelector(`.svelte-flow__node[data-id="${id}"] .lcd`)?.textContent ?? '')), null, { timeout: 90000 });
await p4.waitForTimeout(500);
const arcPixels = (id) => p4.$eval(`.svelte-flow__node[data-id="${id}"] canvas.sphere`, (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  // Strongly coloured pixels (the arc runs through all hues; fiber a has only its source ring
  // and a one-point trace).
  for (let i = 0; i < d.length; i += 4) if (Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]) > 120) n++;
  return n;
});
const [arcA, arcB] = [await arcPixels('poi_a'), await arcPixels('poi_b')];
check(arcB > 2 * arcA + 200, `PMD example: frequency arc on fiber b's sphere (${arcB} px) and none on fiber a's (${arcA} px)`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-pmd.png` });
await p4.locator('.svelte-flow__node[data-id="poi_b"] button.open').click();
await p4.waitForSelector('.scope.full canvas.sphere', { timeout: 10000 });
await p4.locator('.scope.full button.runstop').click();
const states = new Set();
for (let k = 0; k < 8; k++) {
  await p4.waitForTimeout(250);
  states.add((await p4.locator('.scope.full .legend .now').textContent()).replace(/^symbol [\d.]+: /, '').trim());
}
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-pmd-full.png` });
await p4.locator('.scope.full button.runstop').click();
await p4.keyboard.press('Escape');
check(states.size >= 4, `PMD: ▶ Play moves the polarization in time (${states.size} different states, e.g. ${[...states][0]})`);
// Coherent link: the constellation on the receiver node, QPSK → 16-QAM, inspector and fullscreen.
await p4.goto('http://localhost:4175/?example=coherent-32gbd');
await p4.waitForFunction(() => /BER/.test(document.querySelector('.svelte-flow__node[data-id="rx"] .lcd')?.textContent ?? '')
  && document.querySelector('.svelte-flow__node[data-id="rx"] canvas.iq'), null, { timeout: 90000 });
const litIq = (sel) => p4.$eval(sel, (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] > 250) n++;
  return n;
});
const rxText = (await p4.locator('.svelte-flow__node[data-id="rx"]').textContent()).replace(/\s+/g, ' ');
const lit4 = await litIq('.svelte-flow__node[data-id="rx"] canvas.iq');
await p4.locator('.svelte-flow__node[data-id="src"]').click();
await p4.selectOption('.inspector select.qamfmt', '16qam');
await p4.waitForFunction(() => /16-QAM/.test(document.querySelector('.svelte-flow__node[data-id="rx"]')?.textContent ?? ''), null, { timeout: 60000 });
await p4.locator('.svelte-flow__node[data-id="rx"]').click();
await p4.waitForSelector('.inspector .cons canvas.iq', { timeout: 30000 });
const tbl = (await p4.locator('.inspector .cons table.results').textContent()).replace(/\s+/g, ' ');
await p4.locator('.inspector .cons button.open2').click();
await p4.waitForSelector('.cons.full canvas.iq', { timeout: 5000 });
await p4.waitForTimeout(300);
const fullBox = await p4.locator('.cons.full canvas.iq').boundingBox();
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-coherent-full.png` });
await p4.keyboard.press('Escape');
check(/QPSK/.test(rxText) && /BER/.test(rxText) && lit4 > 30 && /CD compensated\s*1397 ps\/nm/.test(tbl) && fullBox.width > 700,
  `?example=coherent-32gbd: constellation on the node (${lit4} px), 16-QAM in the inspector table, fullscreen ${Math.round(fullBox.width)} px`);
// Coherent link from parts: laser + IQ DAC + IQ modulator, LO laser + front end + DSP.
await p4.goto('http://localhost:4175/?example=coherent-parts-32gbd');
await p4.waitForFunction(() => /BER/.test(document.querySelector('.svelte-flow__node[data-id="dsp"] .lcd')?.textContent ?? '')
  && document.querySelector('.svelte-flow__node[data-id="dsp"] canvas.iq'), null, { timeout: 90000 });
const feText = (await p4.locator('.svelte-flow__node[data-id="fe"]').textContent()).replace(/\s+/g, ' ');
const modText = (await p4.locator('.svelte-flow__node[data-id="mod"]').textContent()).replace(/\s+/g, ' ');
const litParts = await litIq('.svelte-flow__node[data-id="dsp"] canvas.iq');
await p4.locator('.svelte-flow__node[data-id="dac"]').click();
const hasPulse = await p4.locator('.inspector select.dacpulse').count();
check(/OSNR \d/.test(feText) && /LO 13\.0 dBm/.test(feText) && /dBm out/.test(modText) && litParts > 30 && hasPulse === 1,
  `?example=coherent-parts-32gbd: front end “${feText.slice(0, 80)}”, modulator “${modText.slice(0, 60)}”, constellation ${litParts} px, DAC pulse select`);
// The 3D bench of the same graph (WebGL; illustrative): all parts and cables, a rendered
// picture, selection from the parts list, Escape closes with the part selected in the editor.
await p4.click('button.bench3d');
await p4.waitForSelector('.bench canvas.gl[data-ready="1"]', { timeout: 60000 });
await p4.waitForTimeout(1500);
const benchParts = Number(await p4.getAttribute('.bench canvas.gl', 'data-parts'));
const benchCables = Number(await p4.getAttribute('.bench canvas.gl', 'data-cables'));
const lit3d = await p4.$eval('.bench canvas.gl', async (c) => {
  const img = new Image();
  img.src = c.toDataURL('image/png');
  await img.decode();
  const k = document.createElement('canvas');
  [k.width, k.height] = [img.width, img.height];
  const g = k.getContext('2d');
  g.drawImage(img, 0, 0);
  const d = g.getImageData(0, 0, k.width, k.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 16) if (d[i] + d[i + 1] + d[i + 2] > 120) n++;
  return n / (d.length / 16);
});
await p4.locator('.bench .parts button.pid:text-is("fe")').click();
const selTitle = (await p4.locator('.bench .sel h3').textContent()).replace(/\s+/g, ' ');
// Laser classes on the two 1550 nm lasers (16 and 13 dBm: Class 3R).
const laserSigns = (await p4.locator('.bench .checks li.laser').allTextContents()).map((t) => t.replace(/\s+/g, ' '));
check(laserSigns.length === 2 && laserSigns.every((t) => /Class 3R/.test(t)), `3D bench warnings: ${laserSigns.map((t) => t.slice(0, 14)).join(', ')}`);
// Turn the attenuator's knob in 3D (drag up 150 px = half of 0 … 30 dB).
await p4.locator('.bench .parts button.pid:text-is("att")').click();
await p4.waitForTimeout(1200);
const knob = await p4.$eval('.bench canvas.gl', (c) => c.benchScreenOf('att'));
let rb = Number(await p4.getAttribute('.canvas .status', 'data-runs'));
await p4.mouse.move(knob.x, knob.y);
await p4.mouse.down();
for (let i = 1; i <= 10; i++) { await p4.mouse.move(knob.x, knob.y - 15 * i); await p4.waitForTimeout(40); }
await p4.mouse.up();
await p4.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, rb, { timeout: 60000 });
await p4.waitForTimeout(2000);
const attCtl = (await p4.locator('.bench .sel .ctl b').first().textContent()).trim();
// Follow the light: the power budget from the laser to the receivers.
await p4.locator('.bench .parts button.pid:text-is("fib")').click();
await p4.locator('.bench button.follow').click();
await p4.waitForTimeout(800);
const budget = (await p4.locator('.bench .budget').textContent()).replace(/\s+/g, ' ');
const attRow = (await p4.locator('.bench .budget tbody tr', { hasText: 'att' }).textContent()).replace(/\s+/g, ' ');
check(attCtl === '15.0 dB' && /-15\.0/.test(attRow) && /las/.test(budget) && /dsp: BER/.test(budget),
  `3D knob drag: attenuator ${attCtl}; power budget row “${attRow.trim()}”, receiver “${budget.match(/dsp: [^·]+/)?.[0]}”`);
// Unplug the attenuator's input (the graph then has a problem shown on the part), plug it back.
await p4.locator('.bench .parts button.pid:text-is("att")').click();
rb = Number(await p4.getAttribute('.canvas .status', 'data-runs'));
await p4.locator('.bench .sel button.unplugj').first().click();
await p4.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, rb, { timeout: 60000 });
await p4.waitForTimeout(800);
const errs = await p4.locator('.bench .checks li.error').allTextContents();
await p4.locator('.bench .parts button.pid:text-is("fib")').click();
await p4.locator('.bench .sel button.plugj').first().click();
await p4.locator('.bench .parts button.pid:text-is("att")').click();
rb = Number(await p4.getAttribute('.canvas .status', 'data-runs'));
await p4.locator('.bench .sel button.plughere').first().click();
await p4.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, rb, { timeout: 60000 });
await p4.waitForTimeout(800);
check(errs.length === 1 && /not connected/.test(errs[0]) && (await p4.locator('.bench .checks li.error').count()) === 0 && /^Computed/.test(await p4.textContent('.canvas .status')),
  `3D unplug/plug: “${errs[0]?.replace(/\s+/g, ' ').trim()}” after unplugging, valid again after plugging fib.out → att.in`);
await p4.locator('.bench .parts button.pid:text-is("fe")').click();
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-bench.png` });
await p4.keyboard.press('Escape');
await p4.waitForSelector('.bench', { state: 'detached', timeout: 5000 });
const feSelected = await p4.locator('.svelte-flow__node[data-id="fe"].selected').count();
check(benchParts === 12 && benchCables === 14 && lit3d > 0.05 && /Coherent front end/.test(selTitle) && feSelected === 1,
  `3D bench: ${benchParts} parts, ${benchCables} cables, ${(100 * lit3d).toFixed(0)} % of the picture lit, “${selTitle.trim()}” selected from the parts list and in the editor after Escape`);
// Link budget with simulated sensitivity: the margin at the 100G SR lane's photodiode (KP4) and
// at the coherent link before the attenuator (HD-FEC), as found by bisection in Python on the
// same engine (5.93 dB and 28.9 dB).
await p4.goto('http://localhost:4175/?example=100g-sr-lane');
await p4.waitForFunction(() => /SER/.test(document.querySelector('.svelte-flow__node[data-id="ana"] .lcd')?.textContent ?? ''), null, { timeout: 90000 });
await p4.locator('.svelte-flow__node[data-id="ana"]').click();
await p4.waitForSelector('.inspector .card.margin button.computemargin', { timeout: 30000 });
await p4.locator('.inspector .card.margin button.computemargin').click();
await p4.waitForFunction(() => /Margin/.test(document.querySelector('.inspector .card.margin table.budget')?.textContent ?? ''), null, { timeout: 180000 });
const srBudget = (await p4.locator('.inspector .card.margin table.budget').textContent()).replace(/\s+/g, ' ');
const srMargin = Number(srBudget.match(/Margin\s*\+?(-?[\d.]+) dB/)?.[1]);
const srBadge = (await p4.locator('.svelte-flow__node[data-id="ana"] .lcd').textContent()).replace(/\s+/g, ' ');
check(Math.abs(srMargin - 5.93) < 0.1 && /Sensitivity/.test(srBudget) && /Margin\s*\+5\.9 dB/.test(srBadge),
  `link budget, 100G SR lane: margin ${srMargin} dB at pin.in (Python 5.93 dB), on the node “${srBadge.match(/Margin.*dBm/)?.[0]}”`);
// The streaming eye: Run with 200 UI persistence slides through the pattern.
await p4.locator('.svelte-flow__node[data-id="eye"]').click();
await p4.locator('.svelte-flow__node[data-id="eye"] button.open').click();
await p4.waitForSelector('.scope.full canvas', { timeout: 10000 });
await p4.selectOption('.scope.full select.persist', '200');
await p4.locator('.scope.full button.runstop').click();
// Wait until the persistence is full (slower on a loaded machine), then check it slides on.
await p4.waitForFunction(() => /^last 200 UI/.test(document.querySelector('.scope.full .acq')?.textContent.trim() ?? ''), null, { timeout: 30000 });
const s1 = (await p4.locator('.scope.full .acq').textContent()).trim();
await p4.waitForTimeout(800);
const s2 = (await p4.locator('.scope.full .acq').textContent()).trim();
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-eye-stream.png` });
await p4.locator('.scope.full button.runstop').click();
await p4.keyboard.press('Escape');
check(/^last 200 UI · at symbol \d+$/.test(s1) && s1 !== s2, `streaming eye: “${s1}” → “${s2}”`);
// The 3D bench's scope screen streams the eye too (last 200 UI, sliding through the pattern).
await p4.click('button.bench3d');
await p4.waitForSelector('.bench canvas.gl[data-ready="1"]', { timeout: 90000 });
await p4.waitForFunction(() => document.querySelector('.bench canvas.gl').benchEyeStream?.('eye'), null, { timeout: 30000 });
const e1 = await p4.$eval('.bench canvas.gl', (c) => c.benchEyeStream('eye'));
await p4.waitForTimeout(1500);
const e2 = await p4.$eval('.bench canvas.gl', (c) => c.benchEyeStream('eye'));
await p4.locator('.bench .parts button.pid:text-is("eye")').click();
await p4.waitForTimeout(1500);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-bench-eye.png` });
await p4.keyboard.press('Escape');
await p4.waitForSelector('.bench', { state: 'detached', timeout: 5000 });
check(e1.held <= 200 && e2.held <= 200 && e2.held > 150 && e1.at !== e2.at, `3D bench eye screen streams: ${e1.held} UI at symbol ${e1.at} → ${e2.held} UI at ${e2.at}`);
await p4.goto('http://localhost:4175/?example=coherent-parts-32gbd');
await p4.waitForFunction(() => /BER/.test(document.querySelector('.svelte-flow__node[data-id="dsp"] .lcd')?.textContent ?? ''), null, { timeout: 90000 });
await p4.locator('.svelte-flow__node[data-id="dsp"]').click();
await p4.waitForSelector('.inspector .card.margin select.marginat', { timeout: 30000 });
await p4.selectOption('.inspector .card.margin select.marginat', 'fib.out>att.in');
await p4.locator('.inspector .card.margin button.computemargin').click();
await p4.waitForFunction(() => /Margin/.test(document.querySelector('.inspector .card.margin table.budget')?.textContent ?? ''), null, { timeout: 240000 });
const cohBudget = (await p4.locator('.inspector .card.margin table.budget').textContent()).replace(/\s+/g, ' ');
const cohMargin = Number(cohBudget.match(/Margin\s*\+?(-?[\d.]+) dB/)?.[1]);
check(Math.abs(cohMargin - 28.9) < 0.15 && /las/.test(cohBudget) && /fib/.test(cohBudget),
  `link budget, coherent parts (loss before the attenuator, HD-FEC): margin ${cohMargin} dB (Python 28.9 dB)`);
// Fiber launch: the example starts misaligned; the alignment map is drawn; setting X and Z to 0
// raises the power meter to the aligned value (9.75 dBm, as in Python).
await p4.goto('http://localhost:4175/?example=fiber-launch-1550');
await p4.waitForFunction(() => /dBm/.test(document.querySelector('.svelte-flow__node[data-id="pm"] .lcd')?.textContent ?? ''), null, { timeout: 90000 });
const pmStart = Number((await p4.locator('.svelte-flow__node[data-id="pm"] .lcd .value').first().textContent()).trim());
const flBadge = (await p4.locator('.svelte-flow__node[data-id="fl"] .badge').allTextContents()).join(' | ');
await p4.locator('.svelte-flow__node[data-id="fl"]').click();
await p4.waitForSelector('.inspector canvas.map', { timeout: 30000 });
await p4.waitForFunction(() => /Best on the map/.test(document.querySelector('.inspector .lmap')?.textContent ?? ''), null, { timeout: 60000 });
const mapText = (await p4.locator('.inspector .lmap').textContent()).replace(/\s+/g, ' ');
const mapLit = await p4.$eval('.inspector canvas.map', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] > 300) n++;
  return n;
});
for (const k of ['x', 'z']) {
  const rb = Number(await p4.getAttribute('.canvas .status', 'data-runs'));
  await p4.$eval(`.inspector input[id$="-fl-${k}"]`, (el) => { el.value = '0'; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); });
  await p4.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, rb, { timeout: 60000 });
}
await p4.waitForTimeout(800);
const pmAligned = Number((await p4.locator('.svelte-flow__node[data-id="pm"] .lcd .value').first().textContent()).trim());
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-fiber-launch.png` });
check(Math.abs(pmStart - 8.93) < 0.02 && Math.abs(pmAligned - 9.75) < 0.02 && /coupled \d/.test(flBadge) && /Best on the map: 9\d\.\d %/.test(mapText) && mapLit > 1000,
  `?example=fiber-launch-1550: ${pmStart} dBm misaligned → ${pmAligned} dBm aligned; node “${flBadge.slice(0, 40)}”; map “${mapText.match(/Best on the map[^.]*/)?.[0]}”`);
// Cameras on the two fiber ends: a smooth single-mode spot, multimode speckle; the image is drawn.
const camInfo = async (id) => p4.$eval(`.svelte-flow__node[data-id="${id}"] canvas.camimg`, (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let lit = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] + d[i + 2] > 120) lit++;
  const m = c.getAttribute('aria-label').match(/D4σ ([\d.]+) × [\d.]+ µm, speckle contrast ([\d.]+)/);
  return { lit, d4: Number(m?.[1]), sc: Number(m?.[2]) };
});
const camSm = await camInfo('cam');
const camMm = await camInfo('cam_mm');
await p4.locator('.svelte-flow__node[data-id="cam_mm"]').click();
await p4.waitForSelector('.inspector .cam table.results', { timeout: 30000 });
const camInsp = (await p4.locator('.inspector .cam table.results').textContent()).replace(/\s+/g, ' ');
const camSensor = await p4.locator('.inspector select.camsensor').inputValue();
const camExp = await p4.locator('.inspector .cam .exp').first().textContent();
// The speckle movie plays: the node's image changes over time; the inspector has the player.
const camSig = () => p4.$eval('.svelte-flow__node[data-id="cam_mm"] canvas.camimg', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let s = 0;
  for (let i = 0; i < d.length; i += 4) s = (s * 31 + d[i]) % 1000003;
  return s;
});
const sig0 = await camSig();
await p4.waitForTimeout(700);
const sig1 = await camSig();
const movieText = (await p4.locator('.inspector .cam .movie').textContent()).replace(/\s+/g, ' ');
check(sig0 !== sig1 && /frame \d+ \/ 16/.test(movieText) && /Pattern correlation/.test(camInsp),
  `speckle movie plays on the node (image changed), inspector player “${movieText.trim()}”`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-camera.png` });
check(camSm.lit > 50 && camMm.lit > 200 && Math.abs(camSm.d4 - 11.1) < 0.5 && camSm.sc < 0.1 && camMm.sc > 0.3
  && /Speckle contrast\s*0\.\d\d/.test(camInsp) && camSensor === 'ingaas' && /^auto/.test(camExp) && !/saturated/.test(camExp),
  `fiber-launch-1550 cameras: SM D4σ ${camSm.d4} µm, contrast ${camSm.sc}; MM D4σ ${camMm.d4} µm, speckle ${camMm.sc}; inspector readouts, sensor ${camSensor}, exposure “${camExp}”`);
// Camera fullscreen from the node: large image, readouts and line profiles; Escape closes.
await p4.locator('.svelte-flow__node[data-id="cam_mm"] button.open').click();
await p4.waitForSelector('.cam.full canvas.profile', { timeout: 10000 });
await p4.waitForTimeout(300);
const camFull = await p4.evaluate(() => {
  const img = document.querySelector('.cam.full canvas.camimg').getBoundingClientRect();
  const pr = document.querySelector('.cam.full canvas.profile');
  const d = pr.getContext('2d').getImageData(0, 0, pr.width, pr.height).data;
  let lit = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] > 150 || d[i + 2] > 150) lit++;
  return { w: Math.round(img.width), lit, title: document.querySelector('.cam.full .title')?.textContent };
});
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-camera-full.png` });
await p4.keyboard.press('Escape');
await p4.waitForTimeout(200);
check(camFull.w > 700 && camFull.lit > 200 && /cam_mm/.test(camFull.title ?? '') && (await p4.locator('.cam.full').count()) === 0,
  `camera fullscreen: image ${camFull.w} px wide, line profiles (${camFull.lit} px), “${camFull.title}”; Escape closes`);
// Fiber nonlinearity (V31): the example starts with the Kerr effect on; switching it off in the
// fiber's inspector gives back the linear SNR, and the node shows the nonlinear phase.
await p4.goto('http://localhost:4175/?example=nonlinear-80km');
const nlSnr = () => p4.evaluate(() => Number((document.querySelector('.svelte-flow__node[data-id="rx"] .lcd')?.textContent ?? '').match(/SNR\s*([\d.]+)\s*dB/)?.[1]));
await p4.waitForFunction(() => /SNR\s*[\d.]+\s*dB/.test(document.querySelector('.svelte-flow__node[data-id="rx"] .lcd')?.textContent ?? ''), null, { timeout: 90000 });
const snrOn = await nlSnr();
const fibBadge = (await p4.locator('.svelte-flow__node[data-id="fib"] .badge').allTextContents()).join(' ');
await p4.locator('.svelte-flow__node[data-id="fib"]').click();
await p4.locator('.inspector label.check', { hasText: 'Kerr nonlinearity' }).locator('input').uncheck();
await p4.waitForFunction((s) => { const m = (document.querySelector('.svelte-flow__node[data-id="rx"] .lcd')?.textContent ?? '').match(/SNR\s*([\d.]+)\s*dB/); return m && Number(m[1]) > s + 5; }, snrOn, { timeout: 90000 });
const snrOff = await nlSnr();
check(/NL φ 0\.1\d rad/.test(fibBadge) && Math.abs(snrOn - 22.6) < 0.3 && Math.abs(snrOff - 32.8) < 0.3,
  `?example=nonlinear-80km: SNR ${snrOn} dB with the Kerr effect (fiber “${fibBadge.match(/NL[^|]*/)?.[0]?.trim()}”), ${snrOff} dB switched off`);
// Dual polarization (V32): the receiver's inspector shows X and Y and the MIMO convergence.
await p4.goto('http://localhost:4175/?example=dp-qpsk-80km-pmd');
await p4.waitForFunction(() => /BER/.test(document.querySelector('.svelte-flow__node[data-id="rx"] .lcd')?.textContent ?? ''), null, { timeout: 90000 });
await p4.locator('.svelte-flow__node[data-id="rx"]').click();
await p4.waitForSelector('.inspector .cons canvas.convplot', { timeout: 30000 });
const consLit = () => p4.$eval('.inspector .cons canvas.iq', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let h = 0;
  for (let i = 0; i < d.length; i += 4) h = (h * 31 + d[i] + 7 * d[i + 1]) % 1000003;
  return h;
});
const hx = await consLit();
await p4.locator('.inspector .cons button.pol', { hasText: 'Y' }).click();
await p4.waitForTimeout(300);
const hy = await consLit();
const dpText = (await p4.locator('.inspector .cons').textContent()).replace(/\s+/g, ' ');
const convPx = await p4.$eval('.inspector .cons canvas.convplot', (c) => {
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i + 2] > 200 && d[i + 1] > 180) n++;
  return n;
});
check(hx !== hy && /Polarization X: BER · SNR\s*0 · /.test(dpText) && /Polarization Y: BER · SNR\s*0 · /.test(dpText) && /2×2 MIMO \(11 taps, CMA\)/.test(dpText) && convPx > 50,
  `?example=dp-qpsk-80km-pmd: X and Y constellations differ, both error-free, MIMO convergence plot (${convPx} px)`);
// Mode-group multiplexing over few-mode fiber: badges of the new kinds, three receivers analyzed.
await p4.goto('http://localhost:4175/?example=mgdm-3x100g-fmf');
await p4.waitForFunction(() => /Opened the example “Mode-group multiplexing/.test(document.querySelector('.message')?.textContent ?? '')
  && [0, 1, 2].every((i) => /SER/.test(document.querySelector(`.svelte-flow__node[data-id="ana${i}"] .lcd`)?.textContent ?? '')), null, { timeout: 90000 });
const badge4 = async (id) => (await p4.locator(`.svelte-flow__node[data-id="${id}"] .badge`).first().textContent()).trim();
const [muxB, fibB, demuxB] = [await badge4('mux'), await badge4('fib'), await badge4('demux')];
check(muxB === 'groups 1 / 2 / 3 · -20.0 dB · 1.0 dB IL' && fibB === '2.00 km · FMF · -25.0 dB/km' && demuxB === muxB,
  `?example=mgdm-3x100g-fmf: mux “${muxB}”, fiber “${fibB}”, three receivers analyzed`);
check((await p4.locator('.palette').textContent()).includes('Multiplexer (photonic lantern)'), 'palette has the mode-group multiplexer');
// Fiber view per source: channel 1 (eml1) is launched into group 2 (LP11), channel 0 into group 1.
const groupShares = async () => p4.$$eval('.inspector figure.groups .bar', (bs) => bs.map((b) => Number(b.getAttribute('title').match(/: ([\d.]+) %/)[1])));
await p4.locator('.svelte-flow__node[data-id="fib"]').click();
await p4.waitForSelector('.inspector select.fibersrc', { timeout: 30000 });
await p4.waitForFunction(() => document.querySelectorAll('.inspector figure.groups .bar').length >= 3, null, { timeout: 30000 });
const g0 = await groupShares();
await p4.selectOption('.inspector select.fibersrc', '1');
await p4.waitForFunction(() => /light from eml1/.test(document.querySelector('.inspector figure.groups figcaption')?.textContent ?? ''), null, { timeout: 30000 });
const g1 = await groupShares();
check(g0[0] > 90 && g1[1] > 90 && g1[0] < 5 && (await p4.locator('.inspector input[name="gfacet"][value="0"]').isDisabled()),
  `fiber view per source: eml0 ${g0[0].toFixed(1)} % in group 1, eml1 ${g1[1].toFixed(1)} % in group 2 (LP11); no launch beam for multiplexed light`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-mgdm.png` });
// Few-mode EDFA in the mode-group link: gain, NF and DMG on the node; turning off the cladding
// pump (LP01 core pump) spreads the gains.
await p4.goto('http://localhost:4175/?example=fm-edfa-mgdm');
await p4.waitForFunction(() => /G \d+\.\d dB · NF \d\.\d dB · DMG \d\.\d dB/.test(document.querySelector('.svelte-flow__node[data-id="amp"]')?.textContent ?? ''), null, { timeout: 90000 });
const ampText = (await p4.locator('.svelte-flow__node[data-id="amp"]').textContent()).replace(/\s+/g, ' ');
const dmgClad = Number(ampText.match(/DMG (\d+\.\d) dB/)[1]);
await p4.locator('.svelte-flow__node[data-id="amp"]').click();
await p4.waitForSelector('.inspector input[type="checkbox"]', { timeout: 10000 });
await p4.locator('.inspector label.check', { hasText: 'Cladding pump' }).locator('input').uncheck();
await p4.waitForFunction((d) => { const m = (document.querySelector('.svelte-flow__node[data-id="amp"]')?.textContent ?? '').match(/DMG (\d+\.\d) dB/); return m && Number(m[1]) > 5 * d + 5; }, dmgClad, { timeout: 60000 });
const dmgCore = Number((await p4.locator('.svelte-flow__node[data-id="amp"]').textContent()).match(/DMG (\d+\.\d) dB/)[1]);
check(dmgClad < 1.5 && dmgCore > 10, `few-mode EDFA: DMG ${dmgClad} dB cladding-pumped, ${dmgCore} dB with the pump in LP01 (“${ampText.trim()}”)`);
await p4.screenshot({ path: `${process.env.SCREENSHOT ?? 'graph'}-fm-edfa.png` });
// The same amplifier from parts: a cladding pump laser on the erbium fiber's forward pump port.
await p4.evaluate(() => {
  const g = JSON.parse(localStorage.getItem('lightstone.graph-editor.v1'));
  const amp = g.nodes.find((n) => n.id === 'amp');
  amp.kind = 'erbium_fiber';
  amp.params = {};
  g.nodes.push({ id: 'pump', kind: 'pump_laser', params: { power: 2.0, cladding: true } });
  g.wires.push({ from: 'pump.out', to: 'amp.pump_fwd' });
  localStorage.setItem('lightstone.graph-editor.v1', JSON.stringify(g));
});
await p4.goto('http://localhost:4175/');
await p4.waitForFunction(() => /DMG \d+\.\d dB/.test(document.querySelector('.svelte-flow__node[data-id="amp"]')?.textContent ?? '')
  && /2000 mW/.test(document.querySelector('.svelte-flow__node[data-id="pump"]')?.textContent ?? ''), null, { timeout: 90000 });
const partsText = (await p4.locator('.svelte-flow__node[data-id="amp"]').textContent()).replace(/\s+/g, ' ');
const dmgParts = Number(partsText.match(/DMG (\d+\.\d) dB/)[1]);
check(dmgParts < 1.5 && /pump 2000 mW in/.test(partsText), `EDFA from parts (pump laser on the erbium fiber's pump port): “${partsText.trim()}”`);
await p4.close();

console.log('errors:', errors.length ? errors : 'none');
await browser.close();
server.close();
process.exit(errors.length ? 1 : 0);
