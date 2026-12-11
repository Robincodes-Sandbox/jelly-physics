// Real WebGPU material contacts and cover, with an eight-blob host time sample.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const output = process.argv[3];
const baseline = process.env.JP_BLOB_BASELINE === '1';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  if (output) await mkdir(output, { recursive: true });
  const scores = {};
  for (const scenario of ['cover', 'soil', 'sand', 'honey', 'water', 'cast']) {
    const page = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 720, height: 550 } });
    const errors = [];
    page.on('pageerror', (err) => errors.push(err.message));
    page.on('console', (msg) => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(msg.text())) errors.push(msg.text());
    });
    const probe = new URL('?blob-grip=' + scenario, base).href;
    await page.route(probe, (route) => route.fulfill({
      contentType: 'text/html',
      body: '<style>body{background:#131920;margin:0;display:grid;place-items:center;height:100vh}canvas{width:672px;height:auto;image-rendering:pixelated}</style><canvas></canvas>',
    }));
    await page.goto(probe);
    if (output) await page.exposeFunction('gripStill', (name) => page.locator('canvas').screenshot({ path: output + '/' + name + '.png' }).then(() => {}));
    scores[scenario] = await page.evaluate(async ({ root, scenario }) => {
      const { default: init, GpuView } = await import(new URL('viewer/gpu/jp_webgpu.js', root));
      await init();
      const canvas = document.querySelector('canvas');
      const cast = scenario === 'cast';
      const [w, h, s] = cast ? [256, 156, 0.0075] : [160, 120, 0.015];
      const density = cast ? 2 : 1;
      canvas.width = w + 8 * density;
      canvas.height = h + 4 * density;
      const started = performance.now();
      const view = await GpuView.create_sandbox(canvas, w / density, h / density, s, 0.015, 24_000);
      const startMs = performance.now() - started;
      view.game_world(canvas.width, canvas.height);
      const mat = Object.fromEntries(JSON.parse(view.materials()).map((row) => [row.name, row.id]));
      const pose = (id) => {
        const p = view.entity_pose_v1(id);
        if (p.length !== 8 || !p.every(Number.isFinite)) throw new Error('missing or invalid blob ' + id + ' at tick ' + view.ticks());
        return p;
      };
      const timing = [];
      let maxSpeed = 0, maxSubsteps = 0;
      const step = async (n, after, push) => {
        for (let i = 0; i < n; i++) {
          const brush = push?.();
          const from = performance.now();
          view.sense();
          view.frame(1, brush?.[0] ?? 0, brush ? canvas.height - brush[1] : 0, false, !!brush, 14, 0, 0, 0);
          timing.push(performance.now() - from);
          maxSpeed = Math.max(maxSpeed, view.vmax());
          maxSubsteps = Math.max(maxSubsteps, view.substeps());
          if (!(maxSpeed <= 22) || maxSubsteps > 28) throw new Error('solver guard exceeded at tick ' + view.ticks());
          const shot = after?.();
          await new Promise(requestAnimationFrame);
          if (shot) await globalThis.gripStill?.(shot);
        }
      };
      if (cast) {
        view.paint(mat.steel, 10, 4, 246, 10);
        const ids = [];
        for (const [x, y] of [[32, 33], [96, 33], [160, 33], [224, 33], [32, 100], [96, 100], [160, 100], [224, 100]]) {
          ids.push(view.spawn_blob_variant(x, y, 2, 1));
        }
        await step(30, () => ids.forEach(pose));
        timing.length = 0;
        await step(180, () => ids.forEach(pose));
        const rank = (p) => timing[Math.floor(p * timing.length)];
        timing.sort((a, b) => a - b);
        return { count: ids.length, startMs, hostMedianMs: rank(0.5), hostP95Ms: rank(0.95), maxSpeed, maxSubsteps };
      }

      view.paint(mat.steel, 15, 15, 145, 24);
      const id = view.spawn_blob(68, 33);
      await step(14);
      const initial = pose(id);
      if (scenario === 'cover') {
        let maxRise = 0, maxUnphysicalRise = 0, last = initial;
        const watch = () => {
          const current = pose(id);
          const dy = current[1] - last[1];
          maxRise = Math.max(maxRise, dy);
          maxUnphysicalRise = Math.max(maxUnphysicalRise, dy - Math.max(0, last[3], current[3]) / (60 * s));
          last = current;
        };
        view.paint(mat.soil, 48, 35, 88, 63);
        await step(50, watch);
        await globalThis.gripStill?.('soil-cover');
        const loose = { maxRise, maxUnphysicalRise };
        const dry = view.spawn_blob(117, 32.1);
        await step(6);
        const before = pose(dry);
        view.paint(mat.rock, 98, 24, 136, Math.ceil(before[1] + 3));
        await step(10);
        const buried = pose(dry);
        await globalThis.gripStill?.('solid-cover');
        const fixedShift = Math.hypot(buried[0] - before[0], buried[1] - before[1]);
        view.erase(98, 24, 136, Math.ceil(before[1] + 4));
        await step(12);
        const cleared = pose(dry);
        await globalThis.gripStill?.('after-clearing');
        view.paint(mat.rock, 98, 24, 136, 62);
        await step(3);
        view.reset();
        await step(3);
        return { ...loose, fixedShift, frozenVy: buried[3], clearedY: cleared[1], radius: cleared[4], resetBodies: view.body_trace() };
      }

      // A small patch lands on the exposed shoulder. Follow actual particles while the blob rolls away from the pour.
      view.paint(mat[scenario], 63, 40, 72, 45);
      const originalX = initial[0];
      let strokeDrag = 0, nearAtRest = 0, carried = 0, travelled = 0, latest = -1, contactForce = 0, pictured = false;
      const countNear = (x, y, radius) => {
        const copy = view.copy();
        let near = 0;
        for (let k = 0; k < copy.length; k += 5) {
          const dx = copy[k] - x, dy = copy[k + 1] - y;
          if (copy[k + 4] === mat[scenario] && dy > 1 && dx * dx + dy * dy <= (radius + 2.5) ** 2) near++;
        }
        return near;
      };
      await step(20, () => {
        const [x, y, , , radius] = pose(id);
        nearAtRest = Math.max(nearAtRest, countNear(x, y, radius));
      });
      await step(38, () => {
        const [x, y, vx, , radius, angle] = pose(id);
        const medium = view.entity_medium_v1(id);
        travelled = Math.max(travelled, x - originalX);
        strokeDrag = Math.max(strokeDrag, Math.abs(angle));
        contactForce = Math.max(contactForce, Math.hypot(medium[4], medium[5]));
        const copyTick = view.copy_tick();
        if (copyTick === latest || travelled < radius || vx < 0.1) return;
        latest = copyTick;
        carried = Math.max(carried, countNear(x, y, radius));
        if (!pictured && travelled >= 13) {
          pictured = true;
          return scenario + '-moving';
        }
      }, () => {
        const [x, y] = pose(id);
        return x - originalX < 38 ? [x - 6, y] : null;
      });
      return { nearAtRest, carried, travelled, strokeDrag, contactForce, particles: view.particles(), maxSpeed, maxSubsteps };
    }, { root: base.href, scenario });
    console.log(scenario, JSON.stringify(scores[scenario]));
    if (output) await page.locator('canvas').screenshot({ path: output + '/' + scenario + '.png' });
    assert.deepEqual(errors, []);
    await page.close();
  }
  if (!baseline) {
    const { cover, soil, sand, honey, water, cast } = scores;
    assert.ok(cover.fixedShift < 0.01 && cover.frozenVy === 0 && cover.maxUnphysicalRise <= 1.5, 'the cast cannot be displaced by an overlapping cover');
    assert.ok(cover.clearedY >= 24 + cover.radius - 0.5, 'the same blob resumes above the original floor');
    assert.equal(cover.resetBodies, '', 'reset removes a buried blob and its mask');
    assert.ok(soil.nearAtRest > 0 && soil.carried > 10 && soil.travelled > 12, 'a moving blob carries real cohesive grains from the contact patch');
    assert.ok(sand.carried < sand.particles && sand.contactForce > 0 && sand.travelled > 12, 'dry grains exchange force and shed as the blob rolls');
    assert.ok(honey.nearAtRest > 0 && honey.carried > water.carried && honey.travelled > 12, 'viscous liquid stays with moving skin longer than water');
    assert.equal(cast.count, 8);
  }
} finally {
  await browser.close();
}
