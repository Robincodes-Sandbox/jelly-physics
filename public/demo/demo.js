// The blast demo: a figure with four guns on the WebGPU sandbox. Everything that breaks or flies is the engine's
// (ADR 0064, 0068): the guns are `data/guns.toml`, jp-play owns every round, fragment and grenade in flight and decides
// what a round breaks, throws and glances off, and the chips it knocks loose join the engine where they broke and fly
// there. The page owns the figure, the sparks and trails it draws from what the engine reports, and the bar. One game
// step is one engine tick (pixel-game-4#17): the loop steps as many as the time owed, draws once, and draws the figure
// between its last two steps.
// POTENTIAL: a scrolling world many screens wide, drawn by a generator whose caves are proven walkable.

import * as cpu from '../viewer/cpu.js';
import * as gpu from '../viewer/gpu.js';
import { buildLevel } from './level.js';
import { recorder } from './record.js';
import { driver } from './drive.js';
import { backdrop } from './backdrop.js';

const SIZE_M = 0.015, SCENE = 3;
const PX = 1 / SIZE_M, G = 9.81;
// Most steps one frame takes when behind; time owed past them is dropped, and counted.
const MAX_STEPS = 4;
const FIG = { w: 7, h: 22, run: 110, jump: 230 };
const PLASMA = { width: 2, share: 0.2 };
const LAVA = 7;

// `?fixed` steps one tick a frame, and only once the particle copy of the tick before has landed, so a plan run
// twice meets the same matter (pixel-game-4#9); `?seed=n` seeds the engine's one stream of draws (spread,
// fragments, chips, sparks), as `?fixed` does with seed 1.
const Q = new URLSearchParams(location.search);
const FIXED = Q.has('fixed');
const SEED = FIXED || Q.has('seed') ? Number(Q.get('seed') ?? 1) >>> 0 : Math.floor(Math.random() * 2 ** 32);

const $ = (id) => document.getElementById(id);
const [jp] = await cpu.load(1);
const hc = jp.jp_create(SCENE, SIZE_M);
const W = jp.jp_width(hc), H = jp.jp_height(hc);
const canvas = $('view'), over = $('over'), ctx = over.getContext('2d');
const scale = Math.max(2, Math.floor(Math.min((innerWidth - 40) / W, (innerHeight - 120) / H)));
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
view.game_world(W, H);
view.game_seed(SEED);
const TICK_S = view.tick_s();
// The guns from `data/guns.toml` by way of the engine, a key each, and the plasma hose, a pour (ADR 0051).
const GUNS = [...JSON.parse(view.guns()).map((g, i) => ({ ...g, key: String(i + 1) })), { key: '4', name: 'plasma', rate: 0, stream: true }];
const MATS = JSON.parse(view.materials());
const byName = Object.fromEntries(MATS.map((m) => [m.name, m]));
const byId = Object.fromEntries(MATS.map((m) => [m.id, m]));
let occ = new Uint8Array(W * H);
const solid = (x, y) => { x = Math.floor(x); y = Math.floor(y); return x < 0 || y < 0 || x >= W || y >= H || occ[y * W + x] === 1 || occ[y * W + x] === 2; };

const level = buildLevel(W, H, byName);
// The engine draws its air clear over the backdrop (pixel-game-4#13); still under ?fixed, so the harness's screen holds.
const clear = view.clear_air(true);
const back = backdrop($('back'), { W, H, scale, level, still: FIXED });
function build() {
  for (const [m, x0, y0, x1, y1] of level.rects) if (m) view.paint(m, x0, y0, x1, y1); else view.erase(x0, y0, x1, y1);
}

const fig = { x: level.spawn[0], y: level.spawn[1], vx: 0, vy: 0, ground: false, face: 1 };
// Where the figure stood a step ago, for drawing between steps.
const was = { x: fig.x, y: fig.y };
const keys = new Set();
const mouse = { x: 0, y: 0, left: false, right: false };
let gun = 0, lastGun = 0, aim = 0, cool = 0;
let sparks = [], trails = [], nades = [], flashes = [], flying = { rounds: 0, nades: 0 };
const stats = { shots: 0, chips: 0, broken: 0, frames: 0, ticks: 0, ricochets: 0, blasts: 0 };
// The camera's offset and shake in world px: the page draws neither yet, the recorder samples them.
const cam = { x: 0, y: 0, shake: 0 };

