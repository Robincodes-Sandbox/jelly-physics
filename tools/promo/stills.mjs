// Poster and detail stills at 1920x1080, straight from the viewer as PNG: a dam keeps the left of the frame empty for
// a caption card, sand, a shelf, water and lava go in on the right. node stills.mjs [outdir]
// Run with JELLY_W=1920 JELLY_H=1080 JELLY_WIN=2200x1250 (fit picks 5 screen pixels a world pixel, so aim holds).
import { open, tools } from './lib.mjs';
import { mkdirSync } from 'node:fs';
const dir = process.argv[2] ?? 'stills';
mkdirSync(dir, { recursive: true });
const api = await open({ record: false });
const t = tools(api);
const shot = async (name) => { const s = (await api.sim()).toFixed(1); await api.page.screenshot({ path: `${dir}/${name}-${s}.png` }); console.log(s, name); };
const pour = async (mat, size, pts, sec) => { await t.mat(mat); await t.brush(size); await t.path(pts, sec); };
const draw = async (mat, size, pts, sec) => { await t.mode('draw'); await t.inplace(true); await t.mat(mat); await t.brush(size); await t.path(pts, sec); await t.mode('drop'); };
await t.mode('drop');
await draw('rock', 8, [[0.42, 0.95], [0.42, 0.5]], 0.4);
await draw('rock', 8, [[0.97, 0.36], [0.66, 0.5]], 0.3);
await pour('sand', 64, [[0.6, 0.08], [0.9, 0.08]], 2.2);
await t.wait(1.5);
await shot('sand');
await pour('water', 64, [[0.9, 0.05], [0.7, 0.05]], 2.4);
await shot('water');
await t.wait(1.0);
await shot('pool');
await t.mat('lava'); await t.brush(48);
await t.move(0.78, 0.06); await t.down();
for (let i = 0; i < 6; i++) { await t.wait(0.3); await shot('lava'); }
await t.up();
for (let i = 0; i < 4; i++) { await t.wait(0.5); await shot('after'); }
await api.browser.close(); process.exit(0);
