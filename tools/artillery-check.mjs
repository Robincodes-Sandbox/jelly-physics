// The aimed shot and the matter weapons in the viewer (pixel-game-4#265, #266), checked from recorded data: on the
// tankfield start, driven, Tank 1's power steps on - and = (a tenth, a hundredth with shift), the wheel over the world
// and the pad's d-pad; the sight's arc (`jpControl.arc`, the engine's `aim_preview`) starts at the muzzle, lands on
// the ground or another's body, a lob's shortens with less power, and its numbers are in the panel; the main gun fired at half power takes back less
// momentum than at full; the mortar's blob is the row's mass to half a particle, its momentum its mass times the arc's
// muzzle speed to 1e-3, nothing refused; the lava sprayer streams while the trigger is held and stops on letting go.
// Prints the series as JSON lines and a verdict; non-zero on any miss. With a directory, a still of the arc there.
// node tools/artillery-check.mjs [url] [still dir]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/artillery/?scale=10&start=tankfield';
const stills = process.argv[3] ?? '';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
await page.addInitScript(() => {
  const pad = { id: 'Xbox Wireless Controller (STANDARD GAMEPAD)', index: 0, connected: false, mapping: 'standard', timestamp: 0,
    axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, touched: false, value: 0 })) };
  globalThis.stubPad = pad;
  navigator.getGamepads = () => [pad.connected ? pad : null, null, null, null];
});
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
const wait = (ms) => page.waitForTimeout(ms);
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const series = (name, rows) => console.log(JSON.stringify({ series: name, rows }));
const st = () => page.evaluate(() => jpControl.state());
const tank = () => page.evaluate(() => jpControl.mounts().find((m) => m.label === 'Tank 1'));
const arc = () => page.evaluate(() => jpControl.arc());
const choose = async (label) => { for (let k = 0; k < 8 && (await st()).chosen !== label; k++) { await page.keyboard.press('c'); await wait(60); } };
const r3 = (x) => +x.toFixed(3);
const PAD_UP = 12, PAD_DOWN = 13;
const button = (i, v) => page.evaluate(([i, v]) => { stubPad.buttons[i] = { pressed: v > 0.5, touched: v > 0, value: v }; }, [i, v]);
const tap = async (i) => { await button(i, 1); await wait(90); await button(i, 0); await wait(90); };
// Waits for the arc to be flown for the power and aim now (control.js flies it again within its ARC_MS).
const settled = async () => { await wait(400); return arc(); };
const reach = (a, m) => Math.abs(a.end[0] - m.row.muzzle[0]);

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => jpControl.state().list.length >= 4, null, { timeout: 15000 }).catch(() => {});
  await wait(2500);
  const box = await page.evaluate(() => { const r = document.querySelector('.pane canvas').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
  const at = (fx, fy) => [box[0] + box[2] * fx, box[1] + box[3] * fy];
  await choose('Tank 1');
  check('Tank 1 driven', (await st()).chosen === 'Tank 1');
  await page.mouse.move(...at(0.62, 0.3));
  await wait(2500);

  // The power on the keys, the wheel and the pad.
  const steps = [];
  const power = async (how) => { const p = (await tank()).power; steps.push({ how, power: r3(p) }); return p; };
  const p0 = await power('start');
  for (let i = 0; i < 3; i++) await page.keyboard.press('Minus');
  const p1 = await power('- x3');
  await page.keyboard.press('Shift+Minus');
  const p2 = await power('shift -');
  await page.keyboard.press('Equal');
  const p3 = await power('=');
  await page.mouse.wheel(0, -60);
  await wait(100);
  const p4 = await power('wheel up');
  await page.mouse.wheel(0, 120);
  await wait(100);
  const p5 = await power('wheel down x2');
  await page.evaluate(() => { stubPad.connected = true; });
  await wait(300);
  await tap(PAD_DOWN);
  const p6 = await power('d-pad down');
  await tap(PAD_UP);
  await tap(PAD_UP);
  const p7 = await power('d-pad up x2');
  for (let i = 0; i < 12; i++) await page.keyboard.press('Equal');
  const p8 = await power('= x12');
  for (let i = 0; i < 12; i++) await page.keyboard.press('Minus');
  const p9 = await power('- x12');
  series('power', steps);
  const near = (a, b) => Math.abs(a - b) < 1e-6;
  check('power starts at 1', near(p0, 1), p0);
  check('- three times: 0.7', near(p1, 0.7), p1);
  check('shift -: 0.69', near(p2, 0.69), p2);
  check('=: 0.79', near(p3, 0.79), p3);
  check('wheel up a step: 0.89', near(p4, 0.89), p4);
  check('wheel down two steps: 0.69', near(p5, 0.69), p5);
  check('d-pad down: 0.59', near(p6, 0.59), p6);
  check('d-pad up twice: 0.79', near(p7, 0.79), p7);
  check('= past the top holds at 1', near(p8, 1), p8);
  check('- past the bottom holds at 0.1', near(p9, 0.1), p9);
  await page.evaluate(() => { stubPad.connected = false; });
  await page.mouse.move(...at(0.62, 0.3));

  // The arc, the gun laid by the mount (world pixels from the muzzle, so the pointer is left still): the main gun down
  // onto the ground ahead at full and half power lands, from the muzzle, its speed as the power; up and out of the
  // world it ends without landing; the mortar's lob reaches less with less power.
  const key = (await page.evaluate(() => jpControl.keys().find((k) => k.label === 'Tank 1'))).key;
  const lay = async (dx, dy) => {
    const m = await tank();
    const f = m.row.facing;
    await page.evaluate(([k, x, y]) => jpControl.mount(k).aim(x, y), [key, m.row.muzzle[0] + f * dx, m.row.muzzle[1] + dy]);
    await wait(2500);
  };
  const arcAt = async (p, label) => {
    await page.evaluate((p) => jpControl.power({ to: p }), p);
    const a = await settled();
    const m = await tank();
    const first = a?.points[0];
    return { label, end: a?.end.map(r3), power: p, el: r3(m.row.facing < 0 ? 180 - m.row.bore : m.row.bore), n: a?.points.length ?? 0, hit: a?.hit, t: a && r3(a.t), speed: a && r3(a.speed), reach: a && r3(reach(a, m)), from_muzzle: first && r3(Math.hypot(first[0] - m.row.muzzle[0], first[1] - m.row.muzzle[1])) };
  };
  await page.evaluate(() => jpControl.pick({ i: 0 }));
  await lay(250, -40);
  const down = [await arcAt(1, 'main gun down'), await arcAt(0.5, 'main gun down')];
  await lay(200, 200);
  const up = await arcAt(1, 'main gun up');
  if (stills) await page.screenshot({ path: `${stills}/arc-main-gun-meets-turret.png` });
  const hudUp = await page.evaluate(() => document.querySelector('.ctl-hud')?.textContent ?? '');
  const lob = [];
  const mortarAt = (await tank()).weapons.findIndex((w) => w.kind === 'blob');
  if (mortarAt >= 0) {
    await page.evaluate((i) => jpControl.pick({ i }), mortarAt);
    for (const p of [1, 0.6, 0.3]) lob.push(await arcAt(p, 'mortar lob'));
  }
  series('arcs', [...down, up, ...lob]);
  check('the main gun\'s arc down onto the ground lands at full and half power', down.every((a) => a.hit === true && a.n >= 2), down.map((a) => [a.hit, a.n]));
  check('a round\'s arc starts at the muzzle (within 2 px)', [...down, up].every((a) => a.from_muzzle <= 2), [...down, up].map((a) => a.from_muzzle));
  // A blob leaves as a clump whose centre is its radius and a pixel ahead (jp-gpu emit.rs `blob`).
  const blobR = Math.sqrt(119 / Math.PI) + 1;
  check('the lob\'s arc starts at the clump\'s centre, its radius and a pixel out (within 1 px)', lob.every((a) => Math.abs(a.from_muzzle - blobR) <= 1), { got: lob.map((a) => a.from_muzzle), want: r3(blobR) });
  check('the muzzle speed goes as the power', Math.abs(down[1].speed / down[0].speed - 0.5) < 1e-3, down.map((a) => a.speed));
  // Up at the tank's top elevation the turret's barrel stands in the way on tankfield: the arc ends on it (within
  // 4 px of the barrel's line, behind its muzzle), as the round would. Leaving the world is jp-play's
  // `a_shot_leaving_the_world_ends_on_its_edge`.
  const tur = (await page.evaluate(() => jpControl.mounts().find((m) => m.label === 'Turret 1')))?.row;
  const upEnd = up.end;
  let onBarrel = null;
  if (tur && upEnd) {
    const b = tur.bore * Math.PI / 180, dx = upEnd[0] - tur.muzzle[0], dy = upEnd[1] - tur.muzzle[1];
    onBarrel = { across: r3(Math.abs(-Math.sin(b) * dx + Math.cos(b) * dy)), along: r3(Math.cos(b) * dx + Math.sin(b) * dy) };
  }
  check('up at the top elevation the arc ends on the turret\'s barrel', up.hit === true && onBarrel && onBarrel.across <= 4 && onBarrel.along <= 0 && /0\.02 s/.test(hudUp), { onBarrel, end: upEnd, turret: tur && { muzzle: tur.muzzle, bore: tur.bore, x: tur.x, y: tur.y }, hud: hudUp.slice(0, 50) });
  check('the mortar\'s lob lands at each power, reaching less with less', lob.length === 3 && lob.every((a) => a.hit) && lob[0].reach > lob[1].reach && lob[1].reach > lob[2].reach, lob.map((a) => [a.hit, a.reach]));
  const hud = await page.evaluate(() => document.querySelector('.ctl-hud')?.textContent ?? '');
  check('the panel shows the power, speed, time and range', /pow 30%/.test(hud) && / m\/s/.test(hud) && / s \d/.test(hud) && /kg/.test(hud), hud.slice(0, 80));
  const svgArc = await page.evaluate(() => (document.querySelector('svg polyline.arc')?.getAttribute('points') ?? '').split(' ').length);
  check('the sight draws the arc', svgArc > 3, svgArc);
  if (stills) await page.screenshot({ path: `${stills}/arc-mortar-low-power.png` });
  await lay(250, -40);

  // The main gun at full and half power: the momentum taken back.
  const fire = async (p) => {
    await page.evaluate((p) => jpControl.power({ to: p }), p);
    await page.evaluate(() => jpControl.pick({ i: 0 }));
    for (let k = 0; k < 60 && (await tank()).weapons[0].wait > 0; k++) await wait(100);
    await wait(150);
    const before = (await tank()).weapons[0].shots;
    await page.keyboard.press('f');
    await wait(300);
    const w = (await tank()).weapons[0];
    return { power: p, fired: w.shots - before, j: w.last?.j ?? 0 };
  };
  const full = await fire(1);
  const half = await fire(0.5);
  series('main gun fired', [full, half]);
  check('the main gun fired at full and half power', full.fired === 1 && half.fired === 1, [full.fired, half.fired]);
  check('half power takes back less momentum', half.j > 0 && half.j < full.j, [full.j, half.j]);

  // The mortar's blob: its mass and momentum.
  const ms = await tank();
  const mortar = ms.weapons.findIndex((w) => w.kind === 'blob');
  const sprayer = ms.weapons.findIndex((w) => w.kind === 'stream');
  check('Tank 1 carries a blob and a stream row', mortar >= 0 && sprayer >= 0, ms.weapons.map((w) => w.kind));
  if (mortar >= 0) {
    await page.keyboard.press(`Digit${mortar + 1}`);
    await lay(200, 200);
    await page.evaluate(() => jpControl.power({ to: 0.8 }));
    const a = await settled();
    if (stills) await page.screenshot({ path: `${stills}/arc-mortar-blob.png` });
    await page.keyboard.press('f');
    await wait(300);
    const w = (await tank()).weapons[mortar];
    const l = w.last ?? {};
    const pm = Math.hypot(...(l.p ?? [0, 0]));
    const row = { kg_row: w.blob_kg, kg: l.kg, count: l.j, refused: l.refused, p: pm, speed_arc: a?.speed, arc_hit: a?.hit, arc_n: a?.points.length };
    series('mortar blob', [row]);
    check('the blob went out whole', l.j > 0 && l.refused === 0, { count: l.j, refused: l.refused });
    check('its mass is the row\'s to half a particle', Math.abs(l.kg - w.blob_kg) <= 0.5 * l.kg / Math.max(1, l.j) + 1e-6, [l.kg, w.blob_kg]);
    check('its momentum is its mass times the arc\'s muzzle speed, to 1e-3', a && Math.abs(pm / (l.kg * a.speed) - 1) < 1e-3, [pm, l.kg * (a?.speed ?? 0)]);
    if (stills) { await wait(500); await page.screenshot({ path: `${stills}/mortar-blob-in-flight.png` }); }
  }

  // The lava sprayer: on while held, off on letting go.
  if (sprayer >= 0) {
    await page.keyboard.press(`Digit${sprayer + 1}`);
    await page.evaluate(() => jpControl.power({ to: 1 }));
    const a = await settled();
    const s0 = (await tank()).weapons[sprayer].shots;
    await page.keyboard.down('Space');
    const held = [];
    for (let i = 0; i < 10; i++) { await wait(100); const m = await tank(); held.push({ t: r3(m.t), streaming: m.streaming, shots: m.weapons[sprayer].shots - s0 }); }
    if (stills) await page.screenshot({ path: `${stills}/lava-sprayer.png` });
    await page.keyboard.up('Space');
    await wait(300);
    const m = await tank();
    const after = m.weapons[sprayer].shots - s0;
    await wait(300);
    const later = (await tank()).weapons[sprayer].shots - s0;
    series('sprayer held', held);
    check('the sprayer has an arc', (a?.points.length ?? 0) > 3, a?.points.length);
    check('held a second, it streams every tick', held.at(-1).streaming === true && held.at(-1).shots > 30, held.at(-1));
    check('let go, it stops', m.streaming === false && later === after, { streaming: m.streaming, after, later });
  }
} catch (e) {
  check('ran to the end', false, String(e));
}
for (const r of results) console.log(r);
if (errors.length) console.log('page errors:', errors.slice(0, 5));
console.log(ok && !errors.length ? 'artillery-check: all ok' : 'artillery-check: MISSES');
await browser.close();
process.exit(ok && !errors.length ? 0 : 1);
