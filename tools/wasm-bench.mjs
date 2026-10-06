// The viewer's heavy pour (tools/viewer-bench.mjs heavy) replayed tick by tick against a single-threaded wasm build
// under Node, no browser: the same pours from the same pixels every run, so the hash at the end is a parity check and
// instructions retired (/usr/bin/time -l) compare builds on a loaded machine.
// usage: node tools/wasm-bench.mjs [path/to.wasm]
import { readFile } from 'node:fs/promises';

const path = process.argv[2] ?? new URL('../public/viewer/jp.wasm', import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(path), {});
const jp = instance.exports;
const h = jp.jp_create(3, 0.015);
jp.jp_render(h);
const w = jp.jp_width(h), ht = jp.jp_height(h);
const name = (id) => new TextDecoder().decode(new Uint8Array(jp.memory.buffer, jp.jp_material_name(h, id), jp.jp_name_len()).slice());
const ids = {};
for (let id = 1; id <= jp.jp_material_count(h); id++) ids[name(id)] = id;
// [material, x0, y0, x1, y1, seconds] in fractions of the view, y down, as viewer-bench's heavy plan; brush 16.
const PLAN = [
  ['water', 0.15, 0.4, 0.85, 0.4, 8], [null, 0, 0, 0, 0, 2],
  ['gravel', 0.4, 0.05, 0.6, 0.05, 8], [null, 0, 0, 0, 0, 6],
];
const R = 16;
let sim = 0, tick = 0;
console.log('sim_s\tparticles\tms_tick');
for (const [mat, x0, y0, x1, y1, s] of PLAN) {
  for (let k = 0; k < s * 60; k++) {
    const f = k / (s * 60);
    const t0 = performance.now();
    if (mat) {
      const px = jp.jp_view_x0(h) + Math.floor((x0 + (x1 - x0) * f) * w);
      const py = jp.jp_view_y0(h) + ht - 1 - Math.floor((y0 + (y1 - y0) * f) * ht);
      jp.jp_pour(h, ids[mat], px - (R >> 1), py, R, 60);
    }
    jp.jp_step(h);
    tick++;
    sim += performance.now() - t0;
    if ((k + 1) % 60 === 0) { console.log(`${tick / 60}\t${jp.jp_particles(h)}\t${(sim / 60).toFixed(1)}`); sim = 0; }
  }
}
const hex = (n) => (n >>> 0).toString(16).padStart(8, '0');
console.log(`hash ${hex(jp.jp_hash_hi(h))}${hex(jp.jp_hash_lo(h))}`);
