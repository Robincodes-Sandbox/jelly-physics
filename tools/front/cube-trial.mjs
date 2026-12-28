// What moves the lava cube: water poured beside it, water poured on it, and Push dragged across it, at the size of a
// phone. GPU, bounded. node tools/front/cube-trial.mjs [url]
import { createRequire } from 'node:module';
const { chromium, devices } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/?setup=@chamber';
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped at 100 s'); browser.close(); }, 100000);
try {
  const page = await (await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, ignoreHTTPSErrors: true, reducedMotion: 'reduce' })).newPage();
  page.on('pageerror', (e) => console.log('page error', e.message));
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().scene === '@chamber', null, { timeout: 30000 });
  await page.waitForTimeout(4000);
  const r = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; });
  const mid = () => page.evaluate(() => { const o = [...jpDebug.view().gelatin_outlines()], s = [...jpDebug.view().gelatin_state()]; return { state: s.slice(0, 8).map((v) => +v.toFixed(2)), w: jpDebug.view().width?.() ?? null, n: o.length }; });
  const run = async (what, pick, size, path, ms) => {
    await page.evaluate((s) => jpFront.size(s), size); await page.locator(pick).first().click({ timeout: 3000 });
    const a = await mid();
    await page.mouse.move(r.x + r.w * path[0][0], r.y + r.h * path[0][1]); await page.mouse.down();
    for (const [x, y] of path.slice(1)) await page.mouse.move(r.x + r.w * x, r.y + r.h * y, { steps: 15 });
    await page.waitForTimeout(ms); const during = await mid(); await page.mouse.up(); await page.waitForTimeout(1500); const b = await mid();
    console.log(what, '\n  before', JSON.stringify(a), '\n  during', JSON.stringify(during), '\n  after ', JSON.stringify(b));
    if (await page.locator('#front [data-act=push][aria-pressed=true]').count()) await page.locator('#front [data-act=push]').click();
    await page.screenshot({ path: `/tmp/jelly2/cube-${what.replace(/\W+/g, '-')}.png` });
  };
  const water = '#shelf button:has-text("Water")', push = '#front [data-act=push]';
  await run('water left size 12', water, 12, [[0.15, 0.4]], 5000);
  await run('water left size 40', water, 40, [[0.2, 0.4]], 5000);
  await run('water on it size 40', water, 40, [[0.5, 0.4]], 4000);
  await run('push across in water', push, 12, [[0.05, 0.9], [0.95, 0.9], [0.05, 0.9], [0.95, 0.9]], 200);
  await run('push from beside it', push, 12, [[0.2, 0.92], [0.45, 0.92], [0.7, 0.92]], 1500);
} finally { clearTimeout(stop); await browser.close(); }
