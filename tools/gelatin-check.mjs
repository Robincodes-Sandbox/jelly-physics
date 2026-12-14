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
    const submit = GPUQueue.prototype.submit;
    let queue;
    GPUQueue.prototype.submit = function (...args) { queue = this; return submit.apply(this, args); };
    const view = await GpuView.create_sandbox(canvas, 188, 140, 0.015, 0.015, 32_000);
    view.game_world(196, 144);
    const ids = Object.fromEntries(JSON.parse(view.materials()).map(m => [m.name, m.id]));
    const fills = [...view.gelatin_liquids()];
    const state = () => [...view.gelatin_state()];
    const fluid = () => [...view.gelatin_fluid_state()];
    const step = async (n, read = () => {}, hose = null) => {
      for (let i = 0; i < n; i++) {
        view.sense();
        if (hose) view.frame(1, hose[0], canvas.height - hose[1], true, false, 16, ids.water, Math.PI / 2, 12_500);
        else view.frame(1, 0, 0, false, false, 0, 0, 0, 0);
        if (!Number.isFinite(view.vmax()) || view.vmax() > 18 || view.body_speed() > 20 || view.substeps() > 24) {
          throw new Error('Solver exceeded the motion guard');
        }
        // Drain each physical tick so contact readback doesn't depend on the display refresh rate.
        await queue.onSubmittedWorkDone();
        await read();
        await new Promise(requestAnimationFrame);
      }
    };
    const inspect = () => {
      const [broke, released, x, y, area, rest, strain, fill, ...outline] = state();
      return { broke, released, x, y, area, rest, strain, fill, outline };
    };

    const snapshot = async () => {
      for (let i = 0; i < 60; i++) {
        view.request_setup_snapshot();
        const bytes = view.take_setup_snapshot();
        if (bytes) return bytes;
        await new Promise(requestAnimationFrame);
      }
      throw new Error('Setup snapshot did not arrive');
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
    const beforeFluid = fluid();
    const bytes = await snapshot();
    const tag = bytes.findIndex((b, i) => b === 71 && bytes[i + 1] === 69 && bytes[i + 2] === 76 && bytes[i + 3] === 50);
    if (tag < 0) throw new Error('Missing GEL2 setup record');
    const length = new DataView(bytes.buffer, bytes.byteOffset).getUint32(tag + 4, true);
    const end = tag + 8 + length;
    const legacy = new Uint8Array(bytes.length - 18);
    legacy.set(bytes.subarray(0, end - 18));
    legacy.set(bytes.subarray(end), end - 18);
    legacy[tag + 3] = 49;
    new DataView(legacy.buffer).setUint32(tag + 4, length - 18, true);
    view.reset();
    view.load_setup_snapshot(legacy);
    const legacyFluid = fluid();
    const previousFill = bytes.slice();
    new DataView(previousFill.buffer, previousFill.byteOffset).setUint16(end - 18, 36, true);
    view.reset();
    view.load_setup_snapshot(previousFill);
    const toppedUp = fluid();
    previousFill[tag + 8 + 6] = 3;
    view.reset();
    view.load_setup_snapshot(previousFill);
    await step(24);
    const resumedSpill = inspect().released;
    view.reset();
    view.load_setup_snapshot(bytes);
    const loaded = inspect();
    const loadedFluid = fluid();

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
    await step(50, () => { hoseDx = Math.max(hoseDx, (inspect().x ?? hoseStart) - hoseStart); }, [36, 39]);

    const sizes = [];
    let loadedLarge;
    for (const [size, side] of [48, 72, 96].entries()) {
      view.reset();
      if (view.spawn_gelatin_sized(104, 82, ids.water, size) == null) throw new Error('Could not place the sized hose fixture');
      await step(36);
      const beforeImpact = inspect();
      if (size === 2) {
        const largeBytes = await snapshot();
        view.reset();
        view.load_setup_snapshot(largeBytes);
        loadedLarge = inspect();
      }
      let peak = 0, tail = 0, later = 0, largestCorner = 0;
      let minSlope = 0, maxSlope = 0;
      const bend = () => {
        const r = inspect();
        if (r.broke) throw new Error('A short water jet tore the sealed cube');
        minSlope = Math.min(minSlope, fluid()[3]);
        maxSlope = Math.max(maxSlope, fluid()[3]);
        const [count, ...rim] = view.gelatin_outlines();
        const perNode = count / 8;
        const point = j => rim.slice(2 * j, 2 * j + 2);
        const mid = node => point(node * perNode + Math.floor(perNode / 2));
        const [a, b, c] = [mid(6), mid(7), mid(0)];
        const x = b[0] - (a[0] + c[0]) * 0.5;
        const y = b[1] - (a[1] + c[1]) * 0.5;
        const cusp = 7 * perNode + Math.floor(perNode / 2);
        const inP = point(cusp - 1), outP = point(cusp + 1);
        const angle = Math.atan2(outP[1] - b[1], outP[0] - b[0]) - Math.atan2(b[1] - inP[1], b[0] - inP[0]);
        largestCorner = Math.max(largestCorner, Math.abs(Math.atan2(Math.sin(angle), Math.cos(angle))));
        return Math.hypot(x, y);
      };
      await step(20, () => { peak = Math.max(peak, bend()); }, [104 - side * 0.5 - 28, 16 + side * 0.5]);
      if (size === 2) await globalThis.still?.('large-impact');
      await step(38, async () => {
        const v = bend();
        if (size === 2 && [5, 11, 17].includes(++later)) await globalThis.still?.(`large-recovery-${later}`);
        peak = Math.max(peak, v);
        tail += v * v;
      });
      sizes.push({ rest: beforeImpact.rest, fraction: fluid()[5], peak, tail, largestCorner, minSlope, maxSlope });
    }
    view.reset();
    view.erase(6, 4, 183, 138);
    view.paint(ids.steel, 15, 8, 175, 12);
    if (view.spawn_gelatin(87, 37, ids.honey) == null || view.spawn_gelatin(99, 110, ids.water) == null) {
      throw new Error('Could not place the stack fixture');
    }
    let pairDistance = Infinity, pairStrain = 0, pairTilt = 0;
    await step(115, () => {
      const s = state();
      if (s[0] || s.length !== 46) throw new Error('A cube disappeared in the stack fixture');
      pairDistance = Math.min(pairDistance, Math.hypot(s[2] - s[24], s[3] - s[25]));
      pairStrain = Math.max(pairStrain, s[6], s[28]);
      pairTilt = Math.max(pairTilt, Math.abs(s[31] - s[35]) / 48);
    });

    const cover = [];
    view.erase(6, 4, 183, 138);
    for (const name of ['water', 'honey', 'sand', 'snow', 'gravel']) {
      view.reset();
      view.paint(ids.steel, 15, 12, 175, 16);
      view.paint(ids.steel, 15, 16, 18, 110);
      view.paint(ids.steel, 172, 16, 175, 110);
      if (view.spawn_gelatin(92, 42, ids.water) == null) throw new Error('Could not place the cover fixture');
      await step(28);
      view.paint(ids[name], 28, 71, 158, 94);
      if (name === 'sand') view.paint(ids[name], 78, 43, 105, 54);
      let previous = inspect(), maxTravel = 0, maxStrain = 0;
      await step(80, () => {
        const r = inspect();
        if (r.broke || !Number.isFinite(r.area)) throw new Error(`${name} cover broke a resting chamber`);
        maxTravel = Math.max(maxTravel, Math.hypot(r.x - previous.x, r.y - previous.y));
        maxStrain = Math.max(maxStrain, r.strain);
        previous = r;
      });
      await globalThis.still?.(`covered-${name}`);
      cover.push({ name, particles: view.particles(), maxTravel, maxStrain });
    }
    view.reset();
    view.paint(ids.steel, 15, 12, 175, 16);
    if (view.spawn_gelatin(92, 77, ids.water) == null) throw new Error('Could not place the fixed cover fixture');
    await step(5);
    const fixedBefore = inspect();
    view.paint(ids.rock, 61, 48, 124, 107);
    await step(12);
    const fixedAfter = inspect();
    const pinned = fluid()[6];
    const buriedSave = await snapshot();
    view.reset();
    view.load_setup_snapshot(buriedSave);
    const pinnedOnLoad = fluid()[6];
    view.erase(60, 46, 126, 108);
    await step(60);
    const excavated = inspect();

    const optics = {};
    const copy = document.createElement('canvas');
    copy.width = canvas.width;
    copy.height = canvas.height;
    const ctx = copy.getContext('2d');
    for (const name of ['water', 'honey', 'mercury', 'lava']) {
      view.reset();
      view.clear_air(true);
      if (view.spawn_gelatin(96, 78, ids[name]) == null) throw new Error('Could not place the optics fixture');
      await step(1);
      view.present();
      ctx.clearRect(0, 0, copy.width, copy.height);
      ctx.drawImage(canvas, 0, 0);
      const pixel = (x, y) => [...ctx.getImageData(x, canvas.height - y - 1, 1, 1).data];
      const core = pixel(96, 78), top = pixel(96, 97), edge = pixel(73, 78), outside = pixel(96, 106);
      const detail = y => {
        const line = Array.from({ length: 31 }, (_, i) => pixel(81 + i, y));
        return Math.max(...line.slice(4, -4).map((rgb, i) =>
          rgb.slice(0, 3).reduce((sum, c, channel) => sum + Math.abs(c - (line[i][channel] + line[i + 8][channel]) / 2), 0)));
      };
      optics[name] = { core, top, edge, outside, detail: detail(78) };
      await globalThis.still?.(`fill-${name}`);
    }
    view.reset();
    view.clear_air(false);
    view.erase(6, 4, 183, 138);
    view.paint(ids.rock, 6, 5, 183, 16);
    if (view.spawn_gelatin(98, 43, ids.lava) == null) throw new Error('Could not place the lava rupture fixture');
    await step(32);
    await globalThis.still?.('lava-sealed');
    for (let y = 70; y >= 34 && !inspect().broke; y--) {
      view.paint(ids.rock, 66, y, 134, y + 1);
      await step(3);
    }
    await step(25);
    const lavaSpill = { ...inspect(), fluid: fluid().length, mask: view.gelatin_outlines().length, lava: 0 };
    for (let i = 4, copy = view.copy(); i < copy.length; i += 5) {
      if (copy[i] === ids.lava) lavaSpill.lava++;
    }
    await globalThis.still?.('lava-released');
    return { refused, fills, ids: { water: ids.water, jelly: ids.jelly, honey: ids.honey }, sealed, tilt, least, rebound, landed, before, loaded, pressed, after, particles, releasedMaterials, hoseDx, sizes, loadedLarge, beforeFluid, loadedFluid, legacyFluid, toppedUp, resumedSpill, pairDistance, pairStrain, pairTilt, cover, fixedBefore, fixedAfter, pinned, pinnedOnLoad, excavated, optics, lavaSpill };
  }, base.href);
  console.log(JSON.stringify({ ...physics, fixedBefore: undefined, fixedAfter: undefined, landed: undefined, before: undefined, loaded: undefined, pressed: undefined, loadedLarge: undefined }));
  assert.ok(physics.refused && physics.sealed, 'placement rejects solid fills and occupied space, and the intact fill remains sealed');
  assert.ok([physics.ids.water, physics.ids.jelly, physics.ids.honey].every(id => physics.fills.includes(id)), 'the fill picker uses the solver’s liquids');
  assert.ok(physics.least < 65 && physics.tilt > 0.45, 'the cube falls and tumbles off the ledge');
  assert.ok(physics.rebound > 1, 'contact and elastic recovery produce a rebound');
  assert.equal(physics.loaded.fill, physics.ids.water);
  assert.deepEqual(physics.loaded.outline, physics.before.outline);
  assert.ok(physics.pressed && !physics.pressed.broke && physics.pressed.area > 0.85 * physics.pressed.rest, 'moderate squeezing deforms the sealed cube');
  const outlineX = physics.pressed.outline.filter((_, i) => i % 2 === 0);
  assert.ok(Math.max(...outlineX) - Math.min(...outlineX) > Math.sqrt(physics.pressed.rest) * 1.12, 'the sides bulge to preserve the fill volume');
  assert.equal(physics.after.broke, 1);
  const core = 44 ** 2;
  const packed = core + 48 ** 2 - 44 ** 2;
  assert.equal(physics.after.released, packed, 'the shell and liquid become ordinary particles, preserving the amount of each');
  assert.equal(physics.particles, packed);
  assert.equal(physics.releasedMaterials[physics.ids.water], core, 'the released core retains its selected material');
  assert.equal(physics.releasedMaterials[physics.ids.jelly], 48 ** 2 - 44 ** 2, 'the torn membrane becomes Jelly');
  assert.ok(physics.hoseDx > 2, 'the real water jet transfers momentum to the cube');
  assert.deepEqual(physics.sizes.map(size => size.rest), [48 ** 2, 72 ** 2, 96 ** 2]);
  assert.equal(physics.loadedLarge.rest, 96 ** 2);
  assert.ok(physics.sizes[2].peak > physics.sizes[0].peak * 1.15, 'Large flexes visibly farther than Small when hit by the same material');
  assert.ok(physics.sizes[2].tail > physics.sizes[0].tail * 1.25, 'Large keeps wobbling after the hose stops');
  assert.ok(physics.sizes[2].largestCorner < 0.24, 'the visible side curves smoothly through its midpoint during flex and recovery');
  assert.deepEqual(physics.loadedFluid, physics.beforeFluid);
  assert.equal(physics.legacyFluid[5], 1, 'GEL1 keeps its original completely full chamber');
  assert.equal(physics.toppedUp[5], 1, 'intact GEL2 saves with headspace are filled to the membrane');
  assert.equal(physics.resumedSpill, 44 * 36 + 48 ** 2 - 44 ** 2, 'an earlier ruptured cube retains its saved inventory');
  assert.equal(physics.beforeFluid[5], 1, 'a new chamber uses its full liquid inventory');
  assert.ok(physics.sizes.every(size => size.fraction === 1), 'all three sizes stay full through impact');
  assert.ok(physics.sizes.every(s => s.minSlope < -0.04 && s.maxSlope > 0.04), 'a jet shifts the liquid texture both ways inside the full chamber');
  assert.ok(physics.cover.every(c => c.particles > 2000 && c.maxTravel <= 5.76), 'loose cover stays in the simulation without launching the cube');
  assert.ok(physics.pairDistance > 39 && physics.pairStrain > 0.025 && physics.pairTilt > 0.1, 'an offset drop deforms the stack and rotates the falling chamber without clipping through');
  assert.ok(physics.cover.every(c => c.maxStrain > 0.003), 'loose cover deforms the membrane');
  assert.ok(physics.cover.find(c => c.name === 'snow').maxStrain < physics.cover.find(c => c.name === 'gravel').maxStrain);
  assert.equal(physics.cover.find(c => c.name === 'sand').particles, 2990, 'a material brush cannot seed particles inside the chamber');
  assert.equal(physics.pinned, 1);
  assert.equal(physics.pinnedOnLoad, 1);
  assert.deepEqual(physics.fixedBefore.outline, physics.fixedAfter.outline, 'fixed cover pins the shape in place');
  assert.equal(physics.excavated.broke, 0);
  assert.ok(physics.excavated.y < physics.fixedAfter.y - 12, 'excavating the restored cube lets it fall again');
  const { water, honey, mercury, lava } = physics.optics;
  assert.ok(water.core[3] < honey.core[3] && honey.core[3] < mercury.core[3]);
  assert.ok(mercury.core[3] > 235 && mercury.edge[3] < mercury.core[3] - 40);
  assert.ok(lava.core[3] > 235 && lava.core[0] > lava.core[2] * 2);
  assert.ok(mercury.top[3] > 215 && lava.top[3] > 215, 'opaque fills reach the upper membrane');
  assert.ok(water.top[3] > 30 && water.top[3] < honey.top[3] && honey.top[3] < mercury.top[3], 'clear and viscous fills also reach the upper membrane');
  assert.ok(honey.detail > 10 && lava.detail > 80 && lava.detail > water.detail, 'sealed honey and lava have visible internal variation');
  assert.ok(Object.values(physics.optics).every(fill => fill.outside[3] === 0), 'the fill stops at the membrane');
  assert.equal(physics.lavaSpill.broke, 1);
  assert.equal(physics.lavaSpill.released, packed);
  assert.equal(physics.lavaSpill.fluid + physics.lavaSpill.mask, 0, 'the sealed texture mask disappears on rupture');
  assert.ok(physics.lavaSpill.lava > 0, 'the released material is ordinary lava');
  await page.close();

  for (const mobile of [false, true]) {
    const tab = await browser.newPage({
      viewport: mobile ? { width: 390, height: 760 } : { width: 1260, height: 900 },
      isMobile: mobile,
      hasTouch: mobile,
      reducedMotion: 'reduce',
      ignoreHTTPSErrors: true,
    });
    watch(tab);
    await tab.goto(new URL('?start=empty&quality=low&backdrop=city', base).href);
    await tab.waitForFunction(() => globalThis.jpDebug?.view()?.gelatin_liquids().length > 0);
    const skipTour = tab.getByRole('button', { name: /skip tour|play now/i });
    if (await skipTour.isVisible()) await skipTour.click();
    let controls = tab.locator('#blob-options');
    if (mobile) {
      await tab.locator('#mob-blob').tap();
      await tab.locator('#mob-tune-btn').tap();
      controls = tab.locator('#mob-blob-options');
    } else {
      await tab.locator('#pause').click();
      await tab.keyboard.press('j');
    }
    await controls.locator('[data-entity-kind]').selectOption('gelatin');
    await controls.locator('[data-gelatin-size]').selectOption(mobile ? '1' : '2');
    await controls.locator('[data-gelatin-fill]').selectOption('honey');
    assert.equal(await controls.locator('[data-blob-shape]').isVisible(), false);
    if (output && mobile) await tab.screenshot({ path: output + '/phone-options.png' });
    if (mobile) await tab.keyboard.press('Escape');
    if (!mobile) {
      await tab.evaluate(async root => {
        const backdrop = await import(new URL('viewer/backdrop.js', root));
        const sample = document.createElement('canvas');
        sample.width = jpBackdrop.W;
        sample.height = jpBackdrop.H;
        backdrop.under(sample.getContext('2d'), sample.width, sample.height);
        globalThis.unwarped = sample;
      }, base.href);
    }
    const canvas = tab.locator('.pane canvas:not(.over)');
    const box = await canvas.boundingBox();
    const position = { x: Math.round(box.width * 0.55), y: Math.round(box.height * 0.38) };
    if (mobile) await canvas.tap({ position });
    else await canvas.click({ position });
    await tab.waitForFunction(side => {
      const view = jpDebug.view();
      const honey = JSON.parse(view.materials()).find(m => m.name === 'honey');
      const state = view.gelatin_state();
      return state[7] === honey.id && state[5] === side * side;
    }, mobile ? 72 : 96);
    await tab.locator('.gelatin-refraction').waitFor();
    if (!mobile) {
      const lens = await tab.evaluate(() => {
        const warped = document.querySelector('.gelatin-refraction');
        const [w, h] = [warped.width, warped.height];
        const image = warped.getContext('2d').getImageData(0, 0, w, h).data;
        const plain = unwarped.getContext('2d').getImageData(0, 0, w, h).data;
        let covered = 0, changed = 0;
        for (let i = 0; i < image.length; i += 4) {
          if (image[i + 3] < 220) continue;
          covered++;
          if (Math.abs(image[i] - plain[i]) + Math.abs(image[i + 1] - plain[i + 1]) + Math.abs(image[i + 2] - plain[i + 2]) > 12) changed++;
        }
        const canvas = document.querySelector('.pane canvas:not(.over)');
        const copy = document.createElement('canvas');
        copy.width = copy.height = 1;
        jpDebug.view().present();
        const context = copy.getContext('2d');
        context.drawImage(canvas, Math.round(canvas.width * 0.55), Math.round(canvas.height * 0.38), 1, 1, 0, 0, 1, 1);
        return { covered, changed, alpha: context.getImageData(0, 0, 1, 1).data[3] };
      });
      assert.ok(lens.covered > 5000 && lens.changed > 300, `The backdrop is displaced inside the membrane (${JSON.stringify(lens)})`);
      assert.ok(lens.alpha > 40 && lens.alpha < 232, `The engine composites a translucent membrane (${JSON.stringify(lens)})`);
      console.log('Optics', JSON.stringify(lens));
      if (output) {
        await tab.mouse.move(2, 2);
        await canvas.screenshot({
          path: output + '/city-refraction.png',
          style: '#intro-card, #pause-sign, .pane > canvas.over { visibility: hidden !important; }',
        });
      }
      await tab.locator('#m-drop').click();
      await tab.locator('#palette button', { hasText: /^jelly$/ }).click();
      assert.equal(await tab.locator('#palette button.on', { hasText: /^jelly$/ }).count(), 1);
    }
    await tab.close();
  }
  assert.deepEqual(errors, []);
  console.log('Gelatin size, fill, refraction and placement passed on desktop and phone');
} finally {
  await browser.close();
}
