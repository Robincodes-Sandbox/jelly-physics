// Figures in the viewer (pixel-game-4#271, docs/plans/characters.md), checked from series the page records each frame
// (jpCharacters' rows against the engine's tick count), not from pictures. On the tankfield at x2.5 (the toy factor
// b = 0.25, ADR 0107): `?figure=1` puts one down and takes it; on the flat past the ditch a second walks right over
// rock and onto the sand pit at walk_m_s sqrt b; it jumps to (J/m)^2 / 2g; a third, driven from the page, fires its
// pistol at it, and the round's impulse through the hits path knocks it past the capture point: it falls, lies, and is
// back on its feet getup_s sqrt b after it starts up, and the shooter takes the recoil (#300). Stills of each go to
// ~/Movies/jelly-characters/. Non-zero on any miss.
// node tools/characters-check.mjs [url]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/characters/?start=tankfield&scale=2.5&figure=1';
const STILLS = `${homedir()}/Movies/jelly-characters`;
// The viewer's engine tick (viewer.js TICK_S), s, and gravity, m/s^2.
const TICK_S = 1 / 60;
const G = 9.81;
// data/character.toml at the adult's size, and the toy factor's laws (crates/character/src/scale.rs).
const ADULT = { kg: 75, height_m: 1.75, walk_m_s: 1.4, leg_n: 745, push_s: 0.3, knock_max_m_s: 12, getup_s: 1.6, step_reach_m: 0.85 };
// Where the checks stand figures, world px: the flat rock past the ditch, before the sand pit; the shooter to its left.
const WALK_FROM = 226;
// The knock, on the rock past the sand pit (334 to the frame's wall at 404): the struck figure, and the shooter to its
// left on the sand's edge, facing it. The lying figure slides about 45 px before friction stops it, and #300's harm
// counts any hard stop: knocked off the near flat it met the ditch's far wall at about 5 m/s and died lying (hurt is
// 2.25 m/s at x2.5). This flat is long enough to stop on. On the sand a knock can stop dead against a grain the toy
// cannot step over (one pixel); the rock is the clean case.
const STRUCK_AT = 340;
const SHOOTER_GAP_PX = 18;
// The two flats the checks use, world px: between the ditch and the sand pit, and the knock's past it. The tankfield's
// Loader (machines, #272) stands on the first and its second tank on the other; the checks take off any host there
// before they put figures down.
const FLATS = [[218, 250], [334, 404]];
// Bands: the walk's speed and the jump's apex, shares; the get-up's time, a share plus a tick either side.
const WALK_BAND = 0.05;
const APEX_BAND = 0.15;
const GETUP_BAND = 0.1;
// How long a figure let go mid-stride has to come to a stand, s: two strides at the toy walk.
const STOP_S = 1.5;
const WALKBACK_S = 40; // timeout for walking clear of the knock's line of fire
const WALKBACK_MARGIN_PX = 2; // walked this far past the limit so the stop and settle land clear of it

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
// Stills at three device pixels to one: the figure is 12 world px tall.
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 3, ignoreHTTPSErrors: true });
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
const wait = (ms) => page.waitForTimeout(ms);
const results = [];
const record = {};
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const round = (v, n = 3) => +Number(v).toFixed(n);
// Every frame of the walk and the knock, for reading back: [t s, feet x px, feet y px, vx, vy m/s, state, grounded,
// health, the frame's hardest change of speed m/s].
const trace = {};
const trace1 = (f) => [round(f.t), round(f.feet[0], 2), round(f.feet[1], 2), round(f.v[0], 2), round(f.v[1], 2), f.state, f.grounded ? 1 : 0, round(f.health ?? NaN), round(f.hitMS ?? NaN, 2)];

