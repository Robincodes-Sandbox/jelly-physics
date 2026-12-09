// WebGPU regression for vessel sensing, quick Spark taps and a blast chain that paused the viewer.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/vessels/');
url.searchParams.set('full', '');
url.searchParams.set('scale', '1');

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('crash', () => errors.push('Chromium page crashed'));
  page.on('console', (message) => {
    if (/rust panic|webgpu failed|While (validating|calling) \[|\[Invalid /i.test(message.text())) errors.push(message.text());
  });
  await page.goto(url.href);
  await page.waitForFunction(() => globalThis.jpDebug?.view());

  const material = (name) => page.evaluate((name) => (
    JSON.parse(jpDebug.view().materials()).find((row) => row.name === name)?.id ?? 0
  ), name);
  const [water, concrete, c4, wood, nitro] = await Promise.all(
    ['water', 'concrete', 'c4', 'wood', 'nitroglycerin'].map(material),
  );
  assert.ok(water && concrete && c4 && wood && nitro, 'the viewer has all test materials');

  await page.evaluate(({ water, concrete }) => {
    const v = jpDebug.view();
    v.paint_vessel_world(2, concrete, 200, 120, 28, 5);
    v.paint(water, 183, 100, 217, 123);
  }, { water, concrete });
  await page.waitForFunction(() => jpDebug.view().particles() > 700);
  assert.equal(await page.evaluate(() => jpDebug.view().vessels_busy()), false, 'an open cup has no cavity to sense');

  await page.evaluate((solid) => jpDebug.view().paint(solid, 172, 144, 229, 149), concrete);
  assert.equal(await page.evaluate(() => jpDebug.view().vessels_busy()), true, 'closing a drawn cup enables pressure sensing');
  await page.evaluate(() => jpDebug.view().erase(196, 144, 204, 149));
  assert.equal(await page.evaluate(() => jpDebug.view().vessels_busy()), false, 'opening the roof vents the cavity');
  console.log('ok  open, sealed, and vented cavity sensing');

  await page.evaluate((c4) => jpDebug.view().paint(c4, 195, 101, 205, 104), c4);
  await page.waitForFunction(() => JSON.parse(jpDebug.view().explosives_stats()).energetic_px >= 20);
  await page.locator('#m-spark').click();
  await page.evaluate(() => {
    const { jp, h } = jpDebug.cpu();
    const canvas = document.querySelector('.pane canvas:not(.over)');
    const bounds = canvas.getBoundingClientRect();
    const click = {
      clientX: bounds.left + bounds.width * 200.5 / jp.jp_width(h),
      clientY: bounds.top + bounds.height * (1 - 98.5 / jp.jp_height(h)),
      button: 0, pointerId: 1, isPrimary: true,
    };
    // Dispatch both ends of the tap in the same task, between two animation frames.
    const capture = canvas.setPointerCapture;
    canvas.setPointerCapture = () => {};
    canvas.dispatchEvent(new PointerEvent('pointerdown', click));
    canvas.dispatchEvent(new PointerEvent('pointerup', click));
    canvas.setPointerCapture = capture;
  });
  await page.waitForFunction(() => JSON.parse(jpDebug.view().explosives_stats()).c4_blasts > 0);
  console.log('ok  Spark tap between animation frames');

  // G changes the world. Ultra at x1 made the loose wood fragments small and easy to over-accelerate.
  for (let quality = 2; quality <= 3; quality++) {
    await page.keyboard.press('g');
    await page.locator('#ask-yes').click();
    await page.waitForFunction((density) => {
      const { jp, h } = jpDebug.cpu();
      return jpDebug.view() && jp.jp_width(h) === 408 * density;
    }, quality);
  }
  const before = await page.evaluate(({ water, wood }) => {
    const v = jpDebug.view();
    v.paint_vessel_world(2, wood, 612, 40, 28, 3);
    v.paint(water, 587, 20, 637, 45);
    return v.ticks();
  }, { water, wood });
  await page.waitForFunction((t) => jpDebug.view().ticks() >= t + 45, before);
  const charged = await page.evaluate((nitro) => {
    const v = jpDebug.view();
    v.paint(nitro, 588, 18, 636, 30);
    return v.ticks();
  }, nitro);
  await page.waitForFunction((t) => jpDebug.view().ticks() >= t + 30, charged);
  const result = await page.evaluate(() => new Promise((resolve) => {
    const v = jpDebug.view();
    const start = v.ticks();
    const deadline = performance.now() + 9000;
    let speed = 0, substeps = 0, bodies = 0;
    v.spark_world(612.5, 18.5, 29);
    function sample(now) {
      const status = document.getElementById('status').textContent;
      speed = Math.max(speed, v.body_speed());
      substeps = Math.max(substeps, v.substeps());
      bodies = Math.max(bodies, JSON.parse(v.vessels_info()).bodies);
      if (!/paused:|cpu wasm/.test(status) && now < deadline && v.ticks() - start < 90) {
        requestAnimationFrame(sample);
        return;
      }
      resolve({
        speed, substeps, bodies, status, ticks: v.ticks() - start,
        blasts: JSON.parse(v.explosives_stats()).nitro_blasts,
        shards: JSON.parse(v.vessels_info()).detached_shards,
      });
    }
    requestAnimationFrame(sample);
  }));
  console.log('water-filled wood cup', JSON.stringify(result));
  assert.ok(result.blasts > 0 && result.shards >= 2 && result.bodies > 0, 'the charge detonated and split the vessel');
  assert.ok(result.ticks >= 90 && result.speed < 30 && result.substeps < 64, 'the simulation kept ticking below its runaway limits');
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
