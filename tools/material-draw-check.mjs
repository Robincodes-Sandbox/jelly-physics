// Pours each of foam, bromine, clerici solution, galinstan, molten glass and glass (and mercury as the control that always drew) into a fresh
// viewer and reads the canvas back. The pour falls to the floor and spreads; in the floor's rows (the bottom of the
// canvas, below the stream, the cursor and the tools' marks) the pixels that changed since before the pour (by more than
// MOVED) are counted, and of them those whose colour lies on the material's own ramp (colour_rgb to deep_rgb in
// data/materials.toml; lit and shaded, so compared by chromaticity within CHROMA, and brightness within 0.3 to 1.6 of a
// ramp colour's). The pour passes with at least MIN such pixels. Counting only changed pixels keeps a backdrop that
// happens to be galinstan-grey from passing for it.
// A recorded number per material, not a look at a screenshot; it failed for ids 31 and up while the GPU held 5 bits of id.
// node tools/material-draw-check.mjs [url] [out dir for the shots]
import { createRequire } from 'node:module';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const outDir = process.argv[3] ?? '';
const WHO = ['foam', 'bromine', 'clerici solution', 'galinstan', 'mercury', 'molten glass', 'glass'];
const CHROMA = 0.05;
const MOVED = 24;
const MIN = 500;
const ROWS = [0.9, 1];
const toml = readFileSync(new URL('../data/materials.toml', import.meta.url), 'utf8');
const colours = Object.fromEntries(toml.split('[[material]]').slice(1).map((b) => {
  const name = b.match(/^name = "(.+)"/m)[1];
  const rgb = (k) => b.match(new RegExp(`^${k} = \\[(\\d+), (\\d+), (\\d+)\\]`, 'm'))?.slice(1).map(Number);
  const colour = rgb('colour_rgb');
  return [name, [colour, rgb('deep_rgb') ?? colour]];
}));
// Molten glass is drawn glowing (1800 C): the glow ramp from its colour toward yellow-white, not the table's colour to deep.
colours['molten glass'] = [colours['molten glass'][0], [255, 236, 200]];
const lum = (c) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] + 1;
const chroma = (c) => { const t = c[0] + c[1] + c[2] + 3; return [(c[0] + 1) / t, (c[1] + 1) / t, (c[2] + 1) / t]; };
// Whether colour c is one of the ramp's colours, lit or shaded.
const onRamp = (c, [a, b]) => {
  for (let k = 0; k <= 16; k++) {
    const s = a.map((v, i) => v + (b[i] - v) * k / 16);
    const r = lum(c) / lum(s);
    if (r >= 0.3 && r <= 1.6 && Math.hypot(...chroma(c).map((v, i) => v - chroma(s)[i])) <= CHROMA) return true;
  }
  return false;
};

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const webgpuInvalid = /While (validating|calling) \[|\[Invalid |exceeds the maximum per-stage limit/;
const errors = [];
const decoder = await browser.newPage();
await decoder.setContent('<canvas id=c></canvas>');
// The shot's pixels inside a band of columns, as [r, g, b] triples, by way of a 2D canvas.
const pixels = (png, x0, x1) => decoder.evaluate(async ([b64, x0, x1, y0, y1]) => {
  const img = new Image();
  img.src = `data:image/png;base64,${b64}`;
  await img.decode();
  const c = document.getElementById('c');
  c.width = img.width; c.height = img.height;
  const g = c.getContext('2d');
  g.drawImage(img, 0, 0);
  const a = Math.floor(img.width * x0), b = Math.ceil(img.width * x1);
  const top = Math.floor(img.height * y0), bottom = Math.ceil(img.height * y1);
  const d = g.getImageData(a, top, b - a, bottom - top).data;
  const out = [];
  for (let i = 0; i < d.length; i += 4) out.push([d[i], d[i + 1], d[i + 2]]);
  return out;
}, [png.toString('base64'), x0, x1, ROWS[0], ROWS[1]]);

let ok = true;
if (outDir) mkdirSync(outDir, { recursive: true });
for (const name of WHO) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  page.on('console', (m) => { if (m.type() === 'error' || (m.type() === 'warning' && webgpuInvalid.test(m.text()))) errors.push(`${name}: ${m.text().split('\n')[0]}`); });
  page.on('pageerror', (e) => errors.push(`${name}: pageerror ${e.message}`));
  try {
    await page.goto(url);
    const canvas = page.locator('.pane canvas:not(.over)');
    await canvas.waitFor({ timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    const box = await canvas.boundingBox();
    const [x0, x1] = [0.3, 0.7];
    const bg = await pixels(await canvas.screenshot(), x0, x1);
    const b = page.locator('#palette button', { hasText: new RegExp(`^${name}$`) });
    if (await b.count() === 0) throw new Error('not in the palette');
    await b.first().click();
    await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25);
    await page.mouse.down();
    await page.waitForTimeout(3000);
    await page.mouse.up();
    await page.waitForTimeout(4000);
    const shot = await canvas.screenshot();
    if (outDir) writeFileSync(`${outDir}/${name.replace(/ /g, '-')}.png`, shot);
    const px = await pixels(shot, x0, x1);
    const moved = px.filter((c, i) => Math.hypot(...c.map((v, k) => v - bg[i][k])) > MOVED);
    const hit = moved.filter((c) => onRamp(c, colours[name]));
    const mean = hit.length ? [0, 1, 2].map((i) => Math.round(hit.reduce((s, c) => s + c[i], 0) / hit.length)) : null;
    const pass = hit.length >= MIN;
    if (!pass) ok = false;
    console.log(`${pass ? 'ok  ' : 'FAIL'} ${name.padEnd(17)} changed pixels ${moved.length}, of them on the ramp ${hit.length}  mean ${mean ? `rgb(${mean})` : '-'}  ramp rgb(${colours[name][0]}) to rgb(${colours[name][1]})`);
  } catch (e) {
    ok = false;
    console.log(`FAIL ${name.padEnd(17)} ${e.message.split('\n')[0]}`);
  }
  await page.close();
}
if (errors.length) { ok = false; console.log(`page errors:\n  ${[...new Set(errors)].join('\n  ')}`); }
await browser.close();
console.log(ok ? 'material draw check ok' : 'material draw check FAILED');
process.exit(ok ? 0 : 1);