// The page records every frame: the engine's tick and each figure's row.
async function recorder() {
  await page.evaluate(() => {
    globalThis.figSeries = [];
    const loop = () => {
      const v = jpDebug.view();
      // Health and the hardest change of speed each tick (#300's harm), where the page has jpFigure2.
      const w = (id) => globalThis.jpFigure2?.world(id);
      if (v) globalThis.figSeries.push({ tick: v.ticks(), rows: jpCharacters.rows().map((r) => ({ ...r, health: w(r.id)?.health, hitMS: w(r.id)?.hitMS })) });
      if (globalThis.figSeries.length < 20000) requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  });
}
// The series of figure `id` from frame `from` on: { t s of game time, ...row }.
async function series(id, from = 0) {
  const s = await page.evaluate(([id, from]) => globalThis.figSeries.slice(from).map((f) => ({ tick: f.tick, r: f.rows.find((r) => r.id === id) })).filter((f) => f.r), [id, from]);
  return s.map((f) => ({ t: f.tick * TICK_S, ...f.r }));
}
const mark = () => page.evaluate(() => globalThis.figSeries.length);
const hold = async (key, ms) => { await page.keyboard.down(key); await wait(ms); await page.keyboard.up(key); };

// World px to page px over the canvas, and a still of the box round world point (x, y).
let canvas, frame;
const toPage = (x, y) => [canvas.x + (x - frame[0]) * canvas.width / frame[2], canvas.y + (frame[3] - (y - frame[1])) * canvas.height / frame[3]];
async function still(name, x, y, half = 20) {
  const [px, py] = toPage(x, y + half / 3);
  const k = canvas.width / frame[2];
  await page.screenshot({ path: `${STILLS}/${name}.png`, clip: { x: px - half * k, y: py - half * k * 0.6, width: 2 * half * k, height: 1.2 * half * k } });
}

try {
  mkdirSync(STILLS, { recursive: true });
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => jpControl.state().list.includes('Figure 1'), null, { timeout: 15000 }).catch(() => {});
  canvas = await page.locator('.pane canvas:not(.over)').boundingBox();
  frame = await page.evaluate(() => jpCharacters.frame());
  const k = await page.evaluate(() => jpDebug.scale());
  const b = k / 10;
  const want = {
    height_m: ADULT.height_m * b, kg: ADULT.kg * b ** 3, walk_m_s: ADULT.walk_m_s * Math.sqrt(b),
    apex_m: (ADULT.leg_n * ADULT.push_s / ADULT.kg) ** 2 / (2 * G) * b, knock_max_m_s: ADULT.knock_max_m_s * Math.sqrt(b),
    getup_s: ADULT.getup_s * Math.sqrt(b),
  };
  let s = await page.evaluate(() => jpControl.state());
  check('?figure=1 puts Figure 1 down and drives it', s.list.includes('Figure 1') && s.chosen === 'Figure 1', s);
  await recorder();
  await wait(1500);
  const [first] = await page.evaluate(() => jpCharacters.rows());
  check('it stands on the ground at the toy size and mass', first?.state === 'stand' && first.grounded && Math.abs(first.heightM - want.height_m) < 1e-3 && Math.abs(first.kg / want.kg - 1) < 0.01,
    first && { state: first.state, height_m: round(first.heightM), kg: round(first.kg), want_kg: round(want.kg) });
  if (first) await still('1-standing', first.feet[0], first.feet[1]);
  const pxM = first ? first.heightM / first.heightPx : 0;

  const cleared = await page.evaluate((flats) => {
    const v = jpDebug.view();
    const on = () => JSON.parse(v.vehicles()).filter((r) => flats.some(([x0, x1]) => r.x > x0 && r.x < x1));
    const gone = on().map((r) => r.kind);
    for (const r of on()) v.remove_vehicle(r.id);
    return { gone, left: on().length };
  }, FLATS);
  check('the flats are clear of hosts', cleared.left === 0, cleared);
  await wait(300);

  // The walk: a figure on the rock past the ditch, driven right across it and onto the sand.
  const walker = await page.evaluate(([x, y]) => jpCharacters.spawn(x, y, 1, true), [WALK_FROM, frame[1] + frame[3] * 0.9]);
  check('N\'s spawn puts a figure on the flat and takes it', walker >= 0 && (await page.evaluate(() => jpControl.state().chosen)).startsWith('Figure'), walker);
  await wait(800);
  let from = await mark();
  const walk = hold('d', 4000);
  await wait(2500);
  const w0 = (await series(walker, from)).at(-1);
  if (w0) await still('2-walking', w0.feet[0], w0.feet[1]);
  await walk;
  await wait(300);
  const ws = await series(walker, from);
  // While the key is held: from half a second in to the last frame still at walking speed, before the stop.
  const held = ws.findLastIndex((f) => f.v[0] > want.walk_m_s * (1 - WALK_BAND));
  const steady = ws.slice(0, held + 1).filter((f) => f.state === 'walk' && f.t > ws[0].t + 0.5);
  const sand = 254 * (frame[2] / 408);
  const speedOf = (fs) => (fs.length > 2 ? (fs.at(-1).feet[0] - fs[0].feet[0]) * pxM / (fs.at(-1).t - fs[0].t) : NaN);
  const onRock = speedOf(steady.filter((f) => f.feet[0] < sand)), onSand = speedOf(steady.filter((f) => f.feet[0] > sand + 2));
  // On the sand the box steps over grains a pixel high, so its speed is along a bumpy ground: the drive holds the
  // speed along it (the mean of |v|), and the progress across (onSand) is recorded beside it.
  const sandFrames = steady.filter((f) => f.feet[0] > sand + 2);
  const alongSand = sandFrames.reduce((a, f) => a + Math.hypot(f.v[0], f.v[1]), 0) / Math.max(1, sandFrames.length);
  const grounded = steady.filter((f) => f.grounded).length / Math.max(1, steady.length);
  record.walk = { want: round(want.walk_m_s), rock: round(onRock), sand_along: round(alongSand), sand_across: round(onSand), grounded: round(grounded), frames: steady.length };
  check(`walks at walk_m_s sqrt b on rock (${round(want.walk_m_s)} m/s)`, Math.abs(onRock / want.walk_m_s - 1) < WALK_BAND, record.walk);
  check('and along the loose sand of the pit', Math.abs(alongSand / want.walk_m_s - 1) < WALK_BAND && sandFrames.length > 2, record.walk);
  check('with its feet on the ground', grounded > 0.95, record.walk);
  // Let go mid-stride it may be stepping down or between grains; it should be standing still within STOP_S.
  let end = ws.at(-1);
  for (let k = 0; k < STOP_S * 10 && !(end?.state === 'stand' && Math.abs(end.v[0]) < 0.05); k++) {
    await wait(100);
    end = (await series(walker, (await mark()) - 1)).at(-1);
  }
  check(`and stops when let go, within ${STOP_S} s`, end && Math.abs(end.v[0]) < 0.05 && end.state === 'stand', end && { v: end.v, state: end.state });
  trace.walk = ws.map(trace1);

  // The jump, from standing on the sand.
  await wait(500);
  from = await mark();
  await hold('w', 100);
  await wait(1200);
  const js = await series(walker, from);
  const y0 = js[0]?.feet[1] ?? NaN;
  const top = Math.max(...js.map((f) => f.feet[1]));
  const apex = (top - y0) * pxM;
  record.jump = { want_m: round(want.apex_m), apex_m: round(apex), px: round(top - y0, 2), air: js.some((f) => f.state === 'air'), landed: js.at(-1)?.state };
  check(`jumps to (J/m)^2 / 2g (${round(want.apex_m)} m)`, Math.abs(apex - want.apex_m) < want.apex_m * APEX_BAND + pxM, record.jump);
  // On the sand it may land on a grain's edge and settle a step; it should be standing within STOP_S.
  for (let k = 0; k < STOP_S * 10 && record.jump.landed !== 'stand'; k++) {
    await wait(100);
    record.jump.landed = (await series(walker, (await mark()) - 1)).at(-1)?.state;
  }
  check(`and lands, standing within ${STOP_S} s`, record.jump.air && record.jump.landed === 'stand', record.jump);

  // The walker can cross the pit onto the knock's flat (at x1 it stands at 334, between the shooter and the struck
  // figure, and takes the round). Walk it back left of the shooter by a body's height before the knock.
  const clearOf = STRUCK_AT - SHOOTER_GAP_PX;
  let walkStart = Date.now(), t0;
  let back = (await series(walker, (await mark()) - 1)).at(-1);
  if (back && back.feet[0] > clearOf - back.heightPx) {
    await page.keyboard.down('a');
    walkStart = Date.now(); t0 = back?.feet[0];
    for (let k = 0; k < WALKBACK_S * 10 && back && back.feet[0] > clearOf - back.heightPx - WALKBACK_MARGIN_PX; k++) {
      await wait(100);
      back = (await series(walker, (await mark()) - 1)).at(-1);
    }
    await page.keyboard.up('a');
    for (let k = 0; k < STOP_S * 10 && !(back?.state === 'stand' && Math.abs(back.v[0]) < 0.05); k++) {
      await wait(100);
      back = (await series(walker, (await mark()) - 1)).at(-1);
    }
  }
  record.clear = back && { x: round(back.feet[0], 1), from_x: round(t0 ?? back.feet[0], 1), clear_of: clearOf, limit: round(clearOf - back.heightPx, 1), state: back.state, walked_s: round((Date.now() - walkStart) / 1000, 1) };
  check('the walker stands clear of the knock\'s line of fire', back && back.feet[0] < clearOf - back.heightPx && back.state === 'stand', record.clear);

  // The knock: a figure on the rock, and a fourth to its left firing its pistol at it, driven from the page by the
  // pointer, so the knock is toward +x.
  const struck = await page.evaluate(([x, y]) => jpCharacters.spawn(x, y, -1, false), [STRUCK_AT, frame[1] + frame[3] * 0.9]);
  await wait(800);
  const target = (await series(struck, (await mark()) - 1)).at(-1);
  knock: {
  const shooter = await page.evaluate(([x, y]) => jpCharacters.spawn(x, y, 1, true), [STRUCK_AT - SHOOTER_GAP_PX, frame[1] + frame[3] * 0.9]);
  const placed = struck >= 0 && shooter >= 0 && !!target?.feet;
  check('a shooter is put down and driven', placed, { struck, shooter, target: !!target?.feet });
  if (!placed) break knock;
  await wait(800);
  const chest = toPage(target.feet[0], target.feet[1] + target.heightPx * 0.6);
  await page.mouse.move(chest[0], chest[1]);
  await wait(500);
  const aimed = (await series(shooter, (await mark()) - 1)).at(-1);
  check('the shooter faces and points at the pointer', aimed && aimed.facing > 0 && aimed.aim !== 0, aimed && { facing: aimed.facing, aim: round(aimed.aim), feet: aimed.feet.map((v) => round(v)) });
  if (aimed) await still('3-aiming', (aimed.feet[0] + target.feet[0]) / 2, aimed.feet[1], 24);
  from = await mark();
  const shots0 = await page.evaluate(() => jpControl.mounts().find((m) => m.label === jpControl.state().chosen)?.weapons[0].shots ?? 0);
  await page.mouse.down(); await wait(60); await page.mouse.up();
  let stillAt = { fall: false, down: false, 'get-up': false };
  for (let i = 0; i < 40; i++) {
    await wait(100);
    const r = (await series(struck, (await mark()) - 1)).at(-1);
    if (r && r.state in stillAt && !stillAt[r.state]) { stillAt[r.state] = true; await still(`4-${r.state}`, r.feet[0], r.feet[1]); }
    if (r && r.state === 'stand' && stillAt['get-up']) break;
  }
  await wait(500);
  // From the last frame before the click: the shot can land before the page records another.
  const ks = await series(struck, from - 1);
  const shots = await page.evaluate(() => jpControl.mounts().find((m) => m.label === jpControl.state().chosen)?.weapons[0].shots ?? 0);
  check('one click fires one pistol round', shots - shots0 === 1, { shots0, shots });
  trace.knock = ks.map(trace1);
  const states = ks.map((f) => f.state).filter((st, i, a) => st !== a[i - 1]);
  const peak = Math.max(...ks.map((f) => Math.abs(f.v[0])));
  const capture = ADULT.step_reach_m * b * Math.sqrt(G / (0.55 * want.height_m));
  const firstState = (st) => ks.find((f) => f.state === st);
  const up = firstState('get-up'), stood = ks.find((f) => up && f.t > up.t && f.state === 'stand');
  const getup = stood && up ? stood.t - up.t : NaN;
  const last = ks.at(-1);
  record.knock = {
    states, peak_m_s: round(peak), knock_max_m_s: round(want.knock_max_m_s), capture_m_s: round(capture), getup_s: round(getup),
    want_getup_s: round(want.getup_s), falls: last?.falls, pushed_px: round((last?.feet[0] ?? NaN) - ks[0].feet[0], 1),
  };
  check('the round knocks it away from the shooter, past the capture point and no faster than knock_max', peak > capture && peak <= want.knock_max_m_s * 1.01 && record.knock.pushed_px > 0, record.knock);
  check('it falls, lies, gets up and stands', JSON.stringify(states.filter((st) => st !== 'air')) === '["stand","fall","down","get-up","stand"]', states);
  check(`the get-up takes getup_s sqrt b (${round(want.getup_s)} s)`, Math.abs(getup - want.getup_s) < want.getup_s * GETUP_BAND + 2 * TICK_S, record.knock);
  check('and it counts the fall', last?.falls === 1, last?.falls);
  // The shooter takes the round's momentum back along its aim (pixel-game-4#300): toward -x, away from the struck one.
  // The figure fires the world's pistol, as many times its own scale as the world is, so the shot throws it too.
  const recoil = await page.evaluate((id) => globalThis.jpFigure2?.world(id), shooter);
  record.recoil = recoil && { recoil_ns: [round(recoil.recoilX), round(recoil.recoilY)], states: (await series(shooter, from)).map((f) => f.state).filter((st, i, a) => st !== a[i - 1]) };
  check('the shooter takes the recoil, back along its aim', !!recoil && recoil.recoilX < 0, record.recoil);
  }

  check('no page errors', errors.length === 0, errors.slice(0, 3));
} catch (e) {
  check(`ran to the end: ${e.message}`, false);
} finally {
  await browser.close();
}
writeFileSync(`${STILLS}/series.json`, JSON.stringify(record, null, 1));
writeFileSync(`${STILLS}/trace.json`, JSON.stringify(trace));
console.log(results.join('\n'));
console.log(JSON.stringify(record));
console.log(ok ? 'characters-check: all ok' : 'characters-check: MISSED');
process.exit(ok ? 0 : 1);
