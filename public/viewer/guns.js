// The weapons tool (pixel-game-4#110, #130, docs/plans/weapons.md "The tool"): the cursor is the muzzle, the aim is the
// hose's (arrows or WASD, set from outside as `aim`, rad from +x anticlockwise), a click fires one shot and a hold
// fires at the gun's rate. The rounds are the engine's (`GpuView::fire` and `fly`, crates/webgpu/src/
// strike.rs, as the blast demo calls them): flown by jp-play through the live matter, one engine tick a step, never
// as particles. This file only asks for shots and draws what the engine reports: the tracers, muzzle flash and smoke,
// impact dust, on a canvas of their own over the view, so the brush overlay's held picture is left alone. The
// direction arrow at the cursor is the hose's, drawn by the page's overlay.

import { drawRocket } from './rocket.js';
import { Debris } from './debris.js';
import { Laser, watts } from './laser.js';

// The palette order; the hand grenade is the blast demo's, not offered here. The laser is a beam, not a guns.toml row.
export const ORDER = ['rifle', 'pistol', 'shotgun', 'laser', 'launcher', 'rocket'];
// What each tile says, from the gun's data/guns.toml row; the rate comes from the engine.
// The projectiles fly a quarter of their speed so they can be seen (#178) and strike at the full one.
const BLURB = { rifle: '5.56 mm, 4 g at 900 m/s, flown at a quarter of it', pistol: '9 mm, 8 g at 360 m/s, flown at a quarter of it, semi-automatic', shotgun: '00 buckshot, nine pellets at 400 m/s, flown at a quarter of it', laser: 'a beam held on, its power and width on the sliders', launcher: '40 mm grenade, 230 g at 76 m/s, flown at a quarter of it; seats in soft ground, bounces off hard, flashes three times and goes off', rocket: 'a third-size RPG-7 with the full warhead, slowed so it can be watched: 1.25 m/s, its smoky motor to 2 m/s; goes off where it strikes' };
// A grenade: its body, px across (40 mm), and how long each of its three flashes lasts, s.
// The 40 mm grenade drawn to size, 103 mm long and 40 mm across at 1.5 cm a pixel, pale-rimmed so it reads on the dark
// backdrop; once seated only its flashes show, the body being inside what it struck.
const NADE_PX = 2.7, NADE_LEN_PX = 6.9, BLINK_S = 0.09;
// A press fires at once; held this many seconds it goes on firing at the gun's rate.
const HOLD_S = 0.25;
// A tracer is the last TRACER_PX of a round's tick (8 px of it is a metre at 1.5 cm a pixel), and fades over TRACER_S
// of real time.
const TRACER_PX = 60, TRACER_S = 0.06, FLASH_S = 0.05, SPARK_S = 0.15;
// Tracer: a 1 px core with a bright 3 px head, a faint 3 px air-disturbance line along the whole path, and a few 1 px sparks
// left along it. Muzzle flash: two frames, a white core, 3 to 5 petals biased along the aim, a wide faint light pulse.
// Practice taken from docs/plans/weapons.md "Tracer and muzzle flash" (sources there).
const TRACER_HEAD_PX = 3, TRACER_SPARKS = [3, 5], FLASH_PETALS = [3, 5], PULSE_PX = 34;
// The muzzle flash: sparks in a cone along the aim, px/s and s, and the smoke puff after it.
const FLASH_SPARKS = [4, 6], FLASH_CONE = 0.35, FLASH_SPEED = [160, 380], FLASH_LIFE = [0.1, 0.25];
// World pixel size, m: dust speeds come from the engine in m/s.
const PX_M = 0.015;
const SMOKE_LIFE = 0.9, SMOKE_PX = 5;
// Dust where a crater is dug: a grain of the hit material's colour, flying with the velocity the engine gave it.
const DUST_LIFE = 0.6, DUST_MAX = 160, DUST_GRAV = 650;
// A round through water reports a thousand wake events; only this many are drawn at once.
const SPARK_MAX = 400;
// Bubbles along a round's path through a liquid: VISUAL ONLY, drawn on the overlay and never in the simulation (the
// engine has no bubble hook). The engine reports the wet stretch of each round's path (event kind 4); a bubble every
// BUBBLE_EVERY_PX along it, 0.5 to 1.4 px across, rising 20 to 40 px/s (0.3 to 0.6 m/s) with a little sway, gone in
// 0.6 to 1.1 s with a two-frame ring where it pops.
const BUBBLE_EVERY_PX = 2.5, BUBBLE_MAX = 220, BUBBLE_LIFE = [0.6, 1.1], BUBBLE_RISE = [20, 40], BUBBLE_R = [0.5, 1.4], POP_S = 0.04;
// Fragments (event kind 5, #166) and their dust: VISUAL ONLY, flown and drawn by debris.js. Steel's sparks (kind 2)
// fly and fall under gravity and a light drag here.
const GRAV_PX = 9.81 / 0.015;
// A number in [0, 1) from an event's numbers: the overlay's jitter, so that drawing draws no randomness of its own.
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };
// Fire-aim line and muzzle in the tool's colour (cursor.js TOOL.gun).
const INK = '255, 92, 92';

