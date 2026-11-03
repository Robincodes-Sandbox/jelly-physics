// The viewer in headless Chromium with scripted drags, read back once a second: ms a tick and sim/real from the
// page's own labels. node tools/viewer-bench.mjs [drags|gravel|heavy|tiers] [url] [--threads n] [--quality low|high|ultra]
// [--no-timer]
// drags: three sand pours, gravel, two water pours, then still. gravel: a pool poured first, then gravel dropped
// into it from high up (Robin, 2026-10-06). tiers: the quality tiers' scene (2026-11-03), a full-width water layer,
// two sand pours, gravel into the water, lava, then 10 s still.
// On the WebGPU path (any url without gpu=0) Chromium runs with WebGPU on and every compute and render pass is
// wrapped in timestamp queries from an init script, so the GPU's own time is read back without touching the engine:
// gpu ms/tick is the compute passes' summed time over the ticks the view advanced. The last line is a JSON summary.
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const flag = (k) => { const i = args.indexOf(k); return i < 0 ? null : args.splice(i, 2)[1]; };
const threads = flag('--threads');
const noTimer = args.includes('--no-timer') && args.splice(args.indexOf('--no-timer'), 1);
const quality = { low: '1', high: '2', ultra: '3' }[flag('--quality') ?? 'low'];
const plan = args[0] ?? 'drags';
const url = (args[1] ?? 'https://pixel-game-4.projects.localhost/') + (threads ? `?threads=${threads}` : '');
const onGpu = !/[?&]gpu=0/.test(url);

const PLANS = {
  // [material, x0, y0, x1, y1, seconds] in fractions of the canvas, y down; null material waits.
  drags: [
    ['sand', 0.2, 0.15, 0.3, 0.15, 3], ['sand', 0.45, 0.15, 0.5, 0.15, 3], ['sand', 0.7, 0.15, 0.75, 0.15, 3],
    ['gravel', 0.35, 0.1, 0.6, 0.1, 3], ['water', 0.1, 0.1, 0.25, 0.1, 3], ['water', 0.8, 0.1, 0.9, 0.1, 3],
    [null, 0, 0, 0, 0, 7],
  ],
  gravel: [
    ['water', 0.3, 0.5, 0.7, 0.5, 5], [null, 0, 0, 0, 0, 2],
    ['gravel', 0.45, 0.05, 0.55, 0.05, 4], [null, 0, 0, 0, 0, 6],
  ],
  // The heavy version: a 16 px brush, a deep pool across the floor, gravel for 8 s.
  tiers: [
    ['water', 0.05, 0.35, 0.95, 0.35, 8],
    ['sand', 0.25, 0.08, 0.3, 0.08, 3], ['sand', 0.7, 0.08, 0.75, 0.08, 3],
    ['gravel', 0.45, 0.05, 0.55, 0.05, 3], ['lava', 0.85, 0.08, 0.88, 0.08, 3],
    [null, 0, 0, 0, 0, 10],
  ],
  heavy: [
    ['water', 0.15, 0.4, 0.85, 0.4, 8], [null, 0, 0, 0, 0, 2],
    ['gravel', 0.4, 0.05, 0.6, 0.05, 8], [null, 0, 0, 0, 0, 6],
  ],
};
const BRUSH = { heavy: '16', tiers: '16' };

