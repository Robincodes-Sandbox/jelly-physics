// Settle mode and steady state in the viewer (ADR 0116, pixel-game-4#269, #270), checked from recorded data on the
// beach start (sand to the left, a pool to the right). Every frame it reads the sleep's regions on the full sim,
// settling and asleep, seconds since the youngest awake one was disturbed, the world's `settled`, vmax and the
// particle count; the particle copy gives the census by material. In order:
//   - from the load, the time to settled;
//   - sand poured: the full sim until about `full_s` after the last disturbance, then settling, then settled inside
//     BOUND_S of the last disturbance, the census unchanged from the first settling frame on;
//   - a grenade in the sand, and while its regions settle a little water poured at the far end of the pool: the
//     second restarts only its own regions (those settling or asleep before it stay so), then all settles again;
//   - the pool at rest laps: its surface rows change on the draw while the world stays settled and nothing moves;
//   - water poured into the pool wakes it, and it is steady again inside BOUND_S.
// With `&settlemode=0` in the url it runs the reference and only reports. Prints the series as JSON lines and a
// verdict; non-zero on any miss. Stills go to the directory given (default ~/Movies/jelly-settle).
// node tools/settle-check.mjs [url] [still dir]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { senseOn } from './mounted.mjs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/settle/?start=beach&settle';
const stills = process.argv[3] ?? `${homedir()}/Movies/jelly-settle`;
const FULL_S = 3.0; // data/settings.toml [settle_mode] full_s
const BOUND_S = 6.0; // settled inside this of the last disturbance
const LIMIT_S = 16; // sim seconds a phase may run before it is called unsettled
const RUNAWAY_M_S = 50;
const reference = new URL(url).searchParams.get('settlemode') === '0';
mkdirSync(stills, { recursive: true });
const tag = reference ? 'off' : 'on';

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
const check = (name, pass, got) => {
  const miss = !pass && !reference;
  results.push(`${pass ? 'ok  ' : reference ? 'ref ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`);
  if (miss) ok = false;
};
const series = (name, rows) => console.log(JSON.stringify({ series: name, mode: tag, rows }));
const r2 = (x) => +x.toFixed(2);

