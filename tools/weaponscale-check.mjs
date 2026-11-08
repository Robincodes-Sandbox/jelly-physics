// The weapons scale with the world (ADR 0110, pixel-game-4#281), checked in the viewer from recorded data. At x1,
// x2.5, x4 and x10, on the empty start, for the rpg and the launcher: paints a concrete slab, a brick slab and a
// concrete trough of sand, fires three rounds straight down onto each from 40 px over its top, and diffs the world's
// occupancy before and after (`GpuView::occupancy`) for the pixels broken and the craters' width; the bursts' own
// records (`GpuView::fly`, wrapped) give their cells, depth, reach and the loose pixels thrown. First, one round from
// the test range's mount 40 degrees up at a tenth power, its path read each frame, fitted y = a + b x + c x^2 in px
// for the apex and range.
// Bands, against x1:
//   sand (the gravity regime, scale-free): the burst's loose pixels thrown within 25%. The surface crater left is
//     shown, not checked: the GPU's grains are particles that run back in, from 2 to 24 px at x1 between runs
//   a solid (the strength regime): 0.75 to 1.25 k^(2/3) of x1's pixels gone. A burst alone is scale-free (1) and a
//     round's bore goes up to k^(2/3) (its energy goes as k^4 against the k^3 cost of the pixels in its way, ADR 0110);
//     25% either side of that is three small craters' 2 px cells, a cell or two each, and the burst's seat
//   apex and range of the arc: within 5%, both scale-free by Froude scaling (where a rocket's motor lights is shown,
//     not checked: it falls between two frames)
// Prints a row per shot as JSON and a verdict; non-zero on any miss. With a directory, a still of each hit there.
// node tools/weaponscale-check.mjs [base url] [still dir]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { mountAt } from './mounted.mjs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/weaponscale/';
const stills = process.argv[3] ?? '';
if (stills) mkdirSync(stills, { recursive: true });
const SCALES = (process.env.WS_SCALES ?? '1,2.5,4,10').split(',').map(Number);
const WEAPONS = ['rpg', 'launcher'];
// Slabs on the box's floor (the empty start's box is 408 by 224 px), on whole 2 px cells of the GPU's terrain: 100
// wide, 30 apart, centred, and 120 deep, as deep as the box allows: the rpg bores tens of pixels into concrete and
// further into sand before it bursts, so a shallow slab lets it through to the box's unbreakable floor.
const SLAB_W = 100, SLAB_H = 120, GAP = 30, WALL = 6, STANDOFF = 40;
const BAND = 0.25, ARC_BAND = 0.05;
// Three rounds a slab, 30 px apart, summed, so a 2 px cell more or less in a small crater is a few per cent. A hit is
// waited out in the game's time: until nothing flies (the launcher's fuse is 1.5 sqrt(k) s of game time, and the page
// steps slower than real time), at most HIT_MAX_MS.
const SHOTS = [-30, 0, 30];
const SETTLE_MS = 2500, HIT_MAX_MS = 20000;
// The arc: the test range's mount (tools/mounted.mjs) laid 40 degrees up at the box's left, firing at a tenth of the
// muzzle speed (`vehicle_fire`'s least power), so the launcher's lob peaks inside the 224 px box.
const ARC_DEG = 40, ARC_POWER = 0.1;

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const rows = [];
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${got})`}`); if (!pass) ok = false; };

