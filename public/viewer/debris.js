// The guns overlay's debris (pixel-game-4#166 round four): VISUAL ONLY, never in the simulation. The engine draws the
// fragments (event kind 5) from the 3D crater's matter outside the plane's slab, seeded at the pixels the cavity cut or
// the grains the round pushed, sizes by Turcotte's power law, speeds lognormal, thrown on the ejecta curtain
// (crates/play/src/impact/spray.rs). Here they fly by size, in three classes that differ only by how the air takes them:
// Dust belongs to the air grid; this overlay contains only resolved chips and chunks.
//   chips  1 to CHUNK_M: quadratic drag a = 3 rho_air Cd v² / (4 rho d), Cd 1 for a tumbling irregular piece (Hoerner,
//          Fluid-Dynamic Drag, 1965, ch. 3); they carry a little, fall, and stop where they land.
//   chunks from CHUNK_M up: the same drag, which barely touches them; ballistic, tumbling, they fall back, bounce off the
//          matter with BOUNCE of their speed into it and lie there once slow.
// Landing reads the engine's occupancy map (GpuView::occupancy), refreshed at most every OCC_S while anything can land; a
// piece only lands once it has been in the open, so one starting inside the face it came from is not stopped there.
// Jitter is a hash of the event's numbers: drawing takes no randomness of its own.

const PX_M = 0.015, GRAV_PX = 9.81 / PX_M, AIR_RHO = 1.2, FRAG_CD = 1.0;
const FRAG_MAX = 900;
// Cooling times of a hot piece, s: drawn from these ranges by hash (a piece's life is its rest and fade once it lands).
const CHIP_LIFE = [0.4, 1.2], CHUNK_LIFE = [1.2, 2.6];
// Diameter from which a fragment is a chunk, m.
const CHUNK_M = 0.004;
// Of a chunk's speed into the matter, the share it keeps on the bounce, and of its speed along it; slower than STICK_PX_S
// it lies where it is. TASTE VALUES about a stone on concrete (restitution 0.2 to 0.4).
const BOUNCE = 0.3, SLIDE = 0.6, STICK_PX_S = 40;
// Spin of a chunk, rad/s, either way.
const SPIN = [8, 40];
const OCC_S = 0.15, OCC_FRESH_S = 0.03;
// A landed piece rests REST_S then fades over FADE_S (Robin, 5 Nov 2026: land, rest on the surface, fade after a few
// seconds). Flight is capped at FLIGHT_MAX_S, SUB_PX is the march step, UNBURY_PX how far a buried seed is pushed out.
const REST_S = 3, FADE_S = 1, FLIGHT_MAX_S = 4, SUB_PX = 1, UNBURY_PX = 24;
const MOLTEN = /lava|magma|molten/;
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };
const lerp = (r, u) => r[0] + (r[1] - r[0]) * u;

export class Debris {
  constructor(view, w, ht, mats) {
    Object.assign(this, { view, w, ht, frags: [], occ: null, occAge: 1e9, rgb: [], rho: [], hot: [], drops: [] });
    for (const m of mats) { this.rgb[m.id] = m.rgb; this.rho[m.id] = m.density ?? 2000; this.hot[m.id] = MOLTEN.test(m.name); this.drops[m.id] = m.family === 'liquid'; }
    this.count = 0;
  }

  busy() { return this.frags.length > 0; }