// Frames until the world has been settled for `hold` frames (or `limit` sim seconds), one row each.
const record = (limit, hold = 8) => page.evaluate(async ({ limit, hold }) => {
  const v = globalThis.jpDebug.view();
  const t0 = v.seconds();
  const rows = [];
  let run = 0;
  while (v.seconds() - t0 < limit && run < hold) {
    await new Promise((r) => requestAnimationFrame(r));
    const s = globalThis.jpDebug.settle();
    rows.push({ t: v.seconds() - t0, full: s.full, settling: s.settling, asleep: s.asleep, quiet: s.quiet, age: s.awakeAge, since: s.since, settled: s.settled, vmax: v.vmax(), n: v.particles() });
    run = s.settled ? run + 1 : 0;
  }
  return rows;
}, { limit, hold });
// Particles by material from a fresh copy.
const census = () => page.evaluate(async () => {
  const v = globalThis.jpGuns.view;
  const t = v.copy_tick();
  for (let k = 0; k < 200 && v.copy_tick() === t; k++) await new Promise((r) => setTimeout(r, 8));
  const c = v.copy();
  const out = {};
  for (let i = 4; i < c.length; i += 5) out[c[i]] = (out[c[i]] ?? 0) + 1;
  return out;
});
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const firstSettled = (rows) => rows.find((r) => r.settled);
// What a phase's rows say: when settling first showed and how old the youngest awake region was then, when it settled
// and how long after the last disturbance (`since` at that frame).
const summary = (rows) => {
  const s = rows.find((r) => r.settling > 0 && r.full === 0) ?? rows.find((r) => r.settling > 0);
  const d = firstSettled(rows);
  return { frames: rows.length, settling_at: s ? r2(s.t) : null, settling_age: s ? r2(s.age) : null, settled_at: d ? r2(d.t) : null, after_last: d ? r2(d.since) : null, asleep: d?.asleep ?? null, quiet: d?.quiet ?? null, vmax: r2(Math.max(...rows.map((r) => r.vmax))) };
};
const still = async (name) => page.screenshot({ path: `${stills}/${tag}-${name}.png`, clip: await clip() });
let box;
const clip = async () => ({ x: box.x, y: box.y, width: box.width, height: box.height });
// World pixel to the page: the guns' view corner and size (y up).
let geo;
const at = (wx, wy) => [box.x + ((wx - geo.x0) / geo.w) * box.width, box.y + (1 - (wy - geo.y0) / geo.ht) * box.height];
const pour = async (material, wx, wy, ms) => {
  await page.keyboard.press('q');
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  await page.mouse.move(...at(wx, wy));
  await page.mouse.down();
  await wait(ms);
  await page.mouse.up();
  await page.mouse.move(box.x + 4, box.y + 4);
};
// The pool's surface as drawn: per column, the topmost row whose pixel is water-blue under the settle map, from a
// screenshot decoded in the page. Columns `xs` in world pixels.
const surface = async (xs) => {
  const png = (await page.screenshot({ clip: await clip() })).toString('base64');
  return page.evaluate(async ({ png, cols }) => {
    const img = await createImageBitmap(new Blob([Uint8Array.from(atob(png), (c) => c.charCodeAt(0))], { type: 'image/png' }));
    const c = new OffscreenCanvas(img.width, img.height);
    const g = c.getContext('2d');
    g.drawImage(img, 0, 0);
    const d = g.getImageData(0, 0, img.width, img.height).data;
    return cols.map((fx) => {
      const x = Math.round(fx * (img.width - 1));
      for (let y = 0; y < img.height; y++) {
        const i = 4 * (y * img.width + x);
        const [r, gg, b] = [d[i], d[i + 1], d[i + 2]];
        if (b > 150 && b > r + 70 && b > gg + 20) return y / img.height;
      }
      return -1;
    });
  }, { png, cols: xs.map((x) => (x - geo.x0) / geo.w) });
};

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view() && globalThis.jpGuns, null, { timeout: 30000 });
  box = await page.locator('.pane canvas:not(.over)').boundingBox();
  geo = await page.evaluate(() => ({ x0: globalThis.jpGuns.x0, y0: globalThis.jpGuns.y0, w: globalThis.jpGuns.w, ht: globalThis.jpGuns.ht }));
  await senseOn(page);
  const overlayOn = await page.evaluate(() => new URLSearchParams(location.search).has('settle'));
  if (!overlayOn) await page.keyboard.press('l');

  // From the load.
  const load = await record(LIMIT_S);
  series('load', load.filter((_, i) => i % 6 === 0));
  const sLoad = summary(load);
  check('from the load the beach settles', sLoad.settled_at !== null, sLoad);

  // Sand poured onto the sand, clear of the floating materials window (it covers x 70 to about 100 here).
  await pour('sand', 130, 110, 900);
  const sand = await record(LIMIT_S);
  series('sand', sand.filter((_, i) => i % 6 === 0));
  const sSand = summary(sand);
  const settleFrom = sand.findIndex((r) => r.settling > 0 && r.full === 0);
  const c0 = settleFrom >= 0 ? await census() : null;
  check('poured sand runs the full sim to about full_s, then settles', sSand.settling_age === null || sSand.settling_age >= FULL_S - 0.15, sSand);
  check(`and is settled inside ${BOUND_S} s of the last disturbance`, sSand.after_last !== null && sSand.after_last < BOUND_S, sSand.after_last);
  check('settled is mostly asleep, the rest quiet', sSand.asleep !== null && sSand.asleep >= 2 * sSand.quiet, { asleep: sSand.asleep, quiet: sSand.quiet });
  check('no runaway', sand.every((r) => Number.isFinite(r.vmax) && r.vmax < RUNAWAY_M_S), sSand.vmax);
  const c1 = await census();
  check('the census is unchanged from settling to settled', c0 === null || same(c0, c1), { c0, c1 });
  check('particles constant once settling', settleFrom < 0 || sand.slice(settleFrom).every((r) => r.n === sand[settleFrom].n), settleFrom >= 0 ? [sand[settleFrom].n, sand[sand.length - 1].n] : null);

  // A grenade in the sand; while its regions settle, a second disturbance at the far end of the pool.
  // A lob is queued in the play; the viewer flies the play while the guns are busy, as a fired round makes them.
  await page.evaluate(([x, y]) => { globalThis.jpGuns.view.lob(x, y, 0.15); globalThis.jpGuns.inFlight = 1; }, [50, 78]);
  const blast = await page.evaluate(async () => {
    const v = globalThis.jpDebug.view();
    const t0 = v.seconds();
    const rows = [];
    while (v.seconds() - t0 < 3.6) {
      await new Promise((r) => requestAnimationFrame(r));
      const s = globalThis.jpDebug.settle();
      rows.push({ t: v.seconds() - t0, full: s.full, settling: s.settling, asleep: s.asleep, age: s.awakeAge, vmax: v.vmax(), n: v.particles() });
    }
    return rows;
  });
  await still('blast-settling');
  const before = blast[blast.length - 1];
  await pour('water', 380, 80, 250);
  const second = await record(LIMIT_S);
  const after = second.slice(0, 12).reduce((m, r) => (r.full > m.full ? r : m), second[0]);
  series('blast', blast.filter((_, i) => i % 6 === 0));
  series('second', second.filter((_, i) => i % 6 === 0));
  const held0 = before.settling + before.asleep, held1 = after.settling + after.asleep;
  check('the grenade burst', blast.some((r) => r.full > 0), { blasts: await page.evaluate(() => globalThis.jpGuns.stats.blasts ?? 0) });
  check('the second disturbance restarts its own regions', after.full > 0 && after.age >= 0 && after.age < 1, { full: after.full, age: r2(after.age) });
  check('and leaves the rest settling or asleep', held1 >= 0.8 * held0, { before: held0, after: held1, full_after: after.full });
  const sSecond = summary(second);
  check(`all settled again inside ${BOUND_S} s of the last disturbance`, sSecond.after_last !== null && sSecond.after_last < BOUND_S, sSecond);

  // The pool at rest laps on the draw while settled.
  // The far end of the pool: nearer the sand, water over the drowned toe stays quiet (awake, damped), not asleep.
  const xs = [350, 362, 374, 386, 398];
  const laps = [];
  for (let k = 0; k < 6; k++) {
    const s = await page.evaluate(() => globalThis.jpDebug.settle());
    laps.push({ k, settled: s.settled, vmax: r2(await page.evaluate(() => globalThis.jpDebug.view().vmax())), rows: await surface(xs) });
    if (k === 2) await still('steady-map');
    await wait(450);
  }
  series('lap', laps);
  // A column's top region can flip between quiet (amber) and asleep (blue), which moves its topmost blue row by a
  // region or more; only frames whose blue reaches the surface (within 3 world px of the column's highest) count.
  const band = 3 / geo.ht;
  const tops = xs.map((_, i) => {
    const ys = laps.map((l) => l.rows[i]).filter((y) => y >= 0);
    const hi = Math.min(...ys);
    return ys.filter((y) => y <= hi + band);
  });
  const moved = tops.map((ys) => (ys.length >= 3 ? Math.max(...ys) - Math.min(...ys) : 0));
  const found = tops.filter((ys) => ys.length >= 3).length >= 2;
  check('the pool is found on the settle map', found, laps[0].rows.map(r2));
  check('it stays settled while it laps', laps.every((l) => l.settled), laps.map((l) => l.settled));
  check('its drawn surface moves, by about the lap (world px)', found && moved.some((m) => m > 0) && moved.every((m) => m * geo.ht <= 3), moved.map((m) => +(m * geo.ht).toFixed(2)));
  await page.keyboard.press('l');
  await wait(300);
  await still('steady');
  await page.keyboard.press('l');

  // Poured into, the pool wakes, then is steady again.
  await pour('water', 300, 100, 400);
  const flood = await record(LIMIT_S);
  series('flood', flood.filter((_, i) => i % 6 === 0));
  const sFlood = summary(flood);
  check('a pour wakes the pool', flood.slice(0, 20).some((r) => r.full > 0 && !r.settled), flood.slice(0, 20).map((r) => r.full));
  check(`and it is steady again inside ${BOUND_S} s of the last disturbance`, sFlood.after_last !== null && sFlood.after_last < BOUND_S, sFlood);
  await still('after-flood');
  writeFileSync(`${stills}/${tag}-summary.json`, JSON.stringify({ url, load: sLoad, sand: sSand, second: sSecond, flood: sFlood, lap_px: moved.map((m) => +(m * geo.ht).toFixed(2)) }, null, 1));
} catch (e) {
  check('ran', false, e.message);
} finally {
  check('no page errors', errors.length === 0, errors.slice(0, 3));
  console.log(results.join('\n'));
  console.log(ok ? `settle-check: ok (${tag})` : `settle-check: MISS (${tag})`);
  await browser.close();
  process.exit(ok ? 0 : 1);
}
