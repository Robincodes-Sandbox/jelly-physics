// Stills of sand melted under the heat tool and cooling into glass (pixel-game-4#135): pours sand, holds the warm tool on
// the heap, and shoots the canvas every few seconds while it is held and after. Writes <out dir>/melt-<n>.png and the
// shots stacked into <out dir>/melt-strip.png (needs ffmpeg).
// node tools/melt-strip.mjs <url> <out dir> [hold seconds] [rest seconds] [gap seconds]
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, dir, hold = '14', rest = '60', gap = '4'] = process.argv.slice(2);
if (!url || !dir) { console.log('node tools/melt-strip.mjs <url> <out dir> [hold s] [rest s] [gap s]'); process.exit(2); }
mkdirSync(dir, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const WHEEL = Number(process.env.WHEEL ?? 120);
const shots = [];
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const box = await canvas.boundingBox();
  const shot = async (label) => {
    const f = `${dir}/melt-${String(shots.length).padStart(2, '0')}.png`;
    await canvas.screenshot({ path: f });
    shots.push(f);
    console.log(`${f}  ${label}  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
  };
  await page.locator('#palette button', { hasText: /^sand$/ }).first().click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25);
  await page.mouse.down();
  await page.waitForTimeout(3500);
  await page.mouse.up();
  await page.waitForTimeout(4000);
  await shot('sand heap');
  await page.keyboard.press('h');
  await page.locator('#palette button', { hasText: /^warm$/ }).first().click().catch(() => {});
  await page.locator('button', { hasText: /^warm$/ }).first().click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.93);
  for (let k = 0; k < 6; k++) await page.mouse.wheel(0, -WHEEL);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5 + 2, box.y + box.height * 0.93);
  for (let t = 0; t < Number(hold); t += Number(gap)) { await page.waitForTimeout(Number(gap) * 1000); await shot(`warm ${t + Number(gap)} s`); }
  await page.mouse.up();
  for (let t = 0; t < Number(rest); t += Number(gap) * 3) { await page.waitForTimeout(Number(gap) * 3000); await shot(`released ${t + Number(gap) * 3} s`); }
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
await browser.close();
if (shots.length) {
  const ins = shots.flatMap((f) => ['-i', f]);
  const each = shots.map((_, i) => `[${i}]pad=iw:ih+4:0:0:white[s${i}]`).join(';');
  execFileSync('ffmpeg', ['-loglevel', 'error', '-y', ...ins, '-filter_complex', `${each};${shots.map((_, i) => `[s${i}]`).join('')}vstack=${shots.length}`, `${dir}/melt-strip.png`]);
}
process.exit(ok ? 0 : 1);
