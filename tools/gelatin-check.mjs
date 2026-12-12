// ADR 0130: elastic compression, a sealed fill, a burst, and desktop and phone placement.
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
function watch(page) {
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', msg => {
    if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(msg.text())) errors.push(msg.text());
  });
}

try {
  const page = await browser.newPage({ viewport: { width: 840, height: 670 }, ignoreHTTPSErrors: true });
  watch(page);
  const probe = new URL('?gelatin-check', base);
  await page.route(probe.href, route => route.fulfill({
    contentType: 'text/html',
    body: '<style>body{margin:0;background:#171e29;display:grid;place-items:center;height:100vh}canvas{width:784px;height:576px;image-rendering:pixelated}</style><canvas width="196" height="144"></canvas>',
  }));
  if (output) {
    await mkdir(output, { recursive: true });
    await page.exposeFunction('still', name => page.locator('canvas').screenshot({ path: output + '/' + name + '.png' }).then(() => {}));
  }
  await page.goto(probe.href);
  const physics = await page.evaluate(async root => {
    const { default: init, GpuView } = await import(new URL('viewer/gpu/jp_webgpu.js', root));
    await init();
    const canvas = document.querySelector('canvas');
    const view = await GpuView.create_sandbox(canvas, 188, 140, 0.015, 0.015, 32_000);
    view.game_world(196, 144);
    const ids = Object.fromEntries(JSON.parse(view.materials()).map(m => [m.name, m.id]));
    const fills = [...view.gelatin_liquids()];
    const state = () => [...view.gelatin_state()];
    const step = async (n, read = () => {}, hose = false) => {
      for (let i = 0; i < n; i++) {
        view.sense();
        if (hose) view.frame(1, 36, canvas.height - 39, true, false, 16, ids.water, Math.PI / 2, 12_500);
        else view.frame(1, 0, 0, false, false, 0, 0, 0, 0);
        if (!Number.isFinite(view.vmax()) || view.vmax() > 18 || view.body_speed() > 20 || view.substeps() > 24) {
          throw new Error('Solver exceeded the motion guard');
        }
        await read();
        await new Promise(requestAnimationFrame);
      }
    };
    const inspect = () => {
      const [broke, released, x, y, area, rest, strain, fill, ...outline] = state();
      return { broke, released, x, y, area, rest, strain, fill, outline };
    };

    view.paint(ids.rock, 6, 5, 183, 16);
    view.paint(ids.rock, 8, 17, 54, 38);
    const refused = view.spawn_gelatin(72, 27, ids.water) == null && view.spawn_gelatin(85, 78, ids.rock) == null;
    const id = view.spawn_gelatin(69, 92, ids.water);
    if (id == null) throw new Error('Cube placement failed');
    await step(12);
    await globalThis.still?.('falling');
    let tilt = 0, least = 92;
    await step(105, () => {
      const r = inspect();
      if (r.broke) throw new Error('Normal ledge drop ruptured the membrane');
      least = Math.min(least, r.y);
      tilt = Math.max(tilt, Math.abs(Math.sin(Math.atan2(r.outline[5] - r.outline[1], r.outline[4] - r.outline[0]))));
    });
    const landed = inspect();
    const sealed = view.particles() === 0;
    await globalThis.still?.('landed');

    view.reset();
    view.paint(ids.rock, 6, 5, 183, 16);
    if (view.spawn_gelatin(98, 83, ids.water) == null) throw new Error('Could not place the rebound fixture');
    let low = 83, rebound = 0;
    await step(85, () => {
      const r = inspect();
      if (r.broke) throw new Error('A normal flat drop ruptured the membrane');
      low = Math.min(low, r.y);
      rebound = Math.max(rebound, r.y - low);
    });
    view.reset();
    if (view.spawn_gelatin(98, 43, ids.water) == null) throw new Error('Could not place the compression fixture');
    await step(32);
    const before = inspect();
    let bytes;
    for (let i = 0; i < 60 && !bytes; i++) {
      view.request_setup_snapshot();
      bytes = view.take_setup_snapshot();
      if (!bytes) await new Promise(requestAnimationFrame);
    }
    if (!bytes) throw new Error('Setup snapshot did not arrive');
    view.reset();
    view.load_setup_snapshot(bytes);
    const loaded = inspect();

    let pressed;
    for (let y = 70; y >= 34 && !inspect().broke; y--) {
      view.paint(ids.rock, 66, y, 134, y + 1);
      await step(3);
      if (y === 57) {
        pressed = inspect();
        await globalThis.still?.('stretched');
      }
    }
    await step(25);
    const after = inspect();
    const particles = view.particles();
    const releasedMaterials = {};
    for (let i = 4, copy = view.copy(); i < copy.length; i += 5) {
      releasedMaterials[copy[i]] = (releasedMaterials[copy[i]] ?? 0) + 1;
    }
    await globalThis.still?.('released');

    view.reset();
    view.erase(6, 4, 183, 138);
    view.paint(ids.rock, 6, 5, 183, 16);
    if (view.spawn_gelatin(87, 43, ids.honey) == null) throw new Error('Could not place the hose fixture');
    await step(25);
    const hoseStart = inspect().x;
    let hoseDx = 0;
    await step(50, () => { hoseDx = Math.max(hoseDx, (inspect().x ?? hoseStart) - hoseStart); }, true);
    return { refused, fills, ids: { water: ids.water, jelly: ids.jelly, honey: ids.honey }, sealed, tilt, least, rebound, landed, before, loaded, pressed, after, particles, releasedMaterials, hoseDx };
  }, base.href);
  console.log(JSON.stringify(physics));
  assert.ok(physics.refused && physics.sealed, 'placement rejects solid fills and occupied space, and the intact fill remains sealed');
  assert.ok([physics.ids.water, physics.ids.jelly, physics.ids.honey].every(id => physics.fills.includes(id)), 'the fill picker uses the solver’s liquids');
  assert.ok(physics.least < 65 && physics.tilt > 0.45, 'the cube falls and tumbles off the ledge');
  assert.ok(physics.rebound > 1, 'contact and elastic recovery produce a rebound');
  assert.equal(physics.loaded.fill, physics.ids.water);
  assert.deepEqual(physics.loaded.outline, physics.before.outline);
  assert.ok(physics.pressed && !physics.pressed.broke && physics.pressed.strain > 0.025 && physics.pressed.area > 0.85 * physics.pressed.rest, 'moderate squeezing deforms the sealed cube');
  const outlineX = physics.pressed.outline.filter((_, i) => i % 2 === 0);
  assert.ok(Math.max(...outlineX) - Math.min(...outlineX) > Math.sqrt(physics.pressed.rest) * 1.12, 'the sides bulge to preserve the fill volume');
  assert.equal(physics.after.broke, 1);
  assert.equal(physics.after.released, physics.before.rest, 'shell and contents both become ordinary particles');
  assert.equal(physics.particles, physics.before.rest, 'ordinary particles retain the square’s fill and membrane count');
  assert.equal(physics.releasedMaterials[physics.ids.water], 44 ** 2, 'the released core retains its selected material');
  assert.equal(physics.releasedMaterials[physics.ids.jelly], 48 ** 2 - 44 ** 2, 'the torn membrane becomes Jelly');
  assert.ok(physics.hoseDx > 2, 'the real water jet transfers momentum to the cube');
  await page.close();

  for (const mobile of [false, true]) {
    const tab = await browser.newPage({
      viewport: mobile ? { width: 390, height: 760 } : { width: 1260, height: 900 },
      isMobile: mobile,
      hasTouch: mobile,
      ignoreHTTPSErrors: true,
    });
    watch(tab);
    await tab.goto(new URL('?start=empty&quality=low', base).href);
    await tab.waitForFunction(() => globalThis.jpDebug?.view()?.gelatin_liquids().length > 0);
    const skipTour = tab.getByRole('button', { name: /skip tour|play now/i });
    if (await skipTour.isVisible()) await skipTour.click();
    let controls = tab.locator('#blob-options');
    if (mobile) {
      await tab.locator('#mob-blob').tap();
      await tab.locator('#mob-tune-btn').tap();
      controls = tab.locator('#mob-blob-options');
    } else {
      await tab.keyboard.press('j');
    }
    await controls.locator('[data-entity-kind]').selectOption('gelatin');
    await controls.locator('[data-gelatin-fill]').selectOption('honey');
    assert.equal(await controls.locator('[data-blob-shape]').isVisible(), false);
    if (output && mobile) await tab.screenshot({ path: output + '/phone-options.png' });
    if (mobile) await tab.keyboard.press('Escape');
    const canvas = tab.locator('.pane canvas:not(.over)');
    const box = await canvas.boundingBox();
    const position = { x: Math.round(box.width * 0.55), y: Math.round(box.height * 0.38) };
    if (mobile) await canvas.tap({ position });
    else await canvas.click({ position });
    await tab.waitForFunction(() => {
      const view = jpDebug.view();
      const honey = JSON.parse(view.materials()).find(m => m.name === 'honey');
      return view.gelatin_state()[7] === honey.id;
    });
    if (!mobile) {
      await tab.locator('#m-drop').click();
      await tab.locator('#palette button', { hasText: /^jelly$/ }).click();
      assert.equal(await tab.locator('#palette button.on', { hasText: /^jelly$/ }).count(), 1);
    }
    await tab.close();
  }
  assert.deepEqual(errors, []);
  console.log('Gelatin placement, liquid selection and the Jelly palette entry passed on desktop and phone');
} finally {
  await browser.close();
}
