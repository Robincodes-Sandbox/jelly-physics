// The viewer's layout at three desktop screens and a phone both ways up, from the page's own measurements. On a desktop
// (pixel-game-4#231): no scrollbars, the canvas centred and as large as fits the window (at least 88 % of it one way,
// the whole-pixel rule), the margin canvas covering the rest, the materials window two thirds of the window's height
// and scrolling inside itself, every floating window inside the viewport and clear of the others, and each window's
// middle its own (no click there reaches the canvas). On the phone (touch, phone.js) the tools beside or under the
// canvas without covering it. Prints what it measures, writes a screenshot of each to target/layout/ and is non-zero
// when a check fails.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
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
    const box = (el) => { const b = r(el); return [b.left, b.top, b.right, b.bottom].map(Math.round); };
    const c = r(document.querySelector('.pane canvas:not(.over)'));
    const se = document.scrollingElement;
    const tools = document.getElementById('tools'), pal = document.getElementById('palette'), mat = document.getElementById('mat-win');
    const shown = (el) => el && getComputedStyle(el).display !== 'none' && r(el).width > 0;
    const wins = [...document.querySelectorAll('.win'), document.querySelector('footer'), ...document.querySelectorAll('header > :not(.gap)')].filter(shown);
    const name = (el) => el.id || el.className || el.tagName.toLowerCase();
    // A window's middle is its own: what the page puts under that point is inside it.
    const own = wins.filter((e) => e.matches('.win, footer')).map((e) => { const b = r(e); const at = document.elementFromPoint(b.left + b.width / 2, b.top + Math.min(b.height / 2, 10)); return [name(e), !!at && e.contains(at)]; });
    const overlaps = [];
    for (let i = 0; i < wins.length; i++) for (let j = i + 1; j < wins.length; j++) {
      const a = r(wins[i]), b = r(wins[j]);
      if (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1) overlaps.push(`${name(wins[i])}/${name(wins[j])}`);
    }
    const mg = document.querySelector('#margin canvas');
    // The materials window, or on a phone (where it is no box) the list itself.
    const pw = shown(mat) ? mat : pal;
    return {
      scrollW: se.scrollWidth, scrollH: se.scrollHeight, innerW: innerWidth, innerH: innerHeight,
      canvas: [c.left, c.top, c.right, c.bottom].map(Math.round), canvasW: Math.round(c.width), canvasH: Math.round(c.height),
      fill: Math.max(c.width / innerWidth, c.height / innerHeight),
      centre: [Math.round(c.left - (innerWidth - c.right)), Math.round(c.top - (innerHeight - c.bottom))],
      margin: mg && document.getElementById('margin').isConnected ? box(mg) : null,
      phone: document.body.classList.contains('phone'),
      toolsBox: box(tools), toolWinScroll: document.getElementById('tool-win').scrollHeight - document.getElementById('tool-win').clientHeight,
      palette: { h: Math.round(r(pw).height), ratio: r(pw).height / innerHeight, scrolls: getComputedStyle(pal).overflowY, over: pal.scrollHeight - pal.clientHeight, folded: mat.classList.contains('folded') },
      outside: wins.filter((e) => { const b = r(e); return b.left < -1 || b.top < -1 || b.right > innerWidth + 1 || b.bottom > innerHeight + 1; }).map(name),
      overlaps, own,
      tiles: document.querySelectorAll('#palette button').length,
      shapes: !!document.getElementById('shapes'),
      scn: !!document.querySelector('header #scn .drop-btn'),
      bar: [...document.querySelectorAll('header > *')].every((e) => { const b = r(e), hb = r(e.parentElement); return !b.width || (b.left >= hb.left - 1 && b.right <= hb.right + 1); }),
    };
  });
  const fails = [];
  if (m.scrollW > m.innerW || m.scrollH > m.innerH) fails.push(`page scrolls ${m.scrollW}x${m.scrollH}`);
  if (!!touch !== m.phone) fails.push(`phone layout ${m.phone ? 'on' : 'off'}`);
  const [tl, tt, tr, tb] = m.toolsBox, [cl, ct, cr, cb] = m.canvas;
  if (touch && tl < cr && cl < tr && tt < cb && ct < tb) fails.push('tools cover the canvas');
  if (touch && Math.min(cr - cl, cb - ct) < 150) fails.push(`canvas only ${cr - cl}x${cb - ct}`);
  if (m.tiles < 17) fails.push(`${m.tiles} material tiles`);
  if (m.shapes) fails.push('the brush shape buttons are back (#68: every brush is round)');
  if (!m.scn) fails.push('no scenario picker in the top bar');
  if (!m.bar) fails.push('the top bar overflows');
  if (m.canvas[0] < 0 || m.canvas[1] < 0 || m.canvas[2] > m.innerW || m.canvas[3] > m.innerH) fails.push('canvas outside the viewport');
  if (!touch) {
    if (m.fill < 0.88) fails.push(`canvas fills only ${(m.fill * 100).toFixed(1)} % of the window`);
    if (Math.abs(m.centre[0]) > 1 || Math.abs(m.centre[1]) > 1) fails.push(`canvas off centre ${m.centre.join(',')}`);
    const g = m.margin;
    if (!g || g[0] > 0 || g[1] > 0 || g[2] < m.innerW || g[3] < m.innerH) fails.push(`margin ${g ? g.join(',') : 'missing'} does not cover the window`);
    if (!m.palette.folded && Math.abs(m.palette.ratio - 2 / 3) > 0.01) fails.push(`materials window ${(m.palette.ratio * 100).toFixed(1)} % of the window's height`);
    if (m.palette.scrolls !== 'auto') fails.push(`materials list overflow-y ${m.palette.scrolls}`);
    if (m.toolWinScroll > 0) fails.push(`tool window overflows by ${m.toolWinScroll}px`);
    if (m.outside.length) fails.push(`outside the viewport: ${m.outside.join(' ')}`);
    if (m.overlaps.length) fails.push(`windows overlap: ${m.overlaps.join(' ')}`);
    for (const [n, mine] of m.own) if (!mine) fails.push(`the middle of ${n} is not its own`);
  } else if (m.margin) fails.push('margin drawn on a phone');
  fails.push(...errors.map((e) => `pageerror ${e}`));
  const shot = `${out}${w}x${h}.png`;
  await page.screenshot({ path: shot });
  console.log(`${w}x${h}  canvas ${m.canvas.join(',')} ${m.canvasW}x${m.canvasH} fill ${(m.fill * 100).toFixed(1)} % off-centre ${m.centre.join(',')}  margin ${m.margin ? m.margin.join(',') : 'none'}  materials ${m.palette.h}px = ${(m.palette.ratio * 100).toFixed(1)} % of ${m.innerH}, overflow-y ${m.palette.scrolls}, ${m.palette.over}px to scroll  ${fails.length ? 'FAIL ' + fails.join('; ') : 'ok'}  ${shot}`);
  if (fails.length) ok = false;
  await page.close();
}
await browser.close();
process.exit(ok ? 0 : 1);
