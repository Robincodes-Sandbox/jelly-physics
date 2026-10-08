// Robin's session recordings (ADR 0049), in recordings/<id>/: what is open, what one says, its voice as text, a
// replay of it on this machine, and marking it fixed.
//   node tools/notes.mjs [list]                  open ones first: id, state, scene, frames, the note's first line
//   node tools/notes.mjs show <id>               meta, note, transcript, samples, prints, stills
//   node tools/notes.mjs transcribe <id>         voice.webm to transcript.txt, by local Whisper (mlx_whisper)
//   node tools/notes.mjs replay <id> [--speed n] [--shots dir]
//                                                the viewer's ?replay=<id> in headless Chromium on Metal: each print
//                                                recorded against replayed, written to replay.json; non-zero if any
//                                                differs. Same build, same device: they must match. After a fix they
//                                                differ by design, and the shots and samples say whether it is fixed.
//   node tools/notes.mjs done <id> <commit> [what was wrong and what fixed it]
//   node tools/notes.mjs reopen <id>
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..', 'recordings');
const URL_BASE = 'https://pixel-game-4.projects.localhost/';
const [cmd = 'list', id, ...rest] = process.argv.slice(2);
const dir = (i) => {
  const d = path.join(ROOT, i ?? '');
  if (!i || !/^\d{4}-\d{2}-\d{2}-\d{6}(-\d+)?$/.test(i) || !fs.existsSync(d)) throw new Error(`no recording ${i}`);
  return d;
};
const read = (d, f, fallback = null) => (fs.existsSync(path.join(d, f)) ? fs.readFileSync(path.join(d, f), 'utf8') : fallback);
const json = (d, f) => JSON.parse(read(d, f, 'null'));
const log = (d) => (fs.existsSync(path.join(d, 'log.json.gz')) ? JSON.parse(zlib.gunzipSync(fs.readFileSync(path.join(d, 'log.json.gz')))) : null);
const SCENES = ['dam break', 'sand pour', 'strata', 'sandbox', 'topple'];

function list() {
  if (!fs.existsSync(ROOT)) return console.log('no recordings');
  const rows = fs.readdirSync(ROOT).filter((n) => fs.existsSync(path.join(ROOT, n, 'meta.json'))).sort().map((n) => {
    const d = path.join(ROOT, n);
    const m = json(d, 'meta.json');
    const s = json(d, 'status.json') ?? { state: 'open' };
    const note = (read(d, 'note.txt', '').trim() || read(d, 'transcript.txt', '').trim() || (fs.existsSync(path.join(d, 'voice.webm')) ? '(voice, not transcribed)' : '')).split('\n')[0];
    return { n, s, m, note };
  });
  rows.sort((a, b) => (a.s.state === 'open') === (b.s.state === 'open') ? a.n.localeCompare(b.n) : a.s.state === 'open' ? -1 : 1);
  for (const { n, s, m, note } of rows) {
    const what = `${SCENES[m.scene] ?? m.scene}${m.start && m.start !== 'empty' ? `/${m.start}` : ''} ${m.path}`;
    console.log(`${n}  ${s.state.padEnd(5)}${s.commit ? ` ${s.commit}` : ''}  ${what}  frames ${m.from}-${m.to}  ${note.slice(0, 90)}`);
  }
}

function show(d) {
  const m = json(d, 'meta.json');
  console.log(JSON.stringify(m, null, 1));
  console.log(`status ${read(d, 'status.json', '').trim()}`);
  console.log(`note:\n${read(d, 'note.txt', '').trim()}`);
  const t = read(d, 'transcript.txt');
  if (t) console.log(`transcript:\n${t.trim()}`);
  else if (fs.existsSync(path.join(d, 'voice.webm'))) console.log('voice.webm, not transcribed');
  const l = log(d);
  if (l) {
    console.log(`log: ${l.ticks.length} frames, ${l.events.length} events${l.full ? ', FULL (stopped logging)' : ''}`);
    console.log('samples (frame tick particles vmax substeps fps):');
    for (const s of l.samples.filter((s) => s[0] >= m.from - 120 && s[0] <= m.to + 1)) console.log(`  ${s.join('\t')}`);
    console.log(`prints: ${l.prints.map((p) => p.join(' ')).join(', ')}`);
    const ops = {};
    for (const e of l.events) ops[e[1]] = (ops[e[1]] ?? 0) + 1;
    console.log(`events: ${Object.entries(ops).map(([k, v]) => `${k} ${v}`).join(', ')}`);
  }
  console.log(`stills: ${fs.readdirSync(d).filter((f) => f.endsWith('.webp')).map((f) => path.join(d, f)).join('\n  ')}`);
  const r = json(d, 'replay.json');
  if (r) console.log(`last replay ${r.at} build ${r.build}: ${r.same ? 'same' : 'differs'}`);
}

