// Jelly Physics film: one take, real time, the viewer's sandbox driven by the pointer. node film.mjs [out.mp4]
import { open, tools, finish, sleep } from './lib.mjs';
const out = process.argv[2] ?? 'jelly-film.mp4';
const api = await open({ record: true });
const t = tools(api);
const mark = async (s) => console.log((await api.sim()).toFixed(1), s);
const pour = async (mat, size, pts, sec, o) => { await t.mat(mat); await t.brush(size); await t.path(pts, sec, o); };
const draw = async (mat, size, pts, sec, inplace) => { await t.mode('draw'); await t.inplace(inplace); await t.mat(mat); await t.brush(size); await t.path(pts, sec); await t.mode('drop'); };
await t.mode('drop');

await mark('sand');
await pour('sand', 48, [[0.22, 0.08], [0.28, 0.08]], 1.1);
await pour('sand', 48, [[0.72, 0.08], [0.68, 0.08]], 1.1);
await pour('sand', 48, [[0.9, 0.12], [0.1, 0.12]], 1.3);

await mark('shelves');
await draw('rock', 8, [[0.04, 0.4], [0.38, 0.5]], 0.3, true);
await draw('rock', 8, [[0.96, 0.3], [0.58, 0.44]], 0.3, true);
await draw('rock', 8, [[0.3, 0.68], [0.7, 0.6]], 0.3, true);

await mark('blocks');
await t.mode('draw'); await t.inplace(false);
for (const [m, x] of [['brick', 0.12], ['steel', 0.25], ['wood', 0.8], ['rock', 0.9]]) {
  await t.mat(m); await t.brush(24);
  await t.path([[x, 0.08], [x + 0.03, 0.1]], 0.22);
}
await t.mode('drop');
await t.wait(0.6);

await mark('water');
await pour('water', 64, [[0.1, 0.05], [0.16, 0.05]], 1.2);
await pour('water', 64, [[0.16, 0.05], [0.9, 0.05]], 2.6);

await mark('lava');
await pour('lava', 64, [[0.1, 0.06], [0.2, 0.06]], 1.6);
await pour('lava', 64, [[0.2, 0.06], [0.9, 0.06]], 2.4);

await mark('honey');
await pour('honey', 48, [[0.8, 0.06], [0.7, 0.06]], 1.3);
await pour('snow', 48, [[0.05, 0.05], [0.95, 0.05]], 1.6);

await mark('restart');
await api.page.evaluate(() => document.getElementById('restart').click());
await t.wait(0.2);
await t.mode('drop');

await mark('dam');
await pour('sand', 64, [[0.3, 0.06], [0.28, 0.06]], 1.3);
await draw('rock', 8, [[0.5, 0.95], [0.5, 0.3]], 0.5, true);
await pour('water', 64, [[0.85, 0.05], [0.7, 0.05]], 2.6);
await t.mode('erase'); await t.brush(12);
await t.path([[0.5, 0.32], [0.5, 0.95]], 0.5);
await t.mode('drop');
await t.wait(0.9);
await pour('lava', 64, [[0.1, 0.06], [0.35, 0.06]], 1.8);
await pour('honey', 48, [[0.4, 0.06], [0.3, 0.06]], 1.0);

await mark('push');
await t.path([[0.05, 0.86], [0.95, 0.86], [0.05, 0.8]], 2.0, { alt: true });
await mark('end');
console.log(await t.status());
await finish(api, out);
await api.browser.close(); process.exit(0);
