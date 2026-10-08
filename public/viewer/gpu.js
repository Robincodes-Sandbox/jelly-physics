// The WebGPU path (ADR 0032): the GPU solver steps and draws straight into the canvas, nothing read back but the
// fastest speed, a frame or two late. It takes liquid of one density in fixed terrain; a scene it refuses, a browser
// without an adapter, or a device lost mid-run sends the viewer to the CPU wasm, and the status line says why.

import { version } from './cpu.js';

// Room for poured particles beyond the scene's own, 32 bytes each on the GPU.
const EXTRA = 1 << 19;

let mod = null;
async function glue() {
  if (!('gpu' in navigator)) throw new Error('no WebGPU in this browser');
  if (!mod) {
    const v = await version();
    const m = await import(`./gpu/jp_webgpu.js${v}`);
    await m.default({ module_or_path: new URL(`gpu/jp_webgpu_bg.wasm${v}`, import.meta.url) });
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
  return { name, why: '' };
}

// A view of the scene on a canvas that has no context yet, and the adapter's name, which wgpu leaves blank on the
// web; throws with the reason the GPU path is not taken.
// At `density` pixels per play pixel the box holds density squared as many particles.
export async function open(canvas, scene, size, density = 1) {
  const { name, why } = await check();
  if (why) throw new Error(why);
  const m = await glue();
  let view;
  try {
    // ?flats=3: the sandbox stacked into flats with an island in each (ADR 0050); [ and ] step the tools' flat, V the look.
    const flats = Number(new URLSearchParams(location.search).get('flats')) || 1;
    view = flats > 1
      ? await m.GpuView.create_flats(canvas, flats, size, EXTRA * density * density * flats)
      : await m.GpuView.create(canvas, scene, size, EXTRA * density * density);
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

// [ steps the tools one flat back, ] one forward; the hint names the flat. V turns the 3D look off and on; ?depth=0
// starts with it off. C turns liquid crossing between the flats off and on; ?cross=0 starts with it off.
function stepFlats(view) {
  let flat = 0;
  const q = new URLSearchParams(location.search);
  let depth = q.get('depth') !== '0';
  let cross = q.get('cross') !== '0';
  view.depth_look(depth);
  view.crossing(cross);
  addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey) return;
    if (e.key === 'v') { depth = !depth; view.depth_look(depth); return; }
    if (e.key === 'c') { cross = !cross; view.crossing(cross); document.title = `crossing ${cross ? 'on' : 'off'}`; return; }
    if (e.key !== '[' && e.key !== ']') return;
    flat = Math.max(0, Math.min(view.flats() - 1, flat + (e.key === '[' ? 1 : -1)));
    view.set_flat(flat);
    document.title = `flat ${flat}`;
  });
}
