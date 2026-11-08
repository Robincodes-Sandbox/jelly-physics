// The lava sprayer (pixel-game-4#191, ADR 0115), checked in the viewer from recorded data. At each scale (x1, x2.5
// and x10 by default), on the empty start, the weapons tool puts the turret down with its muzzle at (MX, MY) laid
// level, picks its lava sprayer, sets the power and width, and holds the trigger HOLD_MS. Every SAMPLE_MS the
// particle copy (`GpuView::copy`) gives the stream: per drop of 10, 20 and 30 px under the muzzle, the airborne lava
// at that height, its distance out from the muzzle, px. After, the stream's books (`GpuView::vehicle_streamed`) and
// the world's own count of lava and basalt.
// Checks:
//   the rate (`vehicle_stream_rate`): width the same px at every scale, speed sqrt(k), flow k^2.5, force k^3, to 1e-3
//     of x1's (ADR 0110), and the speed under the solver's ceiling (else it is held, not the row's)
//   delivered mass: the books' kg within one row's mass (width particles) and 1% of the kg the setting owed over the
//     ticks held (flow times the tick, each tick), none refused; the kg is the books' count of particles times one's
//   the world: lava and basalt particles in the copy, the start's none, within 1% of the books' count (each one placed
//     is one in the world: mass exact)
//   reach: each drop's median distance out, px, within 10% of x1's at every scale (Froude: the same px) and within 5%
//     of the drag-free ballistic law (jp-play sprayer.rs `reach_px`) at the speed and bore read, from where the stream
//     starts (its nearest row a few pixels clear of the muzzle, jp-gpu emit.rs `stream_clear_m`)
//   heat: snow painted where the stream lands, held on again; water appears (the existing melt rules; nothing here
//     names lava). Shown at every scale, checked at the game's x2.5.
// Prints a row per scale as JSON and a verdict; non-zero on any miss. With a directory, a still of each scale there.
// node tools/sprayer-check.mjs [base url] [still dir]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { mountAt } from './mounted.mjs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sprayer/';
const stills = process.argv[3] ?? '';
if (stills) mkdirSync(stills, { recursive: true });
const SCALES = (process.env.SP_SCALES ?? '1,2.5,10').split(',').map(Number);
// The muzzle on the empty start's 408 by 224 px box: well in from the left wall, high enough that the stream's
// drops are airborne over open floor.
const MX = 60, MY = 150, POWER = Number(process.env.SP_POWER ?? 1), WIDTH = Number(process.env.SP_WIDTH ?? 3);
// The row: the lava sprayer; another stream row's name to compare (the hose, of the page's material).
const GUN = process.env.SP_GUN ?? 'lava sprayer';
const DROPS = [10, 20, 30];
// The drop's band, px either side; airborne is moving down and out at least half the muzzle speed across.
const BAND_PX = 1.5;
const HOLD_MS = 3000, SAMPLE_MS = 100, SETTLE_MS = 1500;
// The stream's front takes a while to pass the deepest drop; samples before this much game time are not used, s.
const WARM_S = 0.6;
const RATE_TOL = 1e-3, MASS_TOL = 0.01, REACH_SCALE = 0.1, REACH_LAW = 0.05;
const G = 9.81;

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const rows = [];
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${got})`}`); if (!pass) ok = false; };
const median = (a) => { const b = [...a].sort((p, q) => p - q); return b.length ? (b.length % 2 ? b[(b.length - 1) >> 1] : (b[b.length / 2 - 1] + b[b.length / 2]) / 2) : NaN; };
// jp-play sprayer.rs `reach_px`: where a drag-free stream comes down `drop` px under the muzzle, px out.
const reachLaw = (v, elev, drop, s) => { const vx = v * Math.cos(elev), vy = v * Math.sin(elev); return (vx * (vy + Math.sqrt(vy * vy + 2 * G * drop * s)) / G) / s; };

