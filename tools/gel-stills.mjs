// Stills of the gels (ADR 0100) for judging the look: for each material, loads the viewer in headless Chromium on
// Metal, picks it on the palette, holds the drop tool at the canvas's upper middle, and writes the canvas mid-pour
// and once it has landed and lain a while.
// node tools/gel-stills.mjs <url> <out dir> [material ...]   (default jelly slime foam)
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, dir, ...names] = process.argv.slice(2);
if (!url || !dir) { console.log('node tools/gel-stills.mjs <url> <out dir> [material ...]'); process.exit(2); }
mkdirSync(dir, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
for (const name of names.length ? names : ['jelly', 'slime', 'foam']) {
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.goto(url);
    const canvas = page.locator('.pane canvas:not(.over)');
    await canvas.waitFor({ timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    const box = await canvas.boundingBox();
    await page.locator('#palette button', { hasText: new RegExp(`^${name}$`) }).click();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
    await page.mouse.down();
    await page.waitForTimeout(2500);
    await canvas.screenshot({ path: `${dir}/${name}-pour.png` });
    await page.waitForTimeout(1500);
    await page.mouse.up();
    await page.waitForTimeout(5000);
    await canvas.screenshot({ path: `${dir}/${name}-landed.png` });
    const status = await page.evaluate(() => document.getElementById('status').textContent);
    console.log(`${name}  ${dir}/${name}-pour.png ${dir}/${name}-landed.png  ${status}${errors.length ? '  ERRORS ' + errors.join('; ') : ''}`);
    if (errors.length) ok = false;
    await page.close();
  } catch (e) {
    console.log(`${name}  failed  ${e.message.split('\n')[0]}`);
    ok = false;
  }
}
await browser.close();
process.exit(ok ? 0 : 1);
