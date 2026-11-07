// One set of laws for every small piece the guns overlay flies (pixel-game-4#206): fragments, sparks and dust meet each
// material through its row in data/materials.toml, never through a rule of their own. A piece is a small sphere of
// diameter d and density rho, much smaller than a pixel, moving through what the engine's occupancy map says is at its
// pixel: air, a liquid, or ground and grains it strikes.
//   drag      a = 3 rho_f Cd |v| v / (4 d (rho + Ca rho_f)), Cd from the Reynolds number rho_f |v| d / mu: Schiller and
//             Naumann's sphere, 24/Re (1 + 0.15 Re^0.687) (Clift, Grace and Weber, Bubbles, Drops and Particles, 1978,
//             table 5.2), never under CD_ROUGH, the tumbling irregular piece's 1.0 (Hoerner, Fluid-Dynamic Drag, 1965,
//             ch. 3). So honey's viscosity holds a chip almost still and water's lets it sink at its terminal speed.
//   buoyancy  Archimedes on the share of the piece under the liquid's surface: g (rho_f - rho) / (rho + Ca rho_f), with
//             the added mass of a sphere, Ca = 1/2 (potential flow; Batchelor, An Introduction to Fluid Dynamics, 1967,
//             6.8). A piece lighter than the liquid floats where that share is rho / rho_f.
//   contact   an impulse at the face it meets: the normal speed reversed times the struck material's restitution, the
//             speed along the face cut by Coulomb friction, mu (1 + e) of the normal speed, mu the struck material's
//             tan(friction angle). It comes to rest when it could not rise one pixel again, v < sqrt(2 g px).
//   heat      lumped capacitance (Biot << 1 for a millimetre fleck): rho c d / 6 dT/dt = -h (T - T_f) - eps sigma
//             (T^4 - T_f^4), h = Nu k_f / d with Ranz and Marshall's Nu = 2 + 0.6 Re^1/2 Pr^1/3 (Chem. Eng. Prog. 48,
//             1952), the fluid's own k, mu, c and temperature: air, or the liquid's row, so water quenches a spark in
//             milliseconds by the same law that lets air take a second.
// Integration is per engine tick: drag implicit in the speed (stable when Stokes' time is far under the tick, as in
// honey), the move marched in steps of at most one pixel so nothing tunnels, convection exact over the step.

export const GRAV = 9.81;
// The play pixel, m (pixel-game-4#218: 1.5 cm times the world scale), set by setPixel for the view; importers read the
// live bindings.
export let PX_M = 0.015, GRAV_PX = GRAV / PX_M;
// Air at 300 K for drag and buoyancy, and at a 600 K film for a hot spark's convection: rho kg/m3, mu Pa s, k W/m K,
// Pr (Incropera and DeWitt, Fundamentals of Heat and Mass Transfer, table A.4).
export const AIR = { rho: 1.1614, mu: 1.846e-5, k: 0.0263, pr: 0.707, t: 20 };
export const AIR_FILM = { rho: 0.5804, mu: 3.058e-5, k: 0.0469, pr: 0.685 };
const CA = 0.5, CD_ROUGH = 1.0, SIGMA = 5.670e-8, K0 = 273.15;
// Resting: slower than this it could not lift itself one pixel off what it lies on, px/s.
export let V_REST_PX = Math.sqrt(2 * GRAV * PX_M) / PX_M;
export function setPixel(px) { PX_M = px; GRAV_PX = GRAV / px; V_REST_PX = Math.sqrt(2 * GRAV * px) / px; }

// Schiller-Naumann, floored at the rough piece's constant drag.
export function cd(re) {
  if (!(re > 0)) return CD_ROUGH;
  return Math.max(CD_ROUGH, (24 / re) * (1 + 0.15 * Math.pow(re, 0.687)));
}

// What the pieces read of the world: the engine's occupancy (0 empty, 1 ground, 2 grains, 3 liquid) refreshed at most
// every OCC_S, and the material at a pixel, asked of the engine once per pixel per refresh.
const OCC_S = 0.15, OCC_FRESH_S = 0.03;
export class Field {
  constructor(view, w, ht, mats) {
    Object.assign(this, { view, w, ht, occ: null, age: 1e9, rows: [], cache: new Map(), refreshes: 0 });
    for (const m of mats) {
      this.rows[m.id] = {
        id: m.id, name: m.name, family: m.family, rgb: m.rgb,
        rho: m.particle_density > 0 ? m.particle_density : m.density ?? 2000,
        mu: m.viscosity ?? 0, e: m.restitution ?? 0, f: m.friction ?? 0.6,
        c: m.specific_heat ?? 800, k: m.conductivity ?? 0.6, eps: m.emissivity ?? 0.9, t: m.temperature ?? 20,
      };
    }
  }

  // Refreshes the map when `want` and it is stale; `fresh` asks sooner, for pieces just seeded.
  tick(real, want, fresh) {
    this.age += real;
    if (want && (this.age >= OCC_S || (fresh && this.age >= OCC_FRESH_S))) {
      this.occ = this.view.occupancy(); this.age = 0; this.cache.clear(); this.refreshes++;
    }
  }

  code(x, y) {
    const xi = Math.floor(x), yi = Math.floor(y);
    if (xi < 0 || yi < 0 || xi >= this.w || yi >= this.ht) return yi < 0 ? 1 : 0;
    return this.occ ? this.occ[yi * this.w + xi] : 0;
  }
  solid(x, y) { const c = this.code(x, y); return c === 1 || c === 2; }
  liquid(x, y) { return this.code(x, y) === 3; }
  open(x, y) { return this.code(x, y) === 0; }

