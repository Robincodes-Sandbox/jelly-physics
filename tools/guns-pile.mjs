// How much of a big pile one round sets moving (pixel-game-4#166): pours a large pile of a material, lets it rest, fires
// one round level into its flank, and reads the engine's particle copy each frame. Prints, before the shot and at 0.25,
// 0.5 and 1 s after it, the share of the pile's particles moving faster than 0.05 m/s and the farthest of them from the
// round's line, in cm. The pile's own creep before the shot is the floor the shot is read against.
// node tools/guns-pile.mjs <url> [material=snow] [gun=pistol] [pour_s=9]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
import { senseOn, mountAt } from './mounted.mjs';

const [url, material = 'snow', gun = 'pistol', pourArg = '9'] = process.argv.slice(2);
if (!url) { console.log('node tools/guns-pile.mjs <url> [material] [gun] [pour_s]'); process.exit(2); }
const MOVING_M_S = 0.05;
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
  const box = await canvas.boundingBox();
  await senseOn(page);
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  for (const fx of [0.4, 0.5, 0.6]) {
    await page.mouse.move(box.x + box.width * fx, box.y + box.height * 0.2);
    await page.mouse.down();
    await page.waitForTimeout((Number(pourArg) * 1000) / 3);
    await page.mouse.up();
  }
  await page.waitForTimeout(12000);
  // The pile and where its flank is, read from a fresh copy before the turret goes in.
  const pre = await page.evaluate(async ({ MOVING_M_S }) => {
    const g = globalThis.jpGuns, v = g.view;
    const wait = (ms) => new Promise((res) => setTimeout(res, ms));
    const fresh = async () => { const t = v.copy_tick(); while (v.copy_tick() === t) await wait(4); return Array.from(v.copy()); };
    const c0 = await fresh();
    const col = new Map();
    for (let i = 0; i < c0.length; i += 5) { const x = Math.floor(c0[i]); col.set(x, Math.max(col.get(x) ?? -1, c0[i + 1])); }
    const xs = [...col.keys()].sort((a, b) => a - b);
    const top = Math.max(...col.values());
    const y = top * 0.35;
    // The flank: the leftmost column whose top is above the line, so the round meets the pile's side at y.
    const fx = xs.find((x) => col.get(x) > y + 2) ?? xs[0];
    const mx = fx - 60;
    const read = (c, t) => {
      let n = 0, mov = 0, far = 0;
      for (let i = 0; i < c.length; i += 5) {
        n++;
        if (Math.hypot(c[i + 2], c[i + 3]) > MOVING_M_S) { mov++; far = Math.max(far, Math.abs(c[i + 1] - y)); }
      }
      return { t, n, share: mov / n, moving: mov, far_cm: far * 1.5 };
    };
    return { pile: { left: xs[0], right: xs[xs.length - 1], top, n: c0.length / 5, y, flank: fx }, mx, y, before: read(c0, 'before') };
  }, { MOVING_M_S });
  // The old cursor tool's muzzle 60 px left of the flank, level right, now a turret's (tools/mounted.mjs).
  const geo = await page.evaluate(() => ({ x0: globalThis.jpGuns.x0, y0: globalThis.jpGuns.y0 }));
  // The stand cannot put a muzzle this near the floor: it is laid from as low as it goes onto the flank point the level line struck.
  const m = await mountAt(page, { x: pre.mx + geo.x0, y: pre.y + geo.y0, deg: 0, gun, aimAt: [pre.pile.flank + geo.x0, pre.y + geo.y0] });
  console.log('mount', JSON.stringify({ muzzle_off_px: +m.off.toFixed(2), bore: +m.bore.toFixed(2), muzzle_from_flank_px: [+(m.muzzle[0] - geo.x0 - pre.pile.flank).toFixed(1), +(m.muzzle[1] - geo.y0 - pre.y).toFixed(1)] }));
  const r = await page.evaluate(async ({ MOVING_M_S, y }) => {
    const g = globalThis.jpGuns, v = g.view;
    const wait = (ms) => new Promise((res) => setTimeout(res, ms));
    const fresh = async () => { const t = v.copy_tick(); while (v.copy_tick() === t) await wait(4); return Array.from(v.copy()); };
    const read = (c, t) => {
      let n = 0, mov = 0, far = 0;
      for (let i = 0; i < c.length; i += 5) {
        n++;
        if (Math.hypot(c[i + 2], c[i + 3]) > MOVING_M_S) { mov++; far = Math.max(far, Math.abs(c[i + 1] - y)); }
      }
      return { t, n, share: mov / n, moving: mov, far_cm: far * 1.5 };
    };
    const out = [];
    const t0 = performance.now();
    globalThis.jpControl.trigger('key', true);
    await wait(40);
    globalThis.jpControl.trigger('key', false);
    for (const at of [250, 500, 1000]) {
      while (performance.now() - t0 < at) await wait(4);
      out.push(read(await fresh(), `${at} ms`));
    }
    return out;
  }, { MOVING_M_S, y: pre.y });
  const res = { pile: pre.pile, out: [pre.before, ...r] };
  console.log(material, gun, 'pile', JSON.stringify(res.pile));
  for (const o of res.out) console.log(`${o.t.padEnd(8)} particles ${o.n}  moving > ${MOVING_M_S} m/s: ${o.moving} = ${(100 * o.share).toFixed(1)}%  farthest from the line ${o.far_cm.toFixed(0)} cm`);
} finally {
  await browser.close();
}
