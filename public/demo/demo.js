// The blast demo: a figure with four guns on the WebGPU sandbox. Everything that breaks or flies is the engine's
// (ADR 0064): the ground is drawn in its materials, `strike` decides what a round breaks, throws and glances off, and
// the chips it knocks loose join the engine where they broke and fly there. The page owns the figure, its rounds in
// flight, the sparks, and the bar.
// POTENTIAL: a scrolling world many screens wide, drawn by a generator whose caves are proven walkable.

import * as cpu from '../viewer/cpu.js';
import * as gpu from '../viewer/gpu.js';
import { buildLevel } from './level.js';
import { recorder } from './record.js';
import { driver } from './drive.js';
import { backdrop } from './backdrop.js';

const SIZE_M = 0.015, SCENE = 3, TICK_S = 1 / 60;
const PX = 1 / SIZE_M, G = 9.81;
const FIG = { w: 7, h: 22, run: 110, jump: 230 };
const PLASMA = { width: 2, share: 0.2 };
const LAVA = 7;
// Rounds by their real mass and muzzle speed: a 5.56 mm rifle round, 00 buckshot, a 40 mm grenade.
const GUNS = [
  { key: '1', name: 'rifle', rate: 11, mass: 0.004, speed: 900, spread: 0.012, pellets: 1 },
  { key: '2', name: 'shotgun', rate: 1.6, mass: 0.0035, speed: 400, spread: 0.07, pellets: 9 },
  { key: '3', name: 'grenade', rate: 1.2, mass: 0.23, speed: 22, spread: 0.01, pellets: 1, fuse: 1.6, frags: 48, frag_mass: 0.0005, frag_speed: 700 },
  { key: '4', name: 'plasma', rate: 0, stream: true },
];

// `?fixed` steps one tick a frame, and only once the particle copy of the tick before has landed, so a plan run
// twice meets the same matter (pixel-game-4#9); `?seed=n` seeds the spread and the fragments, as `?fixed` does.
const Q = new URLSearchParams(location.search);
const FIXED = Q.has('fixed');
const rand = (() => {
  if (!FIXED && !Q.has('seed')) return Math.random;
  let a = Number(Q.get('seed') ?? 1) >>> 0;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
})();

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
const keys = new Set();
const mouse = { x: 0, y: 0, left: false, right: false };
let gun = 0, lastGun = 0, aim = 0, cool = 0;
let rounds = [], sparks = [], trails = [], nades = [], flashes = [];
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
  let impulse = 0;
  for (let p = 0; p < g.pellets; p++) {
    const a = aim + (rand() - 0.5) * 2 * g.spread;
    const v = g.speed * (1 + (rand() - 0.5) * 0.04);
    impulse += g.mass * v;
    const r = { x: mx, y: my, vx: Math.cos(a) * v, vy: Math.sin(a) * v, mass: g.mass, age: 0, id: stats.shots * 16 + p };
    if (g.fuse) nades.push({ ...r, fuse: g.fuse, g }); else rounds.push(r);
  }
  rec.shot(g.name, mx, my, aim, g.pellets, impulse);
}

// A round's flight for one frame: gravity, then the engine's march through the matter.
function flyRounds(dt) {
  for (const r of rounds) {
    r.vy -= G * dt; r.age += dt;
    const x0 = r.x, y0 = r.y, vx0 = r.vx, vy0 = r.vy, v0 = Math.hypot(r.vx, r.vy);
    const out = view.strike(r.x, r.y, r.vx, r.vy, r.mass, dt);
    [r.x, r.y, r.vx, r.vy] = [out[0], out[1], out[2], out[3]];
    const v1 = Math.hypot(r.vx, r.vy);
    trails.push({ x0, y0, x1: r.x, y1: r.y, t: 0.05, w: Math.min(1, v0 / 900) });
    events(out);
    rec.strike(out, r.mass, r.id);
    if (v1 > 0 && (r.vx * vx0 + r.vy * vy0) < Math.cos(0.35) * v0 * v1) stats.ricochets++;
    r.dead = v1 < 30 || r.x < 0 || r.x >= W || r.y < 0 || r.y >= H || r.age > 2;
    if (r.dead) rec.end(r.id, r.x, r.y, v1);
  }
  rounds = rounds.filter((r) => !r.dead);
}

function events(out) {
  for (let i = 4; i + 5 < out.length; i += 6) {
    const [kind, x, y, vx, vy, m] = [out[i], out[i + 1], out[i + 2], out[i + 3], out[i + 4], out[i + 5]];
    if (kind === 1) { stats.broken++; stats.chips++; }
    else sparks.push({ x, y, vx: vx * PX, vy: vy * PX, t: 0.12 + rand() * 0.15 });
  }
}

function flyNades(dt) {
  for (const n of nades) {
    n.fuse -= dt;
    n.vy -= G * dt;
    const nx = n.x + n.vx * dt * PX, ny = n.y + n.vy * dt * PX;
    if (solid(nx, n.y)) n.vx *= -0.35; else n.x = nx;
    if (solid(n.x, ny)) { n.vy *= -0.35; n.vx *= 0.8; } else n.y = ny;
    if (n.fuse <= 0) {
      const g = n.g;
      for (let k = 0; k < g.frags; k++) {
        const a = (k / g.frags) * Math.PI * 2 + rand() * 0.1;
        rounds.push({ x: n.x, y: n.y, vx: Math.cos(a) * g.frag_speed, vy: Math.sin(a) * g.frag_speed, mass: g.frag_mass, age: 0, id: -(stats.blasts * 64 + k + 1) });
      }
      flashes.push({ x: n.x, y: n.y, t: 0.18, r: 16, born: view.ticks() });
      rec.blast(n.x, n.y); stats.blasts++;
      n.done = true;
    }
  }
  nades = nades.filter((n) => !n.done);
}

