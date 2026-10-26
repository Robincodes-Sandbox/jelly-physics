// The game harness (pixel-game-4#9): the blast demo in headless Chromium on Metal under `?fixed&seed=1`, each scenario
// an input plan run inside the page (public/demo/drive.js) while the recorder (record.js) samples every tick. The
// measures (tools/game/scenarios.mjs) are judged against data/game-bands.toml; series, CSVs, results and a filmstrip
// go to public/harness/data/ for https://pixel-game-4.projects.localhost/harness/, a line per scenario to
// tests/history/game.jsonl. Non-zero on a WRONG not listed as known, a page error, or an aborted scenario.
// node tools/game-check.mjs [scenario ...] [--url u] [--no-frames]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync, appendFileSync, readFileSync, existsSync } from 'node:fs';
import { execSync } from 'node:child_process';
import { SCENARIOS } from './game/scenarios.mjs';
import { loadBands, judge } from './game/judge.mjs';
import * as m from './game/measure.mjs';

const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args.splice(i, 2)[1] : d; };
const url = opt('--url', 'https://pixel-game-4.projects.localhost/demo/');
const frames = !args.includes('--no-frames');
const names = args.filter((a) => !a.startsWith('--'));
for (const n of names) if (!SCENARIOS[n]) { console.log(`no scenario ${n}: ${Object.keys(SCENARIOS).join(' ')}`); process.exit(2); }
const run = names.length ? names : Object.keys(SCENARIOS);
const root = new URL('..', import.meta.url).pathname;
const out = `${root}public/harness/data`;
mkdirSync(out, { recursive: true });
const bands = loadBands(`${root}data/game-bands.toml`);
const commit = (() => { try { return execSync('git rev-parse --short HEAD', { cwd: root }).toString().trim() + (execSync('git status --porcelain -- public/demo crates', { cwd: root }).toString().trim() ? '-dirty' : ''); } catch { return '?'; } })();

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 60000 * (2 + run.length)).unref();

const fmt = (v) => (v === null || v === undefined ? '-' : typeof v === 'number' ? (Math.abs(v) >= 100 || Number.isInteger(v) ? String(Math.round(v * 10) / 10) : v.toPrecision(3)) : String(v));
const csv = (d) => {
  const cols = Object.keys(d.channels);
  const rows = [cols.join(',')];
  for (let i = 0; i < d.channels.tick.length; i++) rows.push(cols.map((c) => d.channels[c][i] ?? '').join(','));
  return rows.join('\n') + '\n';
};

