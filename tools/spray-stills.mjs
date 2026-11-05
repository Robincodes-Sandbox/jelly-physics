// #179: the same gravel hose against the right wall, before/after. HIGH=1 selects high with a12cm nozzle.
// Images2Hz, persisted series10Hz; frame intervals are reduced online to a histogram, never retained as a film.
// node tools/spray-stills.mjs <url> <out_dir>
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const [url, out] = process.argv.slice(2);
if (!url || !out) throw new Error('spray-stills.mjs url out_dir');
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error' || /While validating|\[Invalid /.test(m.text())) errors.push(m.text()); });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  const ready = () => page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await ready();
  if (process.env.HIGH === '1') {
    await page.keyboard.press('KeyG'); await page.keyboard.press('Enter');
    await page.waitForTimeout(1500); await ready();
  }
  await page.waitForTimeout(1500);
  await page.locator('#palette button', { hasText: /^gravel$/ }).first().click();
  await page.locator('#size').focus();
  await page.keyboard.press('Home');
  for (let i = 0; i < (process.env.HIGH === '1' ? 6 : 4); i++) await page.keyboard.press('ArrowRight');
  await page.evaluate(() => document.activeElement?.blur());
  for (let i = 0; i < 6; i++) await page.keyboard.press('ArrowLeft');
  for (let i = 0; i < 17; i++) await page.keyboard.press('ArrowUp');
  const settings = await page.evaluate(() => jpDebug.pad());
  if (Math.abs(settings.aim - Math.PI / 2) > 0.01 || settings.level !== 1) throw new Error(`hose setup ${JSON.stringify(settings)}`);
  const before = await page.locator('#status').textContent();
  const box = await canvas.boundingBox();
  await page.mouse.move(box.x + box.width * 0.35, box.y + box.height * 0.35);
  await page.evaluate(() => {
    const p = globalThis.sprayPerf = { on: true, n: 0, sum: 0, max: 0, hist: new Array(256).fill(0), samples: [] };
    let last = performance.now();
    const start = last;
    const sample = (now) => {
      if (!p.on) return;
      const d = now - last; last = now;
      p.n++; p.sum += d; p.max = Math.max(p.max, d); p.hist[Math.min(255, Math.floor(d))]++;
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
    p.timer = setInterval(() => p.samples.push({ wall_s: (performance.now() - start) / 1000, sim_s: jpDebug.view().seconds(), substeps: jpDebug.view().substeps(), label: document.getElementById('label').textContent, status: document.getElementById('status').textContent }), 100);
  });
  await page.mouse.down();
  const captureStart = Date.now();
  for (let i = 0; i < 8; i++) {
    await page.waitForTimeout(Math.max(0, captureStart + (i + 1) * 500 - Date.now()));
    if (i === 5) await page.mouse.up();
    await canvas.screenshot({ path: join(out, `${String(i).padStart(2, '0')}.png`) });
  }
  await page.mouse.up();
  const result = await page.evaluate(async () => {
    const p = sprayPerf; p.on = false; clearInterval(p.timer); delete p.timer;
    return { ...p, status: document.getElementById('status').textContent, build: await fetch('viewer/build.txt').then((r) => r.text()) };
  });
  const mean = result.sum / result.n;
  let counted = 0, p95 = 0;
  for (let i = 0; i < result.hist.length; i++) { counted += result.hist[i]; if (counted >= 0.95 * result.n) { p95 = i + 1; break; } }
  writeFileSync(join(out, 'measure.json'), JSON.stringify({ url, high: process.env.HIGH === '1', settings, before, mean_ms: mean, max_ms: result.max, p95_ms_upper: p95, ...result, errors }, null, 2));
  console.log(`${url}: mean${mean.toFixed(2)}ms max${result.max.toFixed(2)}ms p95<${p95}ms; ${result.status}`);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', '2', '-i', join(out, '%02d.png'), '-vf', 'scale=612:-2,tile=4x2', '-frames:v', '1', join(out, 'strip.png')]);
  if (errors.length || /not webgpu|runaway|paused/i.test(result.status) || !result.samples.some((s) => s.sim_s > 1)) throw new Error(`viewer/guard ${JSON.stringify(errors)}`);
} finally { await browser.close(); }
