// ADR 0132. The Platforms screenshot and controls with no cubes or no water.
// node tools/overlap-check.mjs URL [rings scene dry many queued]
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['rings', 'scene', 'dry', 'many', 'queued'];
  const scenes = process.argv.slice(3);
  for (const name of scenes.length ? scenes : cases) {
    assert.ok(cases.includes(name), 'unknown workload');
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const url = new URL('?overlap-check', base).href;
    await page.route(url, r => r.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
    await page.goto(url);
    const result = await page.evaluate(run, { base: base.href, name });
    const { samples, pressure } = result;
    const end = samples.at(-1);
    console.log(name, JSON.stringify({ ...end, peakMps: Math.max(...samples.map(s => s.peakMps)), ruptured: pressure.ruptured_cells }));
    const expected = name === 'queued' ? 60940 : samples[0].water;
    if (name !== 'dry') assert.ok(expected > 50000, 'the pool must be filled');
    for (const row of samples) {
      assert.equal(row.water, expected, 'water lost under a stamp or during settling');
      assert.ok(row.peakMps < 12, 'unforced pressure spike');
    }
    assert.equal(pressure.ruptured_cells, 0, 'placing a wall over a pool overpressurised the ring');
    // Four particles normally fill a pressure cell. Measure the tail as well
    // as total count, so a pile hidden inside a rim fails even at full mass.
    assert.ok(end.crowded < expected * 0.01 + 1 && end.densest < 160, 'water is concentrating at a wall');
    assert.ok(end.p99Mps < 0.5, 'water failed to settle');
    assert.ok(end.centrePx < 0.05 && end.rimPx < 0.18, 'a resting chamber keeps rattling');
    assert.deepEqual(errors, []);
    await page.close();
  }
} finally {
  await browser.close();
}

async function run({ base, name }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  const { layPlayground } = await import(new URL('viewer/playgrounds.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const [w, h] = [480, 204];
  canvas.width = w;
  canvas.height = h;
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submit.apply(this, args);
  };
  const s = 0.0375;
  const v = await mod.GpuView.create_sandbox(canvas, w - 8, h - 4, s, s, 115000);
  v.game_world(w, h);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  const cube = name === 'scene' || name === 'dry';
  const wet = name !== 'dry';
  const samples = [];
  let last, shift = 0, wobble = 0, peak = 0;
  async function tick(n) {
    for (let i = 0; i < n; i++) {
      v.sense();
      v.step(0, 0, false, false, 0, 0, 0, 0);
      let timer;
      try {
        await Promise.race([queue.onSubmittedWorkDone(), new Promise((_, reject) => {
          timer = setTimeout(() => reject(Error('GPU stalled')), 1500);
        })]);
      } finally {
        clearTimeout(timer);
      }
      const st = [...v.gelatin_state()];
      if (st[0] !== 0 || st.length !== (cube ? 46 : 2)) throw Error('chamber burst or disappeared');
      peak = Math.max(peak, v.vmax(), v.body_speed());
      if (!(peak < 32 && v.substeps() < 24 && st.every(Number.isFinite)) || v.failed()) throw Error(JSON.stringify({ name, i, peak, failure: v.failed() }));
      if (last && last.length === st.length) {
        for (let j = 2; j < st.length; j += 22) {
          const delta = k => Math.hypot(st[k] - last[k], st[k + 1] - last[k + 1]);
          shift = Math.max(shift, delta(j));
          for (let k = j + 6; k < j + 22; k += 2) wobble = Math.max(wobble, delta(k));
        }
      }
      last = st;
    }
    const p = v.copy(), speeds = [];
    const bins = new Uint32Array(w * h / 4);
    let crowded = 0, densest = 0;
    for (let i = 0; i < p.length; i += 5) {
      if (p[i + 4] !== ids.water) continue;
      speeds.push(Math.hypot(p[i + 2], p[i + 3]));
      const k = Math.floor(p[i] / 2) + (w / 2) * Math.floor(p[i + 1] / 2);
      if (++bins[k] > 8) crowded++;
      densest = Math.max(densest, bins[k]);
    }
    speeds.sort((a, b) => a - b);
    const round = x => Math.round((x ?? 0) * 1000) / 1000;
    samples.push({
      tick: v.copy_tick(), water: speeds.length, crowded, densest, p99Mps: round(speeds[Math.floor(speeds.length * 0.99)]),
      peakMps: round(peak), centrePx: round(shift), rimPx: round(wobble),
    });
    peak = shift = wobble = 0;
  }
  layPlayground('@platforms', v, w, h, 4);
  if (cube) {
    for (const [x, y] of [[174, 129], [352, 85]]) {
      if (v.spawn_gelatin_sized(x, y, ids.honey, 1) == null) throw Error('placement refused');
    }
  }
  if (wet) v.paint(ids.water, 4, 4, w - 4, 150);
  if (name !== 'queued') await tick(32);
  const ring = (x, y, r, wall) => {
    if (!v.paint_vessel_world(0, ids.concrete, x, y, r, wall)) throw Error('empty stamp');
  };
  ring(289, 131, 60, 5);
  if (!cube) ring(226, 89, 54, 6);
  if (name === 'many') {
    for (const [x, y, r] of [[105, 72, 49], [151, 66, 48], [343, 91, 46], [360, 82, 41], [158, 111, 59]]) ring(x, y, r, 4);
    v.paint(ids.wood, 62, 68, 242, 73);
    v.paint(ids.wood, 265, 61, 399, 67);
  }
  for (const n of [5, 30, 80, 120, 120, 120]) await tick(n);
  return { samples, pressure: JSON.parse(v.vessels_info()) };
}
