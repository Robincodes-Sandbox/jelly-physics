// Recording only: native Rust flies the round and owns all decisions. Invoke through guns-probe so gpuwait sees it:
// node tools/guns-probe.mjs <url> rock launcher 10 1 objects <out-dir>
// HIGH=1 selects high quality. Three fresh pages record one seed each, with fixed tick and wall-time limits.
// START=<name> loads one of starts.js's setups first (e.g. START='oil on water', #207); material `none` paints no slope.
// SEEDS=2 or SEEDS=1,3 records only those seeds; TRACE=1 adds each tick's GpuView::body_trace (bodies and ADR 0042 pushes).
import { createRequire } from 'node:module';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
import { mountAt } from './mounted.mjs';

const QUIET_TICKS = 90, FLIGHT_TICKS = 360, DEADLINE_MS = 60000;
const SHOTS = [1, 6, 15, 30, 60, 90, 120, 180, 240, 360];
const stats = (a) => {
  if (!a.length) return null;
  const sorted = [...a].sort((x, y) => x - y);
  return { n: a.length, mean_ms: a.reduce((s, v) => s + v, 0) / a.length,
    p95_ms: sorted[Math.floor((sorted.length - 1) * 0.95)], max_ms: sorted.at(-1) };
};

export async function recordObjects({ url, material, gun, below, out }) {
  if (!Number.isFinite(below) || Math.abs(below) > 90) throw new Error('aim must be finite and within 90 degrees');
  const settings = await readFile(new URL('../data/settings.toml', import.meta.url), 'utf8');
  const cap = Number(settings.match(/^max_substeps\s*=\s*(\d+)/m)?.[1]);
  if (!(cap > 0)) throw new Error('missing substep cap');
  await mkdir(out, { recursive: true });
  const browser = await chromium.launch({ channel: 'chromium', args: [
    '--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal',
  ] });
  try {
    for (const seed of (process.env.SEEDS ?? '1,2,3').split(',').map(Number)) {
      const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
      const errors = [];
      page.on('pageerror', (e) => errors.push(e.message));
      try {
        if (process.env.START) await page.addInitScript((s) => sessionStorage.setItem('jp-start', s), process.env.START);
        await page.goto(url, { timeout: DEADLINE_MS });
        await page.waitForFunction(() => globalThis.jpGuns && document.getElementById('status').textContent.includes('webgpu'), null, { timeout: DEADLINE_MS });
        if (process.env.HIGH === '1') {
          const width = await page.evaluate(() => globalThis.jpGuns.w);
          await page.keyboard.press('KeyG');
          await page.keyboard.press('Enter');
          await page.waitForFunction((width) => globalThis.jpGuns.w === width * 2 && document.getElementById('status').textContent.includes('webgpu'), width, { timeout: DEADLINE_MS });
        }
        await page.keyboard.press('KeyX');
        const setup = await page.evaluate(({ material, seed, quiet, flight, cap, gun, trace }) => {
          const g = globalThis.jpGuns, v = g.view;
          const m = material === 'none' ? null : JSON.parse(v.materials()).find((r) => r.name === material);
          if (material !== 'none' && (!m || m.family !== 'solid')) throw new Error('recording slope needs a registered solid material');
          v.game_seed(seed);
          // One continuous descending slope, with a level run-out. Sizes scale with the world's pixel density.
          for (let x = 0; m && x < g.w; x++) {
            const y = Math.round(Math.max(g.ht * 0.12, g.ht * 0.35 - Math.max(0, x - g.w * 0.2) / 8));
            v.paint(m.id, g.x0 + x, g.y0, g.x0 + x + 1, g.y0 + y);
          }
          const r = globalThis.__objectsRecord = { version: 1, seed, rows: [], quiet: [], active: [], frame: [],
            quietTick: v.ticks(), start: null, stop: false, failure: null, lastFrame: null, snapshots: [], trace };
          const fly = g.fly.bind(g);
          g.fly = () => {
            const t0 = performance.now();
            fly();
            const ms = performance.now() - t0;
            if (r.stop) return;
            if (r.start === null) { if (r.quiet.length < quiet) r.quiet.push(ms); return; }
            const snapshot = JSON.parse(v.objects());
            if (snapshot.version !== 1) throw new Error('object record version');
            const { shapes, ...account } = snapshot;
            const values = snapshot.rows.flatMap((p) => [...p.at_px, ...p.velocity_m_s, p.angle_rad, p.spin_rad_s, p.filler_k, p.age_s, p.fuse_s]);
            const source = BigInt(snapshot.source_units), owned = BigInt(snapshot.owned_units);
            const substeps = v.substeps(), matter = v.vmax(), body = v.body_speed();
            if (!values.every(Number.isFinite) || !Number.isFinite(matter + body)) r.failure = 'non-finite telemetry';
            if (source !== owned) r.failure = 'munition mass changed';
            if (substeps >= cap) r.failure = 'substep cap';
            if (snapshot.rows.some((p) => p.sweep_exhausted > 0 || p.film_exhausted > 0) || snapshot.refused > 0) r.failure = 'object capacity/sweep/film limit';
            if (r.failure) { r.stop = true; return; }
            r.active.push(ms);
            r.rows.push({ game_tick: r.rows.length + 1, matter_tick: v.ticks(), copied_tick: v.copy_tick(), substeps, matter_m_s: matter, body_m_s: body, ...account, ...(r.trace ? { trace: v.body_trace() } : {}) });
            if (r.rows.length === 1) r.snapshots = shapes;
            if (r.rows.length >= flight) r.stop = true;
          };
          const frame = (time) => {
            if (r.stop) return;
            if (r.lastFrame !== null && r.frame.length < 1024) r.frame.push({ active: r.start !== null, ms: time - r.lastFrame });
            r.lastFrame = time;
            requestAnimationFrame(frame);
          };
          requestAnimationFrame(frame);
          return { w: g.w, h: g.ht, x0: g.x0, y0: g.y0, material, gun, quietTick: r.quietTick };
        }, { material, seed, quiet: QUIET_TICKS, flight: FLIGHT_TICKS, cap, gun, trace: process.env.TRACE === '1' });
        const healthy = async (ticks, quiet = false) => {
          await page.waitForFunction(({ ticks, quiet }) => {
            const r = globalThis.__objectsRecord;
            const notice = document.getElementById('notice').textContent;
            if (notice || globalThis.jpDebug.pad().paused || r.failure) throw new Error(r.failure || notice || 'page paused');
            return quiet ? r.quiet.length >= ticks : r.rows.length >= ticks;
          }, { ticks, quiet }, { timeout: DEADLINE_MS });
        };
        // The old cursor tool's muzzle at (0.2, 0.48) of the world, now a turret's (tools/mounted.mjs), laid `below` degrees
        // under level before the recording starts, fired through its mount. The turret lays 10 degrees down at most.
        const org = await page.evaluate(() => ({ w: globalThis.jpGuns.w, ht: globalThis.jpGuns.ht, x0: globalThis.jpGuns.x0, y0: globalThis.jpGuns.y0 }));
        const m = await mountAt(page, { x: org.x0 + org.w * 0.2, y: org.y0 + org.ht * 0.48, deg: -below, gun });
        console.log('mount', JSON.stringify({ muzzle_err_px: +m.err.toFixed(2), bore: +m.bore.toFixed(2) }));
        // The viewer ticks the weapons only while a host is driven, a mount busy or something flying, so the quiet frames
        // (nothing in flight) are counted with the turret placed, not before it; they carry the mount's own per-tick cost.
        await healthy(QUIET_TICKS, true);
        await page.evaluate(() => {
          const g = globalThis.jpGuns, r = globalThis.__objectsRecord;
          r.start = g.view.ticks();
          globalThis.jpControl.trigger('key', true);
          setTimeout(() => globalThis.jpControl.trigger('key', false), 40);
        });
        const films = [];
        for (const tick of SHOTS) {
          await healthy(tick);
          const image = await page.locator('#panes').screenshot({ timeout: DEADLINE_MS });
          const file = `seed-${seed}-${String(tick).padStart(3, '0')}.png`;
          await writeFile(join(out, file), image);
          films.push({ file, requested_tick: tick, captured_tick: await page.evaluate(() => globalThis.__objectsRecord.rows.length) });
        }
        await healthy(FLIGHT_TICKS);
        const result = await page.evaluate(() => {
          const r = globalThis.__objectsRecord;
          r.stop = true;
          return { ...r, status: document.getElementById('status').textContent, build: null };
        });
        result.build = await page.evaluate(async () => (await (await fetch('viewer/build.txt')).text()).trim());
        result.setup = { ...setup, below_deg: below, high: process.env.HIGH === '1', start: process.env.START ?? null, url };
        result.errors = errors;
        result.films = films;
        result.cost = { quiet_fly: stats(result.quiet), active_fly: stats(result.active),
          quiet_frame: stats(result.frame.filter((f) => !f.active).map((f) => f.ms)),
          active_frame: stats(result.frame.filter((f) => f.active).map((f) => f.ms)) };
        await writeFile(join(out, `seed-${seed}.json`), JSON.stringify(result, null, 2));
        const cells = films.map((f) => `<figure><img src="${f.file}"><figcaption>${f.file}, recorded tick ${f.captured_tick}</figcaption></figure>`).join('');
        await writeFile(join(out, `seed-${seed}.html`), `<!doctype html><meta charset="utf-8"><title>Object flight seed ${seed}</title><style>body{margin:0;background:#111;color:#ddd;font:12px monospace}figure{margin:8px}img{max-width:100%}</style>${cells}`);
        console.log(JSON.stringify({ seed, rows: result.rows.length, build: result.build, cost: result.cost, errors }));
        if (errors.length || result.failure) throw new Error(result.failure || errors.join('\n'));
      } catch (error) {
        const partial = await page.evaluate(() => globalThis.__objectsRecord ?? null).catch(() => null);
        await writeFile(join(out, `seed-${seed}-failure.json`), JSON.stringify({ error: String(error), errors, partial }, null, 2));
        throw error;
      } finally { await page.close(); }
    }
  } finally { await browser.close(); }
}
