// Viewer shell: one scene at the 1.5 cm play pixel (ADR 0015), stepped at 60 ticks a simulated second, with the
// pointer as a tool. When the ticks cost more than real time, simulated time slows and the status line says so; no
// tick is skipped. The three-size comparison lives in the report. The GPU solver runs the scenes it takes when the
// browser has WebGPU (gpu.js); everything else runs the CPU reference in wasm.

import * as gpu from './gpu.js';
import * as cpu from './cpu.js';
import { along, Stroke, drawOverlay, download, HINT } from './tools.js';
import { openRadial } from './radial.js';
import * as phone from './phone.js';
import { STARTS, apply } from './starts.js';
import * as session from './session.js';
import { Replay } from './record.js';
import * as prefs from './prefs.js';
import * as hose from './hose.js';
import * as cursor from './cursor.js';
import * as film from './frames.js';
import * as backdrop from './backdrop.js';

// The sandbox's pixels per play pixel (the pixel select; other scenes 1) and their size: the box keeps its metres.
let DENSITY = 1, SIZE = 0.015;
const brushPx = () => Number($('brush').value) * DENSITY;
const WHEEL_STEP_PX = 60;
let wheel = 0;
const TICK_S = 1 / 60, BUDGET_MS = 12;
// A held pointer pours one row a tick: at 60 rows/s and 1.5 cm the stream leaves at 0.9 m/s, a tap running.
const ROWS_PER_S = 60;
const FAMILY = ['solid', 'liquid', 'granular'];

// ?threads=n sizes the CPU build's pool, default 4; ?threads=1 takes the single-threaded build (cpu.js).
const want = Number(new URLSearchParams(location.search).get('threads') ?? Math.min(4, navigator.hardwareConcurrency || 1));
const [jp, THREADS] = await cpu.load(want).catch((e) => {
  document.getElementById('status').textContent = e.message;
  throw e;
});
const $ = (id) => document.getElementById(id);
phone.setup();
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
// The tool mode (tools.js), the material picked in each, the draw brush's shape, the stroke being drawn and the
// overlay it shows on; the overlay redraws when `dirty`.
const saved = prefs.load();
hose.init(saved.hose);
let mode = saved.mode ?? 'drop', shape = 'circle', stroke = null, over = null, dirty = true;
const picked = { drop: 0, draw: 0, erase: 0 };
// The saved picks are names; they become ids once a scene's materials exist.
const savedPicks = { ...saved.picked };
// The heat tool's direction (ADR 0048): 1 warms, -1 cools; 0 lights fire (ADR 0074).
let heatSign = saved.heat ?? 1;
const HEAT = [[1, 'warm', '#e0702a'], [-1, 'cool', '#3a6ee8'], [0, 'fire', '#f5b02a']];
// World pixels for the CPU path, canvas pixels (cx, cy, from the top left) for the GPU one.
const pointer = { x: 0, y: 0, cx: 0, cy: 0, down: false, erase: false, push: false, lx: 0, ly: 0, grab: false, rect: null, inside: false };

function materialName(h, id) {
  const ptr = jp.jp_material_name(h, id);
  return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, jp.jp_name_len()).slice());
}

