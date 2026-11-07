// Debris and spark check (pixel-game-4#144, #206): sets up a material, enables globalThis.jpDebrisTrace (debris.js,
// sparks.js), fires a gun at it and analyses what was recorded against the engine's occupancy maps:
//   sparks   impact sparks per round by the material struck (counted from the engine's events, so the same on any
//            build), the drawn sparks sampled each frame against the matter (a point inside it, or the drawn line
//            crossing it), and on a build with the trace, every spark's life and how it ended;
//   debris   how each piece ends (landed, floated, sank, rejoined, expired) by material, the time to rest and the time
//            from entering a liquid to rest, whether one ends inside matter or a step crossed matter, and the
//            accounting: every fragment the engine reported is ended or still alive.
// SCENE=block (default): the material drawn as a block right of centre (poured if not solid). SCENE=water: the
// 'oil on water' start with the material drawn as a block above the liquid, the round fired into its face. SCENE=level
// (#206, sand ejecta): a granular material painted as a level bed along the bottom, the round fired down into it from the
// left; `below` is then the angle under level. For every traced piece, its flight: rise from where it first reached
// the open to its highest, range to where it settled, time in the air, and the screen pixels a world pixel is drawn at.
// node tools/debris-check.mjs <url> <material> <out.png> [gun=rifle] [below=0] [hold_s=2]
// HIGH=1 runs it on high (0.75 cm a pixel).
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
import { mountAt } from './mounted.mjs';

