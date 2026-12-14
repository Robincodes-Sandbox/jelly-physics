// The weapons' front end (pixel-game-4#110, #130, #243; ADR 0104): what every mount's shots look like. A shot is asked
// for by a mount (mount.js) from its host's gun station and flown by the engine (`GpuView::vehicle_fire` and `fly`,
// crates/webgpu/src/tank.rs and strike.rs): through the live matter, one engine tick a step, never as particles. This
// file only draws what the engine reports: the tracers, muzzle flash and smoke, impact dust, on a canvas of their own
// over the view, so the brush overlay's held picture is left alone; and it holds the one laser beam (laser.js), which a
// mount lays from its muzzle. Nothing here reads input or fires: the cursor is no longer a muzzle (#243).

import { drawObjects } from './objects.js';
import { Debris } from './debris.js';
import { Sparks } from './sparks.js';
import { Field, move, PX_M, setPixel } from './motion.js';
import { Laser, watts } from './laser.js';

// Names a row once had: the RPG was "rocket" until #186, and a link or a check that says so still finds it.
const LEGACY = { rocket: 'rpg' };
export const canon = (name) => LEGACY[name] ?? name;
// What each row is at the game's own scale, for the mount HUD's titles; at a world scale the row's label says it.
// They fly at their real speed on the world tick (#217).
export const BLURB = { rifle: '5.56 mm, 4 g at 900 m/s', pistol: '9 mm, 8 g at 360 m/s, semi-automatic', shotgun: '00 buckshot, nine pellets at 400 m/s', laser: 'a beam held on, its power and width on the sliders', launcher: '40 mm grenade, 230 g at 76 m/s; buries in soft ground, bounces and rolls on hard, flashes three times and goes off', rpg: 'PG-7V, 2.2 kg out of the tube at 120 m/s, its motor lit 17 m out takes it to 300 m/s; it crosses the 6 m box before it lights; goes off where it strikes' };
// A tracer is the last TRACER_PX of a round's tick (8 px of it is a metre at 1.5 cm a pixel), and fades over TRACER_S
// of real time.
const TRACER_PX = 60, TRACER_S = 0.06, FLASH_S = 0.05, SPARK_S = 0.15;
// Tracer: a 1 px core with a bright 3 px head, a faint 3 px air-disturbance line along the whole path, and a few 1 px sparks
// left along it. Muzzle flash: two frames, a white core, 3 to 5 petals biased along the aim, a wide faint light pulse.
// Practice taken from docs/plans/weapons.md "Tracer and muzzle flash" (sources there).
// Few and short (Robin, 6 Nov 2026, #206: "far too many of them"); one on matter is not drawn.
const TRACER_HEAD_PX = 3, TRACER_SPARKS = [1, 2], FLASH_PETALS = [3, 5], PULSE_PX = 34;
// The muzzle flash: sparks in a cone along the aim, px/s and s, and the smoke puff after it.
const FLASH_SPARKS = [1, 3], FLASH_CONE = 0.35, FLASH_SPEED = [160, 380], FLASH_LIFE = [0.08, 0.2];
// World pixel size, m: dust speeds come from the engine in m/s. It is motion.js's PX_M, the play pixel
// (pixel-game-4#218: 1.5 cm times the world scale), set by the Guns made for a view.
// Dust where a crater is dug: a grain of the hit material's colour, flying with the velocity the engine gave it, by
// motion.js's drag and gravity for a medium sand grain of DUST_M (Wentworth 1922: medium sand 0.25 to 0.5 mm). It does
// not bounce or sink: where it meets matter or a liquid it stops, and it lives DUST_LIFE, fading over its last DUST_FADE_S
// (Robin, 6 Nov 2026: "stay for a few seconds before fading slowly; those particles don't need to interact with anything").
const DUST_M = 0.0005, DUST_LIFE = [3, 4], DUST_FADE_S = 2, DUST_MAX = 160;
// Hit marks and the muzzle's and tracer's flecks drawn at once, at most.
const SPARK_MAX = 400;
// Bubble motion and surface bursts belong to jp-play. These are only marker sizes.
const BUBBLE_MIN_PX = 0.5, POP_S = 0.06;
// Fragments (event kind 5, #166) and impact sparks (kind 2, #206): VISUAL ONLY, flown and drawn by debris.js and
// sparks.js over one shared Field, by motion.js's laws.
// A number in [0, 1) from an event's numbers: the overlay's jitter, so that drawing draws no randomness of its own.
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };

