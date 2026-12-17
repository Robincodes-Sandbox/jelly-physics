// The side-by-side page: one start on the CPU reference and on the GPU solver, stepped in lock step. Each frame both
// run the same ticks, as many as real time asks up to two; when the GPU falls behind, neither ticks until it has
// caught up, so a slow path slows both and never drifts from the other. With the GPU drawn by the CPU's renderer its
// particles come back a frame or two late, labelled with their tick, and the CPU pane shows its own picture of that
// tick: what differs between the panes is the physics, at the same moment. The pointer pours into both by the CPU's
// rule (Command::Pour): the same rows, at the same place and speed.

import * as cpu from './cpu.js';
import * as gpu from './gpu.js';

// jp_harness::twin::STARTS, in order.
const STARTS = ['still', 'slosh', 'drop', 'dam', 'packed', 'sandbox', 'dam break'];
const TICK_S = 1 / 60;
const ROWS_PER_S = 60;
// Frames the GPU's copy may be waited on before both hold their ticks.
const BEHIND_FRAMES = 3;
// CPU pictures kept for the GPU's late ones to be matched against.
const KEEP = 16;

const $ = (id) => document.getElementById(id);
const [jp, THREADS] = await cpu.load(Math.min(4, navigator.hardwareConcurrency || 1)).catch((e) => {
  $('status').textContent = e.message;
  throw e;
});

let run = null;
let starting = 0;
let paused = false;
let stepOnce = false;
let last = performance.now();
let owed = 0;
const pointer = { x: 0, y: 0, down: false };

for (const [i, name] of STARTS.entries()) {
  const b = document.createElement('button');
  b.textContent = name;
  b.onclick = () => start(i);
  $('starts').append(b);
}

function water(h) {
  for (let id = 1; id <= jp.jp_material_count(h); id++) {
    if (cpu.text(jp, jp.jp_material_name(h, id), jp.jp_name_len()) === 'water') return id;
  }
  return 0;
}

function pane(title) {
  const div = document.createElement('div');
  div.className = 'pane';
  const label = document.createElement('div');
  label.className = 'label';
  label.textContent = title;
  const canvas = document.createElement('canvas');
  div.append(label, canvas);
  $('panes').append(div);
  return { label, canvas };
}

async function start(i) {
  const me = ++starting;
  for (const [k, b] of [...$('starts').children].entries()) b.classList.toggle('on', k === i);
  run?.view?.free();
  run = null;
  jp.jp_reset();
  const h = jp.jp_start(i, $('settle').checked ? 1 : 0);
  if (h === 0xffffffff) { $('status').textContent = `no start ${STARTS[i]}`; return; }
  jp.jp_render(h);
  const w = jp.jp_width(h), ht = jp.jp_height(h);
  $('panes').replaceChildren();
  const c = pane('cpu');
  const g = pane('gpu');
  c.canvas.width = w; c.canvas.height = ht;
  const mirrored = $('picture').value === 'cpu';
  const scale = Math.max(1, Math.floor(Math.min((window.innerWidth - 80) / (2 * w), (window.innerHeight - 170) / ht)));
  for (const p of [c, g]) { p.canvas.style.width = `${w * scale}px`; p.canvas.style.height = `${ht * scale}px`; }
  if (mirrored) {
    g.canvas.width = w; g.canvas.height = ht;
  } else {
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    g.canvas.width = Math.round(w * scale * dpr); g.canvas.height = Math.round(ht * scale * dpr);
  }
  $('status').textContent = 'starting the gpu';
  let view;
  try {
    view = await gpu.start(mirrored ? null : g.canvas, i);
  } catch (e) {
    $('status').textContent = `no gpu pane: ${e.message.split('\n')[0]}`;
    return;
  }
  if (me !== starting) { view.free(); return; }
  if (view.ticks() !== jp.jp_tick(h)) console.warn('the panes start at different ticks', view.ticks(), jp.jp_tick(h));
  run = { i, h, w, ht, scale, view, mirrored, water: water(h), cpu: c, gpu: g, cctx: c.canvas.getContext('2d'),
    gctx: mirrored ? g.canvas.getContext('2d') : null, kept: [], cpuMs: 0, held: 0, shown: -1 };
  for (const p of [c, g]) {
    p.canvas.oncontextmenu = (e) => e.preventDefault();
    p.canvas.onpointerdown = (e) => { p.canvas.setPointerCapture(e.pointerId); pointer.down = true; at(e, p.canvas); };
    p.canvas.onpointermove = (e) => at(e, p.canvas);
    p.canvas.onpointerup = () => { pointer.down = false; };
  }
  owed = 0;
  draw(true);
}

