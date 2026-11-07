// Machines in the viewer (pixel-game-4#272, ADR 0109), checked from sampled series of the viewer's own state
// (jpMachines, the view's vehicles), not from pictures. Four things:
//   1. speed on flat ground: the Loader in the machine yard, picked in the selector and driven by the keys, reaches its
//      governed speed (20 km/h, 5.56 m/s at x10) on the flat;
//   2. a climb: held at full throttle it goes up the yard's 25% grade, 3 m, and over the top with its bucket on; still
//      held it runs into the yard's end wall at speed, and the bucket's weld breaks;
//   3. the motored joint: the boom ordered to an angle (the intent's lay_to) gets within a degree of it and holds;
//      the up key raises it by rate;
//   4. the tank's numbers unchanged: on the tankfield, Tank 1's settled pose and its top speed under full throttle
//      match the reference viewer's (the train branch, no machines) within the frame clock's noise, and the Loader there
//      stays put while the tank drives.
// Non-zero on any miss. Every series is written to ~/Movies/jelly-machines/series.json.
// node tools/machine-check.mjs [base] [reference base]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/machines/';
const refBase = process.argv[3] ?? 'https://pixel-game-4.projects.localhost/b/train/';
const OUT = `${process.env.HOME}/Movies/jelly-machines`;
// The Loader's governed speed at x10 (data/machines.toml 20 km/h; toy factor 1 at x10, ADR 0107), m/s.
const GOVERNED = 20 / 3.6;
// The yard (public/viewer/starts.js MACHINEYARD), world pixels at density 1 less the wall: the grade's foot and top,
// and its rise.
const FOOT = 190, TOP = 270, RISE = 20;
// The machine's centre stops short of the right wall here, world pixels (the box is 400 wide at x10).
const WALL_AT = 385;
// Within this of the order, degrees: the servo holds the boom's weight with a small sag (ADR 0109).
const ARM_TOL = 1;
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const series = {};

async function open(url) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  page.errors = [];
  page.on('console', (m) => { if (m.type() === 'error') page.errors.push(m.text()); });
  page.on('pageerror', (e) => page.errors.push(`pageerror ${e.message}`));
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  return page;
}
const wait = (page, ms) => page.waitForTimeout(ms);
// Each 100 ms for `ms`: `read()` in the page, with the page's clock, s.
// `stop(rows)` true ends it early.
async function sample(page, ms, read, arg, stop = () => false) {
  const out = [];
  const t0 = Date.now();
  while (Date.now() - t0 < ms && !stop(out)) {
    out.push({ t: +((Date.now() - t0) / 1000).toFixed(2), ...(await page.evaluate(read, arg)) });
    await wait(page, 100);
  }
  return out;
}
const loader = (id) => {
  const v = JSON.parse(jpDebug.view().vehicles()).find((r) => r.id === id);
  const m = jpMachines.list().find((r) => r.id === id);
  return v && m ? { x: v.x, y: v.y, speed: v.speed, pull: m.pull_n, arm: m.arm?.[1] ?? null, order: m.arm?.[0] ?? null, broken: m.broken } : { gone: true };
};

