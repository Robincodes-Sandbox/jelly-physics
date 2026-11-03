// The viewer in headless Chromium with scripted drags, read back once a second: ms a tick and sim/real from the
// page's own labels. node tools/viewer-bench.mjs [drags|gravel|heavy] [url] [--threads n]
// drags: three sand pours, gravel, two water pours, then still. gravel: a pool poured first, then gravel dropped
// into it from high up (Robin, 2026-10-06).
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const flag = (k) => { const i = args.indexOf(k); return i < 0 ? null : args.splice(i, 2)[1]; };
const threads = flag('--threads');
const plan = args[0] ?? 'drags';
const url = (args[1] ?? 'https://pixel-game-4.projects.localhost/') + (threads ? `?threads=${threads}` : '');

const PLANS = {
  // [material, x0, y0, x1, y1, seconds] in fractions of the canvas, y down; null material waits.
  drags: [
    ['sand', 0.2, 0.15, 0.3, 0.15, 3], ['sand', 0.45, 0.15, 0.5, 0.15, 3], ['sand', 0.7, 0.15, 0.75, 0.15, 3],
    ['gravel', 0.35, 0.1, 0.6, 0.1, 3], ['water', 0.1, 0.1, 0.25, 0.1, 3], ['water', 0.8, 0.1, 0.9, 0.1, 3],
    [null, 0, 0, 0, 0, 7],
  ],
  gravel: [
    ['water', 0.3, 0.5, 0.7, 0.5, 5], [null, 0, 0, 0, 0, 2],
    ['gravel', 0.45, 0.05, 0.55, 0.05, 4], [null, 0, 0, 0, 0, 6],
  ],
  // The heavy version: a 16 px brush, a deep pool across the floor, gravel for 8 s.
  heavy: [
    ['water', 0.15, 0.4, 0.85, 0.4, 8], [null, 0, 0, 0, 0, 2],
    ['gravel', 0.4, 0.05, 0.6, 0.05, 8], [null, 0, 0, 0, 0, 6],
  ],
};
const BRUSH = { heavy: '16' };

const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const log = [];
page.on('console', (m) => log.push(m.text()));
page.on('pageerror', (e) => log.push(`pageerror ${e.message}`));
await page.goto(url);
await page.waitForSelector('.pane canvas:not(.over)');
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'));
const mode = await page.evaluate(() => ({ isolated: self.crossOriginIsolated, build: document.getElementById('status').textContent }));
// The brush select is hidden behind the size slider; set it as the slider does.
if (BRUSH[plan]) await page.evaluate((v) => { const b = document.getElementById('brush'); b.value = v; b.dispatchEvent(new Event('change')); }, BRUSH[plan]);
const box = await page.locator('.pane canvas:not(.over)').boundingBox();
const at = (fx, fy) => [box.x + fx * box.width, box.y + fy * box.height];
const rows = [];
const t0 = Date.now();
const sample = async () => {
  const [label, status] = await page.evaluate(() => [document.getElementById('label').textContent, document.getElementById('status').textContent]);
  const num = (re, s) => Number((s.match(re) ?? [])[1]);
  rows.push({ wall: (Date.now() - t0) / 1000, sim: num(/t ([\d.]+) s/, label), particles: num(/(\d+) particles/, label), ms: num(/([\d.]+) ms\/tick/, label), rate: num(/sim\/real ([\d.]+)/, status) });
};
for (const [mat, x0, y0, x1, y1, s] of PLANS[plan]) {
  if (mat) {
    await page.locator('#palette button', { hasText: new RegExp(`^${mat}$`) }).click();
    await page.mouse.move(...at(x0, y0));
    await page.mouse.down();
  }
  for (let k = 0; k < s; k++) {
    const f = (k + 1) / s;
    if (mat) await page.mouse.move(...at(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f), { steps: 10 });
    await page.waitForTimeout(mat ? 900 : 1000);
    await sample();
  }
  if (mat) await page.mouse.up();
}
await browser.close();
console.log(`${plan}  ${url}  isolated ${mode.isolated}  ${mode.build}`);
console.log('wall_s\tsim_s\tparticles\tms_tick\tsim_real');
for (const r of rows) console.log(`${r.wall.toFixed(1)}\t${r.sim.toFixed(2)}\t${r.particles}\t${r.ms.toFixed(1)}\t${r.rate.toFixed(2)}`);
const ms = rows.map((r) => r.ms).filter(Number.isFinite);
const last = rows.at(-1);
console.log(`peak ${Math.max(...ms).toFixed(1)} ms/tick  mean ${(ms.reduce((a, b) => a + b, 0) / ms.length).toFixed(1)}  sim ${last.sim.toFixed(1)} s at ${last.wall.toFixed(1)} s wall`);
for (const l of log.filter((l) => /error|panic/i.test(l))) console.log(l);
