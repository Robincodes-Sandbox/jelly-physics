// The blast demo: a figure with a rifle and a plasma gun on the WebGPU sandbox. The matter is the engine's; the figure,
// its collision and the guns' hits are this page's. The page keeps its own mask of the ground it painted, since the
// GPU is never read back: the rifle chips that mask cell by cell, the plasma (the hose firing lava) is traced
// ballistically from the muzzle and melts the cells where it lands into hot lava, which sags, drips and crusts.
// POTENTIAL: ground that knows its own strength and melts on the GPU from the matter's temperature, not from a trace.

import * as cpu from '../viewer/cpu.js';
import * as gpu from '../viewer/gpu.js';

const SIZE_M = 0.015, SCENE = 3, TICK_S = 1 / 60;
const G_PX = 9.81 / SIZE_M;
const ROCK = 1, LAVA = 7, GRAVEL = 8, BRICK = 12;
// Hits a cell takes before it goes, and plasma seconds on a cell before it melts.
const HP = { [ROCK]: 4, [BRICK]: 2 };
const MELT_S = { [ROCK]: 0.35, [BRICK]: 0.2 };
const FIG = { w: 7, h: 22, run: 110, jump: 230 };
const RIFLE = { rate: 11, range: 400, spread: 0.035 };
const PLASMA = { width: 2, share: 0.2 };
const WALL = 4;

const $ = (id) => document.getElementById(id);
const [jp] = await cpu.load(1);
const h = jp.jp_create(SCENE, SIZE_M);
const W = jp.jp_width(h), H = jp.jp_height(h);
const canvas = $('view'), over = $('over'), ctx = over.getContext('2d');
const scale = Math.max(2, Math.floor(Math.min((innerWidth - 40) / W, (innerHeight - 80) / H)));
for (const c of [canvas, over]) { c.style.width = `${W * scale}px`; c.style.height = `${H * scale}px`; }
over.width = W * scale; over.height = H * scale;
const dpr = Math.min(2, devicePixelRatio || 1);
canvas.width = Math.round(W * scale * dpr); canvas.height = Math.round(H * scale * dpr);

let view;
try {
  ({ view } = await gpu.open(canvas, SCENE, SIZE_M, 1));
} catch (e) {
  $('why').textContent = `needs WebGPU: ${e.message}`;
  throw e;
}

// The ground as this page knows it: material per cell, y up, and the damage each has taken.
const ground = new Uint8Array(W * H), hp = new Float32Array(W * H), heat = new Float32Array(W * H);
const at = (x, y) => (x < 0 || y < 0 || x >= W || y >= H ? ROCK : ground[y * W + x]);
const solid = (x, y) => at(x, y) !== 0;

const LEVEL = [
  [BRICK, 40, 50, 150, 64],
  [ROCK, 190, 84, 300, 100],
  [BRICK, 250, 140, 380, 150],
  [ROCK, 90, 128, 160, 136],
  [BRICK, 320, 40, 340, 84],
];

function build() {
  ground.fill(0); hp.fill(0); heat.fill(0);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    if (x < WALL || x >= W - WALL || y < WALL) ground[y * W + x] = ROCK;
  }
  for (const [m, x0, y0, x1, y1] of LEVEL) {
    view.paint(m, x0, y0, x1, y1);
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) ground[y * W + x] = m;
  }
  for (let i = 0; i < ground.length; i++) hp[i] = HP[ground[i]] ?? 0;
}

// Cells to fill with loose matter a frame after they are erased: the erase takes the matter in its rectangle with the
// next tick, which would take anything placed with it.
let later = [], now = [];
function remove(x, y, into) {
  const i = y * W + x;
  if (!ground[i] || x < WALL || x >= W - WALL || y < WALL) return false;
  ground[i] = 0; hp[i] = 0; heat[i] = 0; hot.delete(i);
  view.erase(x, y, x + 1, y + 1);
  if (into) later.push([x, y, into]);
  stats.removed++;
  return true;
}

const fig = { x: 60, y: 64, vx: 0, vy: 0, ground: false, face: 1 };
const keys = new Set();
const mouse = { x: 0, y: 0, left: false, right: false };
let aim = 0, cool = 0, tracers = [], melts = [];
// Cells the plasma has warmed and not yet melted; their heat bleeds away at COOL_S a second.
const hot = new Set(), COOL_S = 0.15;
const stats = { shots: 0, chips: 0, removed: 0, melted: 0, plasma_s: 0, frames: 0, ticks: 0, landing: null };

function blocked(x, y) {
  const x0 = Math.floor(x - FIG.w / 2), x1 = Math.floor(x + FIG.w / 2), y0 = Math.floor(y), y1 = Math.floor(y + FIG.h);
  for (let j = y0; j < y1; j++) for (let i = x0; i <= x1; i++) if (solid(i, j)) return true;
  return false;
}

