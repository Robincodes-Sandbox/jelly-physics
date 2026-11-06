// The guns overlay's debris (pixel-game-4#166, #144, #206): VISUAL ONLY, never in the simulation. The engine draws the
// fragments (event kind 5) from the 3D crater's matter outside the plane's slab, seeded at the pixels the cavity cut or
// the grains the round pushed, sizes by Turcotte's power law, speeds lognormal, thrown on the ejecta curtain
// (crates/play/src/impact/spray.rs). Dust belongs to the air grid; this overlay holds the resolved chips and chunks.
// Every piece moves by motion.js's laws, the same for every piece and every material: drag from the fluid's density and
// viscosity, Archimedes in a liquid (wood, ice and snow float on water, concrete and sand sink and settle on the bottom),
// a bounce by the struck material's restitution and friction, rest once it could not lift itself a pixel.
// Life: a piece settles (comes to rest on matter, or rides a liquid's surface slower than the rest speed) and then stays
// REST_S and fades over FADE_S (Robin, 5 and 6 Nov 2026: "stay for a few seconds before fading slowly"). One still moving
// WET_S after it entered a liquid starts the same clock where it is; flight in the air is capped at FLIGHT_MAX_S.
// A droplet of a liquid rejoins the liquid it reaches. Jitter is a hash of the event's numbers: drawing takes no
// randomness of its own.

import { PX_M, GRAV_PX, V_REST_PX, move } from './motion.js';

const FRAG_MAX = 900;
// Cooling times of a molten piece's glow, s, drawn by hash.
const CHIP_LIFE = [0.4, 1.2], CHUNK_LIFE = [1.2, 2.6];
// Diameter from which a fragment is drawn as a tumbling chunk, m.
const CHUNK_M = 0.004;
// Spin of a chunk, rad/s, either way.
const SPIN = [8, 40];
// Game choices, not physics: how long a settled piece stays and fades, how long one may wander in a liquid or the air.
// WET_S is long enough for a sinking chip to reach the bottom: a 2 mm concrete chip falls through water at ~0.2 m/s
// (Newton drag, Cd ~1, density 2400 against 1000), about 13 px a second, so a two-metre tank takes ~10 s. A piece the
// liquid still carries after it is 'adrift': its clock starts where it is.
const REST_S = 3, FADE_S = 2, WET_S = 20, FLIGHT_MAX_S = 4, UNBURY_PX = 24;
const MOLTEN = /lava|magma|molten/;
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };
const lerp = (r, u) => r[0] + (r[1] - r[0]) * u;

export class Debris {
  // `field` is motion.js's Field, shared with the sparks and the dust.
  constructor(view, field) {
    Object.assign(this, { view, field, frags: [], count: 0 });
    this.out = { landed: 0, floated: 0, sank: 0, adrift: 0, rejoined: 0, expired: 0, buried: 0, capped: 0, dropped: 0, evicted: 0 };
  }

  busy() { return this.frags.length > 0; }
  // Whether the field should refresh its map: something can still move; `fresh` for seeds not yet placed.
  wants() { return this.frags.some((f) => !f.down); }
  fresh() { return this.frags.some((f) => !f.seeded); }

  // A fragment event: x, y, vx, vy (m/s), then material * 32 + its diameter in mm.
  add([x, y, vx, vy, packed]) {
    this.count++;
    const mat = Math.floor(packed / 32), d = (packed - mat * 32) / 1000;
    // Full, a new piece takes the place of the settled one nearest its end (#206, sand ejecta): a rifle burst into sand
    // seeded 1600 pieces and 900 lie still for 5 s each, so from the fourteenth round on nothing new flew. Only with
    // none settled is the new one dropped.
    if (this.frags.length >= FRAG_MAX && !this.evict()) { this.out.dropped++; return; }
    const row = this.field.rows[mat];
    const h = [hash(x, vx, vy), hash(vy, x, d), hash(y, vy, vx), hash(d, y, x)];
    // A shade either way of the material's colour, so a spray is not one flat colour.
    const shade = 0.82 + 0.3 * h[1];
    const rgb = (row?.rgb ?? [180, 170, 160]).map((c) => Math.min(255, c * shade));
    const chunk = d >= CHUNK_M;
    this.frags.push({
      id: this.count, x, y, vx: vx / PX_M, vy: vy / PX_M, d, rho: row?.rho ?? 2000, mat, rgb, chunk,
      hot: MOLTEN.test(row?.name ?? ''), drop: row?.family === 'liquid', grain: row?.family === 'granular', life: lerp(chunk ? CHUNK_LIFE : CHIP_LIFE, h[0]),
      a: 6.283 * h[2], w: chunk ? (h[3] < 0.5 ? -1 : 1) * lerp(SPIN, h[2]) : 0,
      t: Infinity, clock: '', age: 0, flight: 0, wetAt: -1, wet: 0, phi: 0, seeded: false, out: false, down: false, dead: false, hidden: false,
    });
    const T = globalThis.jpDebrisTrace;
    if (T) T.rec.push([this.count, 'spawn', x, y, performance.now(), T.occs.length - 1, mat, d, vx, vy]);
  }

