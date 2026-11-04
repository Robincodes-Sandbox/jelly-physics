// The weapons tool (pixel-game-4#110, docs/plans/weapons.md "The tool"): press sets the muzzle, drag aims, release fires
// one shot, held fires at the gun's rate. The rounds are the engine's (`GpuView::fire` and `fly`, crates/webgpu/src/
// strike.rs, as the blast demo calls them): flown by jp-play through the live matter, one engine tick a step, never
// as particles. This file only asks for shots and draws what the engine reports: the aim line and the tracers, on a
// canvas of their own over the view, so the brush overlay's held picture is left alone.

// The palette order; a fused gun (the grenade) is not offered here yet.
export const ORDER = ['rifle', 'pistol', 'shotgun'];
// What each tile says, from the gun's data/guns.toml row; the rate comes from the engine.
const BLURB = { rifle: '5.56 mm, 4 g at 900 m/s', pistol: '9 mm, 8 g at 360 m/s, semi-automatic', shotgun: '00 buckshot, nine pellets at 400 m/s' };
// A press held this many seconds starts firing at the gun's rate; released sooner it fires the one shot.
const HOLD_S = 0.25;
// Closer to the muzzle than this the pointer is a click, not an aim, and the last aim stands.
const AIM_MIN_PX = 3;
// A tracer is the last TRACER_PX of a round's tick, and lives TRACER_S of real time.
const TRACER_PX = 36, TRACER_S = 0.09, FLASH_S = 0.06, SPARK_S = 0.15;
// A round through water reports a thousand wake events; only this many are drawn at once.
const SPARK_MAX = 400;
// Fire-aim line and muzzle in the tool's colour (cursor.js TOOL.gun).
const INK = '255, 92, 92';

