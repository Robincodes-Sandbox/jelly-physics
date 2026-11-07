// Probe for pixel-game-4#247: pour molten glass on tankfield x10, record per sample every debris piece, the hot sparks,
// and every small detached cluster of real particles (from view.copy()). node probe.mjs <url> <out.json> [pour_s] [watch_s] [fire]
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const [url, out, pourArg = '25', watchArg = '40', fire = ''] = process.argv.slice(2);
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
const ready = (page) => page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpGuns, null, { timeout: 30000 });
const series = [];
try {
  const page = await browser.newPage({ viewport: { width: 1512, height: 949 }, ignoreHTTPSErrors: true });
  page.on('console', (m) => { if (m.type() === 'error') console.log('console:', m.text().slice(0, 200)); });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await ready(page);
  await page.waitForTimeout(2000);
  if (process.env.HIGH === '1') { await page.keyboard.press('KeyG'); await page.keyboard.press('Enter'); await page.waitForTimeout(1500); await ready(page); await page.waitForTimeout(1500); }
  await page.evaluate(() => { const b = document.getElementById('brush'); b.value = b.max ? Math.min(Number(b.max), 48) : 48; b.dispatchEvent(new Event('input', { bubbles: true })); });
  await page.evaluate(() => { globalThis.jpDebrisTrace = { rec: [], occs: [], sparks: [] }; });
  const box = await canvas.boundingBox();
  const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
  await page.locator('#palette button', { hasText: /molten glass/i }).first().click();
  const sample = () => page.evaluate(() => {
    const g = globalThis.jpGuns, v = g.view, F = g.field;
    v.sense();
    const c = v.copy(), w = g.w, ht = g.ht;
    const grid = new Int32Array(w * ht).fill(-1);
    const n = c.length / 5;
    const cnt = new Uint16Array(w * ht);
    for (let i = 0; i < n; i++) {
      const x = Math.floor(c[i * 5]), y = Math.floor(c[i * 5 + 1]);
      if (x >= 0 && y >= 0 && x < w && y < ht) cnt[y * w + x]++;
    }
    // connected components of occupied pixels (8-neighbour); report the small ones
    const comps = [];
    const stack = [];
    let label = 0;
    for (let s = 0; s < w * ht; s++) {
      if (!cnt[s] || grid[s] >= 0) continue;
      let size = 0, parts = 0, sx = 0, sy = 0, big = false;
      stack.push(s); grid[s] = label;
      while (stack.length) {
        const q = stack.pop(); size++; parts += cnt[q]; sx += (q % w) * cnt[q]; sy += Math.floor(q / w) * cnt[q];
        if (size > 400) big = true;
        const qx = q % w, qy = Math.floor(q / w);
        for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
          const xx = qx + dx, yy = qy + dy;
          if (xx < 0 || yy < 0 || xx >= w || yy >= ht) continue;
          const r = yy * w + xx;
          if (cnt[r] && grid[r] < 0) { grid[r] = label; stack.push(r); }
        }
      }
      if (!big && size <= 400) comps.push({ label, size, parts, cx: sx / parts, cy: sy / parts });
      label++;
    }
    // per small comp: mean velocity and material
    for (const k of comps) { k.vx = 0; k.vy = 0; k.mat = 0; }
    const byLabel = new Map(comps.map((k) => [k.label, k]));
    for (let i = 0; i < n; i++) {
      const x = Math.floor(c[i * 5]), y = Math.floor(c[i * 5 + 1]);
      if (x < 0 || y < 0 || x >= w || y >= ht) continue;
      const k = byLabel.get(grid[y * w + x]);
      if (k) { k.vx += c[i * 5 + 2] / k.parts; k.vy += c[i * 5 + 3] / k.parts; k.mat = c[i * 5 + 4]; }
    }
    // the surface per column: the highest pixel of a big component
    const surf = new Int32Array(w).fill(-1);
    const small = new Set(comps.map((k) => k.label));
    for (let y = 0; y < ht; y++) for (let x = 0; x < w; x++) { const l = grid[y * w + x]; if (l >= 0 && !small.has(l)) surf[x] = y; }
    const above = comps.filter((k) => k.cy > surf[Math.round(k.cx)] + 4 && k.parts < 400).map((k) => ({ ...k, surf: surf[Math.round(k.cx)] }));
    const frags = g.debris.frags.map((f) => ({ id: f.id, x: +f.x.toFixed(2), y: +f.y.toFixed(2), vx: +f.vx.toFixed(1), vy: +f.vy.toFixed(1), mat: f.mat, d: f.d, hot: f.hot, chunk: f.chunk, drop: f.drop, wet: f.wet, phi: +f.phi.toFixed(2), down: f.down, clock: f.clock, t: f.t, age: +f.age.toFixed(2), flight: +f.flight.toFixed(2), wetAt: +f.wetAt.toFixed(2), code: F.code(f.x, f.y), codeBelow: F.code(f.x, f.y - 1), drawn: !f.hidden && f.seeded }));
    const hot = g.hot.list.map((s) => ({ id: s.id, x: s.x, y: s.y, T: s.T, down: s.down }));
    // #247 run 4: every particle over 10 m/s or with fewer than 3 others in its 3 by 3 pixels, with its velocity, its
    // neighbour count and its own pixel's count (the cell's mass in particles), capped at 400 a sample.
    const fast = [];
    for (let i = 0; i < n && fast.length < 400; i++) {
      const x = Math.floor(c[i * 5]), y = Math.floor(c[i * 5 + 1]);
      if (x < 0 || y < 0 || x >= w || y >= ht) continue;
      let nb = -1;
      for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) { const xx = x + dx, yy = y + dy; if (xx >= 0 && yy >= 0 && xx < w && yy < ht) nb += cnt[yy * w + xx]; }
      const vx = c[i * 5 + 2], vy = c[i * 5 + 3], sp = Math.hypot(vx, vy);
      if (sp > 10 || nb < 3) fast.push([+c[i * 5].toFixed(2), +c[i * 5 + 1].toFixed(2), +vx.toFixed(2), +vy.toFixed(2), c[i * 5 + 4], nb, cnt[y * w + x], surf[x]]);
    }
    // Exact duplicates: particles sharing x, y, vx and vy to the bit. Per group of more than one, its size, its
    // position and velocity, the material and the lowest and highest index and how many runs of consecutive indices.
    const groups = new Map();
    for (let i = 0; i < n; i++) {
      const key = c[i * 5] + ',' + c[i * 5 + 1] + ',' + c[i * 5 + 2] + ',' + c[i * 5 + 3];
      const g0 = groups.get(key);
      if (g0) { g0.n++; if (i !== g0.last + 1) g0.runs++; g0.last = i; } else groups.set(key, { n: 1, first: i, last: i, runs: 1, i });
    }
    const dups = [...groups.values()].filter((g0) => g0.n > 1).sort((a, b) => b.n - a.n);
    const dup = { groups: dups.length, parts: dups.reduce((a, g0) => a + g0.n, 0), top: dups.slice(0, 6).map((g0) => [g0.n, +c[g0.i * 5].toFixed(2), +c[g0.i * 5 + 1].toFixed(2), +c[g0.i * 5 + 2].toFixed(2), +c[g0.i * 5 + 3].toFixed(2), c[g0.i * 5 + 4], g0.first, g0.last, g0.runs]) };
    return { dup, fast, t: performance.now(), paused: document.getElementById('pause').dataset.icon, status: document.getElementById('status').textContent.slice(0, 80), brush: document.getElementById('brush').value, copyTick: v.copy_tick(), parts: n, w, ht, busy: g.busy(), frags, hot, sparks: g.sparks.length, dust: g.dust.length, above, nparts: v.particles ? v.particles() : -1, surfMax: Math.max(...surf), objects: v.objects ? v.objects().length : -1, out: { ...g.debris.out } };
  });
  const pour = Number(pourArg) * 1000, watch = Number(watchArg) * 1000;
  const t0 = Date.now();
  await page.mouse.move(...at(0.55, 0.3));
  await page.mouse.down();
  let k = 0;
  while (Date.now() - t0 < pour) {
    const u = (Date.now() - t0) / pour;
    await page.mouse.move(...at(0.3 + 0.6 * u, 0.3 + 0.05 * Math.sin(u * 12)));
    if (k++ % 4 === 0) series.push({ phase: 'pour', ...(await sample()) });
    await page.waitForTimeout(100);
  }
  await page.mouse.up();
  if (fire) {
    await page.keyboard.press('KeyX');
    await page.mouse.move(...at(0.7, 0.6));
    for (let i = 0; i < 6; i++) { await page.mouse.down(); await page.waitForTimeout(300); await page.mouse.up(); await page.waitForTimeout(300); }
  }
  const t1 = Date.now();
  while (Date.now() - t1 < watch) {
    series.push({ phase: 'watch', ...(await sample()) });
    await page.waitForTimeout(400);
  }
  const trace = await page.evaluate(() => globalThis.jpDebrisTrace.rec.filter((r) => typeof r[1] === 'string' && r[1] !== 'wet' && r[1] !== 'flying' && r[1] !== 'landed'));
  await page.screenshot({ path: out.replace(/\.json$/, '.png') });
  writeFileSync(out, JSON.stringify({ series, trace }));
  console.log('samples', series.length, 'trace events', trace.length);
} finally {
  await browser.close();
}
