// Viewer shell: three copies of a scene at 0.05, 0.1 and 0.2 m pixels, stepped at 60 ticks a simulated second.
// When the ticks cost more than real time, simulated time slows and the status line says so; no tick is skipped.

const SIZES = [0.05, 0.1, 0.2];
const SCALE = 2;
const TICK_S = 1 / 60;
const BUDGET_MS = 12;

// Instantiated from bytes rather than streamed, so a server without the application/wasm type still works.
const res = await fetch('viewer/jp.wasm');
if (!res.ok || res.headers.get('content-type')?.startsWith('text/html')) {
  document.getElementById('status').textContent = 'viewer/jp.wasm missing: build the web crate';
  throw new Error('jp.wasm missing');
}
const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
const jp = instance.exports;
const $ = (id) => document.getElementById(id);

let panes = [];
let paused = false;
let owed = 0;
let last = performance.now();
let simSpent = 0, realSpent = 0;

function start() {
  jp.jp_reset();
  $('panes').replaceChildren();
  const scene = Number($('scene').value);
  panes = SIZES.map((size) => {
    const h = jp.jp_create(scene, size);
    jp.jp_render(h);
    const w = jp.jp_width(h), ht = jp.jp_height(h);
    const div = document.createElement('div');
    div.className = 'pane';
    const label = document.createElement('div');
    label.className = 'label';
    const canvas = document.createElement('canvas');
    canvas.width = w; canvas.height = ht;
    canvas.style.width = `${w * SCALE}px`; canvas.style.height = `${ht * SCALE}px`;
    div.append(label, canvas);
    $('panes').append(div);
    return { h, size, w, ht, label, ctx: canvas.getContext('2d'), t: 0, ms: 0 };
  });
  owed = 0; simSpent = 0; realSpent = 0;
  draw();
}

function draw() {
  for (const p of panes) {
    const ptr = jp.jp_render(p.h);
    const px = new Uint8ClampedArray(jp.memory.buffer, ptr, p.w * p.ht * 4);
    p.ctx.putImageData(new ImageData(new Uint8ClampedArray(px), p.w, p.ht), 0, 0);
    const world = `${(p.w * p.size).toFixed(1)} x ${(p.ht * p.size).toFixed(1)} m`;
    p.label.textContent = `${p.size} m pixels  ${world}  t ${p.t.toFixed(2)} s  ${jp.jp_particles(p.h)} particles  ${p.ms.toFixed(1)} ms/tick`;
  }
}

function frame(now) {
  const real = Math.min((now - last) / 1000, 0.1);
  last = now;
  if (!paused && panes.length) {
    owed += real;
    const t0 = performance.now();
    let stepped = 0;
    while (owed >= TICK_S && performance.now() - t0 < BUDGET_MS) {
      for (const p of panes) {
        const a = performance.now();
        p.t = jp.jp_step(p.h);
        p.ms = 0.9 * p.ms + 0.1 * (performance.now() - a);
      }
      owed -= TICK_S;
      stepped++;
    }
    // Work we could not do in time is not owed later: simulated time runs slower instead.
    if (owed > TICK_S) owed = 0;
    simSpent += stepped * TICK_S; realSpent += real;
    const rate = realSpent > 0 ? simSpent / realSpent : 1;
    $('status').textContent = `physics v${jp.jp_physics_version()}  sim/real ${rate.toFixed(2)}`;
    draw();
    if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  }
  requestAnimationFrame(frame);
}

// tools/watch.sh rewrites build.txt after each rebuild; reload onto it, keeping the scene.
let build = null;
setInterval(async () => {
  const r = await fetch('viewer/build.txt', { cache: 'no-store' }).catch(() => null);
  if (!r?.ok || r.headers.get('content-type')?.startsWith('text/html')) return;
  const b = await r.text();
  if (build !== null && b !== build) { sessionStorage.setItem('jp-scene', $('scene').value); location.reload(); }
  build = b;
}, 1000);
const kept = sessionStorage.getItem('jp-scene');
if (kept !== null) $('scene').value = kept;

$('scene').onchange = start;
$('restart').onclick = start;
$('pause').onclick = () => { paused = !paused; $('pause').textContent = paused ? 'resume' : 'pause'; };
start();
requestAnimationFrame(frame);
