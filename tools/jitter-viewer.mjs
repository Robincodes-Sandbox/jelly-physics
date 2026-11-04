// Stability of settled matter in the real viewer (pixel-game-4#140): the page's own hose pours a pile for POUR s,
// it settles for SETTLE s, then a short tap drops the same material on the pile's middle for DROP s and AFTER s more
// are recorded. Every frame the page's rAF hook (run right after the viewer's own draw, so the canvas still holds
// the frame) compares the canvas with the last one and records, over the pile's interior (the pile at the end of the
// settle, eroded by ERODE px), the share of pixels that changed, the same by distance ring from the drop, and the
// engine's own numbers (GpuView.take_motion: particles, asleep, moving shares, speed percentiles).
// node tools/jitter-viewer.mjs [url] [material ...]   env: POUR (5) SETTLE (20) DROP (0.5) AFTER (20) ERODE (6)
//   HZ (cap requestAnimationFrame at this rate, e.g. 60; headless runs about 240)  OUT (/tmp/jitterv) SAVE (a still of the settled pile and the frame list for the strip, 0/1)
// Wait for the GPU first (the gpuwait function of the working notes); this process's name is in its pattern.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const url = args[0]?.startsWith('http') ? args.shift() : 'https://pixel-game-4.projects.localhost/b/stability/';
const mats = args.length ? args : ['sand'];
const { POUR = '5', SETTLE = '20', DROP = '0.5', AFTER = '20', ERODE = '6', OUT = '/tmp/jitterv', SAVE = '0', TAP = '', SHOTS = '0', HZ = '' } = process.env;
const key = { sand: 'Digit2' };

