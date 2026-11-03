// The main thread while a stroke is held (pixel-game-4#66): the viewer in headless Chromium on Metal at a chosen
// quality, a long wide zigzag held across the box, and the cost measured from the page's own record: long tasks
// (PerformanceObserver), frames (requestAnimationFrame), and script and task time from CDP Performance.getMetrics,
// for a rest window, the stroke and the release. With --profile, the stroke's hottest functions from a CPU profile.
// node tools/stroke-perf.mjs [url] [--mode draw|drop|erase] [--material sand] [--brush 128] [--density 2]
//                             [--seconds 6] [--speed 1] [--throttle n] [--profile]   (add ?gpu=0 to the url for the CPU path)
// --speed scales how far the pointer travels each second (1: the box's width a second).
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const argv = process.argv.slice(2);
const opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : argv[i + 1]; };
const url = argv[0] && !argv[0].startsWith('--') ? argv[0] : 'https://pixel-game-4.projects.localhost/';
const mode = opt('mode', 'draw'), material = opt('material', 'sand'), brush = opt('brush', '128');
const density = opt('density', '2'), seconds = Number(opt('seconds', 6)), speed = Number(opt('speed', 1));
const profile = argv.includes('--profile');
// --throttle n slows this machine's CPU n times (CDP Emulation), to stand in for a slower one.
const throttle = Number(opt('throttle', 1));

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, ignoreHTTPSErrors: true });
await page.addInitScript(([density, mode, brush, material]) => {
  localStorage.setItem('jp.prefs', JSON.stringify({ v: 1, density, mode, brush, start: 'empty', shape: 'circle', picked: { [mode]: material } }));
  const rec = { long: [], frames: [] };
  globalThis.perfRec = rec;
  new PerformanceObserver((l) => { for (const e of l.getEntries()) rec.long.push([e.startTime, e.duration]); }).observe({ type: 'longtask', buffered: true });
  const raf = requestAnimationFrame.bind(globalThis);
  globalThis.requestAnimationFrame = (f) => raf((t) => { const a = performance.now(); f(t); rec.frames.push([t, performance.now() - a]); });
}, [density, mode, brush, material]);
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
const cdp = await page.context().newCDPSession(page);
await cdp.send('Performance.enable');
if (throttle > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: throttle });
const metrics = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));

await page.goto(url);
await page.waitForSelector('.pane canvas:not(.over)', { timeout: 20000 });
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
await page.waitForTimeout(3000);
const box = await page.locator('.pane canvas:not(.over)').boundingBox();
const info = await page.evaluate(() => ({ path: jpDebug.view() ? 'webgpu' : 'cpu', brush: document.getElementById('brush').value,
  mode: document.querySelector('#tools .modes .on')?.id, picked: document.getElementById('picked').textContent,
  label: document.getElementById('label').textContent, quality: document.querySelector('#res .now').textContent }));

// One window: what the page recorded between two marks.
async function window_(name, run) {
  const m0 = await metrics();
  const t0 = await page.evaluate(() => performance.now());
  await run();
  const t1 = await page.evaluate(() => performance.now());
  const m1 = await metrics();
  const r = await page.evaluate(([a, b]) => ({
    long: perfRec.long.filter(([s]) => s >= a && s < b),
    frames: perfRec.frames.filter(([s]) => s >= a && s < b),
  }), [t0, t1]);
  const s = (t1 - t0) / 1000, n = r.frames.length;
  const gaps = r.frames.slice(1).map((f, i) => f[0] - r.frames[i][0]).sort((a, b) => a - b);
  const row = {
    name, s: +s.toFixed(2), fps: +(n / s).toFixed(1),
    longPer2s: +(r.long.length * 2 / s).toFixed(1), longMsPer2s: +(r.long.reduce((a, [, d]) => a + d, 0) * 2 / s).toFixed(0),
    scriptMsPerFrame: +((m1.ScriptDuration - m0.ScriptDuration) * 1000 / Math.max(1, n)).toFixed(2),
    taskMsPerFrame: +((m1.TaskDuration - m0.TaskDuration) * 1000 / Math.max(1, n)).toFixed(2),
    rafMsPerFrame: +(r.frames.reduce((a, [, d]) => a + d, 0) / Math.max(1, n)).toFixed(2),
    gapP50: +(gaps[Math.floor(gaps.length / 2)] ?? 0).toFixed(1), gapP95: +(gaps[Math.floor(gaps.length * 0.95)] ?? 0).toFixed(1),
    gapMax: +(gaps.at(-1) ?? 0).toFixed(1),
  };
  console.log(JSON.stringify(row));
  return row;
}

console.log(JSON.stringify({ url, ...info, box: [Math.round(box.width), Math.round(box.height)], seconds, speed, throttle }));
await window_('rest', () => page.waitForTimeout(3000));
let hot = null;
await window_('stroke', async () => {
  const x0 = box.x + box.width * 0.1, x1 = box.x + box.width * 0.9, ya = box.y + box.height * 0.25, yb = box.y + box.height * 0.75;
  await page.mouse.move(x0, ya);
  await page.mouse.down();
  if (profile) { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 200 }); await cdp.send('Profiler.start'); }
  const start = Date.now();
  // A zigzag: across the box at `speed` widths a second, down and up a half-height every crossing.
  while (Date.now() - start < seconds * 1000) {
    const t = (Date.now() - start) / 1000;
    const u = (t * speed) % 2, x = u < 1 ? x0 + (x1 - x0) * u : x1 - (x1 - x0) * (u - 1);
    const y = ya + (yb - ya) * (0.5 + 0.5 * Math.sin(t * Math.PI * speed * 0.7));
    await page.mouse.move(x, y);
    await new Promise((ok) => setTimeout(ok, 4));
  }
  if (profile) {
    const { profile: p } = await cdp.send('Profiler.stop');
    const self = new Map();
    const dt = new Map();
    for (let i = 0; i < p.samples.length; i++) dt.set(p.samples[i], (dt.get(p.samples[i]) ?? 0) + (p.timeDeltas[i] ?? 0));
    for (const n of p.nodes) {
      const k = `${n.callFrame.functionName || '(anon)'} ${n.callFrame.url.split('/').pop()}:${n.callFrame.lineNumber + 1}`;
      self.set(k, (self.get(k) ?? 0) + (dt.get(n.id) ?? 0) / 1000);
    }
    hot = [...self].sort((a, b) => b[1] - a[1]).slice(0, 18);
  }
});
await window_('release', async () => { await page.mouse.up(); await page.waitForTimeout(2000); });
if (hot) for (const [k, ms] of hot) console.log(`  ${ms.toFixed(0).padStart(6)} ms  ${k}`);
const after = await page.evaluate(() => document.getElementById('label').textContent);
console.log(`after   ${after}`);
for (const e of errors) console.log(`error   ${e}`);
await browser.close();
process.exit(errors.length ? 1 : 0);
