// The Loader's bucket carries what it digs (pixel-game-4#301), checked from the GPU's own copy of the grains (the view's
// `request_pore` / `take_pore`) counted in the bucket's frame (the machines' `bucket`), not from pictures. On the
// tankfield at x10 the Loader lowers its boom, drives into the sand pit, crowds the bucket back and raises the boom,
// backs out onto the flat and on 3 m, and tips the bucket:
//   carried  raised clear of the pit, the grains in the bucket's box weigh at least CARRIED of what the box holds
//            (its open pixels at the sand's bulk density, one grain a pixel);
//   held     driving out and 3 m on, it loses no more than HELD_LOSS of that;
//   dumped   tipped past the sand's repose, within 2 s at least DUMPED of it is out of the bucket, and lies below it
//            on the ground, a heap;
//   felt     the boom's servo holds more with the load than once it is tipped out, by about the load's weight at the
//            boom's reach (the matter's push on the bucket, ADR 0042).
// Non-zero on any miss. The series go to ~/Movies/jelly-scoop/series.json, with stills beside it.
// node tools/scoop-check.mjs [base]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/scoop/';
const OUT = `${process.env.HOME}/Movies/jelly-scoop`;
mkdirSync(OUT, { recursive: true });
// x10's pixel, m, and the box's wall, px (starts.js WALL). The tankfield's sand pit, px from the box's inside
// (starts.js TANKFIELD), and the Loader's wheels 2.2 m apart (data/machines.toml).
const S = 0.15, WALL = 4, PIT0 = 250, HALF_BASE = 2.2 / 2 / S;
// The boom's orders, degrees from level, and the bucket's on the boom: crowded back to its stop to carry, tipped to
// dump (sand's friction angle is 33 degrees, data/materials.toml; the bucket's floor at -60 on a 20 degree boom is 40
// degrees nose down).
const DIG = -10, CARRY = 20, CROWD = 30, TIP = -60;
// The boom's reach, pivot to the bucket's pins, m (data/machines.toml `reach_m`); g, m/s2.
const REACH_M = 2.15, G = 9.81;
// The bands. A struck bucket with an open front, crowded back 30 degrees on a boom at 20, holds about half its box
// (sand at repose behind a 3 px lip); CARRIED asks a third. Driving 3 m on rock it may shed a few grains off the heap's
// top; tipped, most of it pours.
const CARRIED = 1 / 3, HELD_LOSS = 0.2, DUMPED = 0.8;
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const series = { rows: [] };
const r2 = (q) => (q == null ? q : +q.toFixed(2));
const mean = (rows, k) => rows.reduce((a, r) => a + r[k], 0) / Math.max(rows.length, 1);

// One reading in the page: the Loader's middle, px from the box's inside, the boom's and the bucket's angles, the
// boom's servo torque, and the GPU's grains (pore-holding rows: sand, soil) in the bucket's box, below it within a
// box's width ahead, and in all. The copy is asked for and waited on a frame at a time.
const read = async ([id, wall]) => {
  const view = jpDebug.view();
  const frame = () => new Promise((r) => requestAnimationFrame(r));
  for (let i = 0; i < 60 && !view.request_pore(); i++) await frame();
  let copy = '';
  for (let i = 0; i < 120 && !(copy = view.take_pore()); i++) await frame();
  const v = JSON.parse(view.vehicles()).find((r) => r.id === id);
  const m = jpMachines.list().find((r) => r.id === id);
  if (!v || !m || !m.bucket || !copy) return { gone: true };
  const [bx, by, c, s, w, h, steel] = m.bucket;
  let inside = 0, below = 0;
  const grains = JSON.parse(copy).grains;
  for (const [gx, gy] of grains) {
    const dx = gx - bx, dy = gy - by;
    const u = dx * c + dy * s, q = -dx * s + dy * c;
    if (u >= 0 && u < w && q >= 0 && q < h) inside++;
    else if (Math.abs(gx - (bx + w / 2)) < w && gy < by) below++;
  }
  return { x: v.x - wall, arm: m.arm?.[1] ?? null, tilt: m.tilt?.[1] ?? null, arm_nm: m.arm_nm, tilt_nm: m.tilt_nm, inside, below, grains: grains.length, room: w * h - steel, broken: m.broken };
};
async function sample(page, ms, at, phase, stop = () => false) {
  const out = [];
  const t0 = Date.now();
  while (Date.now() - t0 < ms && !stop(out)) {
    const row = await page.evaluate(read, at);
    if (!row.gone) out.push({ t: +((Date.now() - t0) / 1000).toFixed(2), phase, ...row });
    await page.waitForTimeout(100);
  }
  series.rows.push(...out);
  return out;
}
const order = (page, id, throttle, boom, bucket) => page.evaluate(([id, t, a, b]) => { const v = jpDebug.view(); v.command(id, t, 0, a); v.tilt(id, 0, b); }, [id, throttle, boom, bucket]);