async function run(k) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.goto(`${base}?start=empty&scale=${k}`);
    await page.locator('.pane canvas:not(.over)').waitFor({ timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view() && globalThis.jpGuns, null, { timeout: 30000 });
    await page.mouse.move(2, 2);
    await page.keyboard.press('KeyX');
    await page.waitForTimeout(800);
    const scale = await page.evaluate(() => jpDebug.scale());
    if (Math.abs(scale - k) > 1e-6) throw new Error(`page scale ${scale}, asked ${k}`);
    const m = await mountAt(page, { x: MX, y: MY, deg: 0, gun: GUN });
    const set = await page.evaluate(({ key, POWER, WIDTH }) => {
      const c = globalThis.jpControl, mt = c.mount(key);
      c.power({ to: POWER });
      const width = c.width({ to: WIDTH });
      mt.view.vehicle_streamed_reset(mt.id);
      const mats = Object.fromEntries(JSON.parse(mt.view.materials()).map((x) => [x.name, x.id]));
      const muzzle = c.mounts().find((r) => String(r.key) === String(key))?.row?.muzzle ?? [NaN, NaN];
      return { width, rate: c.rate(), id: mt.id, mats, rowSpeed: mt.weapon().speed_m_s, arc: mt.preview()?.points ?? [], arcMuzzle: muzzle, palette: mt.palette() };
    }, { key: m.key, POWER, WIDTH });
    // The stream held, sampled.
    const series = await page.evaluate(async ({ key, HOLD_MS, SAMPLE_MS, mat }) => {
      const c = globalThis.jpControl, mt = c.mount(key), v = mt.view;
      const row = () => c.mounts().find((r) => String(r.key) === String(key))?.row ?? null;
      const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      const t0 = v.seconds(), tick0 = v.ticks();
      const out = [];
      c.trigger('key', true);
      const w0 = performance.now();
      while (performance.now() - w0 < HOLD_MS) {
        await sleep(SAMPLE_MS);
        const r = row(), cp = v.copy(), pts = [];
        for (let i = 0; i + 4 < cp.length; i += 5) if (cp[i + 4] === mat) pts.push([cp[i], cp[i + 1], cp[i + 2], cp[i + 3]]);
        out.push({ t: v.seconds() - t0, tick: v.ticks() - tick0, copyTick: v.copy_tick(), muzzle: r?.muzzle, bore: r?.bore, pts });
      }
      c.trigger('key', false);
      return out;
    }, { key: m.key, HOLD_MS, SAMPLE_MS, mat: GUN === 'lava sprayer' ? set.mats.lava : set.palette });
    if (stills) await page.screenshot({ path: `${stills}/sprayer-x${k}-held.png` });
    await page.waitForTimeout(SETTLE_MS);
    const after = await page.evaluate(({ id, lava, basalt }) => {
      const v = globalThis.jpDebug.view(), cp = v.copy();
      let n = 0;
      for (let i = 4; i < cp.length; i += 5) if (cp[i] === lava || cp[i] === basalt) n++;
      return { books: Array.from(v.vehicle_streamed(id)), world: n };
    }, { id: set.id, lava: set.mats.lava, basalt: set.mats.basalt });
    const heat = await snow(page, m, set);
    if (stills) await page.screenshot({ path: `${stills}/sprayer-x${k}-snow.png` });
    const r = set.rate;
    const s = r.widthM / r.widthPx;
    const elev = ((series.at(-1)?.bore ?? 0) * Math.PI) / 180;
    const reach = {};
    for (const d of DROPS) {
      const xs = [], vxs = [];
      for (const f of series) {
        if (f.t < WARM_S || !f.muzzle) continue;
        const [mx, my] = f.muzzle;
        for (const [x, y, vx, vy] of f.pts) if (Math.abs(y - (my - d)) <= BAND_PX && vy < 0 && vx > 0.5 * r.speed && x > mx) { xs.push(x - mx); vxs.push(vx); }
      }
      // The aim's own arc (`aim_preview`) where it crosses the drop, px out, for comparison.
      const my = series.at(-1)?.muzzle?.[1] ?? MY, mx = series.at(-1)?.muzzle?.[0] ?? MX;
      const cross = set.arc.find((p) => p[1] <= my - d);
      // The law from where the stream starts, its nearest row clear of the muzzle (jp-gpu emit.rs `stream_clear_m`),
      // the aim's arc's first point.
      const lead = set.arc.length ? Math.hypot(set.arc[0][0] - set.arcMuzzle[0], set.arc[0][1] - set.arcMuzzle[1]) : 0;
      reach[d] = { px: median(xs), n: xs.length, law: lead + reachLaw(r.speed, elev, d, s), lead, vx: median(vxs), arc: cross ? cross[0] - mx : NaN };
    }
    const [ticks, count, kg, refused, owed] = after.books;
    return { k, width: set.width, rate: r, rowSpeed: set.rowSpeed * POWER, s, elev, books: { ticks, count, kg, refused, owed }, world: after.world, reach, heat, errors, held: series.length, gameS: series.at(-1)?.t };
  } finally {
    await page.close();
  }
}

