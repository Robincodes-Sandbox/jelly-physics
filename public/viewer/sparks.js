// Impact sparks (event kind 2, pixel-game-4#206): VISUAL ONLY. The engine decides how many a strike throws, by the struck
// material's sparks_per_hit and the energy the strike spent (crates/play/src/impact.rs); here each one is an object, a
// hot metal fleck moved by motion.js's laws like every other piece: gravity, drag for its size, a bounce off what it meets
// by that material's restitution and friction, sliding, and lumped cooling by convection and radiation into the fluid it
// is in. It is drawn while it glows and gone once it falls under the Draper point; a liquid takes its heat in a tick or
// two by the same law, so it goes out the moment it enters one.
// Its size and starting heat (Finney, Cohen and McAllister, USDA RMRS-RP-104, 2013: fragments of a rifle round off steel
// and rock measured over 800 C, over 1000 C by its eq. 4, fragments of a millimetre or less; grinding sparks of carbon
// steel 1720 to 1850 C, Riezler and Hardt) are drawn by hash of the event's numbers.

import { PX_M, V_REST_PX, move, cool } from './motion.js';

const SPARK_MAX = 120;
// Diameter, m, drawn log-uniform, and the starting temperature, C.
const D_M = [0.0003, 0.001], T0_C = [1000, 1500];
// The Draper point: under it a body gives no visible glow (Draper 1847; ~525 C).
export const DRAPER_C = 525;
// A spark still glowing past this has been lying in still air, cooling by radiation and convection alone: its point
// contact conducts little (a Hertz contact under its own weight is ~0.2 um across, so 4ka is ~1e-5 W/K into steel,
// Carslaw and Jaeger's constriction resistance). The brief's "gone in under 1 to 2 s" (pixel-game-4#206) ends that
// tail here; a game cap, s.
const LIFE_MAX_S = 2;
// How far a spark seeded inside the face it struck is pushed out along its own direction, px.
const UNBURY_PX = 6;
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };

// Incandescence, the colour of a hot body by its temperature (C), from dull red to white-yellow.
const GLOW = [[525, [90, 10, 0]], [700, [180, 40, 8]], [850, [235, 90, 20]], [1000, [255, 150, 50]], [1200, [255, 205, 120]], [1500, [255, 245, 215]]];
function glow(t) {
  if (t <= GLOW[0][0]) return GLOW[0][1];
  for (let i = 1; i < GLOW.length; i++) {
    if (t <= GLOW[i][0]) {
      const [t0, a] = GLOW[i - 1], [t1, b] = GLOW[i], u = (t - t0) / (t1 - t0);
      return a.map((v, j) => v + (b[j] - v) * u);
    }
  }
  return GLOW[GLOW.length - 1][1];
}

export class Sparks {
  constructor(view, field) {
    Object.assign(this, { view, field, list: [], count: 0, out: { cooled: 0, quenched: 0, buried: 0, capped: 0, dropped: 0 } });
  }

  busy() { return this.list.length > 0; }
  // A spark lying still needs no fresher map than the one it landed on to stay where it is.
  wants() { return this.list.some((s) => !s.down); }
  fresh() { return this.list.some((s) => !s.seeded); }

  // A spark event: x, y, vx, vy (m/s), the struck material's id.
  add([x, y, vx, vy, mat]) {
    this.count++;
    if (this.list.length >= SPARK_MAX) { this.out.dropped++; return; }
    const row = this.field.rows[mat] ?? this.field.rows.find((r) => r?.name === 'steel');
    const u = [hash(x, vx, vy), hash(vy, y, vx)];
    const d = D_M[0] * Math.pow(D_M[1] / D_M[0], u[0]);
    const s = { id: this.count, x, y, vx: vx / PX_M, vy: vy / PX_M, d, rho: row.rho, row, mat, T: T0_C[0] + (T0_C[1] - T0_C[0]) * u[1], age: 0, seeded: false, down: false, dead: false, fx: x, fy: y };
    this.list.push(s);
    const T = globalThis.jpDebrisTrace;
    if (T) (T.sparks ??= []).push([s.id, 'spawn', x, y, performance.now(), mat, d, s.T]);
  }

  kill(s, why) {
    s.dead = true; this.out[why]++;
    const T = globalThis.jpDebrisTrace;
    if (T) T.sparks.push([s.id, 'die', s.x, s.y, performance.now(), why, s.age, s.T]);
  }

  step(dt) {
    const F = this.field, T = globalThis.jpDebrisTrace;
    for (const s of this.list) {
      if (s.dead) continue;
      if (!s.seeded) {
        if (!F.occ) continue;
        s.seeded = true;
        if (!F.open(s.x, s.y)) {
          const sp = Math.hypot(s.vx, s.vy) || 1;
          let i = 1;
          while (i <= UNBURY_PX && !F.open(s.x + (s.vx / sp) * i, s.y + (s.vy / sp) * i)) i++;
          if (i > UNBURY_PX) { this.kill(s, 'buried'); continue; }
          s.x += (s.vx / sp) * i; s.y += (s.vy / sp) * i;
        }
        s.fx = s.x; s.fy = s.y;
      }
      s.age += dt;
      let r;
      if (s.down) {
        // Lying on something: it stays and cools in still air unless what held it has gone.
        r = { from: [s.x, s.y] };
        if (!F.solid(s.x, s.y - 1) && !F.solid(s.x - 1, s.y) && !F.solid(s.x + 1, s.y)) s.down = false;
      } else {
        r = move(F, s, dt);
        if (r.hit && Math.hypot(s.vx, s.vy) < V_REST_PX) { s.down = true; s.vx = s.vy = 0; }
      }
      s.fx = r.from[0]; s.fy = r.from[1];
      // It cools in what it is in at the end of the step, air or a liquid it has just entered.
      const wet = F.wet(s.x, s.y, 0.5 * s.d / PX_M)?.row ?? null;
      cool(s, s.row, wet, Math.hypot(s.vx, s.vy) * PX_M, dt);
      if (s.T < DRAPER_C) this.kill(s, wet ? 'quenched' : 'cooled');
      else if (!F.open(s.x, s.y) && !wet) this.kill(s, 'buried');
      else if (s.age > LIFE_MAX_S) this.kill(s, 'capped');
      // What is drawn: the segment from (fx, fy) to (x, y) at this temperature.
      else if (T) T.sparks.push([s.id, 'fly', s.x, s.y, performance.now(), T.occs.length - 1, s.fx, s.fy, s.T, wet ? wet.id : 0]);
    }
    this.list = this.list.filter((s) => !s.dead);
  }

  // A spark is its path over the last tick, from where the tick began or from where it last struck, to where it is:
  // the march never crossed matter, so neither does the line.
  draw(g) {
    g.globalCompositeOperation = 'lighter';
    g.lineCap = 'round';
    for (const s of this.list) {
      if (!s.seeded) continue;
      const [r, gg, b] = glow(s.T);
      const a = Math.min(1, (s.T - DRAPER_C) / 150);
      g.strokeStyle = `rgba(${r | 0},${gg | 0},${b | 0},${a.toFixed(3)})`;
      g.lineWidth = Math.max(0.6, Math.min(1.2, s.d / PX_M * 40));
      g.beginPath(); g.moveTo(s.fx, s.fy); g.lineTo(s.x + 0.01, s.y); g.stroke();
    }
    g.lineCap = 'butt';
    g.globalCompositeOperation = 'source-over';
  }
}
