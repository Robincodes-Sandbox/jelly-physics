// Fixed-tick contact cases on the production WebGPU sandbox, followed by both toolbars.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const output = process.argv[3];
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const errors = [];
const watch = (page) => {
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
  });
};

try {
  if (output) await mkdir(output, { recursive: true });
  const scores = {};
  for (const scenario of ['pair', 'beds', 'cover', 'pool']) {
    const page = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 720, height: 550 } });
    watch(page);
    const probe = new URL('?blob-contacts=' + scenario, base).href;
    await page.route(probe, (route) => route.fulfill({
      contentType: 'text/html',
      body: '<style>body{background:#121820;margin:0;display:grid;place-items:center;height:100vh}canvas{width:672px;height:496px;image-rendering:pixelated}</style><canvas width="168" height="124"></canvas>',
    }));
    await page.goto(probe);
    if (output) await page.exposeFunction('blobStill', (name) => page.locator('canvas').screenshot({ path: output + '/' + name + '.png' }).then(() => {}));
    scores[scenario] = await page.evaluate(async ({ root, scenario }) => {
      const { default: init, GpuView } = await import(new URL('viewer/gpu/jp_webgpu.js', root));
      await init();
      const canvas = document.querySelector('canvas');
      const view = await GpuView.create_sandbox(canvas, 160, 120, 0.015, 0.015, 24_000);
      view.game_world(canvas.width, canvas.height);
      const material = Object.fromEntries(JSON.parse(view.materials()).map((row) => [row.name, row.id]));
      const spawn = (x, y, size = 1) => {
        const id = view.spawn_blob_variant(x, y, size, 1);
        if (id === undefined) throw new Error('failed to place blob at ' + [x, y]);
        return id;
      };
      const sample = (id) => {
        const p = Array.from(view.entity_pose_v1(id));
        const m = Array.from(view.entity_medium_v1(id));
        const profile = Array.from(view.entity_profile_v1(id));
        if (p.length !== 8 || ![...p, ...m, ...profile].every(Number.isFinite)) {
          throw new Error('invalid blob sample at tick ' + view.ticks());
        }
        return { p, m, profile };
      };
      const tick = async (n, read = () => null, stills = {}) => {
        const trace = [];
        for (let i = 0; i < n; i++) {
          view.sense();
          view.frame(1, 0, 0, false, false, 0, 0, 0, 0);
          if (!(view.vmax() <= 22) || view.substeps() > 28) {
            throw new Error('solver guard exceeded at tick ' + view.ticks());
          }
          trace.push(read());
          await new Promise(requestAnimationFrame);
          if (stills[i]) await globalThis.blobStill?.(stills[i]);
        }
        return trace;
      };

      if (scenario === 'pair') {
        view.paint(material.steel, 30, 10, 130, 20);
        const lower = spawn(80, 31.3, 2);
        await tick(10);
        const upper = spawn(80, 54, 0);
        const trace = await tick(34, () => [sample(lower), sample(upper)], { 3: 'pair-fall', 7: 'pair-contact', 14: 'pair-rebound' });
        const gap = trace.map(([a, b]) => Math.hypot(a.p[0] - b.p[0], a.p[1] - b.p[1]) - a.p[4] - b.p[4]);
        const impact = gap.findIndex((d) => d < 0.4);
        const after = trace.slice(Math.max(0, impact), impact + 10);
        return {
          impact, minGap: Math.min(...gap), lowerY: Math.min(...trace.map(([a]) => a.p[1])),
          rebound: Math.max(...after.map(([, b]) => b.p[3])),
          squash: Math.max(...after.map(([, b]) => b.p[6])),
          sizes: trace[0].map(({ p }) => p[4]), colours: trace[0].map(({ profile }) => profile.slice(5)),
        };
      }
      if (scenario === 'beds') {
        view.paint(material.steel, 19, 10, 63, 20);
        const snow = JSON.parse(view.shape(material.snow, 95, 10, 44, 10, new Uint8Array(440).fill(1), 0, 0, -5, -5, true));
        if (snow.made !== 'held') throw new Error('snow bed should be held for a level impact comparison');
        const steel = view.spawn_blob(41, 54);
        const soft = view.spawn_blob(117, 54);
        const trace = await tick(37, () => [sample(steel), sample(soft)]);
        return {
          bounce: [0, 1].map((i) => Math.max(...trace.map((row) => row[i].p[3]))),
          bottom: [0, 1].map((i) => Math.min(...trace.map((row) => row[i].p[1] - row[i].p[4]))),
        };
      }
      if (scenario === 'cover') {
        view.paint(material.rock, 45, 8, 115, 16);
        const id = spawn(80, 24.1);
        await tick(12);
        view.paint(material.sand, 54, 31, 106, 49);
        const fallingSand = await tick(74, () => sample(id), { 17: 'cover-sand' });
        const sand = view.particles();
        view.paint(material.rock, 48, 16, 112, 60);
        const buried = await tick(8, () => sample(id));
        view.erase(48, 16, 112, 63);
        const open = await tick(12, () => sample(id));
        return {
          sand,
          sandForce: Math.max(...fallingSand.map(({ m }) => Math.hypot(m[4], m[5]))),
          minFloorGap: Math.min(...fallingSand.map(({ p }) => p[1] - p[4] - 16)),
          buriedSpeed: Math.max(...buried.map(({ p }) => Math.hypot(p[2], p[3]))),
          openDistance: Math.hypot(open.at(-1).p[0] - buried[0].p[0], open.at(-1).p[1] - buried[0].p[1]),
          groundedAfter: open.at(-1).p[7],
        };
      }

      view.paint(material.steel, 65, 0, 95, 92);
      view.paint(material.steel, 61, 91, 65, 116);
      view.paint(material.steel, 95, 91, 99, 116);
      view.paint(material.water, 4, 4, 65, 52);
      view.paint(material.water, 95, 4, 156, 52);
      await tick(90);
      const light = spawn(34, 60);
      spawn(72, 104, 0);
      spawn(86, 104, 0);
      const dense = spawn(126, 60);
      const depth = (x, y) => {
        const columns = [-18, -14, 14, 18].map((dx) => {
          for (let py = 72; py >= 4; py--) {
            if (view.material_at(x + dx, py) === material.water && view.material_at(x + dx, py - 1) === material.water) return py + 1;
          }
          return 4;
        });
        return columns.reduce((a, b) => a + b) / columns.length - y;
      };
      const trace = await tick(260, () => {
        return [light, dense].map((id, i) => {
          const info = sample(id);
          return { ...info, depth: depth(i === 0 ? 34 : 126, info.p[1]) };
        });
      });
      const measure = (i) => {
        const recent = trace.slice(-60).map((row) => row[i]);
        const radius = recent[0].p[4];
        return {
          density: recent[0].profile[0], radius,
          minY: Math.min(...trace.map((row) => row[i].p[1])),
          depth: recent.reduce((sum, row) => sum + row.depth, 0) / recent.length,
          floated: recent.filter((row) => Math.abs(row.depth) <= radius + 2 && !row.profile[4]).length,
          meanWet: recent.reduce((sum, row) => sum + row.m[0], 0) / recent.length,
          paddled: recent.filter(({ profile }) => profile[4]).length,
          swamUp: trace.some((row) => row[i].profile[4] && row[i].m[0] >= 0.75 && row[i].p[3] > 0.2),
        };
      };
      return { light: measure(0), dense: measure(1) };
    }, { root: base.href, scenario });
    console.log(scenario, JSON.stringify(scores[scenario]));
    if (output) await page.locator('canvas').screenshot({ path: output + '/' + scenario + '.png' });
    await page.close();
  }

  for (const phone of [false, true]) {
    const page = await browser.newPage({
      ignoreHTTPSErrors: true, viewport: phone ? { width: 390, height: 740 } : { width: 1100, height: 820 }, isMobile: phone, hasTouch: phone,
    });
    watch(page);
    await page.goto(new URL('?start=empty&quality=low', base).href);
    await page.waitForFunction(() => globalThis.jpDebug?.view()?.entities_supported());
    const skip = page.getByRole('button', { name: /skip tour|play now/i });
    if (await skip.isVisible()) await skip.click();
    await page.locator('#pause').click();
    if (phone) {
      await page.locator('#mob-blob').tap();
      await page.locator('#mob-tune-btn').tap();
    } else {
      await page.keyboard.press('j');
    }
    const options = page.locator(phone ? '#mob-blob-options' : '#blob-options');
    await options.locator('[data-blob-size]').selectOption(phone ? '0' : '2');
    await options.locator('[data-blob-colour]').uncheck();
    if (output) await page.screenshot({ path: output + '/' + (phone ? 'phone' : 'desktop') + '.png' });
    if (phone) await page.keyboard.press('Escape');
    const canvas = page.locator('.pane canvas:not(.over)');
    const box = await canvas.boundingBox();
    const pos = { x: Math.round(box.width * 0.58), y: Math.round(box.height * 0.34) };
    if (phone) await canvas.tap({ position: pos });
    else await canvas.click({ position: pos });
    const placed = await page.evaluate(() => {
      const view = jpDebug.view();
      const id = Number(/^body (\d+) /m.exec(view.body_trace())?.[1]);
      return Number.isFinite(id) ? [view.entity_pose_v1(id)[4], ...view.entity_profile_v1(id).slice(5)] : [];
    });
    assert.equal(placed.length, 4, 'the selected tool spawned a blob from the canvas');
    assert.deepEqual(placed.slice(1), [143, 222, 86], 'turning random colour off selected green');
    const reference = await page.evaluate(() => {
      const view = jpDebug.view();
      const { jp, h } = jpDebug.cpu();
      const id = view.spawn_blob(jp.jp_width(h) * 0.35, jp.jp_height(h) * 0.66);
      return view.entity_pose_v1(id)[4];
    });
    assert.ok(Math.abs(placed[0] / reference - (phone ? 0.7 : 1.4)) < 1e-5, 'toolbar size changed the collider radius');
    console.log(phone ? 'phone controls passed' : 'desktop controls passed');
    await page.close();
  }

  const { pair, beds, cover, pool } = scores;
  assert.ok(pair.impact >= 0 && pair.minGap > -0.35 && pair.lowerY > 31 && pair.rebound > 0.2 && pair.squash > 0.14, 'unequal blobs separate, compress, and bounce on their contact');
  assert.ok(pair.sizes[0] > pair.sizes[1]);
  assert.notDeepEqual(...pair.colours);
  assert.ok(beds.bounce[0] > beds.bounce[1] + 0.5 && beds.bottom.every((y) => y >= 19.97 && y < 20.5), 'steel returns more impact speed than snow and neither is penetrated');
  assert.ok(cover.sand > 0 && cover.sandForce > 0.5 && cover.minFloorGap >= -0.1 && cover.buriedSpeed === 0 && (cover.openDistance > 0.2 || cover.groundedAfter === 1), 'loose sand exerts a force and a solid cover holds the actor until cleared');
  assert.ok(pool.light.density < 1000 && Math.abs(pool.light.depth) < pool.light.radius * 0.9 && pool.light.meanWet > 0.25 && pool.light.meanWet < 0.9 && pool.light.floated >= 45, 'the light blob floats at the surface without paddling');
  assert.ok(pool.dense.density > 1000 && pool.dense.minY < pool.light.minY && pool.dense.swamUp, 'the dense blob sinks deeper and can swim back up');
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
