// The platforms start's films (pixel-game-4#224): loads ?start=platforms, does one scenario to the layout's ground,
// takes the canvas at 10 Hz and samples the hold's ledger (`GpuView::hold_ledger`), the particles, the bodies and the
// frame interval with every frame, then writes <out>/<scenario>.mp4 (needs ffmpeg), <scenario>.csv and a summary.
//   edge    the rpg straight down onto the concrete platform's end, beyond its outer anchor: the end drops.
//   bridge  a launcher grenade straight down onto the brick bridge between its piers (both halves stay), then a
//           second nearer the east pier (the span between the two craters drops).
//   sand    the eraser through the rock under the sand-on-rock platform's east end: the rock beyond falls and the
//           packed sand on it pours off as sand.
// node tools/platforms-film.mjs <url> <scenario> <out dir> [seconds=8]
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, rmSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, scenario, out, secsArg = '8'] = process.argv.slice(2);
if (!url || !scenario || !out) { console.log('node tools/platforms-film.mjs <url> <edge|bridge|sand> <out dir> [seconds]'); process.exit(2); }
const SAMPLE_HZ = 10;
// data/layouts/platforms.toml is 60 m across the sandbox's 400 px inside its 4 px wall (jp_scene::layout::lay).
const PX_PER_M = 400 / 60, WALL = 4;
// Each edge on a whole 2 px cell of the GPU's terrain, as the layout lays it.
const px = (m) => Math.round(m * PX_PER_M / 2) * 2 + WALL;
const frames = `${out}/${scenario}-frames`;
rmSync(frames, { recursive: true, force: true });
mkdirSync(frames, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let failed = false;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url.includes('start=') ? url : `${url}${url.includes('?') ? '&' : '?'}start=platforms`);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view()?.hold_ledger, null, { timeout: 30000 });
  // Frame intervals from the page's own clock.
  await page.evaluate(() => {
    globalThis.jpFrames = [];
    let last = performance.now();
    const f = (t) => { globalThis.jpFrames.push(t - last); last = t; requestAnimationFrame(f); };
    requestAnimationFrame(f);
  });
  // The weapons tool keeps the game stepping; the pointer stays off the canvas, so nothing is fired by it.
  await page.mouse.move(2, 2);
  await page.keyboard.press('KeyX');
  await page.waitForTimeout(1500);
  // When, s, and the call on the view with its world pixels: a round fired straight down from 6 px over a platform's
  // top (`fire`, its gun by name), or the eraser.
  const down = -Math.PI / 2;
  const acts = {
    edge: [[0.5, 'fire', 'rpg', px(30.5), px(18.2) + 6, down]],
    bridge: [[0.5, 'fire', 'launcher', px(28.5), px(26.5) + 6, down], [4.0, 'fire', 'launcher', px(33.5), px(26.5) + 6, down]],
    sand: [[0.5, 'erase', px(44.4), px(11.0), px(44.4) + 2, px(12.5)]],
  }[scenario];
  if (!acts) throw new Error(`no scenario ${scenario}`);
  const rows = [];
  const t0 = Date.now();
  let k = 0, done = 0;
  const total = Number(secsArg);
  while ((Date.now() - t0) / 1000 < total) {
    const t = (Date.now() - t0) / 1000;
    while (done < acts.length && t >= acts[done][0]) {
      await page.evaluate(([fn, ...a]) => {
        const v = globalThis.jpDebug.view();
        if (fn === 'fire') a[0] = JSON.parse(v.guns()).findIndex((g) => g.name === a[0]);
        const r = v[fn](...a);
        // The page steps the guns only while a host is driven, a mount is busy or something flies (viewer.js
        // gpuFrame); a shot fired here straight at the view counts as flying until the guns' own step reads it back.
        if (fn === 'fire' && globalThis.jpGuns) globalThis.jpGuns.inFlight = Math.max(globalThis.jpGuns.inFlight, 1);
        return r;
      }, acts[done].slice(1));
      done++;
    }
    const s = await page.evaluate(() => {
      const v = globalThis.jpDebug.view(), f = globalThis.jpFrames.splice(0);
      f.sort((a, b) => a - b);
      return { ledger: v.hold_ledger(), particles: v.particles(), ticks: v.ticks(), frame_ms: f.length ? f[f.length >> 1] : 0, frame_max_ms: f.length ? f[f.length - 1] : 0, frames: f.length, notice: document.getElementById('status').textContent.slice(0, 80) };
    });
    rows.push({ t, ...s });
    await canvas.screenshot({ path: `${frames}/${String(k++).padStart(4, '0')}.png` });
    const wait = (k / SAMPLE_HZ) * 1000 - (Date.now() - t0);
    if (wait > 0) await page.waitForTimeout(wait);
  }
  const elapsed = (Date.now() - t0) / 1000;
  const cols = ['detaches', 'bodies_made', 'fell_px', 'body_px', 'fell_kg', 'body_kg', 'grains', 'grains_ground_kg', 'grains_refused', 'searched_px', 'undecided', 'bodies_alive', 'bodies_alive_kg', 'bodies_all'];
  const csv = [['t_s', 'ticks', 'particles', 'frame_ms_median', 'frame_ms_max', 'frames', ...cols].join(',')];
  for (const r of rows) csv.push([r.t.toFixed(2), r.ticks, r.particles, r.frame_ms.toFixed(2), r.frame_max_ms.toFixed(2), r.frames, ...r.ledger.map((v) => +v.toFixed(9))].join(','));
  writeFileSync(`${out}/${scenario}.csv`, csv.join('\n') + '\n');
  const last = rows[rows.length - 1].ledger;
  const L = Object.fromEntries(cols.map((c, i) => [c, last[i]]));
  // The ledger: what fell as ground is what went into bodies plus the grains placed and refused, at their ground's
  // density; the bodies keep their mass while they fall.
  const aliveKg = rows.map((r) => r.ledger[12]).filter((v) => v > 0);
  const fm = rows.map((r) => r.frame_ms).filter((v) => v > 0).sort((a, b) => a - b);
  const summary = {
    scenario, samples: rows.length, sample_hz: +(rows.length / elapsed).toFixed(2), ...L,
    fell_minus_body_kg: L.fell_kg - L.body_kg,
    bodies_alive_kg_min: aliveKg.length ? Math.min(...aliveKg) : 0, bodies_alive_kg_max: aliveKg.length ? Math.max(...aliveKg) : 0,
    frame_ms_median: fm[fm.length >> 1], frame_ms_p10: fm[Math.floor(fm.length * 0.1)], frame_ms_p90: fm[Math.floor(fm.length * 0.9)],
    notice: rows[rows.length - 1].notice,
  };
  writeFileSync(`${out}/${scenario}.txt`, JSON.stringify(summary, null, 2) + '\n');
  console.log(JSON.stringify(summary));
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(+(rows.length / elapsed).toFixed(3)), '-i', `${frames}/%04d.png`,
    '-vf', 'scale=trunc(iw/2)*2:trunc(ih/2)*2', '-pix_fmt', 'yuv420p', '-c:v', 'libx264', '-crf', '20', `${out}/${scenario}.mp4`]);
  rmSync(frames, { recursive: true, force: true });
} catch (e) {
  console.log(`failed: ${e.message}`);
  failed = true;
} finally {
  await browser.close();
}
process.exit(failed ? 1 : 0);
