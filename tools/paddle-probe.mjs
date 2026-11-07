// The paddle and the grip (ADR 0114): a Loader on the beach's deep sand at full throttle, sampled each 40 ms: each
// wheel's matter push as the GPU measured it (fx, fy, torque, from body_trace), the CPU grip and loose load (the views),
// and the totals against mu N. node tools/paddle-probe.mjs <base> [seconds] [throttle]
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = process.argv[2], secs = +(process.argv[3] ?? 3), thr = +(process.argv[4] ?? 1);
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
await page.goto(`${base}?scale=10&start=beach`);
await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
await page.waitForTimeout(3000);
const ids = () => page.evaluate(() => jpDebug.view().body_trace().split('\n').filter((l) => l.startsWith('body ')).map((l) => +l.split(' ')[1]));
const before = new Set(await ids());
const id = await page.evaluate(() => jpDebug.view().machine('Loader', 64, 74, 1));
await page.waitForTimeout(300);
const fresh = (await ids()).filter((b) => !before.has(b)).sort((a, b) => a - b);
const wheels = fresh.slice(1, 3);
await page.evaluate(([id, t]) => jpDebug.view().command(id, t, 0, 0), [id, thr]);
const rows = [];
const t0 = Date.now();
while (Date.now() - t0 < secs * 1000) {
  rows.push(await page.evaluate(([id, wheels]) => {
    const lines = jpDebug.view().body_trace().split('\n');
    const push = lines.filter((l) => l.startsWith('push ')).map((l) => l.split(' ').map(Number));
    const top = Math.max(0, ...push.map((p) => p[1]));
    const w = wheels.map((b) => { const p = push.find((q) => q[1] === top && q[2] === b); return p ? [p[3], p[4], p[5]] : null; });
    const m = jpMachines.list().find((r) => r.id === id);
    const v = JSON.parse(jpDebug.view().vehicles()).find((r) => r.id === id);
    return { frame: top, w, grip: m.grip_n ?? null, loose: v.loose_n, vx: v.hull_vx, spin: m.wheels };
  }, [id, wheels]));
  await page.waitForTimeout(40);
}
// Per tick: the ground's forward force on the wheels, the GPU's (net fx) plus the grip, over mu times the load (fy).
const MU = Math.tan((33 * Math.PI) / 180);
const r = rows.filter((x) => x.w.every(Boolean)).map((x) => {
  const n = x.w.reduce((a, w) => a + w[1], 0), fx = x.w.reduce((a, w) => a + w[0], 0);
  return { n, fx, grip: x.grip ?? 0, share: ((x.grip ?? 0) + fx) / (MU * n), gpu: fx / (MU * n) };
});
const mean = (k) => r.reduce((a, x) => a + x[k], 0) / Math.max(r.length, 1);
console.log(JSON.stringify({ ticks: r.length, mean_grip_n: Math.round(mean('grip')), mean_gpu_fx_n: Math.round(mean('fx')), mean_load_n: Math.round(mean('n')),
  mean_share_of_mu_n: +mean('share').toFixed(2), over_mu_n: r.filter((x) => x.share > 1).length, gpu_alone_over_mu_n: r.filter((x) => x.gpu > 1).length }));
if (process.env.SERIES) console.log(JSON.stringify({ wheels, rows }));
await browser.close();