export class Guns {
  // `view` the GPU view, `holder` the div over the canvas, w by ht view pixels whose corner is world pixel (x0, y0).
  constructor(view, holder, w, ht, x0, y0) {
    Object.assign(this, { view, w, ht, x0, y0, aim: 0, cool: 0, held: null, shots: 0, tracers: [], flashes: [], sparks: [], smoke: [], dust: [], bubbles: [], waterTop: { y: -1, t: 0 }, rgb: [], inFlight: 0, last: performance.now(), drawn: false });
    this.rows = JSON.parse(view.guns());
    // Material colours for the dust, by id.
    const mats = JSON.parse(view.materials());
    for (const m of mats) this.rgb[m.id] = m.rgb;
    this.debris = new Debris(view, w, ht, mats);
    this.laser = view.laser_row ? new Laser(view) : null;
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'over gunlay';
    this.canvas.width = w; this.canvas.height = ht;
    holder.append(this.canvas);
    this.name = ORDER[0];
    this.fired = 0;
    // What the engine has reported, for the checks: rounds flown, pixels broken, other strikes, and the farthest a round went, px.
    this.stats = { rounds: 0, broke: 0, struck: 0, reach: 0, log: [] };
    // The engine sizes its map of what is loose to the world; without this a round has nothing to fly through.
    view.game_world(w, ht);
  }

  index(name = this.name) { return this.rows.findIndex((g) => g.name === name); }
  row(name = this.name) { return name === 'laser' ? { name, rate: 0 } : this.rows[this.index(name)]; }
  // A gun whose grenades carry a charge: the charge slider shows for it.
  charged(name) { return !!this.row(name)?.charge; }
  has(name) { return name === 'laser' ? !!this.laser : this.index(name) >= 0; }
  pick(name) { if (this.has(name)) { this.laser?.off(); this.name = name; } }
  // What the panel says of the gun picked.
  label(name = this.name) { return name === 'laser' ? `laser, ${watts(this.laser.power)} over ${this.laser.diameter} mm, held` : `${name}, ${this.row(name).rate} a second held`; }
  // Anything to draw or fly: the page keeps sensing the matter while this is so.
  busy() { return !!this.held || !!this.laser?.busy() || this.inFlight > 0 || this.tracers.length > 0 || this.flashes.length > 0 || this.sparks.length > 0 || this.smoke.length > 0 || this.dust.length > 0 || this.debris.busy() || this.bubbles.length > 0; }

  // The press: the cursor is the muzzle and the shot goes now; held, the gun goes on firing at its rate.
  press(x, y, paused) {
    this.held = { x, y, t: 0, shots: 0 };
    this.cool = 0;
    // The press's shot counts against the rate: a slow gun held does not fire again at HOLD_S.
    if (!paused && this.name !== 'laser') { this.shoot(this.held); this.cool = 1 / (this.row()?.rate || 1); }
  }

  // The cursor moved: the muzzle with it.
  point(x, y) {
    const h = this.held;
    if (h) { h.x = x; h.y = y; }
  }