// Local Whisper first (mlx_whisper, large-v3-turbo, cached under ~/.cache/huggingface); ElevenLabs if it is missing.
async function transcribe(d) {
  const voice = path.join(d, 'voice.webm');
  if (!fs.existsSync(voice)) throw new Error('no voice.webm');
  const local = path.join(process.env.HOME, '.local', 'bin', 'mlx_whisper');
  let text;
  if (fs.existsSync(local)) {
    execFileSync(local, [voice, '--model', 'mlx-community/whisper-large-v3-turbo', '--language', 'en', '--output-format', 'txt', '--output-dir', d, '--output-name', 'transcript', '--verbose', 'False'], { stdio: ['ignore', 'ignore', 'pipe'] });
    text = read(d, 'transcript.txt', '');
  } else {
    const key = process.env.ELEVENLABS_API_KEY;
    if (!key) throw new Error('no mlx_whisper and ELEVENLABS_API_KEY not set: source ~/.config/elevenlabs/env in the same command');
    const f = new FormData();
    f.append('model_id', 'scribe_v1');
    f.append('file', new Blob([fs.readFileSync(voice)], { type: 'audio/webm' }), 'voice.webm');
    const r = await fetch('https://api.elevenlabs.io/v1/speech-to-text', { method: 'POST', headers: { 'xi-api-key': key }, body: f });
    if (!r.ok) throw new Error(`speech to text ${r.status}: ${(await r.text()).slice(0, 200)}`);
    text = (await r.json()).text ?? '';
  }
  fs.writeFileSync(path.join(d, 'transcript.txt'), `${text.trim()}\n`);
  console.log(text.trim() || '(nothing heard)');
}

async function replay(d, name, args) {
  const flag = (k, v) => { const i = args.indexOf(k); return i < 0 ? v : args[i + 1]; };
  const speed = flag('--speed', '2');
  const shots = flag('--shots', null);
  const require = createRequire('/Users/robin/Projects/node_modules/');
  const { chromium } = require('playwright');
  // The new headless mode on Metal; the old one has only SwiftShader and no WebGPU.
  const browser = await chromium.launch({
    channel: 'chromium',
    args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
  });
  const m = json(d, 'meta.json');
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: m.dpr ?? 1, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (c) => { if (/error|panic|fail/i.test(c.text())) errors.push(c.text()); });
  await page.goto(`${URL_BASE}?replay=${name}&speed=${speed}`);
  const box = async () => page.locator('.pane canvas:not(.over)').boundingBox();
  let shot = 0;
  const t0 = Date.now();
  while (!(await page.evaluate(() => !!globalThis.jpReplay?.done))) {
    if (Date.now() - t0 > 600000) throw new Error('replay did not finish in 10 minutes');
    await page.waitForTimeout(shots ? 2000 : 500);
    if (shots) {
      fs.mkdirSync(shots, { recursive: true });
      await page.screenshot({ path: path.join(shots, `replay-${String(shot++).padStart(3, '0')}.png`), clip: await box() });
    }
  }
  const done = await page.evaluate(() => globalThis.jpReplay.done);
  if (shots) await page.screenshot({ path: path.join(shots, 'replay-end.png'), clip: await box() });
  const status = await page.textContent('#status');
  await browser.close();
  const build = fs.readFileSync(path.join(ROOT, '..', 'public', 'viewer', 'build.txt'), 'utf8').trim();
  const same = done.compare.length > 0 && done.compare.every((c) => c.same);
  const out = { at: new Date().toISOString(), build, recorded_build: m.build, frames: done.frames, ticks: done.ticks, same, prints: done.compare, errors };
  fs.writeFileSync(path.join(d, 'replay.json'), `${JSON.stringify(out, null, 1)}\n`);
  console.log(status);
  for (const c of done.compare) console.log(`frame ${c.frame}  recorded ${c.was}  replayed ${c.now}  ${c.same ? 'same' : 'DIFFERS'}`);
  for (const e of errors) console.log(e);
  console.log(`${same ? 'same' : 'differs'}: recorded on ${m.build}, replayed on ${build}`);
  if (!same) process.exitCode = 1;
}

function mark(d, state, commit, text) {
  const s = state === 'fixed'
    ? { state, commit, fixed: new Date().toISOString(), how: text || undefined }
    : { state: 'open', reopened: new Date().toISOString() };
  if (state === 'fixed') execFileSync('git', ['rev-parse', '--verify', `${commit}^{commit}`], { stdio: 'ignore' });
  fs.writeFileSync(path.join(d, 'status.json'), `${JSON.stringify(s)}\n`);
  console.log(`${path.basename(d)} ${s.state}${commit ? ` ${commit}` : ''}`);
}

try {
  if (cmd === 'list') list();
  else if (cmd === 'show') show(dir(id));
  else if (cmd === 'transcribe') await transcribe(dir(id));
  else if (cmd === 'replay') await replay(dir(id), id, rest);
  else if (cmd === 'done') { if (!rest[0]) throw new Error('done <id> <commit> [text]'); mark(dir(id), 'fixed', rest[0], rest.slice(1).join(' ')); }
  else if (cmd === 'reopen') mark(dir(id), 'open');
  else throw new Error(`unknown command ${cmd}`);
} catch (e) {
  console.error(e.message);
  process.exitCode = 2;
}
