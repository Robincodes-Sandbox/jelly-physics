// Objects drawn on the GPU path (ADR 0041), in headless Chromium: the cases that went wrong, each read back ten times a
// second from the status line (the fastest thing moving, particle or body, and the guard's word if it paused).
// node tools/body-probe.mjs [url] [--shots dir] [--trace file]
// With --trace, every frame's bodies and pushes (`GpuView::body_trace`) go to the file, and the frames around the first
// body past 15 m/s are printed.
// Cases: a plank onto a thin puddle (it was thrown at 84 m/s), a small piece, a plank floating in a pool, a pour onto
// it, and a plank drawn in place.
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const flag = (k) => { const i = args.indexOf(k); return i < 0 ? null : args.splice(i, 2)[1]; };
const shots = flag('--shots');
const trace = flag('--trace');
const url = args[0] ?? 'https://pixel-game-4.projects.localhost/';

// The new headless mode on Metal; the old one has only SwiftShader, and the viewer then falls back to the CPU path.
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const log = [];
page.on('console', (m) => log.push(m.text()));
page.on('pageerror', (e) => log.push(`pageerror ${e.message}`));
await page.goto(url);
await page.waitForSelector('.pane canvas:not(.over)');
await page.waitForFunction(() => /fps/.test(document.getElementById('status').textContent));
const first = await page.evaluate(() => document.getElementById('status').textContent);
if (!/ webgpu /.test(first) || /not webgpu/.test(first)) {
  console.log(`not on the GPU path: ${first}`);
  process.exit(1);
}
await page.evaluate(() => { window.gaps = []; let last = performance.now(); const f = (t) => { if (t - last > 100) window.gaps.push([Math.round(performance.now()), Math.round(t - last)]); last = t; requestAnimationFrame(f); }; requestAnimationFrame(f); });
// Every frame: the time, ticks, fastest particle, fastest body and the bodies' trace.
await page.evaluate(() => {
  window.series = [];
  const f = () => {
    const v = jpDebug.view();
    if (v) window.series.push([Math.round(performance.now()), v.ticks(), v.vmax(), v.body_speed(), v.body_trace()]);
    requestAnimationFrame(f);
  };
  requestAnimationFrame(f);
});
const box = await page.locator('.pane canvas:not(.over)').boundingBox();
const at = (fx, fy) => [box.x + fx * box.width, box.y + fy * box.height];
const status = () => page.evaluate(() => document.getElementById('status').textContent);
const pick = (mat) => page.locator('#palette button', { hasText: new RegExp(`^${mat}$`) }).click();

const rows = [];
let shot = 0;
// The fastest matter and body ten times a second, and the guard's word, for `s` seconds under `name`.
async function watch(name, s) {
  let matter = 0, body = 0, paused = '';
  for (let k = 0; k < s * 10; k++) {
    await page.waitForTimeout(100);
    const [m, b, st] = await page.evaluate(() => [jpDebug.view().vmax(), jpDebug.view().body_speed(), document.getElementById('status').textContent]);
    matter = Math.max(matter, m);
    body = Math.max(body, b);
    paused ||= (st.match(/paused: [^ ]+( [^ ]+)*? (ms|m\/s)/) ?? [''])[0];
  }
  rows.push({ name, matter, body, paused });
  if (shots) await page.screenshot({ path: `${shots}/body-${shot++}-${name}.png`, clip: box });
}
async function drag(x0, y0, x1, y1, s) {
  await page.mouse.move(...at(x0, y0));
  await page.mouse.down();
  await page.mouse.move(...at(x1, y1), { steps: Math.max(2, Math.round(s * 10)) });
  await page.waitForTimeout(s * 1000);
  await page.mouse.up();
}

// A thin puddle across the floor.
await page.click('#m-drop');
await pick('water');
await page.selectOption('#brush', '16');
await drag(0.1, 0.9, 0.9, 0.9, 1.5);
await watch('puddle', 2);
// A plank onto it from high up.
await page.click('#m-draw');
await page.click('#s-square');
await pick('wood');
await drag(0.35, 0.25, 0.6, 0.25, 0.3);
await watch('plank-on-puddle', 3);
// A small piece.
await page.selectOption('#brush', '4');
await drag(0.7, 0.2, 0.71, 0.2, 0.1);
await watch('small-piece', 3);
// A pool, a plank into it, a pour onto the plank.
await page.click('#m-drop');
await pick('water');
await page.selectOption('#brush', '64');
await drag(0.1, 0.5, 0.9, 0.5, 6);
await watch('pool', 3);
await page.click('#m-draw');
await pick('wood');
await page.selectOption('#brush', '16');
await drag(0.2, 0.2, 0.4, 0.2, 0.3);
await watch('plank-in-pool', 4);
await page.click('#m-drop');
await pick('water');
await drag(0.3, 0.1, 0.3, 0.1, 2);
await watch('pour-on-plank', 4);
// In place: stays where drawn.
await page.click('#m-draw');
await pick('wood');
await page.check('#inplace');
await drag(0.6, 0.3, 0.8, 0.3, 0.3);
await watch('in-place', 2);

console.log('gaps', JSON.stringify(await page.evaluate(() => window.gaps)));
if (trace) {
  const series = await page.evaluate(() => window.series);
  const fs = await import('node:fs');
  fs.writeFileSync(trace, series.map(([t, k, v, b, tr]) => `frame ${t} tick ${k} vmax ${v.toFixed(2)} body ${b.toFixed(2)}\n${tr}`).join(''));
  const at = series.findIndex((r) => r[3] > 15);
  if (at >= 0) for (const [t, k, v, b, tr] of series.slice(Math.max(0, at - 12), at + 3)) console.log(`frame ${t} tick ${k} vmax ${v.toFixed(2)} body ${b.toFixed(2)}\n${tr}`);
}
await browser.close();
console.log('case\tmatter_m_s\tbody_m_s\tguard');
for (const r of rows) console.log(`${r.name}\t${r.matter.toFixed(2)}\t${r.body.toFixed(2)}\t${r.paused || '-'}`);
for (const l of log.filter((l) => /error|panic|failed/i.test(l))) console.log(l);
