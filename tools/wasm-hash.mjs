// Runs a scene in the wasm build under Node and prints the state hash, for comparison with `jp hash`.
// usage: node tools/wasm-hash.mjs <scene index> <pixel size m> <ticks>
import { readFile } from 'node:fs/promises';

const [scene, size, ticks] = process.argv.slice(2).map(Number);
const bytes = await readFile(new URL('../public/viewer/jp.wasm', import.meta.url));
const { instance } = await WebAssembly.instantiate(bytes, {});
const jp = instance.exports;
const h = jp.jp_create(scene, size);
for (let t = 0; t < ticks; t++) jp.jp_step(h);
const hex = (n) => (n >>> 0).toString(16).padStart(8, '0');
console.log(hex(jp.jp_hash_hi(h)) + hex(jp.jp_hash_lo(h)));
