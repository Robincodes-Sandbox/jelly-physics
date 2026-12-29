// Opening stills at three sizes, and the notes and Size handle on a sideways phone: node last.mjs [url] [folder]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const O = process.argv[3] ?? '/tmp/jelly2/last'; mkdirSync(O, { recursive: true });
const b = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('85 s, stopping'); b.close(); }, 85000);
try {
  for (const [name, w, h, touch] of [['1440', 1440, 900, false], ['390', 390, 844, true], ['sideways', 844, 390, true]]) {
    const c = await b.newContext({ viewport: { width: w, height: h }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true }), p = await c.newPage(), cdp = await c.newCDPSession(p);
    p.on('pageerror', (e) => console.log('ERROR', e.message));
    const W = (ms) => p.waitForTimeout(ms), shot = (k) => p.screenshot({ path: `${O}/${name}-${k}.png` });
    await p.goto(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/'); await p.waitForFunction(() => globalThis.jpFront?.state().shown, null, { timeout: 30000 }); await W(4000); await shot('opening');
    if (name !== 'sideways') { await c.close(); continue; }
    const r = await p.evaluate(() => { const q = document.querySelector('.pane canvas').getBoundingClientRect(); return [q.x, q.y, q.width, q.height]; });
    const at = (x, y) => ({ x: r[0] + r[2] * x, y: r[1] + r[3] * y }), T = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts });
    const path = async (pts, ms = 16) => { await T('touchStart', [pts[0]]); for (let i = 1; i < pts.length; i++) for (let k = 1; k <= 6; k++) { await T('touchMove', [{ x: pts[i - 1].x + (pts[i].x - pts[i - 1].x) * k / 6, y: pts[i - 1].y + (pts[i].y - pts[i - 1].y) * k / 6 }]); await W(ms); } await T('touchEnd', []); };
    const hold = async (q, ms) => { await T('touchStart', [q]); await W(ms); await T('touchEnd', []); };
    const tap = (s) => p.locator(s).first().tap({ timeout: 3000 });
    const note = () => p.evaluate(() => { const s = document.getElementById('settle'), q = s.getBoundingClientRect(), hit = [...document.querySelectorAll('#front button,#front h1,#front-top *')].filter((e) => e.checkVisibility() && !s.contains(e) && !e.contains(s)).filter((e) => { const z = e.getBoundingClientRect(); return z.left < q.right && z.right > q.left && z.top < q.bottom && z.bottom > q.top; }).map((e) => e.id || e.textContent.trim().slice(0, 20)); return s.hidden ? null : { at: [q.x, q.y, q.width, q.height].map(Math.round), inside: q.right <= innerWidth && q.bottom <= innerHeight, over: hit, says: s.innerText.replace(/\n/g, ' | ') }; });
    const size = () => p.evaluate(() => jpFront.state().size);
    await tap('[data-act=clear]'); await W(700); await shot('cleared-before');
    const z = await p.locator('#size-wedge').boundingBox(), y = z.y + z.height / 2, sizes = [await size()];
    for (const x of [z.x + z.width - 4, z.x + 6]) { await path([{ x: z.x + z.width / 2, y }, { x, y }]); await W(150); sizes.push(await size()); if (sizes.length === 2) await shot('size-big'); }
    await path([{ x: z.x + 6, y }, { x: z.x + z.width / 2, y }]); sizes.push(await size()); console.log('size: start, dragged right, left, back', sizes);
    for (const a of ['hose', 'push', 'spark', 'erase']) { await tap(`[data-act=${a}]`); await W(250); console.log(a, 'note', JSON.stringify(await note())); await shot(`note-${a}`); }
    await tap('[data-act=pour]'); await tap('#shelf [data-pick=wood]'); await W(250); console.log('draw note', JSON.stringify(await note())); await shot('note-draw');
    await path([at(.3, .7), at(.7, .7)], 40); await W(1500);
    await tap('[data-act=spark]'); await hold(at(.5, .93), 1500); await W(2500); await shot('burning');
    await tap('[data-act=clear]'); await W(400); await shot('cleared-after'); await W(1500); await shot('cleared-later');
    await c.close();
  }
} finally { clearTimeout(stop); await b.close(); }
