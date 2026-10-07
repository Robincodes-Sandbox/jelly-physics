// Viewer shell: one scene at the 1.5 cm play pixel (ADR 0015), stepped at 60 ticks a simulated second, with the
// pointer as a tool. When the ticks cost more than real time, simulated time slows and the status line says so; no
// tick is skipped. The three-size comparison lives in the report. The GPU solver runs the scenes it takes when the
// browser has WebGPU (gpu.js); everything else runs the CPU reference in wasm.

import * as gpu from './gpu.js';

const SIZE = 0.015;
const TICK_S = 1 / 60;
const BUDGET_MS = 12;
// A held pointer pours one row a tick: at 60 rows/s and 1.5 cm the stream leaves at 0.9 m/s, a tap running.
const ROWS_PER_S = 60;
const FAMILY = ['solid', 'liquid', 'granular'];

// Threads need a cross-origin isolated page (COOP and COEP headers) for shared memory: then the threaded build
// (ADR 0024), its pool of web workers sized by ?threads=n, default 4 (natively four beat ten, ADR 0021). Otherwise,
// or with ?threads=1, the single-threaded jp.wasm, instantiated from bytes so a server without the application/wasm
// type still works. Both run the same bits.
const want = Number(new URLSearchParams(location.search).get('threads') ?? Math.min(4, navigator.hardwareConcurrency || 1));
async function load() {
  if (self.crossOriginIsolated && want > 1) {
    try {
      const mt = await import('./mt/jp_web.js');
      const exports = await mt.default({ module_or_path: new URL('mt/jp_web_bg.wasm', import.meta.url) });
      await mt.initThreadPool(want);
      return [exports, want];
    } catch (e) {
      console.warn('threaded build failed, falling back:', e);
    }
  }
  const res = await fetch('viewer/jp.wasm');
  if (!res.ok || res.headers.get('content-type')?.startsWith('text/html')) {
    document.getElementById('status').textContent = 'viewer/jp.wasm missing: build the web crate';
    throw new Error('jp.wasm missing');
  }
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  return [instance.exports, 1];
}
const [jp, THREADS] = await load();
const $ = (id) => document.getElementById(id);
const METRICS = new URLSearchParams(location.search).get('metrics') === '1';
const metrics = METRICS ? await import('./metrics.js').then((m) => m.create(jp)) : { n: 0 };
const { record, plot } = metrics;
if (METRICS) $('csv').hidden = false;
$('csv').onclick = () => download(metrics.csv(), `${stem()}-metrics.csv`);

let pane = null;
// Why the last scene is not on the GPU path, for the status line; and a counter that lets a later start win.
let gpuWhy = '';
let starting = 0;
let paused = false;
let owed = 0;
let last = performance.now();
let simSpent = 0, realSpent = 0;
let material = 0;
// World pixels for the CPU path, canvas pixels (cx, cy, from the top left) for the GPU one.
const pointer = { x: 0, y: 0, cx: 0, cy: 0, down: false, erase: false, lx: 0, ly: 0, grab: false, rect: null };

function materialName(h, id) {
  const ptr = jp.jp_material_name(h, id);
  return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, jp.jp_name_len()).slice());
}

// The GPU path pours water and nothing else.
function palette(h, waterOnly) {
  const box = $('palette');
  box.replaceChildren();
  for (let id = 1; id <= jp.jp_material_count(h); id++) {
    if (waterOnly && materialName(h, id) !== 'water') continue;
    const b = document.createElement('button');
    const c = jp.jp_material_colour(h, id).toString(16).padStart(6, '0');
    b.innerHTML = `<i style="background:#${c}"></i>${materialName(h, id)}`;
    b.title = FAMILY[jp.jp_material_family(h, id)] ?? '';
    b.onclick = () => { material = id; for (const x of box.children) x.classList.toggle('on', x === b); };
    box.append(b);
    if (material === 0 ? materialName(h, id) === 'water' : material === id) b.click();
  }
}