function draw() {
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
  const { x, y } = fig;
  ctx.fillStyle = '#0b0b0a';
  ctx.fillRect(x - FIG.w / 2, y, FIG.w, FIG.h - 6);
  ctx.beginPath(); ctx.arc(x, y + FIG.h - 3, 3, 0, Math.PI * 2); ctx.fill();
  ctx.fillStyle = '#f3f1ea'; ctx.fillRect(x + fig.face * 1.5 - 0.5, y + FIG.h - 3.5, 1, 1);
  ctx.save(); ctx.translate(...shoulder()); ctx.rotate(aim);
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
  rounds = []; sparks = []; trails = []; nades = []; flashes = [];
  build();
  Object.assign(fig, { x: level.spawn[0], y: level.spawn[1], vx: 0, vy: 0 });
}

const [, hi] = view.hose_range(PLASMA.width);
const pressure = hi * PLASMA.share;
build();

let last = performance.now(), owed = 0;
function frame(t) {
  // A frame's time can come before the clock read at the start; a negative count would reach wasm as a u32.
  let real = Math.max(0, Math.min(0.1, (t - last) / 1000));
  last = t;
  owed += real;
  let ticks = Math.max(0, Math.min(2, Math.floor(owed / TICK_S)));
  owed -= ticks * TICK_S;
  if (owed > TICK_S) owed = 0;
  // Under ?fixed a plan's shot holds the clock; asking for a copy then would let the next tick see a fresher one, or
  // not, as the GPU's timing falls: the copy the game sees is always the tick before's.
  if (!FIXED || drive.state !== 'shot') view.sense();
  if (FIXED) { ticks = view.copy_tick() >= view.ticks() - 1 ? 1 : 0; real = ticks * TICK_S; }
  if (drive.state === 'shot') { ticks = 0; real = 0; }
  if (ticks) drive.tick();
  const dt = ticks * TICK_S;
  occ = view.occupancy();
  const [sx, sy] = shoulder();
  aim = Math.atan2(mouse.y - sy, mouse.x - sx);
  fig.face = Math.cos(aim) >= 0 ? 1 : -1;
  if (dt > 0) { move(dt); fire(dt); flyRounds(dt); flyNades(dt); }
  for (const s of sparks) { s.x += s.vx * real; s.y += s.vy * real; s.vy -= G * PX * real; }
  sparks = sparks.filter((s) => (s.t -= real) > 0);
  trails = trails.filter((x) => (x.t -= real) > 0);
  flashes = flashes.filter((x) => (x.t -= real) > 0);
  // The hose's aim is from straight down, positive toward +x; the page's is from +x, anticlockwise.
  const [mx, my] = muzzle();
  const cx = (mx / W) * canvas.width, cy = (1 - my / H) * canvas.height;
  const stream = GUNS[gun].stream && mouse.left;
  const t0 = performance.now();
  view.frame(ticks, cx, cy, stream, false, PLASMA.width, LAVA, aim + Math.PI / 2, pressure);
  const ms = ticks ? (performance.now() - t0) / ticks : 0;
  stats.frames++; stats.ticks += ticks;
  draw(); bar();
  back.frame(cam, t);
  if (ticks) { rec.frame(ticks, ms); drive.guard(); }
  const why = view.failed?.();
  if (why) { $('why').textContent = `GPU stopped: ${why}`; return; }
  requestAnimationFrame(frame);
}
// The recorder and the plan runner see the page through this, read only but for the inputs a plan sets.
const api = {
  fig, keys, mouse, cam, stats, view, level, W, H, choose, guns: GUNS, materials: MATS.map(({ id, name, family }) => ({ id, name, family })), pixel_m: SIZE_M, tick_s: TICK_S, solid,
  tick: () => view.ticks(), aim: () => aim, gunIndex: () => gun, flashes: () => flashes, flying: () => ({ rounds: rounds.length, nades: nades.length }),
  occupancy: () => occ, joints: () => [], feet: () => null, jointNames: [],
  nade: (x, y, fuse) => nades.push({ x, y, vx: 0, vy: 0, mass: GUNS[2].mass, age: 0, fuse, g: GUNS[2] }),
  paint: (m, x0, y0, x1, y1) => view.paint(byName[m].id, x0, y0, x1, y1),
};
const rec = recorder(api);
const drive = driver({ ...api, rec });
requestAnimationFrame(frame);

// For the headless checks: the page's state and a way to drive it.
globalThis.demo = {
  stats, fig, mouse, keys, choose, W, H,
  gun: () => GUNS[gun].name,
  flying: () => ({ rounds: rounds.length, nades: nades.length }),
  occupied: () => occ.reduce((n, v) => n + (v === 1 ? 1 : 0), 0),
  occupancy: () => occ,
  particles: () => view.particles(),
  refused: () => view.refused(),
  substeps: () => view.substeps(),
  vmax: () => view.vmax(),
  level, rec, drive, fixed: FIXED, clear,
  play: (plan, opts) => drive.play(plan, opts),
};
