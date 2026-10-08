// A still of the viewer's canvas in headless Chromium on Metal, for judging the look: loads the page, waits, and
// writes the canvas as a PNG. With `pour`, holds the drop tool with water at the canvas's upper middle meanwhile.
// node tools/still.mjs <url> <seconds> <out.png> [pour]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, secs, out, pour] = process.argv.slice(2);
if (!url || !out) { console.log('node tools/still.mjs <url> <seconds> <out.png> [pour]'); process.exit(2); }
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  if (pour) {
    const box = await canvas.boundingBox();
    await page.locator('#palette button', { hasText: /^water$/ }).click();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
    await page.mouse.down();
  }
  await page.waitForTimeout(Number(secs ?? 2) * 1000);
  if (pour) await page.mouse.up();
  await canvas.screenshot({ path: out });
  console.log(`${out}  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
await browser.close();
process.exit(ok ? 0 : 1);