  // A fragment event: x, y, vx, vy (m/s), then material * 32 + its diameter in mm.
  add([x, y, vx, vy, packed]) {
    this.count++;
    const mat = Math.floor(packed / 32), d = (packed - mat * 32) / 1000;
    const h = [hash(x, vx, vy), hash(vy, x, d), hash(y, vy, vx), hash(d, y, x)];
    const rho = this.rho[mat] ?? 2000, base = this.rgb[mat] ?? [180, 170, 160], hot = !!this.hot[mat];
    // A shade either way of the material's colour, so a spray is not one flat colour.
    const shade = 0.82 + 0.3 * h[1];
    const rgb = base.map((c) => Math.min(255, c * shade));
    if (this.frags.length < FRAG_MAX) {
      const chunk = d >= CHUNK_M;
      const life = lerp(chunk ? CHUNK_LIFE : CHIP_LIFE, h[0]);
      this.frags.push({
        x, y, vx: vx / PX_M, vy: vy / PX_M, k: (3 * AIR_RHO * FRAG_CD) / (4 * rho * d), d, t: Infinity, life, age: 0, flight: 0, seeded: false, dead: false, state: 'flying', rgb, hot, chunk, drop: !!this.drops[mat], hidden: false,
        a: 6.283 * h[2], w: chunk ? (h[3] < 0.5 ? -1 : 1) * lerp(SPIN, h[2]) : 0, out: false, down: false, id: this.count,
      });
      const T = globalThis.jpDebrisTrace;
      if (T) T.rec.push([this.count, 'spawn', x, y, performance.now(), T.occs.length - 1]);
    }
  }

  // The matter's occupancy, world pixels from the bottom, at most OCC_S old while anything can land.
  solid(x, y) {
    const xi = Math.floor(x), yi = Math.floor(y);
    if (xi < 0 || yi < 0 || xi >= this.w || yi >= this.ht) return yi < 0;
    return this.occ ? (this.occ[yi * this.w + xi] === 1 || this.occ[yi * this.w + xi] === 2) : false;
  }

  liquid(x, y) {
    const i = Math.floor(x), j = Math.floor(y);
    return i >= 0 && j >= 0 && i < this.w && j < this.ht && this.occ[j * this.w + i] === 3;
  }

  // Seeded pieces can start inside the matter they came from. Push one along its own direction of travel (the ejecta curtain
  // leaves the surface along the impact normal) to the first open pixel; failing that straight up; failing that, drop it.
  unbury(f) {
    f.seeded = true;
    if (!this.solid(f.x, f.y)) return true;
    const sp = Math.hypot(f.vx, f.vy) || 1, dirs = [[f.vx / sp, f.vy / sp], [0, 1]];
    for (const [dx, dy] of dirs) {
      for (let i = 1; i <= UNBURY_PX; i++) {
        if (!this.solid(f.x + dx * i, f.y + dy * i)) { f.x += dx * i; f.y += dy * i; return true; }
      }
    }
    return false;
  }

  // Anything solid in the eight pixels round a resting piece.
  held(f) {
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if ((dx || dy) && this.solid(f.x + dx, f.y + dy)) return true;
    return false;
  }

  land(f) {
    f.down = true; f.state = 'landed'; f.vx = f.vy = f.w = 0; f.t = REST_S + FADE_S;
  }

