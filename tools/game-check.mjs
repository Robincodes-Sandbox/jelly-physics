// The game harness (pixel-game-4#9): the blast demo in headless Chromium on Metal under `?fixed&seed=n`, each scenario
// an input plan run inside the page (public/demo/drive.js) while the recorder (record.js) samples every tick. The
// measures (tools/game/scenarios.mjs, blasts.mjs) are judged against data/game-bands.toml; a scenario with `seeds`
// runs once a seed and is judged on the median, its range shown beside it. Series, CSVs, results and a filmstrip go to
// public/harness/data/ for https://pixel-game-4.projects.localhost/harness/, a line per scenario to
// tests/history/game.jsonl. Non-zero on a WRONG not listed as known, a page error, or an aborted run.
// node tools/game-check.mjs [scenario ...] [--url u] [--no-frames] [--seeds n] [--audit]
// --audit photographs short windows of the picture (tools/game/audit.mjs) on the first seed and compares them with
// the data-side film; slower, for checking the harness, not for every run.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync, appendFileSync, readFileSync, existsSync } from 'node:fs';
import { execSync } from 'node:child_process';
import { SCENARIOS } from './game/scenarios.mjs';
import { loadBands, judge } from './game/judge.mjs';
import { auditPlan, auditRect, audit } from './game/audit.mjs';
import * as m from './game/measure.mjs';

const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args.splice(i, 2)[1] : d; };
const url = opt('--url', 'https://pixel-game-4.projects.localhost/demo/');
const seedsOpt = opt('--seeds', null);
const frames = !args.includes('--no-frames');
const auditing = args.includes('--audit');
const names = args.filter((a) => !a.startsWith('--'));
for (const n of names) if (!SCENARIOS[n]) { console.log(`no scenario ${n}: ${Object.keys(SCENARIOS).join(' ')}`); process.exit(2); }
const run = names.length ? names : Object.keys(SCENARIOS);
const root = new URL('..', import.meta.url).pathname;
const out = `${root}public/harness/data`;
mkdirSync(out, { recursive: true });
const bands = loadBands(`${root}data/game-bands.toml`);
const commit = (() => { try { return execSync('git rev-parse --short HEAD', { cwd: root }).toString().trim() + (execSync('git status --porcelain -- public/demo crates', { cwd: root }).toString().trim() ? '-dirty' : ''); } catch { return '?'; } })();
const seedsOf = (sc) => (seedsOpt ? Array.from({ length: +seedsOpt }, (_, i) => i + 1) : sc.seeds ?? [1]);

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const total = run.reduce((n, k) => n + seedsOf(SCENARIOS[k]).length, 0);
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 60000 * (2 + total * (auditing ? 2 : 1))).unref();

const fmt = (v) => (v === null || v === undefined ? '-' : typeof v === 'number' ? (Math.abs(v) >= 100 || Number.isInteger(v) ? String(Math.round(v * 10) / 10) : v.toPrecision(3)) : String(v));
const csv = (d) => {
  const cols = Object.keys(d.channels);
  const rows = [cols.join(',')];
  for (let i = 0; i < d.channels.tick.length; i++) rows.push(cols.map((c) => d.channels[c][i] ?? '').join(','));
  return rows.join('\n') + '\n';
};