const FLASH_MAX = 48;
const WAVE_MAX = 24;
const STRESS_FULL_LUT = Array.from({ length: 16 }, (_, i) => {
  const t = i / 15;
  const r = Math.min(255, Math.round(70 + 185 * Math.min(1, t * 1.4)));
  const gr = Math.max(0, Math.min(255, Math.round(160 + 95 * Math.sin(t * Math.PI))));
  const b = Math.min(255, Math.round(255 * Math.max(0, 1 - t * 1.35)));
  return `rgba(${r},${gr},${b},${(0.45 + 0.5 * t).toFixed(2)})`;
});
const STRESS_CRACK_LUT = Array.from({ length: 16 }, (_, i) => {
  const t = i / 15;
  const r = Math.min(255, Math.round(70 + 185 * Math.min(1, t * 1.4)));
  const gr = Math.max(0, Math.min(255, Math.round(120 + 95 * Math.sin(t * Math.PI))));
  const b = Math.min(255, Math.round(255 * Math.max(0, 1 - t * 1.35) + 110));
  return `rgba(${r},${gr},${b},${(0.45 + 0.5 * t).toFixed(2)})`;
});
const STRESS_HINT_LUT = Array.from({ length: 8 }, (_, i) => `rgba(255,205,110,${Math.min(0.65, (i + 1) * 0.085).toFixed(2)})`);
const STRESS_CRACK_HINT = 'rgba(255,150,70,0.72)';

export class Guns {
  // `view` the GPU view, `holder` the div over the canvas, w by ht view pixels whose corner is world pixel (x0, y0).
  constructor(view, holder, w, ht, x0, y0, px = 0.015) {
    setPixel(px);
    Object.assign(this, { view, holder, w, ht, x0, y0, shots: 0, tracers: [], flashes: [], waves: [], sparks: [], dust: [], bubbles: [], rgb: [], inFlight: 0, last: performance.now(), drawn: false, shake: { amp: 0, t: 0 }, vesselStress: null, vesselStressRevision: 0, showFullStress: false });
    this.rows = JSON.parse(view.guns());
    // Material colours for the dust, by id.
    const mats = JSON.parse(view.materials());
    for (const m of mats) this.rgb[m.id] = m.rgb;
    this.field = new Field(view, w, ht, mats);
    this.debris = new Debris(view, this.field);
    this.hot = new Sparks(view, this.field);
    this.laser = view.laser_row ? new Laser(view) : null;
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'over gunlay';
    this.canvas.width = w; this.canvas.height = ht;
    holder.append(this.canvas);
    this.fired = 0;
    // Shots the engine put in flight: `vehicle_fire` returns the momentum it launched, zero when nothing left.
    this.launched = 0;
    // What the engine has reported, for the checks: rounds flown, pixels broken, other strikes, and the farthest a round went, px.
    this.stats = { rounds: 0, broke: 0, struck: 0, reach: 0, log: [] };
    // The engine sizes its map of what is loose to the world; without this a round has nothing to fly through.
    view.game_world(w, ht);
  }

  index(name) { return this.rows.findIndex((g) => g.name === canon(name)); }
  row(name) { return name === 'laser' ? { name, rate: 0 } : this.rows[this.index(name)]; }
  // Anything to draw or fly: the page keeps sensing the matter while this is so.
  busy() { return !!this.laser?.busy() || this.inFlight > 0 || this.tracers.length > 0 || this.flashes.length > 0 || this.waves.length > 0 || this.sparks.length > 0 || this.dust.length > 0 || this.debris.busy() || this.hot.busy() || this.bubbles.length > 0 || this.shake.amp > 0.08; }

  // The sprite supplies actual swept paths separately. Share the existing flash and material debris here.
  ingestRunner(arr) {
    let start=0;
    for(let i=0;i<arr.length;i+=6) {
      if(arr[i]!==7)continue;
      if(start<i)this.events(arr.subarray(start,i),0);
      this.shot(arr[i+1],arr[i+2],arr[i+3],['','pistol','shotgun','launcher'][arr[i+4]],arr[i+5]);
      start=i+6;
    }
    if(start<arr.length)this.events(arr,start);
  }

