// Wheels on loose ground (pixel-game-4#285, ADR 0114) and a sheared bucket that meets its Loader (#284), checked from
// sampled series of the viewer's own state (the view's vehicles and machines, the bodies' trace), not from pictures.
//   0. the grip itself: a Loader put down on the deep sand of `?start=beach` and driven at full throttle moves off with
//      its wheels gripping (the view's grip and loose load), at least as far as on the reference viewer (the train
//      branch, no wheel grip, where the wheels' turning pixels push the grains like a paddle). The sand does not bear
//      it yet (#240), so it sinks as it goes; the beach's sand is 10 m deep, so it never reaches rock;
//   1. the sand pit: on the tankfield the Loader, its boom lowered into the sand, drives forward off the flat into the
//      pit on its own wheels, the sand carrying it (its loose-ground load), the bucket digging (the sand's resistance
//      on its weld, the weld whole); it raises the boom out of the sand and backs out onto the flat under its own power;
//   2. the sheared bucket: in the machine yard it runs into the end wall until the bucket's weld breaks, backs off,
//      and drives at the bucket where it fell: the bucket is struck and pushed along the Loader's way.
// Non-zero on any miss. Every series is written to ~/Movies/jelly-traction/series.json, with stills beside it.
// node tools/traction-check.mjs [base] [reference base]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/traction/';
const refBase = process.argv[3] ?? 'https://pixel-game-4.projects.localhost/b/train/';
const OUT = `${process.env.HOME}/Movies/jelly-traction`;
mkdirSync(OUT, { recursive: true });
// The tankfield (public/viewer/starts.js TANKFIELD), world pixels less the wall: the sand pit's ends. The Loader's wheels
// are 2.2 m apart (data/machines.toml), 7.3 px either side of its middle at x10's 15 cm pixels, so both are on the
// sand with its middle past PIT0 + 7.3, and both off it with its middle short of PIT0 - 7.3.
const PIT0 = 250, PIT1 = 330, HALF_BASE = 2.2 / 2 / 0.15;
// Wall pixels on each side of the box (starts.js WALL): the views report world pixels from the outer edge.
const WALL = 4;
// The boom's orders, degrees from level: down into the sand, up to carry.
const DIG = -10, CARRY = 20;
// The beach (starts.js): sand 160 px wide and 70 deep from the box's inside left; the Loader goes down in the middle.
const BEACH_X = 60, BEACH_TOP = 70;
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
  await page.waitForFunction(() => jpMachines.list().length >= 1, null, { timeout: 15000 }).catch(() => {});
  await page.mouse.move(5, 5);
  return page;
}
const wait = (page, ms) => page.waitForTimeout(ms);
// Each 100 ms for up to `ms`: `read(arg)` in the page; `stop(rows)` true ends it early.
async function sample(page, ms, read, arg, stop = () => false) {
  const out = [];
  const t0 = Date.now();
  while (Date.now() - t0 < ms && !stop(out)) {
    out.push({ t: +((Date.now() - t0) / 1000).toFixed(2), ...(await page.evaluate(read, arg)) });
    await wait(page, 100);
  }
  return out;
}
// The Loader's middle in pixels from the box's inside (as starts.js places it), its speed and along-x velocity, the
// load on loose ground and on rock, N, the boom's angle, the bucket's weld load, N, and a freed part's body pose.
const loader = ([id, wall]) => {
  const v = JSON.parse(jpDebug.view().vehicles()).find((r) => r.id === id);
  const m = jpMachines.list().find((r) => r.id === id);
  if (!v || !m) return { gone: true };
  const row = { x: v.x - wall, y: v.y - wall, speed: v.speed, vx: v.hull_vx, loose: v.loose_n, rock: v.rock_n, arm: m.arm?.[1] ?? null, weld: m.weld_n[0] ?? 0, broken: m.broken, grip: m.grip_n ?? null };
  if (m.freed?.length) {
    const b = jpDebug.view().body_trace().split('\n').map((l) => l.split(' ')).find((f) => f[0] === 'body' && +f[1] === m.freed[0]);
    if (b) Object.assign(row, { bx: +b[2] - wall, by: +b[3] - wall, bvx: +b[4], bspin: +b[6] });
  }
  return row;
};
const cmd = (page, id, throttle, armDeg) => page.evaluate(([id, t, a]) => jpDebug.view().command(id, t, 0, a), [id, throttle, armDeg]);
const mean = (rows, k) => rows.reduce((a, r) => a + r[k], 0) / Math.max(rows.length, 1);
const r2 = (q) => (q == null ? q : +q.toFixed(2));