// The mode's materials. The GPU path takes the thin liquids (ADR 0037) and the grains (ADR 0038), and draws solids
// as well; a solid drawn there is ground until bodies reach the GPU (ADR 0036). On the CPU path a dropped solid is a
// body drawn as a rectangle.
const GPU_LIQUIDS = ['water', 'brine', 'oil', 'crude', 'honey', 'tar', 'lava', 'sand', 'gravel', 'soil', 'snow'];
function offered(h, id, gpuPath, m = mode) {
  const liquid = GPU_LIQUIDS.includes(materialName(h, id)), solid = jp.jp_material_family(h, id) === 0;
  if (!gpuPath) return true;
  return m === 'draw' ? liquid || solid : liquid;
}
function materialId(h, name) {
  for (let id = 1; id <= jp.jp_material_count(h); id++) if (materialName(h, id) === name) return id;
  return 0;
}
function palette(h, gpuPath) {
  const box = $('palette');
  box.replaceChildren();
  if (mode === 'erase') return;
  if (mode === 'heat') {
    for (const [sign, name, c] of HEAT) {
      const b = document.createElement('button');
      b.innerHTML = `<i style="background:${c}"></i>${name}`;
      b.onclick = () => { heatSign = sign; for (const x of box.children) x.classList.toggle('on', x === b); };
      b.classList.toggle('on', sign === heatSign);
      box.append(b);
    }
    return;
  }
  material = picked[mode];
  for (let id = 1; id <= jp.jp_material_count(h); id++) {
    if (!offered(h, id, gpuPath)) continue;
    const b = document.createElement('button');
    const c = jp.jp_material_colour(h, id).toString(16).padStart(6, '0');
    b.innerHTML = `<i style="background:#${c}"></i>${materialName(h, id)}`;
    b.title = FAMILY[jp.jp_material_family(h, id)] ?? '';
    b.onclick = () => {
      if (mode === 'drop') hose.swap(material && materialName(h, material), materialName(h, id));
      material = picked[mode] = id; dirty = true; for (const x of box.children) x.classList.toggle('on', x === b);
    };
    box.append(b);
    if (material === id) b.click();
  }
  if (!box.querySelector('.on')) ([...box.children].find((b) => b.textContent === 'water') ?? box.firstChild)?.click();
}

