// The guns overlay's debris (pixel-game-4#166 round four): VISUAL ONLY, never in the simulation. The engine draws the
// fragments (event kind 5) from the 3D crater's matter outside the plane's slab, seeded at the pixels the cavity cut or
// the grains the round pushed, sizes by Turcotte's power law, speeds lognormal, thrown on the ejecta curtain
// (crates/play/src/impact/spray.rs). Here they fly by size, in three classes that differ only by how the air takes them:
//   dust   tens of microns, Stokes drag: stops within centimetres, settles at a few cm/s, drifts and spreads, fades slowly.
//          The engine sends no dust; each fragment brings DUST_PER_FRAG motes as a stand-in for the crater's undrawn fines
//          until they go into the air grid (weapons.md round four, step 3).
//   chips  1 to CHUNK_M: quadratic drag a = 3 rho_air Cd v² / (4 rho d), Cd 1 for a tumbling irregular piece (Hoerner,
//          Fluid-Dynamic Drag, 1965, ch. 3); they carry a little, fall, and stop where they land.
//   chunks from CHUNK_M up: the same drag, which barely touches them; ballistic, tumbling, they fall back, bounce off the
//          matter with BOUNCE of their speed into it and lie there once slow.
// Landing reads the engine's occupancy map (GpuView::occupancy), refreshed at most every OCC_S while anything can land; a
// piece only lands once it has been in the open, so one starting inside the face it came from is not stopped there.
// Jitter is a hash of the event's numbers: drawing takes no randomness of its own.

const PX_M = 0.015, GRAV_PX = 9.81 / PX_M, AIR_RHO = 1.2, AIR_MU = 1.8e-5, FRAG_CD = 1.0;
const FRAG_MAX = 900, DUST_MAX = 1400, DUST_PER_FRAG = 3;
// Lives, s: drawn from these ranges by hash, then faded.
const CHIP_LIFE = [0.4, 1.2], CHUNK_LIFE = [1.2, 2.6], DUST_LIFE = [1.5, 3.5];
// Diameter from which a fragment is a chunk, m.
const CHUNK_M = 0.004;
// Dust motes: diameter range, m, the share of the fragment's speed they leave with, how far they spread, px, and the
// sway that stands in for the air's eddies, px/s. TASTE VALUES.
const DUST_D_M = [2e-5, 8e-5], DUST_SPEED = [0.05, 0.35], DUST_GROW_PX = 3, DUST_SWAY = 6;
// Of a chunk's speed into the matter, the share it keeps on the bounce, and of its speed along it; slower than STICK_PX_S
// it lies where it is. TASTE VALUES about a stone on concrete (restitution 0.2 to 0.4).
const BOUNCE = 0.3, SLIDE = 0.6, STICK_PX_S = 40;
// Spin of a chunk, rad/s, either way.
const SPIN = [8, 40];
const OCC_S = 0.15;
const MOLTEN = /lava|magma|molten/;
const hash = (a, b, c) => { const v = Math.sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453; return v - Math.floor(v); };
const lerp = (r, u) => r[0] + (r[1] - r[0]) * u;

export class Debris {
  constructor(view, w, ht, mats) {
    Object.assign(this, { view, w, ht, frags: [], dust: [], occ: null, occAge: 1e9, rgb: [], rho: [], hot: [] });
    for (const m of mats) { this.rgb[m.id] = m.rgb; this.rho[m.id] = m.density ?? 2000; this.hot[m.id] = MOLTEN.test(m.name); }
    this.count = 0;
  }