function blocked(x, y) {
  const x0 = Math.floor(x - FIG.w / 2), x1 = Math.floor(x + FIG.w / 2), y0 = Math.floor(y), y1 = Math.floor(y + FIG.h);
  for (let j = y0; j < y1; j++) for (let i = x0; i <= x1; i++) if (solid(i, j)) return true;
  return false;
}

function move(dt) {
  const want = (keys.has('d') || keys.has('arrowright') ? 1 : 0) - (keys.has('a') || keys.has('arrowleft') ? 1 : 0);
  fig.vx = want * FIG.run;
  if ((keys.has(' ') || keys.has('w') || keys.has('arrowup')) && fig.ground) fig.vy = FIG.jump;
  fig.vy = Math.max(fig.vy - G * PX * dt, -600);
  const nx = fig.x + fig.vx * dt;
  if (!blocked(nx, fig.y)) fig.x = nx;
  else for (let up = 1; up <= 3; up++) if (!blocked(nx, fig.y + up)) { fig.x = nx; fig.y += up; break; }
  const ny = fig.y + fig.vy * dt;
  fig.ground = false;
  if (!blocked(fig.x, ny)) fig.y = ny;
  else {
    if (fig.vy < 0) { fig.ground = true; fig.y = Math.floor(fig.y); while (fig.y > 0 && !blocked(fig.x, fig.y - 1)) fig.y--; }
    fig.vy = 0;
  }
  // Buried by thrown matter: climb out rather than stick.
  if (blocked(fig.x, fig.y)) fig.y += 1;
}

const shoulder = () => [fig.x, fig.y + FIG.h * 0.62];
const muzzle = () => { const [sx, sy] = shoulder(); return [sx + Math.cos(aim) * 9, sy + Math.sin(aim) * 9]; };

function fire(dt) {
  cool -= dt;
  const g = GUNS[gun];
  if (g.stream || !mouse.left || cool > 0) return;
  cool = 1 / g.rate;
  const [mx, my] = muzzle();
  stats.shots++;
  flashes.push({ x: mx, y: my, t: 0.05, r: g.pellets > 1 ? 5 : 3, born: view.ticks() });
  const impulse = view.fire(gun, mx, my, aim);
  rec.shot(g.name, mx, my, aim, g.pellets, impulse);
}

// One step of everything in flight, the engine's (`GpuView::fly`): the trails, sparks, flashes and the record are
// drawn from what it reports.
function fly() {
  const o = view.fly();
  flying = { rounds: o[0], nades: o[1] };
  nades = [];
  let i = 2;
  for (let k = 0; k < flying.nades; k++, i += 3) nades.push({ x: o[i], y: o[i + 1], fuse: o[i + 2] });
  while (i < o.length) {
    if (o[i] === 2) {
      const x = o[i + 1], y = o[i + 2];
      flashes.push({ x, y, t: 0.18, r: 16, born: view.ticks() });
      rec.blast(x, y); stats.blasts++;
      i += 3;
      continue;
    }
    if (o[i] === 3) {
      stats.broken++; stats.chips++;
      rec.chip(o[i + 1], o[i + 2], o[i + 3], o[i + 4], o[i + 5]);
      i += 6;
      continue;
    }
    const [id, mass, x0, y0, v0, ricochet, done, n] = o.subarray(i + 1, i + 9);
    const out = o.subarray(i + 9, i + 9 + n);
    i += 9 + n;
    trails.push({ x0, y0, x1: out[0], y1: out[1], t: 0.05, w: Math.min(1, v0 / 900) });
    events(out);
    rec.strike(out, mass, id);
    if (ricochet) stats.ricochets++;
    if (done) rec.end(id, out[0], out[1], Math.hypot(out[2], out[3]));
  }
}

function events(out) {
  for (let i = 4; i + 5 < out.length; i += 6) {
    const [kind, x, y, vx, vy, m] = [out[i], out[i + 1], out[i + 2], out[i + 3], out[i + 4], out[i + 5]];
    if (kind === 1) { stats.broken++; stats.chips++; }
    // A spark's life from its own speed's digits: drawn, never judged, and the same on every run of a seed.
    else sparks.push({ x, y, vx: vx * PX, vy: vy * PX, t: 0.12 + ((Math.abs(vx) * 997) % 1) * 0.15 });
  }
}