// A viewer from the scene list, or from a save file's bytes (ADR 0031). A save always runs on the CPU path.
async function start(bytes) {
  gpuRun = 0; slow = 0; fastFor = 0;
  DENSITY = $('scene').value === '3' && !(bytes instanceof ArrayBuffer) ? Number($('density').value) : 1; SIZE = 0.015 / DENSITY;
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
  // The overlay shows the brush and the stroke being drawn, at view pixels over the scene.
  const holder = document.createElement('div');
  holder.className = 'view';
  over = document.createElement('canvas');
  over.className = 'over';
  over.width = w; over.height = ht;
  holder.append(canvas, over);
  div.append(label, holder);
  if (METRICS) div.append(metrics.canvas, metrics.line);
  $('panes').append(div);
  // On the GPU path the canvas is the surface, at device pixels: the solver letterboxes the world into it.
  let view = null, adapter = '';
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const surface = () => [Math.round(canvas.getBoundingClientRect().width * dpr), Math.round(canvas.getBoundingClientRect().height * dpr)];
  if ($('path').value === 'webgpu' && !METRICS && !(bytes instanceof ArrayBuffer)) {
    canvas.style.width = `${w}px`; canvas.style.height = `${ht}px`;
    try {
      ({ view, name: adapter } = await gpu.open(canvas, Number($('scene').value), SIZE, DENSITY));
      if (run === starting) gpuWhy = '';
    } catch (e) {
      if (run === starting) gpuWhy = e.message.split('\n')[0];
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
  // A replay feeds the recorded calls to the bare view, its surface size among them; otherwise every call is logged.
  const replay = view && replaying ? new Replay(replaying, replaying.meta.to) : null;
  if (!replay) view = session.begin(view, canvas, { scene: Number($('scene').value), start: $('start').value, path: view ? 'webgpu' : 'cpu', adapter, size_m: SIZE, dpr, physics: jp.jp_physics_version(), build, agent: navigator.userAgent });
  canvas.ondragover = (e) => e.preventDefault();
  canvas.ondrop = (e) => { e.preventDefault(); e.dataTransfer.files[0]?.arrayBuffer().then(start); };
  // Whole screen pixels per world pixel, the largest that fits the window both ways.
  const fit = () => {
    const room = window.innerHeight - canvas.getBoundingClientRect().top + window.scrollY - 24;
    const side = $('tools').getBoundingClientRect().width + 14;
    scale = Math.max(1, Math.floor(Math.min((window.innerWidth - 44 - side) / w, room / ht) * DENSITY)) / DENSITY;
    // A phone fills the screen at whatever scale fits, whole pixels or not.
    if (phone.on) scale = Math.min(window.innerWidth / w, window.innerHeight / ht);
    canvas.style.width = `${w * scale}px`; canvas.style.height = `${ht * scale}px`;
    over.style.width = canvas.style.width; over.style.height = canvas.style.height;
    if (METRICS) metrics.canvas.width = w * scale;
    if (view && !replay) {
      [canvas.width, canvas.height] = surface();
      view.resize(canvas.width, canvas.height);
    }
  };
  fit();
  window.onresize = fit;
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    const k = phone.on ? r.width / w : scale;
    pointer.x = jp.jp_view_x0(h) + Math.floor((e.clientX - r.left) / k);
    pointer.y = jp.jp_view_y0(h) + ht - 1 - Math.floor((e.clientY - r.top) / k);
    pointer.cx = (e.clientX - r.left) * canvas.width / r.width;
    pointer.cy = (e.clientY - r.top) * canvas.height / r.height;
  };
  canvas.oncontextmenu = (e) => e.preventDefault();
  // The wheel steps the brush through its sizes: up larger, down smaller. A trackpad sends many small events a swipe,
  // so the travel is summed and a size taken each WHEEL_STEP_PX; a mouse's line clicks step one each.
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    wheel = e.deltaMode === 0 ? wheel + e.deltaY : Math.sign(e.deltaY) * WHEEL_STEP_PX;
    const n = Math.trunc(wheel / WHEEL_STEP_PX);
    if (!n) return;
    wheel -= n * WHEEL_STEP_PX;
    const s = $('brush');
    s.selectedIndex = Math.max(0, Math.min(hose.top(s), s.selectedIndex - n));
    dirty = true;
  }, { passive: false });
  // In drop mode on the CPU path, pressed on a body the pointer is a hand, and with a solid it draws a body's
  // rectangle. In draw mode the stroke grows until the release, and then becomes its material.
  canvas.onpointerdown = (e) => {
    if (e.button === 2) { radial(e.clientX, e.clientY, h); return; }
    canvas.setPointerCapture(e.pointerId);
    pointer.down = true; pointer.erase = mode === 'erase' || e.shiftKey || phone.erasing(); pointer.push = e.altKey; at(e);
    pointer.lx = pointer.x; pointer.ly = pointer.y;
    if (view || mode !== 'drop') return;
    pointer.grab = !pointer.erase && jp.jp_grab(h, pointer.x, pointer.y) === 1;
    const solid = jp.jp_material_family(h, material) === 0;
    pointer.rect = !pointer.erase && !pointer.grab && solid ? [pointer.x, pointer.y] : null;
  };
  canvas.onpointermove = (e) => { at(e); dirty = true; };
  canvas.onpointerenter = () => { pointer.inside = true; dirty = true; };
  canvas.onpointerleave = () => { pointer.inside = false; dirty = true; };
  canvas.onpointerup = () => {
    if (pointer.grab) jp.jp_release(h);
    if (pointer.rect) {
      const [x0, y0, x1, y1] = box();
      jp.jp_body(h, material, x0, y0, x1, y1);
    }
    // On the GPU path a solid drawn falls as one object, unless drawn in place as ground.
    const object = view && !$('inplace').checked && jp.jp_material_family(h, material) === 0;
    if (stroke.any && object) {
      const s = stroke.take();
      if (s) view.body(material, s.x0, s.y0, s.w, s.h, s.mask);
      dirty = true;
    } else if (stroke.any) {
      stroke.commit((x0, y0, x1, y1) => view ? view.paint(material, x0, y0, x1, y1) : jp.jp_fill(h, material, x0, y0, x1, y1));
      dirty = true;
    }
    pointer.down = false; pointer.grab = false; pointer.rect = null; pointer.erase = false; dirty = true;
  };
  pane = { h, w, ht, label, view, adapter, canvas, replay, ctx: view ? null : canvas.getContext('2d'), t: 0, ms: 0 };
  if (view && $('temp').checked) view.temperature_view(true);
  metrics.n = 0;
  stroke = new Stroke(jp.jp_view_x0(h), jp.jp_view_y0(h), w, ht);
  dirty = true;
  for (const [m, n] of Object.entries(savedPicks)) { const id = materialId(h, n); if (id) picked[m] = id; delete savedPicks[m]; }
  setMode(mode);
  $('save').disabled = !!view;
  $('start').hidden = $('density').hidden = $('scene').value !== '3';
  if ($('scene').value === '3' && !(bytes instanceof ArrayBuffer) && !replay) {
    apply($('start').value, (n) => materialId(h, n),
      (m, x0, y0, x1, y1) => view ? view.paint(m, x0, y0, x1, y1) : jp.jp_fill(h, m, x0, y0, x1, y1),
      (m, x0, y0, bw, bh) => view ? view.body(m, x0, y0, bw, bh, new Uint8Array(bw * bh).fill(1)) : jp.jp_body(h, m, x0, y0, x0 + bw, y0 + bh), DENSITY);
  }
  owed = 0; simSpent = 0; realSpent = 0; behindFor = 0;
  backdrop.attach(canvas, view, w / DENSITY, ht / DENSITY); if (!view) draw();
}
// From the console or a probe: jpDebug.lose() destroys the GPU device, as a driver reset would.
globalThis.jpDebug = { lose: () => pane?.view?.lose(), view: () => pane?.view };

