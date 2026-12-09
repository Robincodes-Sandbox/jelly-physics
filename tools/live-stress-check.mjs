// Runs fixed-tick WebGPU scenes and measures the work sent to Metal.
// node tools/live-stress-check.mjs [viewer URL] [workload ...] [--measure]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/vessels/');
const args = process.argv.slice(3);
const measure = args.includes('--measure');
const selected = args.filter(arg => arg !== '--measure');
const cases = ['ultra-water', 'mixed-edits', 'moving-vessels', 'pressure-fracture', 'settled-heap', 'snapshot', 'device-recovery'];
assert.ok(selected.every(name => cases.includes(name)), 'unknown workload');
const probeUrl = new URL('?live-stress', base).href;

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  for (const name of cases.filter(name => selected.length === 0 || selected.includes(name))) {
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('crash', () => errors.push('Chromium page crashed'));
    page.on('console', msg => {
      if (/rust panic|While (validating|calling) \[|\[Invalid /i.test(msg.text())) errors.push(msg.text());
    });
    try {
      if (name === 'device-recovery') {
        await page.goto(base.href);
        await page.waitForFunction(() => (globalThis.jpDebug?.view()?.ticks() ?? 0) >= 8);
        await page.evaluate(() => jpDebug.lose());
        await page.waitForFunction(() => /cpu wasm.*device lost/i.test(document.getElementById('status').textContent));
        const time = () => page.locator('#label').textContent();
        const before = await time();
        await page.waitForFunction(before => document.getElementById('label').textContent !== before, before);
        assert.deepEqual(errors, []);
        console.log(name, 'CPU advanced after loss of the WebGPU device');
        continue;
      }
      await page.route(probeUrl, route => route.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
      await page.goto(probeUrl);
      const result = await page.evaluate(run, { base: base.href, name });
      console.log(name, JSON.stringify(result));
      assert.deepEqual(errors, []);
      if (!measure) judge(name, result);
    } catch (error) {
      console.error(name, error.message);
      process.exitCode = 1;
    } finally {
      await page.close();
    }
  }
} finally {
  await browser.close();
}

function judge(name, r) {
  switch (name) {
    case 'ultra-water':
      assert.equal(r.count, 22080, 'water conservation in a closed sandbox');
      assert.equal(r.copied, r.mapped, 'map only the copied bytes');
      assert.ok(r.staging <= 2 * r.copied, 'staging grows with the live prefix');
      assert.ok(r.groups <= Math.ceil(r.count / 256), 'particle transfers cover the live prefix');
      assert.equal(r.eraseBytes, 0, 'quiet ticks send no edit payload');
      break;
    case 'mixed-edits':
      assert.deepEqual(r.counts, [20, 1560, 1140, 1140, 0, 96], 'growth, compaction, idling and reset conserve the expected counts');
      assert.deepEqual(r.uploads, [0, 64, 32, 0], 'one edit followed by one header clear');
      break;
    case 'moving-vessels':
      assert.equal(r.bodies, 2, 'both solid vessels survive landing');
      assert.equal(r.counts.at(-1), 312, 'both loads remain in the sandbox');
      assert.equal(r.water, 240, 'the water load stays in the sealed vessel');
      assert.equal(r.escaped, 0, 'no water below or outside the sealed vessels');
      assert.ok(r.lateBodyRangePx <= 0.2 && r.lateSpin <= 0.05, 'both vessels come to rest after landing');
      break;
    case 'pressure-fracture':
      assert.ok(r.fixedOpened, 'the fixed box ruptures under overfill');
      assert.ok(r.bodyBroke, 'the falling box ruptures under overfill');
      assert.ok(r.shards >= 2, 'fracture leaves rigid fragments');
      break;
    case 'settled-heap':
      assert.equal(r.countBefore, r.countAfter, 'the settled heap conserves particles');
      assert.ok(r.awakeShare <= 0.03, 'at least 97% of the bed sleeps');
      assert.ok(r.lateP99Mps <= 0.03, 'late p99 motion stays below two 1.5 cm pixels per second');
      assert.equal(r.quietPositionCount, r.countAfter, 'coordinate probe covers the whole bed');
      assert.equal(r.quietPositionsStable, true, 'sleeping particles retain their positions');
      assert.ok(r.awakeAfterTap > 0 && r.resettledP99Mps <= 0.03, 'a disturbance wakes the bed and it settles again');
      break;
    case 'snapshot':
      assert.equal(r.count, 63, 'snapshot sees particles offered by a frozen tick');
      assert.equal(r.bodies, 1, 'snapshot captures the body before later edits');
      assert.equal(r.heldWetness, true, 'the earlier wet grains survive snapshot reload');
      assert.equal(r.ownedReadback, true, 'a diagnostic cannot claim the save readback');
      break;
  }
}

async function run({ base, name }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const capacity = name === 'ultra-water' ? 4_718_592 : 8192;
  const density = name === 'ultra-water' ? 3 : 1;
  const [w, h] = name === 'ultra-water' ? [400, 216] : [160, 108];
  const canvas = document.querySelector('canvas');
  [canvas.width, canvas.height] = [(w + 8) * density, (h + 4) * density];

  let queue, mapped = 0, copied = 0, staging = 0, eraseBytes = 0, groups = 0;
  const submits = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submits.apply(this, args);
  };
  const map = GPUBuffer.prototype.mapAsync;
  GPUBuffer.prototype.mapAsync = function (mode, offset, size) {
    if (this.label === 'particles readback') {
      mapped += size ?? this.size;
      staging = Math.max(staging, this.size);
    }
    return map.call(this, mode, offset, size);
  };
  const copy = GPUCommandEncoder.prototype.copyBufferToBuffer;
  GPUCommandEncoder.prototype.copyBufferToBuffer = function (src, from, dst, to, size) {
    if (dst.label === 'particles readback') copied += size;
    return copy.call(this, src, from, dst, to, size);
  };
  const write = GPUQueue.prototype.writeBuffer;
  GPUQueue.prototype.writeBuffer = function (buffer, offset, data, dataOffset, size) {
    if (buffer.label === 'eraser') eraseBytes += size ?? data.byteLength;
    return write.apply(this, arguments);
  };
  const names = new WeakMap();
  const entry = new WeakMap();
  const pipeline = GPUDevice.prototype.createComputePipeline;
  GPUDevice.prototype.createComputePipeline = function (desc) {
    const result = pipeline.call(this, desc);
    names.set(result, desc.compute.entryPoint);
    return result;
  };
  const bind = GPUComputePassEncoder.prototype.setPipeline;
  GPUComputePassEncoder.prototype.setPipeline = function (p) {
    entry.set(this, names.get(p));
    return bind.call(this, p);
  };
  const dispatch = GPUComputePassEncoder.prototype.dispatchWorkgroups;
  const particlePasses = ['p2g', 'g2p', 'leave_count', 'leave_pair', 'leave_move'];
  GPUComputePassEncoder.prototype.dispatchWorkgroups = function (x, y = 1, z = 1) {
    if (particlePasses.includes(entry.get(this))) groups = Math.max(groups, x * y * z);
    return dispatch.apply(this, arguments);
  };

  const view = await mod.GpuView.create_sandbox(canvas, w, h, 0.015 / density, 0.015, capacity);
  view.game_world(canvas.width, canvas.height);
  const materials = new Map(JSON.parse(view.materials()).map(row => [row.name, row.id]));
  const id = name => {
    if (!materials.has(name)) throw Error('missing material ' + name);
    return materials.get(name);
  };

  async function drained() {
    let timer;
    try {
      await Promise.race([
        queue.onSubmittedWorkDone(),
        new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('GPU queue timeout')), 1500); }),
      ]);
    } finally {
      clearTimeout(timer);
    }
  }
  async function tick(n = 1, sense = false) {
    let worst = 0;
    for (let i = 0; i < n; i++) {
      const start = performance.now();
      if (sense) view.sense();
      view.step(0, 0, false, false, 0, 0, 0, 0);
      await drained();
      const speed = Math.max(view.vmax(), view.body_speed());
      if (!(speed < 40 && view.substeps() < 32)) throw Error('runaway at tick ' + view.ticks() + ', ' + speed + ' m/s');
      const failure = view.failed();
      if (failure) throw Error(failure);
      worst = Math.max(worst, performance.now() - start);
    }
    return worst;
  }
  async function poll(take) {
    await drained();
    for (let tries = 0; tries < 40; tries++) {
      const value = take.call(view);
      if (value) return value;
      await new Promise(resolve => setTimeout(resolve, 2));
    }
    throw Error('GPU readback did not land');
  }
  async function motion() {
    if (!view.request_print()) throw Error('particle request already in flight');
    const [tick, count, asleep, moving, fast, mean, median, p99, max] = (await poll(view.take_motion)).split(' ').map(Number);
    if (![tick, count, asleep, moving, fast, mean, median, p99, max].every(Number.isFinite)) throw Error('non-finite motion readback');
    return { count, asleep, p99, max };
  }
  async function positions() {
    if (!view.request_setup_snapshot()) throw Error('position snapshot refused');
    const bytes = await poll(view.take_setup_snapshot);
    // JPS1 stores terrain and bodies before the raw GPU particle records.
    const data = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let at = 28;
    const u16 = () => {
      const n = data.getUint16(at, true);
      at += 2;
      return n;
    };
    const u32 = () => {
      const n = data.getUint32(at, true);
      at += 4;
      return n;
    };
    const materials = u16();
    for (let i = 0; i < materials; i++) {
      const length = u16();
      at += length;
    }
    const groundRuns = u32();
    at += 13 * groundRuns;
    if (u32() !== 0) throw Error('position check expects a bed without rigid bodies');
    const count = u32();
    const stride = u32() / count;
    return Array.from({ length: count }, (_, i) => {
      const p = at + stride * i;
      return data.getFloat32(p, true) + ',' + data.getFloat32(p + 4, true);
    }).sort();
  }

  try {
    if (name === 'ultra-water') {
      view.paint(id('water'), 60, 18, 300, 110);
      await tick(8);
      const waited = [];
      for (let i = 0; i < 30; i++) waited.push(await tick());
      waited.sort((a, b) => a - b);
      if (!view.request_print()) throw Error('print request refused');
      const start = performance.now();
      const hash = await poll(view.take_print);
      return {
        count: view.particles(), hash, groups, mapped, copied, staging, eraseBytes,
        medianTickMs: waited[15], p95TickMs: waited[28], printMs: performance.now() - start,
      };
    }

    if (name === 'mixed-edits') {
      view.paint(id('water'), 20, 5, 30, 7);
      await tick(3);
      const counts = [(await motion()).count];
      view.paint(id('water'), 20, 14, 76, 34);
      view.paint(id('sand'), 100, 12, 121, 32);
      await tick(3);
      counts.push((await motion()).count);
      const uploads = [eraseBytes];
      const before = eraseBytes;
      view.erase(92, 4, 132, 42);
      await tick();
      uploads.push(eraseBytes - before);
      counts.push((await motion()).count);
      let previous = eraseBytes;
      await tick();
      uploads.push(eraseBytes - previous);
      previous = eraseBytes;
      await tick(8);
      uploads.push(eraseBytes - previous);
      counts.push((await motion()).count);
      if (!view.request_print()) throw Error('reset test readback refused');
      view.reset();
      await tick();
      counts.push((await motion()).count);
      view.paint(id('water'), 18, 7, 30, 15);
      await tick(3);
      counts.push((await motion()).count);
      return { counts, uploads };
    }

    if (name === 'moving-vessels') {
      const size = 32, wall = 4;
      const mask = Uint8Array.from({ length: size ** 2 }, (_, index) => {
        const x = index % size, y = Math.floor(index / size);
        return Number(x < wall || y < wall || x >= size - wall || y >= size - wall);
      });
      for (const x of [38, 98]) {
        if (!view.body(id('steel'), x, 46, size, size, mask)) throw Error('vessel refused');
      }
      view.paint(id('water'), 44, 52, 64, 64);
      view.paint(id('sand'), 108, 52, 120, 58);
      const counts = [];
      const late = [];
      await tick(72, true);
      counts.push(view.particles());
      await tick(136, true);
      for (let i = 0; i < 5; i++) {
        await tick(12, true);
        const poses = view.body_trace().split('\n').filter(line => line.startsWith('body '));
        late.push(poses.map(line => line.split(' ').slice(2, 7).map(Number)));
      }
      // Drain the game-sensing copy before asking for the water coordinates.
      await drained();
      view.take_print();
      if (!view.request_pore()) throw Error('water coordinate request refused');
      const data = JSON.parse(await poll(view.take_pore));
      const rows = late.at(-1);
      const escaped = data.water.filter(([x, y]) =>
        !rows.some(([left, bottom]) => x >= left - 2 && x <= left + size + 2 && y >= bottom - 2 && y <= bottom + size + 2)).length;
      const lateBodyRangePx = rows.length === 2 && late.every(poses => poses.length === rows.length)
        ? Math.max(...rows.flatMap((_, i) => [0, 1].map(axis => {
          const values = late.map(poses => poses[i][axis]);
          return Math.max(...values) - Math.min(...values);
        })))
        : Infinity;
      counts.push(view.particles());
      const lateSpin = Math.max(...late.flatMap(poses => poses.map(pose => Math.abs(pose[4]))));
      return { counts, bodies: rows.length, water: data.water.length, escaped, lateBodyRangePx, lateSpin };
    }

    if (name === 'pressure-fracture') {
      const plaster = id('plaster');
      const water = id('water');
      const size = 31, wall = 4;
      const mask = Uint8Array.from({ length: size ** 2 }, (_, index) => {
        const x = index % size, y = Math.floor(index / size);
        return Number(x < wall || y < wall || x >= size - wall || y >= size - wall);
      });
      const stamped = view.paint_vessel_world(1, plaster, 43, 28, 15, 3);
      if (!stamped || !view.body(plaster, 102, 4, size, size, mask)) throw Error('could not place both vessels');
      await tick(24);
      const bodyBefore = view.body_trace().split('\n').find(line => line.startsWith('body '));
      if (!bodyBefore) throw Error('falling vessel disappeared before overfill');
      const [, bodyId, x, y, , , , edits, pixels] = bodyBefore.split(' ').map(Number);
      const bx = Math.round(x), by = Math.round(y);
      view.paint(water, 32, 17, 54, 39);
      view.paint(water, bx + 4, by + 4, bx + 27, by + 27);
      await tick(14, true);
      view.paint(water, 35, 20, 51, 36);
      view.paint(water, bx + 7, by + 7, bx + 23, by + 23);
      await tick(72, true);
      const after = JSON.parse(view.vessels_info());
      const original = view.body_trace().split('\n').find(line => line.startsWith('body ' + bodyId + ' '));
      const words = original?.split(' ').map(Number);
      let fixedPixels = 0;
      for (let py = 13; py <= 43; py++) for (let px = 28; px <= 58; px++) {
        fixedPixels += Number(view.material_at(px, py) === plaster);
      }
      return {
        fixedOpened: fixedPixels < stamped,
        bodyBroke: !words || words[7] > edits && words[8] < pixels,
        shards: after.detached_shards, ruptured: after.ruptured_cells, bodies: after.bodies,
      };
    }

    if (name === 'settled-heap') {
      view.paint(id('concrete'), 76, 4, 80, 34);
      view.paint(id('sand'), 40, 8, 75, 20);
      view.paint(id('gravel'), 43, 20, 70, 26);
      view.paint(id('water'), 81, 6, 120, 12);
      await tick(60);
      const early = await motion();
      await tick(480);
      const late = await motion();
      const before = await positions();
      await tick(30);
      const after = await positions();
      view.paint(id('sand'), 56, 42, 64, 46);
      await tick(35);
      const tapped = await motion();
      await tick(360);
      const resettled = await motion();
      return {
        countBefore: early.count, countAfter: late.count,
        earlyP99Mps: early.p99, lateP99Mps: late.p99,
        quietPositionCount: before.length, quietPositionsStable: before.length === after.length && before.every((p, i) => p === after[i]),
        awakeAfterTap: tapped.count - tapped.asleep, resettledP99Mps: resettled.p99,
        awakeShare: (late.count - late.asleep) / late.count,
      };
    }

    view.set_hold_matter(true);
    view.set_wetness(0.7);
    view.set_spawn_temperature(68);
    view.paint(id('sand'), 22, 10, 31, 17);
    view.body(id('wood'), 55, 16, 8, 3, new Uint8Array(24).fill(1));
    await tick();
    if (!view.request_setup_snapshot()) throw Error('initial setup snapshot request refused');
    const ownedReadback = !view.request_print() && view.take_print() === '';
    // Edit the current view while the earlier copy is still on its way.
    view.erase(54, 15, 65, 22);
    const bytes = await poll(view.take_setup_snapshot);
    view.reset();
    const loaded = JSON.parse(view.load_setup_snapshot(bytes));
    await tick(2);
    if (!view.request_pore()) throw Error('restored pore request refused');
    const pore = JSON.parse(await poll(view.take_pore));
    return {
      count: (await motion()).count,
      bodies: JSON.parse(view.vessels_info()).bodies,
      ownedReadback,
      heldWetness: pore.grains.length > 0 && pore.grains.every(row => row[2] > 0.6 && row[2] < 0.8),
      loaded,
    };
  } finally {
    view.free();
  }
}
