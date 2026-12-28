// Can each scene's task be done? On a phone: a picture as it stands, a picture after doing nothing for as long as the
// task takes, and one after doing it. For the lava cube, several ways. GPU, bounded.
// node tools/front/task-trial.mjs [url] [picture folder] [--only=mill,cube]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/', out = process.argv[3] ?? '/tmp/jelly2/tasks';
const only = process.argv.find((a) => a.startsWith('--only='))?.slice(7).split(',');
mkdirSync(out, { recursive: true });
const POUR = 3500;
const jobs = [
  ['rotors', '@rotors', [['[data-pick=water]', [[0.25, 0.3]]]]], ['falls', '@spillway', [['[data-pick=water]', [[0.5, 0.3]]]]],
  ['mill', '@mill', [['[data-pick=sand]', [[0.35, 0.3]]]]], ['pegs', '@pegs', [['[data-pick=sand]', [[0.5, 0.15]]]]],
  ['lagoon', '@lagoon', [['[data-pick=water]', [[0.12, 0.3]]]]], ['levels', '@levels', [['[data-pick=water]', [[0.2, 0.15]]]]],
  ['platforms', '@platforms', [['[data-pick=gravel]', [[0.5, 0.2]]]]],
  ['cube erase', '@chamber', [['[data-act=erase]', [[0.3, 0.9], [0.7, 0.9]]]]],
  ['cube gravel', '@chamber', [['[data-pick=gravel]', [[0.3, 0.3], [0.7, 0.3], [0.5, 0.3]]]]],
  ['cube blob', '@chamber', [['[data-pick=blob]', [[0.5, 0.2]]]]],
];
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped at 115 s'); browser.close(); }, 115000);
try {
  const page = await (await browser.newContext({ viewport: { width: 390, height: 844 }, ignoreHTTPSErrors: true, reducedMotion: 'reduce' })).newPage();
  page.on('pageerror', (e) => console.log('page error', e.message));
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().empty > 0, null, { timeout: 30000 });
  const r = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; });
  const at = ([x, y]) => [r.x + r.w * x, r.y + r.h * y], file = (n) => `${out}/${n.replace(/\W+/g, '-')}.png`;
  const cubes = () => page.evaluate(() => [...jpDebug.view().gelatin_state()].slice(0, 6).map((v) => +v.toFixed(1)));
  for (const [name, scene, steps] of jobs) {
    if (only && !only.some((o) => name.startsWith(o))) continue;
    try {
      await page.evaluate((s) => { jpFront.load(s); jpFront.size(16); }, scene);
      await page.waitForTimeout(1500); await page.screenshot({ path: file(`${name} 1 start`) });
      if (!name.startsWith('cube')) { await page.waitForTimeout(POUR); await page.screenshot({ path: file(`${name} 2 left alone`) }); }
      const before = await cubes();
      for (const [pick, path] of steps) {
        await page.locator(`#front ${pick}`).first().click({ timeout: 3000 });
        await page.mouse.move(...at(path[0])); await page.mouse.down();
        for (const p of path.slice(1)) await page.mouse.move(...at(p), { steps: 25 });
        await page.waitForTimeout(path.length === 2 ? 300 : name === 'cube blob' ? 80 : POUR); await page.mouse.up();
        await page.waitForTimeout(500); await page.screenshot({ path: file(`${name} 3 done`) });
        if (name.startsWith('cube')) { await page.waitForTimeout(2000); await page.screenshot({ path: file(`${name} 4 later`) }); }
      }
      console.log(name, 'cubes', JSON.stringify(before), JSON.stringify(await cubes()));
    } catch (e) { console.log(name, 'slip', e.message.split('\n')[0]); }
    if (await page.locator('#front [data-act=erase][aria-pressed=true]').count()) await page.locator('#front [data-act=erase]').click();
  }
} finally { clearTimeout(stop); await browser.close(); }