try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
  await page.goto(`${base}?scale=10&start=tankfield`);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => jpMachines.list().length >= 1, null, { timeout: 15000 });
  await page.mouse.move(5, 5);
  const id = await page.evaluate(() => jpMachines.list()[0].id);
  const kg = await page.evaluate(([s]) => JSON.parse(jpDebug.view().materials()).find((m) => m.name === 'sand').density * s ** 3, [S]);
  const at = [id, WALL];
  check('the tankfield\'s Loader has a tilting bucket', await page.evaluate(([id]) => jpMachines.list().find((m) => m.id === id)?.tilt != null, at));

  await order(page, id, 0, CARRY, 0);
  await page.waitForTimeout(3000);
  const empty = await sample(page, 1500, at, 'empty');
  await order(page, id, 0, DIG, 0);
  await page.waitForTimeout(3500);
  await order(page, id, 1, DIG, 0);
  const inn = await sample(page, 10000, at, 'in', (rows) => rows.length && rows.at(-1).x > PIT0 + HALF_BASE + 5);
  await page.screenshot({ path: `${OUT}/1-dug-in.png` });
  await order(page, id, 0, CARRY, CROWD);
  const lift = await sample(page, 5000, at, 'lift');
  await page.screenshot({ path: `${OUT}/2-raised.png` });
  const raised = lift.slice(-5);
  const room = raised[0]?.room ?? 0;
  const loadKg = mean(raised, 'inside') * kg;
  check('the bucket digs in', inn.length > 0 && Math.max(...inn.map((r) => r.x)) > PIT0 + HALF_BASE, { deepest_x: r2(Math.max(...inn.map((r) => r.x))) });
  check(`raised, the bucket carries at least ${CARRIED.toFixed(2)} of its box`, loadKg >= CARRIED * room * kg, { load_kg: Math.round(loadKg), box_kg: Math.round(room * kg), grains: r2(mean(raised, 'inside')), boom: r2(raised.at(-1)?.arm), bucket: r2(raised.at(-1)?.tilt) });

  await order(page, id, -1, CARRY, CROWD);
  const out = await sample(page, 15000, at, 'out', (rows) => rows.length && rows.at(-1).x < PIT0 - HALF_BASE - 3);
  const from = out.at(-1)?.x ?? 0;
  const on = await sample(page, 8000, at, 'on', (rows) => rows.length && rows.at(-1).x < from - 3 / S);
  await order(page, id, 0, CARRY, CROWD);
  const hold = await sample(page, 1500, at, 'hold');
  await page.screenshot({ path: `${OUT}/3-carried-out.png` });
  const heldKg = mean(hold.slice(-5), 'inside') * kg;
  check('it carries the load out of the pit and 3 m on', from - (on.at(-1)?.x ?? from) >= 3 / S - 1 && loadKg > 0 && heldKg >= (1 - HELD_LOSS) * loadKg, { driven_m: r2((from - (on.at(-1)?.x ?? from)) * S), raised_kg: Math.round(loadKg), held_kg: Math.round(heldKg), lost: r2(1 - heldKg / Math.max(loadKg, 1e-9)) });
  // The boom's torque, loaded, against the same pose emptied below.
  const loadedNm = mean(hold, 'arm_nm');

  const belowBefore = mean(hold.slice(-5), 'below');
  await order(page, id, 0, CARRY, TIP);
  const tip = await sample(page, 2000, at, 'tip');
  await page.screenshot({ path: `${OUT}/4-tipped.png` });
  const left = mean(tip.slice(-3), 'inside') * kg;
  const landed = (mean(tip.slice(-3), 'below') - belowBefore) * kg;
  check(`tipped, at least ${DUMPED} of it pours out within 2 s`, heldKg > 0 && left <= (1 - DUMPED) * heldKg, { held_kg: Math.round(heldKg), left_kg: Math.round(left), bucket: r2(tip.at(-1)?.tilt) });
  check('and lands below the bucket, a heap on the ground', landed >= 0.5 * (heldKg - left), { landed_kg: Math.round(landed), poured_kg: Math.round(heldKg - left) });
  await order(page, id, 0, CARRY, CROWD);
  await page.waitForTimeout(2500);
  const after = await sample(page, 1500, at, 'emptied');
  await page.screenshot({ path: `${OUT}/5-emptied.png` });
  const emptyNm = mean(after, 'arm_nm');
  const lever = (loadedNm - emptyNm) / Math.max(heldKg * G, 1e-9);
  check('the boom feels the load: its torque rises by about the load\'s weight at its reach', heldKg > 0 && lever > 0.5 * REACH_M && lever < 2 * REACH_M, { loaded_nm: Math.round(loadedNm), emptied_nm: Math.round(emptyNm), before_nm: Math.round(mean(empty, 'arm_nm')), lever_m: r2(lever) });
  const grains = series.rows.map((r) => r.grains);
  check('no grains made or lost (the copy\'s count)', Math.max(...grains) === Math.min(...grains), { min: Math.min(...grains), max: Math.max(...grains) });
  check('no errors', errors.length === 0, errors.slice(0, 3));
  await page.close();
} catch (e) {
  check('ran to the end', false, String(e).split('\n')[0]);
}
writeFileSync(`${OUT}/series.json`, JSON.stringify(series));
console.log(results.join('\n'));
await browser.close();
process.exit(ok ? 0 : 1);