try {
  // 1 to 3: the yard.
  const page = await open(`${base}?scale=10&start=machineyard`);
  await page.waitForFunction(() => jpMachines.list().length >= 1, null, { timeout: 15000 }).catch(() => {});
  check('the data has the Loader', (await page.evaluate(() => jpMachines.kinds())).includes('Loader'));
  const s = await page.evaluate(() => jpControl.state());
  check('the selector lists it as Loader 1', JSON.stringify(s.list) === '["Cursor","Loader 1"]', s.list);
  await wait(page, 2000);
  const id = await page.evaluate(() => jpMachines.list()[0].id);
  const rest = await page.evaluate(loader, id);
  check('it stands on the ground, still, its weld whole', rest.speed < 0.2 && rest.broken === 0, rest);

  // 3: the boom to 30 degrees by the intent, then the up key by rate.
  await page.evaluate((id) => jpDebug.view().command(id, 0, 0, 30), id);
  const arm = await sample(page, 4000, loader, id);
  series.arm = arm;
  const within = arm.find((r) => Math.abs(r.arm - 30) < ARM_TOL);
  const held = arm.slice(-10);
  check('the boom ordered to 30 deg gets within a degree', !!within, { at_s: within?.t, last: arm.at(-1)?.arm });
  check('and holds there', held.every((r) => Math.abs(r.arm - 30) < ARM_TOL), held.map((r) => +r.arm.toFixed(2)));
  await page.evaluate((id) => jpDebug.view().command(id, 0, 0, NaN), id);
  for (let k = 0; k < 4 && (await page.evaluate(() => jpControl.state().chosen)) !== 'Loader 1'; k++) await page.keyboard.press('c');
  check('C picks the Loader', (await page.evaluate(() => jpControl.state().chosen)) === 'Loader 1');
  const a0 = (await page.evaluate(loader, id)).arm;
  await page.keyboard.down('ArrowUp'); await wait(page, 400); await page.keyboard.up('ArrowUp'); await wait(page, 400);
  const a1 = (await page.evaluate(loader, id)).arm;
  check('the up key raises the boom', a1 - a0 > 2, { from: a0, to: a1 });

  // 1 and 2: right held, the flat then the grade.
  await page.mouse.move(700, 450);
  await page.keyboard.down('ArrowRight');
  // Until the bucket comes off at the end wall, a second after.
  const drive = await sample(page, 45000, loader, id, (rows) => rows.filter((r) => r.broken > 0).length > 10);
  await page.keyboard.up('ArrowRight');
  series.drive = drive;
  const flat = drive.filter((r) => r.x < FOOT - 10);
  const top = Math.max(...flat.map((r) => r.speed));
  check('on the flat it reaches its governed speed', Math.abs(top - GOVERNED) / GOVERNED < 0.05, { top: +top.toFixed(2), governed: +GOVERNED.toFixed(2) });
  const up = drive.find((r) => r.x > TOP + 5);
  const grade = drive.filter((r) => r.x > FOOT + 10 && r.x < TOP - 10);
  check('it climbs the 25% grade and goes over the top', !!up && up.y - rest.y > RISE - 3, { over_s: up?.t, rise_px: up && +(up.y - rest.y).toFixed(1), grade_m_s: grade.length ? +(grade.reduce((a, r) => a + r.speed, 0) / grade.length).toFixed(2) : null });
  check('the bucket stays on up the grade and along the top', drive.filter((r) => r.x < WALL_AT - 40).every((r) => r.broken === 0));
  const hit = drive.findIndex((r) => r.broken > 0);
  check('into the end wall at speed, its weld breaks', hit > 0 && drive[hit - 1].speed > 3, hit > 0 ? { at_s: drive[hit].t, x: drive[hit].x, speed_before: drive[hit - 1].speed } : 'whole');
  check('no errors in the yard', page.errors.length === 0, page.errors.slice(0, 3));
  await page.screenshot({ path: `${OUT}/yard-end.png` }).catch(() => {});
  await page.close();

  // 4: the tank, here and on the reference.
  const tank = async (url) => {
    const p = await open(url);
    await p.waitForFunction(() => jpControl.state().list.length >= 4, null, { timeout: 15000 }).catch(() => {});
    await wait(p, 3000);
    const rows = () => JSON.parse(jpDebug.view().vehicles());
    const t1 = (await p.evaluate(rows))[0];
    const others0 = await p.evaluate(rows);
    await p.evaluate((id) => jpDebug.view().drive(id, 1, 0), t1.id);
    const run = await sample(p, 3000, (id) => { const v = JSON.parse(jpDebug.view().vehicles()).find((r) => r.id === id); return { x: v.x, y: v.y, speed: v.speed }; }, t1.id);
    await p.evaluate((id) => jpDebug.view().drive(id, 0, 0), t1.id);
    const others1 = await p.evaluate(rows);
    const list = (await p.evaluate(() => jpControl.state())).list;
    const errs = p.errors;
    await p.close();
    const moved = others0.slice(1).map((v) => ({ kind: v.kind, dx: +((others1.find((w) => w.id === v.id)?.x ?? NaN) - v.x).toFixed(1) }));
    return { rest: { x: t1.x, y: t1.y, elevation: t1.elevation }, top: Math.max(...run.map((r) => r.speed)), run, moved, list, errs };
  };
  const here = await tank(`${base}?scale=10&start=tankfield`);
  const ref = await tank(`${refBase}?scale=10&start=tankfield`);
  series.tank = { here, ref };
  check('the tankfield lists the Loader after the tanks and the turret', JSON.stringify(here.list) === '["Cursor","Tank 1","Tank 2","Turret 1","Loader 1"]', here.list);
  check('Tank 1 settles where it does without machines', Math.abs(here.rest.x - ref.rest.x) < 0.2 && Math.abs(here.rest.y - ref.rest.y) < 0.2 && Math.abs(here.rest.elevation - ref.rest.elevation) < 0.05, { here: here.rest, ref: ref.rest });
  check('Tank 1 tops out at the same speed', Math.abs(here.top - ref.top) / ref.top < 0.02, { here: +here.top.toFixed(3), ref: +ref.top.toFixed(3) });
  check('nothing else moves while Tank 1 drives', here.moved.every((v) => Math.abs(v.dx) < 3), here.moved);
  check('no errors on the tankfield', here.errs.length === 0, here.errs.slice(0, 3));
} catch (e) {
  check('ran to the end', false, String(e).split('\n')[0]);
}
mkdirSync(OUT, { recursive: true });
writeFileSync(`${OUT}/series.json`, JSON.stringify(series));
console.log(results.join('\n'));
await browser.close();
process.exit(ok ? 0 : 1);