// GPU time from timestamp queries: each pass on the page's device writes its start and end into a query set, the
// encoder resolves them on finish, and they are read back after the submit. Sums land in globalThis.gpuTime.
function timer() {
  const st = (globalThis.gpuTime = { compute: 0, render: 0, passes: 0, skipped: 0, on: false, err: '' });
  const N = 4096;
  // A quality change restarts the view on a new device, so query sets are pooled per device and an encoder is
  // tagged with the device that made it.
  const pools = new WeakMap(), owner = new WeakMap();
  const req = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = function (d = {}) {
    if (this.features.has('timestamp-query')) d = { ...d, requiredFeatures: [...new Set([...(d.requiredFeatures ?? []), 'timestamp-query'])] };
    return req.call(this, d).then((x) => { if (x.features.has('timestamp-query')) { pools.set(x, []); st.on = true; } return x; });
  };
  const mk = GPUDevice.prototype.createCommandEncoder;
  GPUDevice.prototype.createCommandEncoder = function (d) { const e = mk.call(this, d); owner.set(e, this); return e; };
  const slot = (dev) => pools.get(dev).pop() ?? {
    dev,
    qs: dev.createQuerySet({ type: 'timestamp', count: N }),
    res: dev.createBuffer({ size: N * 8, usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC }),
    read: dev.createBuffer({ size: N * 8, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST }),
  };
  const encs = new WeakMap(), cbs = new WeakMap();
  const wrap = (kind, orig) => function (desc) {
    const dev = owner.get(this);
    if (!dev || !pools.has(dev) || desc?.timestampWrites) return orig.call(this, desc);
    let e = encs.get(this);
    if (!e) encs.set(this, (e = { s: slot(dev), n: 0, kinds: [] }));
    if (e.n + 2 > N) { st.skipped++; return orig.call(this, desc); }
    const i = e.n; e.n += 2; e.kinds.push(kind);
    return orig.call(this, { ...(desc ?? {}), timestampWrites: { querySet: e.s.qs, beginningOfPassWriteIndex: i, endOfPassWriteIndex: i + 1 } });
  };
  GPUCommandEncoder.prototype.beginComputePass = wrap('compute', GPUCommandEncoder.prototype.beginComputePass);
  GPUCommandEncoder.prototype.beginRenderPass = wrap('render', GPUCommandEncoder.prototype.beginRenderPass);
  const fin = GPUCommandEncoder.prototype.finish;
  GPUCommandEncoder.prototype.finish = function (d) {
    const e = encs.get(this);
    if (e?.n) { this.resolveQuerySet(e.s.qs, 0, e.n, e.s.res, 0); this.copyBufferToBuffer(e.s.res, 0, e.s.read, 0, e.n * 8); }
    const cb = fin.call(this, d);
    if (e) cbs.set(cb, e);
    return cb;
  };
  const sub = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (list) {
    const r = sub.call(this, list);
    for (const cb of list) {
      const e = cbs.get(cb);
      if (!e?.n) { if (e) pools.get(e.s.dev).push(e.s); continue; }
      e.s.read.mapAsync(GPUMapMode.READ, 0, e.n * 8).then(() => {
        const t = new BigUint64Array(e.s.read.getMappedRange(0, e.n * 8));
        e.kinds.forEach((k, j) => { const ms = Number(t[2 * j + 1] - t[2 * j]) / 1e6; if (ms >= 0 && ms < 1000) st[k] += ms; });
        st.passes += e.kinds.length;
        e.s.read.unmap();
        pools.get(e.s.dev).push(e.s);
      }).catch((x) => { st.err = String(x); });
    }
    return r;
  };
}