// World pixels, y up, from either pane: both show the same view at the same scale.
function at(e, canvas) {
  const r = canvas.getBoundingClientRect();
  pointer.x = jp.jp_view_x0(run.h) + Math.floor((e.clientX - r.left) / run.scale);
  pointer.y = jp.jp_view_y0(run.h) + run.ht - 1 - Math.floor((e.clientY - r.top) / run.scale);
}

function cpuPicture() {
  const ptr = jp.jp_render(run.h);
  return new ImageData(new Uint8ClampedArray(new Uint8ClampedArray(jp.memory.buffer, ptr, run.w * run.ht * 4)), run.w, run.ht);
}

// The CPU's picture is kept by tick; a GPU picture that lands is drawn with the CPU's of the same tick.
function draw(fresh) {
  const r = run;
  const tick = jp.jp_tick(r.h);
  if (fresh || r.kept.at(-1)?.tick !== tick) r.kept.push({ tick, img: cpuPicture() });
  if (r.kept.length > KEEP) r.kept.shift();
  if (!r.mirrored) {
    r.cctx.putImageData(r.kept.at(-1).img, 0, 0);
    r.shown = tick;
    return;
  }
  if (!r.view.take_picture()) return;
  const t = r.view.picture_tick();
  r.gctx.putImageData(new ImageData(new Uint8ClampedArray(r.view.picture()), r.w, r.ht), 0, 0);
  const same = r.kept.find((k) => k.tick === t);
  if (same) r.cctx.putImageData(same.img, 0, 0);
  r.kept = r.kept.filter((k) => k.tick >= t);
  r.shown = same ? t : -1;
}

async function frame(now) {
  const real = Math.min((now - last) / 1000, 0.1);
  last = now;
  const r = run;
  if (r) {
    let ticks = 0;
    if (paused) {
      ticks = stepOnce ? 1 : 0;
    } else {
      owed += real;
      ticks = Math.min(2, Math.floor(owed / TICK_S));
      owed -= ticks * TICK_S;
      if (owed > TICK_S) owed = 0;
    }
    stepOnce = false;
    if (ticks > 0 && r.view.behind() > BEHIND_FRAMES) { r.held++; ticks = 0; }
    const bw = Number($('brush').value);
    const x = pointer.x - (bw >> 1);
    try {
      const a = performance.now();
      for (let k = 0; k < ticks; k++) {
        if (pointer.down) jp.jp_pour(r.h, r.water, x, pointer.y, bw, ROWS_PER_S);
        jp.jp_step(r.h);
        r.view.frame_rows(1, x, pointer.y, bw, ROWS_PER_S, pointer.down, 0);
        await r.view.completed();
        if(run!==r){requestAnimationFrame(frame);return;}
      }
      if (ticks > 0) r.cpuMs = 0.9 * r.cpuMs + 0.1 * (performance.now() - a) / ticks;
      if(!ticks)r.view.frame_rows(0, x, pointer.y, bw, ROWS_PER_S, pointer.down, 0);
      if (r.view.failed()) throw new Error(r.view.failed());
      draw(false);
    } catch (e) {
      $('status').textContent = `gpu failed: ${(e?.message ?? String(e)).split('\n')[0]}`;
      run = null;
    }
    if (run) status(r);
  }
  requestAnimationFrame(frame);
}

function status(r) {
  const ct = jp.jp_tick(r.h), gt = r.view.ticks();
  const shown = r.mirrored ? (r.shown >= 0 ? `both show tick ${r.shown}` : 'cpu picture for the gpu tick not kept') : 'cpu picture is live';
  r.cpu.label.textContent = `cpu  tick ${ct}  ${jp.jp_particles(r.h)} particles  ${r.cpuMs.toFixed(1)} ms/tick  ${THREADS} thread${THREADS > 1 ? 's' : ''}  settling ${$('settle').checked ? 'on' : 'off'}`;
  r.gpu.label.textContent = `gpu  tick ${gt}  ${r.view.particles()} particles  substeps ${r.view.substeps()}  vmax ${r.view.vmax().toFixed(2)} m/s  ${r.mirrored ? 'cpu renderer' : 'own shader'}`;
  const sync = ct === gt ? 'in step' : `OUT OF STEP by ${gt - ct}`;
  $('status').textContent = `${STARTS[r.i]}  t ${(ct * TICK_S).toFixed(2)} s  ${sync}  ${shown}  held ${r.held} frames for the gpu`;
}

$('pause').onclick = () => { paused = !paused; $('pause').textContent = paused ? 'resume' : 'pause'; };
$('step').onclick = () => { if (!paused) $('pause').click(); stepOnce = true; };
$('picture').onchange = () => run && start(run.i);
$('settle').onchange = () => run && start(run.i);
globalThis.jpCompare = { run: () => run };
start(2);
requestAnimationFrame(frame);
