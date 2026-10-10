// Loads a viewer page in headless Chromium on Metal (WebGPU on), pours water for two seconds, and prints the build,
// the path it took, the status line, the label after the pour and any page errors. Non-zero when the page throws, the
// status never leaves loading or the time stands still.
// node tools/viewer-check.mjs [url]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
// The frame stepper (public/viewer/frames.js): pours, pauses, steps five ticks, steps back three, opens the row and
// its change view; prints what was kept and the row's ticks, saves pictures to target/frames-check/. Non-zero when a
// step does not move exactly one tick or the row's ticks skip more than a frame's two.
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
await page.goto(url);
await page.waitForFunction(() => /webgpu/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
const box = await page.locator('.pane canvas:not(.over)').first().boundingBox();
await page.mouse.move(box.x + box.width / 2, box.y + box.height / 3);
await page.mouse.down(); await page.waitForTimeout(1500); await page.mouse.up();
await page.waitForTimeout(300);
const tick = () => page.evaluate(() => globalThis.jpFrames.newest());
await page.keyboard.press(' ');
await page.waitForTimeout(300);
const t0 = await tick();
const steps = [];
for (let i = 0; i < 5; i++) { await page.keyboard.press('.'); await page.waitForTimeout(150); steps.push(await tick()); }
for (let i = 0; i < 3; i++) { await page.keyboard.press(','); await page.waitForTimeout(80); }
const back = await page.evaluate(() => globalThis.jpFrames.back());
const fs = await import('node:fs');
fs.mkdirSync('target/frames-check', { recursive: true });
await page.screenshot({ path: 'target/frames-check/back3.png' });
await page.keyboard.press('f'); await page.waitForTimeout(300);
const row = await page.evaluate(() => globalThis.jpFrames.row());
await page.screenshot({ path: 'target/frames-check/row.png' });
await page.keyboard.press('d'); await page.waitForTimeout(500);
await page.screenshot({ path: 'target/frames-check/row-change.png' });
const kept = await page.evaluate(() => globalThis.jpFrames.kept());
await browser.close();
const dts = steps.map((t, i) => +(t - (i ? steps[i - 1] : t0)).toFixed(4));
console.log(`paused at t ${t0}  steps ${dts.join(' ')}  kept ${kept}  back ${back}  row ${row?.join(' ')}`);
// Running, a frame draws after up to two ticks, so the row's ticks rise by one or two; stepped, by one.
const consecutive = row && row.every((t, i) => i === 0 || (t > row[i - 1] && t <= row[i - 1] + 2));
const bad = errors.length || !dts.every((d) => d === 1) || back !== 3 || !consecutive;
if (errors.length) console.log(`page errors: ${errors.join('; ')}`);
process.exit(bad ? 1 : 0);