  release() { this.held = null; this.laser?.off(); }

  shoot(h) {
    const row = this.row();
    if (!row) return;
    this.view.fire(this.index(), h.x, h.y, this.aim);
    h.shots++;
    this.fired++;
    const size = row.pellets > 1 ? 1.4 : this.name === 'pistol' ? 0.8 : 1;
    const np = FLASH_PETALS[0] + Math.floor(Math.random() * (FLASH_PETALS[1] - FLASH_PETALS[0] + 1));
    const petals = Array.from({ length: np }, (_, i) => ({ a: (i - (np - 1) / 2) * 0.32 + (Math.random() - 0.5) * 0.16, len: (13 + Math.random() * 9) * size }));
    this.flashes.push({ x: h.x, y: h.y, t: FLASH_S, muz: true, aim: this.aim, r: 4.5 * size, petals, size });
    this.muzzle(h.x, h.y, row.pellets > 1 ? 1.4 : this.name === 'pistol' ? 0.8 : 1);
  }

  // Sparks in a cone along the aim and a puff of smoke drifting up: JS only, there is no way to put soot into the
  // engine's air.
  muzzle(x, y, size) {
    const [lo, hi] = FLASH_SPARKS;
    const n = Math.round((lo + Math.random() * (hi - lo)) * Math.min(1.3, size));
    for (let i = 0; i < n; i++) {
      const a = this.aim + (Math.random() - 0.5) * 2 * FLASH_CONE;
      const v = (FLASH_SPEED[0] + Math.random() * (FLASH_SPEED[1] - FLASH_SPEED[0])) * size;
      const life = FLASH_LIFE[0] + Math.random() * (FLASH_LIFE[1] - FLASH_LIFE[0]);
      this.sparks.push({ x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, t: life, life, hot: true });
    }
    this.smoke.push({ x: x + Math.cos(this.aim) * 2, y: y + Math.sin(this.aim) * 2, vx: Math.cos(this.aim) * 14, vy: 22, r: SMOKE_PX * size, t: SMOKE_LIFE });
  }

  // One engine tick of the trigger and of everything in flight; call before the tick runs. `dt` is the tick, s.
  tick(dt) {
    const h = this.held;
    if (h && this.name === 'laser') {
      this.laser.tick(h.x, h.y, this.aim);
      this.fired++;
    } else if (h) {
      h.t += dt;
      if (h.t < HOLD_S) this.cool = Math.max(0, this.cool - dt);
      else {
        // The carry keeps the mean rate exact between ticks; a slow frame never banks a burst.
        this.cool -= dt;
        if (this.cool <= 0) {
          this.cool = Math.max(0, this.cool + 1 / (this.row()?.rate || 1));
          this.shoot(h);
        }
      }
    }
    this.fly();
  }

