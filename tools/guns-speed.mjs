// How fast each projectile moves on screen (pixel-game-4#178), from the engine's own records, not from pictures: takes
// each gun in turn, aims level, fires one shot from the left of the sandbox into open air, and records every engine
// step (`GpuView::fly`, wrapped) with its tick and wall-clock time: a round's start and end of the tick, a grenade's or
// rocket's position. Prints, per projectile, world pixels a tick and a real second, that converted at the pixel's
// size, the speed the engine reports, and the ratio of seen to `expect` (the row's speed over its slowdown). With
// `--still <dir>`, freezes the overlay on the frame after `still_tick` ticks of flight (the drawing stops, the sim is
// paused) and saves the canvas there as 178-<gun>.png.
// node tools/guns-speed.mjs [url] [--still <dir>] [--guns rifle,pistol,...]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const flag = (k) => { const i = args.indexOf(k); return i >= 0 ? args.splice(i, 2)[1] : null; };
const stillDir = flag('--still');
const only = flag('--guns');
const url = args[0] ?? 'https://pixel-game-4.projects.localhost/';
const GUNS = (only ?? 'rifle,pistol,shotgun,launcher,rpg').split(',');
const KEY = { rifle: 'Digit1', pistol: 'Digit2', shotgun: 'Digit3', launcher: 'Digit5', rpg: 'Digit6', rocket: 'Digit6' };
// Ticks of flight before the still: a round crosses the sandbox in a tick or two, a grenade in a few, the RPG in two.
const STILL_TICK = { rifle: 1, pistol: 1, shotgun: 1, launcher: 6, rpg: 2, rocket: 2 };
// Ticks recorded after the shot.
const RECORD = { rifle: 20, pistol: 20, shotgun: 20, launcher: 60, rpg: 60, rocket: 60 };
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
try {
  for (const gun of GUNS) {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
    page.on('pageerror', (e) => { ok = false; console.log('pageerror', e.message); });
    await page.goto(url);
    const canvas = page.locator('.pane canvas:not(.over)');
    await canvas.waitFor({ timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    const box = await canvas.boundingBox();
    const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
    await page.keyboard.press('KeyX');
    await page.keyboard.press(KEY[gun]);
    const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
    let key = 'ArrowLeft', last = await now();
    for (let i = 0; i < 80 && Math.abs(90 - last) > 0; i++) {
      await page.keyboard.press(key);
      const d = await now();
      if (Math.abs(90 - d) > Math.abs(90 - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
      last = d;
    }
    await page.evaluate(({ stillTick, record }) => {
      const g = globalThis.jpGuns, v = g.view;
      const rec = (globalThis.__rec = { steps: [], px: Number(document.getElementById('label').textContent.match(/([\d.]+) cm pixels/)?.[1]) / 100, w: g.w, cssW: g.canvas.getBoundingClientRect().width, frozen: false });
      const fly = v.fly.bind(v);
      let first = -1;
      v.fly = () => {
        const o = fly();
        const tick = v.ticks(), t = performance.now();
        const nades = [];
        for (let k = 0; k < o[1]; k++) { const j = 2 + 5 * k; nades.push([o[j], o[j + 1], o[j + 4]]); }
        const rounds = [];
        let i = 2 + 5 * o[1];
        while (i < o.length) {
          if (o[i] === 2) { i += 4 + o[i + 3]; continue; }
          if (o[i] === 3) { i += 5 + o[i + 4]; continue; }
          const [, id, , x0, y0, v0, , done, n] = o.subarray(i, i + 9);
          rounds.push([id, x0, y0, v0, o[i + 9], o[i + 10], done]);
          i += 9 + n;
        }
        if (rounds.length || nades.length) {
          if (first < 0) first = tick;
          if (tick - first <= record) rec.steps.push({ tick: tick - first, t, rounds, nades });
          if (stillTick >= 0 && tick - first === stillTick && !rec.frozen) {
            rec.frozen = true;
            const draw = g.draw.bind(g);
            let once = 2;
            g.draw = (show) => { if (once-- > 0) draw(show); };
            requestAnimationFrame(() => requestAnimationFrame(() => document.getElementById('pause').click()));
          }
        }
        return o;
      };
    }, { stillTick: stillDir ? STILL_TICK[gun] : -1, record: RECORD[gun] });
    await page.mouse.move(...at(0.05, 0.3));
    await page.mouse.down();
    await page.waitForTimeout(60);
    await page.mouse.up();
    const want = RECORD[gun];
    await page.waitForFunction((n) => (globalThis.__rec.steps.at(-1)?.tick ?? -1) >= n || globalThis.__rec.frozen, want, { timeout: 15000 }).catch(() => {});
    if (stillDir) {
      await page.waitForTimeout(400);
      const [mx, my] = at(0.0, 0.3);
      const clip = { x: mx, y: Math.max(box.y, my - 160), width: box.width, height: 320 };
      await page.screenshot({ path: `${stillDir}/178-${gun}.png`, clip });
      console.log(gun, 'still', `${stillDir}/178-${gun}.png`);
    }
    const rec = await page.evaluate(() => globalThis.__rec);
    // Per projectile: the first one's path, px a tick from consecutive records, and ticks per real second.
    const s = rec.steps;
    let pxTick, reported = null, rows = [];
    if (s[0].rounds.length) {
      // A round's record per tick is its start and end: the tick's path.
      const id = s[0].rounds[0][0];
      for (const st of s) for (const r of st.rounds) if (r[0] === id) rows.push({ tick: st.tick, t: st.t, x0: r[1], y0: r[2], v0: r[3], x1: r[4], y1: r[5], done: r[6] });
      const live = rows.filter((r) => !r.done);
      const use = live.length ? live : rows.slice(0, 1);
      pxTick = use.reduce((a, r) => a + Math.hypot(r.x1 - r.x0, r.y1 - r.y0), 0) / use.length;
      reported = rows[0].v0;
    } else {
      for (const st of s) if (st.nades[0]) rows.push({ tick: st.tick, t: st.t, x: st.nades[0][0], y: st.nades[0][1] });
      const d = [];
      for (let k = 1; k < rows.length; k++) if (rows[k].tick === rows[k - 1].tick + 1) d.push({ k, px: Math.hypot(rows[k].x - rows[k - 1].x, rows[k].y - rows[k - 1].y) });
      const moving = d.filter((q) => q.px > 0);
      pxTick = moving.slice(0, 3).reduce((a, q) => a + q.px, 0) / Math.max(1, Math.min(3, moving.length));
      rows.lastPx = moving.at(-1)?.px;
      rows.across = rows.find((r) => r.x - rows[0].x >= rec.w * 0.9);
    }
    const span = s.at(-1).tick - s[0].tick, real = (s.at(-1).t - s[0].t) / 1000;
    const ticksPerS = span > 0 && real > 0 ? span / real : NaN;
    const out = {
      gun,
      px_m: rec.px,
      world_w_px: rec.w,
      screen_px_per_world_px: +(rec.cssW / rec.w).toFixed(3),
      ticks_per_real_s: +ticksPerS.toFixed(1),
      world_px_per_tick: +pxTick.toFixed(2),
      world_px_per_real_s: +(pxTick * ticksPerS).toFixed(0),
      seen_m_s_game: +(pxTick * rec.px * 60).toFixed(2),
      seen_m_s_real: +(pxTick * rec.px * ticksPerS).toFixed(2),
      reported_m_s: reported,
      flight: rows.slice(0, 4).map((r) => (r.x0 !== undefined ? [r.tick, +r.x0.toFixed(1), +r.x1.toFixed(1)] : [r.tick, +r.x.toFixed(1), +r.y.toFixed(1)])),
    };
    if (rows.lastPx !== undefined) out.last_px_per_tick = +rows.lastPx.toFixed(2);
    if (rows.across) out.ticks_to_cross_90pc = rows.across.tick - rows[0].tick;
    console.log(JSON.stringify(out));
    await page.close();
  }
} finally {
  await browser.close();
}
process.exit(ok ? 0 : 1);