  // The row of what is at a pixel, or null for empty; the floor below the world is ground of material 1.
  row(x, y) {
    const xi = Math.floor(x), yi = Math.floor(y);
    if (yi < 0) return this.rows[1];
    if (xi < 0 || xi >= this.w || yi >= this.ht || !this.occ) return null;
    const i = yi * this.w + xi;
    let id = this.cache.get(i);
    if (id === undefined) { id = this.view.material_at ? this.view.material_at(xi, yi) : 0; this.cache.set(i, id); }
    return this.rows[id] ?? null;
  }

  // The liquid round a piece of radius r px at (x, y), and the share of it under that liquid's surface: the surface is
  // the top of the highest liquid pixel in the piece's column, here or just below.
  wet(x, y, r) {
    const yi = Math.floor(y);
    let top;
    if (this.liquid(x, y)) { top = yi + 1; while (top < this.ht && this.liquid(x, top + 0.5) && top - yi < 4) top++; }
    else if (this.liquid(x, y - 1)) top = yi;
    else return null;
    const phi = Math.min(1, Math.max(0, (top - (y - r)) / (2 * r)));
    if (phi <= 0) return null;
    const row = this.row(x, this.liquid(x, y) ? y : y - 1);
    return row && row.family === 'liquid' ? { row, phi } : null;
  }
}

// One tick of a piece `p` (x, y px; vx, vy px/s; d m; rho kg/m3) through the field: velocity from gravity, buoyancy and
// drag, then the move marched with contact. Returns { hit: row or null, wet: the liquid row or null, phi, from: the
// point the drawn path starts at (the last contact, else where it began) }.
export function move(field, p, dt) {
  const r = 0.5 * p.d / PX_M;
  const w = field.wet(p.x, p.y, r);
  const phi = w ? w.phi : 0, lq = w?.row;
  const rhoF = phi * (lq?.rho ?? 0) + (1 - phi) * AIR.rho;
  const sp = Math.hypot(p.vx, p.vy) * PX_M;
  // Drag rate per unit speed, 1/s, from each fluid by its share of the piece.
  let beta = 0;
  for (const [f, s] of [[AIR, 1 - phi], [lq, phi]]) {
    if (!f || s <= 0) continue;
    const mu = Math.max(f.mu, 1e-6), re = f.rho * sp * p.d / mu;
    // At rest the Stokes limit: Cd |v| -> 24 mu / (rho_f d).
    const cdv = sp > 0 ? cd(re) * sp : 24 * mu / (f.rho * p.d);
    beta += s * (3 * f.rho * cdv) / (4 * p.d * (p.rho + CA * rhoF));
  }
  const ay = -GRAV_PX * (p.rho - rhoF) / (p.rho + CA * rhoF);
  p.vx = p.vx / (1 + beta * dt);
  p.vy = (p.vy + ay * dt) / (1 + beta * dt);
  // March at most one pixel a step; a face met turns the speed by the struck material and the step ends there.
  const nx = p.x + p.vx * dt, ny = p.y + p.vy * dt;
  const n = Math.max(1, Math.ceil(Math.hypot(nx - p.x, ny - p.y)));
  const sx = (nx - p.x) / n, sy = (ny - p.y) / n;
  let hit = null, from = [p.x, p.y];
  for (let i = 0; i < n; i++) {
    const qx = p.x + sx, qy = p.y + sy;
    if (field.solid(qx, qy)) {
      const floor = field.solid(p.x, qy);
      // A map a refresh behind can show matter the engine no longer names: then it is the floor's material.
      hit = field.row(floor ? p.x : qx, floor ? qy : p.y) ?? field.row(qx, qy) ?? field.rows[1];
      bounce(p, floor, hit);
      from = [p.x, p.y];
      break;
    }
    p.x = qx; p.y = qy;
  }
  return { hit, wet: lq ?? null, phi, from };
}

// The impulse at a face: normal speed reversed by restitution, the tangential cut by Coulomb friction.
function bounce(p, floor, row) {
  const e = row.e ?? 0, mu = row.f ?? 0.6;
  let vn = floor ? p.vy : p.vx, vt = floor ? p.vx : p.vy;
  const cut = Math.min(Math.abs(vt), mu * (1 + e) * Math.abs(vn));
  vt -= Math.sign(vt) * cut;
  vn = -e * vn;
  if (floor) { p.vy = vn; p.vx = vt; } else { p.vx = vn; p.vy = vt; }
}

// Lumped cooling of a hot piece `p` (T in C, its material row `m`) over dt in fluid `f` (air or a liquid row) at speed
// v m/s: convection exact over the step, radiation explicit.
export function cool(p, m, f, v, dt) {
  const air = !f;
  const k = air ? AIR_FILM.k : f.k, mu = air ? AIR_FILM.mu : Math.max(f.mu, 1e-6), rho = air ? AIR_FILM.rho : f.rho;
  const pr = air ? AIR_FILM.pr : (f.c * mu) / f.k, tf = air ? AIR.t : f.t;
  const re = (rho * v * p.d) / mu;
  const h = ((2 + 0.6 * Math.sqrt(re) * Math.cbrt(pr)) * k) / p.d;
  const cap = (m.rho * m.c * p.d) / 6;
  p.T = tf + (p.T - tf) * Math.exp((-h * dt) / cap);
  const tk = p.T + K0, fk = tf + K0;
  p.T -= Math.min(p.T - tf, (m.eps * SIGMA * (tk ** 4 - fk ** 4) * dt) / cap);
  return h;
}