// A 1512x982 window at device scale 2, as on a 14-inch MacBook's default display.
const browser = await chromium.launch(onGpu
  ? { channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--enable-webgpu-developer-features'] }
  : { args: ['--ignore-certificate-errors'] });
const page = await browser.newPage(plan === 'tiers' ? { viewport: { width: 1512, height: 982 }, deviceScaleFactor: 2, ignoreHTTPSErrors: true } : { viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
// --no-timer leaves the passes alone, to see what the timestamps themselves cost.
if (onGpu && !noTimer) await page.addInitScript(timer);
const log = [];
page.on('console', (m) => log.push(m.text()));
page.on('pageerror', (e) => log.push(`pageerror ${e.message}`));
await page.goto(url);
await page.waitForSelector('.pane canvas:not(.over)');
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'));
// Low is the page's default; another quality is picked as a person would, through the dropdown and the dialog.
if (quality !== '1') {
  await page.evaluate((v) => document.querySelector(`#res [data-value="${v}"]`).click(), quality);
  await page.click('#ask-yes');
  await page.waitForFunction((cm) => document.getElementById('label').textContent.startsWith(`${cm} cm`), String(1.5 / Number(quality)));
  await page.waitForTimeout(1500);
}
const mode = await page.evaluate(() => ({ isolated: self.crossOriginIsolated, build: document.getElementById('status').textContent }));
const adapter = onGpu ? await page.evaluate(async () => {
  const a = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
  const l = a.limits;
  return { info: [a.info?.vendor, a.info?.architecture, a.info?.description].filter(Boolean).join(' '), timestamps: a.features.has('timestamp-query'),
    limits: Object.fromEntries(['maxStorageBufferBindingSize', 'maxBufferSize', 'maxStorageBuffersPerShaderStage', 'maxComputeInvocationsPerWorkgroup', 'maxComputeWorkgroupStorageSize'].map((k) => [k, l[k]])) };
}) : null;
const label0 = await page.evaluate(() => document.getElementById('label').textContent);
// The brush select is hidden behind the size slider; set it as the slider does.
if (BRUSH[plan]) await page.evaluate((v) => { const b = document.getElementById('brush'); b.value = v; b.dispatchEvent(new Event('change')); }, BRUSH[plan]);
const box = await page.locator('.pane canvas:not(.over)').boundingBox();
const at = (fx, fy) => [box.x + fx * box.width, box.y + fy * box.height];
const rows = [];
const t0 = Date.now();
const sample = async () => {
  const [label, status] = await page.evaluate(() => [document.getElementById('label').textContent, document.getElementById('status').textContent]);
  const num = (re, s) => Number((s.match(re) ?? [])[1]);
  const g = onGpu ? await page.evaluate(() => ({ ...globalThis.gpuTime })) : null;
  rows.push({ wall: (Date.now() - t0) / 1000, sim: num(/t ([\d.]+) s/, label), particles: num(/(\d+) particles/, label), ms: num(/([\d.]+) ms\/tick/, label), rate: num(/sim\/real ([\d.]+)/, status), fps: num(/(\d+) fps/, status), gpu: g });
};
for (const [mat, x0, y0, x1, y1, s] of PLANS[plan]) {
  if (mat) {
    await page.locator('#palette button', { hasText: new RegExp(`^${mat}$`) }).click();
    await page.mouse.move(...at(x0, y0));
    await page.mouse.down();
  }
  for (let k = 0; k < s; k++) {
    const f = (k + 1) / s;
    if (mat) await page.mouse.move(...at(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f), { steps: 10 });
    await page.waitForTimeout(mat ? 900 : 1000);
    await sample();
  }
  if (mat) await page.mouse.up();
}
await browser.close();
console.log(`${plan}  ${url}  isolated ${mode.isolated}  ${mode.build}`);
console.log('wall_s\tsim_s\tparticles\tms_tick\tsim_real');
for (const r of rows) console.log(`${r.wall.toFixed(1)}\t${r.sim.toFixed(2)}\t${r.particles}\t${r.ms.toFixed(1)}\t${r.rate.toFixed(2)}`);
const ms = rows.map((r) => r.ms).filter(Number.isFinite);
const last = rows.at(-1);
console.log(`peak ${Math.max(...ms).toFixed(1)} ms/tick  mean ${(ms.reduce((a, b) => a + b, 0) / ms.length).toFixed(1)}  sim ${last.sim.toFixed(1)} s at ${last.wall.toFixed(1)} s wall`);
for (const l of log.filter((l) => /error|panic/i.test(l))) console.log(l);
// Per second between samples: sim seconds over wall seconds, and on the GPU the compute passes' ms over the ticks run.
const q = (xs, f) => { const v = xs.filter(Number.isFinite).sort((a, b) => a - b); return v.length ? v[Math.min(v.length - 1, Math.floor(f * v.length))] : NaN; };
const per = rows.slice(1).map((r, i) => {
  const a = rows[i], ticks = (r.sim - a.sim) * 60;
  return { rate: (r.sim - a.sim) / (r.wall - a.wall), fps: r.fps, tickMs: onGpu ? (ticks > 0 && r.gpu.on ? (r.gpu.compute - a.gpu.compute) / ticks : NaN) : r.ms,
    drawMs: onGpu && r.gpu.on ? (r.gpu.render - a.gpu.render) / Math.max(1, r.fps * (r.wall - a.wall)) : NaN };
});
const pick = (k) => per.map((x) => x[k]);
const summary = {
  plan, quality: { 1: 'low', 2: 'high', 3: 'ultra' }[quality], path: onGpu ? 'webgpu' : 'cpu', pixel: label0.split('  ')[0],
  particles_peak: Math.max(...rows.map((r) => r.particles)), particles_rest: last.particles,
  tick_ms_median: q(pick('tickMs'), 0.5), tick_ms_p95: q(pick('tickMs'), 0.95),
  sim_real_median: q(pick('rate'), 0.5), sim_real_p95_low: q(pick('rate'), 0.05),
  fps_median: q(pick('fps'), 0.5), fps_p95_low: q(pick('fps'), 0.05), draw_ms_median: q(pick('drawMs'), 0.5),
  adapter, timer: onGpu ? { passes: last.gpu.passes, skipped: last.gpu.skipped, err: last.gpu.err } : null,
};
console.log(JSON.stringify(summary));
