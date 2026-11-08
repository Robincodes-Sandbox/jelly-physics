// The Loader's bucket carries what it digs (pixel-game-4#301), checked from the GPU's own copy of the grains (the view's
// `request_pore` / `take_pore`) counted in the bucket's frame (the machines' `bucket`), not from pictures. On the
// tankfield at x10 the Loader lowers its boom, drives into the sand pit, curls the bucket back and raises the boom,
// backs out of the pit with the boom low and on over the flat, raises the boom and tips the bucket:
//   carried  raised clear of the pit, the grains in the bucket's box weigh at least CARRIED of what the box holds
//            (its open pixels at the sand's bulk density, one grain a pixel);
//   held     backed out (over 3 m) and still, it holds at least CARRIED of the box, and the drive over the flat loses no
//            more than HELD_LOSS of what it brought out of the pit;
//   dumped   within 2 s of its floor passing the sand's repose nose down, at least DUMPED of it is out of the bucket,
//            and most of that lies on the flat below it, a heap;
//   felt     raised clear of the ground, the boom's servo holds more with the load than in the same pose tipped out, by
//            about the load's weight at the boom's reach (the matter's push on the bucket, ADR 0042).
// Non-zero on any miss. The series go to ~/Movies/jelly-scoop/series.json, with stills beside it.
// node tools/scoop-check.mjs [base]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/scoop/';
const OUT = `${process.env.HOME}/Movies/jelly-scoop`;
mkdirSync(OUT, { recursive: true });
// x10's pixel, m, and the box's wall, px (starts.js WALL). The tankfield, px from the box's inside (starts.js
// TANKFIELD): its flat's top row, the sand pit's west end, and the ditch's east lip west of it. The Loader's wheels
// 2.2 m apart on 1.07 m tyres (data/machines.toml).
const S = 0.15, WALL = 4, TOP = 34, PIT0 = 250, DITCH = 218, HALF_BASE = 2.2 / 2 / S, TYRE_R = 1.07 / 2 / S;
// Where the drive over the flat stops: the rear tyre clear of the ditch's lip by a pixel or two.
const ON_X = DITCH + HALF_BASE + TYRE_R + 2;
// The boom's orders, degrees from level, and the bucket's on the boom (data/machines.toml): dug in with the floor along
// the ground, curled back to the stop, travelled low so a nod onto the bucket is caught by the ground, raised to dump
// with the curl eased (so the cup doesn't stand upright and spill back), and tipped to -90 (the stop is -100; the
// servo reaches -90 within the 2 s the dump is timed over).
const DIG = -30, LEVEL = 25, CROWD = 70, CARRY = 20, TRAVEL = -10, HIGH = 45, TIP = -90;
// Backing out loaded, of full throttle: full reverse pitches the machine onto its bucket on the pit's ramp
// (pixel-game-4#308).
const BACK = 0.5;
// Sand's friction angle, degrees (data/materials.toml); the boom's reach, pivot to the bucket's pins, m
// (data/machines.toml `reach_m`); g, m/s2.
const REPOSE = 33, REACH_M = 2.15, G = 9.81;
// The bands. The box, curled back, holds about two thirds of its pixels (a pit grain a pixel); CARRIED asks a third of
// it, after the lift's spill. On the flat a still load may shed a grain or two off its top; tipped, most of it pours.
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