const results = [];
let failed = false;
for (const name of run) {
  const sc = SCENARIOS[name];
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (msg) => { if (msg.type() === 'error') errors.push(msg.text()); });
  const t0 = Date.now();
  let d = null, state = 'error', why = '';
  const strip = [];
  try {
    await page.goto(`${url}?fixed&seed=1`, { waitUntil: 'commit' });
    await page.waitForFunction(() => globalThis.demo || document.getElementById('why')?.textContent, null, { timeout: 30000 });
    const nope = await page.evaluate(() => document.getElementById('why')?.textContent);
    if (nope) throw new Error(nope);
    await page.evaluate((plan) => { globalThis.__run = globalThis.demo.play(plan).then((r) => { globalThis.__dump = r; }); }, sc.plan);
    // The plan pauses at its `shot` steps; each is a picture of the focus, then the run goes on.
    const focus = await page.evaluate(([t, w, h]) => {
      const d = globalThis.demo, [x, y] = d.drive.target(...[t].flat()), c = document.getElementById('view').getBoundingClientRect(), s = c.width / d.W;
      return { x: c.left + (x - w / 2) * s, y: c.top + (d.H - y - h / 2) * s, width: w * s, height: h * s };
    }, sc.focus);
    for (;;) {
      await page.waitForFunction(() => globalThis.demo.drive.state !== 'run', null, { timeout: 60000 });
      state = await page.evaluate(() => globalThis.demo.drive.state);
      if (state !== 'shot') break;
      const label = await page.evaluate(() => globalThis.demo.drive.label);
      await page.waitForTimeout(50);
      if (frames) {
        const file = `${name}-${strip.length}-${label}.jpg`;
        await page.screenshot({ path: `${out}/${file}`, clip: focus, type: 'jpeg', quality: 80 });
        strip.push({ label, file });
      }
      await page.evaluate(() => globalThis.demo.drive.resume());
    }
    why = await page.evaluate(() => globalThis.demo.drive.why);
    await page.waitForFunction(() => globalThis.__dump, null, { timeout: 10000 });
    d = await page.evaluate(() => globalThis.__dump);
  } catch (e) {
    why = e.message.split('\n')[0];
  }
  await page.close();
  const secs = (Date.now() - t0) / 1000;
  let measures = {}, judged;
  if (d) {
    try { measures = { ...sc.measure(d), ...m.guard(d) }; } catch (e) { why ||= `measure: ${e.message}`; state = 'error'; }
  }
  const aborted = state === 'done' ? '' : (why || state);
  judged = judge(name, d ?? { joints: [], feet: [], channels: {} }, measures, bands, aborted);
  for (const e of errors) judged.rows.unshift({ name: 'page error', value: null, unit: '', why: e, verdict: 'WRONG', known: '' });
  if (errors.length) { judged.verdict = 'WRONG'; judged.unlisted = true; }
  if (judged.unlisted) failed = true;

  console.log(`\n${name.padEnd(13)} ${judged.verdict.padEnd(6)} ${d ? d.channels.tick.length : 0} ticks in ${secs.toFixed(1)} s${aborted ? `  ${aborted}` : ''}`);
  for (const r of judged.rows) {
    const band = r.low === null || r.low === undefined ? '' : `[${fmt(r.low)}, ${fmt(r.high)}]`;
    console.log(`  ${r.verdict.padEnd(6)} ${r.name.padEnd(22)} ${fmt(r.value).padStart(9)} ${(r.unit ?? '').padEnd(6)} ${band.padEnd(16)} ${r.known ? r.known : ''}${r.verdict === 'absent' ? `needs ${r.needs}` : ''}${r.name === 'guard' || r.name === 'page error' ? r.why : ''}`);
  }

  const plots = d ? sc.plots(d).filter(Boolean) : [];
  if (d) {
    writeFileSync(`${out}/${name}.csv`, csv(d));
    const { snaps, ...series } = d;
    writeFileSync(`${out}/${name}.json`, JSON.stringify({ ...series, snapTicks: Object.fromEntries(Object.entries(snaps).map(([k, v]) => [k, v.tick])) }));
  }
  const row = { name, about: sc.about, verdict: judged.verdict, ticks: d ? d.channels.tick.length : 0, wall_s: secs, aborted, rows: judged.rows, plots, strip, crater: measures._crater ?? null, speeds: measures._speeds ? [...measures._speeds].sort((a, b) => a - b) : null };
  results.push(row);
  const values = Object.fromEntries(judged.rows.filter((r) => r.value !== null && r.value !== undefined).map((r) => [r.name, r.value]));
  appendFileSync(`${root}tests/history/game.jsonl`, JSON.stringify({ time: new Date().toISOString(), commit, scenario: name, verdict: judged.verdict, values }) + '\n');
}
await browser.close();

// Merge with the scenarios not run this time, so the page keeps the whole set.
const file = `${out}/results.json`;
const prev = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')).scenarios ?? [] : [];
const merged = Object.keys(SCENARIOS).map((n) => results.find((r) => r.name === n) ?? prev.find((r) => r.name === n)).filter(Boolean);
const verdict = merged.some((r) => r.verdict === 'WRONG') ? 'WRONG' : 'ok';
writeFileSync(file, JSON.stringify({ time: new Date().toISOString(), commit, verdict, bands: 'data/game-bands.toml', scenarios: merged }));
console.log(`\n${verdict}  ${merged.filter((r) => r.verdict === 'WRONG').map((r) => r.name).join(' ')}  https://pixel-game-4.projects.localhost/harness/`);
process.exit(failed ? 1 : 0);