// The right button's menu at the pointer: a mode, then one of its materials.
function radial(x, y, h) {
  const gpuPath = !!pane?.view;
  const items = (m) => {
    const list = [];
    if (m === 'heat') return HEAT;
    for (let id = 1; m !== 'erase' && id <= jp.jp_material_count(h); id++) {
      if (offered(h, id, gpuPath, m)) list.push([id, materialName(h, id), `#${jp.jp_material_colour(h, id).toString(16).padStart(6, '0')}`]);
    }
    return list;
  };
  openRadial(x, y, [['drop', gpuPath ? 'hose' : 'drop'], ['draw', 'draw'], ['erase', 'erase'], ['heat', 'heat']], items,
    choose, [mode, mode === 'heat' ? heatSign : material]);
}

function choose(m, id) {
  if (m === 'heat') heatSign = id; else picked[m] = id;
  setMode(m);
}

// A hotkey's target (prefs.js) taken as a click on it would.
function activate(t) {
  const [kind, m, name] = t.split(':');
  if (kind === 'mode') { setMode(m); return; }
  if (m === 'heat') { const sign = HEAT.find((x) => x[1] === name)?.[0]; if (sign !== undefined) choose(m, sign); return; }
  const id = pane ? materialId(pane.h, name) : 0;
  if (id && offered(pane.h, id, !!pane.view, m)) choose(m, id);
}

// The mode's buttons, palette, shape row and hint.
function setMode(m) {
  mode = m;
  $('m-drop').classList.toggle('on', m === 'drop');
  $('m-drop').textContent = pane?.view ? 'hose' : 'drop';
  $('m-draw').classList.toggle('on', m === 'draw');
  $('m-erase').classList.toggle('on', m === 'erase');
  $('m-heat').classList.toggle('on', m === 'heat');
  $('shapes').hidden = m === 'drop' || m === 'heat';
  $('inplace-row').hidden = m !== 'draw' || !pane?.view;
  if (pane) palette(pane.h, !!pane.view);
  $('hint').textContent = HINT[m][pane?.view ? 'gpu' : 'cpu'];
  hose.sizes(m === 'drop'); dirty = true;
}
function setShape(s) {
  shape = s;
  $('s-circle').classList.toggle('on', s === 'circle');
  $('s-square').classList.toggle('on', s === 'square');
  dirty = true;
}
$('m-drop').onclick = () => setMode('drop');
$('m-draw').onclick = () => setMode('draw');
$('m-erase').onclick = () => setMode('erase');
$('m-heat').onclick = () => setMode('heat');
$('temp').onchange = () => pane?.view?.temperature_view($('temp').checked);
$('s-circle').onclick = () => setShape('circle');
$('s-square').onclick = () => setShape('square');
for (const r of [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128]) $('brush').add(new Option(`${r} px`, r, false, r === 8));
if (saved.brush && [...$('brush').options].some((o) => o.value === saved.brush)) $('brush').value = saved.brush;
$('temp').checked = !!saved.temp;
$('inplace').checked = !!saved.inplace;
$('brush').onchange = () => { dirty = true; };
for (const n of Object.keys(STARTS)) $('start').add(new Option(n, n));
setShape(saved.shape ?? 'circle');
addEventListener('keydown', (e) => {
  if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey) return;
  if (hose.key(e, mode === 'drop' && !!pane?.view)) { dirty = true; return; }
  if (e.key === 'q') setMode('drop');
  if (e.key === 'w') setMode('draw');
  if (e.key === 'x') setMode('erase');
  if (e.key === 'h') setMode('heat');
  if (e.key === 't') { $('temp').checked = !$('temp').checked; pane?.view?.temperature_view($('temp').checked); }
  // The overlay (ADR 0074): o steps none, temperature, pressure, on either path.
  if (e.key === 'o' && pane) { pane.overlay = ((pane.overlay ?? 0) + 1) % 3; if (pane.view) pane.view.set_overlay(pane.overlay); else jp.jp_overlay(pane.h, pane.overlay); dirty = true; }
  if (e.key === 'e') $('inplace').checked = !$('inplace').checked;
});