// The figure is drawn `alpha` of the way from where it stood a step ago to where it stands.
function draw(alpha) {
  ctx.setTransform(scale, 0, 0, -scale, 0, H * scale);
  ctx.clearRect(0, 0, W, H);
  for (const f of flashes) {
    const g = ctx.createRadialGradient(f.x, f.y, 0, f.x, f.y, f.r);
    g.addColorStop(0, `rgba(255,240,200,${Math.min(1, f.t * 12)})`); g.addColorStop(1, 'rgba(255,140,40,0)');
    ctx.fillStyle = g; ctx.fillRect(f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
  }
  for (const t of trails) {
    ctx.strokeStyle = `rgba(255,226,150,${Math.min(1, t.t * 20) * (0.35 + 0.65 * t.w)})`; ctx.lineWidth = 0.5;
    ctx.beginPath(); ctx.moveTo(t.x0, t.y0); ctx.lineTo(t.x1, t.y1); ctx.stroke();
  }
  for (const s of sparks) { ctx.fillStyle = `rgba(255,${180 + Math.random() * 70},90,${Math.min(1, s.t * 8)})`; ctx.fillRect(s.x - 0.4, s.y - 0.4, 0.8, 0.8); }
  for (const n of nades) { ctx.fillStyle = '#1b1b1a'; ctx.fillRect(n.x - 1.5, n.y - 1.5, 3, 3); ctx.fillStyle = n.fuse % 0.3 < 0.15 ? '#c2410c' : '#333'; ctx.fillRect(n.x - 0.5, n.y + 1, 1, 1); }
  const x = was.x + (fig.x - was.x) * alpha, y = was.y + (fig.y - was.y) * alpha;
  ctx.fillStyle = '#0b0b0a';
  ctx.fillRect(x - FIG.w / 2, y, FIG.w, FIG.h - 6);
  ctx.beginPath(); ctx.arc(x, y + FIG.h - 3, 3, 0, Math.PI * 2); ctx.fill();
  ctx.fillStyle = '#f3f1ea'; ctx.fillRect(x + fig.face * 1.5 - 0.5, y + FIG.h - 3.5, 1, 1);
  ctx.save(); ctx.translate(x, y + FIG.h * 0.62); ctx.rotate(aim);
  ctx.fillStyle = '#0b0b0a'; ctx.fillRect(0, -1, GUNS[gun].pellets > 1 ? 8 : 10, 2);
  if (GUNS[gun].fuse) ctx.fillRect(4, -2, 5, 4);
  ctx.restore();
}

function bar() {
  $('bar').innerHTML = GUNS.map((g, i) => `<span class="${i === gun ? 'on' : ''}"><b>${g.key}</b> ${g.name}</span>`).join('');
  $('hud').textContent = `${stats.broken} broken · ${view.particles()} particles`;
}

function choose(i) { if (i !== gun) { lastGun = gun; gun = i; } }

function aimAt(e) {
  const r = over.getBoundingClientRect();
  mouse.x = (e.clientX - r.left) / scale; mouse.y = H - (e.clientY - r.top) / scale;
}
over.style.pointerEvents = 'auto';
over.addEventListener('pointermove', aimAt);
over.addEventListener('pointerdown', (e) => { aimAt(e); if (e.button === 0) mouse.left = true; if (e.button === 2) mouse.right = true; });
addEventListener('pointerup', (e) => { if (e.button === 0) mouse.left = false; if (e.button === 2) mouse.right = false; });
over.addEventListener('contextmenu', (e) => e.preventDefault());
over.addEventListener('wheel', (e) => { e.preventDefault(); choose((gun + (e.deltaY > 0 ? 1 : GUNS.length - 1)) % GUNS.length); }, { passive: false });
addEventListener('keydown', (e) => {
  const k = e.key.toLowerCase();
  if (k === 'backspace') { reset(); return; }
  const n = GUNS.findIndex((g) => g.key === k);
  if (n >= 0) { choose(n); return; }
  if (k === 'q') { choose(lastGun); return; }
  keys.add(k);
  if (k === ' ') e.preventDefault();
});
addEventListener('keyup', (e) => keys.delete(e.key.toLowerCase()));

function reset() {
  view.reset();
  view.game_world(W, H);
  sparks = []; trails = []; nades = []; flashes = []; flying = { rounds: 0, nades: 0 };
  build();
  Object.assign(fig, { x: level.spawn[0], y: level.spawn[1], vx: 0, vy: 0 });
  Object.assign(was, { x: fig.x, y: fig.y });
}

const [, hi] = view.hose_range(PLASMA.width);
const pressure = hi * PLASMA.share;
build();

// The lockstep clock (pixel-game-4#17): real time owed is paid in whole engine ticks, each one game step, at most
// MAX_STEPS a frame; the rest under a tick carries to the next frame, and time owed past the cap is dropped and counted
// in `dropped`. Under ?fixed exactly one step a frame, once the copy of the tick before has landed.
let last = performance.now(), owed = 0, dropped = 0;
function frame(t) {
  // A frame's time can come before the clock read at the start.
  let real = Math.max(0, (t - last) / 1000);
  last = t;
  // Under ?fixed a plan's shot holds the clock; asking for a copy then would let the next tick see a fresher one, or
  // not, as the GPU's timing falls: the copy the game sees is always the tick before's.
  if (!FIXED || drive.state !== 'shot') view.sense();
  let steps;
  if (FIXED) { steps = view.copy_tick() >= view.ticks() - 1 ? 1 : 0; real = steps * TICK_S; owed = 0; }
  else {
    owed += real;
    steps = Math.min(MAX_STEPS, Math.floor(owed / TICK_S));
    owed -= steps * TICK_S;
    if (owed >= TICK_S) { const lost = Math.floor(owed / TICK_S) * TICK_S; dropped += lost; owed -= lost; }
  }
  if (drive.state === 'shot') { steps = 0; real = 0; }
  let ms = 0, ran = 0;
  for (; ran < steps && drive.state !== 'shot'; ran++) {
    Object.assign(was, { x: fig.x, y: fig.y });
    drive.tick();
    occ = view.occupancy();
    aimNow();
    move(TICK_S); fire(TICK_S); fly();
    // The hose's aim is from straight down, positive toward +x; the page's is from +x, anticlockwise.
    const [mx, my] = muzzle();
    const cx = (mx / W) * canvas.width, cy = (1 - my / H) * canvas.height;
    const stream = GUNS[gun].stream && mouse.left;
    const t0 = performance.now();
    view.step(cx, cy, stream, false, PLASMA.width, LAVA, aim + Math.PI / 2, pressure);
    ms += performance.now() - t0;
  }
  if (!ran) { occ = view.occupancy(); aimNow(); }
  view.present();
  for (const s of sparks) { s.x += s.vx * real; s.y += s.vy * real; s.vy -= G * PX * real; }
  sparks = sparks.filter((s) => (s.t -= real) > 0);
  trails = trails.filter((x) => (x.t -= real) > 0);
  flashes = flashes.filter((x) => (x.t -= real) > 0);
  stats.frames++; stats.ticks += ran;
  draw(FIXED ? 1 : Math.min(1, owed / TICK_S));
  bar();
  back.frame(cam, t);
  if (ran) { rec.frame(ran, ms / ran); drive.guard(); }
  const why = view.failed?.();
  if (why) { $('why').textContent = `GPU stopped: ${why}`; return; }
  requestAnimationFrame(frame);
}

function aimNow() {
  const [sx, sy] = shoulder();
  aim = Math.atan2(mouse.y - sy, mouse.x - sx);
  fig.face = Math.cos(aim) >= 0 ? 1 : -1;
}
// The recorder and the plan runner see the page through this, read only but for the inputs a plan sets.
const api = {
  fig, keys, mouse, cam, stats, view, level, W, H, choose, guns: GUNS, materials: MATS.map(({ id, name, family }) => ({ id, name, family })), pixel_m: SIZE_M, tick_s: TICK_S, solid,
  tick: () => view.ticks(), aim: () => aim, gunIndex: () => gun, flashes: () => flashes, flying: () => flying,
  occupancy: () => occ, joints: () => [], feet: () => null, jointNames: [],
  nade: (x, y, fuse) => view.lob(x, y, fuse),
  paint: (m, x0, y0, x1, y1) => view.paint(byName[m].id, x0, y0, x1, y1),
};
const rec = recorder(api);
const drive = driver({ ...api, rec });
requestAnimationFrame(frame);

// For the headless checks: the page's state and a way to drive it.
globalThis.demo = {
  stats, fig, mouse, keys, choose, W, H,
  gun: () => GUNS[gun].name,
  flying: () => flying,
  dropped: () => dropped, seed: SEED,
  occupied: () => occ.reduce((n, v) => n + (v === 1 ? 1 : 0), 0),
  occupancy: () => occ,
  particles: () => view.particles(),
  refused: () => view.refused(),
  substeps: () => view.substeps(),
  vmax: () => view.vmax(),
  level, rec, drive, fixed: FIXED, clear,
  play: (plan, opts) => drive.play(plan, opts),
};
