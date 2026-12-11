// Run the actual WebGPU pressure, heat, and body bindings with small fixed-tick blob cases.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const output = process.argv[3];
const scale = Number(process.env.JP_BLOB_SCALE ?? 1);
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const scores = {};
  for (const scenario of ['jet', 'pool', 'lava']) {
    const page = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 720, height: 550 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const probe = new URL(`?blob-forces=${scenario}`, base).href;
    await page.route(probe, (route) => route.fulfill({
      contentType: 'text/html',
      body: '<style>body{background:#121820;margin:0;display:grid;place-items:center;height:100vh}canvas{width:672px;height:496px;image-rendering:pixelated}</style><canvas width="168" height="124"></canvas>',
    }));
    await page.goto(probe);
    scores[scenario] = await page.evaluate(async ({ root, scenario, scale }) => {
      const { default: init, GpuView } = await import(new URL('viewer/gpu/jp_webgpu.js', root));
      await init();
      const canvas = document.querySelector('canvas');
      const view = await GpuView.create_sandbox(canvas, 160, 120, 0.015 * scale, 0.015 * scale, 24_000);
      view.game_world(canvas.width, canvas.height);
      const ids = Object.fromEntries(JSON.parse(view.materials()).map((row) => [row.name, row.id]));
      const x = 82;
      const id = view.spawn_blob(x, scenario === 'lava' ? 30 : 22);
      if (id == null) throw new Error('blob could not spawn');
      let peakSpeed = 0;
      const step = async (ticks, hose = false) => {
        const traces = [];
        for (let i = 0; i < ticks; i++) {
          view.sense();
          if (hose) view.frame(1, 55, canvas.height - 14, true, false, 9, ids.water, Math.PI / 2, 12_500 * scale);
          else view.frame(1, 0, 0, false, false, 0, 0, 0, 0);
          const pose = Array.from(view.entity_pose_v1(id));
          const medium = Array.from(view.entity_medium_v1(id));
          const speed = view.vmax();
          peakSpeed = Math.max(peakSpeed, speed);
          if (pose.length !== 8 || ![...pose, ...medium, speed].every(Number.isFinite) || speed > 22 || view.substeps() > 28) {
            throw new Error(`${scenario} exceeded its guard at tick ${view.ticks()}, pose ${pose}, speed ${speed}, substeps ${view.substeps()}`);
          }
          traces.push({ pose, medium });
          await new Promise(requestAnimationFrame);
        }
        return traces;
      };

      if (scenario === 'jet') {
        const initial = (await step(32)).at(-1).pose;
        const moved = await step(42, true);
        const last = moved.at(-1).pose;
        let angle = initial[5];
        let turn = 0;
        for (const { pose } of moved) {
          const step = pose[5] - angle;
          turn += Math.abs(Math.atan2(Math.sin(step), Math.cos(step)));
          angle = pose[5];
        }
        return {
          dx: last[0] - initial[0],
          turn,
          peakForce: Math.max(...moved.map(({ medium }) => medium[4])),
          peakSpeed,
        };
      }
      if (scenario === 'pool') {
        view.spark_world(x, 22, 5);
        const lit = (await step(9)).at(-1).medium[2];
        view.paint(ids.water, 20, 4, 148, 55);
        const trace = await step(Math.round(145 * Math.sqrt(scale)));
        const wet = trace.findIndex(({ medium }) => medium[0] >= 0.75);
        const swimming = trace.slice(Math.max(0, wet));
        return {
          lit,
          wet,
          quenched: swimming.some(({ medium }) => medium[2] === 0),
          rosePx: Math.max(...swimming.map(({ pose }) => pose[1])) - swimming[0].pose[1],
          peakSpeed,
        };
      }
      view.paint(ids.lava, 46, 4, 123, 16);
      const trace = await step(Math.round(220 * Math.sqrt(scale)));
      return {
        peakHeatC: Math.max(...trace.map(({ medium }) => medium[1])),
        peakForce: Math.max(...trace.map(({ medium }) => medium[5])),
        wet: Math.max(...trace.map(({ medium }) => medium[0])),
        lit: trace.some(({ medium }) => medium[2] === 1),
        peakSpeed,
      };
    }, { root: base.href, scenario, scale });
    console.log(scenario, JSON.stringify(scores[scenario]));
    if (output) {
      await mkdir(output, { recursive: true });
      await page.locator('canvas').screenshot({ path: `${output}/${scenario}.png` });
    }
    assert.deepEqual(errors, []);
    await page.close();
  }
  assert.ok(scores.jet.dx > 6 && scores.jet.peakForce > 5, 'hose pressure moved the blob away from the nozzle');
  assert.ok(Math.abs(scores.jet.turn) > 0.15, 'the jet made the blob roll');
  assert.ok(scores.pool.lit && scores.pool.wet >= 0 && scores.pool.quenched && scores.pool.rosePx > 8, 'a lit blob quenches underwater and swims upward');
  assert.ok(scores.lava.wet > 0 && scores.lava.peakForce > 2 && scores.lava.lit && scores.lava.peakHeatC > 150, 'lava pushes and ignites the blob');
} finally {
  await browser.close();
}
