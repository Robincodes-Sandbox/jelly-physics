// Full and Light on the public page (front/quality.js): what each kind of visit opens with, that Light still pours and
// hoses, and that a device too slow for Full gets Light before the opening is shown, then remembers it.
// node tools/front/quality-trial.mjs <folder> [url] [slow]   Uses the graphics chip; stops itself at 110 s.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [O, U = 'https://pixel-game-4.projects.localhost/b/sandbox-front/'] = process.argv.slice(2); mkdirSync(O, { recursive: true });
const b = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('110 s, stopping'); b.close(); }, 110000);
let bad = 0;
const ok = (n, pass, seen) => { if (!pass) bad++; console.log(pass ? 'ok  ' : 'FAIL', n, JSON.stringify(seen)); };
const DESK = [1440, 900, false], PHONE = [390, 844, true];
async function visit([width, height, touch], query, name, { slow = 0, ctx = null, use = false } = {}) {
  const c = ctx ?? await b.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true });
  const p = await c.newPage(), errors = []; p.on('pageerror', (e) => errors.push(e.message));
  // A slow machine: `slow` ms more for every frame. Slowing the processor alone left the solver at full speed.
  if (slow) await p.addInitScript((ms) => { const raf = requestAnimationFrame; let last = 0; globalThis.requestAnimationFrame = (f) => raf((t) => { if (t !== last) { last = t; const end = performance.now() + ms; while (performance.now() < end); } f(t); }); }, slow);
  await p.goto(U + query);
  // Every level seen from the first frame to the reveal, and whether the box changed after it was shown.
  await p.waitForFunction(() => globalThis.jpFront?.state().shown, null, { timeout: 40000 });
  const s = await p.evaluate(() => { const s = jpFront.state(); return { ...s.quality, world: s.world, gpu: !!jpDebug.view().set_hose, kept: localStorage.getItem('jp-quality') }; });
  await p.waitForTimeout(600); await p.screenshot({ path: `${O}/${name}.png` });
  let n = null;
  if (use) {
    const r = await p.locator('.pane canvas').first().boundingBox(), n0 = await p.evaluate(() => jpDebug.view().particles());
    if (touch) { const cdp = await c.newCDPSession(p), pt = [{ x: r.x + r.width / 2, y: r.y + r.height * 0.3 }]; await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: pt }); await p.waitForTimeout(2000); await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); } else { await p.mouse.move(r.x + r.width / 2, r.y + r.height * 0.3); await p.mouse.down(); await p.waitForTimeout(2000); await p.mouse.up(); }
    n = [n0, await p.evaluate(() => jpDebug.view().particles())]; await p.waitForTimeout(500); await p.screenshot({ path: `${O}/${name}-poured.png` });
  }
  await p.close(); if (!ctx && !slow) await c.close();
  return { s, n, errors, c };
}
const only = process.argv[4];
try {
  let v;
  if (only !== 'slow') {
  v = await visit(PHONE, '', 'phone-first', { use: true });
  ok('a phone starts Light and pours', v.s.level === 'light' && v.s.gpu && v.n[1] > v.n[0] && !v.errors.length, [v.s, v.n, v.errors]);
  const small = v.s.world[0] * v.s.world[1];
  v = await visit(PHONE, '?quality=full', 'phone-full', { use: true });
  ok('?quality=full on a phone', v.s.level === 'full' && v.s.world[0] * v.s.world[1] > small * 1.6 && !v.s.kept, [v.s, v.n, v.errors]);
  v = await visit(DESK, '', 'desktop-first');
  ok('this desktop stays Full', v.s.level === 'full' && !v.errors.length, [v.s, v.errors]);
  v = await visit(DESK, '?quality=light', 'desktop-light', { use: true });
  ok('?quality=light on a desktop', v.s.level === 'light' && v.n[1] > v.n[0] && !v.s.kept, [v.s, v.n, v.errors]);
  }
  v = await visit(DESK, '', 'desktop-slow', { slow: 100 });
  ok('a slow desktop opens Light', v.s.level === 'light' && v.s.why.startsWith('opening'), [v.s, v.errors]);
  const w = await visit(DESK, '', 'desktop-again', { ctx: v.c });
  ok('and is Light the next time', w.s.level === 'light' && w.s.why === 'remembered', [w.s, w.errors]);
  await v.c.close();
} catch (e) { bad++; console.log('FAIL', e.message.split('\n')[0]); } finally { clearTimeout(stop); await b.close(); }
console.log(bad ? `${bad} FAILED` : 'all passed'); process.exitCode = bad ? 1 : 0;
