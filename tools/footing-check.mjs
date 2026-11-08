// A tank on sand stands on it (pixel-game-4#240, #258, ADR 0119), checked from the viewer's own state, not pictures.
// The sandbed start: a rock pad level with a bed of sand 20 px deep. Tank 1 is driven off the pad with the arrow key
// until its whole footprint is on the sand, parked 20 s of sim time, then driven 10 s more. Sampled at 10 Hz of wall
// time, stamped with the sim's clock (ticks / tick_hz): the footprint's middle (the view's vehicles(), `foot`) against
// the sand's top, and the hull's velocity. Per scale given:
// - parked and driving, the deepest sink under Bekker's for the tank's ground pressure on dry sand plus one pixel;
// - parked, the hull's mean speed over the last 10 s under 1 mm/s, from its footprint's travel (the readings of one
//   tick's velocity carry the solve's jitter; the travel is what a parked tank must not do).
// Non-zero on any miss. node tools/footing-check.mjs [base url] [scale ...]
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const base = args[0] ?? 'https://pixel-game-4.projects.localhost/b/footing/';
const scales = args.length > 1 ? args.slice(1).map(Number) : [2.5, 10];
const HZ = Number(/^tick_hz\s*=\s*(\d+)/m.exec(readFileSync(new URL('../data/settings.toml', import.meta.url), 'utf8'))[1]);
// starts.js: the box's wall, px, and the sandbed's sand top and its pad's end, px from the inside of the box.
const WALL = 4, TOP = 30, PAD = 70;
const PARK_S = 20, DRIVE_S = 10, LAST_S = 10;
// Bekker on Wong's dry sand (docs/research/2026-10-26-character-and-guns.md): p = (k_c / b + k_phi) z^n, kPa with z in
// m, k_c kN/m^(n+1), k_phi kN/m^(n+2), b the track's width, m.
const SAND = { n: 1.1, kc: 0.99, kphi: 1528.43 };
// The MBT (crates/bodies/src/vehicle.rs): 55,150 kg on two tracks 0.635 m wide with 4.95 m on the ground, taken by the
// toy factor b = k / 10 below x10 (ADR 0107): lengths b, masses b^3, so its pressure goes as b.
const MBT = { kg: 55150, track_m: 0.635, ground_m: 4.95 };
const G = 9.81;
function bekker(k) {
  const b = Math.min(1, k / 10);
  const kpa = (MBT.kg * b ** 3 * G) / (2 * MBT.track_m * b * MBT.ground_m * b) / 1000;
  return { kpa, z: (kpa / (SAND.kc / (MBT.track_m * b) + SAND.kphi)) ** (1 / SAND.n) };
}

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
const results = [];
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };

async function run(k) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
  const wait = (ms) => page.waitForTimeout(ms);
  const tank = () => page.evaluate(() => JSON.parse(jpDebug.view()?.vehicles() ?? '[]').find((v) => v.kind === 'tank') ?? null);
  const clock = () => page.evaluate(() => jpDebug.view().ticks());
  await page.goto(`${base}?start=sandbed&scale=${k}`);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view(), null, { timeout: 30000 });
  await page.waitForFunction(() => jpControl.state().list.includes('Tank 1'), null, { timeout: 15000 });
  await wait(1500);
  let v = await tank();
  check(`x${k}: the tank reports its footprint`, !!v?.foot, v?.foot);
  if (!v?.foot) { await page.close(); return; }
  // The page's density: the tank was put down with its tracks' middle at (WALL + 30) d.
  const d = Math.max(1, Math.round(v.foot[0] / (WALL + 30)));
  const px = v.pixel_m, top = (WALL + TOP) * d;
  const { kpa, z } = bekker(k);
  const band = z + px;
  // Its whole footprint on the sand: 4.95 m of track at the toy factor, past the pad's end with a pixel to spare.
  const onSand = (WALL + PAD) * d + (0.5 * MBT.ground_m * Math.min(1, k / 10)) / px + 1;
  await page.keyboard.press('c');
  check(`x${k}: C selects Tank 1`, (await page.evaluate(() => jpControl.state().chosen)) === 'Tank 1');
  const series = [];
  const sample = async (phase) => { const t = (await clock()) / HZ; const w = await tank(); series.push({ t, phase, x: w.foot[0], sink: (top - w.foot[1]) * px, vx: w.hull_vx, vy: w.hull_vy }); return series.at(-1); };
  await page.keyboard.down('ArrowRight');
  for (let i = 0; i < 300 && (await sample('onto')).x < onSand; i++) await wait(100);
  await page.keyboard.up('ArrowRight');
  const t0 = (await sample('park')).t;
  while ((await sample('park')).t < t0 + PARK_S) await wait(100);
  await page.keyboard.down('ArrowRight');
  const t1 = series.at(-1).t;
  while ((await sample('drive')).t < t1 + DRIVE_S && series.at(-1).x < (WALL + 395) * d - 30) await wait(100);
  await page.keyboard.up('ArrowRight');
  await page.close();

  const park = series.filter((s) => s.phase === 'park'), drive = series.filter((s) => s.phase === 'drive');
  const deepest = (rows) => Math.max(...rows.map((s) => s.sink));
  const tail = park.filter((s) => s.t >= t0 + PARK_S - LAST_S);
  const [a, b] = [tail[0], tail.at(-1)];
  const creep = Math.hypot(b.x - a.x, (b.sink - a.sink) / px) * px / (b.t - a.t);
  const travel = (drive.at(-1).x - drive[0].x) * px, driveS = drive.at(-1).t - drive[0].t;
  const mm = (m) => +(1000 * m).toFixed(1);
  console.log(`x${k}: pixel ${px} m, density ${d}, ${kpa.toFixed(1)} kPa, Bekker ${mm(z)} mm, band ${mm(band)} mm; parked ${(park.at(-1).t - park[0].t).toFixed(1)} s in ${park.length} samples, driving ${driveS.toFixed(1)} s`);
  check(`x${k}: parked, the deepest sink is within Bekker + 1 px`, deepest(park) <= band, { mm: mm(deepest(park)), band: mm(band), end: mm(park.at(-1).sink) });
  check(`x${k}: parked, the last ${LAST_S} s creep under 1 mm/s`, creep < 0.001, { mm_s: +(1000 * creep).toFixed(2) });
  check(`x${k}: driving, the deepest sink is within Bekker + 1 px`, deepest(drive) <= band, { mm: mm(deepest(drive)), band: mm(band), end: mm(drive.at(-1).sink) });
  check(`x${k}: driving, it moves`, travel > 0.5 * MBT.ground_m * Math.min(1, k / 10), { m: +travel.toFixed(2), m_s: +(travel / driveS).toFixed(3) });
  check(`x${k}: no page errors`, errors.length === 0, errors.slice(0, 3));
  if (process.env.SERIES) console.log(JSON.stringify(series));
}

try {
  for (const k of scales) await run(k);
} catch (e) {
  check('ran to the end', false, String(e).split('\n')[0]);
}
await browser.close();
for (const r of results) console.log(r);
console.log(ok ? 'footing-check: all ok' : 'footing-check: MISS');
process.exit(ok ? 0 : 1);