// One run of a scenario at a seed: the dump, how it ended, the filmstrip and, when auditing, the audit's pictures.
async function once(name, sc, seed, { strip, photo }) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (msg) => { if (msg.type() === 'error') errors.push(msg.text()); });
  let d = null, state = 'error', why = '', rect = null;
  const pics = [], shots = [];
  try {
    await page.goto(`${url}?fixed&seed=${seed}`, { waitUntil: 'commit' });
    await page.waitForFunction(() => globalThis.demo || document.getElementById('why')?.textContent, null, { timeout: 30000 });
    const nope = await page.evaluate(() => document.getElementById('why')?.textContent);
    if (nope) throw new Error(nope);
    const plan = photo ? auditPlan(sc).plan : sc.plan;
    await page.evaluate((p) => { globalThis.__run = globalThis.demo.play(p).then((r) => { globalThis.__dump = r; }); }, plan);
    // The plan pauses at its `shot` steps; each is a picture of the focus, then the run goes on.
    rect = await page.evaluate(`(${auditRect})(${JSON.stringify(sc.focus)})`);
    for (;;) {
      await page.waitForFunction(() => globalThis.demo.drive.state !== 'run', null, { timeout: 60000 });
      state = await page.evaluate(() => globalThis.demo.drive.state);
      if (state !== 'shot') break;
      const { label, tick } = await page.evaluate(() => ({ label: globalThis.demo.drive.label, tick: globalThis.demo.drive.shotTick }));
      await page.waitForTimeout(label.startsWith('audit:') ? 30 : 50);
      if (label.startsWith('audit:')) shots.push({ label, tick, png: await page.screenshot({ clip: rect.clip, type: 'png' }) });
      else if (strip) {
        const file = `${name}-${pics.length}-${label}.jpg`;
        await page.screenshot({ path: `${out}/${file}`, clip: rect.clip, type: 'jpeg', quality: 80 });
        pics.push({ label, file });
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
  return { d, state, why, errors, pics, shots, rect };
}

// Several seeds' measures as one: the median of each number over the seeds that measured it (an aborted seed gives
// only the guard's), its range kept for the page. A seed that measured it as absent makes the median absent. The
// guard's measures (`worst`) take the worst seed, not the median: one seed at 140 m/s is a machine at risk.
function combine(list, worst = new Set()) {
  if (list.length === 1) return { values: list[0], range: {} };
  const values = Object.assign({}, ...[...list].reverse()), range = {};
  for (const k of Object.keys(values)) {
    if (k.startsWith('_')) continue;
    const has = list.filter((x) => k in x), v = has.map((x) => x[k]).filter((x) => typeof x === 'number' && Number.isFinite(x));
    if (!v.length) continue;
    const s = [...v].sort((a, b) => a - b);
    values[k] = worst.has(k) ? s.at(-1) : v.length < has.length ? null : s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
    range[k] = [s[0], s.at(-1), v.length];
  }
  return { values, range };
}

const results = [];
let failed = false;
for (const name of run) {
  const sc = SCENARIOS[name], seeds = seedsOf(sc);
  const t0 = Date.now();
  const runs = [];
  for (const [k, seed] of seeds.entries()) runs.push({ seed, ...(await once(name, sc, seed, { strip: frames && k === 0, photo: auditing && k === 0 })) });
  const secs = (Date.now() - t0) / 1000;
  const errors = runs.flatMap((r) => r.errors.map((e) => `seed ${r.seed}: ${e}`));
  const measured = [];
  let aborted = '';
  for (const r of runs) {
    if (r.state !== 'done') aborted ||= `seed ${r.seed}: ${r.why || r.state}`;
    if (!r.d) continue;
    try { measured.push(r.state === 'done' ? { ...sc.measure(r.d), ...m.guard(r.d) } : m.guard(r.d)); } catch (e) { aborted ||= `seed ${r.seed}: measure: ${e.message}`; }
  }
  const { values: measures, range } = measured.length ? combine(measured, new Set(bands.filter((b) => b.guard).map((b) => b.name))) : { values: {}, range: {} };
  const d = runs.find((r) => r.d)?.d;
  const judged = judge(name, d ?? { joints: [], feet: [], channels: {} }, measures, bands, aborted);
  for (const r of judged.rows) if (range[r.name]) r.range = range[r.name];
  for (const e of errors) judged.rows.unshift({ name: 'page error', value: null, unit: '', why: e, verdict: 'WRONG', known: '', guard: true });
  if (errors.length) { judged.verdict = 'WRONG'; judged.unlisted = true; }
  if (judged.unlisted) failed = true;

  const seedNote = seeds.length > 1 ? `, median of seeds ${seeds.join(' ')}` : '';
  console.log(`\n${name.padEnd(13)} ${judged.verdict.padEnd(6)} ${d ? d.channels.tick.length : 0} ticks in ${secs.toFixed(1)} s${seedNote}${aborted ? `  ${aborted}` : ''}`);
  for (const r of judged.rows) {
    const band = r.low === null || r.low === undefined ? '' : `[${fmt(r.low)}, ${fmt(r.high)}]`;
    const spread = r.range && r.range[0] !== r.range[1] ? ` ${fmt(r.range[0])}..${fmt(r.range[1])}` : '';
    console.log(`  ${r.verdict.padEnd(6)} ${(r.guard && r.name !== 'guard' ? 'guard ' : '') + r.name.padEnd(r.guard && r.name !== 'guard' ? 16 : 22)} ${fmt(r.value).padStart(9)} ${(r.unit ?? '').padEnd(6)} ${band.padEnd(16)} ${r.known ? r.known : ''}${r.verdict === 'absent' ? `needs ${r.needs}` : ''}${r.name === 'guard' || r.name === 'page error' ? r.why : ''}${spread}`);
  }

  let auditReport = null;
  const photographed = runs[0];
  if (auditing && photographed?.d && photographed.shots.length) {
    const filmRegion = Object.keys(photographed.d.regions).find((k) => photographed.d.regions[k].film);
    auditReport = await audit(browser, name, photographed.d, photographed.shots, photographed.rect, out, filmRegion);
    for (const [win, a] of Object.entries(auditReport)) {
      const pc = a.pixels_changed, pct = (v) => (v === null ? '-' : `${Math.round(v * 100)} %`);
      const best = ['-2', '-1', '0', '1', '2'].map((l) => [l, a[`lag${l}`]]).filter(([, v]) => v).sort((p, q) => (q[1].seen ?? 0) - (p[1].seen ?? 0))[0];
      console.log(`  audit  ${win.padEnd(8)} ticks ${a.ticks[0]}-${a.ticks.at(-1)} screen px changed a frame ${pc.join(' ')}${best ? `; film (lag ${best[0]}) ${best[1].film_changed.map((v) => v ?? '-').join(' ')}: ${pct(best[1].seen)} of it seen on screen, ${pct(best[1].overlap)} of the screen's changes are matter` : ''}`);
    }
  }

  const plots = d ? sc.plots(d).filter(Boolean) : [];
  if (d) {
    writeFileSync(`${out}/${name}.csv`, csv(d));
    const { snaps, ...series } = d;
    for (const r of Object.values(series.regions)) delete r.film;
    writeFileSync(`${out}/${name}.json`, JSON.stringify({ ...series, snapTicks: Object.fromEntries(Object.entries(snaps).map(([k, v]) => [k, v.tick])) }));
  }
  const row = { name, about: sc.about, verdict: judged.verdict, seeds, ticks: d ? d.channels.tick.length : 0, wall_s: secs, aborted, rows: judged.rows, plots, strip: runs[0].pics, crater: measures._crater ?? null, audit: auditReport };
  results.push(row);
  const values = Object.fromEntries(judged.rows.filter((r) => r.value !== null && r.value !== undefined).map((r) => [r.name, r.value]));
  appendFileSync(`${root}tests/history/game.jsonl`, JSON.stringify({ time: new Date().toISOString(), commit, scenario: name, seeds, verdict: judged.verdict, values }) + '\n');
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