  // One step of the rounds in flight, as public/demo/demo.js reads `GpuView::fly`: the rounds and grenades in flight,
  // then a record per round flown (1, id, mass, x0, y0, v0, ricochet, done, n, n numbers of its strike) and per burst.
  fly() {
    const o = this.view.fly();
    this.inFlight = o[0] + o[1];
    this.nades = [];
    for (let k = 0; k < o[1]; k++) { const j = 2 + 5 * k; this.nades.push({ x: o[j], y: o[j + 1], fuse: o[j + 2], aim: o[j + 3], rocket: o[j + 4] === 1 || o[j + 4] === 2, burning: o[j + 4] === 2, seated: o[j + 4] === 3 }); }
    let i = 2 + 5 * o[1];
    while (i < o.length) {
      if (o[i] === 2) {
        const n = o[i + 3], b = o.subarray(i + 4, i + 4 + n);
        this.flashes.push({ x: o[i + 1], y: o[i + 2], t: 0.18, r: 14 + 0.6 * b[8] / 0.015 });
        this.stats.blasts = (this.stats.blasts ?? 0) + 1;
        this.stats.blast = { energy: b[0], bond: b[1], thrown: b[2], heat: b[3], air: b[4], cells: b[5], kg: b[6], throw: b[7], reach: b[8], loose: b[9] };
        i += 4 + n; continue;
      }
      // The muzzle gas (3, x, y, aim, n, then n numbers of events): what it blew loose, as dust.
      if (o[i] === 3) { const n = o[i + 4]; this.events(o.subarray(i + 5, i + 5 + n), 0); i += 5 + n; continue; }
      const [, , x0, y0, v0, , , n] = o.subarray(i + 1, i + 9);
      const out = o.subarray(i + 9, i + 9 + n);
      i += 9 + n;
      this.stats.rounds++;
      if (this.stats.log.length < 6) this.stats.log.push({ x0, y0, v0, n, out: Array.from(out).map((v) => Math.round(v * 10) / 10) });
      this.stats.reach = Math.max(this.stats.reach, Math.hypot(out[0] - x0, out[1] - y0));
      const trc = { x0, y0, x1: out[0], y1: out[1], t: TRACER_S, w: Math.min(1, v0 / 900) };
      this.tracers.push(trc);
      const ns = TRACER_SPARKS[0] + Math.floor(Math.random() * (TRACER_SPARKS[1] - TRACER_SPARKS[0] + 1));
      for (let q = 0; q < ns && this.sparks.length < SPARK_MAX; q++) {
        const u = Math.random();
        this.sparks.push({ x: x0 + (out[0] - x0) * u + (Math.random() - 0.5) * 2, y: y0 + (out[1] - y0) * u + (Math.random() - 0.5) * 2, t: 0.05 + Math.random() * 0.08, tiny: true });
      }
      this.events(out, 4);
    }
  }

  // Events from `from` on, six each: kind, x, y, vx, vy, material. Kind 1 broke a pixel, 2 sparked, 3 is a grain thrown
  // by a crater or the muzzle gas, 4 a wake, 5 a fragment, 6 a puff.
  events(out, from) {
    for (let k = from; k + 5 < out.length; k += 6) {
      const kind = out[k];
      if (kind === 3) {
        if (this.dust.length < DUST_MAX) this.dust.push({ x: out[k + 1], y: out[k + 2], vx: out[k + 3] / PX_M, vy: out[k + 4] / PX_M, rgb: this.rgb[out[k + 5]] ?? [200, 180, 140], t: DUST_LIFE * (0.6 + 0.4 * Math.random()) });
        this.stats.dust = (this.stats.dust ?? 0) + 1;
        continue;
      }
      if (kind === 4) { this.wake(out[k + 1], out[k + 2], out[k + 3], out[k + 4], out[k + 5]); continue; }
      if (kind === 5) { this.debris.add(out.subarray(k + 1, k + 6)); continue; }
      // A puff (a crater's fines, a muzzle's smoke): the engine's air has it already (strike.rs `fly`).
      if (kind === 6) { this.stats.puffs = (this.stats.puffs ?? 0) + 1; continue; }
      if (kind === 2 && this.sparks.length < SPARK_MAX) {
        const life = SPARK_S * (1.5 + 2 * hash(out[k + 1], out[k + 3], out[k + 4]));
        this.sparks.push({ x: out[k + 1], y: out[k + 2], vx: out[k + 3] / PX_M, vy: out[k + 4] / PX_M, t: life, life, hot: true, fall: true });
        this.stats.struck++;
        continue;
      }
      if (this.sparks.length < SPARK_MAX) this.sparks.push({ x: out[k + 1], y: out[k + 2], t: SPARK_S, hit: kind === 1 });
      this.stats[kind === 1 ? 'broke' : 'struck']++;
    }
  }