// Snow painted on the floor where the stream comes down, the stream held on again for a while; the water in the world
// after, from none.
async function snow(page, m, set) {
  return page.evaluate(async ({ key, mats }) => {
    const c = globalThis.jpControl, v = c.mount(key).view, W = globalThis.jpGuns.w;
    const count = (id) => { const cp = v.copy(); let n = 0; for (let i = 4; i < cp.length; i += 5) if (cp[i] === id) n++; return n; };
    const occ = v.occupancy();
    // The pool's far edge: the rightmost occupied cell above the floor's solid rows, in the lower third.
    let floor = 0;
    while (floor < 200 && occ[floor * W + 200] === 1) floor++;
    const water0 = count(mats.water);
    v.paint(mats.snow, 150, floor + 2, W - 20, floor + 14);
    await new Promise((r) => setTimeout(r, 300));
    const snow0 = count(mats.snow);
    c.trigger('key', true);
    await new Promise((r) => setTimeout(r, 2000));
    c.trigger('key', false);
    await new Promise((r) => setTimeout(r, 2500));
    return { floor, snow0, snow: count(mats.snow), water0, water: count(mats.water) };
  }, { key: m.key, mats: set.mats });
}

for (const k of SCALES) {
  let row;
  try { row = await run(k); } catch (e) { row = { k, error: String(e.message ?? e) }; }
  rows.push(row);
  console.log(JSON.stringify(row));
}
await browser.close();

const one = rows.find((r) => r.k === 1 && !r.error);
for (const r of rows) {
  if (r.error) { check(`x${r.k} ran`, false, r.error); continue; }
  check(`x${r.k} no page errors`, r.errors.length === 0, r.errors.slice(0, 2).join('; '));
  check(`x${r.k} width set`, r.width === WIDTH && r.rate.widthPx === WIDTH, `${r.width} px`);
  check(`x${r.k} speed the row's, under the solver's ceiling`, Math.abs(r.rate.speed / r.rowSpeed - 1) < RATE_TOL, `${r.rate.speed.toFixed(3)} m/s, the row ${r.rowSpeed.toFixed(3)}`);
  if (one && r !== one) {
    const rel = (a, b) => Math.abs(a / b - 1);
    check(`x${r.k} flow k^2.5 of x1's`, rel(r.rate.flow, one.rate.flow * r.k ** 2.5) < RATE_TOL, `${r.rate.flow.toFixed(3)} kg/s, x1 ${one.rate.flow.toFixed(4)}`);
    check(`x${r.k} force k^3 of x1's`, rel(r.rate.force, one.rate.force * r.k ** 3) < RATE_TOL, `${r.rate.force.toFixed(3)} N, x1 ${one.rate.force.toFixed(4)}`);
    check(`x${r.k} speed sqrt(k) of x1's`, rel(r.rate.speed, one.rate.speed * Math.sqrt(r.k)) < RATE_TOL, `${r.rate.speed.toFixed(3)} m/s`);
    for (const d of DROPS) {
      const a = r.reach[d].px, b = one.reach[d].px;
      check(`x${r.k} reach at ${d} px drop within ${REACH_SCALE * 100}% of x1's px`, Number.isFinite(a) && rel(a, b) < REACH_SCALE, `${a?.toFixed(1)} px, x1 ${b?.toFixed(1)}`);
    }
  }
  const b = r.books, row = r.rate.kg * r.rate.widthPx;
  check(`x${r.k} delivered within a row and ${MASS_TOL * 100}% of the set flow`, b.ticks > 0 && Math.abs(b.kg - b.owed) <= row + MASS_TOL * b.owed, `${b.kg.toFixed(4)} kg of ${b.owed.toFixed(4)} owed over ${b.ticks} ticks, a row ${row.toFixed(5)}`);
  check(`x${r.k} none refused`, b.refused === 0, `${b.refused}`);
  check(`x${r.k} kg is count times a particle`, Math.abs(b.kg - b.count * r.rate.kg) <= 1e-4 * b.kg, `${b.count} x ${r.rate.kg.toExponential(3)}`);
  check(`x${r.k} the world holds what was put out`, Math.abs(r.world - b.count) <= MASS_TOL * b.count, `${r.world} lava and basalt, ${b.count} put out`);
  for (const d of DROPS) {
    const q = r.reach[d];
    check(`x${r.k} reach at ${d} px drop within ${REACH_LAW * 100}% of the ballistic law`, q.n > 0 && Math.abs(q.px / q.law - 1) < REACH_LAW, `${q.px?.toFixed(1)} px of ${q.law.toFixed(1)}, ${q.n} samples`);
  }
  if (r.k === 2.5) check('x2.5 lava melts snow to water', r.heat.water > r.heat.water0 && r.heat.snow < r.heat.snow0, JSON.stringify(r.heat));
}
for (const l of results) console.log(l);
console.log(ok ? 'sprayer-check: ok' : 'sprayer-check: MISS');
process.exit(ok ? 0 : 1);
