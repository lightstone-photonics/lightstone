// Phone-size browser test of the graph editor (touch, narrow viewport). Same harness as graph.mjs:
//   npm run build, then  DIST=dist node e2e/mobile.mjs
import { chromium, devices } from 'playwright';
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
await new Promise((r) => server.listen(4176, r));

const browser = await chromium.launch();
// iPhone 13-like viewport, rendered by Chromium (touch + mobile meta viewport).
const { defaultBrowserType, ...phone } = devices['iPhone 13'];
const ctx = await browser.newContext({ ...phone });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
page.on('dialog', (d) => d.accept());
const shot = (name, full = false) => page.screenshot({ path: `${process.env.SCREENSHOT ?? 'mobile'}-mobile-${name}.png`, fullPage: full });
const check = (cond, msg) => { if (!cond) { errors.push('CHECK FAILED: ' + msg); console.log('FAIL', msg); } else console.log('ok  ', msg); };
const runs = async () => Number(await page.getAttribute('.canvas .status', 'data-runs'));
const vw = phone.viewport.width;
// Elements wider than the screen make the page scroll sideways.
const overflow = () => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);

await page.goto('http://localhost:4176/');
await page.waitForFunction(() => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > 0, null, { timeout: 90000 });
await page.waitForTimeout(500);
await shot('start');
await shot('start-full', true);
check(await overflow() <= 1, `no sideways scrolling on a ${vw} px screen (page overflows by ${await overflow()} px)`);
const box = async (sel) => page.locator(sel).first().boundingBox();
const inScreen = (b) => b && b.x >= -1 && b.x + b.width <= vw + 1;
check(inScreen(await box('header.top .gh')), 'GitHub button fits on the screen');
check((await page.locator('.palette').isVisible()) === false && (await page.locator('.svelte-flow__minimap').count()) === 0,
  'palette and minimap hidden: the canvas uses the full width');
const cv = await box('.canvas');
check(cv.width > vw - 30 && cv.height > 300 && cv.height < phone.viewport.height,
  `canvas ${Math.round(cv.width)} × ${Math.round(cv.height)} px: full width, shorter than the screen`);
check((await page.locator('.toolbar button:text("Auto layout")').isVisible()) === false && await page.locator('.toolbar .run').isVisible(),
  'toolbar keeps Menu, Undo/Redo, + Add, Run, Settings; layout tools are desktop-only');

// Settings and menu dropdowns span the screen.
await page.tap('button.setbtn');
check(inScreen(await box('.dropdown.settings')), 'Settings dropdown fits on the screen');
await shot('settings');
await page.tap('.dropdown.settings button:text("Close")');
await page.tap('button.menubtn:text("Menu")');
check(inScreen(await box('.dropdown[role=menu]')), 'menu dropdown fits on the screen');
await page.tap('button.menubtn:text("Menu")');

// "+ Add" opens the palette; tapping a component adds it and closes the palette.
const n0 = await page.locator('.svelte-flow__node-component').count();
await page.tap('button.addbtn');
check(await page.locator('.palette').isVisible() && inScreen(await box('.palette')), 'palette opens with + Add and fits on the screen');
await shot('palette');
await page.tap('.palette button[aria-label="Add Power meter"]');
await page.waitForFunction((n) => document.querySelectorAll('.svelte-flow__node-component').length === n + 1, n0, { timeout: 10000 });
check(!(await page.locator('.palette').isVisible()), 'adding a component closes the palette');
await page.tap('.toolbar button[aria-label="Undo"]');
await page.waitForFunction((n) => document.querySelectorAll('.svelte-flow__node-component').length === n, n0, { timeout: 10000 });

// Tapping a node shows its inspector below the canvas; no part of it is wider than the screen.
for (const id of ['vcsel', 'el1', 'ana', 'eye']) {
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.tap('.svelte-flow__controls-fitview');
  await page.locator(`.svelte-flow__node[data-id="${id}"]`).tap();
  await page.waitForTimeout(900);
  const ib = await box('.inspector');
  check(ib && ib.y < phone.viewport.height && ib.y + 40 > 0 && (await overflow()) <= 1,
    `tap “${id}”: inspector scrolled into view (top ${Math.round(ib?.y)} px), no sideways scrolling (${await overflow()} px)`);
  await shot(`inspect-${id}`);
}
// The eye's scope view: fits the phone, fullscreen with touch, close button.
check(inScreen(await box('.inspector .scope')) && inScreen(await box('.inspector .scope .results')), 'eye scope view and its results table fit on the screen');
await page.tap('.inspector .scope .fs');
await page.waitForTimeout(600);
const fsb = await box('.scope.full');
check(fsb && Math.abs(fsb.width - vw) <= 1 && (await overflow()) <= 1 && inScreen(await box('.scope.full canvas')),
  `fullscreen scope fills the phone screen (${Math.round(fsb?.width)} px), no sideways scrolling`);
await shot('scope-full');
await page.tap('.scope.full .close');
check((await page.locator('.scope.full').count()) === 0, 'the ✕ button closes the fullscreen scope');
await page.tap('.inspector .backgraph');
await page.waitForTimeout(900);
check(Math.abs((await box('.canvas')).y) < 40, 'Back to the graph scrolls to the canvas');

// The "⚙ Settings" link in the graph card opens the settings at the top of the page.
await page.tap('.svelte-flow__pane', { position: { x: 20, y: 20 } });
await page.locator('.inspector .linkbtn:has-text("Settings")').tap();
await page.waitForTimeout(900);
const sb = await box('.dropdown.settings');
check(sb && sb.y >= 0 && sb.y < phone.viewport.height / 2, `Settings link opens the settings in view (top ${Math.round(sb?.y)} px)`);
await page.tap('.dropdown.settings button:text("Close")');

// Run and the run list work on a phone too.
const before = await runs();
await page.tap('.toolbar .run');
await page.waitForFunction((b) => Number(document.querySelector('.canvas .status')?.dataset.runs ?? 0) > b, before, { timeout: 60000 });
check((await page.locator('.results').textContent()).includes('Run 1') || (await page.locator('.results table tr').count()) > 1, 'Run records a result');
check(await overflow() <= 1, `no sideways scrolling after a run (${await overflow()} px)`);
await shot('end-full', true);

console.log('errors:', errors.length ? errors : 'none');
await browser.close();
server.close();
process.exit(errors.length ? 1 : 0);