// One reading in the page: the Loader's middle, px from the box's inside, the boom's and the bucket's angles (on the
// boom, and its floor from level), the boom's servo torque, and the GPU's grains (pore-holding rows: sand, soil): in the
// bucket's box; out of it on the flat west of the pit within 3 m of the bucket and 1 m of the ground, a heap; and in all.
// The copy is asked for and waited on a frame at a time.
const read = async ([id, wall, top, pit0, s]) => {
  const view = jpDebug.view();
  const frame = () => new Promise((r) => requestAnimationFrame(r));
  for (let i = 0; i < 60 && !view.request_pore(); i++) await frame();
  let copy = '';
  for (let i = 0; i < 120 && !(copy = view.take_pore()); i++) await frame();
  const v = JSON.parse(view.vehicles()).find((r) => r.id === id);
  const m = jpMachines.list().find((r) => r.id === id);
  if (!v || !m || !m.bucket || !copy) return { gone: true };
  const [bx, by, c, sn, w, h, steel] = m.bucket;
  const cx = bx + (w / 2) * c - (h / 2) * sn;
  let inside = 0, heap = 0;
  const grains = JSON.parse(copy).grains;
  for (const [gx, gy] of grains) {
    const dx = gx - bx, dy = gy - by;
    const u = dx * c + dy * sn, q = -dx * sn + dy * c;
    if (u >= 0 && u < w && q >= 0 && q < h) inside++;
    else if (Math.abs(gx - cx) < 3 / s && gx < wall + pit0 && gy >= wall + top && gy < wall + top + 1 / s) heap++;
  }
  return { x: v.x - wall, arm: m.arm?.[1] ?? null, tilt: m.tilt?.[1] ?? null, floor: (Math.atan2(sn, c) * 180) / Math.PI, arm_nm: m.arm_nm, tilt_nm: m.tilt_nm, inside, heap, grains: grains.length, room: w * h - steel, broken: m.broken };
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
// A still of the page and one close on the ditch, the flat and the pit (the viewer's layout at this viewport).
const shot = async (page, name) => {
  await page.screenshot({ path: `${OUT}/${name}.png` });
  await page.screenshot({ path: `${OUT}/${name}-close.png`, clip: { x: 840, y: 430, width: 400, height: 180 } });
};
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
  const at = [id, WALL, TOP, PIT0, S];
  check('the tankfield\'s Loader has a tilting bucket', await page.evaluate(([id]) => jpMachines.list().find((m) => m.id === id)?.tilt != null, at));

  await order(page, id, 0, CARRY, 0);
  await page.waitForTimeout(3000);
  await sample(page, 1000, at, 'empty');
  await order(page, id, 0, DIG, LEVEL);
  await page.waitForTimeout(3500);
  await order(page, id, 1, DIG, LEVEL);
  const inn = await sample(page, 10000, at, 'in', (rows) => rows.length && rows.at(-1).x > PIT0 + HALF_BASE + 5);
  await shot(page, '1-dug-in');
  await order(page, id, 0, DIG, CROWD);
  const curl = await sample(page, 1500, at, 'curl');
  await order(page, id, 0, CARRY, CROWD);
  const lift = await sample(page, 4000, at, 'lift');
  await shot(page, '2-raised');
  const raised = lift.slice(-5);
  const room = raised[0]?.room ?? 0;
  const loadKg = mean(raised, 'inside') * kg;
  check('the bucket digs in', inn.length > 0 && Math.max(...inn.map((r) => r.x)) > PIT0 + HALF_BASE, { deepest_x: r2(Math.max(...inn.map((r) => r.x))), dug_kg: Math.round(mean(curl.slice(-3), 'inside') * kg) });
  check(`raised, the bucket carries at least ${CARRIED.toFixed(2)} of its box`, loadKg >= CARRIED * room * kg, { load_kg: Math.round(loadKg), box_kg: Math.round(room * kg), grains: r2(mean(raised, 'inside')), boom: r2(raised.at(-1)?.arm), bucket: r2(raised.at(-1)?.tilt) });

  const x0 = raised.at(-1)?.x ?? 0;
  await order(page, id, -BACK, TRAVEL, CROWD);
  const out = await sample(page, 15000, at, 'out', (rows) => rows.length && rows.at(-1).x < PIT0 - HALF_BASE - 3);
  const outKg = mean(out.slice(-3), 'inside') * kg;
  const on = await sample(page, 8000, at, 'on', (rows) => rows.length && rows.at(-1).x < ON_X);
  await order(page, id, 0, TRAVEL, CROWD);
  const hold = await sample(page, 1500, at, 'hold');
  await shot(page, '3-carried-out');
  const heldKg = mean(hold.slice(-5), 'inside') * kg;
  const driven = (x0 - (hold.at(-1)?.x ?? x0)) * S;
  check('it carries the load out of the pit and on, over 3 m', driven >= 3 && heldKg >= CARRIED * room * kg && heldKg >= (1 - HELD_LOSS) * outKg, { driven_m: r2(driven), raised_kg: Math.round(loadKg), out_kg: Math.round(outKg), held_kg: Math.round(heldKg), lost_on_flat: r2(1 - heldKg / Math.max(outKg, 1e-9)), pins_hold: !hold.some((r) => r.broken) });

  await order(page, id, 0, CARRY, HIGH);
  const up = await sample(page, 2500, at, 'up');
  // The boom's torque raised with the load, clear of the ground (low, the bucket can rest on it), against the same pose
  // emptied below; the servo's reading swings with the chassis's rocking, so over 2.5 s.
  const aloft = await sample(page, 2500, at, 'aloft');
  const loadedNm = mean(aloft, 'arm_nm');
  const aloftKg = mean(aloft, 'inside') * kg;
  const upKg = mean(aloft.slice(-3), 'inside') * kg;
  const heapBefore = mean(aloft.slice(-3), 'heap');
  await order(page, id, 0, CARRY, TIP);
  const swing = await sample(page, 5000, at, 'swing', (rows) => rows.length && rows.at(-1).floor < -REPOSE);
  const tip = await sample(page, 2000, at, 'tip');
  await shot(page, '4-tipped');
  const leftKg = mean(tip.slice(-3), 'inside') * kg;
  const pouredKg = upKg - leftKg;
  const landedKg = (mean(tip.slice(-3), 'heap') - heapBefore) * kg;
  check(`tipped past repose, at least ${DUMPED} of it pours out within 2 s`, upKg > 0 && swing.length > 0 && leftKg <= (1 - DUMPED) * upKg, { raised_kg: Math.round(upKg), left_kg: Math.round(leftKg), floor_deg: r2(tip.at(-1)?.floor), bucket: r2(tip.at(-1)?.tilt) });
  check('and lands below the bucket, a heap on the flat', landedKg >= 0.5 * pouredKg, { landed_kg: Math.round(landedKg), poured_kg: Math.round(pouredKg) });
  await order(page, id, 0, CARRY, HIGH);
  await page.waitForTimeout(3000);
  const after = await sample(page, 2500, at, 'emptied');
  await shot(page, '5-emptied');
  const emptyNm = mean(after, 'arm_nm');
  const lever = (loadedNm - emptyNm) / Math.max(aloftKg * G, 1e-9);
  check('the boom feels the load: its torque rises by about the load\'s weight at its reach', aloftKg > 0 && lever > 0.5 * REACH_M && lever < 2 * REACH_M, { load_kg: Math.round(aloftKg), loaded_nm: Math.round(loadedNm), emptied_nm: Math.round(emptyNm), lever_m: r2(lever), left_in_kg: Math.round(mean(after, 'inside') * kg) });
  const grains = series.rows.map((r) => r.grains);
  // Driven from the keys, last so it leaves the run above alone: Q held crowds the bucket back, and let go its order
  // stands (the tilt goes back to 0 with drive and lay unchanged, control.js beside match.player).
  const ordered = () => page.evaluate(([id]) => jpMachines.list().find((m) => m.id === id)?.tilt?.[0] ?? NaN, at);
  await page.evaluate(([id]) => jpControl.choose(jpControl.keys().find((k) => k.kind === 'machine' && k.id === id)?.key), at);
  await page.waitForTimeout(500);
  const q0 = await ordered();
  await page.keyboard.down('q');
  await page.waitForTimeout(250);
  await page.keyboard.up('q');
  await page.waitForTimeout(300);
  const [q1, q2] = [await ordered(), await page.waitForTimeout(1000).then(ordered)];
  check('Q held tilts the bucket and let go it stands', q1 - q0 > 3 && Math.abs(q2 - q1) < 0.5, { from_deg: r2(q0), released_deg: r2(q1), a_second_on_deg: r2(q2) });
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