// In the page: wraps requestAnimationFrame so `sample` runs after each viewer callback.
function install() {
  const st = globalThis.jv = { on: false, region: null, rec: [], prev: null, ring: null, ox: 0, oy: 0, w: 0, h: 0, pre: null, last: null, mark: '' };
  const cv = document.createElement('canvas');
  const g = cv.getContext('2d', { willReadFrequently: true });
  const find = () => document.querySelector('.pane canvas:not(.over)');
  const grab = () => {
    const c = find();
    if (!c) return null;
    if (cv.width !== c.width || cv.height !== c.height) { cv.width = c.width; cv.height = c.height; st.prev = null; }
    g.drawImage(c, 0, 0);
    return g.getImageData(0, 0, cv.width, cv.height);
  };
  st.grab = grab;
  st.setRegion = (erode, ox, oy) => {
    const c = grab();
    const { width: w, height: h } = c;
    const a = c.data, b = st.pre.data;
    const m = new Uint8Array(w * h);
    for (let i = 0; i < w * h; i++) {
      const d = Math.abs(a[4 * i] - b[4 * i]) + Math.abs(a[4 * i + 1] - b[4 * i + 1]) + Math.abs(a[4 * i + 2] - b[4 * i + 2]);
      m[i] = d > 60 ? 1 : 0;
    }
    // Erode by a box of `erode` px, two passes (rows then columns), to leave the pile's interior.
    const rowsPass = (src, dst, horizontal) => {
      const n = horizontal ? w : h, o = horizontal ? h : w;
      for (let q = 0; q < o; q++) for (let p = 0; p < n; p++) {
        let ok = 1;
        for (let k = -erode; k <= erode && ok; k++) {
          const pp = p + k;
          if (pp < 0 || pp >= n || !src[horizontal ? q * w + pp : pp * w + q]) ok = 0;
        }
        dst[horizontal ? q * w + p : p * w + q] = ok;
      }
    };
    const t = new Uint8Array(w * h), e = new Uint8Array(w * h);
    rowsPass(m, t, true); rowsPass(t, e, false);
    st.region = e; st.pile = m; st.w = w; st.h = h; st.ox = ox; st.oy = oy;
    st.ring = new Uint16Array(w * h);
    let area = 0, top = h, left = w, right = 0;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const i = y * w + x;
      if (m[i]) { top = Math.min(top, y); left = Math.min(left, x); right = Math.max(right, x); }
      if (e[i]) { area++; st.ring[i] = Math.min(65535, Math.floor(Math.hypot(x - ox, y - oy) / 10)); }
    }
    st.ringArea = new Array(80).fill(0);
    for (let i = 0; i < w * h; i++) if (e[i]) st.ringArea[Math.min(79, st.ring[i])]++;
    st.prev = null;
    return { area, top, left, right, w, h, pileArea: m.reduce((s, v) => s + v, 0) };
  };
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => raf((t) => {
    cb(t);
    if (!st.on) return;
    const v = globalThis.jpDebug;
    const view = v?.view?.();
    if (!view) return;
    let motion = '';
    try { motion = v.motion() || ''; if (view && !st.asked) { st.asked = v.askMotion(); } if (motion) st.asked = false; } catch { /* the copy is not ready */ }
    if (motion) st.last = motion;
    const r = { t: Math.round(t * 10) / 10, tick: view.ticks(), sim: view.seconds(), sub: view.substeps(), mark: st.mark, motion };
    if (st.region) {
      const c = grab();
      const d = c.data, p = st.prev?.data;
      if (p) {
        let changed = 0, big = 0;
        const rings = new Uint32Array(80);
        const { region: re, ring } = st;
        for (let i = 0; i < re.length; i++) {
          if (!re[i]) continue;
          const j = 4 * i;
          const diff = Math.abs(d[j] - p[j]) + Math.abs(d[j + 1] - p[j + 1]) + Math.abs(d[j + 2] - p[j + 2]);
          if (diff) { changed++; rings[Math.min(79, ring[i])]++; if (diff > 24) big++; }
        }
        r.changed = changed; r.big = big; r.rings = Array.from(rings);
      }
      st.prev = c;
    }
    st.rec.push(r);
  });
}

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let ok = true;
for (const mat of mats) {
  const gpu0 = /[?&]gpu=0/.test(url);
  const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => console.log(`pageerror ${e.message}`));
  if (HZ) await page.addInitScript((hz) => {
    const raf = window.requestAnimationFrame.bind(window); const period = 1000 / hz; let next = 0;
    window.requestAnimationFrame = (cb) => raf((t) => {
      next = Math.max(next + period, t - period / 2);
      const wait = Math.max(0, next - performance.now());
      return setTimeout(() => cb(performance.now()), wait);
    });
  }, Number(HZ));
  await page.addInitScript(install);
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  console.log(`== ${mat}  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
  await page.locator('#palette button', { hasText: new RegExp(`^${mat}$`) }).click();
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();
  const cw = await page.evaluate(() => ({ cw: document.querySelector('.pane canvas:not(.over)').width, ch: document.querySelector('.pane canvas:not(.over)').height }));
  const sx = cw.cw / box.width;
  const px = box.x + box.width * 0.5, py = box.y + box.height * 0.2;
  // The empty scene, for the pile's mask.
  const clip = { x: box.x + box.width * 0.15, y: box.y + box.height * 0.3, width: Math.floor(box.width * 0.7), height: Math.floor(box.height * 0.7) };
  const pre = await page.screenshot({ clip, type: 'png' });
  await page.evaluate(() => { globalThis.jv.on = true; });
  // SHOTS=1: real page.screenshot frames of the canvas (as fast as Playwright gives them) instead of the page's own pixel compare.
  const shots = [];
  let tag = 'pour';
  const hold = async (sec) => {
    if (SHOTS !== '1') { await sleep(sec * 1000); return; }
    const end = Date.now() + sec * 1000;
    while (Date.now() < end) {
      const png = await page.screenshot({ clip, type: 'png' });
      const sim = await page.evaluate(() => globalThis.jpDebug.view()?.seconds() ?? Number((document.getElementById('label').textContent.match(/t ([\d.]+) s/) ?? [])[1]));
      shots.push({ tag, ms: Date.now(), sim, png });
    }
  };
  const mark = (m) => { tag = m; return page.evaluate((m) => { globalThis.jv.mark = m; }, m); };
  await mark('pour');
  await page.mouse.move(px, py);
  await page.mouse.down();
  await hold(Number(POUR));
  await page.mouse.up();
  await mark('settle');
  // Settle: the region is set at the settle's end, so up to then only the engine's numbers and the frame list are kept.
  await hold(Number(SETTLE));
  // The pile's extent from real screenshots (the page's drawImage of a WebGPU canvas can come back empty): the empty scene against now.
  const nowShot = await page.screenshot({ clip, type: 'png' });
  const ext = await page.evaluate(async ([a, b]) => {
    const load = async (x) => { const bm = await createImageBitmap(await (await fetch(`data:image/png;base64,${x}`)).blob()); const c = new OffscreenCanvas(bm.width, bm.height); const g = c.getContext('2d'); g.drawImage(bm, 0, 0); return g.getImageData(0, 0, bm.width, bm.height); };
    const [p, q] = [await load(a), await load(b)];
    let top = p.height, left = p.width, right = 0, n = 0;
    for (let y = 0; y < p.height; y++) for (let x = 0; x < p.width; x++) {
      const i = 4 * (y * p.width + x);
      if (Math.abs(p.data[i] - q.data[i]) + Math.abs(p.data[i + 1] - q.data[i + 1]) + Math.abs(p.data[i + 2] - q.data[i + 2]) > 60) { n++; top = Math.min(top, y); left = Math.min(left, x); right = Math.max(right, x); }
    }
    return { top, left, right, n };
  }, [pre.toString('base64'), nowShot.toString('base64')]);
  const reg = { top: clip.y - box.y + ext.top, left: clip.x - box.x + ext.left, right: clip.x - box.x + ext.right, n: ext.n };
  console.log(`   pile ${JSON.stringify(reg)} (canvas ${cw.cw} x ${cw.ch}, ${sx.toFixed(2)} canvas px per css px)`);
  if (SAVE === '1') await page.screenshot({ path: join(OUT, `${mat}-settled.png`) });
  // Drop on the middle, above the pile's top there.
  const topCss = box.y + reg.top / sx;
  const cxCss = box.x + ((reg.left + reg.right) / 2) / sx;
  const tapY = TAP ? Number(TAP) : Math.max(box.y + 10, topCss - 40);
  await mark('drop');
  await page.mouse.move(cxCss, tapY);
  await page.mouse.down();
  await hold(Number(DROP));
  await page.mouse.up();
  await mark('after');
  await hold(Number(AFTER));
  if (SHOTS === '1') {
    const d = join(OUT, `shots-${mat}${gpu0 ? '-cpu' : ''}`);
    mkdirSync(d, { recursive: true });
    shots.forEach((f, i) => writeFileSync(join(d, `${String(i).padStart(5, '0')}.png`), f.png));
    writeFileSync(join(d, 'frames.json'), JSON.stringify({ clip, sx, reg, tap: [cxCss, tapY, topCss], frames: shots.map(({ tag, ms, sim }) => ({ tag, ms, sim })) }));
    console.log(`   ${shots.length} screenshots -> ${d}`);
  }
  const dump = await page.evaluate(() => ({ rec: globalThis.jv.rec, ringArea: globalThis.jv.ringArea }));
  writeFileSync(join(OUT, `${mat}${gpu0 ? '-cpu' : ''}.json`), JSON.stringify({ url, mat, reg, tap: [cxCss, tapY, topCss], ...dump }));
  console.log(`   ${dump.rec.length} frames -> ${join(OUT, mat + '.json')}`);
  await ctx.close();
}
await browser.close();
process.exit(ok ? 0 : 1);
