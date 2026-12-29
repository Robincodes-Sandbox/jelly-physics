// Frame times without WebGPU with the processor slowed, from recorded frames (pixel-game-4#523).
// node tools/front/slow-frames.mjs <out.json> [slow] [url] [WxH]. A phone, 390x844, unless told. Three parts of 4 s: moving (from the start), rest (after 9 s),
// pouring (a finger held). For each: frames a second, middle and worst 5% gap in ms, pictures drawn a second, and the
// page's own step and draw times; then the wait from a touch to the first changed picture, six taps.
// The slowdown reaches the page's own thread and not its workers, so with threads the step reads low; ?threads=1 has none.
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, slow = '6', url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/?gpu=0', size = '390x844'] = process.argv.slice(2);
const [width, height] = size.split('x').map(Number);
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] });
const stop = setTimeout(() => browser.close(), 90000), all = {};
try {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: true, isMobile: width < 900, deviceScaleFactor: width < 900 ? 3 : 1, ignoreHTTPSErrors: true });
  const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
  await page.addInitScript(() => {
    const t = globalThis.jpTimes = { gaps: [], puts: [], touch: null, waits: [] };
    const put = CanvasRenderingContext2D.prototype.putImageData;
    CanvasRenderingContext2D.prototype.putImageData = function (...a) {
      put.apply(this, a);
      if (!this.canvas.closest?.('.pane')) return;
      const now = performance.now(); t.puts.push(now);
      if (t.touch) { t.waits.push(now - t.touch); t.touch = null; }
    };
    let was = 0; const go = (n) => { if (was) t.gaps.push([n, n - was]); was = n; requestAnimationFrame(go); }; requestAnimationFrame(go);
    addEventListener('pointerdown', (e) => { t.touch = e.timeStamp; }, true);
  });
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront && !document.getElementById('app-loading'), null, { timeout: 40000 });
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: Number(slow) });
  const part = async (name, ms) => {
    const r = await page.evaluate(async (ms) => {
      const from = performance.now(); await new Promise((r) => setTimeout(r, ms)); const to = performance.now();
      const g = jpTimes.gaps.filter(([t]) => t > from).map(([, d]) => d).sort((a, b) => a - b), at = (q) => +g[Math.min(g.length - 1, Math.floor(q * g.length))].toFixed(1);
      return { frames: +(g.length / (to - from) * 1000).toFixed(1), mid: at(0.5), worst5: at(0.95), pictures: +(jpTimes.puts.filter((t) => t > from).length / (to - from) * 1000).toFixed(1), says: document.getElementById('status').textContent.replace(/.*sim/, 'sim') };
    }, ms);
    all[name] = r; console.log(name, JSON.stringify(r));
  };
  const touch = (type, x, y) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  await part('moving', 4000);
  await page.waitForTimeout(9000);
  await part('rest', 4000);
  await touch('touchStart', width * 0.4, height * 0.35); await page.waitForTimeout(500);
  await part('pouring', 4000);
  await touch('touchEnd'); await page.waitForTimeout(1500);
  await page.evaluate(() => { jpTimes.waits.length = 0; });
  for (let i = 0; i < 6; i++) { await touch('touchStart', width * (0.25 + 0.08 * i), height * 0.35); await page.waitForTimeout(90); await touch('touchEnd'); await page.waitForTimeout(430); }
  all.touch = await page.evaluate(() => jpTimes.waits.map(Math.round)); console.log('touch to picture, ms', all.touch.join(' '));
  await page.screenshot({ path: out.replace(/json$/, 'png') });
} finally { clearTimeout(stop); await browser.close(); }
writeFileSync(out, JSON.stringify(all));