const [url, material, out, gun = 'rifle', belowArg = '0', holdArg = '2'] = process.argv.slice(2);
if (!url || !material || !out) { console.log('node tools/debris-check.mjs <url> <material> <out.png> [gun] [below] [hold_s]'); process.exit(2); }
const below = Number(belowArg), hold = Number(holdArg), scene = process.env.SCENE ?? 'block';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const ready = (page) => page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpGuns, null, { timeout: 30000 });
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await ready(page);
  // HIGH=1: G steps the fresh page's low to high, the dialog confirmed, and the restarted world awaited (#89).
  if (process.env.HIGH === '1') {
    await page.keyboard.press('KeyG');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    await ready(page);
    await page.waitForTimeout(1500);
  }
  if (scene === 'water') {
    await page.evaluate(() => { const s = document.getElementById('start'); s.value = 'oil on water'; s.onchange(); });
    await page.waitForTimeout(1500);
    await ready(page);
    await page.waitForTimeout(3000);
  }
  const box = await canvas.boundingBox();
  const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
  const geo = await page.evaluate(() => {
    const g = globalThis.jpGuns, o = g.view.occupancy();
    let top = -1;
    const cx = Math.floor(g.w / 2);
    for (let y = 0; y < g.ht; y++) if (o[y * g.w + cx] === 3) top = y;
    // The map is only sensed while the guns are busy; failing it, the start's own surface: oil to 90 px over a 4 px
    // wall (starts.js), at the quality's pixels per low pixel.
    if (top < 0) top = 94 * Math.round(g.ht / 224);
    return { w: g.w, ht: g.ht, top };
  });
  // A world pixel (y up) on the page.
  const world = (wx, wy) => at(wx / geo.w, 1 - wy / geo.ht);
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  const solid = await page.evaluate((m) => JSON.parse(globalThis.jpGuns.view.materials()).find((r) => r.name === m)?.family === 'solid', material);
  let muzzle, muzzleW;
  if (scene === 'water') {
    // A block 30 px tall from 15 px above the liquid, 0.6 to 0.8 across; the muzzle level with its middle.
    const y0 = geo.top + 15, y1 = geo.top + 45;
    for (let wy = y1; wy >= y0; wy -= 2) {
      await page.mouse.move(...world(geo.w * 0.6, wy));
      await page.mouse.down();
      await page.mouse.move(...world(geo.w * 0.8, wy), { steps: 12 });
      await page.mouse.up();
    }
    await page.waitForTimeout(1500);
    muzzle = world(geo.w * 0.4, (y0 + y1) / 2);
    muzzleW = [geo.w * 0.4, (y0 + y1) / 2];
  } else if (solid) {
    // A block from 0.6 to 0.8 across and the lower half down, drawn in rows.
    for (let fy = 0.55; fy <= 0.97; fy += 0.02) {
      await page.mouse.move(...at(0.6, fy));
      await page.mouse.down();
      await page.mouse.move(...at(0.8, fy), { steps: 12 });
      await page.mouse.up();
    }
    await page.waitForTimeout(1500);
    muzzle = at(0.4, 0.75);
    muzzleW = [geo.w * 0.4, geo.ht * 0.25];
  } else if (scene === 'level') {
    // A level bed a quarter of the height deep from wall to wall, painted as the starts are.
    await page.evaluate((m) => {
      const g = globalThis.jpGuns, id = JSON.parse(g.view.materials()).find((r) => r.name === m).id;
      globalThis.jpDebug.view().paint(id, 4, 4, g.w - 4, Math.round(g.ht * 0.25));
    }, material);
    await page.waitForTimeout(4000);
    muzzle = at(0.15, 0.45);
    muzzleW = [geo.w * 0.15, geo.ht * 0.55];
  } else {
    await page.mouse.move(...at(0.68, 0.3));
    await page.mouse.down();
    await page.waitForTimeout(7000);
    await page.mouse.up();
    await page.waitForTimeout(4000);
    muzzle = at(0.45, 0.8);
    muzzleW = [geo.w * 0.45, geo.ht * 0.2];
  }
  // The old cursor tool's muzzle point and aim (`below` degrees under level): a turret's, fired through its mount.
  const org = await page.evaluate(() => ({ x0: globalThis.jpGuns.x0, y0: globalThis.jpGuns.y0 }));
  const m = await mountAt(page, { x: org.x0 + muzzleW[0], y: org.y0 + muzzleW[1], deg: -below, gun });
  console.log('mount', JSON.stringify({ muzzle_err_px: +m.err.toFixed(2), bore: +m.bore.toFixed(2) }));

  await page.evaluate(() => {
    const g = globalThis.jpGuns;
    globalThis.jpDebrisTrace = { rec: [], occs: [], sparks: [] };
    // The engine's events, tallied as they arrive: the same on a build from before the change.
    const E = (globalThis.__ev = { sparks: 0, sparkMat: {}, frags: 0, dust: 0, rounds0: g.stats.rounds, fired0: g.fired });
    const f = g.events.bind(g);
    E.hist = {};
    g.events = (o, from) => {
      let n = 0;
      for (let k = from; k + 5 < o.length; k += 6) if (o[k] === 2) n++;
      if (from === 4) {
        // A record with no events is a round still in the air this tick, not a strike.
        const kinds = {};
        for (let k = from; k + 5 < o.length; k += 6) kinds[o[k]] = (kinds[o[k]] ?? 0) + 1;
        if (o.length > from + 5) { E.hist[n] = (E.hist[n] ?? 0) + 1; (E.strikes ??= []).push([n, JSON.stringify(kinds), o[from + 5]]); }
        else E.airborne = (E.airborne ?? 0) + 1;
      }
      for (let k = from; k + 5 < o.length; k += 6) {
        if (o[k] === 2) { E.sparks++; E.sparkMat[o[k + 5]] = (E.sparkMat[o[k + 5]] ?? 0) + 1; }
        else if (o[k] === 5) { E.frags++; (E.fragV ??= []).push(Math.hypot(o[k + 3], o[k + 4])); }
        else if (o[k] === 3) E.dust++;
      }
      return f(o, from);
    };
    // Each frame, the impact sparks as drawn, against the matter: a point inside it, or the drawn line crossing it.
    const S = (globalThis.__sp = { samples: 0, inside: 0, crossing: 0, frames: 0, peak: 0, muzzle: 0, tracer: 0 });
    const solid = g.field ? (x, y) => g.field.solid(x, y) : (x, y) => g.debris.solid(x, y);
    const seen = new WeakSet();
    const tick = () => {
      if (globalThis.__spStop) return;
      S.frames++;
      const list = g.hot ? g.hot.list.filter((s) => s.seeded).map((s) => [s.x, s.y, s.fx, s.fy]) : g.sparks.filter((s) => s.fall).map((s) => [s.x, s.y, s.x - s.vx * 0.02, s.y - s.vy * 0.02]);
      for (const s of g.sparks) if (!seen.has(s)) { seen.add(s); if (s.tiny) S.tracer++; else if (s.hot && !s.fall) S.muzzle++; }
      S.peak = Math.max(S.peak, list.length);
      for (const [x, y, x1, y1] of list) {
        S.samples++;
        if (solid(x, y)) { S.inside++; continue; }
        const L = Math.hypot(x1 - x, y1 - y), m = Math.max(1, Math.ceil(L / 0.5));
        for (let k = 1; k <= m; k++) if (solid(x + ((x1 - x) * k) / m, y + ((y1 - y) * k) / m)) { S.crossing++; break; }
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await page.evaluate(() => globalThis.jpControl.trigger('key', true));
  await page.waitForTimeout(hold * 600);
  const [mx, my] = muzzle;
  const clip = scene === 'level'
    ? { x: box.x + box.width * 0.1, y: box.y + box.height * 0.5, width: box.width * 0.6, height: box.height * 0.5 }
    : { x: mx - 40, y: my - (scene === 'water' ? 120 : 220), width: box.width * 0.45, height: 300 };
  clip.y = Math.max(box.y, clip.y);
  clip.height = Math.min(box.y + box.height - clip.y, clip.height);
  await page.screenshot({ path: out, clip });
  await page.waitForTimeout(hold * 400);
  await page.evaluate(() => globalThis.jpControl.trigger('key', false));
  await page.waitForTimeout(1500);
  await page.screenshot({ path: out.replace(/\.png$/, '-after.png'), clip });
  // Long enough for every piece to end: in a liquid, WET_S 20 s and then REST_S + FADE_S.
  await page.waitForTimeout(scene === "water" ? 28000 : 12000);
  const r = await page.evaluate(() => {
    globalThis.__spStop = true;
    const T = globalThis.jpDebrisTrace, g = globalThis.jpGuns, d = g.debris, E = globalThis.__ev, S = globalThis.__sp;
    const w = g.w, ht = g.ht;
    globalThis.jpDebrisTrace = null;
    const names = {};
    for (const m of JSON.parse(g.view.materials())) names[m.id] = m.name;
    const sol = (o, x, y) => { const xi = Math.floor(x), yi = Math.floor(y); if (xi < 0 || yi < 0 || xi >= w || yi >= ht) return yi < 0; const v = o[yi * w + xi]; return v === 1 || v === 2; };
    const med = (a) => { a = [...a].sort((x, y) => x - y); return a.length ? +a[a.length >> 1].toFixed(2) : null; };
    const max = (a) => (a.length ? +Math.max(...a).toFixed(2) : null);
    const rounds = g.stats.rounds - E.rounds0;
    const sparks = {
      shots: g.fired - E.fired0, roundRecords: rounds, events: E.sparks, perShot: g.fired > E.fired0 ? +(E.sparks / (g.fired - E.fired0)).toFixed(2) : null, perRecordHistogram: E.hist, airborneRecords: E.airborne ?? 0, strikes: E.strikes,
      byMaterial: Object.fromEntries(Object.entries(E.sparkMat).map(([k, v]) => [names[k] ?? k, v])),
      muzzleFlecks: S.muzzle, tracerFlecks: S.tracer, drawnPeak: S.peak, drawnSamples: S.samples, drawnInside: S.inside, drawnCrossing: S.crossing,
    };
    // Every spark's own records, on a build with the trace.
    if (T.sparks.length) {
      const life = [], why = {}, t0 = [];
      let inside = 0, crossing = 0, recs = 0;
      for (const s of T.sparks) {
        if (s[1] === 'spawn') t0.push(s[7]);
        else if (s[1] === 'die') { why[s[5]] = (why[s[5]] ?? 0) + 1; if (s[5] !== 'buried') life.push(s[6]); }
        else if (s[1] === 'fly') {
          recs++;
          const o = T.occs[s[5]]; if (!o) continue;
          if (sol(o, s[2], s[3])) { inside++; continue; }
          const L = Math.hypot(s[6] - s[2], s[7] - s[3]), m = Math.max(1, Math.ceil(L / 0.25));
          for (let k = 1; k <= m; k++) if (sol(o, s[2] + ((s[6] - s[2]) * k) / m, s[3] + ((s[7] - s[3]) * k) / m)) { crossing++; break; }
        }
      }
      Object.assign(sparks, { spawned: t0.length, records: recs, recInside: inside, recCrossing: crossing, ended: why, lifeSecMedian: med(life), lifeSecMax: max(life), startCMedian: med(t0) });
    }
    // Debris: tick records are flying, wet or landed (the new build's carry an out flag, 1 once in the open); the rest
    // are events: spawn, settle (and why), die (and why).
    const by = new Map();
    for (const q of T.rec) { if (!by.has(q[0])) by.set(q[0], []); by.get(q[0]).push(q); }
    const TICK = new Set(['flying', 'wet', 'landed']);
    let endInside = 0, crossed = 0, n = 0;
    const per = {}, rest = {}, wetRest = {};
    const bump = (m, k) => { per[m] ??= {}; per[m][k] = (per[m][k] ?? 0) + 1; };
    for (const [, rs] of by) {
      n++;
      const sp = rs.find((q) => q[1] === 'spawn'), mat = names[sp?.[6]] ?? '?';
      const ticks = rs.filter((q) => TICK.has(q[1]) && (q.length < 8 || q[6] === 1 || q[1] === 'landed'));
      for (let i = 1; i < ticks.length; i++) {
        const o = T.occs[ticks[i][5]]; if (!o || ticks[i - 1][1] === 'landed') continue;
        const a = ticks[i - 1], b = ticks[i], L = Math.hypot(b[2] - a[2], b[3] - a[3]), m = Math.max(1, Math.ceil(L / 0.25));
        if (!sol(o, a[2], a[3]) && !sol(o, b[2], b[3])) for (let k = 1; k < m; k++) if (sol(o, a[2] + ((b[2] - a[2]) * k) / m, a[3] + ((b[3] - a[3]) * k) / m)) { crossed++; break; }
      }
      const end = ticks[ticks.length - 1], eo = end && T.occs[end[5]];
      if (eo && sol(eo, end[2], end[3])) endInside++;
      const settled = rs.find((q) => q[1] === 'settle'), died = rs.find((q) => q[1] === 'die');
      if (settled) {
        bump(mat, settled[6]);
        (rest[mat] ??= []).push(settled[8]);
        if (settled[9] >= 0) (wetRest[mat] ??= []).push(settled[9]);
      } else if (died) bump(mat, died[6]);
      else bump(mat, 'unsettled, alive');
    }
    // Flight of each traced piece: from its first record in the open, its rise to the highest, its range to its last
    // record before it settled or died, and its age when it settled (time from seeding, so in the air).
    const flight = { rise: [], range: [], air: [] };
    let up5 = 0, up20 = 0;
    const still = { n: 0, up: 0, v: [], dug: [], age: [], y0: [], sy: [], over: [], el: [], blk: [], above: [], newOcc: 0, arrived: 0, clearV: [] }, rising = { n: 0, up: 0, v: [], dug: [], age: [], y0: [], sy: [], over: [], el: [], blk: [], above: [], newOcc: 0, arrived: 0, clearV: [] };
    for (const [, rs] of by) {
      const fl = rs.filter((q) => q[1] === 'flying' && q[6] === 1);
      if (!fl.length) continue;
      const x0 = fl[0][2], y0 = fl[0][3], top = Math.max(...fl.map((q) => q[3]));
      flight.rise.push(top - y0); flight.range.push(Math.abs(fl[fl.length - 1][2] - x0));
      if (top - y0 >= 5) up5++;
      if (top - y0 >= 20) up20++;
      const st = rs.find((q) => q[1] === 'settle');
      if (st) flight.air.push(st[8]);
      const sp = rs.find((q) => q[1] === 'spawn');
      if (sp && sp[8] !== undefined) {
        const k = top - y0 < 1 ? still : rising;
        k.v.push(Math.hypot(sp[8], sp[9])); k.up += sp[9] > 0 ? 1 : 0; k.n++;
        k.dug.push(Math.hypot(x0 - sp[2], y0 - sp[3])); k.age.push(st ? st[8] : NaN); k.y0.push(y0); k.sy.push(sp[3]); k.el.push(Math.atan2(sp[9], Math.abs(sp[8])) * 57.3);
        const fo = T.occs[fl[0][5]];
        if (fo) {
          const L = Math.hypot(sp[8], sp[9]) || 1; let blk = 0, above = 0;
          for (let i = 1; i <= 6; i++) if (sol(fo, x0 + (sp[8] / L) * i, y0 + (sp[9] / L) * i)) { blk++; }
          for (let i = 1; i <= 30; i++) if (sol(fo, x0, y0 + i)) above++;
          k.blk.push(blk); k.above.push(above); if (!blk) k.clearV.push(Math.hypot(sp[8], sp[9]));
        }
        if (st && fo) {
          const so2 = T.occs[st[5]]; let was = 0, now = 0;
          for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) { if (sol(fo, st[2] + dx, st[3] + dy)) was++; if (so2 && sol(so2, st[2] + dx, st[3] + dy)) now++; }
          k.newOcc += st[5] !== fl[0][5] ? 1 : 0; k.arrived += was === 0 && now > 0 ? 1 : 0;
        }
        const so = st && T.occs[st[5]];
        if (so) { let b = 4; while (b < 400 && sol(so, st[2], b)) b++; k.over.push(st[3] - b); }
      }
    }
    const q9 = (a) => { a = [...a].sort((x, y) => x - y); return a.length ? +a[Math.round((a.length - 1) * 0.9)].toFixed(2) : null; };
    const flights = {
      flew: flight.rise.length, rose5px: up5, rose20px: up20,
      risePx: { median: med(flight.rise), p90: q9(flight.rise), max: max(flight.rise) },
      rangePx: { median: med(flight.range), p90: q9(flight.range), max: max(flight.range) },
      airSec: { median: med(flight.air), p90: q9(flight.air), max: max(flight.air) },
      screenPxPerWorldPx: +(document.querySelector('.pane canvas:not(.over)').getBoundingClientRect().width / w).toFixed(2),
      byRise: Object.fromEntries([['under1px', still], ['rose', rising]].map(([k, o]) => [k, { n: o.n, launchedUp: o.up, launchMs: { median: med(o.v), p90: q9(o.v) }, spawnToOpenPx: { median: med(o.dug), p90: q9(o.dug) }, settleAgeS: { median: med(o.age.filter((a) => a === a)) }, openY: { p10: med(o.y0.slice().sort((a, b) => a - b).slice(0, Math.max(1, o.y0.length / 5 | 0))), median: med(o.y0), max: max(o.y0) }, spawnY: { median: med(o.sy) }, elevDeg: { p10: o.el.length ? +[...o.el].sort((a, b) => a - b)[o.el.length / 10 | 0].toFixed(1) : null, median: med(o.el), p90: q9(o.el) }, settledOnNewMap: o.newOcc, matterArrivedAtRest: o.arrived, rayClearLaunchMs: { median: med(o.clearV), p90: q9(o.clearV), underRest: o.clearV.filter((v) => v < 0.54).length }, rayBlocked6px: { median: med(o.blk), any: o.blk.filter((v) => v > 0).length }, solidAbove30px: { median: med(o.above), p90: q9(o.above) }, settleOverBedPx: { median: med(o.over), p90: q9(o.over), over2: o.over.filter((v) => v > 2).length } }])),
      launchMs: { median: med(E.fragV ?? []), p90: q9(E.fragV ?? []), max: max(E.fragV ?? []) },
      fragsPerStrike: (E.strikes ?? []).map((k) => JSON.parse(k[1])['5'] ?? 0).filter((n) => n > 0),
    };
    const stat = (o) => Object.fromEntries(Object.entries(o).map(([m, a]) => [m, { n: a.length, median: med(a), max: max(a) }]));
    const out = d.out ?? null, alive = d.frags.length;
    // Every fragment event is a piece dropped at the cap, or traced to an end (expired, buried, capped, rejoined, evicted for a newer one) or alive.
    const ends = out ? out.expired + out.buried + out.capped + out.rejoined + out.dropped + (out.evicted ?? 0) : null;
    return {
      sparks,
      debris: { events: E.frags, traced: n, flights, endInside, crossed, outcomes: per, restSecByMaterial: stat(rest), liquidToRestSecByMaterial: stat(wetRest), counters: out, alive, balance: out ? E.frags - ends - alive : null },
      dust: E.dust,
    };
  });
  console.log(material, gun, 'below', below, 'scene', scene, 'saved', out);
  console.log(JSON.stringify(r));
} finally {
  await browser.close();
}