// One page at scale k, one weapon: its three hits and its arc.
async function run(k, weapon) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.goto(`${base}?start=empty&scale=${k}`);
    const canvas = page.locator('.pane canvas:not(.over)');
    await canvas.waitFor({ timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view() && globalThis.jpGuns, null, { timeout: 30000 });
    // The weapons tool keeps the game stepping; the pointer stays off the canvas, so nothing is fired by it.
    await page.mouse.move(2, 2);
    await page.keyboard.press('KeyX');
    await page.waitForTimeout(800);
    const scale = await page.evaluate(() => jpDebug.scale());
    if (Math.abs(scale - k) > 1e-6) throw new Error(`page scale ${scale}, asked ${k}`);
    rows.push(await arc(page, k, weapon));
    // The world is the view: its occupancy is w by ht cells.
    const world = await page.evaluate(([W, H, G, WL]) => {
      const v = jpDebug.view(), g = jpGuns;
      const mats = Object.fromEntries(JSON.parse(v.materials()).map((m) => [m.name, m.id]));
      const n = v.occupancy().length, w = g.w;
      if (g.x0 !== 0 || g.y0 !== 0 || n !== g.w * g.ht) return { w: NaN, probe: [g.x0, g.y0, g.w, g.ht, n] };
      // The slabs from the view's left, 20 px in, on the floor the empty start lays (its lowest empty row).
      const x0 = Math.ceil(((w - 3 * W - 2 * G) / 2) / 2) * 2;
      const occ = v.occupancy();
      let floor = 0;
      while (floor < n / w && occ[floor * w + x0 + 2] === 1) floor++;
      floor = Math.ceil(floor / 2) * 2;
      const slabs = [];
      for (const [t, name] of ['concrete', 'brick', 'sand'].entries()) {
        const a = x0 + t * (W + G), top = floor + H;
        if (name === 'sand') {
          v.paint(mats.concrete, a, floor, a + W, floor + WL);
          v.paint(mats.concrete, a, floor, a + WL, top);
          v.paint(mats.concrete, a + W - WL, floor, a + W, top);
          v.paint(mats.sand, a + WL, floor + WL, a + W - WL, top);
        } else v.paint(mats[name], a, floor, a + W, top);
        slabs.push({ name, x0: a, x1: a + W, floor, top, solid: name !== 'sand' });
      }
      return { w, h: n / w, n, view: [g.x0, g.y0, g.w, g.ht], slabs };
    }, [SLAB_W, SLAB_H, GAP, WALL]);
    if (!Number.isInteger(world.w) || world.w <= 0) throw new Error(`the view is not the world: ${world.probe}`);
    await page.waitForTimeout(SETTLE_MS);
    // Every burst's record from the page's own `fly` calls.
    await page.evaluate(() => {
      const v = jpDebug.view(), fly = Object.getPrototypeOf(v).fly;
      globalThis.wsBlasts = [];
      v.fly = function () {
        const o = fly.call(this);
        let i = 2 + 5 * o[1];
        while (i < o.length) {
          if (o[i] === 1) i += 9 + o[i + 8];
          else if (o[i] === 2) {
            // The world round the charge as the burst saw it, 7 by 7 px, top row first (0 empty, 1 ground, 2 grains).
            const occ = this.occupancy(), w = jpGuns.w, cx = Math.floor(o[i + 1]), cy = Math.floor(o[i + 2]), g = [];
            for (let dy = 3; dy >= -3; dy--) { let r = ''; for (let dx = -3; dx <= 3; dx++) r += occ[(cy + dy) * w + cx + dx] ?? '-'; g.push(r); }
            globalThis.wsBlasts.push([...Array.from(o.subarray(i + 1, i + 4 + o[i + 3])), g.join('/')]);
            i += 4 + o[i + 3];
          }
          else if (o[i] === 3) i += 5 + o[i + 4];
          else break;
        }
        return o;
      };
    });
    const fire = (x, y, aim) => page.evaluate(([name, x, y, aim]) => {
      const v = jpDebug.view();
      const j = v.fire(JSON.parse(v.guns()).findIndex((g) => g.name === name), x, y, aim);
      // The page steps the guns only while something flies (viewer.js gpuFrame); a shot fired straight at the view
      // counts as flying until the guns' own step reads it back.
      jpGuns.inFlight = Math.max(jpGuns.inFlight, 1);
      return j;
    }, [weapon, x, y, aim]);
    for (const s of world.slabs) {
      await page.evaluate(() => { globalThis.wsBefore = jpDebug.view().occupancy(); globalThis.wsBlasts = []; });
      const cx = (s.x0 + s.x1) / 2;
      for (const dx of SHOTS) await fire(cx + dx, s.top + STANDOFF, -Math.PI / 2);
      // Sampled every 100 ms until nothing flies and every round has burst, and a second after: the slab's pixels (its
      // own kind: ground for a solid, grains for sand) that are gone, and each crater's width (the columns with any
      // gone, in the third of the slab its shot hit). Grains run back into a crater, so the peak is the crater.
      const series = [];
      for (let t = 0, after = -1; t < HIT_MAX_MS && (after < 0 || t < after + 1000); t += 100) {
        await page.waitForTimeout(100);
        const r = await page.evaluate(([s, w, WL]) => {
          const was = globalThis.wsBefore, now = jpDebug.view().occupancy(), kind = s.solid ? 1 : 2, third = (s.x1 - s.x0) / 3;
          const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
          let gone = 0, sunk = 0, slo = Infinity, shi = -Infinity;
          for (let y = s.floor; y < s.top; y++) for (let x = s.x0; x < s.x1; x++) {
            const i = y * w + x, j = Math.min(2, Math.floor((x - s.x0) / third));
            if (was[i] === kind && now[i] !== kind) { gone++; lo[j] = Math.min(lo[j], x); hi[j] = Math.max(hi[j], x); }
          }
          // Sand's crater is where its surface went down: per column inside the trough's walls, the top grain before
          // against now (grains thrown over it and back in are not a crater, a buried burst's cavity refills).
          if (!s.solid) for (let x = s.x0 + WL; x < s.x1 - WL; x++) {
            const top = (o) => { let y = s.top + 8; while (y > s.floor && o[y * w + x] !== 2) y--; return y; };
            const d = top(was) - top(now);
            if (d > 0) { sunk += d; slo = Math.min(slo, x); shi = Math.max(shi, x); }
          }
          const widths = lo.map((l, j) => (l <= hi[j] ? hi[j] - l + 1 : 0));
          return { gone, width: widths.reduce((a, b) => a + b, 0) / 3, sunk, sunk_w: sunk ? shi - slo + 1 : 0, flying: jpGuns.inFlight, bursts: globalThis.wsBlasts.length };
        }, [s, world.w, WALL]);
        series.push(r);
        if (after < 0 && r.flying === 0 && r.bursts >= SHOTS.length) after = t;
      }
      const peak = series.reduce((m, r) => (r.gone > m.gone ? r : m), series[0]);
      const sunk = series.reduce((m, r) => (r.sunk > m.sunk ? r : m), series[0]);
      const blasts = await page.evaluate(() => globalThis.wsBlasts);
      // The burst records: [x, y, 11, energy, bonds, throw, heat, air J, cells broken, kg moved, throw m/s, reach m,
      // loose px thrown, fragment J, then the 7 by 7 grid].
      const sum = (i) => blasts.reduce((a, b) => a + b[i], 0), mean = (f) => (blasts.length ? blasts.reduce((a, b) => a + f(b), 0) / blasts.length : 0);
      const pxM = 0.015 * k;
      rows.push({
        k, weapon, target: s.name, shots: SHOTS.length, bursts: blasts.length,
        gone_px: peak.gone, crater_w_px: +peak.width.toFixed(1), gone_end_px: series.at(-1).gone,
        ...(s.solid ? {} : { thrown_px: Math.round(sum(12)), sunk_px: sunk.sunk, sunk_w_px: sunk.sunk_w, sunk_end_px: series.at(-1).sunk }),
        blast_cells: sum(8), blast_depth_px: +mean((b) => s.top - b[1]).toFixed(1), blast_reach_px: +mean((b) => b[11] / pxM).toFixed(2),
        waited_ms: series.length * 100, seat: blasts[0]?.[14] ?? '',
      });
      if (stills && (k === 1 || k === 2.5)) await canvas.screenshot({ path: `${stills}/x${k}-${weapon}-${s.name}.png` });
    }
    if (errors.length) check(`x${k} ${weapon} page errors`, false, errors.slice(0, 2).join(' | '));
  } catch (e) {
    check(`x${k} ${weapon} ran`, false, e.message);
  } finally {
    await page.close();
  }
}

