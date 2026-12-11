// node tools/growth-check.mjs [viewer URL]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const probe = new URL('?growth-check', base).href;
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const page = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 1240, height: 800 } });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('crash', () => errors.push('Chromium page crashed'));
  page.on('console', msg => {
    if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(msg.text())) errors.push(msg.text());
  });

  await page.route(probe, route => route.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
  await page.goto(probe);
  const result = await page.evaluate(async (base) => {
    const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
    await mod.default();
    const canvas = document.querySelector('canvas');
    const w = 132, h = 124;
    canvas.width = w + 8;
    canvas.height = h + 4;
    const view = await mod.GpuView.create_sandbox(canvas, w, h, 0.015, 0.015, 4096);
    const ids = Object.fromEntries(JSON.parse(view.materials()).map(row => [row.name, row.id]));
    view.game_world(canvas.width, canvas.height);
    const step = async (n, sense = false) => {
      for (let i = 0; i < n; i += 4) {
        if (sense) view.sense();
        view.frame(Math.min(n - i, 4), 0, 0, false, false, 0, 0, 0, 0);
        if (!Number.isFinite(view.vmax()) || view.vmax() > 12 || view.body_speed() > 12) {
          throw new Error('unsafe simulation speed');
        }
        await new Promise(resolve => requestAnimationFrame(resolve));
      }
    };
    const state = () => [...view.growth_state()];
    const bodies = () => view.body_trace().split('\n').filter(s => s.startsWith('body ')).map(s => s.split(' ').slice(1).map(Number));
    const wait = async (take) => {
      for (let i = 0; i < 180; i++) {
        const data = take();
        if (data) return data;
        await new Promise(resolve => requestAnimationFrame(resolve));
      }
      throw new Error('readback stalled');
    };

    view.paint(ids['packed soil'], 12, 4, 86, 9);
    view.paint(ids.soil, 90, 4, 125, 11);
    await step(48);
    const n = view.particles();
    const placed = [
      view.place_growth_world(0, 34, 9),
      view.place_growth_world(1, 62, 9),
      view.place_growth_world(2, 75, 25),
      view.place_growth_world(1, 109, 10),
    ];
    await step(24, true);
    const early = state();
    await step(144);
    const grown = state();
    const quietCount = view.particles();
    const all = bodies();
    // The pillar is the only free body and came to rest on the rock and packed soil.
    const column = all.find(b => b[7] === 168);

    view.request_setup_snapshot();
    const save = await wait(() => view.take_setup_snapshot());
    view.erase(61, 8, 63, 11);
    await step(4);
    const erased = state();
    view.load_setup_snapshot(save);
    const restored = state();
    const stored = view.particles();

    // Canvas matches the world dimensions, with y down in the brush API.
    view.spark(34, canvas.height - 13, 7);
    const lit = state();
    await step(204);
    const burnt = state();

    view.reset();
    await step(8);
    const reset = [state(), bodies().length, view.particles()];
    view.free();
    return { placed, n, early, grown, quietCount, column, erased, restored, stored, lit, burnt, reset };
  }, base.href);

  console.log(JSON.stringify(result));
  assert.deepEqual(result.placed, [true, true, true, true]);
  assert.equal(result.early[0], 3, 'a plant on loose soil needs the async placement check');
  assert.ok(result.early[2] < result.grown[2], 'stages advance with simulated time');
  assert.deepEqual(result.grown, [3, 0, 12]);
  assert.equal(result.n, 245);
  assert.equal(result.quietCount, result.n, 'roots and growing structures retain soil particles');
  assert.ok(result.column && result.column[2] < 11 && Math.abs(result.column[4]) <= 0.05, 'the pillar settles');
  assert.deepEqual(result.erased, [2, 0, 8]);
  assert.deepEqual(result.restored, result.grown);
  assert.equal(result.stored, result.n);
  assert.deepEqual(result.lit, [3, 1, 12]);
  assert.deepEqual(result.burnt, [2, 0, 8]);
  assert.deepEqual(result.reset, [[0, 0, 0], 0, 0]);
  const growthControls = '#m-growth, #growth-set, #mob-growth, #mob-growth-modal';
  await page.addInitScript(() => {
    localStorage.setItem('jp.prefs', JSON.stringify({ v: 1, mode: 'growth' }));
  });
  for (const url of [base.href, new URL('?full', base).href]) {
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpDebug?.view()?.ticks() >= 4);
    await page.locator('#m-drop.on').waitFor();
    await page.keyboard.press('KeyU');
    assert.equal(await page.locator(growthControls).count(), 0);
    assert.equal(await page.locator('#m-drop.on').count(), 1);
  }
  assert.deepEqual(errors, []);
  console.log('Growth controls and shortcut are disabled in both desktop modes');

  await page.close();
  const phone = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 390, height: 740 }, isMobile: true, hasTouch: true });
  await phone.goto(base.href);
  await phone.waitForFunction(() => document.body.classList.contains('phone') && globalThis.jpDebug?.view()?.ticks() >= 4);
  const skipTour = phone.getByRole('button', { name: 'skip tour' });
  if (await skipTour.isVisible()) await skipTour.tap();
  await phone.locator('#mob-drop.on').waitFor();
  assert.equal(await phone.locator(growthControls).count(), 0);
  console.log('Growth controls are absent from the phone toolbar');
} finally {
  await browser.close();
}
