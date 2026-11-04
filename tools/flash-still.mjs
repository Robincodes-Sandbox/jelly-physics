// The muzzle flash and tracer last two or three frames, so a screenshot after the click misses them. This reads the
// overlay canvas (where guns.js draws them) in each animation frame after one shot and saves the frames that have
// anything drawn, scaled up, on the page's dark. node tools/flash-still.mjs <url> <out-prefix> [gun] [aim] [x] [y]
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const [url, out, gun = 'rifle', aim = '75', fx = '0.3', fy = '0.78'] = process.argv.slice(2);
if (!url || !out) { console.log('node tools/flash-still.mjs <url> <out-prefix> [gun] [aim] [x] [y]'); process.exit(2); }
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
await page.goto(url);
const canvas = page.locator('.pane canvas:not(.over)');
await canvas.waitFor({ timeout: 15000 });
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
const box = await canvas.boundingBox();
await page.keyboard.press('KeyX');
await page.keyboard.press({ rifle: 'Digit1', pistol: 'Digit2', shotgun: 'Digit3' }[gun]);
const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
let key = 'ArrowLeft', last = await now();
for (let i = 0; i < 80 && Math.abs(Number(aim) - last) > 1; i++) {
  await page.keyboard.press(key);
  const d = await now();
  if (Math.abs(Number(aim) - d) > Math.abs(Number(aim) - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
  last = d;
}
await page.evaluate(() => {
  const c = document.querySelector('.pane canvas.gunlay');
  globalThis.__frames = [];
  const grab = () => {
    const g = c.getContext('2d');
    const d = g.getImageData(0, 0, c.width, c.height).data;
    let n = 0, x0 = 1e9, y0 = 1e9, x1 = -1, y1 = -1;
    for (let i = 3, p = 0; i < d.length; i += 4, p++) if (d[i] > 8) { n++; const x = p % c.width, y = (p / c.width) | 0; x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y); }
    globalThis.__frames.push({ t: performance.now(), n, bbox: [x0, y0, x1, y1], url: n ? c.toDataURL() : null, w: c.width, h: c.height });
    if (globalThis.__frames.length < 60) requestAnimationFrame(grab);
  };
  requestAnimationFrame(grab);
});
await page.mouse.move(box.x + box.width * Number(fx), box.y + box.height * Number(fy));
await page.mouse.down(); await page.waitForTimeout(40); await page.mouse.up();
await page.waitForTimeout(700);
const frames = await page.evaluate(() => globalThis.__frames);
await browser.close();
let k = 0;
const t0 = frames[0].t;
const base = Math.min(...frames.slice(1).map((f) => f.n));
for (const f of frames) {
  console.log(`frame +${Math.round(f.t - t0)} ms  drawn px ${f.n}  bbox ${f.bbox.join(',')}`);
  if (f.url && f.n > 0 && k < 8) writeFileSync(`${out}-${k++}.png`, Buffer.from(f.url.split(',')[1], 'base64'));
}
