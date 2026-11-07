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
import { mountAt } from './mounted.mjs';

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
  // The old cursor tool's muzzle point, level or `below` degrees under it: a turret's, fired through its mount.
  const geo = await page.evaluate(() => ({ w: globalThis.jpGuns.w, ht: globalThis.jpGuns.ht, x0: globalThis.jpGuns.x0, y0: globalThis.jpGuns.y0 }));
  const [fx, fy] = solid ? [0.4, 0.75] : [0.45, 0.8];
  const m = await mountAt(page, { x: geo.x0 + geo.w * fx, y: geo.y0 + geo.ht * (1 - fy), deg: -below, gun });
  console.log('mount', JSON.stringify({ muzzle_err_px: +m.err.toFixed(2), bore: +m.bore.toFixed(2) }));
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
    if (g.hot) { wrap(g.hot, 'step', 'sparkStep'); wrap(g.hot, 'draw', 'sparkDraw'); }
    let p = performance.now();
    const raf = () => { const q = performance.now(); t.frame.push(q - p); p = q; if (!globalThis.__costStop) requestAnimationFrame(raf); };
    requestAnimationFrame(raf);
  });
  const muzzle = solid ? at(0.4, 0.75) : at(0.45, 0.8);
  // The trigger held for the whole hold, as the button was; released below.
  await page.evaluate(() => globalThis.jpControl.trigger('key', true));
  await page.waitForTimeout(hold * 600);
  const [mx, my] = muzzle;
  const clip = { x: mx - 40, y: my - 220, width: box.width * 0.45, height: 300 };
  clip.y = Math.max(box.y, clip.y);
  clip.height = Math.min(box.y + box.height - clip.y, clip.height);
  await page.screenshot({ path: out, clip });
  await page.waitForTimeout(hold * 400);
  await page.evaluate(() => globalThis.jpControl.trigger('key', false));
  // And once the overlay's dust has faded, what the air still holds: the fines and smoke (round four, step 3).
  await page.waitForTimeout(4000);
  await page.screenshot({ path: out.replace(/\.png$/, '-after.png'), clip });
  const r = await page.evaluate(() => {
    globalThis.__costStop = true;
    const c = globalThis.__cost, g = globalThis.jpGuns;
    const s = (a) => ({ n: a.length, mean: +(a.reduce((x, y) => x + y, 0) / (a.length || 1)).toFixed(3), max: +Math.max(0, ...a).toFixed(3) });
    return { laser: g.laser?.stats, blasts: g.stats.blasts ?? 0, blast: g.stats.blast, puffs: g.stats.puffs ?? 0, frags: g.debris.frags.length, bubbles: g.bubbles.length, debris: g.debris.count, tick: s(c.tick), events: s(c.events), draw: s(c.draw), debrisStep: s(c.debrisStep), debrisDraw: s(c.debrisDraw), occupancy: s(c.occupancy), sparkStep: s(c.sparkStep ?? []), sparkDraw: s(c.sparkDraw ?? []), frame: s(c.frame.slice(1)), status: document.getElementById('status').textContent };
  });
  console.log(material, gun, 'below', below, 'saved', out);
  console.log(JSON.stringify(r));
} finally {
  await browser.close();
}
