// Built-in and custom saves, removable protected walls, props and shaped blobs on the WebGPU viewer.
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
  page.on('pageerror', (err) => errors.push(err.message));
  page.on('console', (msg) => {
    if (/rust panic|While (validating|calling) \[|\[Invalid |device lost|setup load failed/i.test(msg.text())) errors.push(msg.text());
  });
}
try {
  if (output) await mkdir(output, { recursive: true });
  const pi = await browser.newPage({ viewport: { width: 720, height: 550 }, ignoreHTTPSErrors: true });
  watch(pi);
  const probe = new URL('?playground-probe=physics', base).href;
  await pi.route(probe, (route) => route.fulfill({
    contentType: 'text/html',
    body: '<style>body{background:#17202b;margin:0;display:grid;place-items:center;height:100vh}canvas{width:672px;height:496px;image-rendering:pixelated}</style><canvas width="168" height="124"></canvas>',
  }));
  await pi.goto(probe);
  if (output) await pi.exposeFunction('still', (name) => pi.locator('canvas').screenshot({ path: output + '/' + name + '.png' }).then(() => {}));
  const physics = await pi.evaluate(async (root) => {
    const { default: init, GpuView } = await import(new URL('viewer/gpu/jp_webgpu.js', root));
    await init();
    const canvas = document.querySelector('canvas');
    const view = await GpuView.create_sandbox(canvas, 160, 120, 0.015, 0.015, 24_000);
    view.game_world(168, 124);
    const ids = Object.fromEntries(JSON.parse(view.materials()).map((m) => [m.name, m.id]));
    const bodyRows = () => view.body_trace().trim().split('\n').filter((s) => s.startsWith('body ')).map((s) => s.split(' ').slice(1).map(Number));
    const step = async (n, read = () => {}) => {
      for (let i = 0; i < n; i++) {
        view.sense();
        view.frame(1, 0, 0, false, false, 0, 0, 0, 0);
        if (!(view.vmax() <= 22) || view.substeps() > 28) throw new Error('solver guard exceeded');
        read();
        await new Promise(requestAnimationFrame);
      }
    };
    const wall = [view.material_at(80, 2), view.material_at(2, 90), view.material_at(165, 86)];
    view.paint(ids.wood, 76, 1, 84, 3);
    const protectedFromPaint = view.material_at(80, 2) === wall[0];
    const laser = JSON.parse(view.laser_row());
    let reflected = 0;
    await step(30, () => {
      const hit = view.beam(80, 32, -Math.PI / 2, laser.power_max, laser.diameter_min);
      reflected = hit.at(-10);
    });
    view.beam_off();
    const protectedFromHeat = reflected > 0 && view.material_at(80, 3) === wall[0];

    const shapes = [0, 1, 2, 3].map((shape) => view.spawn_blob_shape(24 + 38 * shape, 17, 1, 1, shape));
    if (shapes.some((id) => !Number.isFinite(id))) throw new Error('shape placement failed');
    await step(45);
    const geometry = shapes.map((id) => {
      const p = view.entity_pose_v1(id);
      return { shape: view.entity_shape(id), y: p[1], radius: p[4], grounded: p[7] };
    });
    await globalThis.still?.('blob-shapes');
    view.erase(10, 0, 38, 4);
    let pastEdge = false, y = Infinity, fell = false;
    const recordFall = () => {
      const p = view.entity_pose_v1(shapes[0]);
      if (p.length === 0) { fell = true; return; }
      pastEdge ||= p[1] < -0.5;
      y = Math.min(p[1], y);
    };
    for (let i = 0; i < 30 && !pastEdge && !fell; i++) await step(1, recordFall);
    if (pastEdge) await globalThis.still?.('open-edge');
    await step(18, recordFall);
    const adjacent = view.entity_pose_v1(shapes[1]).length === 8 && view.material_at(64, 2) === wall[0];
    const removed = view.remove_walls();
    const wallsAreGone = view.material_at(2, 90) === 0 && view.material_at(165, 86) === 0 && view.material_at(64, 2) === 0;
    await step(42);

    view.paint(ids.rock, 18, 14, 154, 20);
    for (let x = 110; x < 150; x += 3) {
      view.paint(ids.rock, x, 20, x + 3, 20 + (x - 107) / 3);
    }
    const gentle = view.spawn_prop(0, 42, 30);
    const barrel = view.spawn_prop(1, 130, 41);
    const barrelStartX = bodyRows().find(([id]) => id === barrel)?.[1];
    await step(35);
    const settled = bodyRows();
    const impact = view.spawn_prop(0, 88, 104);
    if ([gentle, barrel, impact].some((id) => !Number.isFinite(id))) throw new Error('prop placement failed');
    const before = bodyRows().find(([id]) => id === impact);
    await globalThis.still?.('prop-drop');
    let caught = false;
    await step(65, () => { caught ||= view.props_broken() > 0; });
    await globalThis.still?.('prop-fragments');
    const after = bodyRows();
    const fragments = after.filter(([id]) => id !== gentle && id !== barrel);
    const fragmentMass = fragments.reduce((mass, row) => mass + row[8], 0);
    return {
      wall, expectedWall: ids['sandbox boundary'], protectedFromPaint, protectedFromHeat, geometry, pastEdge, fell, minY: y, adjacent, removed, wallsAreGone,
      gentle: settled.some(([id]) => id === gentle) && after.some(([id]) => id === gentle),
      barrel: after.some(([id]) => id === barrel), barrelRoll: barrelStartX - (after.find(([id]) => id === barrel)?.[1] ?? barrelStartX), broke: caught && !after.some(([id]) => id === impact),
      fragments: fragments.length, fragmentMass, crateMass: before[8],
    };
  }, base.href);
  console.log('physics', JSON.stringify(physics));
  await pi.close();

  const page = await browser.newPage({ viewport: { width: 1300, height: 790 }, ignoreHTTPSErrors: true });
  watch(page);
  // Keep the custom save isolated in this browser context.
  await page.route('**/notes/setups.php', (route) => route.fulfill({ contentType: 'text/plain', body: 'local fixture' }));
  await page.goto(new URL('?start=empty&quality=low', base).href);
  await page.waitForFunction(() => globalThis.jpDebug?.view()?.entities_supported());
  const skip = page.getByRole('button', { name: /skip tour|play now/i });
  if (await skip.isVisible()) await skip.click();
  const gotIt = page.getByRole('button', { name: 'got it', exact: true });
  if (await gotIt.isVisible()) await gotIt.click();
  const drop = page.locator('#setups-btn');
  const result = [];
  for (const name of ['Levels', 'Platforms', 'Landscape']) {
    await drop.click();
    const row = page.locator('#setups-list [data-preset]').filter({ hasText: name });
    await row.waitFor();
    assert.equal(await row.locator('.setup-del').count(), 0);
    await row.getByRole('option').click();
    await page.waitForFunction((name) => document.querySelector('#setups-btn .now').textContent === name, name);
    await page.waitForFunction(() => JSON.parse(jpDebug.view().setup_summary()).ground_px > 120);
    if (name === 'Landscape') await page.waitForFunction(() => jpDebug.view().particles() > 0);
    result.push(await page.evaluate(() => JSON.parse(jpDebug.view().setup_summary())));
    if (output) await page.screenshot({ path: output + '/' + name.toLowerCase() + '.png' });
  }
  assert.equal(new Set(result.map((v) => v.ground_px)).size, 3);
  assert.ok(result[2].particles > 0, 'Landscape includes its pond');
  assert.equal(await page.evaluate(() => jpDebug.setups.remove('@levels')), false);
  await page.evaluate(() => jpDebug.setups.save('Playground fixture'));
  await drop.click();
  await page.locator('#setups-list [data-id="playground-fixture"]').getByRole('option').click();
  await page.waitForFunction(() => document.querySelector('#setups-btn .now').textContent === 'Playground fixture');
  await drop.click();
  await page.getByRole('button', { name: 'delete Playground fixture' }).click();
  await page.locator('#setups-list [data-id="playground-fixture"]').waitFor({ state: 'detached' });
  assert.equal(await page.locator('#setups-list [data-preset]').count(), 10);
  assert.equal(await page.locator('#setups-list [data-id="@workshop"] .setup-del').count(), 0);
  await page.getByRole('button', { name: 'Remove walls' }).click();
  assert.equal(await page.evaluate(() => jpDebug.view().material_at(2, 2)), 0);
  await page.keyboard.press('j');
  await page.locator('#blob-options [data-blob-shape]').selectOption('3');
  const entity = page.locator('#blob-options [data-entity-kind]');
  await entity.selectOption('barrel');
  assert.equal(await page.locator('#blob-options [data-blob-shape]').isVisible(), false);
  await page.locator('#pause').click();
  const canvas = page.locator('.pane canvas:not(.over)');
  const desktopBox = await canvas.boundingBox();
  await canvas.click({ position: { x: Math.round(desktopBox.width * 0.65), y: Math.round(desktopBox.height * 0.28) } });
  assert.equal(await page.evaluate(() => jpDebug.view().body_trace().split('\n').filter((row) => row.startsWith('body ')).length), 1);
  await entity.selectOption('blob');
  assert.equal(await page.locator('#blob-options [data-blob-shape]').inputValue(), '3');
  await canvas.click({ position: { x: Math.round(desktopBox.width * 0.46), y: Math.round(desktopBox.height * 0.28) } });
  assert.equal(await page.evaluate(() => {
    const view = jpDebug.view();
    const id = Number([...view.body_trace().matchAll(/^body (\d+) /gm)].at(-1)?.[1]);
    return view.entity_shape(id);
  }), 3);
  await page.close();

  const phone = await browser.newPage({ viewport: { width: 390, height: 740 }, isMobile: true, hasTouch: true, ignoreHTTPSErrors: true });
  watch(phone);
  let customListReady;
  const customList = new Promise((resolve) => { customListReady = resolve; });
  await phone.route('**/notes/setups.php', async (route) => {
    await customList;
    await route.fulfill({ contentType: 'text/plain', body: 'local fixture' });
  });
  await phone.goto(new URL('?start=empty&quality=low', base).href);
  await phone.waitForFunction(() => document.body.classList.contains('phone') && globalThis.jpDebug?.view()?.entities_supported());
  const skipPhone = phone.getByRole('button', { name: /skip tour|play now/i });
  if (await skipPhone.isVisible()) await skipPhone.tap();
  await phone.locator('#setups-btn').tap();
  await phone.locator('#setups-list [data-id="@platforms"]').waitFor({ timeout: 5000 });
  assert.equal(await phone.locator('#setups-list [data-preset]').count(), 10);
  customListReady();
  await phone.locator('#setups-list [data-id="@platforms"] button').tap();
  await phone.waitForFunction(() => document.querySelector('#setups-btn .now').textContent === 'Platforms');
  await phone.locator('#mob-blob').tap();
  await phone.locator('#mob-tune-btn').tap();
  const options = phone.locator('#mob-blob-options');
  await options.locator('[data-blob-shape]').selectOption('2');
  await options.locator('[data-entity-kind]').selectOption('crate');
  assert.equal(await options.locator('[data-blob-shape]').isVisible(), false);
  if (output) await phone.screenshot({ path: output + '/phone-options.png' });
  await phone.keyboard.press('Escape');
  const phoneCanvas = phone.locator('.pane canvas:not(.over)');
  const phoneBox = await phoneCanvas.boundingBox();
  await phoneCanvas.tap({ position: { x: Math.round(phoneBox.width * 0.50), y: Math.round(phoneBox.height * 0.20) } });
  await phone.waitForFunction(() => jpDebug.view().body_trace().split('\n').some((row) => row.startsWith('body ')));
  console.log('Presets, protected built-in entries, custom saves and entity options passed on desktop and phone');

  assert.deepEqual(physics.wall, Array(3).fill(physics.expectedWall));
  assert.ok(physics.protectedFromPaint && physics.protectedFromHeat && physics.removed > 0 && physics.wallsAreGone);
  assert.ok(physics.pastEdge && physics.fell && physics.adjacent, 'erasing a gap drops only the blob above it, through the whole frame');
  assert.deepEqual(physics.geometry.map(({ shape }) => shape), [0, 1, 2, 3]);
  assert.ok(physics.geometry[1].y + 1 < physics.geometry[0].y, 'the cube rests on its face rather than a circular hull');
  assert.ok(physics.gentle && physics.barrel && physics.barrelRoll > 5 && physics.broke && physics.fragments === 4);
  assert.ok(Math.abs(physics.fragmentMass - physics.crateMass) <= physics.crateMass * 0.003, 'rigid fragments keep the mass of the crate');
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
