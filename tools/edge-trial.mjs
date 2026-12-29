// The page at bad moments (pixel-game-4#515): the window resized while matter flies, the tab hidden and brought back,
// Pause and Play, a slowed processor, Clear and Undo in a hurry, a long idle. After each: errors, whether time still runs, matter held.
// GPU, one page, stops itself. node tools/edge-trial.mjs [url] [idle seconds] [first,second material]
// Water and sand together lose particles honestly, as grains soak water up: judge the count on one material alone.
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/steady/', idle = Number(process.argv[3] ?? 20), [first, second = first] = (process.argv[4] ?? 'water').split(',');
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped at', 125 + idle, 's'); browser.close(); }, (125 + idle) * 1000);
let bad = 0;
try {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 }, ignoreHTTPSErrors: true, reducedMotion: 'reduce' })).newPage(), cdp = await page.context().newCDPSession(page);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().shown && jpFront.state().empty > 0, null, { timeout: 30000 });
  const wait = (ms) => page.waitForTimeout(ms);
  const pick = (s) => page.locator(s).first().click({ timeout: 3000 }).catch(() => console.log('  not clickable', s));
  const box = () => page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; });
  const pour = async (what, x, ms) => { await pick(`#shelf [data-pick=${what}]`); const r = await box(); await page.mouse.move(r[0] + r[2] * x, r[1] + r[3] * 0.3); await page.mouse.down(); await wait(ms); await page.mouse.up(); };
  const now = () => page.evaluate(() => { const v = jpDebug.view(); return { t: v.seconds(), n: v.particles(), steps: jpFront.state().undo.steps, held: document.getElementById('pause').getAttribute('aria-pressed') }; });
  const say = async (what, keep) => {
    const a = await now(); await wait(1000); const b = await now(), ran = b.t - a.t;
    const ok = !errors.length && ran > 0.02 && Number.isFinite(b.n) && (keep === undefined || Math.abs(b.n - keep) <= 2);
    if (!ok) bad++;
    console.log(ok ? 'ok   ' : 'WRONG', what.padEnd(38), 'particles', b.n, keep === undefined ? '' : `(${keep} before)`, 'ran', ran.toFixed(2), 's in 1 s', 'steps', b.steps, 'pressed', b.held, errors.splice(0).join(' | '));
    return b.n;
  };
  // A fresh pour spreads out of the plane for its first seconds (ADR 0140), so its count is taken after that.
  const settled = async (what) => { await say(what); await wait(4000); return (await now()).n; };
  await pick('[data-act=clear]'); await wait(600);
  await pour(first, 0.3, 900); await pour(second, 0.6, 900); await wait(400);
  let n = await settled('poured');
  for (const [w, h] of [[900, 700], [1500, 900], [500, 800], [1280, 800]]) { await page.setViewportSize({ width: w, height: h }); await wait(150); }
  await wait(500); await say('four resizes in motion');
  await pour(second, 0.5, 600); n = await settled('poured after the resizes');
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange')); });
  await wait(3000);
  await page.evaluate(() => { delete document.hidden; document.dispatchEvent(new Event('visibilitychange')); });
  await say('hidden for 3 s and back', n);
  const flip = () => page.locator('#front-pause').click({ timeout: 3000 }).catch(() => console.log('  not clickable pause'));
  await pour(second, 0.45, 300); await flip(); await wait(300);
  const p0 = await now(); await wait(4000); const p1 = await now(), still = Math.abs(p1.t - p0.t) < 1e-6 && p1.n === p0.n;
  if (!still) bad++;
  console.log(still ? 'ok   ' : 'WRONG', 'paused in mid pour for 4 s', 'time', p0.t.toFixed(2), 'to', p1.t.toFixed(2), 'particles', p0.n, 'to', p1.n);
  await flip(); n = await settled('played again');
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 6 });
  await wait(2500); await say('processor slowed 6 times', n);
  await pour(first, 0.4, 700); n = await settled('poured while slowed');
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 }); await wait(1500);
  await say('full speed again', n);
  for (let k = 0; k < 4; k++) { await pour(k % 2 ? second : first, 0.25 + 0.15 * k, 120); await pick('[data-act=undo]'); }
  await say('four pours each undone at once', n);
  await pour(first, 0.5, 500); await pick('[data-act=clear]'); await say('cleared as it falls', 0);
  await pick('[data-act=undo]'); await say('Clear undone');
  n = (await now()).n; await wait(idle * 1000); await say(`left alone ${idle} s`, n);
  console.log(bad ? `${bad} WRONG` : 'all ok');
} finally { clearTimeout(stop); await browser.close(); }
