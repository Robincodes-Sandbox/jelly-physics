// ADR 0133. node tools/chamber-check.mjs URL [stack wet hot narrow gentle wide moving sealed]
// Exercise each scene on its own GPU device and drain every tick.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['stack', 'wet', 'hot', 'narrow', 'gentle', 'wide', 'moving', 'sealed'];
  const scenes = process.argv.slice(3);
  for (const name of scenes.length ? scenes : cases) {
    assert.ok(cases.includes(name), 'unknown workload');
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const url = new URL('?chamber-check', base).href;
    await page.route(url, r => r.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
    await page.goto(url);
    const result = await page.evaluate(run, { base: base.href, name });
    console.log(name, JSON.stringify(result));
    assert.deepEqual(errors, []);
    if (Array.isArray(result)) {
      const last = result.at(-1);
      if (name === 'hot') {
        for (const sample of result.slice(1)) assert.equal(sample.lava + sample.basalt, 168 * 17, 'all lava accounted for, including cooled basalt');
        assert.ok(last.basalt > 0 && last.lava > 0 && last.tar > 0, 'cooling and fuel loss were exercised');
        assert.ok(last.shift < 0.4 && last.rim < 1.5, 'no sustained launch while cooling');
      } else {
        assert.ok(last.shift < 0.06 && last.rim < 0.2, 'touching chambers should come to rest');
      }
    } else if (name === 'gentle' || name === 'wide') {
      assert.equal(result.ruptured_cells, 0);
      assert.ok(result.escaped > 0, 'liquid escapes from the outlet');
    } else {
      assert.ok(result.stress > 0 && result.ruptured_cells > 0, 'sustained overfill should fracture the wall');
    }
    await page.close();
  }
} finally {
  await browser.close();
}

async function run({ base, name }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const [w, h] = [288, 212];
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
  const stack = name === 'stack' || name === 'hot';
  const cubes = stack ? 3 : name === 'wet' ? 2 : 0;
  const samples = [];
  let last, shift = 0, wobble = 0, peak = 0, stress = 0, escaped = 0;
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
      if (st[0] !== 0 || st.length !== cubes * 22 + 2) throw Error('chamber burst or disappeared');
      stress = Math.max(stress, JSON.parse(v.vessels_info()).peak_stress);
      peak = Math.max(peak, v.vmax(), v.body_speed());
      if (!(peak < 32 && v.substeps() < v.substep_cap() && st.every(Number.isFinite)) || v.failed()) throw Error(JSON.stringify({ name, i, peak, failure: v.failed() }));
      if (last && last.length === st.length) {
        for (let j = 2; j < st.length; j += 22) {
          const delta = k => Math.hypot(st[k] - last[k], st[k + 1] - last[k + 1]);
          shift = Math.max(shift, delta(j));
          for (let k = j + 6; k < j + 22; k += 2) wobble = Math.max(wobble, delta(k));
        }
      }
      last = st;
    }
    const p = v.copy(), bins = new Map();
    let outside = 0, lava = 0, basalt = 0, tar = 0, dense = 0, kinetic = 0;
    for (let i = 0; i < p.length; i += 5) {
      const [x, y, vx, vy, m] = p.subarray(i, i + 5);
      if (![x, y, vx, vy].every(Number.isFinite)) throw Error('non-finite material');
      if (m === ids.water && x > 180) outside++;
      if (m === ids.lava) lava++;
      if (m === ids.basalt) basalt++;
      if (m === ids.tar) tar++;
      const k = Math.floor(x / 2) + w * Math.floor(y / 2);
      bins.set(k, 1 + (bins.get(k) ?? 0));
      dense = Math.max(dense, bins.get(k));
      kinetic += vx * vx + vy * vy;
    }
    const r = x => Math.round(x * 1000) / 1000;
    if (JSON.parse(v.vessels_info()).ruptured_cells === 0) escaped = Math.max(escaped, outside);
    samples.push({ tick: v.copy_tick(), shift: r(shift), rim: r(wobble), peak: r(peak), dense, lava, basalt, tar,
      rms: r(Math.sqrt(kinetic / Math.max(p.length / 5, 1))) });
    shift = wobble = peak = 0;
  }
  if (cubes) {
    for (const [x, y] of [[106, 45], [182, 45], [145, 131]].slice(0, cubes)) {
      if (v.spawn_gelatin_sized(x, y, ids.lava, 1) == null) throw Error('cube placement refused');
    }
    if (name === 'wet') v.paint(ids.water, 4, 4, w - 4, 142);
    await tick(70);
    if (name === 'hot') v.paint(ids.lava, 62, 160, 230, 177);
    await tick(80);
    if (name === 'hot') v.paint(ids.tar, 62, 170, 230, 194);
    for (const n of [100, 150, 150]) await tick(n);
    return samples;
  }
  const gap = name === 'wide' ? 22 : 4;
  if (name === 'moving') {
    const mask = Uint8Array.from({ length: 65 * 65 }, (_, i) => {
      const x = i % 65 - 32, y = Math.floor(i / 65) - 32;
      return +(Math.hypot(x, y) >= 28 && Math.hypot(x, y) <= 32 && !(x > 0 && y >= -2 && y < 2));
    });
    if (!v.body(ids.concrete, 112, 4, 65, 65, mask)) throw Error('body refused');
  } else {
    v.paint_vessel_world(0, ids.concrete, 144, 36, 32, 4);
    if (name !== 'sealed') v.erase(164, 36 - gap / 2, 180, 36 + gap / 2);
  }
  await tick(12);
  // The ring clips an octagon to a pool. No brush pixels outside its outer radius.
  v.paint(ids.water, 126, 9, 163, 15);
  v.paint(ids.water, 120, 15, 169, 58);
  v.paint(ids.water, 126, 58, 163, 64);
  await tick(24);
  for (let i = 0; i < 12; i++) {
    const half = name === 'gentle' ? 1 : 8;
    v.paint(ids.water, 144 - half, 36 - half, 144 + half, 36 + half);
    await tick(4);
    if (JSON.parse(v.vessels_info()).ruptured_cells > 0) break;
  }
  await tick(50);
  return { stress, escaped, ...JSON.parse(v.vessels_info()), last: samples.at(-1) };
}