// The overlay, when something on it changed.
function overlay() {
  if (!dirty || !over || !pane) return;
  dirty = false;
  const r = brushPx();
  hose.gauge(pane.view, mode === 'drop', r, material);
  const at = pointer.inside && !pointer.rect ? [pointer.x, pointer.y] : null;
  const marks = at && pane.view && mode === 'drop' ? hose.arrow(at, r) : [];
  drawOverlay(over.getContext('2d'), stroke, jp.jp_material_colour(pane.h, material), at, r, mode === 'drop' && !pointer.erase ? 'square' : mode === 'drop' || mode === 'heat' ? 'circle' : shape, marks);
}

// The draw stroke and the eraser along the path since the last tick; true when the pointer was used so.
function brush(erase) {
  const r = brushPx();
  const s = mode === 'drop' || mode === 'heat' ? 'circle' : shape;
  if (pointer.erase) {
    along(pointer.lx, pointer.ly, pointer.x, pointer.y, r, s, erase);
  } else {
    along(pointer.lx, pointer.ly, pointer.x, pointer.y, r, s, (x0, y0, x1, y1) => stroke.add(x0, y0, x1, y1));
    dirty = true;
  }
  pointer.lx = pointer.x; pointer.ly = pointer.y;
}

// The rectangle from the press to the pointer, both pixels included: x0, y0, x1, y1 with the ends exclusive.
function box() {
  const [ax, ay] = pointer.rect;
  return [Math.min(ax, pointer.x), Math.min(ay, pointer.y), Math.max(ax, pointer.x) + 1, Math.max(ay, pointer.y) + 1];
}