  // A trail of bubbles from (x0, y0) to (x1, y1), the stretch of a round's path through the liquid of material `mat`.
  wake(x0, y0, x1, y1, mat) {
    const len = Math.hypot(x1 - x0, y1 - y0), n = Math.max(1, Math.round(len / BUBBLE_EVERY_PX));
    const c = this.rgb[mat] ?? [140, 180, 220], rgb = c.map((v) => Math.round(120 + 0.5 * v));
    this.stats.bubbles = (this.stats.bubbles ?? 0) + n;
    // The surface they rise to: the highest point any wet stretch began at in the last three seconds (the entry), else
    // this stretch's own highest point.
    const now = performance.now();
    if (now - this.waterTop.t > 3000 || Math.max(y0, y1) > this.waterTop.y) this.waterTop = { y: Math.max(y0, y1), t: now };
    const top = this.waterTop.y;
    const r = (a) => a[0] + Math.random() * (a[1] - a[0]);
    for (let i = 0; i < n && this.bubbles.length < BUBBLE_MAX; i++) {
      const u = (i + Math.random()) / n;
      const life = r(BUBBLE_LIFE);
      this.bubbles.push({ x: x0 + (x1 - x0) * u, y: y0 + (y1 - y0) * u, r: r(BUBBLE_R), vy: r(BUBBLE_RISE), ph: Math.random() * 6.28, t: life, life, rgb, top });
    }
  }

