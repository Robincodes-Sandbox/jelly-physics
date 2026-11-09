// How far dropped water runs up the walls (pixel-game-4#324), from the GPU's own particle copy, not pictures. On the
// empty box a block of water BLOCK_W by BLOCK_H world pixels is placed at rest DROP px above the floor and GAP px from
// the left wall, the same way every run (the view's `paint`, as a fill places it); it falls, splashes and runs up the
// left wall and along the floor. Each particle copy (one per landed `copy_tick`, so the series is in sim ticks, not
// wall time) gives a row:
//   t, tick   sim seconds and ticks since the block was placed
//   wall      the left wall's run-up: the RANK-th highest water particle within NEAR px of its face, px above the floor
//   right     the same at the right wall
//   top       the RANK-th highest water particle anywhere, px above the floor (the splash)
//   v2        mean |v|^2 of the water, (m/s)^2, twice its kinetic energy a kilogram
// The summary: the peak of each, the impact's peak v2 and the sim seconds from it to a tenth and a hundredth of it, the
// wall's level at the end, and the run-up (peak less end level). Reports only; it has no bands.
// node tools/splash-check.mjs <viewer url> [runs] [label]  ->  one JSON line a run, then a summary line
import { createRequire } from 'node:module';
import { mkdirSync, appendFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/splash/';
const RUNS = Number(process.argv[3] ?? 3);
const label = process.argv[4] ?? base;
const OUT = `${process.env.HOME}/Movies/jelly-splash`;
mkdirSync(OUT, { recursive: true });
// starts.js WALL; the block, px from the box's inside; the near-wall strip and the rank that ignores lone drops.
const WALL = 4, GAP = 20, BLOCK_W = 40, BLOCK_H = 60, DROP = 60, NEAR = 3, RANK = 5, INSIDE_W = 400;
const WATER = 2; // data/materials.toml: rock is 1, water 2 (checked against the copy below)
// The page's scale where it says (jpDebug.scale), else the url's, else x1: without `&scale=` a viewer opens at its default.
let scale = Number(new URL(base).searchParams.get('scale') ?? 1);
// `&splash=hose`: instead of the block, the viewer's own hose (its width, aim and pressure as the viewer sets them)
// pours water for POUR_TICKS ticks from the block's top middle, as a held pointer would.
const HOSE = new URL(base).searchParams.get('splash') === 'hose';
const POUR_TICKS = 60;
// Sim seconds a run is recorded for: Froude, the motion's time goes as sqrt(scale).
let LIMIT_S = 7 * Math.sqrt(scale);

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const r2 = (q) => (q == null ? q : +q.toFixed(2));
const runs = [];
let failed = null;
try {
  for (let k = 0; k < RUNS; k++) {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto(base);
    await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view(), null, { timeout: 30000 });
    await page.waitForTimeout(800);
    scale = await page.evaluate((s) => globalThis.jpDebug.scale?.() ?? s, scale);
    LIMIT_S = 7 * Math.sqrt(scale);
    let release = null;
    if (HOSE) {
      await page.keyboard.press('q');
      await page.locator('#palette button', { hasText: /^water$/i }).first().click();
      const box = await page.locator('.pane canvas:not(.over)').boundingBox();
      const g = await page.evaluate(() => ({ w: globalThis.jpGuns.w, ht: globalThis.jpGuns.ht }));
      const k = box.width / g.w;
      const px = box.x + (WALL + GAP + BLOCK_W / 2 + 0.5) * k, py = box.y + (g.ht - (WALL + DROP + BLOCK_H) - 0.5) * k;
      // Whatever floats over the canvas there (a bar, a label) lets the pointer through.
      await page.evaluate(([x, y]) => {
        const cv = document.querySelector('.pane canvas:not(.over)');
        for (let e = document.elementFromPoint(x, y), i = 0; e && e !== cv && i < 20; e = document.elementFromPoint(x, y), i++) e.style.pointerEvents = 'none';
      }, [px, py]);
      await page.mouse.move(px, py);
      await page.mouse.down();
      release = (async () => { await page.waitForFunction(() => globalThis.__letGo, null, { timeout: 60000, polling: 16 }); await page.mouse.up(); await page.mouse.move(box.x + 4, box.y + 4); })();
    }
    const rows = await page.evaluate(async ({ WALL, GAP, BLOCK_W, BLOCK_H, DROP, NEAR, RANK, INSIDE_W, WATER, LIMIT_S, HOSE, POUR_TICKS }) => {
      const v = globalThis.jpDebug.view();
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const x0 = WALL + GAP, y0 = WALL + DROP;
      if (HOSE) {
        // The pointer is pressed by the caller; the pour runs until POUR_TICKS ticks have passed, then it lets go.
        globalThis.__pourFrom = v.ticks();
        globalThis.__pourUntil = v.ticks() + POUR_TICKS;
      } else v.paint(WATER, x0, y0, x0 + BLOCK_W, y0 + BLOCK_H);
      const t0 = v.seconds(), k0 = v.ticks();
      const out = [];
      let last = -1;
      const rank = (ys) => { ys.sort((a, b) => b - a); return ys.length >= RANK ? ys[RANK - 1] - WALL : ys.length ? ys[ys.length - 1] - WALL : 0; };
      while (v.seconds() - t0 < LIMIT_S) {
        if (globalThis.jpDebug.view() !== v) throw new Error('the view was replaced');
        if (HOSE && globalThis.__pourUntil && v.ticks() >= globalThis.__pourUntil) { globalThis.__pourUntil = 0; globalThis.__letGo = true; }
        v.sense();
        await frame();
        const ct = v.copy_tick();
        if (ct === last || ct < k0) continue;
        last = ct;
        const c = v.copy();
        const L = [], R = [], A = [];
        let v2 = 0, n = 0, other = 0, ys = 0;
        for (let i = 0; i < c.length; i += 5) {
          if (c[i + 4] !== WATER) { other++; continue; }
          const [x, y, vx, vy] = [c[i], c[i + 1], c[i + 2], c[i + 3]];
          n++; v2 += vx * vx + vy * vy; ys += y - WALL; A.push(y);
          if (x < WALL + NEAR) L.push(y);
          if (x > WALL + INSIDE_W - NEAR) R.push(y);
        }
        out.push({ tick: ct - k0, t: v.seconds() - t0, n, other, wall: rank(L), right: rank(R), top: rank(A), v2: n ? v2 / n : 0, hy: n ? ys / n : 0, vmax: v.vmax() });
      }
      // Copy ticks to sim seconds: the dt the view runs at.
      const dt = (v.seconds() - t0) / Math.max(v.ticks() - k0, 1);
      for (const r of out) r.t = r.tick * dt;
      return out;
    }, { WALL, GAP, BLOCK_W, BLOCK_H, DROP, NEAR, RANK, INSIDE_W, WATER, LIMIT_S, HOSE, POUR_TICKS });
    if (release) await release;
    const hose = HOSE ? await page.evaluate(() => ({ material: globalThis.jpDebug.pad?.().material, from: globalThis.__pourFrom })) : null;
    await page.close();
    if (!rows.length || rows[rows.length - 1].n === 0) throw new Error('no water in the copy');
    const peak = (key) => rows.reduce((m, r) => (r[key] > m[key] ? r : m), rows[0]);
    const PX_M = 0.015 * scale, G = 9.81;
    for (const r of rows) r.e = 0.5 * r.v2 + G * r.hy * PX_M;
    const e0 = G * (DROP + BLOCK_H / 2) * PX_M; // the block at rest, per kg
    const pe = peak('e');
    const pv = peak('v2');
    const after = rows.filter((r) => r.tick >= pv.tick);
    const below = (f) => after.find((r) => r.v2 < f * pv.v2);
    const end = rows.slice(-10);
    const endWall = end.reduce((a, r) => a + r.wall, 0) / end.length;
    const pw = peak('wall');
    const s = {
      label, scale, hose, run: k, rows: rows.length, n: rows[rows.length - 1].n, other: rows[rows.length - 1].other,
      wall_peak: r2(pw.wall), wall_peak_t: r2(pw.t), wall_end: r2(endWall), runup: r2(pw.wall - endWall),
      e0: r2(e0), e_peak: r2(pe.e), e_peak_t: r2(pe.t), e_gain: r2(pe.e / e0), right_peak: r2(peak('right').right), top_peak: r2(peak('top').top),
      v2_peak: r2(pv.v2), v2_peak_t: r2(pv.t), to_tenth_s: below(0.1) ? r2(below(0.1).t - pv.t) : null, to_hundredth_s: below(0.01) ? r2(below(0.01).t - pv.t) : null,
      v2_end: +end[end.length - 1].v2.toExponential(2), vmax: r2(Math.max(...rows.map((r) => r.vmax))), errors: errors.slice(0, 2),
    };
    runs.push(s);
    console.log(JSON.stringify(s));
    appendFileSync(`${OUT}/series.jsonl`, JSON.stringify({ label, scale, hose, run: k, rows: rows.map((r) => ({ tick: r.tick, t: r2(r.t), wall: r2(r.wall), right: r2(r.right), top: r2(r.top), hy: r2(r.hy), e: r2(r.e), v2: +r.v2.toExponential(3) })) }) + '\n');
  }
} catch (e) {
  failed = e.message.slice(0, 200);
} finally {
  await browser.close();
}
const med = (k) => { const a = runs.map((r) => r[k]).filter((q) => q != null).sort((x, y) => x - y); return a.length ? a[a.length >> 1] : null; };
const span = (k) => { const a = runs.map((r) => r[k]).filter((q) => q != null); return a.length ? [Math.min(...a), Math.max(...a)] : null; };
console.log(JSON.stringify({ summary: label, scale, runs: runs.length, wall_peak: med('wall_peak'), wall_peak_span: span('wall_peak'), runup: med('runup'), e_gain: med('e_gain'), e_gain_span: span('e_gain'), top_peak: med('top_peak'), right_peak: med('right_peak'), to_tenth_s: med('to_tenth_s'), to_hundredth_s: med('to_hundredth_s'), failed }));
process.exit(failed ? 1 : 0);
