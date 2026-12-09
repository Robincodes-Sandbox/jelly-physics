// node tools/render-check.mjs [viewer URL] [baseline viewer URL]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const baseline = process.argv[3] && new URL(process.argv[3]);
const added = ['dunes', 'aurora', 'city', 'coast', 'ruins', 'cavern', 'observatory'];
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const errors = [];
async function page(options = {}) {
  const p = await browser.newPage({ ignoreHTTPSErrors: true, ...options });
  p.on('pageerror', e => errors.push(e.message));
  p.on('crash', () => errors.push('Chromium page crashed'));
  p.on('console', m => {
    if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
  });
  return p;
}

async function particlePasses(url) {
  const p = await page();
  const probe = new URL('?render-check', url).href;
  await p.route(probe, route => route.fulfill({ contentType: 'text/html', body: '<canvas width="128" height="124"></canvas>' }));
  await p.goto(probe);
  const result = await p.evaluate(async root => {
    const pipelines = new WeakMap(), active = new WeakMap();
    const watch = new Set(['splat', 'spray']);
    let groups = {};
    const make = GPUDevice.prototype.createComputePipeline;
    GPUDevice.prototype.createComputePipeline = function (desc) {
      const pipeline = make.call(this, desc);
      pipelines.set(pipeline, desc.compute.entryPoint);
      return pipeline;
    };
    const bind = GPUComputePassEncoder.prototype.setPipeline;
    GPUComputePassEncoder.prototype.setPipeline = function (pipeline) {
      active.set(this, pipelines.get(pipeline));
      return bind.call(this, pipeline);
    };
    const dispatch = GPUComputePassEncoder.prototype.dispatchWorkgroups;
    GPUComputePassEncoder.prototype.dispatchWorkgroups = function (x, y = 1, z = 1) {
      const name = active.get(this);
      if (watch.has(name)) groups[name] = x * y * z;
      return dispatch.call(this, x, y, z);
    };
    const mod = await import(new URL('viewer/gpu/jp_webgpu.js', root).href);
    await mod.default();
    const view = await mod.GpuView.create_sandbox(document.querySelector('canvas'), 120, 120, 0.015, 0.015, 262144);
    view.game_world(128, 124);
    const water = JSON.parse(view.materials()).find(m => m.name === 'water').id;
    const frame = ticks => view.frame(ticks, 0, 0, false, false, 0, 0, 0, 0);
    frame(0);
    const empty = groups;
    groups = {};
    view.set_hold_matter(true);
    view.paint(water, 20, 16, 40, 36);
    frame(1);
    const poured = groups;
    groups = {};
    view.reset();
    frame(0);
    const reset = groups;
    view.free();
    return { empty, poured, reset };
  }, url.href);
  await p.close();
  return result;
}

try {
  if (baseline) console.log('baseline workgroups', JSON.stringify(await particlePasses(baseline)));
  const result = await particlePasses(base);
  console.log('rendering workgroups', JSON.stringify(result));
  assert.deepEqual(result, {
    empty: { splat: 1, spray: 1 },
    poured: { splat: 2, spray: 2 },
    reset: { splat: 1, spray: 1 },
  });
  for (const options of [{ viewport: { width: 1280, height: 800 } }, { viewport: { width: 390, height: 740 }, isMobile: true, hasTouch: true }]) {
    const p = await page(options);
    await p.goto(base.href);
    await p.waitForFunction(() => globalThis.jpBackdrop?.on && globalThis.jpDebug?.view()?.ticks() >= 4);
    const tour = p.getByRole('button', { name: 'skip tour' });
    if (await tour.isVisible()) await tour.click();
    await p.locator('#pause').click();
    const start = await p.evaluate(() => jpDebug.view().ticks());
    const dropdown = p.getByRole('button', { name: 'backdrop', exact: true });
    const optionsList = p.locator('#bkd [role=option]');
    assert.equal(await optionsList.count(), 13);
    assert.equal(await p.locator('#bkd-btns').count(), 0);
    assert.equal(await p.locator('.pane canvas:not(.over)').count(), 1);
    assert.equal(await dropdown.getAttribute('aria-expanded'), 'false');
    if (!options.hasTouch) {
      await dropdown.focus();
      await p.keyboard.press('Enter');
      await p.keyboard.press('ArrowDown');
      await p.keyboard.press('Escape');
      assert.equal(await dropdown.getAttribute('aria-expanded'), 'false');
    }
    const viewNames = options.hasTouch ? ['observatory'] : added;
    for (const name of viewNames) {
      await dropdown.click();
      await p.locator(`#bkd [data-value="${name}"]`).click();
      await p.waitForFunction(name => jpBackdrop.name === name && jpBackdrop.layers === 3 && jpBackdrop.animated === 0, name);
      assert.equal(await dropdown.getAttribute('aria-expanded'), 'false');
    }
    assert.equal(await p.evaluate(() => jpDebug.view().ticks()), start, 'changing backdrop preserves the simulation');
    await p.waitForFunction(() => JSON.parse(localStorage.getItem('jp.prefs.simple'))?.backdrop === 'observatory');
    await p.reload();
    await p.waitForFunction(() => jpBackdrop?.on && jpBackdrop.name === 'observatory');
    await p.emulateMedia({ reducedMotion: 'reduce' });
    await p.evaluate(() => { jpBackdrop.series.length = 0; });
    await p.mouse.move(18, 350);
    await p.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.deepEqual(await p.evaluate(() => jpBackdrop.series), []);

    await p.close();
  }
  assert.deepEqual(errors, []);
  console.log('All new backdrops, desktop keyboard, phone dropdown, and saved choice passed.');
} finally {
  await browser.close();
}