  // Ends the settled piece with the least time left, if any. True when one made room.
  evict() {
    let k = -1;
    for (let i = 0; i < this.frags.length; i++) {
      const f = this.frags[i];
      if (f.clock && !f.dead && (k < 0 || f.t < this.frags[k].t)) k = i;
    }
    if (k < 0) return false;
    this.kill(this.frags[k], 'evicted');
    this.frags.splice(k, 1);
    return true;
  }

  // Seeded pieces can start inside the matter they came from. Push one along its own direction of travel (the ejecta curtain
  // leaves the surface along the impact normal) to the first open pixel; failing that straight up; failing that, drop it.
  unbury(f) {
    const F = this.field;
    f.seeded = true;
    if (!F.solid(f.x, f.y)) return true;
    const sp = Math.hypot(f.vx, f.vy) || 1;
    for (const [dx, dy] of [[f.vx / sp, f.vy / sp], [0, 1]]) {
      for (let i = 1; i <= UNBURY_PX; i++) {
        if (!F.solid(f.x + dx * i, f.y + dy * i)) { f.x += dx * i; f.y += dy * i; return true; }
      }
    }
    return false;
  }

  // Anything solid in the eight pixels round a resting piece.
  held(f) {
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if ((dx || dy) && this.field.solid(f.x + dx, f.y + dy)) return true;
    return false;
  }

  // The settling clock: REST_S then FADE_S, started once and never put back.
  settle(f, why) {
    if (f.clock) return;
    f.clock = why; f.t = REST_S + FADE_S; f.restAt = f.age;
    this.out[why]++;
    const T = globalThis.jpDebrisTrace;
    if (T) T.rec.push([f.id, 'settle', f.x, f.y, performance.now(), T.occs.length - 1, why, f.mat, f.age, f.wetAt >= 0 ? f.age - f.wetAt : -1, f.wet]);
  }

  kill(f, why) {
    f.dead = true; this.out[why]++;
    const T = globalThis.jpDebrisTrace;
    if (T) T.rec.push([f.id, 'die', f.x, f.y, performance.now(), T.occs.length - 1, why]);
  }

  step(dt) {
    const F = this.field;
    for (const f of this.frags) {
      if (f.dead) continue;
      if (!f.seeded) { if (!F.occ) continue; if (f.drop) f.seeded = true; else if (!this.unbury(f)) { this.kill(f, 'buried'); continue; } }
      f.age += dt;
      if (f.down) {
        // Resting: if matter has come over it, lift it out; if the matter under it has gone (a sand pile slumping), it
        // moves again.
        if (F.solid(f.x, f.y) && !this.unbury(f)) { this.kill(f, 'buried'); continue; }
        if (this.held(f)) continue;
        f.down = false;
      }
      if (f.drop) { this.stepDrop(f, dt); continue; }
      if (!f.out) {
        // Still in the face it came from: it flies out unchecked until it first reaches an open pixel.
        if (F.solid(f.x, f.y)) { f.vy -= GRAV_PX * dt; f.x += f.vx * dt; f.y += f.vy * dt; f.flight += dt; continue; }
        f.out = true;
      }
      const x0 = f.x, y0 = f.y, wasWet = f.wetAt >= 0;
      const r = move(F, f, dt);
      f.phi = r.phi;
      f.a += f.w * dt * (r.wet ? 0.1 : 1);
      if (r.wet) {
        f.wet = r.wet.id;
        if (!wasWet) {
          f.wetAt = f.age;
          // The air a piece carries in as it enters, the native trail's bubbles (Duez et al., Nature Physics 3, 2007: a
          // solid entering water entrains air at entry); sinking slowly after that it trails none.
          this.view.liquid_trail(x0, y0, f.x, f.y, f.d);
        }
      } else f.flight += dt;
      const sp = Math.hypot(f.vx, f.vy);
      if (r.hit && sp < V_REST_PX) {
        f.down = true; f.vx = f.vy = f.w = 0;
        this.settle(f, r.wet || F.liquid(f.x, f.y + 1) ? 'sank' : 'landed');
      } else if (r.wet && r.phi < 1 && f.rho < r.wet.rho && sp < V_REST_PX) this.settle(f, 'floated');
      else if (r.wet && f.age - f.wetAt > WET_S) this.settle(f, 'adrift');
      else if (!r.wet && !f.clock && f.flight > FLIGHT_MAX_S) this.kill(f, 'capped');
    }
    const T = globalThis.jpDebrisTrace;
    if (T) {
      if (F.occ && T.occs[T.occs.length - 1] !== F.occ) T.occs.push(F.occ);
      const now = performance.now();
      for (const f of this.frags) {
        if (f.dead || !f.seeded) continue;
        T.rec.push([f.id, f.down ? 'landed' : f.wetAt >= 0 && f.phi > 0 ? 'wet' : 'flying', f.x, f.y, now, T.occs.length - 1, f.out ? 1 : 0, f.phi]);
      }
    }
    for (const f of this.frags) {
      if (f.dead || !f.clock) continue;
      f.t -= dt;
      if (f.t <= 0) this.kill(f, 'expired');
    }
    this.frags = this.frags.filter((f) => !f.dead);
  }

