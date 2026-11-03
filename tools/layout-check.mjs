// The viewer's layout at three screens, from the page's own measurements: no scrollbars, the canvas inside the
// viewport and no taller than its cap, and on an ultrawide screen the column centred. Writes a screenshot of each to
// target/layout/ and is non-zero when a check fails.
// node tools/layout-check.mjs [url]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const MAX_H = 960;
const out = new URL('../target/layout/', import.meta.url).pathname;
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
for (const [w, h] of [[1920, 1080], [2560, 1080], [1366, 768]]) {
  const page = await browser.newPage({ viewport: { width: w, height: h }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForTimeout(800);
  const m = await page.evaluate(() => {
    const r = (el) => el.getBoundingClientRect();
    const c = r(document.querySelector('.pane canvas:not(.over)'));
    const app = r(document.getElementById('app'));
    const se = document.scrollingElement;
    const tools = document.getElementById('tools');
    return {
      scrollW: se.scrollWidth, scrollH: se.scrollHeight, innerW: innerWidth, innerH: innerHeight,
      toolsScroll: tools.scrollHeight - tools.clientHeight,
      canvas: [c.left, c.top, c.right, c.bottom].map(Math.round), canvasH: Math.round(c.height),
      app: [Math.round(app.left), Math.round(innerWidth - app.right)],
      footer: Math.round(r(document.querySelector('footer')).bottom),
    };
  });
  const fails = [];
  if (m.scrollW > m.innerW || m.scrollH > m.innerH) fails.push(`page scrolls ${m.scrollW}x${m.scrollH}`);
  if (m.toolsScroll > 0) fails.push(`tools overflow by ${m.toolsScroll}px`);
  if (m.canvas[0] < 0 || m.canvas[1] < 0 || m.canvas[2] > m.innerW || m.canvas[3] > m.innerH) fails.push('canvas outside the viewport');
  if (m.canvasH > MAX_H) fails.push(`canvas ${m.canvasH}px tall`);
  if (m.footer > m.innerH) fails.push('footer below the fold');
  if (Math.abs(m.app[0] - m.app[1]) > 1) fails.push(`column off centre ${m.app[0]} | ${m.app[1]}`);
  fails.push(...errors.map((e) => `pageerror ${e}`));
  const shot = `${out}${w}x${h}.png`;
  await page.screenshot({ path: shot });
  console.log(`${w}x${h}  canvas ${m.canvas.join(',')} (${m.canvasH}px)  margins ${m.app.join(' | ')}  ${fails.length ? 'FAIL ' + fails.join('; ') : 'ok'}  ${shot}`);
  if (fails.length) ok = false;
  await page.close();
}
await browser.close();
process.exit(ok ? 0 : 1);
