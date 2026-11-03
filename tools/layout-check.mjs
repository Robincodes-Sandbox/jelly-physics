// The viewer's layout at three desktop screens and a phone both ways up, from the page's own measurements: no
// scrollbars, the canvas inside the viewport and no taller than its cap, on an ultrawide screen the column centred,
// and on the phone (touch, phone.js) the tools beside or under the canvas without covering it. Writes a screenshot of
// each to target/layout/ and is non-zero when a check fails.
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
for (const [w, h, touch] of [[1920, 1080], [2560, 1080], [1366, 768], [390, 844, true], [844, 390, true]]) {
  const page = await browser.newPage({ viewport: { width: w, height: h }, ignoreHTTPSErrors: true, ...(touch ? { isMobile: true, hasTouch: true, deviceScaleFactor: 3 } : {}) });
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
      phone: document.body.classList.contains('phone'),
      toolsBox: [r(tools).left, r(tools).top, r(tools).right, r(tools).bottom].map(Math.round),
      tiles: document.querySelectorAll('#palette button').length,
      shapes: !!document.getElementById('shapes'),
      scn: !!document.querySelector('header #scn .drop-btn'),
      bar: [...document.querySelectorAll('header > *')].every((e) => { const b = r(e), hb = r(e.parentElement); return !b.width || (b.left >= hb.left - 1 && b.right <= hb.right + 1); }),
    };
  });
  const fails = [];
  if (m.scrollW > m.innerW || m.scrollH > m.innerH) fails.push(`page scrolls ${m.scrollW}x${m.scrollH}`);
  if (!!touch !== m.phone) fails.push(`phone layout ${m.phone ? 'on' : 'off'}`);
  if (!touch && m.toolsScroll > 0) fails.push(`tools overflow by ${m.toolsScroll}px`);
  const [tl, tt, tr, tb] = m.toolsBox, [cl, ct, cr, cb] = m.canvas;
  if (touch && tl < cr && cl < tr && tt < cb && ct < tb) fails.push('tools cover the canvas');
  if (touch && Math.min(cr - cl, cb - ct) < 150) fails.push(`canvas only ${cr - cl}x${cb - ct}`);
  if (m.tiles < 17) fails.push(`${m.tiles} material tiles`);
  if (m.shapes) fails.push('the brush shape buttons are back (#68: every brush is round)');
  if (!m.scn) fails.push('no scenario picker in the top bar');
  if (!m.bar) fails.push('the top bar overflows');
  if (m.canvas[0] < 0 || m.canvas[1] < 0 || m.canvas[2] > m.innerW || m.canvas[3] > m.innerH) fails.push('canvas outside the viewport');
  if (m.canvasH > MAX_H) fails.push(`canvas ${m.canvasH}px tall`);
  if (!touch && m.footer > m.innerH) fails.push('footer below the fold');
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
