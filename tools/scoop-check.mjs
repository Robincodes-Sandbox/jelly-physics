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

// The phases run on the simulation's ticks, not the wall clock (pixel-game-4#323): the viewer is paused as soon as its
// view exists and stepped a tick at a time (frames.js `.`), so every order lands on the tick it is meant for and a
// costlier GPU tick only makes the run slower, never different. Paused, the viewer's own stall and runaway guard is
// off, so the stepper keeps its own at the viewer's limits (viewer.js STALL_S, RUNAWAY_M_S, BLOWUP_M_S, FAST_S, x10).
// After each tick it waits LAND frames, ticking nothing, so the tick's copies back from the GPU (the matter's push on the
// bodies, live/bodies.rs `body_forces`, up to three ticks late in the browser; the substeps' speed) have landed before
// the next: each push then reaches the rigid step one tick on, every run, rather than when the GPU's timing allows.
const LAND = Number(process.env.LAND ?? 2);
const HZ = 60, STALL_S = 0.5, RUNAWAY_M_S = 30, BLOWUP_M_S = 200, FAST_S = 0.5, SCALE = 10;
// A grains reading every EVERY ticks (0.1 s).
const EVERY = 6;
const install = ([id, wall, top, pit0, s, every, stallS, body, blowup, fast, hz, land]) => {
  const view = () => jpDebug.view();
  const frame = () => new Promise((r) => requestAnimationFrame(r));
  const machine = () => jpMachines.list().find((r) => r.id === id);
  // One reading: the Loader's middle, px from the box's inside, the boom's and the bucket's angles (on the boom, and its
  // floor from level), the servos' torques, the pins (welds broken, parts freed), and the GPU's grains (pore-holding
  // rows: sand, soil): in the bucket's box; out of it on the flat west of the pit within 3 m of the bucket and 1 m of
  // the ground, a heap; and in all. A sheared bucket has no box: its row says so (bucket false, inside 0) rather than
  // dropping out of the series (pixel-game-4#322).
  const read = async () => {
    const v0 = view();
    for (let i = 0; i < 60 && !v0.request_pore(); i++) await frame();
    let copy = '';
    for (let i = 0; i < 120 && !(copy = v0.take_pore()); i++) await frame();
    const v = JSON.parse(v0.vehicles()).find((r) => r.id === id);
    const m = machine();
    if (!v || !m || !copy) return { gone: true };
    const grains = JSON.parse(copy).grains;
    const weld = Math.max(0, ...(m.weld_n ?? []));
    const base = { tick: v0.ticks(), x: v.x - wall, arm: m.arm?.[1] ?? null, tilt: m.tilt?.[1] ?? null, arm_nm: m.arm_nm, tilt_nm: m.tilt_nm, weld_n: weld, broken: m.broken, freed: m.freed, grains: grains.length };
    if (!m.bucket) return { ...base, bucket: false, floor: null, inside: 0, heap: 0, room: 0 };
    const [bx, by, c, sn, w, h, steel] = m.bucket;
    const cx = bx + (w / 2) * c - (h / 2) * sn;
    let inside = 0, heap = 0;
    for (const [gx, gy] of grains) {
      const dx = gx - bx, dy = gy - by;
      const u = dx * c + dy * sn, q = -dx * sn + dy * c;
      if (u >= 0 && u < w && q >= 0 && q < h) inside++;
      else if (Math.abs(gx - cx) < 3 / s && gx < wall + pit0 && gy >= wall + top && gy < wall + top + 1 / s) heap++;
    }
    return { ...base, bucket: true, floor: (Math.atan2(sn, c) * 180) / Math.PI, inside, heap, room: w * h - steel };
  };
  // The cheap per-tick reading the phases stop on: the Loader's middle and the bucket's floor.
  const peek = () => {
    const v = JSON.parse(view().vehicles()).find((r) => r.id === id);
    const m = machine(), b = m?.bucket;
    // The box's lowest corner, px from the box's inside, and its height over the pit's rock floor there (starts.js
    // PIT_FLOOR, under the sand).
    let low = null;
    if (b) for (const [u, q] of [[0, 0], [b[4], 0], [0, b[5]], [b[4], b[5]]]) {
      const cx = b[0] + u * b[2] - q * b[3] - wall, cy = b[1] + u * b[3] + q * b[2] - wall;
      if (!low || cy < low[1]) low = [cx, cy];
    }
    const rock = low ? low[1] - Math.max(18, 34 - Math.round((low[0] - 250) * 0.25)) : null;
    return { x: v ? v.x - wall : null, floor: b ? (Math.atan2(b[3], b[2]) * 180) / Math.PI : null, broken: m?.broken ?? 0, weld_n: m?.weld_n ?? [], tilt: m?.tilt?.[1] ?? null, tilt_nm: m?.tilt_nm ?? 0, arm_nm: m?.arm_nm ?? 0, low, rock };
  };
  // Every tick's pins: the heaviest weld's load and which, the bucket's angle and floor, the servos (#322: a shear is
  // one tick's load, between the grains' readings).
  const trace = [];
  let slow = 0, fastFor = 0, maxBody = 0, maxMatter = 0;
  // One tick on, asked as the `.` key asks it, waited for a frame at a time; then the guard.
  const tick = async () => {
    const v = view(), k = v.ticks(), t0 = performance.now();
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: '.', bubbles: true }));
    for (let i = 0; i < 600 && v.ticks() === k; i++) await frame();
    if (v.ticks() === k) throw new Error(`no tick past ${k}`);
    for (let i = 0; i < land; i++) await frame();
    slow = (performance.now() - t0) / 1000 > stallS ? slow + 1 : 0;
    const [matter, b] = [v.vmax(), v.body_speed()];
    maxBody = Math.max(maxBody, b); maxMatter = Math.max(maxMatter, matter);
    fastFor = matter > body ? fastFor + 1 / hz : 0;
    if (slow >= 2) throw new Error(`stalled: ticks took over ${stallS} s at tick ${k}`);
    if (!(b <= body) || !(matter <= blowup) || fastFor > fast) throw new Error(`runaway at tick ${k}: body ${b.toFixed(1)}, matter ${matter.toFixed(1)} m/s`);
  };
  // Up to `n` ticks, a reading every `every` (none when 0), the first before any; stopping on the tick `stop` (on
  // `peek`) is met.
  const run = async (n, phase, stop, readEvery = every) => {
    const rows = [], k0 = view().ticks();
    const test = stop ? new Function('p', `return ${stop}`) : () => false;
    for (let i = 0; i < n; i++) {
      if (readEvery && i % readEvery === 0) { const r = await read(); if (!r.gone) rows.push({ t: +(i / hz).toFixed(3), phase, ...r }); }
      const p = peek();
      const w = p.weld_n.reduce((a, f, j) => (f > a[0] ? [f, j] : a), [0, -1]);
      trace.push([view().ticks(), phase, +p.x?.toFixed(2), p.floor === null ? null : +p.floor.toFixed(2), p.tilt === null ? null : +p.tilt.toFixed(2), Math.round(w[0]), w[1], Math.round(p.tilt_nm), Math.round(p.arm_nm), p.broken, p.low && +p.low[0].toFixed(1), p.rock === null ? null : +p.rock.toFixed(2)]);
      if (test(p)) break;
      await tick();
    }
    return { rows, ticks: view().ticks() - k0 };
  };
  const order = (throttle, boom, bucket) => { const v = view(); v.command(id, throttle, 0, boom); v.tilt(id, 0, bucket); };
  globalThis.scoop = { run, order, read, trace: () => trace, guard: () => ({ max_body_m_s: +maxBody.toFixed(2), max_matter_m_s: +maxMatter.toFixed(2) }) };
};
const ticks = [], trace = [];
// A phase of `s` simulated seconds (at most, with a stop), its grains read every EVERY ticks.
async function sample(page, s, phase, stop = null, every = EVERY) {
  const { rows, ticks: n } = await page.evaluate(([n, phase, stop, every]) => scoop.run(n, phase, stop, every), [Math.round(s * HZ), phase, stop, every]);
  ticks.push([phase, n]);
  series.rows.push(...rows);
  return rows;
}
const settle = (page, s, phase) => sample(page, s, phase, null, 0).then(() => undefined);
// A still of the page and one close on the ditch, the flat and the pit (the viewer's layout at this viewport).
const shot = async (page, name) => {
  await page.screenshot({ path: `${OUT}/${name}.png` });
  await page.screenshot({ path: `${OUT}/${name}-close.png`, clip: { x: 840, y: 430, width: 400, height: 180 } });
};
const order = (page, id, throttle, boom, bucket) => page.evaluate(([t, a, b]) => scoop.order(t, a, b), [throttle, boom, bucket]);