// A Loader put down on the beach's sand, driven at full throttle for 3 s: its series.
async function onBeach(url) {
  const page = await open(url);
  await wait(page, 3000);
  const id = await page.evaluate(([x, y, w]) => jpDebug.view().machine('Loader', x + w, y + w, 1), [BEACH_X, BEACH_TOP, WALL]);
  await wait(page, 300);
  await cmd(page, id, 1, 0);
  const run = await sample(page, 3000, loader, [id, WALL]);
  await cmd(page, id, 0, 0);
  const errs = page.errors;
  await page.close();
  return { run, errs, id };
}

try {
  // 0: the grip, here and on the reference.
  const here = await onBeach(`${base}?scale=10&start=beach`);
  const ref = await onBeach(`${refBase}?scale=10&start=beach`);
  series.beach = { here: here.run, ref: ref.run };
  const travel = (run) => (run.length ? run.at(-1).x - run[0].x : 0);
  const [th, tr] = [travel(here.run), travel(ref.run)];
  const gripped = here.run.filter((r) => r.loose > 0 && r.grip > 0);
  check('on deep sand the wheels grip: the Loader drives off', th > 6 && gripped.length > here.run.length / 2, { moved_px: r2(th), sank_px: r2(here.run[0]?.y - here.run.at(-1)?.y), mean_grip_n: Math.round(mean(gripped, 'grip')), mean_loose_n: Math.round(mean(gripped, 'loose')) });
  // Without the grip (train) the wheels' turning pixels already push the grains, a paddle; so this is a floor, not a gap.
  check('at least as far as where wheels had no grip of their own (train)', th > 0.8 * tr, { train_moved_px: r2(tr), train_top_m_s: r2(Math.max(...ref.run.map((r) => r.vx))), here_top_m_s: r2(Math.max(...here.run.map((r) => r.vx))) });
  check('no errors on the beach', here.errs.length === 0, here.errs.slice(0, 3));

  // 1: the sand pit.
  const page = await open(`${base}?scale=10&start=tankfield`);
  const id = await page.evaluate(() => jpMachines.list()[0]?.id);
  check('the tankfield has the Loader', id != null);
  await wait(page, 3000);
  const at = [id, WALL];
  const rest = await page.evaluate(loader, at);
  check('it stands on the flat facing the pit, its back clear of the ditch', rest.x + HALF_BASE < PIT0 && rest.x - HALF_BASE > 218 && rest.speed < 0.2, { x: r2(rest.x), speed: r2(rest.speed) });
  // Empty, the boom up: the weld's load.
  await cmd(page, id, 0, CARRY);
  await wait(page, 3500);
  const empty = mean(await sample(page, 1000, loader, at), 'weld');
  await page.screenshot({ path: `${OUT}/1-rest.png` });
  await cmd(page, id, 0, DIG);
  await wait(page, 3500);
  // In: forward, the bucket in the sand, until both wheels are well on it or 10 s.
  await cmd(page, id, 1, DIG);
  const inn = await sample(page, 10000, loader, at, (rows) => rows.length && rows.at(-1).x > PIT0 + HALF_BASE + 5);
  series.into = inn;
  await page.screenshot({ path: `${OUT}/2-in-the-pit.png` });
  await cmd(page, id, 0, DIG);
  await wait(page, 1000);
  const deep = Math.max(...inn.map((r) => r.x));
  const onSand = inn.filter((r) => r.x > PIT0 + HALF_BASE);
  check('it drives off the flat into the pit, both wheels on the sand', deep > PIT0 + HALF_BASE + 4, { deepest_x: r2(deep), from: r2(rest.x) });
  check('the sand carries it there (load on loose ground)', onSand.length > 0 && onSand.some((r) => r.loose > 0), { loose_n: onSand.map((r) => Math.round(r.loose)).slice(-5) });
  // Dig: the bucket, lowered, goes through the sand as the wheels push it in; the sand's resistance is on its weld. The
  // bucket does not hold what it digs yet (docs/plans/machines.md, next 4), so no carried load is asserted.
  const digging = mean(onSand, 'weld');
  check('the bucket digs through the sand: its weld carries the sand\'s resistance, over twice empty', digging > 2 * empty, { empty_n: Math.round(empty), digging_n: Math.round(digging), broken: inn.at(-1).broken });
  // The boom up out of the sand.
  await cmd(page, id, 0, CARRY);
  const lift = await sample(page, 5000, loader, at);
  series.lift = lift;
  await page.screenshot({ path: `${OUT}/3-boom-up.png` });
  check('the boom comes up out of the sand to carry', Math.abs(lift.at(-1).arm - CARRY) < 3 && lift.at(-1).broken === 0, { arm: r2(lift.at(-1).arm) });
  // Out: reverse until the front wheel is back on the flat, or 15 s.
  await cmd(page, id, -1, CARRY);
  const out = await sample(page, 15000, loader, at, (rows) => rows.length && rows.at(-1).x < PIT0 - HALF_BASE - 3);
  await cmd(page, id, 0, CARRY);
  series.out = out;
  await wait(page, 1500);
  await page.screenshot({ path: `${OUT}/4-backed-out.png` });
  const end = await page.evaluate(loader, at);
  const inPit = out.filter((r) => r.x > PIT0 + HALF_BASE - 2);
  const back = inPit.length ? Math.min(...inPit.map((r) => r.vx)) : 0;
  check('it backs out of the pit under its own power', end.x < PIT0 - HALF_BASE, { end_x: r2(end.x), took_s: out.at(-1)?.t });
  check('reversing on the sand it moves back', back < -0.5, { fastest_back_on_sand_m_s: r2(back) });
  check('no errors on the tankfield', page.errors.length === 0, page.errors.slice(0, 3));
  await page.close();

  // 2: the sheared bucket, in the yard.
  const yard = await open(`${base}?scale=10&start=machineyard`);
  const yid = await yard.evaluate(() => jpMachines.list()[0]?.id);
  const ya = [yid, WALL];
  await wait(yard, 2500);
  await cmd(yard, yid, 1, 0);
  const ram = await sample(yard, 45000, loader, ya, (rows) => rows.filter((r) => r.broken > 0).length > 10);
  series.ram = ram;
  const hit = ram.find((r) => r.broken > 0);
  check('into the yard\'s end wall the bucket\'s weld breaks', !!hit, hit ? { x: r2(hit.x), at_s: hit.t } : 'whole');
  const wallX = Math.max(...ram.map((r) => r.x));
  await cmd(yard, yid, -1, 0);
  await wait(yard, 2500);
  await cmd(yard, yid, 0, 0);
  await wait(yard, 2500);
  const lying = await yard.evaluate(loader, ya);
  await yard.screenshot({ path: `${OUT}/5-bucket-off.png` });
  check('the bucket lies off the Loader, a free body', lying.bx != null && lying.x < wallX - 5, { loader_x: r2(lying.x), bucket_x: r2(lying.bx) });
  await cmd(yard, yid, 1, 0);
  const at2 = await sample(yard, 6000, loader, ya);
  await cmd(yard, yid, 0, 0);
  series.at_bucket = at2;
  await yard.screenshot({ path: `${OUT}/6-at-the-bucket.png` });
  const moved = Math.max(...at2.map((r) => Math.hypot(r.bx - lying.bx, r.by - lying.by)));
  const struck = at2.some((r) => Math.abs(r.bvx) > 0.3 || Math.abs(r.bspin) > 0.3);
  const pushed = at2.at(-1).bx - lying.bx;
  check('the Loader strikes the bucket: it is moved', struck && moved > 1, { bucket_moved_px: r2(moved), struck });
  check('and pushed along the Loader\'s way, not passed through', pushed > 1, { bucket_dx_px: r2(pushed), loader_from: r2(at2[0].x), loader_to: r2(at2.at(-1).x) });
  check('no errors in the yard', yard.errors.length === 0, yard.errors.slice(0, 3));
  await yard.close();
} catch (e) {
  check('ran to the end', false, String(e).split('\n')[0]);
}
writeFileSync(`${OUT}/series.json`, JSON.stringify(series));
console.log(results.join('\n'));
await browser.close();
process.exit(ok ? 0 : 1);
