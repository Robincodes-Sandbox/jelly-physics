// Stills of a deep snow pile before and after it squishes under its own weight (ADR 0096, pixel-game-4#180): a block
// of snow 100 px wide and 200 px (3 m) tall placed at rest on the sandbox floor while paused, shot eight ticks in, once it has all spawned, then
// after `wait` seconds running. Run against the branch and against master to set the two side by side. The numbers
// are the cases' (data/cases/32-compaction.toml); these are for the look.
// node tools/compaction-stills.mjs <url> <out prefix> [wait seconds]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, prefix, wait = '10'] = process.argv.slice(2);
if (!url || !prefix) { console.log('node tools/compaction-stills.mjs <url> <out prefix> [wait s]'); process.exit(2); }
const SNOW = 10;
const BLOCK = [154, 4, 254, 204];
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  page.on('pageerror', (e) => { ok = false; console.log(`pageerror ${e.message}`); });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => !!globalThis.jpDebug?.view(), null, { timeout: 30000 });
  await page.waitForTimeout(1000);
  await page.keyboard.press('Space');
  await page.evaluate(([m, b]) => globalThis.jpDebug.view().paint(m, ...b), [SNOW, BLOCK]);
  // The paint spawns a few thousand particles a tick, so the 20 000 of the block take about five: step eight.
  for (let i = 0; i < 8; i++) { await page.keyboard.press('.'); await page.waitForTimeout(150); }
  await page.waitForTimeout(500);
  await canvas.screenshot({ path: `${prefix}-before.png` });
  console.log(`${prefix}-before.png  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
  await page.keyboard.press('Space');
  await page.waitForTimeout(Number(wait) * 1000);
  await canvas.screenshot({ path: `${prefix}-after.png` });
  console.log(`${prefix}-after.png  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
} catch (e) {
  ok = false;
  console.log(`error ${e.message}`);
} finally {
  await browser.close();
}
process.exit(ok ? 0 : 1);
