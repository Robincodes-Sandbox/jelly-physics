// What Clear and a new scene leave behind: smoke after a spark, and water cleared while paused. Counts the toy's
// pixels that differ from a world cleared with nothing burnt. GPU, bounded. node tools/front/clear-trial.mjs [url] [picture folder]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/', out = process.argv[3] ?? '/tmp/jelly2';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped at 100 s'); browser.close(); }, 100000);
try {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 }, ignoreHTTPSErrors: true, reducedMotion: 'reduce' })).newPage();
  page.on('pageerror', (e) => console.log('page error', e.message));
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().shown && jpFront.state().empty > 0, null, { timeout: 30000 });
  const r = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width, height: b.height }; });
  const clip = { x: r.x + r.width * 0.05, y: r.y + r.height * 0.2, width: r.width * 0.9, height: r.height * 0.55 };
  const wait = (ms) => page.waitForTimeout(ms), pick = (s) => page.locator(s).first().click({ timeout: 3000 });
  const at = (x, y) => [r.x + r.width * x, r.y + r.height * y];
  const hold = async (x0, x1, y, ms) => { await page.mouse.move(...at(x0, y)); await page.mouse.down(); await page.mouse.move(...at(x1, y), { steps: 12 }); await wait(ms); await page.mouse.up(); await page.mouse.move(5, 5); };
  let empty = null;
  const look = async (what, base = empty) => {
    await wait(150);
    const png = (await page.screenshot({ clip, path: `${out}/clear-${what.replace(/\W+/g, '-')}.png` })).toString('base64');
    const n = base && await page.evaluate(async ([a, b]) => {
      const px = async (s) => { const i = await createImageBitmap(await (await fetch(`data:image/png;base64,${s}`)).blob()); const c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); return c.getImageData(0, 0, i.width, i.height).data; };
      const p = await px(a), q = await px(b); let n = 0;
      for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - q[i]) + Math.abs(p[i + 1] - q[i + 1]) + Math.abs(p[i + 2] - q[i + 2]) > 12) n++;
      return n;
    }, [base, png]);
    console.log(what.padEnd(34), 'pixels unlike empty', n, 'particles', await page.evaluate(() => jpDebug.view().particles()));
    return png;
  };
  const burn = async () => { await pick('#shelf [data-pick=gunpowder]'); await hold(0.35, 0.65, 0.7, 500); await wait(900); await pick('[data-act=spark]'); await hold(0.4, 0.6, 0.9, 300); await wait(700); };
  await pick('[data-act=clear]'); await wait(600); empty = await look('empty');
  await look('empty again');
  await burn(); await look('burnt'); await pick('[data-act=clear]'); await wait(250); await look('burnt then clear');
  await wait(800); await look('a second later');
  await burn(); await look('burnt again');
  await page.evaluate(() => scrollTo(0, 0)); await pick('#front-scenes'); await wait(900); await pick('[data-scene="@spillway"]'); await wait(1500);
  await page.screenshot({ path: `${out}/clear-new-scene.png` });
  await pick('[data-act=clear]'); await wait(300);
  await pick('#shelf [data-pick=water]'); await hold(0.3, 0.7, 0.4, 900); await pick('#front-pause'); await wait(200);
  const before = await page.evaluate(() => jpDebug.view().particles());
  await pick('[data-act=clear]'); await wait(300); await page.mouse.move(5, 5);
  const left = await page.screenshot({ clip, path: `${out}/clear-paused.png` });
  console.log('paused, water cleared: particles', before, 'to', await page.evaluate(() => jpDebug.view().particles()), 'still paused', await page.evaluate(() => jpDebug.pad().paused), 'picture bytes', left.length);
} finally { clearTimeout(stop); await browser.close(); }
