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

// A view of the scene on a canvas that has no context yet, and the adapter's name, which wgpu leaves blank on the
// web; throws with the reason the GPU path is not taken.
export async function open(canvas, scene, size) {
  const m = await glue();
  let view;
  try {
    view = await m.GpuView.create(canvas, scene, size, EXTRA);
  } catch (e) {
    throw new Error(e?.message ?? String(e));
  }
  const info = (await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' }))?.info;
  const name = [info?.vendor, info?.architecture].filter(Boolean).join(' ') || 'unnamed adapter';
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