  // A droplet of a liquid: it flies out of the liquid it left unchecked, then by the same laws as a piece through the
  // air, rejoins the first liquid it reaches (the trail's bubbles at the entry) and rests on matter.
  stepDrop(f, dt) {
    const F = this.field;
    f.flight += dt;
    if (f.flight > FLIGHT_MAX_S && !f.clock) { this.kill(f, 'capped'); return; }
    const inside = F.liquid(f.x, f.y) || F.solid(f.x, f.y);
    f.hidden = inside && !f.out;
    if (!f.out) {
      if (inside) { f.vy -= GRAV_PX * dt; f.x += f.vx * dt; f.y += f.vy * dt; return; }
      f.out = true;
    }
    const x0 = f.x, y0 = f.y;
    const r = move(F, f, dt);
    if (r.wet || F.liquid(f.x, f.y)) { this.view.liquid_trail(x0, y0, f.x, f.y, f.d); this.kill(f, 'rejoined'); return; }
    if (r.hit && Math.hypot(f.vx, f.vy) < V_REST_PX) { f.down = true; f.vx = f.vy = 0; this.settle(f, 'landed'); }
  }

  // Chips and chunks; molten ones glow, white-yellow cooling to their own colour.
  draw(g) {
    // The fill is set only when it changes, and a cold piece's colour string is kept per fade step: most pieces lie
    // still at full alpha, and building and parsing a colour per piece per frame was most of the drawing's cost.
    let mode = null, style = null;
    for (const f of this.frags) {
      if (f.hidden || !f.seeded) continue;
      const a = f.clock ? Math.min(1, f.t / FADE_S) : 1;
      let css;
      if (f.hot) {
        const k = Math.max(0, 1 - f.age / f.life), h = Math.max(0, k * 1.4 - 0.2);
        let [r, gg, b] = f.rgb;
        r = Math.min(255, r + (255 - r) * h); gg = Math.min(255, gg + (225 - gg) * h); b = b + (150 - b) * h * 0.6;
        css = `rgba(${r | 0},${gg | 0},${b | 0},${a.toFixed(3)})`;
      } else {
        const q = Math.round(a * 64);
        if (f.q !== q) { f.q = q; f.css = `rgba(${f.rgb[0] | 0},${f.rgb[1] | 0},${f.rgb[2] | 0},${(q / 64).toFixed(3)})`; }
        css = f.css;
      }
      const m = f.hot ? 'lighter' : 'source-over';
      if (m !== mode) g.globalCompositeOperation = mode = m;
      if (css !== style) g.strokeStyle = g.fillStyle = style = css;
      const sp = Math.hypot(f.vx, f.vy), w = Math.max(f.grain ? 1 : 0.8, f.d / PX_M);
      if (!f.down && sp > 600 && !f.chunk && !f.drop) {
        // Its path over the last 8 ms, shortened to nothing where that would cross matter.
        let tx = f.x - f.vx * 0.008, ty = f.y - f.vy * 0.008;
        if (this.field.solid(tx, ty) || this.field.solid((tx + f.x) / 2, (ty + f.y) / 2)) { tx = f.x; ty = f.y; }
        g.lineWidth = Math.min(1.2, w); g.beginPath(); g.moveTo(f.x, f.y); g.lineTo(tx, ty); g.stroke();
      } else if (f.chunk) {
        g.save(); g.translate(f.x, f.y); g.rotate(f.a); g.fillRect(-w / 2, -w * 0.35, w, w * 0.7); g.restore();
      } else if (f.grain && w <= 1) {
        // A grain under a pixel fills the whole pixel it is in: drawn at 0.8 px between pixels it smeared over four at a
        // quarter of its colour each, and a spray of sand read as nothing (#206).
        g.fillRect(Math.floor(f.x), Math.floor(f.y), 1, 1);
      } else g.fillRect(f.x - w / 2, f.y - w / 2, w, w);
    }
    g.globalCompositeOperation = 'source-over';
  }
}
