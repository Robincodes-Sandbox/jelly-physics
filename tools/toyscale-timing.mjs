// The toy scale's clock (pixel-game-4#251, ADR 0107): a 12 by 12 px sand block let go 100 px above a concrete floor,
// at each world scale given, in headless Chromium on WebGPU. Per scale: sim seconds and wall seconds from release to
// the impact (the frame the block's top speed stops rising), the free-fall prediction sqrt(2 h / g), frames a second,
// and substeps per tick over the fall. Runs each scale `runs` times; the GPU is shared, so the table is medians with
// the spread. node tools/toyscale-timing.mjs [base url] [runs] [scale ...]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const base = args[0] ?? 'https://pixel-game-4.projects.localhost/b/toyscale/';
const runs = Number(args[1] ?? 3);
const scales = args.length > 2 ? args.slice(2).map(Number) : [10, 2.5, 0.625];
const G = 9.81, DROP_PX = 100, PLAY_M = 0.015;
const med = (a) => { const s = [...a].sort((x, y) => x - y); return s[s.length >> 1]; };

const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
const out = [];
for (const k of scales) {
  const rows = [];
  for (let r = 0; r < runs; r++) {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
    await page.goto(`${base}?scale=${k}`);
    await page.waitForFunction(() => globalThis.jpGuns && document.getElementById('status')?.textContent.includes('webgpu'), null, { timeout: 60000 });
    await page.waitForTimeout(1500);
    const row = await page.evaluate(async ({ DROP_PX }) => {
      const g = globalThis.jpGuns, v = g.view;
      const mats = JSON.parse(v.materials());
      const sand = mats.find((m) => m.name === 'sand'), floor = mats.find((m) => m.name === 'concrete') ?? mats.find((m) => m.family === 'solid');
      const x = g.x0 + (g.w >> 1), y = g.y0 + 20;
      v.paint(floor.id, x - 20, y - 6, x + 20, y);
      v.paint(sand.id, x - 6, y + DROP_PX, x + 6, y + DROP_PX + 12);
      const t0 = performance.now(), k0 = v.ticks();
      let peak = 0, hit = null, frames = 0, subs = [];
      await new Promise((done) => {
        const f = () => {
          frames++;
          const s = v.vmax();
          subs.push(v.substeps());
          if (s > peak) peak = s;
          else if (hit === null && peak > 0.5 && s < 0.8 * peak) hit = { wall: (performance.now() - t0) / 1000, ticks: v.ticks() - k0, peak };
          if (performance.now() - t0 > 12000 || (hit && performance.now() - t0 > hit.wall * 1000 + 500)) done();
          else requestAnimationFrame(f);
        };
        requestAnimationFrame(f);
      });
      const wall = (performance.now() - t0) / 1000;
      return { hit, fps: frames / wall, substeps: subs.reduce((a, b) => a + b, 0) / subs.length };
    }, { DROP_PX });
    await page.close();
    if (row.hit) rows.push(row);
  }
  const h = DROP_PX * PLAY_M * k;
  const sim = rows.map((r) => r.hit.ticks / 60), wall = rows.map((r) => r.hit.wall);
  out.push({ scale: k, pixel_cm: +(PLAY_M * k * 100).toFixed(3), runs: rows.length, predicted_s: +Math.sqrt(2 * h / G).toFixed(3),
    sim_s: +med(sim).toFixed(3), sim_spread: [+Math.min(...sim).toFixed(3), +Math.max(...sim).toFixed(3)],
    wall_s: +med(wall).toFixed(3), wall_spread: [+Math.min(...wall).toFixed(3), +Math.max(...wall).toFixed(3)],
    fps: +med(rows.map((r) => r.fps)).toFixed(1), substeps: +med(rows.map((r) => r.substeps)).toFixed(2), peak_m_s: +med(rows.map((r) => r.hit.peak)).toFixed(2) });
  console.log(JSON.stringify(out[out.length - 1]));
}
await browser.close();
console.log(JSON.stringify(out));