try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
  await page.goto(`${base}?scale=10&start=tankfield`);
  // Paused on the first frame the view exists, so the run starts from the same tick each time (within the frame's two).
  await page.waitForFunction(() => {
    if (!globalThis.jpDebug?.view()) return false;
    const b = document.getElementById('pause');
    if (b.getAttribute('aria-pressed') !== 'true') b.click();
    return true;
  }, null, { timeout: 45000, polling: 'raf' });
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => jpMachines.list().length >= 1, null, { timeout: 15000 });
  await page.mouse.move(5, 5);
  const id = await page.evaluate(() => jpMachines.list()[0].id);
  const tick0 = await page.evaluate(() => jpDebug.view().ticks());
  const kg = await page.evaluate(([s]) => JSON.parse(jpDebug.view().materials()).find((m) => m.name === 'sand').density * s ** 3, [S]);
  const at = [id, WALL, TOP, PIT0, S];
  await page.evaluate(install, [...at, EVERY, STALL_S, RUNAWAY_M_S * SCALE, BLOWUP_M_S * SCALE, FAST_S, HZ, LAND]);
  check('the tankfield\'s Loader has a tilting bucket', await page.evaluate(([id]) => jpMachines.list().find((m) => m.id === id)?.tilt != null, at));

  await order(page, id, 0, CARRY, 0);
  await settle(page, 3, 'settle');
  await sample(page, 1, 'empty');
  await order(page, id, 0, DIG, LEVEL);
  await settle(page, 3.5, 'lower');
  await order(page, id, 1, DIG, LEVEL);
  const inn = await sample(page, 10, 'in', `p.x > ${PIT0 + HALF_BASE + 5}`);
  await shot(page, '1-dug-in');
  await order(page, id, 0, DIG, CROWD);
  const curl = await sample(page, 1.5, 'curl');
  await order(page, id, 0, CARRY, CROWD);
  const lift = await sample(page, 4, 'lift');
  await shot(page, '2-raised');
  const raised = lift.slice(-5);
  const room = raised.find((r) => r.bucket)?.room ?? 0;
  const loadKg = mean(raised, 'inside') * kg;
  check('the bucket digs in', inn.length > 0 && Math.max(...inn.map((r) => r.x)) > PIT0 + HALF_BASE, { deepest_x: r2(Math.max(...inn.map((r) => r.x))), dug_kg: Math.round(mean(curl.slice(-3), 'inside') * kg) });
  check(`raised, the bucket carries at least ${CARRIED.toFixed(2)} of its box`, room > 0 && raised.every((r) => r.bucket) && loadKg >= CARRIED * room * kg, { load_kg: Math.round(loadKg), box_kg: Math.round(room * kg), grains: r2(mean(raised, 'inside')), boom: r2(raised.at(-1)?.arm), bucket: r2(raised.at(-1)?.tilt) });

  const x0 = raised.at(-1)?.x ?? 0;
  await order(page, id, -BACK, TRAVEL, CROWD);
  const out = await sample(page, 15, 'out', `p.x !== null && p.x < ${PIT0 - HALF_BASE - 3}`);
  const outKg = mean(out.slice(-3), 'inside') * kg;
  const on = await sample(page, 8, 'on', `p.x !== null && p.x < ${ON_X}`);
  await order(page, id, 0, TRAVEL, CROWD);
  const hold = await sample(page, 1.5, 'hold');
  await shot(page, '3-carried-out');
  const heldKg = mean(hold.slice(-5), 'inside') * kg;
  const driven = (x0 - (hold.at(-1)?.x ?? x0)) * S;
  const pinsHold = !series.rows.some((r) => r.broken > 0 || !r.bucket);
  check('it carries the load out of the pit and on, over 3 m', room > 0 && hold.length > 0 && hold.every((r) => r.bucket) && driven >= 3 && heldKg >= CARRIED * room * kg && heldKg >= (1 - HELD_LOSS) * outKg, { driven_m: r2(driven), raised_kg: Math.round(loadKg), out_kg: Math.round(outKg), held_kg: Math.round(heldKg), lost_on_flat: r2(1 - heldKg / Math.max(outKg, 1e-9)), pins_hold: pinsHold });

  await order(page, id, 0, CARRY, HIGH);
  const up = await sample(page, 2.5, 'up');
  // The boom's torque raised with the load, clear of the ground (low, the bucket can rest on it), against the same pose
  // emptied below; the servo's reading swings with the chassis's rocking, so over 2.5 s.
  const aloft = await sample(page, 2.5, 'aloft');
  const loadedNm = mean(aloft, 'arm_nm');
  const aloftKg = mean(aloft, 'inside') * kg;
  const upKg = mean(aloft.slice(-3), 'inside') * kg;
  const heapBefore = mean(aloft.slice(-3), 'heap');
  await order(page, id, 0, CARRY, TIP);
  const swing = await sample(page, 5, 'swing', `p.floor !== null && p.floor < ${-REPOSE}`);
  const tip = await sample(page, 2, 'tip');
  await shot(page, '4-tipped');
  const leftKg = mean(tip.slice(-3), 'inside') * kg;
  const pouredKg = upKg - leftKg;
  const landedKg = (mean(tip.slice(-3), 'heap') - heapBefore) * kg;
  check(`tipped past repose, at least ${DUMPED} of it pours out within 2 s`, upKg > 0 && swing.length > 0 && leftKg <= (1 - DUMPED) * upKg, { raised_kg: Math.round(upKg), left_kg: Math.round(leftKg), floor_deg: r2(tip.at(-1)?.floor), bucket: r2(tip.at(-1)?.tilt) });
  check('and lands below the bucket, a heap on the flat', landedKg >= 0.5 * pouredKg, { landed_kg: Math.round(landedKg), poured_kg: Math.round(pouredKg) });
  await order(page, id, 0, CARRY, HIGH);
  await settle(page, 3, 'back');
  const after = await sample(page, 2.5, 'emptied');
  await shot(page, '5-emptied');
  const emptyNm = mean(after, 'arm_nm');
  const lever = (loadedNm - emptyNm) / Math.max(aloftKg * G, 1e-9);
  check('the boom feels the load: its torque rises by about the load\'s weight at its reach', aloftKg > 0 && lever > 0.5 * REACH_M && lever < 2 * REACH_M, { load_kg: Math.round(aloftKg), loaded_nm: Math.round(loadedNm), emptied_nm: Math.round(emptyNm), lever_m: r2(lever), left_in_kg: Math.round(mean(after, 'inside') * kg) });
  // The bucket's pins (pixel-game-4#322): a shear is its own line, with its tick (from the first order), phase and load
  // there, and the heaviest pin load of the ticks before it (they part at data/machines.toml's tilt strength_n, of the
  // slice). The grains it held at the last reading before.
  trace.push(...(await page.evaluate(() => scoop.trace())));
  const cut = trace.findIndex((r) => r[9] > 0);
  const lead = trace.slice(0, cut < 0 ? trace.length : cut);
  const top = lead.reduce((a, r) => (r[5] > a[5] ? r : a), lead[0] ?? []);
  const shear = cut < 0 ? null : trace[cut - 1];
  const lastIn = series.rows.filter((r) => r.bucket).at(-1);
  check('the bucket\'s pins hold through the run', cut < 0, shear ? { phase: trace[cut][1], tick: trace[cut][0] - tick0, load_n_at: trace[cut][5], weld_at: trace[cut][6], load_n_before: shear[5], weld: shear[6], floor: shear[3], bucket: shear[4], peak_n: top[5], peak_phase: top[1], peak_tick: top[0] - tick0, inside: lastIn?.inside, freed: series.rows.find((r) => r.broken)?.freed } : { peak_n: top[5], peak_phase: top[1], peak_tick: top[0] - tick0 });
  check('the run stays within the viewer\'s guard', true, await page.evaluate(() => scoop.guard()));
  series.tick0 = tick0;
  await page.evaluate(() => document.getElementById('pause').click());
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
series.ticks = ticks;
series.trace = trace;
writeFileSync(`${OUT}/series.json`, JSON.stringify(series));
console.log(results.join('\n'));
await browser.close();
process.exit(ok ? 0 : 1);