  // Each frame, in real time: the aim line from the muzzle to the pointer while held, and the tracers fading.
  draw(show) {
    const now = performance.now();
    const real = Math.min(0.1, (now - this.last) / 1000);
    this.last = now;
    const live = (a) => a.filter((e) => (e.t -= real) > 0);
    for (const e of [...this.sparks, ...this.smoke, ...this.dust]) if (e.vx !== undefined && !e.fall) {
      e.x += e.vx * real; e.y += e.vy * real;
      if (e.rgb) e.vy -= DUST_GRAV * real;
      else if (e.r) { e.r += 5 * real; e.vx *= 0.97; }
      else { e.vx *= 0.96; e.vy *= 0.96; }
    }
    this.debris.step(real);
    for (const e of this.sparks.filter((q) => q.fall)) {
      // Quadratic drag in m: dv/dt = -k |v| v, with v in px/s, so k |v| PX_M per second; exact per step for the speed.
      const sp = Math.hypot(e.vx, e.vy), f = 1 / (1 + (e.k ?? 0.4) * sp * PX_M * real);
      e.vx *= f; e.vy = e.vy * f - GRAV_PX * real;
      e.x += e.vx * real; e.y += e.vy * real;
    }
    for (const b of this.bubbles) {
      b.y += b.vy * real; b.x += Math.sin(b.ph + b.t * 7) * 6 * real;
      if (b.y >= b.top) { b.y = b.top; b.t = Math.min(b.t, POP_S); }
    }
    this.bubbles = live(this.bubbles);
    this.tracers = live(this.tracers); this.flashes = live(this.flashes); this.sparks = live(this.sparks); this.smoke = live(this.smoke); this.dust = live(this.dust);
    const any = this.laser?.busy() || this.nades?.length || this.tracers.length || this.flashes.length || this.sparks.length || this.smoke.length || this.dust.length || this.debris.busy() || this.bubbles.length;
    if (!any && !this.drawn) return;
    this.drawn = !!any;
    const g = this.canvas.getContext('2d');
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, this.w, this.ht);
    if (!any || !show) return;
    // World pixels, y up.
    g.setTransform(1, 0, 0, -1, -this.x0, this.ht + this.y0);
    g.globalCompositeOperation = 'lighter';
    for (const f of this.flashes) {
      if (f.muz) {
        const k = Math.min(1, f.t / FLASH_S);
        const pulse = g.createRadialGradient(f.x, f.y, 0, f.x, f.y, PULSE_PX * f.size);
        pulse.addColorStop(0, `rgba(255,190,100,${0.5 * k})`); pulse.addColorStop(1, 'rgba(255,140,40,0)');
        g.fillStyle = pulse; g.fillRect(f.x - PULSE_PX * f.size, f.y - PULSE_PX * f.size, PULSE_PX * f.size * 2, PULSE_PX * f.size * 2);
        for (const pt of f.petals) {
          const a = f.aim + pt.a, nx = -Math.sin(a), ny = Math.cos(a), w = 2.4 * f.size;
          g.fillStyle = `rgba(255,${Math.round(170 + 60 * k)},90,${0.9 * k})`;
          g.beginPath();
          g.moveTo(f.x + nx * w, f.y + ny * w); g.lineTo(f.x + Math.cos(a) * pt.len, f.y + Math.sin(a) * pt.len); g.lineTo(f.x - nx * w, f.y - ny * w);
          g.closePath(); g.fill();
        }
        g.fillStyle = `rgba(255,252,235,${k})`;
        g.beginPath(); g.arc(f.x, f.y, f.r, 0, 6.2832); g.fill();
        continue;
      }
      const a = Math.min(1, f.t * 14);
      const r = g.createRadialGradient(f.x, f.y, 0, f.x, f.y, f.r);
      r.addColorStop(0, `rgba(255,240,200,${a})`); r.addColorStop(1, 'rgba(255,140,40,0)');
      g.fillStyle = r; g.fillRect(f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
    }
    for (const t of this.tracers) {
      const dx = t.x1 - t.x0, dy = t.y1 - t.y0, len = Math.hypot(dx, dy) || 1;
      const ux = dx / len, uy = dy / len;
      const tail = Math.min(len, TRACER_PX);
      const sx = t.x1 - ux * tail, sy = t.y1 - uy * tail;
      const a = Math.min(1, t.t / TRACER_S);
      g.lineCap = 'butt';
      g.strokeStyle = `rgba(255,225,170,${0.09 * a})`; g.lineWidth = 3;
      g.beginPath(); g.moveTo(t.x0, t.y0); g.lineTo(t.x1, t.y1); g.stroke();
      const grad = g.createLinearGradient(sx, sy, t.x1, t.y1);
      grad.addColorStop(0, 'rgba(255,200,110,0)'); grad.addColorStop(1, `rgba(255,240,200,${a * 0.8})`);
      g.strokeStyle = grad; g.lineWidth = 1;
      g.beginPath(); g.moveTo(sx, sy); g.lineTo(t.x1, t.y1); g.stroke();
      g.strokeStyle = `rgba(255,255,235,${a})`; g.lineWidth = 1.4;
      g.beginPath(); g.moveTo(t.x1 - ux * TRACER_HEAD_PX, t.y1 - uy * TRACER_HEAD_PX); g.lineTo(t.x1, t.y1); g.stroke();
    }
    this.laser?.draw(g);
    this.drawNades(g);
    g.globalCompositeOperation = 'source-over';
    for (const sm of this.smoke) {
      const a = Math.max(0, sm.t / SMOKE_LIFE) * 0.22;
      const r = g.createRadialGradient(sm.x, sm.y, 0, sm.x, sm.y, sm.r);
      r.addColorStop(0, `rgba(70,70,72,${a})`); r.addColorStop(1, 'rgba(70,70,72,0)');
      g.fillStyle = r; g.fillRect(sm.x - sm.r, sm.y - sm.r, sm.r * 2, sm.r * 2);
    }
    for (const b of this.bubbles) {
      const popping = b.t < POP_S, a = popping ? 0.5 : 0.55 * Math.min(1, b.t * 8);
      g.strokeStyle = `rgba(${b.rgb[0]},${b.rgb[1]},${b.rgb[2]},${a})`; g.lineWidth = 0.5;
      g.beginPath(); g.arc(b.x, b.y, popping ? b.r * 1.7 : b.r, 0, 6.2832); g.stroke();
    }
    for (const d of this.dust) {
      g.fillStyle = `rgba(${d.rgb[0]},${d.rgb[1]},${d.rgb[2]},${Math.min(1, d.t * 4)})`;
      g.fillRect(d.x - 0.5, d.y - 0.5, 1, 1);
    }
    this.debris.draw(g);
    g.globalCompositeOperation = 'source-over';
    for (const s of this.sparks) {
      if (s.hot) {
        const k = Math.min(1, s.t / s.life);
        g.strokeStyle = `rgba(255,${Math.round(150 + 90 * k)},${Math.round(60 + 90 * k)},${Math.min(1, s.t * 10)})`; g.lineWidth = 0.7;
        g.beginPath(); g.moveTo(s.x, s.y); g.lineTo(s.x - s.vx * 0.02, s.y - s.vy * 0.02); g.stroke();
        continue;
      }
      if (s.tiny) { g.fillStyle = `rgba(255,235,170,${Math.min(1, s.t * 12)})`; g.fillRect(s.x - 0.5, s.y - 0.5, 1, 1); continue; }
      g.fillStyle = s.hit ? `rgba(255,255,255,${Math.min(1, s.t * 10)})` : `rgba(255,190,90,${Math.min(1, s.t * 10)})`;
      g.fillRect(s.x - 0.5, s.y - 0.5, 1, 1);
    }
  }