// A viewer from the scene list, or from a save file's bytes (ADR 0031). A save always runs on the CPU path.
async function start(bytes) {
  const run = ++starting;
  pane?.view?.free();
  pane = null;
  jp.jp_reset();
  let h;
  if (bytes instanceof ArrayBuffer) {
    new Uint8Array(jp.memory.buffer, jp.jp_inbox(bytes.byteLength), bytes.byteLength).set(new Uint8Array(bytes));
    h = jp.jp_load();
    if (h === 0xffffffff) {
      const msg = new TextDecoder().decode(new Uint8Array(jp.memory.buffer, jp.jp_error(), jp.jp_error_len()).slice());
      $('status').textContent = `load failed: ${msg}`;
      bytes = null;
    } else {
      $('scene').value = String(jp.jp_scene(h));
    }
  }
  if (!(bytes instanceof ArrayBuffer)) h = jp.jp_create(Number($('scene').value), SIZE);
  $('panes').replaceChildren();
  jp.jp_render(h);
  const w = jp.jp_width(h), ht = jp.jp_height(h);
  let scale = 1;
  const div = document.createElement('div');
  div.className = 'pane';
  const label = document.createElement('div');
  label.className = 'label';
  let canvas = document.createElement('canvas');
  canvas.width = w; canvas.height = ht;
  div.append(label, canvas);
  if (METRICS) div.append(metrics.canvas, metrics.line);
  $('panes').append(div);
  // On the GPU path the canvas is the surface, at device pixels: the solver letterboxes the world into it.
  let view = null, adapter = '';
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const surface = () => [Math.round(canvas.getBoundingClientRect().width * dpr), Math.round(canvas.getBoundingClientRect().height * dpr)];
  if ($('path').value === 'webgpu' && !METRICS && !(bytes instanceof ArrayBuffer)) {
    canvas.style.width = `${w}px`; canvas.style.height = `${ht}px`;
    try {
      ({ view, name: adapter } = await gpu.open(canvas, Number($('scene').value), SIZE));
      gpuWhy = '';
    } catch (e) {
      gpuWhy = e.message.split('\n')[0];
      // A canvas holds one kind of context for good; the CPU path draws on a fresh one.
      const fresh = document.createElement('canvas');
      fresh.width = w; fresh.height = ht;
      canvas.replaceWith(fresh);
      canvas = fresh;
    }
    if (run !== starting) { view?.free(); return; }
  } else if ($('path').value === 'webgpu') {
    gpuWhy = METRICS ? 'metrics record on the CPU path' : 'a save loads on the CPU path';
  }
  canvas.ondragover = (e) => e.preventDefault();
  canvas.ondrop = (e) => { e.preventDefault(); e.dataTransfer.files[0]?.arrayBuffer().then(start); };
  // Whole screen pixels per world pixel, the largest that fits the window both ways.
  const fit = () => {
    const room = window.innerHeight - canvas.getBoundingClientRect().top + window.scrollY - 24;
    scale = Math.max(1, Math.floor(Math.min((window.innerWidth - 44) / w, room / ht)));
    canvas.style.width = `${w * scale}px`; canvas.style.height = `${ht * scale}px`;
    if (METRICS) metrics.canvas.width = w * scale;
    if (view) {
      [canvas.width, canvas.height] = surface();
      view.resize(canvas.width, canvas.height);
    }
  };
  fit();
  window.onresize = fit;
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    pointer.x = jp.jp_view_x0(h) + Math.floor((e.clientX - r.left) / scale);
    pointer.y = jp.jp_view_y0(h) + ht - 1 - Math.floor((e.clientY - r.top) / scale);
    pointer.cx = (e.clientX - r.left) * canvas.width / r.width;
    pointer.cy = (e.clientY - r.top) * canvas.height / r.height;
  };
  canvas.oncontextmenu = (e) => e.preventDefault();
  // Pressed on a body, the pointer is a hand; with a solid in body mode it draws the body's rectangle.
  canvas.onpointerdown = (e) => {
    canvas.setPointerCapture(e.pointerId);
    pointer.down = true; pointer.erase = e.button === 2 || e.shiftKey; at(e);
    pointer.lx = pointer.x; pointer.ly = pointer.y;
    if (view) return;
    pointer.grab = !pointer.erase && jp.jp_grab(h, pointer.x, pointer.y) === 1;
    const solid = jp.jp_material_family(h, material) === 0;
    pointer.rect = !pointer.erase && !pointer.grab && solid && $('solid').value === 'body' ? [pointer.x, pointer.y] : null;
  };
  canvas.onpointermove = at;
  canvas.onpointerup = () => {
    if (pointer.grab) jp.jp_release(h);
    if (pointer.rect) {
      const [x0, y0, x1, y1] = box();
      jp.jp_body(h, material, x0, y0, x1, y1);
    }
    pointer.down = false; pointer.grab = false; pointer.rect = null;
  };
  pane = { h, w, ht, label, view, adapter, ctx: view ? null : canvas.getContext('2d'), t: 0, ms: 0 };
  metrics.n = 0;
  palette(h, !!view);
  $('save').disabled = !!view;
  $('hint').textContent = view ? HINT_GPU : HINT_CPU;
  owed = 0; simSpent = 0; realSpent = 0;
  if (!view) draw();
}
// From the console or a probe: jpDebug.lose() destroys the GPU device, as a driver reset would.
globalThis.jpDebug = { lose: () => pane?.view?.lose() };
const HINT_CPU = 'drag: pour, paint ground, or draw a body  drag a body: carry or throw it  right-drag or shift-drag: erase';
const HINT_GPU = 'drag: pour water  right-drag or shift-drag: push it';

