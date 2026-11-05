// Stills of a gun held on a material, and what the guns overlay costs a frame while it fires (pixel-game-4#166).
// Puts the material right of centre (drawn for a solid, poured for the rest), takes the gun, aims `below` degrees under
// level, holds the trigger from left of it for `hold_s`, and saves a still of the impact mid-burst, and another
// (`-after`) 4 s after letting go, when only the air's fines and smoke are left. Times the overlay's
// tick, events and draw each frame (and of the draw, the debris' step and drawing and the occupancy reads) with performance.now and prints their mean and worst, and the frame interval.
// node tools/guns-stills.mjs <url> <material> <out.png> [gun=rifle] [below=0] [hold_s=2]
// HIGH=1 runs it on high (0.75 cm a pixel).
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

// The hose benchmark shares this watched entrypoint so other worktrees' gpuwait sees it.
if (process.argv[2] === '--hose') {
  process.argv.splice(2, 1);
  await import('./spray-stills.mjs');
  process.exit(0);
}

const [url, material, out, gun = 'rifle', belowArg = '0', holdArg = '2'] = process.argv.slice(2);
if (!url || !material || !out) { console.log('node tools/guns-stills.mjs <url> <material> <out.png> [gun] [below] [hold_s]'); process.exit(2); }
const below = Number(belowArg), hold = Number(holdArg);
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  // HIGH=1: G steps the fresh page's low to high, the dialog confirmed, and the restarted world awaited (#89).
  if (process.env.HIGH === '1') {
    await page.keyboard.press('KeyG');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    await page.waitForTimeout(1500);
  }
  const box = await canvas.boundingBox();
  const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  const solid = await page.evaluate((m) => JSON.parse(globalThis.jpGuns.view.materials()).find((r) => r.name === m)?.family === 'solid', material);
  if (solid) {
    // A block from 0.6 to 0.8 across and the lower half down, drawn in rows.
    for (let fy = 0.55; fy <= 0.97; fy += 0.02) {
      await page.mouse.move(...at(0.6, fy));
      await page.mouse.down();
      await page.mouse.move(...at(0.8, fy), { steps: 12 });
      await page.mouse.up();
    }
    await page.waitForTimeout(1500);
  } else {
    await page.mouse.move(...at(0.68, 0.3));
    await page.mouse.down();
    await page.waitForTimeout(7000);
    await page.mouse.up();
    await page.waitForTimeout(4000);
  }
  await page.keyboard.press('KeyX');
  await page.keyboard.press({ rifle: 'Digit1', pistol: 'Digit2', shotgun: 'Digit3', laser: 'Digit4', launcher: 'Digit5', rocket: 'Digit6' }[gun]);
  const want = 90 - below;
  const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
  let key = 'ArrowLeft', last = await now();
  for (let i = 0; i < 80 && Math.abs(want - last) > 1; i++) {
    await page.keyboard.press(key);
    const d = await now();
    if (Math.abs(want - d) > Math.abs(want - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
    last = d;
  }
  await page.evaluate(() => {
    const g = globalThis.jpGuns;
    const t = (globalThis.__cost = { tick: [], events: [], draw: [], frame: [] });
    const wrap = (o, k, as) => {
      const f = o[k].bind(o);
      t[as] = [];
      o[k] = (...a) => { const s = performance.now(); const r = f(...a); t[as].push(performance.now() - s); return r; };
    };
    wrap(g, 'tick', 'tick'); wrap(g, 'events', 'events'); wrap(g, 'draw', 'draw');
    wrap(g.debris, 'step', 'debrisStep'); wrap(g.debris, 'draw', 'debrisDraw'); wrap(g.view, 'occupancy', 'occupancy');
    let p = performance.now();
    const raf = () => { const q = performance.now(); t.frame.push(q - p); p = q; if (!globalThis.__costStop) requestAnimationFrame(raf); };
    requestAnimationFrame(raf);
  });
  const muzzle = solid ? at(0.4, 0.75) : at(0.45, 0.8);
  await page.mouse.move(...muzzle);
  await page.mouse.down();
  await page.waitForTimeout(hold * 600);
  const [mx, my] = muzzle;
  const clip = { x: mx - 40, y: my - 220, width: box.width * 0.45, height: 300 };
  clip.y = Math.max(box.y, clip.y);
  clip.height = Math.min(box.y + box.height - clip.y, clip.height);
  await page.screenshot({ path: out, clip });
  await page.waitForTimeout(hold * 400);
  await page.mouse.up();
  // And once the overlay's dust has faded, what the air still holds: the fines and smoke (round four, step 3).
  await page.waitForTimeout(4000);
  await page.screenshot({ path: out.replace(/\.png$/, '-after.png'), clip });
  const r = await page.evaluate(() => {
    globalThis.__costStop = true;
    const c = globalThis.__cost, g = globalThis.jpGuns;
    const s = (a) => ({ n: a.length, mean: +(a.reduce((x, y) => x + y, 0) / (a.length || 1)).toFixed(3), max: +Math.max(0, ...a).toFixed(3) });
    return { laser: g.laser?.stats, blasts: g.stats.blasts ?? 0, blast: g.stats.blast, puffs: g.stats.puffs ?? 0, frags: g.debris.frags.length, bubbles: g.bubbles.length, debris: g.debris.count, tick: s(c.tick), events: s(c.events), draw: s(c.draw), debrisStep: s(c.debrisStep), debrisDraw: s(c.debrisDraw), occupancy: s(c.occupancy), frame: s(c.frame.slice(1)), status: document.getElementById('status').textContent };
  });
  console.log(material, gun, 'below', below, 'saved', out);
  console.log(JSON.stringify(r));
} finally {
  await browser.close();
}