  busy() { return this.frags.length > 0 || this.dust.length > 0; }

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
        x, y, vx: vx / PX_M, vy: vy / PX_M, k: (3 * AIR_RHO * FRAG_CD) / (4 * rho * d), d, t: life, life, rgb, hot, chunk,
        a: 6.283 * h[2], w: chunk ? (h[3] < 0.5 ? -1 : 1) * lerp(SPIN, h[2]) : 0, out: false, down: false,
      });
    }
    if (hot) return;
    const sp = Math.hypot(vx, vy) / PX_M;
    for (let i = 0; i < DUST_PER_FRAG && this.dust.length < DUST_MAX; i++) {
      const u = hash(x + i, vy, d), v = hash(vx, y + i, d), dd = lerp(DUST_D_M, u);
      // Stokes: the time the air takes to bring it to rest, s, and its settling speed, px/s.
      const tau = (rho * dd * dd) / (18 * AIR_MU);
      const s = sp * lerp(DUST_SPEED, v), ang = Math.atan2(vy, vx) + (u - 0.5) * 1.6;
      const life = lerp(DUST_LIFE, v);
      this.dust.push({ x, y, vx: Math.cos(ang) * s, vy: Math.sin(ang) * s, tau, fall: GRAV_PX * tau, t: life, life, ph: 6.283 * u, rgb: base.map((c) => Math.round(c * 0.6 + 90)) });
    }
  }

  // The matter's occupancy, world pixels from the bottom, at most OCC_S old while anything can land.
  solid(x, y) {
    const xi = Math.floor(x), yi = Math.floor(y);
    if (xi < 0 || yi < 0 || xi >= this.w || yi >= this.ht) return yi < 0;
    return this.occ ? this.occ[yi * this.w + xi] !== 0 : false;
  }

  step(real) {
    this.occAge += real;
    if (this.frags.some((f) => !f.down) && this.occAge >= OCC_S) { this.occ = this.view.occupancy(); this.occAge = 0; }
    for (const f of this.frags) {
      if (f.down) continue;
      // Quadratic drag in m: dv/dt = -k |v| v, with v in px/s; exact per step for the speed.
      const sp = Math.hypot(f.vx, f.vy), q = 1 / (1 + f.k * sp * PX_M * real);
      f.vx *= q; f.vy = f.vy * q - GRAV_PX * real;
      const nx = f.x + f.vx * real, ny = f.y + f.vy * real;
      f.a += f.w * real;
      if (!f.out) { f.out = !this.solid(nx, ny); f.x = nx; f.y = ny; continue; }
      if (this.solid(nx, ny)) {
        // Landed: into the matter below, else against a wall.
        if (this.solid(f.x, ny)) { f.vy = -f.vy * BOUNCE; f.vx *= SLIDE; } else { f.vx = -f.vx * BOUNCE; f.vy *= SLIDE; }
        if (!f.chunk || Math.hypot(f.vx, f.vy) < STICK_PX_S) { f.down = true; f.w = 0; f.t = Math.min(f.t, 0.6 + 0.6 * (f.life / CHUNK_LIFE[1])); }
        continue;
      }
      f.x = nx; f.y = ny;
    }
    for (const m of this.dust) {
      const e = Math.exp(-real / m.tau);
      // Towards the air's speed, here still, plus the settling: exact for a linear drag over the step.
      m.vx *= e; m.vy = (m.vy + m.fall) * e - m.fall;
      m.x += (m.vx + DUST_SWAY * Math.sin(m.ph + 1.7 * m.t)) * real;
      m.y += (m.vy + 0.5 * DUST_SWAY * Math.cos(m.ph + 1.3 * m.t)) * real;
    }
    const live = (a) => a.filter((e) => (e.t -= real) > 0);
    this.frags = live(this.frags); this.dust = live(this.dust);
  }

  // Dust first, behind; then chips and chunks; molten ones glow, white-yellow cooling to their own colour.
  draw(g) {
    g.globalCompositeOperation = 'source-over';
    for (const m of this.dust) {
      const k = m.t / m.life, r = 0.6 + DUST_GROW_PX * (1 - k);
      g.fillStyle = `rgba(${m.rgb[0]},${m.rgb[1]},${m.rgb[2]},${(0.3 * Math.min(1, k * 2)).toFixed(3)})`;
      g.beginPath(); g.arc(m.x, m.y, r, 0, 6.2832); g.fill();
    }
    for (const f of this.frags) {
      const k = f.t / f.life, a = Math.min(1, f.t * 3);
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