// The rectangle from the press to the pointer, both pixels included: x0, y0, x1, y1 with the ends exclusive.
function box() {
  const [ax, ay] = pointer.rect;
  return [Math.min(ax, pointer.x), Math.min(ay, pointer.y), Math.max(ax, pointer.x) + 1, Math.max(ay, pointer.y) + 1];
}

// The pointer's command for the coming tick: move the hand, erase a square, paint solid ground, or pour loose
// matter. Erase and paint are stamped along the path since the last tick, half a brush apart, so a fast drag leaves
// no gaps; a pour is a rate, so it runs from where the pointer is. A body's rectangle waits for the release.
function tool(h) {
  if (!pointer.down || pointer.rect) return;
  if (pointer.grab) { jp.jp_hand(h, pointer.x, pointer.y); return; }
  const r = Number($('brush').value);
  const solid = jp.jp_material_family(h, material) === 0;
  if (!pointer.erase && !solid) {
    jp.jp_pour(h, material, pointer.x - (r >> 1), pointer.y, r, ROWS_PER_S);
    return;
  }
  const dx = pointer.x - pointer.lx, dy = pointer.y - pointer.ly;
  const n = Math.max(1, Math.ceil(Math.hypot(dx, dy) / Math.max(1, r / 2)));
  for (let i = 1; i <= n; i++) {
    const x0 = Math.round(pointer.lx + dx * i / n) - (r >> 1), y0 = Math.round(pointer.ly + dy * i / n) - (r >> 1);
    if (pointer.erase) jp.jp_erase(h, x0, y0, x0 + r, y0 + r);
    else jp.jp_fill(h, material, x0, y0, x0 + r, y0 + r);
  }
  pointer.lx = pointer.x; pointer.ly = pointer.y;
}

function draw() {
  const p = pane;
  const ptr = jp.jp_render(p.h);
  const px = new Uint8ClampedArray(jp.memory.buffer, ptr, p.w * p.ht * 4);
  p.ctx.putImageData(new ImageData(new Uint8ClampedArray(px), p.w, p.ht), 0, 0);
  if (pointer.rect) {
    const [x0, y0, x1, y1] = box();
    p.ctx.strokeStyle = '#e6e7ea';
    p.ctx.lineWidth = 1;
    p.ctx.strokeRect(x0 - jp.jp_view_x0(p.h) + 0.5, p.ht - (y1 - jp.jp_view_y0(p.h)) + 0.5, x1 - x0 - 1, y1 - y0 - 1);
  }
  const world = `${(p.w * SIZE).toFixed(2)} x ${(p.ht * SIZE).toFixed(2)} m`;
  p.label.textContent = `${SIZE * 100} cm pixels  ${world}  t ${p.t.toFixed(2)} s  ${jp.jp_particles(p.h)} particles  ${jp.jp_bodies(p.h)} bodies  ${p.ms.toFixed(1)} ms/tick`;
}

// Frames drawn in the last whole second, for the status line.
let fps = 0, frames = 0, fpsFrom = 0;
// Per frame, smoothed: ms in ticks, ms drawing, and the whole frame's interval, so time spent outside both shows.
let stepMs = 0, drawMs = 0, frameMs = 16.7;

function frame(now) {
  const real = Math.min((now - last) / 1000, 0.1);
  frameMs = 0.9 * frameMs + 0.1 * (now - last);
  last = now;
  frames++;
  if (now - fpsFrom >= 1000) { fps = Math.round(frames * 1000 / (now - fpsFrom)); frames = 0; fpsFrom = now; }
  if (pane?.view) {
    gpuFrame(real);
  } else if (!paused && pane) {
    owed += real;
    const t0 = performance.now();
    let stepped = 0;
    while (owed >= TICK_S && performance.now() - t0 < BUDGET_MS) {
      const a = performance.now();
      tool(pane.h);
      pane.t = jp.jp_step(pane.h);
      const ms = performance.now() - a;
      pane.ms = 0.9 * pane.ms + 0.1 * ms;
      if (METRICS) record(pane.h, ms);
      owed -= TICK_S;
      stepped++;
    }
    stepMs = 0.9 * stepMs + 0.1 * (performance.now() - t0);
    // Work we could not do in time is not owed later: simulated time runs slower instead.
    if (owed > TICK_S) owed = 0;
    simSpent += stepped * TICK_S; realSpent += real;
    const rate = realSpent > 0 ? simSpent / realSpent : 1;
    const why = gpuWhy ? `  (not webgpu: ${gpuWhy})` : '';
    $('status').textContent = `physics v${jp.jp_physics_version()}  cpu wasm${why}  ${THREADS} thread${THREADS > 1 ? 's' : ''}  sim/real ${rate.toFixed(2)}  ${fps} fps  frame ${frameMs.toFixed(1)} = step ${stepMs.toFixed(1)} + draw ${drawMs.toFixed(1)} + other ${Math.max(0, frameMs - stepMs - drawMs).toFixed(1)} ms`;
    const d = performance.now();
    draw();
    if (METRICS) plot();
    drawMs = 0.9 * drawMs + 0.1 * (performance.now() - d);
    if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  }
  requestAnimationFrame(frame);
}

