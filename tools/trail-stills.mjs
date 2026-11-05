// A launcher grenade in flight, stills at intervals from the shot (pixel-game-4#185), and the smoke's darkest and
// widest pixel in each: the trail's opacity as drawn, read from the pixels against the first frame's.
// node tools/trail-stills.mjs <url> <out-prefix> [below=-30] [frames=8] [every_ms=350]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const [url, prefix, belowArg = '-30', framesArg = '8', everyArg = '350'] = process.argv.slice(2);
if (!url || !prefix) { console.log('node tools/trail-stills.mjs <url> <out-prefix> [below] [frames] [every_ms]'); process.exit(2); }
const below = Number(belowArg), frames = Number(framesArg), every = Number(everyArg);
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const box = await canvas.boundingBox();
  await page.keyboard.press('KeyX');
  await page.keyboard.press('Digit5');
  const want = 90 - below;
  const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
  let key = 'ArrowLeft', last = await now();
  for (let i = 0; i < 80 && Math.abs(want - last) > 1; i++) {
    await page.keyboard.press(key);
    const d = await now();
    if (Math.abs(want - d) > Math.abs(want - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
    last = d;
  }
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.6);
  const clip = { x: box.x, y: box.y + box.height * 0.1, width: box.width * 0.7, height: box.height * 0.65 };
  await page.screenshot({ path: `${prefix}-0.png`, clip });
  await page.mouse.down();
  await page.waitForTimeout(80);
  await page.mouse.up();
  for (let f = 1; f <= frames; f++) {
    await page.waitForTimeout(every);
    await page.screenshot({ path: `${prefix}-${f}.png`, clip });
  }
  console.log('saved', prefix, 'aim', last);
} finally {
  await browser.close();
}
