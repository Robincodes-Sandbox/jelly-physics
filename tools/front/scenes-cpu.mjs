// Without WebGPU: the opening scene, every scene's picture, Clear, and Undo of a pour, a drawing, a scene and a clear, running and paused.
// node tools/front/scenes-cpu.mjs <folder> [url] [phone|desktop|side]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/?gpu=0', size = 'phone'] = process.argv.slice(2);
const [width, height] = { phone: [390, 844], desktop: [1440, 900], side: [844, 390] }[size], touch = size !== 'desktop';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] }), stop = setTimeout(() => browser.close(), 100000);
let bad = 0;
const ok = (what, pass, saw) => { if (!pass) bad++; console.log(pass ? 'ok  ' : 'FAIL', what, saw === undefined ? '' : JSON.stringify(saw)); };
try {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, ignoreHTTPSErrors: true }), page = await ctx.newPage();
  page.on('pageerror', (e) => ok('no script error', false, e.message));
  await page.goto(url);
  const open = () => page.waitForFunction(() => globalThis.jpFront?.state().empty && !document.getElementById('app-loading'), null, { timeout: 30000 });
  const st = () => page.evaluate(() => jpFront.state());
  // Each canvas pixel's rough colour, to tell two worlds apart: the share that differs.
  const look = () => page.evaluate(() => { const c = document.querySelector('.pane canvas'); return [...c.getContext('2d').getImageData(0, 0, c.width, c.height).data].filter((_, i) => i % 4 === 0); });
  const differ = (a, b) => +(a.filter((v, i) => Math.abs(v - b[i]) > 24).length / a.length).toFixed(4);
  const wait = (ms) => page.waitForTimeout(ms), snap = (n) => page.screenshot({ path: `${out}/${size}-${n}.png` });
  const act = (a) => page.locator(`#front [data-act="${a}"]`).click();
  const press = async (x, y, ms, dx = 0) => { const b = await page.locator('.pane canvas').first().boundingBox(); await page.mouse.move(b.x + x * b.width, b.y + y * b.height); await page.mouse.down(); await page.mouse.move(b.x + (x + dx) * b.width, b.y + y * b.height, { steps: 12 }); await wait(ms); await page.mouse.up(); await wait(120); };
  await open(); await wait(250); await snap('opening');
  const s0 = await st();
  ok('opens on Twin falls with water in hand', s0.scene === '@spillway' && s0.hand === 'water', [s0.scene, s0.hand, await page.locator('#task').textContent()]);
  ok('Undo has nothing yet', await page.locator('#front [data-act=undo]').isDisabled());
  await wait(4000); await snap('opening-settled');
  const settled = await look();
  // A press sets a paused world going, so what was there at the press is known to the pixel.
  const pause = async (on) => { if (await page.evaluate(() => /pause/i.test(document.getElementById('front-pause').textContent)) === on) await page.locator('#front-pause').click(); await wait(150); };
  const round = async (what, change, least) => {
    await pause(true); const was = await look(), scene = (await st()).scene;
    await change(); await wait(300); await pause(true);
    const now = await look(), d = differ(was, now); await snap(what);
    await act('undo'); await wait(200);
    const left = differ(was, await look());
    ok(`${what} changes the world, and Undo while paused puts it back`, d > least && left === 0 && (await st()).scene === scene, [d, left, (await st()).scene]);
  };
  await round('pour', () => press(0.5, 0.2, 900), 0.005);
  await act('draw'); await round('drawing', () => press(0.3, 0.25, 50, 0.3), 0.005);
  await act('erase'); await round('erasing', () => press(0.3, 0.7, 50, 0.3), 0.005);
  await round('clear', () => act('clear'), 0.1);
  await act('clear'); await wait(200); const bare = await look();
  ok('nothing is left in a cleared box', (await st()).scene === null, (await st()).scene);
  await pause(false);
  const shown = await page.locator('#more [data-scene]:visible').evaluateAll((l) => l.map((a) => a.dataset.scene));
  ok('four scene pictures', shown.length === 4, shown);
  for (const id of shown) {
    await page.locator(`#more [data-scene="${id}"]`).click(); await wait(700); await snap(`${id.slice(1)}-start`); await wait(2500);
    const s = await st(); await snap(id.slice(1));
    ok(`${id} is laid`, s.scene === id && differ(bare, await look()) > 0.03, [s.hand, await page.locator('#task').textContent(), differ(bare, await look())]);
  }
  await act('undo'); await wait(200); ok('Undo goes back to the scene before', (await st()).scene === shown.at(-2), (await st()).scene);
  await page.goto(`${url}${url.includes('?') ? '&' : '?'}setup=@mill`); await open(); await wait(200);
  ok('a link to a scene this can\'t run opens the first one', (await st()).scene === '@spillway', (await st()).scene);
} finally { clearTimeout(stop); await browser.close(); }
console.log(bad ? `${bad} FAILED` : 'all passed'); process.exitCode = bad ? 1 : 0;