  // Grenades on their way or lying where they stopped: a dark body, and once the fuse runs, three red flashes over it.
  drawNades(g) {
    const full = Math.max(0, ...this.rows.map((r) => r.fuse ?? 0));
    for (const n of this.nades ?? []) {
      if (n.rocket) { drawRocket(g, n); continue; }
      g.globalCompositeOperation = 'source-over';
      if (!n.seated) {
        const L = NADE_LEN_PX, r = NADE_PX / 2;
        g.save(); g.translate(n.x, n.y); g.rotate(n.aim);
        g.beginPath(); g.moveTo(-L / 2, -r); g.lineTo(L / 2 - r, -r); g.arc(L / 2 - r, 0, r, -1.5708, 1.5708); g.lineTo(-L / 2, r); g.closePath();
        g.fillStyle = '#56603d'; g.fill(); g.strokeStyle = '#d8d2b0'; g.lineWidth = 0.6; g.stroke();
        g.fillStyle = '#c9a227'; g.fillRect(L / 2 - r - 1.2, -r, 0.6, NADE_PX);
        g.restore();
      }
      g.globalCompositeOperation = 'lighter';
      const run = full - n.fuse;
      if (full > 0 && run > 0.005 && run % (full / 3) < BLINK_S) {
        const b = g.createRadialGradient(n.x, n.y, 0, n.x, n.y, 7);
        b.addColorStop(0, 'rgba(255,240,230,0.95)'); b.addColorStop(0.3, 'rgba(255,40,30,0.7)'); b.addColorStop(1, 'rgba(255,0,0,0)');
        g.fillStyle = b; g.fillRect(n.x - 7, n.y - 7, 14, 14);
      }
    }
  }

  // The palette's tiles: [name, title, glyph canvas] for each gun the engine has.
  tiles() {
    return ORDER.filter((n) => this.has(n)).map((name, i) => {
      const r = this.row(name);
      const how = name === 'laser' ? 'continuous while held' : `${r.rate} a second held`;
      return { name, title: `${name}: ${BLURB[name]}, ${how} (${i + 1})`, glyph: glyph(name) };
    });
  }

  free() { this.canvas.remove(); }
}

// A tile's picture: the gun in side view, in pixel blocks on the panel's dark.
function glyph(name) {
  const c = document.createElement('canvas');
  c.width = c.height = 16;
  const g = c.getContext('2d');
  g.fillStyle = '#1a1d25';
  g.fillRect(0, 0, 16, 16);
  g.fillStyle = '#c9cbd0';
  const R = {
    rifle: [[1, 6, 13, 2], [11, 5, 4, 1], [3, 8, 4, 2], [6, 8, 2, 3], [0, 6, 2, 3], [4, 4, 4, 1]],
    pistol: [[3, 6, 9, 3], [3, 9, 3, 4], [11, 5, 2, 1], [6, 9, 2, 1]],
    shotgun: [[0, 7, 16, 1], [0, 9, 16, 1], [0, 8, 5, 3], [5, 8, 3, 2]],
    laser: [[1, 6, 10, 4], [11, 7, 3, 2], [3, 10, 3, 3], [2, 5, 6, 1]],
    launcher: [[2, 5, 11, 5], [13, 6, 2, 3], [4, 10, 3, 3], [8, 10, 2, 2], [0, 6, 2, 3]],
    rocket: [[0, 7, 16, 2], [10, 5, 4, 6], [14, 6, 2, 4], [4, 9, 2, 3], [8, 9, 2, 3]],
  }[name] ?? [];
  for (const [x, y, w, h] of R) g.fillRect(x, y, w, h);
  g.fillStyle = `rgb(${INK})`;
  g.fillRect(14, 2, 1, 1); g.fillRect(12, 3, 1, 1);
  return c;
}
