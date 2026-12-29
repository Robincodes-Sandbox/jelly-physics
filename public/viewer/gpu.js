// The WebGPU path (ADR 0032): the GPU solver steps and draws straight into the canvas, nothing read back but the
// fastest speed, a frame or two late. It takes liquid of one density in fixed terrain; a scene it refuses, a browser
// without an adapter, or a device lost mid-run sends the viewer to the CPU wasm, and the status line says why.

import { version } from './cpu.js';
import { setDepth } from './cursor.js';
import * as quality from './front/quality.js';

// Room for poured particles beyond the scene's own, PARTICLE_BYTES each on the GPU, in one storage binding: at density
// d the binding is EXTRA x d^2 x 40 bytes, 20 MiB low, 80 MiB high, 180 MiB ultra. WebGPU guarantees 128 MiB, so
// ultra needs an adapter that offers more (an Apple M5 offers 4 GiB); open() says so before anything is built.
const EXTRA = 1 << 19;
const PARTICLE_BYTES = 40;

let mod = null, solver = null;
// The material editor's rows (materials.js) for the views built from here on; set on the glue once it loads.
let materialRows = '';
export function materials(rows) {
  materialRows = rows;
  if (mod) mod.use_materials(rows);
}
// Asked for as soon as the scripts are in, beside the CPU build rather than after it, if the adapter will do.
export async function early() {
  if ((await check()).why) return;
  const v = await version();
  import(`./gpu/jp_webgpu.js${v}`).catch(() => {});
  solver = fetch(new URL(`gpu/jp_webgpu_bg.wasm${v}`, import.meta.url));
  solver.catch(() => {});
}
async function glue() {
  if (!('gpu' in navigator)) throw new Error('no WebGPU in this browser');
  if (!mod) {
    const v = await version();
    const m = await import(`./gpu/jp_webgpu.js${v}`);
    const url = new URL(`gpu/jp_webgpu_bg.wasm${v}`, import.meta.url), got = solver;
    // A response is read once; a second try fetches its own.
    solver = null;
    await m.default({ module_or_path: got ? got.then((r) => (r.ok ? r : fetch(url)), () => fetch(url)) : url });
    m.use_materials(materialRows);
    mod = m;
  }
  return mod;
}

// What the solver needs of an adapter beyond WebGPU's guaranteed limits: the multigrid and conjugate-gradient
// kernels bind 10 storage buffers in one stage, where 8 are guaranteed.
const NEEDS = { maxStorageBuffersPerShaderStage: 10, maxComputeInvocationsPerWorkgroup: 256 };

// The adapter the solver would get, judged before any wasm loads: its name, and why it will not do, if it will not.
// A software adapter (SwiftShader, WARP) runs the kernels on the CPU, slower than the CPU path itself.
export async function check() {
  if (!('gpu' in navigator)) return { name: '', why: 'no WebGPU in this browser' };
  const adapter = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
  if (!adapter) return { name: '', why: 'no GPU adapter' };
  const info = adapter.info ?? {};
  const name = [info.vendor, info.architecture].filter(Boolean).join(' ') || info.description || 'unnamed adapter';
  if (info.isFallbackAdapter || adapter.isFallbackAdapter) return { name, why: `${name} is a software adapter` };
  for (const [k, need] of Object.entries(NEEDS)) {
    const has = adapter.limits[k] ?? 0;
    if (has < need) return { name, why: `${name} allows ${has} ${k}, the solver needs ${need}` };
  }
  return { name, why: '', limits: adapter.limits };
}

// A view of the scene on a canvas that has no context yet, and the adapter's name, which wgpu leaves blank on the
// web; throws with the reason the GPU path is not taken.
// At `density` pixels per play pixel the box holds density squared as many particles. The play pixel is size times
// density: 1.5 cm times the world scale (pixel-game-4#218).
export async function open(canvas, scene, size, density = 1, box = null) {
  const play = size * density;
  const { name, why, limits } = await check();
  if (why) throw new Error(why);
  const need = EXTRA * density * density * PARTICLE_BYTES, most = limits.maxStorageBufferBindingSize;
  if (need > most) throw new Error(`the GPU binds ${Math.floor(most / 2 ** 20)} MiB at most, ${density === 3 ? 'ultra' : 'this quality'} needs ${Math.ceil(need / 2 ** 20)} MiB`);
  const m = await glue();
  m.use_light_steps?.(quality.light());
  let view;
  try {
    // The sandbox stacked into flats with an island in each (ADR 0050); [ and ] step the tools' flat, V the look. One
    // (the plain 2D sandbox, ADR 0062) unless ?flats=n asks for the hinterland; recordings do not store it.
    const q = new URLSearchParams(location.search);
    const flats = Number(q.get('flats')) || 1;
    view = flats > 1
      ? await m.GpuView.create_flats(canvas, flats, size, play, EXTRA * density * density * flats)
      : box && m.GpuView.create_sandbox
        ? await m.GpuView.create_sandbox(canvas, box[0], box[1], size, play, EXTRA * density * density)
        : await m.GpuView.create(canvas, scene, size, play, EXTRA * density * density);
    if (flats > 1) stepFlats(view);
  } catch (e) {
    throw new Error(e?.message ?? String(e));
  }
  return { view, name };
}

// Start `i` of the side-by-side page's list, as the CPU pane's jp_start builds it. With a canvas the solver draws
// with its own shader; with none, the page asks for `picture`, the particles drawn by the CPU's renderer.
export async function start(canvas, i) {
  const m = await glue();
  try {
    return await m.GpuView.start(canvas ?? undefined, i, EXTRA);
  } catch (e) {
    throw new Error(e?.message ?? String(e));
  }
}

// Where the tools act in depth: a button per flat under the tools (front, middle, back for three), the name under the
// pointer's badge; [ steps one flat back, ] one forward. V turns the 3D look off and on; ?depth=0 starts with it off.
// C turns liquid crossing between the flats off and on; ?cross=0 starts with it off.
function depthName(k, n) {
  if (k === 0) return 'front';
  if (k === n - 1) return 'back';
  return n === 3 ? 'middle' : `flat ${k}`;
}

function stepFlats(view) {
  let flat = 0;
  const n = view.flats();
  const q = new URLSearchParams(location.search);
  let depth = q.get('depth') !== '0';
  let cross = q.get('cross') !== '0';
  view.depth_look(depth);
  view.crossing(cross);
  const row = document.createElement('div');
  row.className = 'modes';
  row.id = 'depths';
  row.title = 'where the tools act in depth: [ one back, ] one forward';
  const buttons = Array.from({ length: n }, (_, k) => {
    const b = document.createElement('button');
    b.textContent = depthName(k, n);
    b.addEventListener('click', () => pick(k));
    return b;
  });
  row.append(...buttons);
  document.getElementById('keys')?.before(row);
  function pick(k) {
    flat = Math.max(0, Math.min(n - 1, k));
    view.set_flat(flat);
    buttons.forEach((b, i) => b.classList.toggle('on', i === flat));
    setDepth(depthName(flat, n));
  }
  pick(0);
  addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey) return;
    if (e.key === 'v') { depth = !depth; view.depth_look(depth); return; }
    if (e.key === 'c') { cross = !cross; view.crossing(cross); document.title = `crossing ${cross ? 'on' : 'off'}`; return; }
    if (e.key !== '[' && e.key !== ']') return;
    pick(flat + (e.key === '[' ? 1 : -1));
    document.title = `flat ${flat}`;
  });
}
