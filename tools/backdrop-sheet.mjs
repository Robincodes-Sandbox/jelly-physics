// The backdrops alone across the world scale (pixel-game-4#235), no engine and no GPU: each module built in headless
// Chromium for a 408 x 224 sandbox at a run of metres-a-pixel, its layers laid over the old air as backdrop.js lays
// them at rest, and a contact sheet a backdrop of the scales side by side.
// node tools/backdrop-sheet.mjs [base-url] [--out dir] [--only name,name] [--scales 1,10,100,1000] [--k 3] [--runs 3]
// Writes <out>/<name>-x<scale>.png (k times up, nearest), <out>/<name>-sheet.png, and <out>/sheet.json: per backdrop
// and scale the build ms (median of --runs, with the spread), the layers and animated ones, and the animated layers'
// work a frame (mean and worst over 120 frames at 60 Hz, the pointer wandering), which is all the backdrop costs a
// frame besides the compositor moving its elements. Also checks every layer's parallax stays inside MARGIN.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const flags = ['--out', '--only', '--scales', '--k', '--runs'];
const base = (args.find((a, i) => !a.startsWith('--') && !flags.includes(args[i - 1])) ?? 'https://pixel-game-4-bscale.projects.localhost/').replace(/\/?$/, '/');
const out = opt('--out', `${homedir()}/Movies/jelly-bscale`);
const names = opt('--only', 'hall,mountain,forest,lodge').split(',');
const scales = opt('--scales', '1,10,100,1000').split(',').map(Number);
const K = Number(opt('--k', '3')), RUNS = Number(opt('--runs', '3'));
mkdirSync(out, { recursive: true });
let ok = true;
const fail = (why) => { console.log(`WRONG  ${why}`); ok = false; };
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 900000).unref();

const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors'] });
const page = await browser.newPage({ ignoreHTTPSErrors: true });
page.on('pageerror', (e) => fail(`page error ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') fail(`console ${m.text()}`); });
await page.goto(`${base}viewer/backdrops/kit.js`);

const rows = [];
for (const name of names) {
  const shots = [];
  for (const scale of scales) {
    const r = await page.evaluate(async ([name, scale, K, RUNS]) => {
      const { LANDSCAPES } = await import(new URL('landscapes.js', location.href).href);
      const mod = LANDSCAPES[name] ?? await import(new URL(`${name}.js?v=${Date.now()}`, location.href).href);
      const { MARGIN } = await import(new URL('kit.js', location.href).href);
      const W = 408, H = 224, m = 0.015 * scale, ms = [];
      let layers;
      for (let i = 0; i < RUNS; i++) { const t0 = performance.now(); layers = mod.build(W, H, m); ms.push(performance.now() - t0); }
      const pos = { x: 0, y: 0 }, work = [];
      for (let i = 0; i < 120; i++) {
        pos.x = 0.35 * Math.cos(i / 25); pos.y = 0.3 * Math.sin(i / 19);
        const t0 = performance.now();
        for (const l of layers) l.anim?.(3 + i / 60, 1 / 60, pos);
        work.push(performance.now() - t0);
      }
      pos.x = pos.y = 0;
      for (const l of layers) l.anim?.(5, 1 / 60, pos);
      const c = new OffscreenCanvas(W * K, H * K), g = c.getContext('2d');
      g.imageSmoothingEnabled = false;
      g.fillStyle = '#141518'; g.fillRect(0, 0, c.width, c.height);
      for (const l of layers) { const s = l.s ?? 1; g.drawImage(l.c, ((l.x ?? -MARGIN)) * K, ((l.y ?? -MARGIN)) * K, l.c.width * s * K, l.c.height * s * K); }
      const blob = await c.convertToBlob({ type: 'image/png' });
      const bytes = new Uint8Array(await blob.arrayBuffer());
      let b = ''; for (let i = 0; i < bytes.length; i += 0x8000) b += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
      const sorted = (a) => a.slice().sort((x, y) => x - y);
      const wk = sorted(work.slice(10)), bm = sorted(ms);
      return {
        png: btoa(b), layers: layers.length, animated: layers.filter((l) => l.anim).length,
        build: { median: bm[bm.length >> 1], min: bm[0], max: bm[bm.length - 1] },
        work: { mean: wk.reduce((x, y) => x + y, 0) / wk.length, max: wk[wk.length - 1] },
        pars: layers.map((l) => +(l.par ?? 0).toFixed(2)), margin: MARGIN,
      };
    }, [name, scale, K, RUNS]);
    const file = `${out}/${name}-x${scale}.png`;
    writeFileSync(file, Buffer.from(r.png, 'base64'));
    shots.push(r.png);
    const over = r.pars.filter((p) => p > r.margin);
    if (over.length) fail(`${name} x${scale}: parallax ${over.join(',')} past the ${r.margin} px margin`);
    console.log(`${name.padEnd(8)} x${String(scale).padEnd(5)} build ${r.build.median.toFixed(0).padStart(5)} ms (${r.build.min.toFixed(0)}-${r.build.max.toFixed(0)})  ${String(r.layers).padStart(2)} layers ${r.animated} animated  anim work mean ${r.work.mean.toFixed(3)} worst ${r.work.max.toFixed(3)} ms  par ${r.pars.join(' ')}`);
    delete r.png;
    rows.push({ name, scale, ...r });
  }
  const sheet = await page.evaluate(async ([shots, scales, name]) => {
    const imgs = await Promise.all(shots.map((b) => createImageBitmap(new Blob([Uint8Array.from(atob(b), (c) => c.charCodeAt(0))], { type: 'image/png' }))));
    const w = imgs[0].width, h = imgs[0].height, gap = 8, top = 34, cols = imgs.length > 4 ? 3 : 2, rowsN = Math.ceil(imgs.length / cols);
    const c = new OffscreenCanvas(cols * w + (cols + 1) * gap, rowsN * (h + top) + (rowsN + 1) * gap), g = c.getContext('2d');
    g.fillStyle = '#f3f1ea'; g.fillRect(0, 0, c.width, c.height);
    g.font = '20px ui-monospace, Menlo, monospace'; g.fillStyle = '#1b1b1a'; g.imageSmoothingEnabled = false;
    imgs.forEach((im, i) => {
      const x = gap + (i % cols) * (w + gap), y = gap + Math.floor(i / cols) * (h + top + gap);
      g.fillText(`${name}  x${scales[i]}  ${(0.015 * scales[i]).toPrecision(2)} m a pixel`, x, y + 22);
      g.drawImage(im, x, y + top);
    });
    const blob = await c.convertToBlob({ type: 'image/png' });
    const bytes = new Uint8Array(await blob.arrayBuffer());
    let b = ''; for (let i = 0; i < bytes.length; i += 0x8000) b += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(b);
  }, [shots, scales, name]);
  writeFileSync(`${out}/${name}-sheet.png`, Buffer.from(sheet, 'base64'));
  console.log(`  sheet file://${out}/${name}-sheet.png`);
}
writeFileSync(`${out}/sheet.json`, JSON.stringify(rows, null, 1));
await browser.close();
console.log(ok ? 'ok' : 'WRONG');
process.exit(ok ? 0 : 1);
