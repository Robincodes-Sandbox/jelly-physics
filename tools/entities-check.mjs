// Exercise the Blob tool and its WebGPU terrain contacts through the viewer.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';

const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/';
const output = process.argv[3];

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  const watchErrors = (p) => {
    p.on('pageerror', (e) => errors.push(e.message));
    p.on('console', (m) => {
      if (m.type() === 'error' || /While (validating|calling) \[|\[Invalid |webgpu failed/i.test(m.text())) errors.push(m.text());
    });
  };
  watchErrors(page);
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpDebug?.view()?.entities_supported());
  const intro = page.getByRole('button', { name: /skip tour|play now/i });
  if (await intro.isVisible()) await intro.click();
  await page.locator('#pause').click();
  const setup = await page.evaluate(() => {
    const { jp, h } = jpDebug.cpu();
    const view = jpDebug.view();
    const w = jp.jp_width(h), height = jp.jp_height(h);
    const rock = JSON.parse(view.materials()).find((m) => m.name === 'rock').id;
    const x = Math.floor(w * 0.59), floor = Math.floor(height * 0.24);
    view.paint(rock, x - 28, floor - 7, x + 29, floor);
    return { w, height, x, floor, spawnY: floor + Math.floor(height * 0.17) };
  });

  const canvas = page.locator('.pane canvas:not(.over)');
  const toClient = async (x, y) => {
    const rect = await canvas.boundingBox();
    return [rect.x + (x + 0.5) * rect.width / setup.w, rect.y + (setup.height - y - 0.5) * rect.height / setup.height];
  };
  const pose = () => page.evaluate((id) => Array.from(jpDebug.view().entity_pose_v1(id)), id);
  const wait = (predicate, ...arg) => page.waitForFunction(predicate, [id, ...arg], { timeout: 15000 });
  async function still(name, x, y) {
    if (!output) return;
    await mkdir(output, { recursive: true });
    const [centreX, centreY] = await toClient(x, y);
    await page.screenshot({ path: `${output}/${name}.png`, clip: { x: Math.round(centreX) - 140, y: Math.round(centreY) - 85, width: 280, height: 170 } });
  }

  await page.keyboard.press('j');
  assert.equal(await page.locator('#m-blob').evaluate((b) => b.classList.contains('on')), true);
  await page.mouse.click(...await toClient(setup.x, setup.spawnY));
  const id = await page.evaluate(() => Number(/^body (\d+) /m.exec(jpDebug.view().body_trace())?.[1]));
  assert.ok(Number.isFinite(id), 'the canvas click created a blob');
  const placed = await pose();
  assert.ok(placed[1] > setup.floor + placed[4]);
  await page.locator('#pause').click();
  await wait(([id]) => jpDebug.view().entity_pose_v1(id)[7] === 1);
  const landed = await pose();
  assert.ok(Math.abs(landed[1] - setup.floor - landed[4]) < 0.5, `landed at ${landed[1]}`);
  await still('1-landed', setup.x, setup.floor + 8);

  await page.evaluate(({ x, floor }) => jpDebug.view().erase(x - 28, floor - 7, x + 29, floor + 2), setup);
  await wait(([id, y]) => jpDebug.view().entity_pose_v1(id)[1] < y, landed[1] - 4);
  const falling = await pose();
  assert.ok(falling[3] < 0 && falling[7] === 0, 'erasing its shelf made the same blob fall');
  await still('2-falling', setup.x, falling[1]);

  await wait(([id]) => jpDebug.view().entity_pose_v1(id)[7] === 1);
  const beforePush = await pose();
  await page.keyboard.down('Alt');
  await page.mouse.move(...await toClient(Math.round(beforePush[0] - beforePush[4]), Math.round(beforePush[1])));
  await page.mouse.down();
  await wait(([id, x]) => jpDebug.view().entity_pose_v1(id)[0] > x, beforePush[0] + 6);
  await page.mouse.up();
  await page.keyboard.up('Alt');
  const pushed = await pose();
  await page.mouse.move(0, 0);
  await still('3-pushed', pushed[0], pushed[1] + 10);

  assert.ok(pushed.every(Number.isFinite));
  assert.equal(await page.evaluate(() => jpDebug.view().particles()), 0, 'the brush creates no matter from the blob');
  await page.locator('#pause').click();
  const impact = await page.evaluate((id) => {
    const view = jpDebug.view();
    const [x, y, vx, , radius] = view.entity_pose_v1(id);
    view.game_seed(1);
    view.fire(0, x - 3 * radius, y - 0.2 * radius, 0);
    view.fly();
    view.step(0, 0, false, false, 0, 0, 0, 0);
    const after = Array.from(view.entity_pose_v1(id));
    return { dv: after[2] - vx, pose: after };
  }, id);
  assert.ok(impact.dv > 0 && impact.pose.every(Number.isFinite), `the same blob took the impact, dv=${impact.dv}`);
  const bed = await page.evaluate(({ w }) => {
    const view = jpDebug.view();
    const materials = JSON.parse(view.materials());
    const rock = materials.find((m) => m.name === 'rock').id, sand = materials.find((m) => m.name === 'sand').id;
    const x = Math.floor(w * 0.79);
    view.paint(rock, x - 26, 4, x - 22, 32);
    view.paint(rock, x + 22, 4, x + 26, 32);
    view.paint(sand, x - 22, 4, x + 22, 24);
    return { x, ready: view.ticks() + 40 };
  }, setup);
  await page.locator('#pause').click();
  await page.waitForFunction((tick) => jpDebug.view().ticks() >= tick, bed.ready);
  const onSand = await page.evaluate(({ x }) => jpDebug.view().spawn_blob(x, 55), bed);
  assert.ok(Number.isFinite(onSand), 'placed a second blob above the sand bed');
  await page.waitForFunction((id) => jpDebug.view().entity_pose_v1(id)[7] === 1, onSand);
  const granular = await page.evaluate((id) => Array.from(jpDebug.view().entity_pose_v1(id)), onSand);
  assert.ok(granular[1] > 4 + granular[4] + 5, `sand supported the blob at y=${granular[1]}`);
  await page.evaluate(({ x, y }) => jpDebug.view().erase(x - 22, 4, x + 22, y), { x: bed.x, y: Math.floor(granular[1] - granular[4] / 2) });
  await page.waitForFunction(([id, y]) => jpDebug.view().entity_pose_v1(id)[1] < y, [onSand, granular[1] - 4]);
  await page.locator('#pause').click();
  const restored = await page.evaluate(async () => {
    const view = jpDebug.view();
    for (let i = 0; i < 180; i++) {
      if (view.request_setup_snapshot()) {
        const bytes = view.take_setup_snapshot();
        if (bytes) {
          const result = JSON.parse(view.load_setup_snapshot(bytes));
          return result.bodies === 0 && !view.entities_active();
        }
      }
      await new Promise(requestAnimationFrame);
    }
    return false;
  });
  assert.ok(restored, 'loading a setup clears live blobs and leaves no rigid copies');
  assert.deepEqual(errors, []);
  console.log(`blob ${id} landed at y=${landed[1].toFixed(2)}, fell to y=${falling[1].toFixed(2)}, moved ${(pushed[0] - beforePush[0]).toFixed(2)} px under the brush and took an impact of Δvx=${impact.dv.toFixed(3)} m/s`);
  console.log(`sand supported blob ${onSand} at y=${granular[1].toFixed(2)} px. It fell after the sand was erased.`);
  await page.close();

  const phone = await browser.newPage({ ignoreHTTPSErrors: true, viewport: { width: 390, height: 740 }, isMobile: true, hasTouch: true });
  watchErrors(phone);
  const phoneUrl = new URL(url);
  phoneUrl.searchParams.delete('full');
  await phone.goto(phoneUrl.href);
  await phone.waitForFunction(() => document.body.classList.contains('phone') && globalThis.jpDebug?.view()?.ticks() >= 4);
  const skipTour = phone.getByRole('button', { name: 'skip tour' });
  if (await skipTour.isVisible()) await skipTour.tap();
  await phone.locator('#mob-blob').tap();
  await phone.locator('#mob-blob.on').waitFor();
  const field = await phone.locator('.pane canvas:not(.over)').boundingBox();
  await phone.touchscreen.tap(field.x + field.width * 0.55, field.y + field.height * 0.45);
  await phone.waitForFunction(() => jpDebug.view().entities_active());
  assert.deepEqual(errors, []);
  console.log('Setup reload cleared the blob cast. Phone toolbar placement passed.');
} finally {
  await browser.close();
}