function move(dt) {
  const want = (keys.has('d') || keys.has('arrowright') ? 1 : 0) - (keys.has('a') || keys.has('arrowleft') ? 1 : 0);
  fig.vx = want * FIG.run;
  if ((keys.has(' ') || keys.has('w') || keys.has('arrowup')) && fig.ground) fig.vy = FIG.jump;
  fig.vy = Math.max(fig.vy - G_PX * dt, -600);
  const nx = fig.x + fig.vx * dt;
  if (!blocked(nx, fig.y)) fig.x = nx;
  else if (!blocked(nx, fig.y + 2)) { fig.x = nx; fig.y += 2; }
  const ny = fig.y + fig.vy * dt;
  fig.ground = false;
  if (!blocked(fig.x, ny)) fig.y = ny;
  else {
    if (fig.vy < 0) { fig.ground = true; fig.y = Math.floor(fig.y); while (fig.y > 0 && !blocked(fig.x, fig.y - 1)) fig.y--; }
    fig.vy = 0;
  }
  if (fig.y < WALL) fig.y = WALL;
}

const muzzle = () => {
  const sx = fig.x, sy = fig.y + FIG.h * 0.62;
  return [sx + Math.cos(aim) * 9, sy + Math.sin(aim) * 9];
};

// A ray from the muzzle to the first ground cell, walked a half cell at a time.
function ray(x, y, a, range) {
  const dx = Math.cos(a) * 0.5, dy = Math.sin(a) * 0.5;
  for (let s = 0; s < range * 2; s++) {
    x += dx; y += dy;
    if (solid(Math.floor(x), Math.floor(y))) return [x, y, Math.floor(x), Math.floor(y)];
  }
  return [x, y, -1, -1];
}

function fire(dt) {
  cool -= dt;
  if (!mouse.left || cool > 0) return;
  cool = 1 / RIFLE.rate;
  const [mx, my] = muzzle();
  const a = aim + (Math.random() - 0.5) * 2 * RIFLE.spread;
  const [ex, ey, cx, cy] = ray(mx, my, a, RIFLE.range);
  stats.shots++;
  tracers.push({ x0: mx, y0: my, x1: ex, y1: ey, t: 0.06 });
  if (cx < 0) return;
  // The round spends its damage on the cell it meets and a little on the ones around it.
  for (const [i, j, d] of [[0, 0, 1], [1, 0, 0.4], [-1, 0, 0.4], [0, 1, 0.4], [0, -1, 0.4]]) {
    const x = cx + i, y = cy + j, k = y * W + x;
    if (x < 0 || y < 0 || x >= W || y >= H || !ground[k]) continue;
    hp[k] -= d;
    stats.chips++;
    if (hp[k] <= 0) remove(x, y, Math.random() < 0.5 ? GRAVEL : 0);
  }
}

// The stream's path from the muzzle at the hose's exit speed under gravity: where it first meets the ground.
function landing(speed_px) {
  let [x, y] = muzzle();
  let vx = Math.cos(aim) * speed_px, vy = Math.sin(aim) * speed_px;
  const dt = 0.5 / Math.max(1, speed_px);
  for (let s = 0; s < 4000; s++) {
    vy -= G_PX * dt; x += vx * dt; y += vy * dt;
    if (x < 0 || x >= W || y < 0) return null;
    if (solid(Math.floor(x), Math.floor(y))) return [Math.floor(x), Math.floor(y)];
  }
  return null;
}

function plasma(dt, speed_px) {
  if (!mouse.right) { stats.landing = null; return; }
  stats.plasma_s += dt;
  const hit = landing(speed_px);
  stats.landing = hit;
  if (!hit) return;
  const [hx, hy] = hit;
  for (let j = -3; j <= 3; j++) for (let i = -3; i <= 3; i++) {
    const x = hx + i, y = hy + j, k = y * W + x, r = Math.hypot(i, j);
    if (r > 3.2 || x < 0 || y < 0 || x >= W || y >= H || !ground[k]) continue;
    heat[k] += dt * (1 - r / 4);
    hot.add(k);
    if (heat[k] >= (MELT_S[ground[k]] ?? 0.3) && remove(x, y, LAVA)) { stats.melted++; melts.push({ x, y, t: 0.4 }); }
  }
}

