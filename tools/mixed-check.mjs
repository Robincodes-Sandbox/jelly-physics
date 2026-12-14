// node tools/mixed-check.mjs URL mixed-2x crowded-2x jets
// One rendered frame per tick. The short variant stops before the old viewer's first runaway.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const scenes = process.argv.slice(3);
  for (const scene of scenes.length ? scenes : ['mixed', 'rings', 'cubes', 'crowded']) {
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const url = new URL('?mixed-check', base).href;
    await page.route(url, r => r.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
    await page.goto(url);
    const result = await page.evaluate(scene === 'jets' ? jets : measure, { base: base.href, scene });
    console.log(scene, JSON.stringify(result));
    assert.deepEqual(errors, []);
    await page.close();
  }
} finally {
  await browser.close();
}

async function measure({ base, scene }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const d = scene.endsWith('-2x') ? 2 : 1;
  const group = scene.split('-')[0];
  if (!['mixed', 'rings', 'cubes', 'crowded'].includes(group)) throw Error('Unknown scene ' + group);
  const cubes = group === 'cubes' || group === 'crowded';
  const rings = group === 'rings' || group === 'crowded';
  canvas.width = 384 * d;
  canvas.height = 224 * d;
  let queue, writes = 0;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submit.apply(this, args);
  };
  const write = GPUQueue.prototype.writeBuffer;
  GPUQueue.prototype.writeBuffer = function (...args) {
    writes++;
    return write.apply(this, args);
  };
  const v = await mod.GpuView.create_sandbox(canvas, 376 * d, 220 * d, 0.015 / d, 0.015, 100000 * d * d);
  v.game_world(canvas.width, canvas.height);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  if (cubes) {
    for (const [x, y, fill] of [[76, 63, 'water'], [186, 90, 'honey'], [305, 54, 'water']]) {
      if (v.spawn_gelatin_sized(x * d, y * d, ids[fill], 1) == null) throw Error('placement refused');
    }
  }
  if (rings) {
    // Four detached quarter arcs per ring, separated at their fracture lines.
    const r = 23 * d;
    for (const cx of [40, 98, 157, 215, 273, 331]) {
      for (const sx of [-1, 1]) for (const sy of [-1, 1]) {
        const mask = Uint8Array.from({ length: r * r }, (_, i) => {
          const x = sx > 0 ? i % r : r - 1 - i % r;
          const y = sy > 0 ? Math.floor(i / r) : r - 1 - Math.floor(i / r);
          return Number(x && y && Math.hypot(x, y) < r && Math.hypot(x, y) >= r - 5 * d);
        });
        if (!v.body(ids.wood, cx * d + Math.min(0, sx * r), 174 * d + Math.min(0, sy * r), r, r, mask)) throw Error('arc refused');
      }
    }
  }
  v.frame(1, 0, 0, false, false, 0, 0, 0, 0);
  const mix = ['water', 'sand', 'honey', 'water', 'gravel', 'water'];
  for (let i = 0; i < 12; i++) v.paint(ids[mix[i % mix.length]], (8 + 31 * i) * d, 9 * d, (38 + 31 * i) * d, 154 * d);
  const frame = () => new Promise(requestAnimationFrame);
  const frames = scene.includes('short') ? 24 : 90;
  let start, host = 0, maxV = 0, maxBody = 0, maxSub = 0, steps = 0, maxShift = 0, prev;
  const intervals = [];
  let last;
  for (let tick = frames === 24 ? -8 : -20; tick < frames; tick++) {
    await frame();
    const now = performance.now();
    if (tick === 0) {
      start = now;
      writes = 0;
    }
    if (tick > 0) intervals.push(now - last);
    last = now;
    if (v.vessels_busy() || v.entities_active()) v.sense();
    v.frame(1, 128 * d, 32 * d, true, false, 14 * d, ids.water, 0.35, 12500);
    if (tick >= 0) {
      host += performance.now() - now;
      steps += v.substeps();
    }
    maxV = Math.max(maxV, v.vmax());
    maxBody = Math.max(maxBody, v.body_speed());
    maxSub = Math.max(maxSub, v.substeps());
    const state = [...v.gelatin_state()];
    if (prev && prev.length === state.length) {
      for (let i = 2; i < state.length; i += 22) maxShift = Math.max(maxShift, Math.hypot(state[i] - prev[i], state[i + 1] - prev[i + 1]));
    }
    prev = state;
    if (!(maxV < 40 && maxBody < 30 && maxSub < 32 && maxShift < 8 && state.every(Number.isFinite)) || v.failed()) {
      throw Error(JSON.stringify({ tick, maxV, maxBody, maxSub, maxShift, failure: v.failed() }));
    }
  }
  await queue.onSubmittedWorkDone();
  const fps = frames * 1000 / (performance.now() - start);
  const round = n => Math.round(n * 100) / 100;
  return { fps: round(fps), p95ms: round(intervals.sort((a, b) => a - b)[Math.floor(0.95 * intervals.length)]),
    hostMs: round(host / frames), writes: Math.round(writes / frames), particles: v.particles(), avgSub: round(steps / frames),
    maxV: round(maxV), maxBody: round(maxBody), maxSub, bursts: prev[0], maxShift: round(maxShift) };
}

// Direct a full-pressure stream at a large sealed chamber. Keep the motion checks active through
// rupture and the tail of the flow so a burst cannot hide a spike.
async function jets({ base }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  canvas.width = 248;
  canvas.height = 168;
  const v = await mod.GpuView.create_sandbox(canvas, 240, 164, 0.015, 0.015, 58000);
  v.game_world(248, 168);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  const peaks = {};
  const pressure = v.hose_range(24)[1];
  for (const name of ['water', 'sand', 'honey', 'lava', 'gravel', 'mercury']) {
    v.reset();
    v.erase(6, 5, 241, 162);
    v.paint(ids.rock, 6, 5, 241, 16);
    if (v.spawn_gelatin_sized(128, 66, ids.water, 2) == null) throw Error('placement refused');
    let peak = 0, steps = 0, shift = 0, prev;
    for (let tick = -24; tick < 130; tick++) {
      v.sense();
      v.frame(1, 49, 95, tick >= 0 && tick < 95, false, 24, ids[name], Math.PI / 2, pressure);
      const state = [...v.gelatin_state()];
      peak = Math.max(peak, v.vmax(), v.body_speed());
      steps = Math.max(steps, v.substeps());
      if (prev && state.length > 2) shift = Math.max(shift, Math.hypot(state[2] - prev[2], state[3] - prev[3]));
      if (!(peak < 35 && steps < 24 && shift < 8 && state.every(Number.isFinite)) || v.failed()) {
        throw Error(JSON.stringify({ name, tick, peak, steps, shift, failure: v.failed() }));
      }
      prev = state;
      await new Promise(requestAnimationFrame);
    }
    if (shift < 0.1) throw Error(name + ' failed to move the cube');
    peaks[name] = { speed: +peak.toFixed(2), steps, shift: +shift.toFixed(2), bursts: prev[0] };
  }
  return peaks;
}