// The arc at scale k: the range mount laid ARC_DEG up, one round at ARC_POWER, its position read each frame until it
// falls back below the muzzle or leaves the box. A rocket's points
// stop where its motor lights (kind 2): the coast is ballistic, the burn is not. The parabola through the points (x
// and y from the muzzle, px) gives the apex over the muzzle and the range back to its height; the rocket's also where
// it lit, px along. The mount is taken away again before the slabs.
async function arc(page, k, weapon) {
  const m = await mountAt(page, { x: 60, y: 90, deg: ARC_DEG, slab: true });
  const t = await page.evaluate(async ([name, power, mx, my, waitMs]) => {
    // The page's own frames step the round (a grenade stepped by a held `fly` stands still): each frame's position of
    // the first thing flying, from the page's own `fly` calls, until it comes back down past the muzzle, turns (the
    // box's wall) or leaves the box.
    const v = jpDebug.view(), fly = Object.getPrototypeOf(v).fly, w = jpGuns.w, h = jpGuns.ht, out = [];
    let done = false;
    v.fly = function () {
      const o = fly.call(this);
      if (!done && o[1] > 0) {
        const [x, y, kind] = [o[2] - mx, o[3] - my, o[6]];
        const last = out.at(-1);
        if (o[2] < 0 || o[2] > w || o[3] > h || (last && (x < last[0] || (y < 0 && out.length > 2)))) done = true;
        else if (!last || x > last[0]) out.push([x, y, kind]);
      }
      return o;
    };
    const id = JSON.parse(v.vehicles()).at(-1).id;
    const ns = v.vehicle_fire(id, JSON.parse(v.guns()).findIndex((g) => g.name === name), power);
    jpGuns.inFlight = Math.max(jpGuns.inFlight, 1);
    const t0 = performance.now();
    while (!done && performance.now() - t0 < waitMs) await new Promise((r) => setTimeout(r, 30));
    delete v.fly;
    v.remove_vehicle(id);
    return { ns, out };
  }, [weapon, ARC_POWER, m.muzzle[0], m.muzzle[1], 3000 * Math.sqrt(k)]);
  const lit = t.out.findIndex((p) => p[2] === 2);
  const pts = lit < 0 ? t.out : t.out.slice(0, lit);
  const f = quadratic(pts);
  const apex = f && f[0] - (f[1] * f[1]) / (4 * f[2]);
  const range = f && (-f[1] - Math.sqrt(f[1] * f[1] - 4 * f[2] * f[0])) / (2 * f[2]);
  return { k, weapon, target: 'arc', bore: +m.bore.toFixed(2), ns: +t.ns.toFixed(3), points: pts.length, lit_px: lit < 0 ? null : +t.out[lit][0].toFixed(1), apex_px: f ? +apex.toFixed(1) : 0, range_px: f ? +range.toFixed(1) : 0 };
}

