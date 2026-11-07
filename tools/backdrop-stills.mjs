// The sandbox viewer's backdrops (pixel-game-4#177, public/viewer/backdrops/) in headless Chromium on Metal, one
// after another: what each costs a frame, against the hall and against none, and how each looks.
// node tools/backdrop-stills.mjs [base-url] [--out dir] [--only name,name] [--no-time] [--scale k]
// --scale k opens the viewer at the world scale k (?scale=k, #235) so each backdrop is built for it; the files are
// then <name>-x<k>.png and friends, and the default out ~/Movies/jelly-bscale.
// Per backdrop (?backdrop=<name>, and ?backdrop=0 for none): build time, layers; frame intervals over 4 s idle with
// the pointer wandering and over the check's pours (mean, p99, worst), and the backdrop's own work a frame from its
// series; a still of the view with sand, water and lava poured (<out>/<name>.png); for the animated ones a strip of
// eight crops of the upper view a tenth of a second apart, stacked (<out>/<name>-strip.png), and a centre crop at
// four times (<out>/<name>-zoom.png). Non-zero on a page error or a backdrop that did not come on.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const base = (args.find((a, i) => !a.startsWith('--') && !['--out', '--only', '--scale'].includes(args[i - 1])) ?? 'https://pixel-game-4.projects.localhost/b/backdrops/').replace(/\/?$/, '/');
const scale = opt('--scale', null), tag = scale ? `-x${scale}` : '';
const out = opt('--out', `${homedir()}/Movies/${scale ? 'jelly-bscale' : 'jelly-backdrops'}`);
const names = opt('--only', 'hall,mountain,forest,lodge,0').split(',');
const timing = !args.includes('--no-time');
mkdirSync(out, { recursive: true });
let ok = true;
const fail = (why) => { console.log(`WRONG  ${why}`); ok = false; };
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 540000).unref();

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const engine = (page) => page.locator('.pane canvas:not(.over)');

async function open(name) {
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, ignoreHTTPSErrors: true });
  page.on('pageerror', (e) => fail(`${name}: page error ${e.message}`));
  await page.goto(`${base}?backdrop=${name}${scale ? `&scale=${scale}` : ''}`);
  await engine(page).waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view(), null, { timeout: 30000 }).catch(() => {});
  await page.waitForTimeout(600);
  return page;
}
async function pour(page, mat, fx, fy, s) {
  const box = await engine(page).boundingBox();
  await page.locator('#palette button', { hasText: new RegExp(`^${mat}$`) }).click();
  await page.mouse.move(box.x + box.width * fx, box.y + box.height * fy);
  await page.mouse.down();
  await page.waitForTimeout(s * 1000);
  await page.mouse.up();
}
async function scene(page) {
  await pour(page, 'sand', 0.3, 0.2, 3);
  await pour(page, 'water', 0.62, 0.2, 3);
  await pour(page, 'lava', 0.82, 0.25, 1.6);
  await pour(page, 'sand', 0.12, 0.3, 1.2);
  await page.waitForTimeout(1500);
}
const record = (page) => page.evaluate(() => {
  const generation = (globalThis.backdropRecording ?? 0) + 1;
  globalThis.backdropRecording = generation;
  globalThis.gaps = [];
  globalThis.jpBackdrop.series.length = 0;
  let last = performance.now();
  const f = (t) => { if (globalThis.backdropRecording !== generation) return; globalThis.gaps.push(t - last); last = t; requestAnimationFrame(f); };
  requestAnimationFrame(f);
});
const stats = (a) => {
  const g = a.slice().sort((x, y) => x - y), n = g.length || 1;
  return { n: g.length, mean: g.reduce((x, y) => x + y, 0) / n, p99: g[Math.floor(n * 0.99)] ?? 0, max: g[g.length - 1] ?? 0 };
};
const fmt = (s) => `${String(s.n).padStart(4)} frames mean ${s.mean.toFixed(2)} p99 ${s.p99.toFixed(2)} worst ${s.max.toFixed(2)} ms`;
async function collect(page) {
  const r = await page.evaluate(() => ({ gaps: globalThis.gaps.slice(10), work: globalThis.jpBackdrop.series.map((s) => s[6]).slice(10) }));
  return { frame: stats(r.gaps), work: stats(r.work) };
}