// Up to two ticks a frame, each submitted on its own, then one picture. The GPU's time is not visible from here:
// when it falls behind, frames come further apart and sim/real drops. A failure goes to the CPU path.
function gpuFrame(real) {
  const p = pane;
  let ticks = 0;
  if (!paused) {
    owed += real;
    ticks = Math.min(2, Math.floor(owed / TICK_S));
    owed -= ticks * TICK_S;
    if (owed > TICK_S) owed = 0;
  }
  let why = null;
  try {
    p.view.frame(ticks, pointer.cx, pointer.cy, pointer.down && !pointer.erase, pointer.down && pointer.erase, Number($('brush').value));
    why = p.view.failed() ?? null;
  } catch (e) {
    why = e?.message ?? String(e);
  }
  if (why) {
    console.warn('webgpu failed, falling back:', why);
    gpuWhy = why.split('\n')[0];
    $('path').value = 'cpu';
    start();
    return;
  }
  simSpent += ticks * TICK_S; realSpent += real;
  const rate = realSpent > 0 ? simSpent / realSpent : 1;
  if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  p.t = p.view.seconds();
  $('status').textContent = `physics v${jp.jp_physics_version()}  webgpu ${p.adapter}  sim/real ${rate.toFixed(2)}  ${fps} fps  frame ${frameMs.toFixed(1)} ms  substeps ${p.view.substeps()}  vmax ${p.view.vmax().toFixed(2)} m/s`;
  const world = `${(p.w * SIZE).toFixed(2)} x ${(p.ht * SIZE).toFixed(2)} m`;
  p.label.textContent = `${SIZE * 100} cm pixels  ${world}  t ${p.t.toFixed(2)} s  ${p.view.particles()} particles  gpu solver`;
}

// tools/watch.sh rewrites build.txt after each rebuild; reload onto it, keeping the scene.
let build = null;
setInterval(async () => {
  const r = await fetch('viewer/build.txt', { cache: 'no-store' }).catch(() => null);
  if (!r?.ok || r.headers.get('content-type')?.startsWith('text/html')) return;
  const b = await r.text();
  if (build !== null && b !== build) {
    sessionStorage.setItem('jp-scene', $('scene').value);
    sessionStorage.setItem('jp-path', $('path').value);
    location.reload();
  }
  build = b;
}, 1000);
const kept = sessionStorage.getItem('jp-scene');
if (kept !== null) $('scene').value = kept;
// ?gpu=0 forces the CPU path; otherwise WebGPU is asked for first.
const keptPath = sessionStorage.getItem('jp-path');
$('path').value = new URLSearchParams(location.search).get('gpu') === '0' ? 'cpu' : keptPath ?? 'webgpu';

// Save: the whole state as a file to load back here or hand to `jp state`. The file is named for scene and tick.
function download(blob, name) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function stem() {
  const tick = new Float64Array(jp.memory.buffer, jp.jp_metrics(pane.h), 1)[0];
  return `jp-${$('scene').selectedOptions[0].text.replace(/ /g, '-')}-t${tick}`;
}
$('save').onclick = () => {
  const n = jp.jp_save(pane.h);
  download(new Blob([new Uint8Array(jp.memory.buffer, jp.jp_saved(pane.h), n).slice()]), `${stem()}.jpstate`);
};
$('load').onclick = () => $('file').click();
$('file').onchange = (e) => { e.target.files[0]?.arrayBuffer().then(start); e.target.value = ''; };

$('scene').onchange = () => start();
$('restart').onclick = () => start();
$('path').onchange = () => { gpuWhy = ''; start(); };
$('pause').onclick = () => { paused = !paused; $('pause').textContent = paused ? 'resume' : 'pause'; };
start();
requestAnimationFrame(frame);