export class Guns {
  // `view` the GPU view, `holder` the div over the canvas, w by ht view pixels whose corner is world pixel (x0, y0).
  constructor(view, holder, w, ht, x0, y0) {
    Object.assign(this, { view, w, ht, x0, y0, aim: 0, cool: 0, held: null, shots: 0, tracers: [], flashes: [], sparks: [], inFlight: 0, last: performance.now(), drawn: false });
    this.rows = JSON.parse(view.guns());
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
  row(name = this.name) { return this.rows[this.index(name)]; }
  has(name) { return this.index(name) >= 0; }
  pick(name) { if (this.has(name)) this.name = name; }
  // Anything to draw or fly: the page keeps sensing the matter while this is so.
  busy() { return !!this.held || this.inFlight > 0 || this.tracers.length > 0 || this.flashes.length > 0 || this.sparks.length > 0; }

  press(x, y) {
    this.held = { x, y, px: x, py: y, t: 0, shots: 0 };
    this.cool = 0;
  }

  point(x, y) {
    const h = this.held;
    if (!h) return;
    h.px = x; h.py = y;
    if (Math.hypot(x - h.x, y - h.y) >= AIM_MIN_PX) this.aim = Math.atan2(y - h.y, x - h.x);
  }

  // The release: the one shot, if the hold had not already started firing.
  release(paused) {
    const h = this.held;
    this.held = null;
    if (h && h.shots === 0 && !paused) this.shoot(h);
  }

  shoot(h) {
    const row = this.row();
    if (!row) return;
    this.view.fire(this.index(), h.x, h.y, this.aim);
    h.shots++;
    this.fired++;
    this.flashes.push({ x: h.x, y: h.y, t: FLASH_S, r: row.pellets > 1 ? 6 : 4 });
  }

  // One engine tick of the trigger and of everything in flight; call before the tick runs. `dt` is the tick, s.
  tick(dt) {
    const h = this.held;
    if (h) {
      h.t += dt;
      if (h.t < HOLD_S) this.cool = 0;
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
    let i = 2 + 3 * o[1];
    while (i < o.length) {
      if (o[i] === 2) { this.flashes.push({ x: o[i + 1], y: o[i + 2], t: 0.18, r: 14 }); i += 3; continue; }
      const [, , x0, y0, v0, , , n] = o.subarray(i + 1, i + 9);
      const out = o.subarray(i + 9, i + 9 + n);
      i += 9 + n;
      this.stats.rounds++;
      if (this.stats.log.length < 6) this.stats.log.push({ x0, y0, v0, n, out: Array.from(out).map((v) => Math.round(v * 10) / 10) });
      this.stats.reach = Math.max(this.stats.reach, Math.hypot(out[0] - x0, out[1] - y0));
      this.tracers.push({ x0, y0, x1: out[0], y1: out[1], t: TRACER_S, w: Math.min(1, v0 / 900) });
      // Events from the fourth number on, six each: kind, x, y, vx, vy, mass. Kind 1 broke a pixel; the rest sparked.
      for (let k = 4; k + 5 < out.length; k += 6) { if (this.sparks.length < SPARK_MAX) this.sparks.push({ x: out[k + 1], y: out[k + 2], t: SPARK_S, hit: out[k] === 1 }); this.stats[out[k] === 1 ? 'broke' : 'struck']++; }
    }
  }

  // Each frame, in real time: the aim line from the muzzle to the pointer while held, and the tracers fading.
  draw(show) {
    const now = performance.now();
    const real = Math.min(0.1, (now - this.last) / 1000);
    this.last = now;
    const live = (a) => a.filter((e) => (e.t -= real) > 0);
    this.tracers = live(this.tracers); this.flashes = live(this.flashes); this.sparks = live(this.sparks);
    const any = this.held || this.tracers.length || this.flashes.length || this.sparks.length;
    if (!any && !this.drawn) return;
    this.drawn = !!any;
    const g = this.canvas.getContext('2d');
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, this.w, this.ht);
    if (!any || !show) return;
    // World pixels, y up.
    g.setTransform(1, 0, 0, -1, -this.x0, this.ht + this.y0);
    for (const f of this.flashes) {
      const a = Math.min(1, f.t * 14);
      const r = g.createRadialGradient(f.x, f.y, 0, f.x, f.y, f.r);
      r.addColorStop(0, `rgba(255,240,200,${a})`); r.addColorStop(1, 'rgba(255,140,40,0)');
      g.fillStyle = r; g.fillRect(f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
    }
    for (const t of this.tracers) {
      const dx = t.x1 - t.x0, dy = t.y1 - t.y0, len = Math.hypot(dx, dy) || 1;
      const tail = Math.min(len, TRACER_PX);
      const sx = t.x1 - (dx / len) * tail, sy = t.y1 - (dy / len) * tail;
      const a = Math.min(1, t.t / TRACER_S);
      const grad = g.createLinearGradient(sx, sy, t.x1, t.y1);
      grad.addColorStop(0, 'rgba(255,226,150,0)'); grad.addColorStop(1, `rgba(255,236,170,${a * (0.5 + 0.5 * t.w)})`);
      g.strokeStyle = grad; g.lineWidth = 0.8; g.lineCap = 'round';
      g.beginPath(); g.moveTo(sx, sy); g.lineTo(t.x1, t.y1); g.stroke();
    }
    for (const s of this.sparks) {
      g.fillStyle = s.hit ? `rgba(255,255,255,${Math.min(1, s.t * 10)})` : `rgba(255,190,90,${Math.min(1, s.t * 10)})`;
      g.fillRect(s.x - 0.5, s.y - 0.5, 1, 1);
    }
    const h = this.held;
    if (h) {
      const len = Math.max(AIM_MIN_PX, Math.hypot(h.px - h.x, h.py - h.y));
      const ex = h.x + Math.cos(this.aim) * len, ey = h.y + Math.sin(this.aim) * len;
      g.lineWidth = 1; g.strokeStyle = `rgba(8, 9, 12, 0.85)`;
      g.beginPath(); g.moveTo(h.x, h.y); g.lineTo(ex, ey); g.stroke();
      g.lineWidth = 0.5; g.strokeStyle = `rgba(${INK}, 1)`;
      g.beginPath(); g.moveTo(h.x, h.y); g.lineTo(ex, ey); g.stroke();
      g.fillStyle = `rgb(${INK})`; g.fillRect(h.x - 1, h.y - 1, 2, 2);
    }
  }

  // The palette's tiles: [name, title, glyph canvas] for each gun the engine has.
  tiles() {
    return ORDER.filter((n) => this.has(n)).map((name, i) => {
      const r = this.row(name);
      return { name, title: `${name}: ${BLURB[name]}, ${r.rate} a second held (${i + 1})`, glyph: glyph(name) };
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
  }[name] ?? [];
  for (const [x, y, w, h] of R) g.fillRect(x, y, w, h);
  g.fillStyle = `rgb(${INK})`;
  g.fillRect(14, 2, 1, 1); g.fillRect(12, 3, 1, 1);
  return c;
}