// Crops stacked one above another into one PNG, in the page.
async function stack(page, shots, file, k = 1) {
  const url = await page.evaluate(async ([bs, k]) => {
    const imgs = await Promise.all(bs.map((b) => createImageBitmap(new Blob([Uint8Array.from(atob(b), (c) => c.charCodeAt(0))], { type: 'image/png' }))));
    const w = imgs[0].width * k, h = imgs[0].height * k, gap = 4;
    const c = new OffscreenCanvas(w, imgs.length * (h + gap) - gap), g = c.getContext('2d');
    g.fillStyle = '#000'; g.fillRect(0, 0, c.width, c.height); g.imageSmoothingEnabled = false;
    imgs.forEach((im, i) => g.drawImage(im, 0, i * (h + gap), w, h));
    const blob = await c.convertToBlob({ type: 'image/png' });
    const bytes = new Uint8Array(await blob.arrayBuffer());
    let s = ''; for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(s);
  }, [shots.map((b) => b.toString('base64')), k]);
  writeFileSync(file, Buffer.from(url, 'base64'));
}

const rows = [];
for (const name of names) {
  const p = await open(name);
  const info = await p.evaluate(() => ({ on: globalThis.jpBackdrop.on, name: globalThis.jpBackdrop.name, ms: globalThis.jpBackdrop.buildMs, layers: document.querySelectorAll('.backdrop > div').length }));
  console.log(`${name.padEnd(9)} on ${info.on} as ${info.name}  built in ${info.ms?.toFixed(0)} ms  ${info.layers} layers`);
  if (name !== '0' && (!info.on || info.name !== name)) fail(`${name} did not come on`);
  const box = await engine(p).boundingBox();
  const row = { name, scale: Number(scale ?? 1), buildMs: info.ms, layers: info.layers };
  if (timing) {
    await record(p);
    for (let i = 0; i <= 240; i++) { await p.mouse.move(box.x + box.width * (0.5 + 0.35 * Math.cos(i / 25)), box.y + box.height * (0.5 + 0.3 * Math.sin(i / 19))); await p.waitForTimeout(16); }
    row.idle = await collect(p);
    await record(p);
    await scene(p);
    row.pour = await collect(p);
    console.log(`  idle  ${fmt(row.idle.frame)}  backdrop work mean ${row.idle.work.mean.toFixed(3)} worst ${row.idle.work.max.toFixed(3)} ms`);
    console.log(`  pour  ${fmt(row.pour.frame)}  backdrop work mean ${row.pour.work.mean.toFixed(3)} worst ${row.pour.work.max.toFixed(3)} ms`);
  } else await scene(p);
  rows.push(row);
  await p.mouse.move(box.x + box.width * 0.78, box.y + box.height * 0.28);
  await p.waitForTimeout(1200);
  const file = (name === '0' ? 'none' : name) + tag;
  await engine(p).screenshot({ path: `${out}/${file}.png` });
  console.log(`  still ${out}/${file}.png`);
  if (name === 'mountain' || name === 'forest' || name === 'lodge') {
    const clip = { x: box.x + box.width * 0.05, y: box.y + box.height * 0.04, width: Math.round(box.width * 0.5), height: Math.round(box.height * 0.42) };
    const shots = [], t = [];
    for (let i = 0; i < 8; i++) { t.push(Date.now()); shots.push(await p.screenshot({ clip })); await p.waitForTimeout(Math.max(0, 100 - (Date.now() - t[i]))); }
    await stack(p, shots, `${out}/${file}-strip.png`);
    console.log(`  strip ${out}/${file}-strip.png  frames at ${t.map((x) => x - t[0]).join(' ')} ms`);
    const z = { x: box.x + box.width * 0.4, y: box.y + box.height * 0.15, width: 240, height: 135 };
    const zs = [];
    for (let i = 0; i < 4; i++) { zs.push(await p.screenshot({ clip: z })); await p.waitForTimeout(250); }
    await stack(p, zs, `${out}/${file}-zoom.png`, 4);
  }
  await p.close();
}
writeFileSync(`${out}/frames${tag}.json`, JSON.stringify(rows, null, 1));
await browser.close();
console.log(ok ? 'ok' : 'WRONG');
process.exit(ok ? 0 : 1);