  // Consumes flat 6-float records from `GpuView::take_explosive_fx()`:
  // [kind, x_px, y_px, radius_px, intensity, variant]
  // kind 1 = blast (variant 1 gunpowder, 2 nitro, 3 C4), 2 = spark tool, 3 = fuse spark, 4 = thermite shower, 5 = spall.
  ingestExplosives(arr) {
    if (!arr || !arr.length) return;
    for (let k = 0; k + 5 < arr.length; k += 6) {
      const kind = arr[k], x = arr[k + 1], y = arr[k + 2], r = arr[k + 3], inten = arr[k + 4], v = arr[k + 5];
      if (kind === 1) {
        // 1-frame white-hot HDR core flash + warm bloom.
        const bloomR = Math.max(18, r * 1.9);
        if (this.flashes.length < FLASH_MAX) this.flashes.push({ x, y, t: 0.14, life: 0.14, r: bloomR, blast: true, variant: v });
        // Crisp expanding shockwave ring.
        if (this.waves.length < WAVE_MAX) this.waves.push({ x, y, r0: Math.max(4, r * 0.3), r1: Math.max(28, r * 3.2), t: 0.19, life: 0.19, variant: v });
        // Off-solver ballistic incandescent sparks & embers (zero solver substep cost).
        const count = Math.min(46, Math.round(16 + inten * 20));
        for (let i = 0; i < count && this.sparks.length < SPARK_MAX; i++) {
          const a = Math.random() * 6.2832;
          const spd = (140 + Math.random() * 290) * Math.max(0.65, Math.min(1.5, inten));
          const life = 0.16 + Math.random() * 0.34;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, hot: true, grav: 320, variant: v });
        }
        // Subtle damped camera micro-shake scaled to W^(1/3).
        this.shake.amp = Math.min(6.5, Math.max(this.shake.amp, 2.0 + inten * 2.6));
        this.shake.t = 0.18;
        this.stats.blasts = (this.stats.blasts ?? 0) + 1;
      } else if (kind === 2) {
        // Spark / Detonator tool burst.
        if (this.flashes.length < FLASH_MAX) this.flashes.push({ x, y, t: 0.06, life: 0.06, r: Math.max(7, r * 1.4), blast: true, variant: 4 });
        for (let i = 0; i < 6 && this.sparks.length < SPARK_MAX; i++) {
          const a = Math.random() * 6.2832;
          const spd = 65 + Math.random() * 145;
          const life = 0.09 + Math.random() * 0.14;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, hot: true, grav: 240, variant: 4 });
        }
      } else if (kind === 3) {
        // Gunpowder open-air fuse crackle.
        if (this.flashes.length < FLASH_MAX) this.flashes.push({ x, y, t: 0.05, life: 0.05, r: 5.5, blast: true, variant: 1 });
        for (let i = 0; i < 3 && this.sparks.length < SPARK_MAX; i++) {
          const a = (Math.PI * 0.15) + Math.random() * (Math.PI * 0.7);
          const spd = 55 + Math.random() * 120;
          const life = 0.10 + Math.random() * 0.16;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, hot: true, grav: 260, variant: 1 });
        }
      } else if (kind === 4) {
        // Thermite blinding white-gold shower.
        if (this.flashes.length < FLASH_MAX) this.flashes.push({ x, y, t: 0.09, life: 0.09, r: Math.max(8, r * 2.1), blast: true, variant: 5 });
        const count = v > 0.5 ? 6 : 3;
        for (let i = 0; i < count && this.sparks.length < SPARK_MAX; i++) {
          const a = (Math.PI * 0.1) + Math.random() * (Math.PI * 0.8);
          const spd = 80 + Math.random() * 195;
          const life = 0.14 + Math.random() * 0.28;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, hot: true, grav: 360, variant: 5 });
        }
      } else if (kind === 5) {
        // Brittle glass / ice pressure spall glint.
        for (let i = 0; i < 4 && this.sparks.length < SPARK_MAX; i++) {
          const a = Math.random() * 6.2832;
          const spd = 60 + Math.random() * 140;
          const life = 0.14 + Math.random() * 0.2;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, shard: true, grav: 300 });
        }
      } else if (kind === 7) {
        // Hydraulic pressure vessel crack / rupture burst!
        const brittle = inten > 0.5;
        this.shake.amp = Math.max(this.shake.amp, Math.min(4.5, 1.4 + r * 0.22));
        if (this.flashes.length < FLASH_MAX) this.flashes.push({ x, y, t: 0.08, life: 0.08, r: Math.max(6, r * 1.1), blast: true, variant: brittle ? 3 : 2 });
        const count = brittle ? 14 : 18;
        for (let i = 0; i < count && this.sparks.length < SPARK_MAX; i++) {
          const a = Math.random() * 6.2832;
          const spd = 55 + Math.random() * 185;
          const life = 0.14 + Math.random() * 0.26;
          this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * spd, vy: Math.sin(a) * spd, t: life, life, hot: !brittle, shard: brittle, grav: 300, variant: brittle ? 3 : 2 });
        }
      }
    }
  }

  updateVesselStress(fullMap) {
    this.showFullStress = fullMap;
    const revision = this.view.vessel_stress_revision();
    if (revision === this.vesselStressRevision) return;
    this.vesselStressRevision = revision;
    const points = this.view.vessel_stress();
    this.vesselStress = points.length >= 4 ? points : null;
  }

  // A mount's shot left world pixel (x, y) along `aim` (rad from +x): its flash and the muzzle's sparks, sized by the
  // row; `launched`, whether the engine put anything in flight.
  shot(x, y, aim, name, pellets = 1, launched = true) {
    this.fired++;
    if (launched) this.launched++;
    const size = pellets > 1 ? 1.4 : name === 'pistol' ? 0.8 : 1;
    const np = FLASH_PETALS[0] + Math.floor(Math.random() * (FLASH_PETALS[1] - FLASH_PETALS[0] + 1));
    const petals = Array.from({ length: np }, (_, i) => ({ a: (i - (np - 1) / 2) * 0.32 + (Math.random() - 0.5) * 0.16, len: (13 + Math.random() * 9) * size }));
    this.flashes.push({ x, y, t: FLASH_S, muz: true, aim, r: 4.5 * size, petals, size });
    this.muzzle(x, y, aim, size);
  }

  // A mount's beam held on from world pixel (x, y) along `aim` for this tick; `beamOff` lets it go.
  beam(x, y, aim) { if (this.laser) { this.laser.tick(x, y, aim); this.fired++; } }
  beamOff() { this.laser?.off(); }

  // Sparks in a cone; muzzle smoke is already in the engine air grid.
  muzzle(x, y, aim, size) {
    const [lo, hi] = FLASH_SPARKS;
    const n = Math.round((lo + Math.random() * (hi - lo)) * Math.min(1.3, size));
    for (let i = 0; i < n; i++) {
      const a = aim + (Math.random() - 0.5) * 2 * FLASH_CONE;
      const v = (FLASH_SPEED[0] + Math.random() * (FLASH_SPEED[1] - FLASH_SPEED[0])) * size;
      const life = FLASH_LIFE[0] + Math.random() * (FLASH_LIFE[1] - FLASH_LIFE[0]);
      this.sparks.push({ x, y, px: x, py: y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, t: life, life, hot: true });
    }
  }

  // One engine tick of everything in flight; call after the mounts' tick, before the engine's. `dt` is the tick, s.
  tick(dt) {
    const F = this.field;
    F.tick(dt, this.debris.wants() || this.hot.wants() || this.dust.some((d) => !d.stop), this.debris.fresh() || this.hot.fresh());
    this.debris.step(dt);
    this.hot.step(dt);
    for (const d of this.dust) {
      if (d.stop || !F.occ) continue;
      // A grain thrown from inside the crater's face flies out unchecked, and is drawn once it is in the open.
      if (!d.out && !F.open(d.x, d.y)) { d.vy -= 9.81 / PX_M * dt; d.x += d.vx * dt; d.y += d.vy * dt; d.t = Math.min(d.t, 1.5); continue; }
      d.out = true;
      const r = move(F, d, dt);
      if (r.hit || r.wet || !F.open(d.x, d.y)) { d.stop = true; d.vx = d.vy = 0; }
    }
    this.fly();
    const bubbles = JSON.parse(this.view.bubbles());
    if (bubbles.version !== 1) throw new Error('bubble snapshot version');
    this.bubbles = bubbles.rows;
    this.stats.bubbles = bubbles.emitted;
    this.stats.bubblesRefused = bubbles.refused;
  }

  // One step of the rounds in flight, as public/demo/demo.js reads `GpuView::fly`: the rounds and grenades in flight,
  // then a record per round flown (1, id, mass, x0, y0, v0, ricochet, done, n, n numbers of its strike) and per burst.
  fly() {
    const o = this.view.fly();
    this.objects = JSON.parse(this.view.objects());
    this.inFlight = o[0] + o[1];
    this.nades = [];
    for (let k = 0; k < o[1]; k++) { const j = 2 + 5 * k; this.nades.push({ x: o[j], y: o[j + 1], fuse: o[j + 2], aim: o[j + 3], rocket: o[j + 4] === 1 || o[j + 4] === 2, burning: o[j + 4] === 2, seated: o[j + 4] === 3 }); }
    let i = 2 + 5 * o[1];
    while (i < o.length) {
      if (o[i] === 2) {
        const n = o[i + 3], b = o.subarray(i + 4, i + 4 + n);
        this.flashes.push({ x: o[i + 1], y: o[i + 2], t: 0.18, r: 14 + 0.6 * b[8] / PX_M });
        this.stats.blasts = (this.stats.blasts ?? 0) + 1;
        this.stats.blast = { energy: b[0], bond: b[1], thrown: b[2], heat: b[3], air: b[4], cells: b[5], kg: b[6], throw: b[7], reach: b[8], loose: b[9], fragments: b[10] ?? 0 };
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
        const u = Math.random(), sx = x0 + (out[0] - x0) * u + (Math.random() - 0.5) * 2, sy = y0 + (out[1] - y0) * u + (Math.random() - 0.5) * 2;
        if (this.field.open(sx, sy)) this.sparks.push({ x: sx, y: sy, t: 0.05 + Math.random() * 0.08, tiny: true });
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
        const u = hash(out[k + 1], out[k + 3], out[k + 4]);
        if (this.dust.length < DUST_MAX) this.dust.push({ x: out[k + 1], y: out[k + 2], vx: out[k + 3] / PX_M, vy: out[k + 4] / PX_M, d: DUST_M, rho: this.field.rows[out[k + 5]]?.rho ?? 2600, rgb: this.rgb[out[k + 5]] ?? [200, 180, 140], t: DUST_LIFE[0] + (DUST_LIFE[1] - DUST_LIFE[0]) * u, stop: false, out: false });
        this.stats.dust = (this.stats.dust ?? 0) + 1;
        continue;
      }
      if (kind === 4) continue; // Native shared liquid trail already consumed this stretch.
      if (kind === 5) { this.debris.add(out.subarray(k + 1, k + 6)); continue; }
      // A puff (a crater's fines, a muzzle's smoke): the engine's air has it already (strike.rs `fly`).
      if (kind === 6) { this.stats.puffs = (this.stats.puffs ?? 0) + 1; continue; }
      if (kind === 2) {
        this.hot.add(out.subarray(k + 1, k + 6));
        this.stats.struck++;
        this.stats.sparks = (this.stats.sparks ?? 0) + 1;
        continue;
      }
      if (this.sparks.length < SPARK_MAX) this.sparks.push({ x: out[k + 1], y: out[k + 2], t: SPARK_S, hit: kind === 1 });
      this.stats[kind === 1 ? 'broke' : 'struck']++;
    }
  }

  // Each frame, in real time: the tracers, flashes and dust fading.
  draw(show) {
    const now = performance.now();
    const real = Math.min(0.1, (now - this.last) / 1000);
    this.last = now;
    const live = (a) => a.filter((e) => (e.t -= real) > 0);
    // The muzzle's & blast's flecks: burning grains/embers, arcing with gravity when set and stopping on solid ground.
    for (const e of this.sparks) if (e.vx !== undefined) {
      e.px = e.x; e.py = e.y;
      if (e.grav) e.vy -= e.grav * real;
      e.x += e.vx * real; e.y += e.vy * real;
      e.vx *= 0.96; e.vy *= 0.96;
      if (this.field.occ && !this.field.open(e.x, e.y)) e.t = 0;
    }
    this.tracers = live(this.tracers); this.flashes = live(this.flashes); this.waves = live(this.waves); this.sparks = live(this.sparks); this.dust = live(this.dust);
    // Damped camera micro-shake on the view container.
    if (this.shake.amp > 0.08) {
      this.shake.t = Math.max(0, this.shake.t - real);
      this.shake.amp *= Math.exp(-real * 18);
      if (this.holder) {
        const sx = (Math.random() - 0.5) * 2 * this.shake.amp;
        const sy = (Math.random() - 0.5) * 2 * this.shake.amp;
        this.holder.style.transform = this.shake.amp > 0.12 ? `translate(${sx.toFixed(1)}px,${sy.toFixed(1)}px)` : '';
      }
    } else if (this.holder?.style.transform) {
      this.holder.style.transform = '';
      this.shake.amp = 0;
    }
    const any = this.laser?.busy() || this.nades?.length || this.tracers.length || this.flashes.length || this.waves.length || this.sparks.length || this.dust.length || this.debris.busy() || this.hot.busy() || this.bubbles.length || !!this.vesselStress;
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
      if (f.blast) {
        const k = Math.min(1, f.t / (f.life || 0.14));
        const ease = k * k;
        const rad = f.r * (1.15 - 0.35 * k);
        const grad = g.createRadialGradient(f.x, f.y, 0, f.x, f.y, rad);
        if (f.variant === 5) {
          // Blinding white-cyan-gold thermite core.
          grad.addColorStop(0, `rgba(255,255,255,${Math.min(1, k * 1.4)})`);
          grad.addColorStop(0.35, `rgba(255,245,190,${0.85 * ease})`);
          grad.addColorStop(1, 'rgba(255,170,50,0)');
        } else if (f.variant === 3) {
          // Crisp high-brisance C4 flash (white-blue-amber).
          grad.addColorStop(0, `rgba(255,255,255,${Math.min(1, k * 1.6)})`);
          grad.addColorStop(0.28, `rgba(255,235,175,${0.9 * ease})`);
          grad.addColorStop(0.62, `rgba(255,140,45,${0.45 * ease})`);
          grad.addColorStop(1, 'rgba(255,90,20,0)');
        } else {
          // Warm orange-gold nitro / gunpowder fireball flash.
          grad.addColorStop(0, `rgba(255,252,230,${Math.min(1, k * 1.5)})`);
          grad.addColorStop(0.35, `rgba(255,195,95,${0.85 * ease})`);
          grad.addColorStop(0.7, `rgba(255,105,28,${0.4 * ease})`);
          grad.addColorStop(1, 'rgba(220,60,10,0)');
        }
        g.fillStyle = grad;
        g.fillRect(f.x - rad, f.y - rad, rad * 2, rad * 2);
        // 1-2 frame pure white HDR hotspot on detonation.
        if (k > 0.65 && f.variant <= 3) {
          g.fillStyle = `rgba(255,255,255,${(k - 0.65) / 0.35})`;
          g.beginPath(); g.arc(f.x, f.y, rad * 0.26, 0, 6.2832); g.fill();
        }
        continue;
      }
      const a = Math.min(1, f.t * 14);
      const r = g.createRadialGradient(f.x, f.y, 0, f.x, f.y, f.r);
      r.addColorStop(0, `rgba(255,240,200,${a})`); r.addColorStop(1, 'rgba(255,140,40,0)');
      g.fillStyle = r; g.fillRect(f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
    }
    // Expanding translucent shockwave rings (pressure wave front).
    for (const w of this.waves) {
      const p = 1 - Math.max(0, w.t / w.life);
      const eased = 1 - (1 - p) * (1 - p);
      const rad = w.r0 + (w.r1 - w.r0) * eased;
      const alpha = (1 - p) * (1 - p);
      g.strokeStyle = w.variant === 3
        ? `rgba(220,240,255,${(0.65 * alpha).toFixed(3)})`
        : `rgba(255,235,195,${(0.60 * alpha).toFixed(3)})`;
      g.lineWidth = Math.max(0.8, 2.8 * (1 - p));
      g.beginPath(); g.arc(w.x, w.y, rad, 0, 6.2832); g.stroke();
      g.strokeStyle = `rgba(255,255,255,${(0.32 * alpha).toFixed(3)})`;
      g.lineWidth = 0.8;
      g.beginPath(); g.arc(w.x, w.y, Math.max(1, rad - 1.5), 0, 6.2832); g.stroke();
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
    this.drawVesselStress(g);
    this.drawNades(g);
    g.globalCompositeOperation = 'source-over';
    for (const b of this.bubbles) {
      const popping = b.pop_s >= 0, a = popping ? 0.5 * (1 - b.pop_s / POP_S) : 0.55;
      const rgb = (this.rgb[b.material] ?? [140, 180, 220]).map((v) => Math.round(120 + 0.5 * v));
      const radius = Math.max(BUBBLE_MIN_PX, b.diameter_m / (2 * PX_M));
      g.strokeStyle = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},${a})`; g.lineWidth = 0.5;
      g.beginPath(); g.arc(b.x, b.y, popping ? radius * 1.7 : radius, 0, 6.2832); g.stroke();
    }
    // A grain's colour string is kept per fade step and the fill set only when it changes (as debris.js).
    let style = null;
    for (const d of this.dust) {
      if (!d.out) continue;
      const q = Math.round(Math.min(1, d.t / DUST_FADE_S) * 64);
      if (d.q !== q) { d.q = q; d.css = `rgba(${d.rgb[0]},${d.rgb[1]},${d.rgb[2]},${(q / 64).toFixed(3)})`; }
      if (d.css !== style) g.fillStyle = style = d.css;
      g.fillRect(d.x - 0.5, d.y - 0.5, 1, 1);
    }
    this.debris.draw(g);
    this.hot.draw(g);
    g.globalCompositeOperation = 'source-over';
    for (const s of this.sparks) {
      if (s.hot) {
        const k = Math.min(1, s.t / s.life);
        if (s.variant === 5) {
          // Blinding white-gold thermite iron spark.
          g.strokeStyle = `rgba(255,${Math.round(225 + 30 * k)},${Math.round(160 + 95 * k)},${Math.min(1, s.t * 10)})`; g.lineWidth = 1.1;
        } else {
          g.strokeStyle = `rgba(255,${Math.round(150 + 95 * k)},${Math.round(55 + 115 * k)},${Math.min(1, s.t * 10)})`; g.lineWidth = 0.85;
        }
        g.beginPath(); g.moveTo(s.px, s.py); g.lineTo(s.x, s.y); g.stroke();
        continue;
      }
      if (s.shard) {
        g.fillStyle = `rgba(210,240,245,${Math.min(1, s.t * 8)})`;
        g.fillRect(s.x - 0.6, s.y - 0.6, 1.3, 1.3);
        continue;
      }
      if (s.tiny) { g.fillStyle = `rgba(255,235,170,${Math.min(1, s.t * 12)})`; g.fillRect(s.x - 0.5, s.y - 0.5, 1, 1); continue; }
      g.fillStyle = s.hit ? `rgba(255,255,255,${Math.min(1, s.t * 10)})` : `rgba(255,190,90,${Math.min(1, s.t * 10)})`;
      g.fillRect(s.x - 0.5, s.y - 0.5, 1, 1);
    }
  }

  drawVesselStress(g) {
    const arr = this.vesselStress;
    if (!arr || arr.length < 4) return;
    g.save();
    let style = '';
    if (this.showFullStress) {
      for (let i = 0; i + 3 < arr.length; i += 4) {
        const x = arr[i], y = arr[i + 1], t = Math.min(1, arr[i + 2]), cracked = arr[i + 3] > 0.5;
        const bin = (t * 15) | 0;
        const next = cracked ? STRESS_CRACK_LUT[bin] : STRESS_FULL_LUT[bin];
        if (next !== style) g.fillStyle = style = next;
        g.fillRect(x - 0.85, y - 0.85, 1.7, 1.7);
      }
    } else {
      for (let i = 0; i + 3 < arr.length; i += 4) {
        const x = arr[i], y = arr[i + 1], t = Math.min(1, arr[i + 2]), cracked = arr[i + 3] > 0.5;
        if (t < 0.60 && !cracked) continue;
        const next = cracked ? STRESS_CRACK_HINT : STRESS_HINT_LUT[Math.min(7, ((t - 0.58) * 18) | 0)];
        if (next !== style) g.fillStyle = style = next;
        g.fillRect(x - 0.6, y - 0.6, 1.2, 1.2);
      }
    }
    g.restore();
  }

  drawNades(g) { drawObjects(g, this.objects, this.rgb); }

  free() { this.canvas.remove(); }
}