// The pointer's command for the coming tick: move the hand, pour, or brush the stroke or the eraser along the path.
// A pour is a rate, so it runs from where the pointer is. A body's rectangle waits for the release.
function tool(h) {
  if (!pointer.down || pointer.rect) return;
  if (pointer.grab) { jp.jp_hand(h, pointer.x, pointer.y); return; }
  if (mode === 'draw' || pointer.erase) { brush((x0, y0, x1, y1) => jp.jp_erase(h, x0, y0, x1, y1)); return; }
  if (mode === 'heat') return;
  const r = brushPx();
  jp.jp_pour(h, material, pointer.x - (r >> 1), pointer.y, r, ROWS_PER_S * DENSITY);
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

// Frames drawn and ticks stepped in the last whole second, for the status line and the phone's readout.
let fps = 0, frames = 0, fpsFrom = 0, tps = 0, ticked = 0;
// Per frame, smoothed: ms in ticks, ms drawing, and the whole frame's interval, so time spent outside both shows.
let stepMs = 0, drawMs = 0, frameMs = 16.7;

function frame(now) {
  const gap = (now - last) / 1000;
  const real = Math.min(gap, 0.1);
  frameMs = 0.9 * frameMs + 0.1 * (now - last);
  last = now;
  frames++;
  if (now - fpsFrom >= 1000) {
    fps = Math.round(frames * 1000 / (now - fpsFrom));
    tps = Math.round(ticked * 1000 / (now - fpsFrom));
    frames = 0; ticked = 0; fpsFrom = now;
  }
  phone.show(fps, tps);
  if (pane?.view) {
    gpuFrame(real, gap);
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
      ticked++;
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
    session.after(null, fps);
    if (METRICS) plot();
    drawMs = 0.9 * drawMs + 0.1 * (performance.now() - d);
    if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  }
  // Paused, the stroke and the eraser still follow the pointer.
  if (pane && !pane.view && paused && (mode === 'draw' || pointer.erase)) tool(pane.h);
  overlay(); if (pane) cursor.draw(mode, material ? jp.jp_material_colour(pane.h, material) : 0, pointer.inside, pointer.down, pointer.erase, heatSign);
  requestAnimationFrame(frame);
}

// Up to two ticks a frame, each submitted on its own, then one picture. The GPU's time is not visible from here:
// when it falls behind, frames come further apart and sim/real drops. Behind for BEHIND_S, the frame takes one tick,
// so the pointer stays live while simulated time slows, and the status line says so. A failure goes to the CPU path.
const BEHIND_RATE = 0.8, BEHIND_S = 3;
let behindFor = 0;
// The guard (docs/learnings/gpu-hangs.md): a GPU stuck on one frame can freeze the whole machine, so the run pauses
// and says why, before the next frame asks for more, on two frames in a row over STALL_S apart while the tab is in
// view; a body past RUNAWAY_M_S (a fall of 45 m, far beyond any box); or matter past it and SPLASH times the hose's
// top speed in quadrature (ADR 0051: a full jet splashes at up to 1.4 times its 28.8 m/s), for FAST_S, or at once past
// BLOWUP_M_S, where the substeps reach their cap (cfl 4 cells x 64 substeps x 60 ticks at 1.5 cm, 230 m/s). Water
// squeezed out from under a landing plank leaves at several times the plank's speed for a few ticks: a splash.
const STALL_S = 0.5, RUNAWAY_M_S = 30, SPLASH = 1.5, FAST_S = 0.5, BLOWUP_M_S = 200;
// Frames since the GPU run started (the first few include the build), slow frames in a row, seconds matter was fast.
let guarded = '', hidden = false, gpuRun = 0, slow = 0, fastFor = 0;
document.addEventListener('visibilitychange', () => { hidden = true; });
function gpuFrame(real, gap) {
  const p = pane;
  let ticks = 0;
  if (!paused) {
    owed += real;
    ticks = Math.min(behindFor >= BEHIND_S ? 1 : 2, Math.floor(owed / TICK_S));
    owed -= ticks * TICK_S;
    if (owed > TICK_S) owed = 0;
    ticked += ticks;
  } else if (film.step()) ticks = 1;
  let why = null;
  const r = brushPx();
  const pour = pointer.down && !pointer.erase && !pointer.push && mode === 'drop';
  try {
    if (pointer.down && !pointer.push && (pointer.erase || mode === 'draw') && !p.replay) brush((x0, y0, x1, y1) => p.view.erase(x0, y0, x1, y1));
    if (pointer.down && !pointer.push && !pointer.erase && mode === 'heat' && !p.replay) { if (heatSign === 0) p.view.light(pointer.cx, pointer.cy, r); else p.view.warm(pointer.cx, pointer.cy, r, heatSign * cursor.power()); }
    if (p.replay) {
      ticks = p.replay.done ? 0 : p.replay.step(p.view, p.canvas, replaySpeed);
      if (p.replay.done && !globalThis.jpReplay.done) globalThis.jpReplay.done = { frames: p.replay.i, ticks: p.view.ticks(), compare: p.replay.compare() };
    } else {
      p.view.frame(ticks, pointer.cx, pointer.cy, pour, pointer.down && pointer.push, r, material, hose.aimRad(), hose.pressure(p.view, r));
    }
    session.after(p.view, fps); film.keep(p.canvas, ticks, p.view.ticks(), p.view.seconds());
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
  const [matter, body] = [p.view.vmax(), p.view.body_speed()];
  const vmax = Math.max(matter, body);
  gpuRun++;
  slow = gap > STALL_S && !hidden && gpuRun > 3 ? slow + 1 : 0;
  fastFor = matter > Math.hypot(RUNAWAY_M_S, SPLASH * p.view.hose_speed(1e30, material, 1)) ? fastFor + real : 0;
  const stalled = slow >= 2;
  const runaway = !(body <= RUNAWAY_M_S) || !(matter <= BLOWUP_M_S) || fastFor > FAST_S;
  if (!paused && (stalled || runaway)) {
    guarded = stalled ? `paused: frames took ${(gap * 1000).toFixed(0)} ms` : `paused: runaway, ${vmax.toFixed(0)} m/s`;
    paused = true;
    $('pause').textContent = 'resume';
  }
  if (!paused) guarded = '';
  hidden = false;
  simSpent += ticks * TICK_S; realSpent += real;
  const rate = realSpent > 0 ? simSpent / realSpent : 1;
  if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  behindFor = paused || rate >= BEHIND_RATE ? 0 : behindFor + real;
  const behind = behindFor >= BEHIND_S ? '  behind real time, one tick a frame' : '';
  p.t = p.view.seconds();
  const guard = (guarded ? `  ${guarded}` : '') + (p.replay ? `  replay ${p.replay.i}/${p.replay.until}${p.replay.done ? ' done' : ''}` : '');
  $('status').textContent = `physics v${jp.jp_physics_version()}  webgpu ${p.adapter}${behind}${guard}  sim/real ${rate.toFixed(2)}  ${fps} fps  frame ${frameMs.toFixed(1)} ms  substeps ${p.view.substeps()}  vmax ${vmax.toFixed(2)} m/s`;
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
    sessionStorage.setItem('jp-start', $('start').value);
    location.reload();
  }
  build = b;
}, 1000);
// Over the stored choices the reload keeps its own, and over both the URL.
const has = (sel, v) => [...$(sel).options].some((o) => o.value === v);
const kept = sessionStorage.getItem('jp-scene') ?? saved.scene;
if (kept != null && has('scene', kept)) $('scene').value = kept;
const keptStart = sessionStorage.getItem('jp-start') ?? saved.start ?? 'empty';
$('start').value = has('start', keptStart) ? keptStart : 'empty';
// ?gpu=0 forces the CPU path, else WebGPU first; the path stored is the one chosen here, not a fallback or the URL's.
const keptPath = sessionStorage.getItem('jp-path');
let chosenPath = keptPath ?? saved.path ?? 'webgpu';
if (!has('path', chosenPath)) chosenPath = 'webgpu';
$('path').value = new URLSearchParams(location.search).get('gpu') === '0' ? 'cpu' : chosenPath;
if (has('density', saved.density ?? '')) $('density').value = saved.density;

