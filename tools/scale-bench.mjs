// The CPU engine's cost against the size of the box and what is in it (pixel-game-4#515): the single-threaded wasm that
// a phone without WebGPU gets, under Node, with the step and the picture timed apart. The browser's own work, putting
// the picture on the page, is not in it. The same boxes and fills as `jp bench scale`: matter piled over the left two
// thirds and let go. Middle and worst 5 percent over seconds one to four.
// usage: node tools/scale-bench.mjs [path/to.wasm] [areas] [fills] [mixes]
import { readFile } from 'node:fs/promises';

const path = process.argv[2] ?? new URL('../public/viewer/jp.wasm', import.meta.url);
const [areas, fills] = [process.argv[3] ?? '12,24,48,88', process.argv[4] ?? '0,15,30,60'].map((s) => s.split(',').map(Number));
const mixes = (process.argv[5] ?? 'water,three').split(',');
const SETS = { water: ['water'], sand: ['sand'], three: ['water', 'sand', 'honey'] };
const PIXEL_M = 0.015, WALL = 4, STOP_MS = 400;
const { instance } = await WebAssembly.instantiate(await readFile(path), {});
const jp = instance.exports;
const at = (list, q) => list.sort((a, b) => a - b)[Math.floor((list.length - 1) * q)].toFixed(2).padStart(6);

for (const mix of mixes) {
  for (const area of areas) {
    for (const fill of fills) {
      const tall = Math.sqrt(area * 1000 * 220 / 400);
      const w = Math.round(tall * 400 / 220), ht = Math.round(tall);
      const h = jp.jp_create_sandbox(w, ht, PIXEL_M, PIXEL_M);
      const ids = {};
      for (let id = 1; id <= jp.jp_material_count(h); id++) ids[new TextDecoder().decode(new Uint8Array(jp.memory.buffer, jp.jp_material_name(h, id), jp.jp_name_len()).slice())] = id;
      jp.jp_step(h);
      const wide = Math.floor(w * 2 / 3), high = Math.floor(ht * fill * 3 / 200);
      for (let k = 0; high > 0 && k < Math.floor(wide / 8); k++) jp.jp_fill(h, ids[SETS[mix][k % SETS[mix].length]], WALL + k * 8, WALL, WALL + (k + 1) * 8, WALL + high);
      const step = [], draw = [];
      for (let t = 0; t < 240; t++) {
        const a = performance.now();
        jp.jp_step(h);
        const b = performance.now();
        jp.jp_render(h);
        const c = performance.now();
        if (c - a > STOP_MS) throw new Error(`${mix} ${w} by ${ht}, ${fill}% full: stopped at tick ${t}, ${(c - a).toFixed(0)} ms`);
        if (t >= 60) { step.push(b - a); draw.push(c - b); }
      }
      console.log(`${mix.padEnd(6)} ${w} by ${ht} ${String(fill).padStart(3)}% ${String(jp.jp_particles(h)).padStart(6)} parts  step: middle ${at(step, 0.5)} p95 ${at(step, 0.95)}  picture: middle ${at(draw, 0.5)} p95 ${at(draw, 0.95)}`);
      jp.jp_forget(h);
    }
  }
}