function draw() {
  ctx.setTransform(scale, 0, 0, -scale, 0, H * scale);
  ctx.clearRect(0, 0, W, H);
  // Ground heating toward melting glows from the page's own heat map.
  for (const k of hot) {
    const f = heat[k] / (MELT_S[ground[k]] ?? 0.3);
    ctx.fillStyle = `rgba(255,${Math.round(60 + 140 * f)},30,${Math.min(0.9, f)})`;
    ctx.fillRect(k % W, Math.floor(k / W), 1, 1);
  }
  for (const m of melts) { ctx.fillStyle = `rgba(255,170,60,${m.t})`; ctx.fillRect(m.x - 0.5, m.y - 0.5, 2, 2); }
  for (const t of tracers) {
    ctx.strokeStyle = `rgba(255,230,160,${Math.min(1, t.t * 18)})`; ctx.lineWidth = 0.6;
    ctx.beginPath(); ctx.moveTo(t.x0, t.y0); ctx.lineTo(t.x1, t.y1); ctx.stroke();
  }
  const { x, y } = fig;
  ctx.fillStyle = '#0b0b0a';
  ctx.fillRect(x - FIG.w / 2, y, FIG.w, FIG.h - 6);
  ctx.beginPath(); ctx.arc(x, y + FIG.h - 3, 3, 0, Math.PI * 2); ctx.fill();
  ctx.fillStyle = mouse.right ? '#ffb347' : '#f3f1ea';
  ctx.fillRect(x + fig.face * 1.5 - 0.5, y + FIG.h - 3.5, 1, 1);
  ctx.save(); ctx.translate(x, y + FIG.h * 0.62); ctx.rotate(aim);
  ctx.fillStyle = '#0b0b0a'; ctx.fillRect(0, -1, 10, 2);
  ctx.fillStyle = mouse.right ? '#c2410c' : '#2a2926'; ctx.fillRect(3, -2, 4, 1);
  ctx.restore();
  if (stats.landing) {
    ctx.strokeStyle = 'rgba(194,65,12,0.8)'; ctx.lineWidth = 0.5;
    ctx.strokeRect(stats.landing[0] - 1.5, stats.landing[1] - 1.5, 4, 4);
  }
}

const hud = $('hud');
function show(speed_ms) {
  hud.innerHTML = `<span class="${mouse.left ? 'on' : ''}">rifle</span> · <span class="${mouse.right ? 'on' : ''}">plasma ${speed_ms.toFixed(1)} m/s</span>`
    + ` · ${stats.removed} cells gone, ${stats.melted} melted · ${view.particles()} particles`;
}

function aimAt(e) {
  const r = over.getBoundingClientRect();
  mouse.x = (e.clientX - r.left) / scale; mouse.y = H - (e.clientY - r.top) / scale;
}
over.style.pointerEvents = 'auto';
over.addEventListener('pointermove', aimAt);
over.addEventListener('pointerdown', (e) => { aimAt(e); if (e.button === 0) mouse.left = true; if (e.button === 2) mouse.right = true; });
addEventListener('pointerup', (e) => { if (e.button === 0) mouse.left = false; if (e.button === 2) mouse.right = false; });
over.addEventListener('contextmenu', (e) => e.preventDefault());
addEventListener('keydown', (e) => {
  const k = e.key.toLowerCase();
  if (k === 'r') { reset(); return; }
  keys.add(k);
  if (k === ' ') e.preventDefault();
});
addEventListener('keyup', (e) => keys.delete(e.key.toLowerCase()));

function reset() {
  view.reset();
  later = []; now = []; tracers = []; melts = []; hot.clear();
  build();
  Object.assign(fig, { x: 60, y: 64, vx: 0, vy: 0 });
}

const [, hi] = view.hose_range(PLASMA.width);
const pressure = hi * PLASMA.share;
const speed_ms = view.hose_speed(pressure, LAVA, PLASMA.width);
build();

let last = performance.now(), owed = 0;
function frame(t) {
  // A frame's time can come before the clock read at the start; a negative count would reach wasm as a u32.
  const real = Math.max(0, Math.min(0.1, (t - last) / 1000));
  last = t;
  owed += real;
  const ticks = Math.max(0, Math.min(2, Math.floor(owed / TICK_S)));
  owed -= ticks * TICK_S;
  if (owed > TICK_S) owed = 0;
  const dt = ticks * TICK_S;
  for (const [x, y, m] of now) if (!ground[y * W + x]) view.paint(m, x, y, x + 1, y + 1);
  now = later; later = [];
  aim = Math.atan2(mouse.y - (fig.y + FIG.h * 0.62), mouse.x - fig.x);
  fig.face = Math.cos(aim) >= 0 ? 1 : -1;
  if (dt > 0) { move(dt); fire(dt); plasma(dt, speed_ms / SIZE_M); }
  for (const k of hot) if ((heat[k] -= COOL_S * dt) <= 0) { heat[k] = 0; hot.delete(k); }
  tracers = tracers.filter((x) => (x.t -= real) > 0);
  melts = melts.filter((x) => (x.t -= real) > 0);
  // The hose's aim is from straight down, positive toward +x; the page's is from +x, anticlockwise.
  const [mx, my] = muzzle();
  const cx = (mx / W) * canvas.width, cy = (1 - my / H) * canvas.height;
  view.frame(ticks, cx, cy, mouse.right, false, PLASMA.width, LAVA, aim + Math.PI / 2, pressure);
  stats.frames++; stats.ticks += ticks;
  draw(); show(speed_ms);
  const why = view.failed?.();
  if (why) { $('why').textContent = `GPU stopped: ${why}`; return; }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

// For the headless checks: the page's state and a way to drive it.
globalThis.demo = {
  stats, fig, mouse, keys,
  cells: () => ground.reduce((n, v) => n + (v ? 1 : 0), 0),
  lava: () => view.particles(),
  speed_ms, W, H,
};