  step(real) {
    this.occAge += real;
    const fresh = this.frags.some((f) => !f.seeded);
    if (this.frags.some((f) => !f.down) && (this.occAge >= OCC_S || (fresh && this.occAge >= OCC_FRESH_S))) { this.occ = this.view.occupancy(); this.occAge = 0; }
    for (const f of this.frags) {
      if (f.dead) continue;
      if (!f.seeded && this.occ) { if (f.drop) f.seeded = true; else if (!this.unbury(f)) { f.dead = true; continue; } }
      if (f.down) {
        // Resting: if the matter under it has gone (a sand pile slumping), it falls again; if matter has come over it, lift it out.
        if (this.occ && !f.drop && this.solid(f.x, f.y) && !this.unbury(f)) f.dead = true;
        else if (this.occ && !f.drop && !this.held(f)) { f.down = false; f.state = 'flying'; f.t = Infinity; f.flight = 0; }
        continue;
      }
      f.flight += real;
      f.age += real;
      if (f.flight > FLIGHT_MAX_S) { f.dead = true; continue; }
      // Quadratic drag in m: dv/dt = -k |v| v, with v in px/s; exact per step for the speed.
      const sp = Math.hypot(f.vx, f.vy), q = 1 / (1 + f.k * sp * PX_M * real);
      f.vx *= q; f.vy = f.vy * q - GRAV_PX * real;
      const nx = f.x + f.vx * real, ny = f.y + f.vy * real;
      // Same native liquid-trail sampler as rounds, pellets, grenades and rockets.
      // This update runs on the fixed game tick, before fly(), never during drawing.
      const wet = this.occ && this.liquid(nx, ny);
      // A liquid droplet rejoins the receiving liquid; it cannot make a new air
      // cavity on every submerged step. Solid fragments use the shared wake.
      f.hidden = f.drop && wet;
      if (f.drop && f.out && wet) { this.view.liquid_trail(f.x, f.y, nx, ny, f.d); f.dead = true; continue; }
      if (!f.drop && this.occ && (this.liquid(f.x, f.y) || wet)) this.view.liquid_trail(f.x, f.y, nx, ny, f.d);
      f.a += f.w * real;
      // A seed unburied (or spawned) on an open pixel is already out: only a piece still in the matter flies through it unchecked.
      if (!f.out && !f.drop && this.occ && !this.solid(f.x, f.y)) f.out = true;
      if (!f.out) { f.out = !this.solid(nx, ny) && (!f.drop || !wet); f.x = nx; f.y = ny; continue; }
      // March the step in substeps of at most 1 px, so no chip tunnels a thin crust; a hit leaves it on the last open pixel.
      const dist = Math.hypot(nx - f.x, ny - f.y), n = Math.max(1, Math.ceil(dist / SUB_PX));
      const sx = (nx - f.x) / n, sy = (ny - f.y) / n;
      let hit = false;
      for (let i = 0; i < n; i++) {
        const px = f.x + sx, py = f.y + sy;
        if (this.solid(px, py)) {
          hit = true;
          // Against the matter below, else a wall; chunks bounce off it, chips and slow chunks stop.
          if (this.solid(f.x, py)) { f.vy = -f.vy * BOUNCE; f.vx *= SLIDE; } else { f.vx = -f.vx * BOUNCE; f.vy *= SLIDE; }
          break;
        }
        f.x = px; f.y = py;
      }
      if (hit && (!f.chunk || Math.hypot(f.vx, f.vy) < STICK_PX_S)) this.land(f);
    }
    const T = globalThis.jpDebrisTrace;
    if (T) {
      if (this.occ && T.occs[T.occs.length - 1] !== this.occ) T.occs.push(this.occ);
      const now = performance.now();
      for (const f of this.frags) if (!f.dead) T.rec.push([f.id, f.down ? 'landed' : 'flying', f.x, f.y, now, T.occs.length - 1]);
    }
    // Life counts only once a piece is down: REST_S at rest, then FADE_S fading. Airborne it is capped by FLIGHT_MAX_S.
    for (const f of this.frags) if (f.down) f.t -= real;
    this.frags = this.frags.filter((f) => !f.dead && f.t > 0);
  }

  // Dust first, behind; then chips and chunks; molten ones glow, white-yellow cooling to their own colour.
  draw(g) {
    g.globalCompositeOperation = 'source-over';
    for (const f of this.frags) {
      if (f.hidden) continue;
      const k = Math.max(0, 1 - f.age / f.life), a = f.down ? Math.min(1, f.t / FADE_S) : 1;
      let [r, gg, b] = f.rgb;
      if (f.hot) { const h = Math.max(0, k * 1.4 - 0.2); r = Math.min(255, r + (255 - r) * h); gg = Math.min(255, gg + (225 - gg) * h); b = b + (150 - b) * h * 0.6; }
      g.globalCompositeOperation = f.hot ? 'lighter' : 'source-over';
      g.strokeStyle = g.fillStyle = `rgba(${r | 0},${gg | 0},${b | 0},${a.toFixed(3)})`;
      const sp = Math.hypot(f.vx, f.vy), w = Math.max(0.8, f.d / PX_M);
      if (!f.down && sp > 600 && !f.chunk) {
        g.lineWidth = Math.min(1.2, w); g.beginPath(); g.moveTo(f.x, f.y); g.lineTo(f.x - f.vx * 0.008, f.y - f.vy * 0.008); g.stroke();
      } else if (f.chunk) {
        g.save(); g.translate(f.x, f.y); g.rotate(f.a); g.fillRect(-w / 2, -w * 0.35, w, w * 0.7); g.restore();
      } else g.fillRect(f.x - w / 2, f.y - w / 2, w, w);
    }
    g.globalCompositeOperation = 'source-over';
  }
}