// Save: the whole state as a file to load back here or hand to `jp state`. The file is named for scene and tick.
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

$('scene').onchange = $('density').onchange = () => start();
$('start').onchange = () => { sessionStorage.setItem('jp-start', $('start').value); start(); };
$('restart').onclick = () => start();
$('path').onchange = () => { gpuWhy = ''; chosenPath = $('path').value; start(); };
$('pause').onclick = () => { paused = !paused; $('pause').textContent = paused ? 'resume' : 'pause'; };
$('rec').onclick = () => session.toggle();
// ?replay=<id> plays a saved recording (ADR 0049) up to its stop, &speed=n as fast; jpReplay.done holds the
// comparison with what was recorded when it ends.
const replayId = new URLSearchParams(location.search).get('replay');
const replaySpeed = Number(new URLSearchParams(location.search).get('speed') ?? 1);
let replaying = null;
globalThis.jpReplay = { done: null };
if (replayId) {
  replaying = await session.load(replayId).catch((e) => { $('status').textContent = `replay failed: ${e.message}`; return null; });
  if (replaying) {
    $('scene').value = String(replaying.meta.scene);
    $('start').value = replaying.meta.start;
    $('path').value = 'webgpu';
    $('density').value = String(Math.round(0.015 / (replaying.meta.size_m ?? 0.015)));
    $('rec').disabled = true;
  }
}
// A replay does not touch the stored settings.
prefs.init(() => pane && !replaying && {
  mode, shape, heat: heatSign, hose: hose.prefs(mode === 'drop' && material && materialName(pane.h, material), $('brush').value), brush: $('brush').value, density: $('density').value, temp: $('temp').checked, inplace: $('inplace').checked,
  scene: $('scene').value, start: $('start').value, path: chosenPath, picked: { ...savedPicks, ...Object.fromEntries(Object.entries(picked).filter(([, id]) => id).map(([m, id]) => [m, materialName(pane.h, id)])) },
}, activate, () => mode, !replaying);
start();
requestAnimationFrame(frame);