// Least squares y = a + b x + c x^2 through the points; null for fewer than three.
function quadratic(pts) {
  if (pts.length < 3) return null;
  const S = Array(5).fill(0), T = Array(3).fill(0);
  for (const [x, y] of pts) for (let p = 0; p < 5; p++) { S[p] += x ** p; if (p < 3) T[p] += y * x ** p; }
  const M = [[S[0], S[1], S[2]], [S[1], S[2], S[3]], [S[2], S[3], S[4]]];
  const det = (m) => m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
  const d = det(M);
  if (!d) return null;
  return [0, 1, 2].map((c) => det(M.map((r, i) => r.map((v, j) => (j === c ? T[i] : v)))) / d);
}

try {
  for (const k of SCALES) for (const w of WEAPONS) await run(k, w);
} finally {
  await browser.close();
}
for (const r of rows) console.log(JSON.stringify(r));
const at = (k, w, t) => rows.find((r) => r.k === k && r.weapon === w && r.target === t);
for (const w of WEAPONS) {
  for (const t of ['concrete', 'brick', 'sand', 'arc']) {
    const x1 = at(1, w, t);
    if (!x1) { check(`${w} ${t} at x1`, false, 'no row'); continue; }
    if (t === 'arc') {
      check(`${w} arc at x1 fitted`, x1.points >= 5 && x1.apex_px > 0 && x1.range_px > 0, `${x1.points} points, bore ${x1.bore}`);
      for (const k of SCALES.slice(1)) {
        const r = at(k, w, t);
        const ra = r && r.apex_px / x1.apex_px, rr = r && r.range_px / x1.range_px;
        check(`${w} arc x${k}: apex ${r?.apex_px} px, range ${r?.range_px} px against ${x1.apex_px}, ${x1.range_px}`, !!r && Math.abs(ra - 1) <= ARC_BAND && Math.abs(rr - 1) <= ARC_BAND, r && `${ra.toFixed(3)}, ${rr.toFixed(3)}`);
      }
      continue;
    }
    // Sand: the burst's loose pixels thrown (its own record); a solid: the slab's pixels gone (the world's occupancy).
    const n = (r) => (t === 'sand' ? r.thrown_px : r.gone_px);
    check(`${w} ${t} at x1 breaks`, n(x1) >= 8, `${n(x1)} px`);
    for (const k of SCALES.slice(1)) {
      const r = at(k, w, t);
      const q = r ? n(r) / n(x1) : NaN;
      const pass = t === 'sand' ? Math.abs(q - 1) <= BAND : q >= 1 - BAND && q <= (1 + BAND) * k ** (2 / 3);
      const what = t === 'sand' ? `${r?.thrown_px} px thrown, surface down ${r?.sunk_px} px over ${r?.sunk_w_px} against ${x1.thrown_px}, ${x1.sunk_px} over ${x1.sunk_w_px}` : `${r?.gone_px} px, craters ${r?.crater_w_px} px wide against ${x1.gone_px}, ${x1.crater_w_px}`;
      check(`${w} ${t} x${k}: ${what}`, pass, q.toFixed(2));
    }
  }
}
for (const l of results) console.log(l);
console.log(ok ? 'weaponscale-check: ok' : 'weaponscale-check: MISS');
process.exit(ok ? 0 : 1);
