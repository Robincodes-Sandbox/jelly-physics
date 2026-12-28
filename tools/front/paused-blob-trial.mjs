// Is a blob placed while paused seen at once, and taken away by one Undo? And does Spark say what it lights?
// GPU, bounded. node tools/front/paused-blob-trial.mjs [url] [picture folder]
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
  const note = () => page.evaluate(() => { const s = document.getElementById('settle'); return s.hidden ? null : [...s.querySelectorAll('span')].map((e) => e.textContent).join(': '); });
  let empty;
  const look = async (what) => {
    await wait(300);
    const png = (await page.screenshot({ clip, path: `${out}/paused-${what.replace(/\W+/g, '-')}.png` })).toString('base64');
    empty ??= png;
    const n = await page.evaluate(async ([a, b]) => {
      const px = async (s) => { const i = await createImageBitmap(await (await fetch(`data:image/png;base64,${s}`)).blob()); const c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); return c.getImageData(0, 0, i.width, i.height).data; };
      const p = await px(a), q = await px(b); let n = 0;
      for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - q[i]) + Math.abs(p[i + 1] - q[i + 1]) + Math.abs(p[i + 2] - q[i + 2]) > 12) n++;
      return n;
    }, [empty, png]);
    console.log(what.padEnd(26), 'pixels changed', n, 'blobs', await page.evaluate(() => jpDebug.view().entities_active()), 'paused', await page.evaluate(() => jpDebug.pad().paused), 'note', await note());
  };
  const tap = async (x, y) => { await page.mouse.move(...at(x, y)); await page.mouse.down(); await wait(60); await page.mouse.up(); await page.mouse.move(5, 5); };
  await wait(3500); await pick('#front [data-act=clear]'); await wait(800);
  await pick('#front-pause'); await look('paused empty');
  await pick('#shelf [data-pick=blob]'); await tap(0.5, 0.4); await look('blob placed');
  await tap(0.3, 0.4); await look('second blob');
  await pick('#front [data-act=undo]'); await look('one undo');
  await pick('#front [data-act=undo]'); await look('two undos');
  await pick('#front-pause'); await wait(5200); await pick('#front [data-act=spark]'); await look('spark chosen');
  await wait(5200); await look('spark later'); await tap(0.5, 0.7); await look('spark pressed');
} finally { clearTimeout(stop); await browser.close(); }
