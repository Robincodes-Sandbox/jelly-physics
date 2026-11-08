// The weapon mounts in the viewer (pixel-game-4#243, ADR 0104), checked from recorded data, not pictures: the x10
// tankfield start has two tanks and a turret. Driven, a host lays its gun on the pointer (bore against the angle to
// the aim point, sampled at 10 Hz), a click fires one, holding fires at the row's rate, the main gun's reload holds
// the next for its 3 s; each shot is the engine's (`vehicle_fire`'s momentum); firing one host changes no other
// host's shot counts and no other hull's velocity; the turret fires every one of its rows; the turret tool puts a new
// one down and hands it over. Prints the series as JSON lines and a verdict; non-zero on any miss.
// node tools/mount-check.mjs [url]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/toyscale/?start=tankfield';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
const wait = (ms) => page.waitForTimeout(ms);
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const mounts = () => page.evaluate(() => jpControl.mounts());
const st = () => page.evaluate(() => jpControl.state());
const by = (ms, label) => ms.find((m) => m.label === label);
const shots = (m) => m.weapons.reduce((a, w) => a + w.shots, 0);
const choose = async (label) => { for (let k = 0; k < 8 && (await st()).chosen !== label; k++) { await page.keyboard.press('c'); await wait(60); } };
const series = (name, rows) => console.log(JSON.stringify({ series: name, rows }));
// The angle from the muzzle to the aim point, degrees, world y up, held within the host's limits as the lay law does.
const wantDeg = (row) => {
  const [mx, my] = row.muzzle, [tx, ty] = row.target;
  return (Math.atan2(ty - my, tx - mx) * 180) / Math.PI;
};
const near = (a, b) => Math.abs(((a - b + 540) % 360) - 180);

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => jpControl.state().list.length >= 5, null, { timeout: 15000 }).catch(() => {});
  // The bands were written at x10 and follow the rows' laws at the page's scale k (ADR 0107): the rifle is drawn at x1,
  // so its momentum goes as k^3.5 and the x10 band as (k/10)^3.5; the coax is `unscaled`, taken by the toy factor
  // b = min(k/10, 1), so its rate goes as 1/sqrt(b). At x10 both are the bands as written.
  const pageK = await page.evaluate(() => jpDebug.scale());
  const jBand = 1000 * (pageK / 10) ** 3.5, rateBy = 1 / Math.sqrt(Math.min(pageK / 10, 1));
  const s0 = await st();
  check('the hosts: Tank 1, Tank 2, Turret 1, Loader 1', JSON.stringify(s0.list) === '["Cursor","Tank 1","Tank 2","Turret 1","Loader 1"]', s0.list);
  await wait(2500);
  const box = await page.evaluate(() => { const r = document.querySelector('.pane canvas').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
  const at = (fx, fy) => [box[0] + box[2] * fx, box[1] + box[3] * fy];

  // Tank 1 lays on the pointer: the bore against the angle to the aim point over 4 s.
  await choose('Tank 1');
  await page.mouse.move(...at(0.55, 0.35));
  const lay = [];
  for (let t = 0; t < 40; t++) {
    const m = by(await mounts(), 'Tank 1');
    if (m.row?.target) lay.push({ t: +m.t.toFixed(2), bore: +m.row.bore.toFixed(2), want: +wantDeg(m.row).toFixed(2), wanted: m.row.wanted, limits: m.row.limits });
    await wait(100);
  }
  series('tank1-lay', lay);
  const last = lay.at(-1);
  // Within its limits the bore goes to the pointer; past them it stops at the nearer one (the tank's +20 here).
  const top = last && last.limits[1], inside = last && last.wanted < top - 0.5;
  check('Tank 1 lays its bore on the pointer, or on its limit past it, within 1 degree', !!last && (inside ? near(last.bore, last.want) < 1 : last.want > top && Math.abs(last.wanted - top) < 0.5 && Math.abs(last.bore - last.wanted) < 1.5), last);
  // A point inside the limits: the bore follows it there.
  await page.mouse.move(...at(0.75, 0.62));
  const lay2 = [];
  for (let t = 0; t < 30; t++) {
    const m = by(await mounts(), 'Tank 1');
    if (m.row?.target) lay2.push({ t: +m.t.toFixed(2), bore: +m.row.bore.toFixed(2), want: +wantDeg(m.row).toFixed(2), wanted: m.row.wanted, limits: m.row.limits });
    await wait(100);
  }
  series('tank1-lay-inside', lay2);
  const l2 = lay2.at(-1);
  check('inside its limits the bore is on the pointer within 1 degree', !!l2 && near(l2.bore, l2.want) < 1, l2);
  check('the bore slews at a finite rate (not a jump)', lay.length > 5 && near(lay[0].bore, lay[0].want) > near(last.bore, last.want), { first: lay[0], last });

  // A click fires one round of the main gun; the others' counts and hulls do not move.
  let before = await mounts();
  await page.mouse.down(); await wait(80); await page.mouse.up(); await wait(400);
  let after = await mounts();
  const main = (ms) => by(ms, 'Tank 1').weapons[0];
  check('a click fires the main gun once, the engine launching it', main(after).shots - main(before).shots === 1 && main(after).launched - main(before).launched === 1 && main(after).last.j > jBand, { ...main(after), jBand: +jBand.toFixed(2) });
  for (const other of ['Tank 2', 'Turret 1']) {
    const a = by(before, other), b = by(after, other);
    check(`${other} fires nothing when Tank 1 does`, shots(a) === shots(b), { before: shots(a), after: shots(b) });
    check(`${other}'s hull takes none of Tank 1's recoil`, Math.hypot(b.row.hull_vx - a.row.hull_vx, b.row.hull_vy - a.row.hull_vy) < 0.05, { dv: [b.row.hull_vx - a.row.hull_vx, b.row.hull_vy - a.row.hull_vy] });
  }

  // The reload: held, the trigger fires nothing more until 3 s of sim time have run, then fires the next.
  const reload = [];
  await page.mouse.down();
  for (let k = 0; k < 120; k++) {
    const w = main(await mounts()), t = by(await mounts(), 'Tank 1').t;
    reload.push({ t: +t.toFixed(2), wait: +w.wait.toFixed(2), shots: w.shots });
    if (w.shots > main(after).shots) break;
    await wait(100);
  }
  await page.mouse.up();
  series('tank1-reload', reload);
  const fired = reload.find((r) => r.shots > main(after).shots);
  const gap = fired && fired.t - main(after).last.t;
  check('the main gun fires its next round 3 s (sim) after the last', !!fired && gap > 2.9 && gap < 3.4, { gap });

  // The coax: E picks it, held 1.5 s it fires at its 20 Hz.
  await page.keyboard.press('e'); await wait(100);
  check('E picks the coax', by(await mounts(), 'Tank 1').sel === 1);
  before = await mounts();
  await page.mouse.down(); await wait(1500); await page.mouse.up(); await wait(200);
  after = await mounts();
  const cx0 = by(before, 'Tank 1').weapons[1], cx1 = by(after, 'Tank 1').weapons[1];
  const dt = by(after, 'Tank 1').t - by(before, 'Tank 1').t;
  const rate = (cx1.shots - cx0.shots - 1) / Math.max(1e-3, cx1.last.t - by(before, 'Tank 1').t - 0.25);
  check('the coax held fires at about 20 a second at x10 (1/sqrt(b) at the page scale)', cx1.shots - cx0.shots > 5 && rate > 16 * rateBy && rate < 22 * rateBy, { shots: cx1.shots - cx0.shots, rate: +rate.toFixed(1), band: [+(16 * rateBy).toFixed(1), +(22 * rateBy).toFixed(1)], simS: +dt.toFixed(2) });
  check('Tank 2 still has fired nothing', shots(by(after, 'Tank 2')) === 0);

  // Tank 2 fires on its own; Tank 1's counts hold.
  await choose('Tank 2');
  await page.mouse.move(...at(0.3, 0.4)); await wait(1500);
  before = await mounts();
  await page.mouse.down(); await wait(80); await page.mouse.up(); await wait(400);
  after = await mounts();
  check('Tank 2 fires its own main gun', main(after) && by(after, 'Tank 2').weapons[0].shots === 1, by(after, 'Tank 2').weapons[0]);
  check('Tank 1 fires nothing when Tank 2 does', shots(by(before, 'Tank 1')) === shots(by(after, 'Tank 1')));

  // The turret: each of its rows from 1 to 6 by its digit, one click each.
  await choose('Turret 1');
  await page.mouse.move(...at(0.5, 0.2)); await wait(1200);
  const rows = [];
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press(`Digit${i + 1}`); await wait(100);
    const b = by(await mounts(), 'Turret 1').weapons[i], l0 = await page.evaluate(() => jpGuns.laser?.stats.ticks ?? 0);
    await page.mouse.down(); await wait(b.row === 'laser' ? 500 : 80); await page.mouse.up(); await wait(300);
    const a = by(await mounts(), 'Turret 1').weapons[i], l1 = await page.evaluate(() => jpGuns.laser?.stats.ticks ?? 0);
    rows.push({ row: a.row, shots: a.shots - b.shots, launched: a.launched - b.launched, laserTicks: l1 - l0 });
  }
  series('turret-rows', rows);
  for (const r of rows) check(`the turret fires its ${r.row}`, r.row === 'laser' ? r.laserTicks > 5 : r.shots >= 1 && r.launched >= 1, r);
  check('the tanks fire nothing when the turret does', shots(by(await mounts(), 'Tank 2')) === 1);

  // The turret tool: Escape, X, a click on the ground puts a second turret down and the player drives it.
  await page.keyboard.press('Escape'); await page.keyboard.press('x'); await wait(100);
  // At 0.2 across, or the first point right of it the view gets: in the full-window view the materials window floats there.
  let fx = 0.2;
  while (fx < 0.5 && !(await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.matches('.pane canvas'), at(fx, 0.5)))) fx += 0.02;
  await page.mouse.click(...at(fx, 0.5)); await wait(500);
  const s1 = await st();
  check('the turret tool puts Turret 2 down and drives it', s1.list.includes('Turret 2') && s1.chosen === 'Turret 2', s1);
} catch (e) {
  check('ran to the end', false, e.message);
}
await browser.close();
for (const r of results) console.log(r);
console.log(errors.length ? `page errors: ${errors.slice(0, 5).join(' | ')}` : 'no page errors');
console.log(ok && !errors.length ? 'PASS' : 'FAIL');
process.exit(ok && !errors.length ? 0 : 1);
