// The box's own first picture at its own pixels, for the page to show while the engine loads (front.css, `settling`).
// node tools/front/still.mjs <folder> [url]. Writes phone.webp, desktop.webp and side.webp; they go in front.css as data URIs.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/?gpu=0'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] }), stop = setTimeout(() => browser.close(), 80000);
try {
  for (const [name, width, height, touch] of [['phone', 390, 844, true], ['desktop', 1440, 900, false], ['side', 844, 390, true]]) {
    const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, ignoreHTTPSErrors: true }), page = await ctx.newPage();
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpFront?.state().scene && !document.getElementById('app-loading'), null, { timeout: 30000 });
    await page.waitForTimeout(80);
    const [px, data] = await page.evaluate(() => { const c = document.querySelector('.pane canvas'); return [`${c.width} x ${c.height}`, c.toDataURL('image/webp', 0.8)]; });
    const file = Buffer.from(data.split(',')[1], 'base64');
    writeFileSync(`${out}/${name}.webp`, file); console.log(name, px, `${(file.length / 1024).toFixed(1)} KB`);
    await ctx.close();
  }
} finally { clearTimeout(stop); await browser.close(); }
