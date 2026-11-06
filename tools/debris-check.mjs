// Debris landing check (pixel-game-4#144): pours a material, enables globalThis.jpDebrisTrace (debris.js), fires a gun at it
// and analyses every piece's recorded states and positions against the engine's occupancy map: where each lands, whether
// it ends inside matter, whether a step crossed 1-2 px of matter, and how long it rests.
// node tools/debris-check.mjs <url> <material> <out.png> [gun=rifle] [below=0] [hold_s=2]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, material, out, gun = 'rifle', belowArg = '0', holdArg = '2'] = process.argv.slice(2);
if (!url || !material || !out) { console.log('node tools/guns-stills.mjs <url> <material> <out.png> [gun] [below] [hold_s]'); process.exit(2); }
const below = Number(belowArg), hold = Number(holdArg);
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  // HIGH=1: G steps the fresh page's low to high, the dialog confirmed, and the restarted world awaited (#89).
  if (process.env.HIGH === '1') {
    await page.keyboard.press('KeyG');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    await page.waitForTimeout(1500);
  }
  const box = await canvas.boundingBox();
  const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
  await page.locator('#palette button', { hasText: new RegExp(`^${material}$`) }).first().click();
  const solid = await page.evaluate((m) => JSON.parse(globalThis.jpGuns.view.materials()).find((r) => r.name === m)?.family === 'solid', material);
  if (solid) {
    // A block from 0.6 to 0.8 across and the lower half down, drawn in rows.
    for (let fy = 0.55; fy <= 0.97; fy += 0.02) {
      await page.mouse.move(...at(0.6, fy));
      await page.mouse.down();
      await page.mouse.move(...at(0.8, fy), { steps: 12 });
      await page.mouse.up();
    }
    await page.waitForTimeout(1500);
  } else {
    await page.mouse.move(...at(0.68, 0.3));
    await page.mouse.down();
    await page.waitForTimeout(7000);
    await page.mouse.up();
    await page.waitForTimeout(4000);
  }
  await page.keyboard.press('KeyX');
  await page.keyboard.press({ rifle: 'Digit1', pistol: 'Digit2', shotgun: 'Digit3', laser: 'Digit4', launcher: 'Digit5', rocket: 'Digit6' }[gun]);
  const want = 90 - below;
  const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
  let key = 'ArrowLeft', last = await now();
  for (let i = 0; i < 80 && Math.abs(want - last) > 1; i++) {
    await page.keyboard.press(key);
    const d = await now();
    if (Math.abs(want - d) > Math.abs(want - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
    last = d;
  }

  await page.evaluate(() => { globalThis.jpDebrisTrace = { rec: [], occs: [] }; });
  const muzzle = solid ? at(0.4, 0.75) : at(0.45, 0.8);
  await page.mouse.move(...muzzle);
  await page.mouse.down();
  await page.waitForTimeout(hold * 600);
  const [mx, my] = muzzle;
  const clip = { x: mx - 40, y: my - 220, width: box.width * 0.45, height: 300 };
  clip.y = Math.max(box.y, clip.y);
  clip.height = Math.min(box.y + box.height - clip.y, clip.height);
  await page.screenshot({ path: out, clip });
  await page.waitForTimeout(hold * 400);
  await page.mouse.up();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: out.replace(/\.png$/, '-after.png'), clip });
  await page.waitForTimeout(6500);
  const r = await page.evaluate(() => {
    const T = globalThis.jpDebrisTrace, d = globalThis.jpGuns.debris, w = d.w, ht = d.ht;
    globalThis.jpDebrisTrace = null;
    const sol = (o, x, y) => { const xi = Math.floor(x), yi = Math.floor(y); if (xi < 0 || yi < 0 || xi >= w || yi >= ht) return yi < 0; const v = o[yi * w + xi]; return v === 1 || v === 2; };
    const by = new Map();
    for (const r of T.rec) { if (!by.has(r[0])) by.set(r[0], []); by.get(r[0]).push(r); }
    let n = 0, released = 0, nlInside = 0, nlOpen = 0, landed = 0, landOpen = 0, landBelow = 0, landAny = 0, endInside = 0, everInside = 0, spawnInside = 0, tunnel = 0, crossed = 0, neverLanded = 0, finished = 0;
    const rests = [], flights = [];
    const last = performance.now();
    for (const [, rs0] of by) {
      let rs = rs0;
      n++;
      let first = rs[0], occIdx = (r) => T.occs[Math.max(0, r[5])];
      if (first[1] === 'spawn') { if (occIdx(rs[1] ?? first) && sol(occIdx(rs[1] ?? first), first[2], first[3])) spawnInside++; rs = rs.slice(1); }
      if (!rs.length) continue;
      let inside = false, tun = false, cross = false;
      for (let i = 0; i < rs.length; i++) {
        const o = T.occs[rs[i][5]]; if (!o) continue;
        if (sol(o, rs[i][2], rs[i][3])) inside = true;
        if (i > 0 && rs[i - 1][1] === 'flying' && rs[i][1] !== undefined) {
          const a = rs[i - 1], b = rs[i], L = Math.hypot(b[2] - a[2], b[3] - a[3]), m = Math.max(1, Math.ceil(L / 0.25));
          if (!sol(o, a[2], a[3]) && !sol(o, b[2], b[3])) {
            let run = 0, maxRun = 0;
            for (let k = 1; k < m; k++) { const x = a[2] + (b[2] - a[2]) * k / m, y = a[3] + (b[3] - a[3]) * k / m; if (sol(o, x, y)) { run += 0.25; maxRun = Math.max(maxRun, run); } else run = 0; }
            if (maxRun > 0) { cross = true; if (maxRun <= 2.01) tun = true; }
          }
        }
      }
      if (inside) everInside++; if (tun) tunnel++; if (cross) crossed++;
      const li = rs.findIndex((r) => r[1] === 'landed');
      const end = rs[rs.length - 1], eo = T.occs[end[5]];
      if (eo && sol(eo, end[2], end[3])) endInside++;
      for (let i = 1; i < rs.length; i++) if (rs[i - 1][1] === 'landed' && rs[i][1] === 'flying') { released++; break; }
      if (li < 0) { neverLanded++; if (eo && sol(eo, end[2], end[3])) nlInside++; else nlOpen++; flights.push((end[4] - rs[0][4]) / 1000); continue; }
      landed++;
      const L = rs[li], lo = T.occs[L[5]];
      if (lo && !sol(lo, L[2], L[3])) landOpen++;
      if (lo && sol(lo, L[2], L[3] - 1)) landBelow++;
      if (lo && (sol(lo, L[2], L[3] - 1) || sol(lo, L[2] - 1, L[3]) || sol(lo, L[2] + 1, L[3]) || sol(lo, L[2], L[3] + 1))) landAny++;
      flights.push((L[4] - rs[0][4]) / 1000);
      if (end[4] < performance.now() - 500) { finished++; rests.push((end[4] - L[4]) / 1000); }
    }
    const med = (a) => { a = [...a].sort((x, y) => x - y); return a.length ? +a[a.length >> 1].toFixed(2) : null; };
    return { released, neverLandedInside: nlInside, neverLandedOpen: nlOpen, pieces: n, spawnInside, landed, neverLanded, landOpen, landBelowSolid: landBelow, landAdjSolid: landAny, endInside, everInside, crossedAny: crossed, tunnel12px: tunnel, restSecMedian: med(rests), restSecMin: rests.length ? +Math.min(...rests).toFixed(2) : null, restSecMax: rests.length ? +Math.max(...rests).toFixed(2) : null, restedCount: rests.length, flightSecMedian: med(flights) };
  });
  console.log(material, gun, 'below', below, 'saved', out);
  console.log(JSON.stringify(r));
} finally {
  await browser.close();
}
