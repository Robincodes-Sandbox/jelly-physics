// Water poured into a drawn cup, every particle that goes put to a cause (#525). usage: lockf -k -t 1800 /tmp/liminal-chrome.lock node tools/cup-trial.mjs
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const b = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => b.close(), 90000);
try {
  const c = await b.newContext({ viewport: { width: 844, height: 390 }, hasTouch: true, isMobile: true, deviceScaleFactor: 1, ignoreHTTPSErrors: true }), p = await c.newPage(), cdp = await c.newCDPSession(p);
  p.on('pageerror', (e) => console.log('ERR', e.message));
  const T = (type, x, y) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y, id: 0 }] }), W = (ms) => p.waitForTimeout(ms);
  const tap = async (x, y) => { await T('touchStart', x, y); await W(60); await T('touchEnd'); };
  const path = async (pts, ms) => { await T('touchStart', ...pts[0]); const n = Math.round(ms / 30); for (let i = 1; i <= n; i++) { const f = i / n * (pts.length - 1), k = Math.min(pts.length - 2, Math.floor(f)), t = f - k; await T('touchMove', pts[k][0] + (pts[k + 1][0] - pts[k][0]) * t, pts[k][1] + (pts[k + 1][1] - pts[k][1]) * t); await W(30); } await T('touchEnd'); };
  await p.goto('https://pixel-game-4.projects.localhost/b/steady/');
  await p.waitForFunction(() => globalThis.jpFront?.state().shown, null, { timeout: 30000 });
  for (const falls of [true, false]) {
    await tap(819, 355); await W(900);
    await tap(34, 290); await tap(770, 226); await W(300); await p.locator(`#settle [data-falls="${falls ? 1 : 0}"]`).tap(); await W(300);
    await path([[250, 200], [300, 320], [500, 320], [550, 200]], 2000); await W(1500);
    await tap(34, 97); await tap(770, 162); await W(300);
    // np: live water; made: particles ever made; depth: departed through the pour's open front and back; last seen place.
    await p.evaluate(() => { const v = jpDebug.view(); globalThis.rec = []; let last = 0, prev = null;
      globalThis.tm = setInterval(() => { v.sense(); const q = v.copy(), n = {}; let bad = 0, out = 0; for (let i = 0; i < q.length; i += 5) { n[q[i + 4]] = (n[q[i + 4]] || 0) + 1; if (!Number.isFinite(q[i] + q[i + 1])) bad++; else if (q[i] < 0 || q[i] > 400 || q[i + 1] > 224) out++; }
        const d = {}; for (let m = 0; m < 64; m++) { const k = v.depth_outflow(m); if (k) d[m] = k; }
        rec.push({ t: v.ticks(), np: v.particles(), made: v.spawned?.(), n, d, bad, over: out }); }, 100); });
    await T('touchStart', 400, 150); await W(2500); await T('touchEnd'); await W(6000);
    const r = await p.evaluate(() => { clearInterval(tm); return rec; });
    console.log(falls ? 'Falls' : 'Stays put'); r.forEach((x, i) => { if (i % 8 == 0 || i == r.length - 1) console.log(JSON.stringify(x)); });
  }
} finally { clearTimeout(stop); await b.close(); }
