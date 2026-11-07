// One shot into a pile and what the solver made of it (pixel-game-4#144, #145, #146): pours a pile, lets it rest, fires one
// round of a gun from a muzzle on a line to the pile's flank, and records the engine's particle copy every frame for a
// second and a half, then once the pile has rested. From the pre-shot copy it takes the surface normal at the entry; from
// the frames, the debris (particles leaving at 1.5 m/s or more above the entry's old surface): how many, their speed and
// the angle of their velocity against the normal and against the incoming direction reflected about it; from the rest
// copy, the crater the forces left (pixels emptied within 15 px of the entry) and the matter's count.
// node tools/guns-probe.mjs <url> [material=sand] [gun=rifle] [aim_deg_below_horizontal=30] [shots=1] [mode=pile|water|objects] [out-dir]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
import { senseOn, mountAt } from './mounted.mjs';

const [url, material = 'sand', gun = 'rifle', belowArg = '30', shotsArg = '1', mode = 'pile'] = process.argv.slice(2);
if (!url) { console.log('node tools/guns-probe.mjs <url> [material] [gun] [deg below horizontal] [shots] [pile|water]'); process.exit(2); }
const below = Number(belowArg), shots = Number(shotsArg);
// Keep this entry point visible to the shared gpuwait process check.
if (mode === 'objects') {
  const { recordObjects } = await import('./objects-record.mjs');
  await recordObjects({ url, material, gun, below, out: process.argv[8] ?? 'target/objects-record' });
  process.exit(0);
}
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const box = await canvas.boundingBox();
  await senseOn(page);
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25);
  await page.mouse.down();
  await page.waitForTimeout(mode === 'water' ? 6000 : 4000);
  await page.mouse.up();
  await page.waitForTimeout(9000);
  const snap = () => page.evaluate(async () => {
    await new Promise((r) => setTimeout(r, 1500));
    const v = globalThis.jpGuns.view;
    return { tick: v.copy_tick(), c: Array.from(v.copy()) };
  });
  const before = await snap();
  const geo = await page.evaluate(() => { const g = globalThis.jpGuns; return { w: g.w, ht: g.ht, x0: g.x0, y0: g.y0, mats: JSON.parse(g.view.materials()) }; });
  // Surface of the pre-shot copy: the top particle of each column. The muzzle sits 45 px back along the line at
  // `below` degrees that meets the surface where the pile's flank is a third up its height.
  const col = new Map();
  for (let i = 0; i < before.c.length; i += 5) {
    const x = Math.floor(before.c[i]), y = before.c[i + 1];
    col.set(x, Math.max(col.get(x) ?? -1, y));
  }
  const xs = [...col.keys()].sort((a, b) => a - b), left = xs[0], right = xs[xs.length - 1];
  const top = Math.max(...col.values());
  const tx = left + (right - left) * 0.3;
  const ty = col.get(Math.round(tx)) ?? top * 0.3;
  const th = (below * Math.PI) / 180;
  const R = 55;
  const mx = tx - Math.cos(th) * R, my = ty + Math.sin(th) * R;
  console.log('pile', JSON.stringify({ left, right, top: +top.toFixed(1), n: before.c.length / 5 }), 'aim target', tx.toFixed(1), ty.toFixed(1), 'muzzle', mx.toFixed(1), my.toFixed(1));
  // The old cursor tool's muzzle on that line, now a turret's (tools/mounted.mjs), laid on it and fired through its mount.
  // Steeper than the game turret lays is the test range mount (mounted.mjs).
  const m = await mountAt(page, { x: mx + geo.x0, y: my + geo.y0, deg: -below, gun });
  console.log('mount', JSON.stringify({ muzzle_err_px: +m.err.toFixed(2), bore: +m.bore.toFixed(2) }));
  // Frames: a copy each time a new one lands, for 1.5 s from the first shot.
  await page.evaluate(({ shots, key }) => {
    const g = globalThis.jpGuns, mt = globalThis.jpControl.mount(key);
    globalThis.__frames = [];
    let lastTick = -1;
    const id = setInterval(() => {
      const t = g.view.copy_tick();
      if (t !== lastTick) { lastTick = t; globalThis.__frames.push({ t, c: Array.from(g.view.copy()) }); }
    }, 8);
    globalThis.__stop = () => clearInterval(id);
    // Each press once the weapon's own rate allows it, 120 ms apart at the soonest.
    const press = (i) => {
      if (i >= shots) return;
      if (mt.wait() > 0) { setTimeout(() => press(i), 10); return; }
      globalThis.jpControl.trigger('key', true);
      setTimeout(() => { globalThis.jpControl.trigger('key', false); setTimeout(() => press(i + 1), 120); }, 40);
    };
    press(0);
  }, { shots, key: m.key });
  await page.waitForTimeout(1800 + shots * 120);
  const frames = await page.evaluate(() => { globalThis.__stop(); return globalThis.__frames; });
  await page.waitForTimeout(9000);
  const rest = await snap();
  // ---- analysis
  const occ = (c) => { const o = new Set(); for (let i = 0; i < c.length; i += 5) o.add(`${Math.floor(c[i])},${Math.floor(c[i + 1])}`); return o; };
  const b = occ(before.c), r = occ(rest.c);
  const has = (o, x, y) => o.has(`${x},${y}`);
  // The entry: along the aim from the muzzle to the first occupied pixel.
  let ex = mx, ey = my;
  for (let s = 0; s < 400; s += 0.25) { ex = mx + Math.cos(th) * s; ey = my - Math.sin(th) * s; if (has(b, Math.floor(ex), Math.floor(ey))) break; }
  // Normal: mean direction of the empty pixels within 3 px, pointing out of the matter.
  let nx = 0, ny = 0;
  for (let j = -3; j <= 3; j++) for (let i = -3; i <= 3; i++) if (!has(b, Math.floor(ex) + i, Math.floor(ey) + j)) { nx += i; ny += j; }
  const nl = Math.hypot(nx, ny) || 1; nx /= nl; ny /= nl;
  const dx = Math.cos(th), dy = -Math.sin(th);
  const dot = dx * nx + dy * ny;
  const refl = [dx - 2 * dot * nx, dy - 2 * dot * ny];
  const ang = (a, b2) => Math.acos(Math.max(-1, Math.min(1, (a[0] * b2[0] + a[1] * b2[1]) / ((Math.hypot(...a) * Math.hypot(...b2)) || 1)))) * 180 / Math.PI;
  console.log('entry', ex.toFixed(1), ey.toFixed(1), 'normal', nx.toFixed(2), ny.toFixed(2), 'incidence deg', (Math.acos(-dot) * 180 / Math.PI).toFixed(0));
  // Debris: in each frame after the first, particles within 40 px of the entry moving at 1.5 m/s or more whose position
  // is outside the pre-shot matter (in the air), counted once by their index at the frame they first appear fast.
  // The copy carries no ids, so identity is by continuity: a qualifying particle within TRACK_PX of one that qualified
  // in the previous frame is the same particle; otherwise it is new. `peak` is the most qualifying at once in a frame,
  // a floor on the unique count; `tracked` is the unique count by that continuity; `slots` is the old per-frame
  // dedup, which counts a moving particle again as it crosses a 3 px bin and is kept only to show the overcount.
  const TRACK_PX = 6;
  const seen = new Set();
  const deb = [];
  let prev = [], peak = 0, slots = 0;
  frames.forEach((f, fi) => {
    const now = [];
    for (let i = 0; i < f.c.length; i += 5) {
      const [x, y, vx, vy] = [f.c[i], f.c[i + 1], f.c[i + 2], f.c[i + 3]];
      const sp = Math.hypot(vx, vy);
      if (sp < 1.5 || Math.hypot(x - ex, y - ey) > 45) continue;
      if (has(b, Math.floor(x), Math.floor(y))) continue;
      if (vx * nx + vy * ny <= 0) continue;
      const key2 = `${Math.round(x / 3)},${Math.round(y / 3)},${Math.round(vx)},${Math.round(vy)}`;
      if (!seen.has(key2)) { seen.add(key2); slots++; }
      now.push([x, y]);
      if (!prev.some((q) => Math.hypot(q[0] - x, q[1] - y) < TRACK_PX)) deb.push({ sp, a_d: ang([vx, vy], [dx, dy]), a_n: ang([vx, vy], [nx, ny]), a_r: ang([vx, vy], refl), x, y, f: fi });
    }
    peak = Math.max(peak, now.length);
    prev = now;
  });
  console.log('of those moving within 45 deg of the round (shoved along its path, not thrown off the surface):', deb.filter((d) => d.a_d < 45).length, ' faster than 3 m/s:', deb.filter((d) => d.sp > 3).length);
  console.log('debris counts: tracked unique', deb.length, ' peak in one frame', peak, ' old 3 px-bin count', slots);
  {
    const dist = deb.map((d) => Math.hypot(d.x - ex, d.y - ey)).sort((p, q) => p - q);
    const q = (f) => (dist[Math.floor(f * (dist.length - 1))] ?? 0).toFixed(1);
    const sp = deb.map((d) => d.sp).sort((p, q2) => p - q2);
    console.log('debris first seen at px from entry: min', q(0), 'median', q(0.5), 'max', q(1), ' speed median', (sp[Math.floor(sp.length / 2)] ?? 0).toFixed(2));
  }
  const mean = (a) => (a.reduce((s, v) => s + v, 0) / (a.length || 1));
  console.log('debris (leaving the old surface at >= 1.5 m/s, in a 45 px disc):', deb.length, 'mean speed', mean(deb.map((d) => d.sp)).toFixed(2), 'max', Math.max(0, ...deb.map((d) => d.sp)).toFixed(2));
  console.log('angle to the normal, mean deg', mean(deb.map((d) => d.a_n)).toFixed(0), ' to the reflected direction, mean deg', mean(deb.map((d) => d.a_r)).toFixed(0));
  // The crater: pixels occupied before and empty after within 15 px of the entry.
  let gone = 0, came = 0, deepest = 0;
  for (let j = -16; j <= 16; j++) for (let i = -16; i <= 16; i++) {
    if (Math.hypot(i, j) > 15) continue;
    const x = Math.floor(ex) + i, y = Math.floor(ey) + j;
    if (has(b, x, y) && !has(r, x, y)) { gone++; deepest = Math.max(deepest, Math.hypot(i, j)); }
    if (!has(b, x, y) && has(r, x, y)) came++;
  }
  console.log('rest: pixels emptied', gone, 'filled', came, 'net', gone - came, 'equivalent radius px', Math.sqrt(Math.max(0, gone - came) / Math.PI).toFixed(1), 'farthest emptied px', deepest.toFixed(1));
  // Splash: per frame, particles more than 3 px above the pre-shot surface at the entry, within 40 px across.
  let maxH = 0, maxN = 0, maxBack = 0, maxKg = 0;
  const surf = ty;
  // Mass aloft: each particle is one pixel of its material (jp-materials pixel_mass_kg), density from data/materials.toml.
  const { readFileSync } = await import('node:fs');
  const dens = {};
  for (const blk of readFileSync(new URL('../data/materials.toml', import.meta.url), 'utf8').split('[[material]]').slice(1)) {
    const nm = /name = "([^"]+)"/.exec(blk)?.[1], rho = /density_kg_m3 = ([0-9.]+)/.exec(blk)?.[1];
    if (nm && rho) dens[nm] = Number(rho);
  }
  const idName = Object.fromEntries(geo.mats.map((m) => [m.id, m.name]));
  const pixM = 0.015;
  const aloft = (c) => {
    let h = 0, kg = 0, n = 0;
    for (let i = 0; i < c.length; i += 5) {
      const x = c[i], y = c[i + 1];
      if (Math.abs(x - ex) > 40 || y < surf + 3) continue;
      n++; h = Math.max(h, y - surf); kg += (dens[idName[c[i + 4]]] ?? 0) * pixM ** 3;
    }
    return { h, kg, n };
  };
  const base = aloft(before.c);
  frames.forEach((f) => {
    let n = 0, back = 0, kg = 0;
    for (let i = 0; i < f.c.length; i += 5) {
      const x = f.c[i], y = f.c[i + 1];
      if (Math.abs(x - ex) > 40 || y < surf + 3) continue;
      n++; kg += (dens[idName[f.c[i + 4]]] ?? 0) * pixM ** 3; maxH = Math.max(maxH, y - surf);
      if (f.c[i + 2] * dx + f.c[i + 3] * dy < -0.5) back++;
    }
    maxN = Math.max(maxN, n); maxBack = Math.max(maxBack, back); maxKg = Math.max(maxKg, kg);
  });
  console.log('splash: highest particle above the old surface', maxH.toFixed(1), 'px =', (maxH * 0.015).toFixed(2), 'm; most particles aloft at once', maxN, ' of them moving back up the path at most', maxBack, ' mass aloft at most', (maxKg * 1000).toFixed(1), 'g;  before the shot: height', (base.h * 0.015).toFixed(2), 'm, mass', (base.kg * 1000).toFixed(1), 'g, so the shot added', ((maxH - base.h) * 0.015).toFixed(2), 'm and', ((maxKg - base.kg) * 1000).toFixed(1), 'g');
  // The mark: darkest pixel of the canvas within 3 px of the entry against the pile's median brightness there, from a
  // screenshot of the rested pile (the scorch level lives in the material word, which the particle copy does not carry).
  {
    const sc = box.width / geo.w, scy = box.height / geo.ht, cx = box.x + (ex - geo.x0) * sc, cy = box.y + (geo.ht + geo.y0 - ty) * scy + 6 * scy, rr = 18 * sc;
    console.log('canvas', JSON.stringify(box), 'scale x', sc.toFixed(2), 'y', scy.toFixed(2));
    const png = await page.screenshot({ clip: { x: cx - rr, y: cy - rr, width: 2 * rr, height: 2 * rr } });
    globalThis.__png = png;
    const { writeFileSync } = await import('node:fs');
    writeFileSync('/tmp/gw/mark.png', png);
    writeFileSync('/tmp/gw/mark.png', png);
    // A pixel read: luma of every screen pixel in the crop, the darkest 2 to 4 sim-pixel blob against the crop's median.
    const r = await page.evaluate(async ({ b64, sc }) => {
      const bin = Uint8Array.from(atob(b64), (ch) => ch.charCodeAt(0));
      const bm = await createImageBitmap(new Blob([bin], { type: 'image/png' }));
      const cv = new OffscreenCanvas(bm.width, bm.height), cx = cv.getContext('2d');
      cx.drawImage(bm, 0, 0);
      const d = cx.getImageData(0, 0, bm.width, bm.height).data, L = [];
      for (let i = 0; i < d.length; i += 4) L.push(0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2]);
      const med = [...L].sort((p, q) => p - q)[L.length >> 1];
      // Mean over a sim-pixel-sized box (sc screen px a side), darkest box.
      const k = Math.max(1, Math.round(sc)); let best = 1e9, bx = 0, by2 = 0;
      for (let y = 0; y + k <= bm.height; y++) for (let x = 0; x + k <= bm.width; x++) {
        let t = 0; for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) t += L[(y + j) * bm.width + x + i];
        t /= k * k; if (t < best) { best = t; bx = x; by2 = y; }
      }
      let dark = 0; for (const v of L) if (v < med * 0.6) dark++;
      return { med, best, bx, by: by2, w: bm.width, h: bm.height, darkSimPx: dark / (k * k) };
    }, { b64: png.toString('base64'), sc });
    console.log('mark: crop median luma', r.med.toFixed(0), 'darkest sim-pixel box', r.best.toFixed(0), `(${(100 * r.best / r.med).toFixed(0)}% of median) at`, r.bx, r.by, 'of', r.w, r.h, ' sim pixels under 60% of median:', r.darkSimPx.toFixed(1));
  }
  const by = (c) => { const o = {}; for (let i = 4; i < c.length; i += 5) o[c[i]] = (o[c[i]] ?? 0) + 1; return o; };
  const names = Object.fromEntries(geo.mats.map((m) => [m.id, m.name]));
  const bb = by(before.c), rr = by(rest.c);
  console.log('particles by material before', JSON.stringify(Object.fromEntries(Object.entries(bb).map(([k, v]) => [names[k], v]))), 'after', JSON.stringify(Object.fromEntries(Object.entries(rr).map(([k, v]) => [names[k], v]))));
} catch (e) {
  console.log(`failed  ${e.stack.split('\n').slice(0, 3).join(' | ')}`);
  ok = false;
}
await browser.close();
process.exit(ok ? 0 : 1);
