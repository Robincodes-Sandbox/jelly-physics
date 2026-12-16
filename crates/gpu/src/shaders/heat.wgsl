// Heat (ADR 0045), once a tick after the substeps, on the matter grid. Each particle carries enthalpy in J/kg from
// 20 C in `state`, beside `parts`; temperature follows it on the material's phase curve (ADR 0048). Gather sums each cell's heat
// capacity and heat in fixed point; conduct moves heat across the cell faces from the old temperatures, capped so no
// face overshoots; the hand-back takes every particle in a cell to the cell's new temperature plus its own difference
// from the cell's old one, shrunk by the share of the cell exchanged this tick (ADR 0048): the cell's energy is kept
// exactly and no particle passes the hottest or coldest it could have reached. The hand-back adds the change of
// temperature times c to the enthalpy, so on a plateau the heat goes into the latent part; past the plateau's far
// end a particle takes the other form with the same enthalpy per kg, and mass is kept by retiring the share of the
// particles the denser form does not need (pixel-game-4#149).
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
struct State { h: f32, w: u32, s: atomic<u32>, q: atomic<i32> }
// Per material id: a particle's heat capacity J/K, specific heat J/kg K, conductivity W/m K, emissivity, spawn
// enthalpy J/kg; the phase curve: the melting point from 20 C, the plateau's ends J/kg, the material below it and
// above it (0 for none), the enthalpy's factor on a change, and the density excess of the form below and above.
// Slot 0 holds the tick's settings instead, read through the functions below.
struct Mat {
    cap: f32, c: f32, k: f32, eps: f32, h0: f32, tm: f32, h_lo: f32, h_hi: f32,
    lo_to: u32, hi_to: u32, ratio: f32, d_lo: f32, d_hi: f32, boil: f32, lv: f32, vapour: f32,
    // Dissolving (ADR 0053): a pixel's salt units; a solute's solvent or a solvent's solute; saturation kg/kg; a
    // solute's rate a second a kg/kg short of it; a solvent's density excess a unit of mass fraction. Every row's own
    // density excess and its volumetric expansion a kelvin (ADR 0074).
    units: u32, solvent: u32, solute: u32, sat: f32, rate: f32, rise: f32, base: f32, beta: f32,
    // The effusivity, W s^0.5 / m2 K, zero for a film-boiling liquid (ADR 0082).
    e: f32, _p0: f32, _p1: f32, _p2: f32,
}
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
@group(0) @binding(4) var<storage, read_write> mats: array<Mat>;
// Per cell: capacity, heat, capacity times conductivity, capacity times emissivity, in fixed point.
@group(0) @binding(5) var<storage, read_write> cells: array<atomic<i32>>;
// Per cell: the change of temperature, then the share of its capacity exchanged, 0 to 1, then the open word; then the
// contact's age s and its effusivity plus one, in two copies, conduct reading one and writing the
// other by the tick's parity, cfg.d (ADR 0082); then the share of its held vapour that rose this tick.
@group(0) @binding(6) var<storage, read_write> dtemp: array<f32>;
@group(0) @binding(7) var<storage, read_write> solid: array<u32>;
// The heat that left to the air this tick, in heat units.
@group(0) @binding(8) var<storage, read_write> out: array<atomic<i32>>;
// The heat tool (ADR 0048): centre x, y m, radius m, heat flux W/m2 at the centre into matter faces open to the air
// (positive warms, negative cools); conduct applies it, zero where the tool is not held.
@group(0) @binding(9) var<storage, read_write> tool: array<f32>;
// The air (air.wgsl's `q`): per quantity and cell two copies, then the inbox this pass adds to.
@group(0) @binding(10) var<storage, read_write> airq: array<atomic<i32>>;
// Binding 11, the fire and smoke pixels: gas.wgsl.

// cfg.a: J/K per capacity unit; cfg.b: J per heat unit; cfg.c: the largest conductivity, W/m K.
fn cap_unit() -> f32 { return bitcast<f32>(cfg.a); }
fn heat_unit() -> f32 { return bitcast<f32>(cfg.b); }
fn k_max() -> f32 { return bitcast<f32>(cfg.c); }
// The air's convection W/m2 K and its temperature from 20 C; the coldest and hottest anything may be, from 20 C (a
// guard: the maximum principle keeps them inside); the tick, s.
fn air_h() -> f32 { return mats[0].cap; }
fn air_t() -> f32 { return mats[0].c; }
fn t_lo() -> f32 { return mats[0].k; }
fn t_hi() -> f32 { return mats[0].eps; }
fn tick_s() -> f32 { return mats[0].h0; }
// The air (ADR 0052): matter cells a side of its cell, a cell's heat capacity J/K, kg a mass unit, its width in cells.
fn air_cell() -> u32 { return u32(mats[0].tm); }
fn air_cap() -> f32 { return mats[0].h_lo; }
fn unit_kg() -> f32 { return mats[0].h_hi; }
fn air_nx() -> u32 { return u32(bitcast<f32>(mats[0].lo_to)); }
// Its soot's absorption, 1/m a unit of soot a kelvin (ADR 0054).
fn soot_kappa() -> f32 { return bitcast<f32>(mats[0].hi_to); }
// How fast vapour held in a liquid rises through it, m/s (ADR 0057).
fn bubble_rise() -> f32 { return mats[0].ratio; }
// Fire as pixels (ADR 0074): pixels a kg of fuel burned, 0 for the air's combustion instead; fuel burned a square
// metre a flame touches, kg/s; the flame's flux into what it touches, W/m2.
fn fire_px_kg() -> f32 { return mats[0].d_lo; }
fn burn_rate() -> f32 { return mats[0].d_hi; }
fn flame_flux() -> f32 { return mats[0].boil; }
// Babrauskas's k beta, 1/m: a pool's burning rate is burn_rate (1 - exp(-k beta D)), D its width in the plane. 0: no cap.
fn burn_kbeta() -> f32 { return mats[0]._p0; }
// The largest effusivity, the cell sums' full scale for it (ADR 0082).
fn e_max() -> f32 { return mats[0].lv; }
const AIR_NQ: u32 = 6u;
const BURN_Q: u32 = 5u;  // the air's fuel burnt last tick, air.wgsl BURN
// Three copies of NQ quantities a cell, then fewer tally words than a copy (air.wgsl `TAIL`).
fn air_n() -> u32 { return arrayLength(&airq) / (3u * AIR_NQ); }
fn inbox(s: u32, a: u32) -> u32 { return (2u * AIR_NQ + s) * air_n() + a; }
// The air cell over matter cell (i, j), and its temperature from 20 C.
fn air_of(i: u32, j: u32) -> u32 { return (j / max(air_cell(), 1u)) * air_nx() + i / max(air_cell(), 1u); }
fn air_temp(a: u32) -> f32 { return clamp(air_t() + air_temperature_rise(f32(atomicLoad(&airq[a])) * heat_unit() / air_cap(), mats[0]._p2), t_lo(), 1e4); }
const SIGMA: f32 = 5.670374e-8;
const KELVIN: f32 = 293.15;

// The words of a cell's sums: capacity, heat, conductivity, emissivity; water and salt units, its freshest carrier;
// the heat its liquids hold as vapour (ADR 0057); the fire pixels in it (ADR 0074, gas.wgsl); its effusivity (ADR 0082);
// the vapour heat that condensed in it this tick and the share of it that exchanged (ADR 0087).
const CS: u32 = 13u;
// The density step a particle's expansion is written at (ADR 0074): 0.4 K of water.
const D_STEP: f32 = 2e-4;
// Rising vapour (ADR 0087): the most cells it passes through hotter matter, and the margin a cell may be hotter than
// the one it left and still take it, K; the open word's flag for vapour leaving over the column.
const RISE_MAX: u32 = 64u;
const RISE_TOL: f32 = 0.5;
const ESCAPE: u32 = 0x80000000u;
const SHARE_ONE: f32 = 1048576.0;

fn cell_of(x: vec2<f32>) -> u32 {
    let g = clamp(floor((x - vec2<f32>(P.ox, P.oy)) / P.h), vec2<f32>(0.0), vec2<f32>(f32(P.nx) - 1.0, f32(P.ny) - 1.0));
    return u32(g.y) * P.nx + u32(g.x);
}

// Slot 0 is not a material: an id past the table reads the last row, and the table's rows all have c > 0.
fn material(k: u32) -> u32 { return clamp(parts[k].m & 0xffffu, 1u, arrayLength(&mats) - 1u); }

// Temperature from 20 C at enthalpy h: the plateau holds it at the melting point.
fn temp(m: Mat, h: f32) -> f32 { return boiled(m, m.tm + (h - clamp(h, m.h_lo, m.h_hi)) / m.c); }
// Past the boiling point the heat goes into vapour first (ADR 0057): a second plateau, as wide as the latent heat of
// vaporising, so a liquid holding any of itself as liquid is never hotter than its boiling point, wherever it is.
fn boiled(m: Mat, t: f32) -> f32 {
    if (m.lv <= 0.0 || t <= m.boil) { return t; }
    return m.boil + max(t - m.boil - m.lv / m.c, 0.0);
}
// J/kg past the boiling point, on the plateau or beyond: the heat held as vapour.
fn past_boil(m: Mat, h: f32) -> f32 { return max((m.tm + (h - clamp(h, m.h_lo, m.h_hi)) / m.c - m.boil) * m.c, 0.0); }

// Conductivity at enthalpy h: across the plateau, the share frozen conducts as the solid does, the rest as the liquid
// (the enthalpy method's mushy zone), so a freezing front is not held back by a cell that is still all liquid.
fn conductivity(m: Mat, h: f32) -> f32 {
    let w = m.h_hi - m.h_lo;
    if (w <= 0.0) { return m.k; }
    let frozen = clamp((m.h_hi - h) / w, 0.0, 1.0);
    let last = arrayLength(&mats) - 1u;
    if (m.lo_to != 0u) { return mix(m.k, mats[min(m.lo_to, last)].k, frozen); }
    if (m.hi_to != 0u) { return mix(mats[min(m.hi_to, last)].k, m.k, frozen); }
    return m.k;
}

// A solvent particle's water in salt units: its pixel's, less the share boiled away (ADR 0052 counts that in the air's
// mass units).
fn water_left(k: u32, m: Mat) -> f32 {
    let gone = f32(state[k].w);
    if (gone <= 0.0) { return f32(m.units); }
    let whole = max(round(m.cap / m.c / max(unit_kg(), 1e-30)), 1.0);
    return floor(f32(m.units) * clamp(1.0 - gone / whole, 0.0, 1.0));
}

@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    // In the overhead band (ADR 0078) matter keeps its heat and exchanges none: not gathered, not handed back.
    if (k >= P.np || in_band(parts[k].x)) { return; }
    let m = mats[material(k)];
    let t = clamp(temp(m, state[k].h), t_lo(), t_hi());
    let w = round(m.cap / cap_unit());
    let c = CS * cell_of(parts[k].x);
    if (u32(m.vapour) == 1u) { atomicMax(&cells[c + 12u], 1); }
    if (m.solute != 0u) {
        let water = water_left(k, m);
        let salt = atomicLoad(&state[k].s);
        atomicAdd(&cells[c + 4u], i32(water));
        atomicAdd(&cells[c + 5u], i32(salt));
        // The carrier that takes dissolved salt here: the freshest, by its concentration in 127 steps to saturation
        // over its index plus one (2^24 particles at most).
        let full = clamp(f32(salt) / max(water * m.sat, 1.0), 0.0, 1.0);
        let key = ((127u - u32(round(full * 127.0))) << 24u) | min(k + 1u, 0xffffffu);
        atomicMax(&cells[c + 6u], i32(key));
    }
    atomicAdd(&cells[c], i32(w));
    atomicAdd(&cells[c + 1u], i32(round(m.cap * t / heat_unit())));
    atomicAdd(&cells[c + 2u], i32(round(w * conductivity(m, state[k].h) / k_max())));
    atomicAdd(&cells[c + 3u], i32(round(w * m.eps)));
    atomicAdd(&cells[c + 9u], i32(round(w * m.e / max(e_max(), 1e-6))));
    if (m.lv > 0.0) { atomicAdd(&cells[c + 7u], i32(round(m.cap / m.c * past_boil(m, state[k].h) / heat_unit()))); }
}

// Capacity J/K, temperature from 20 C, conductivity, emissivity of cell c; capacity zero where it holds nothing.
fn cell(c: u32) -> vec4<f32> {
    let w = atomicLoad(&cells[CS * c]);
    if (w <= 0) { return vec4<f32>(0.0); }
    let fw = f32(w);
    let cap = fw * cap_unit();
    let t = clamp(f32(atomicLoad(&cells[CS * c + 1u])) * heat_unit() / cap, t_lo(), t_hi());
    let k = max(f32(atomicLoad(&cells[CS * c + 2u])) / fw * k_max(), 1e-6);
    let e = clamp(f32(atomicLoad(&cells[CS * c + 3u])) / fw, 0.0, 1.0);
    return vec4<f32>(cap, t, k, e);
}

// Cell c's capacity-weighted effusivity (ADR 0082); film-boiling liquid in it counts as none.
fn effusivity(c: u32) -> f32 {
    let w = atomicLoad(&cells[CS * c]);
    if (w <= 0) { return 0.0; }
    return max(f32(atomicLoad(&cells[CS * c + 9u])), 0.0) / f32(w) * e_max();
}

// The mean of 1 / sqrt(pi t) over a tick dt from a contact's age a: the contact law's decay (Carslaw and Jaeger),
// 2 (sqrt(a + dt) - sqrt(a)) / (dt sqrt(pi)). Finite at a = 0, so a fresh contact's first tick is bounded.
fn fresh(a: f32, dt: f32) -> f32 { return 2.0 * (sqrt(a + dt) - sqrt(a)) / (dt * 1.7724539); }

// The heat tool's flux W/m2 into an open face of cell (i, j) at temperature t from 20 C: the tool's flux at its centre
// times a smooth falloff to the edge of the brush, none once the cell is at the end of the tool's range.
fn tool_flux(i: u32, j: u32, di: i32, dj: i32, t: f32) -> f32 {
    let q = tool[3];
    if (q == 0.0) { return 0.0; }
    let c = vec2<f32>(P.ox + (f32(i) + 0.5 + 0.5 * f32(di)) * P.h, P.oy + (f32(j) + 0.5 + 0.5 * f32(dj)) * P.h);
    let d = length(c - vec2<f32>(tool[0], tool[1])) / tool[2];
    if (!(d < 1.0)) { return 0.0; }
    if ((q > 0.0 && t >= t_hi()) || (q < 0.0 && t <= t_lo())) { return 0.0; }
    let w = (1.0 - d * d) * (1.0 - d * d);
    return q * w;
}

@compute @workgroup_size(256)
fn conduct(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.nx * P.ny) { return; }
    let a = cell(c);
    // The contacts' ages (ADR 0082): last tick's read from one copy, this tick's written to the other.
    let nc = P.nx * P.ny;
    let rd = (3u + 2u * (cfg.d & 1u)) * nc;
    let wr = (5u - 2u * (cfg.d & 1u)) * nc;
    if (a.x <= 0.0) {
        dtemp[c] = 0.0; dtemp[nc + c] = 0.0; dtemp[2u * nc + c] = 0.0;
        dtemp[wr + c] = 0.0; dtemp[wr + nc + c] = max(dtemp[rd + nc + c], 1.0);
        dtemp[7u * nc + c] = 0.0;
        return;
    }
    let dt = tick_s();
    let age = dtemp[rd + c];
    let ea = effusivity(c);
    var contrast = 0.0;
    let i = c % P.nx;
    let j = c / P.nx;
    var dq = 0.0;
    var lost = 0.0;  // heat units
    var share = 0.0;  // the conductances times the tick over the capacity; at most a quarter a face
    var open = 0u;  // an air cell beside the cell, plus one; 0 where it has none
    var touch = 0u;  // fire pixels beside it, at most two a face, a pixel covering half of it (ADR 0074)
    var above = 0u;  // those over its top face, where the liquid's surface is
    for (var f = 0u; f < 4u; f++) {
        let di = select(select(0, 1, f == 1u), -1, f == 0u);
        let dj = select(select(0, 1, f == 3u), -1, f == 2u);
        let ni = i32(i) + di;
        let nj = i32(j) + dj;
        // The box's edge and the ground hold heat in: no flux.
        if (ni < 0 || nj < 0 || ni >= i32(P.nx) || nj >= i32(P.ny)) { continue; }
        let n = u32(nj) * P.nx + u32(ni);
        let b = cell(n);
        let fl = u32(clamp(atomicLoad(&cells[CS * n + 8u]), 0, 2));
        touch += fl;
        if (f == 3u && b.x <= 0.0) { above = fl; }
        if (b.x > 0.0) {
            // Two half cells of conduction in series across a face h long and a pixel deep, or where more, the contact
            // law (ADR 0082): two bodies meeting exchange q = dT e1 e2 / (e1 + e2) / sqrt(pi t) while the layer each
            // has changed is thinner than its half cell, t the face's age, the younger of its cells'. At most a quarter
            // of what would equalise the pair, the same on both sides, so the pair's transfers cancel exactly. Only
            // between two bodies, cells whose effusivities differ: within one, the grid's conduction stands.
            let eb = effusivity(n);
            let skin = select(0.0, P.h * P.s * ea * eb / max(ea + eb, 1e-6) * fresh(min(age, dtemp[rd + n]), dt), ea > 0.0 && eb > 0.0 && abs(ea - eb) > 0.03 * max(ea, eb));
            let g = min(max(P.s * 2.0 * (a.z * b.z) / (a.z + b.z), skin), 0.25 * min(a.x, b.x) / dt);
            contrast = max(contrast, abs(b.y - a.y));
            dq += g * (b.y - a.y) * dt;
            share += g * dt / a.x;
        } else if (solid[n] == 0u) {
            // Open to the air (ADR 0052): convection with the air cell beyond, whose heat the exchange moves; and
            // radiation, sigma (T^4 - Te^4) = sigma (T^2 + Te^2)(T + Te)(T - Te), to the surroundings at the ambient,
            // and from the air beyond where it is hotter, as much as its soot makes it a black body (ADR 0054): over
            // the cell's side, eps_g = 1 - exp(-kappa L), kappa = 1862 fv T. Clear hot air sends nothing; a sooty
            // flame a few cells deep, most of a black body. Each part is rounded to whole heat units first, so the air
            // and the tally get exactly what the cell gives up.
            // With no air (cell 0) the face sees the ambient, and all it gives up is lost.
            let on = air_cell() > 0u;
            let an = select(0u, air_of(u32(ni), u32(nj)), on);
            open = select(0u, an + 1u, on);
            let tair = select(air_t(), air_temp(an), on);
            let tk = a.y + KELVIN;
            let tak = air_t() + KELVIN;
            let tgk = max(tair, air_t()) + KELVIN;
            let soot = select(0.0, f32(max(atomicLoad(&airq[3u * air_n() + an]), 0)), on);
            let eps_g = 1.0 - exp(-soot_kappa() * soot * tgk * f32(air_cell()) * P.h);
            let scale = pool_exchange_scale(c, ea);
            let gas_cap = air_cap() / scale;
            let area = P.h * P.s;
            let gc = min(air_h() * area, 0.25 * min(a.x, gas_cap) / dt);
            let gr = min(a.w * SIGMA * (tk * tk + tak * tak) * (tk + tak) * area, 0.25 * a.x / dt);
            let gg = min(eps_g * a.w * SIGMA * (tgk * tgk + tak * tak) * (tgk + tak) * area, 0.25 * min(a.x, gas_cap) / dt);
            let qc = round(gc * (tair - a.y) * dt / heat_unit());
            let qr_far = round(gr * (air_t() - a.y) * dt / heat_unit());
            let qr_air = round(gg * (tgk - tak) * dt / heat_unit());
            dq += (qc + qr_far + qr_air) * heat_unit();
            // The tally is what the matter gave the air and the surroundings, so the matter's heat plus it is kept
            // whatever the air does with its share.
            lost -= qc + qr_far + qr_air;
            if (on) { air_heat(an, -i32(qc + qr_air), scale); }
            share += (gc + gr + gg) * dt / a.x;
            // The heat tool (ADR 0048, #136): a flux into the surface the air touches, as a hob plate, a hot-air gun or a
            // torch gives it, not a rate in every particle in the brush. Whole heat units, tallied as heat from outside
            // like a flame's; a step never more than 50 K, as a guard for a cell that holds almost nothing.
            let ft = tool_flux(i, j, di, dj, a.y);
            if (ft != 0.0) {
                let qt = round(clamp(ft * P.h * P.s * dt, -50.0 * a.x, 50.0 * a.x) / heat_unit());
                dq += qt * heat_unit();
                atomicAdd(&out[3], i32(qt));
            }
            // Without fire pixels the flame is the air's (ADR 0055): fuel vapour burning last tick in the air over the
            // top face, its cell or the two above, covers all of it, so the pool burns at the same rate as under fire
            // pixels whatever its surface's temperature (ADR 0080).
            if (f == 3u && on && fire_px_kg() <= 0.0) {
                for (var r = 0u; r < 3u; r++) {
                    let up = an + r * air_nx();
                    if (up < air_n() && atomicLoad(&airq[BURN_Q * air_n() + up]) > 0) { above = 2u; }
                }
            }
        }
    }
    // Vapour held in the liquid rises (ADR 0057): a share u dt / h of each cell's vapour heat a tick goes to the cell
    // above, where it condenses into cooler matter or joins what is held there; at the surface it leaves as vapour.
    // Whole heat units, the same count on both sides, so the pair's transfers cancel exactly. What leaves comes out of
    // the particles holding it, each the same share of its own (ADR 0082, `hand_back`), not out of the cell's
    // temperature: lava or cold water sharing the cell does not lose the vapour's heat.
    // It condenses only where the matter can take it (ADR 0087): the first cell up the column no hotter than the one
    // it left, into whose words 10 and 11 it is added for the hand-back. Hotter matter it passes through, as bubbles rise
    // through lava; at a surface past such matter it leaves as vapour into the air over the column (`hand_back`); under
    // the box's top, a solid, or past RISE_MAX cells it stays held. A cell open to the air boils its own off.
    let up = min(bubble_rise() * dt / P.h, 1.0);
    var gone = 0.0;
    var esc = 0u;  // the air cell over the column, plus one, where the vapour leaves past hotter matter
    let held = f32(atomicLoad(&cells[CS * c + 7u]));
    if (held > 0.0) {
        let q = round(held * up);
        for (var r = 1u; r <= RISE_MAX && q > 0.0; r++) {
            if (j + r >= P.ny) { break; }
            let n = c + r * P.nx;
            let b = cell(n);
            if (b.x <= 0.0) {
                // Straight above, it is this cell's own surface, which boils it off in `hand_back` (ADR 0057).
                if (r > 1u && open == 0u && solid[n] == 0u && air_cell() > 0u) {
                    gone = q / held;
                    esc = air_of(i, j + r) + 1u;
                }
                break;
            }
            if (b.y <= a.y + RISE_TOL) {
                gone = q / held;
                atomicAdd(&cells[CS * n + 10u], i32(q));
                // It condenses at the temperature it left, so it is an exchange with matter that hot: the share of
                // the receiver it exchanges, q / (C (Ts - T)), shrinks its particles' differences as conduction's does
                // and none is heated past the vapour (ADR 0087). In 2^-20ths, at most one a giver.
                let ex = min(q * heat_unit() / (b.x * max(a.y - b.y, RISE_TOL)), 1.0);
                atomicAdd(&cells[CS * n + 11u], i32(round(ex * SHARE_ONE)));
                break;
            }
        }
    }
    // The flame beside it heats it (ADR 0074): the flux over the share of its faces the fire covers, in whole heat
    // units into the tally as heat from outside, like the tool's.
    let qf = round(flame_flux() * P.h * P.s * f32(touch) * 0.5 * dt / heat_unit());
    if (qf > 0.0) {
        dq += qf * heat_unit();
        atomicAdd(&out[5], i32(qf));
    }
    // A contact is new where matter arrived: the cell's effusivity moved since last tick, or it filled after lying
    // empty. Heating what is already there (the tool, a flame) makes no new contact. An empty cell keeps the
    // effusivity it last held, so a boiling surface that empties and refills with the same liquid makes none either
    // (air/pool-fire). Matter there from the start has met nothing and starts old. Otherwise a contact ages. The
    // record is the effusivity plus one, so a zeroed buffer reads as the start.
    let was = dtemp[rd + nc + c];
    let we = was - 1.0;
    let arrived = was > 0.0 && abs(ea - we) > 0.03 * max(max(ea, we), 1.0);
    dtemp[wr + c] = select(select(age + dt, 1e4, was <= 0.0), 0.0, arrived);
    dtemp[wr + nc + c] = ea + 1.0;
    dtemp[7u * nc + c] = gone;
    dtemp[c] = dq / a.x;
    dtemp[P.nx * P.ny + c] = clamp(share, 0.0, 1.0);
    // A covered cell's vapour that leaves over the column says where in the open word.
    let word = select(open | (above << 24u), esc | ESCAPE, esc != 0u);
    dtemp[2u * P.nx * P.ny + c] = bitcast<f32>(word);
    atomicAdd(&out[0], i32(lost));
}

@compute @workgroup_size(256)
fn hand_back(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || in_band(parts[k].x)) { return; }
    let m = mats[material(k)];
    let c = cell_of(parts[k].x);
    let a = cell(c);
    let t = clamp(temp(m, state[k].h), t_lo(), t_hi());
    // The particle's difference from the cell in the units the gather summed, so the differences of one material's
    // particles in a cell sum to zero exactly and shrinking them moves no energy.
    let x = round(m.cap * t / heat_unit()) * heat_unit() / (round(m.cap / cap_unit()) * cap_unit());
    // With the vapour that condensed here from below (`conduct`, ADR 0087), the cell's change of temperature.
    let ex = clamp(dtemp[P.nx * P.ny + c] + f32(atomicLoad(&cells[CS * c + 11u])) / SHARE_ONE, 0.0, 1.0);
    let t1 = t + dtemp[c] + f32(atomicLoad(&cells[CS * c + 10u])) * heat_unit() / max(a.x, 1e-30) - ex * (x - a.y);
    // Its share of the vapour that rose from the cell (`conduct`), in the units the gather summed.
    let vap = select(0.0, round(m.cap / m.c * past_boil(m, state[k].h) / heat_unit()), m.lv > 0.0);
    let word = bitcast<u32>(dtemp[2u * P.nx * P.ny + c]);
    let esc = (word & ESCAPE) != 0u;
    let rose = dtemp[7u * P.nx * P.ny + c];
    let tc = clamp(t1, t_lo(), t_hi());
    // What the guard took or gave (ADR 0087), signed, the hot side in out[9] and the cold in out[10].
    let clipped = round(m.cap * (t1 - tc) / heat_unit());
    if (clipped > 0.0) { atomicAdd(&out[9], i32(clipped)); }
    if (clipped < 0.0) { atomicAdd(&out[10], i32(clipped)); }
    var h = state[k].h + m.c * (tc - t) - select(rose, 0.0, esc) * vap * heat_unit() / (m.cap / m.c);
    // At a surface, the heat held as vapour (ADR 0052, 0057) leaves as vapour, whole mass units of it, into the air
    // cell beside; `w` counts the units gone, and once the particle's mass is gone it leaves. Under hotter matter the
    // share that rose leaves the same way, into the air over the column (ADR 0087).
    let open = word & 0xffffffu;
    let over = select(past_boil(m, h), rose * past_boil(m, h), esc);
    // Fuel a flame touches from above burns at the pool fire's rate over the share of the face it covers (ADR 0074), so
    // a ragged surface burns no faster than a flat one; the cell's share split
    // between its particles and dithered to whole mass units: the surface's vapour lit, without heating the pixel
    // through to its boiling point.
    let pixels = fire_px_kg() > 0.0 && u32(m.vapour) == 1u;
    var burn = 0.0;
    if (u32(m.vapour) == 1u && open != 0u && !esc && (word >> 24u) > 0u && (!pixels || !drowned(c))) {
        let cap = select(1.0, 1.0 - exp(-burn_kbeta() * pool_width(c, m.e)), burn_kbeta() > 0.0);
        let kg = burn_rate() * cap * P.h * P.s * f32(word >> 24u) * 0.5 * tick_s() / max(a.x / m.cap, 1.0);
        burn = floor(kg / unit_kg() + unit(pcg((k * 0x9e3779b9u) ^ bitcast<u32>(h))));
    }
    if (open != 0u && ((over > 0.0 && m.lv > 0.0) || burn > 0.0)) {
        let mass = m.cap / m.c;
        let whole = round(mass / unit_kg());
        // ADR 0154. Above 2^24 a partial parcel can owe an odd unit
        // that a float cannot represent. Settle the last debit exactly.
        let remaining = u32(whole) - min(u32(whole), state[k].w);
        let left = f32(remaining);
        var boiled = select(0.0, min(floor(over * mass / (m.lv * unit_kg())), left), m.lv > 0.0);
        var blocked = false;
        // A fuel pool under flame burns no faster than Babrauskas's m'' for its width (#154): with air to spare the flame
        // would otherwise heat the surface to the clamp and boil it several times over. A ragged surface counts once.
        if (u32(m.vapour) == 1u && burn_kbeta() > 0.0 && (word >> 24u) > 0u && boiled > 0.0) {
            let w_m = pool_width(c, m.e);
            let cap_kg = burn_rate() * (1.0 - exp(-burn_kbeta() * w_m)) * P.h * P.s * 0.5 * f32(word >> 24u) * tick_s() / max(a.x / m.cap, 1.0);
            let held = boiled;
            boiled = min(boiled, floor(cap_kg / unit_kg() + unit(pcg((k * 0x2545f491u) ^ bitcast<u32>(h)))));
            blocked = boiled < held;
        }
        // What boils counts towards the flame's rate: the pool fire's rate is its vapour, however it comes off (ADR 0080).
        let units = max(boiled, min(burn, left));
        // The latent heat of what boiled in whole heat units, into the tally, so the matter's heat plus it is kept;
        // and the units gone by kind, fuel vapour in out[1], steam in out[2].
        let lat = round(boiled * unit_kg() * m.lv / heat_unit());
        h -= lat * heat_unit() / mass;
        // The heat a burning pool takes past what its rate boils is the heat its vapour blocks (#154): Babrauskas's m''
        // already holds the flame's feedback net of the fuel-rich core's absorption, so the rest stays in the gas, into
        // the air cell over the face with the vapour. Kept in the liquid, it was carried out from under the flame by the
        // convecting pool and boiled there uncapped, 0.020 of air/pool-fire-keeps-burning's 0.024 kg (band 0.0046).
        if (blocked) {
            let q = round(past_boil(m, h) * mass / heat_unit());
            h -= q * heat_unit() / mass;
            air_heat(open - 1u, i32(q), select(1.0, pool_scale(c, m.e), !pixels && u32(m.vapour) == 1u));
            atomicAdd(&out[0], i32(q));
        }
        let scale = select(1.0, pool_scale(c, m.e), !pixels && u32(m.vapour) == 1u);
        let transfer = select(min(u32(units), remaining), remaining, units >= left);
        state[k].w += transfer;
        if (pixels) {
            // Fuel vapour as fire pixels (ADR 0074) in place of the air's, dithered, at most 16 a tick.
            let f = units * unit_kg() * fire_px_kg();
            let s = pcg(k ^ bitcast<u32>(h) ^ 0x51ed270bu);
            let nf = min(u32(floor(f + unit(s))), 16u);
            // Out of the column's top when it rose through hotter matter: the air cell's lower middle.
            let ac = open - 1u;
            let side = f32(air_cell()) * P.h;
            let top = vec2<f32>(P.ox + (f32(ac % max(air_nx(), 1u)) + 0.5) * side, P.oy + f32(ac / max(air_nx(), 1u)) * side);
            let at = select(parts[k].x, top, esc);
            for (var i = 0u; i < 16u && i < nf; i++) {
                let r = pcg(s + i * 0x632be5abu);
                let o = (vec2<f32>(unit(r), unit(pcg(r))) - vec2<f32>(0.5, 0.0)) * P.h;
                gas_spawn_at(at + o, FIRE, r);
            }
        } else {
            let column_units = select(i32(round(units * scale)), i32(transfer), scale == 1.0);
            atomicAdd(&airq[inbox(u32(m.vapour), open - 1u)], column_units);
            if (u32(m.vapour) == 1u) { atomicAdd(&out[11], column_units - i32(transfer)); }
        }
        atomicAdd(&out[0], i32(lat));
        atomicAdd(&out[select(2u, 1u, u32(m.vapour) == 1u)], i32(transfer));
        if (state[k].w >= u32(whole)) {
            // Gone: the heat it still holds leaves with its last vapour into the air beside, whole units of it, into
            // the tally. Until then the particle kept its full mass in the matter (ADR 0052).
            let rest = round(mass * h / heat_unit());
            air_heat(open - 1u, i32(rest), scale);
            atomicAdd(&out[0], i32(rest));
            h = 0.0;
            // Its salt stays behind as a grain short of what it holds (ADR 0053), at the ambient: the heat went above. Awake,
            // as a change of form.
            let salt = atomicLoad(&state[k].s);
            if (m.solute != 0u && salt > 0u) {
                let g = mats[min(m.solute, arrayLength(&mats) - 1u)];
                parts[k].m = (parts[k].m & 0x00ff0000u) | m.solute;
                parts[k].d = g.base;
                state[k].w = g.units - min(salt, g.units);
                atomicStore(&state[k].s, 0u);
                state[k].h = 0.0;
                return;
            }
            parts[k].x.y = -1.0;
        }
    }
    // Heat from a grain used up beside it (ADR 0053), in whole units; and a solution's density from its salt.
    h += f32(atomicExchange(&state[k].q, 0)) * heat_unit() * m.c / m.cap;
    var d = m.base;
    if (m.solute != 0u) {
        let salt = f32(atomicLoad(&state[k].s));
        d = m.base + m.rise * salt / max(salt + water_left(k, m), 1.0);
    }
    // Thermal expansion (ADR 0074): the density over 1 + beta times the warming since spawn, so warm liquid rises and
    // cool sinks through the variable-density projection. Written only past a step a cooling pool would notice, and
    // then the particle wakes, so a sleeping pool warmed from below turns over.
    if (m.beta > 0.0) {
        d = (1.0 + d) * (1.0 - m.beta * (temp(m, h) - temp(m, m.h0))) - 1.0;
        if (abs(d - parts[k].d) > D_STEP) {
            parts[k].d = d;
            parts[k].m = parts[k].m & 0x0fffffffu;
        }
    } else if (m.solute != 0u) {
        parts[k].d = d;
    }
    // Past the plateau's far end, the other form: the material bits change, the colour seed stays, and the still word
    // clears, so a sleeping region it is in wakes (sleep.wgsl).
    var to = 0u;
    var d_to = 0.0;
    if (m.lo_to != 0u && h < m.h_lo) {
        to = m.lo_to;
        d_to = m.d_lo;
    } else if (m.hi_to != 0u && h > m.h_hi) {
        to = m.hi_to;
        d_to = m.d_hi;
    }
    if (to != 0u) {
        // Mass is kept (pixel-game-4#149): a pixel of the other form weighs `ratio` its old mass over, so into a denser
        // form only that share of the particles stay. Each row keeps a running balance of the share owed (out[16 + id],
        // in 1/65536ths of a particle), and the particle that carries it over a whole one is retired, so the mass is
        // kept to a particle however few change; which particle of one tick's is the order of the atomics. The
        // enthalpy is the same J/kg either side. The bookkeeping moves energy m h only by the unevenness of the picks;
        // that is tallied, in heat units, in out[14] (energy before less after), so the matter's heat plus the
        // tallies is exact.
        let mass = m.cap / m.c;
        if (m.ratio < 1.0) {
            let owed = u32(round((1.0 - m.ratio) * 65536.0));
            let was = bitcast<u32>(atomicAdd(&out[16u + material(k)], bitcast<i32>(owed)));
            if (((was + owed) >> 16u) != (was >> 16u)) {
                atomicAdd(&out[14], i32(round(mass * h / heat_unit())));
                state[k].h = 0.0;
                parts[k].x.y = -1.0;
                return;
            }
        }
        atomicAdd(&out[14], i32(round(mass * (1.0 - 1.0 / m.ratio) * h / heat_unit())));
        parts[k].m = (parts[k].m & 0x00ff0000u) | to;
        parts[k].d = d_to;
        // A pore grain becoming a liquid that boils (snow melting into water, pixel-game-4#193 M2) clears the pore word,
        // which the liquid reads as its boiling state: the liquid it held is gone with it, as a grain changing into
        // anything else loses its (pore.wgsl, LOST), until M4 releases it.
        if (m._p0 > 0.0 && mats[min(to, arrayLength(&mats) - 1u)].lv > 0.0) { state[k].w = 0u; }
    }
    state[k].h = h;
}

// The laser (pixel-game-4#111): each spot is a ray's stop on loose matter as the game last sensed it, a few frames old,
// so the walk starts two cells short and goes along the ray to the first cell holding matter. The heat goes in by that
// cell's absorptance (its emissivity, Kirchhoff) as heat the hand-back shares over the cell's particles by capacity,
// tallied in out[15]; ground or the box's edge first, none. A cell takes only what brings it to the ceiling, t_hi; the
// rest is carried on along the ray into the matter beyond, as the ground's melt front carries it (jp-play laser.rs),
// so the heated column deepens with the energy a square metre and the guard clips only what is left at the walk's end
// (ground, the box's edge, BEAM_CARRY), put into the last cell given to, where its tally counts it. BEAM_REACH bounds
// the walk to the first cell and BEAM_CARRY the walk beyond it, both in half-cell steps.
const BEAM_AT: u32 = 76u;
const BEAM_MAX: u32 = 16u;
const BEAM_WORDS: u32 = 8u;
const BEAM_REACH: u32 = 12u;
const BEAM_CARRY: u32 = 192u;
@compute @workgroup_size(256)
fn beam(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= min(u32(tool[BEAM_AT]), BEAM_MAX)) { return; }
    let o = BEAM_AT + 4u + k * BEAM_WORDS;
    let u = vec2<f32>(tool[o + 2u], tool[o + 3u]);
    var x = vec2<f32>(tool[o], tool[o + 1u]) - 2.0 * P.h * u;
    var left = -1.0;  // heat units still to place; below zero until the first cell holding matter
    var last = 0xffffffffu;  // the last cell given to
    var seen = 0xffffffffu;
    for (var n = 0u; n < BEAM_REACH + BEAM_CARRY; n++) {
        if ((left < 0.0 && n >= BEAM_REACH) || left == 0.0) { return; }
        let g = floor((x - vec2<f32>(P.ox, P.oy)) / P.h);
        x += 0.5 * P.h * u;
        if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { break; }
        let c = u32(g.y) * P.nx + u32(g.x);
        if (solid[c] != 0u) { break; }
        if (c == seen) { continue; }
        seen = c;
        let a = cell(c);
        if (a.x <= 0.0) { continue; }
        if (left < 0.0) {
            left = round(tool[o + 4u] * a.w);
            atomicAdd(&out[15], i32(left));
        }
        // Its room to the ceiling less what other rays gave it first this tick: given whole, what is over taken back,
        // so two rays on one cell never overfill it.
        let room = max(floor((t_hi() - a.y) * a.x / heat_unit()), 0.0);
        let had = f32(atomicAdd(&cells[CS * c + 10u], i32(left)));
        let fit = clamp(room - had, 0.0, left);
        if (fit < left) { atomicSub(&cells[CS * c + 10u], i32(left - fit)); }
        left -= fit;
        last = c;
    }
    if (left > 0.0 && last != 0xffffffffu) { atomicAdd(&cells[CS * last + 10u], i32(left)); }
}

// Dissolving (ADR 0053), after the hand-back: a solute grain gives up salt to the solvent in its own cell and the four
// beside, at the shrinking-grain rate, m0 rate f^(1/3) (saturation - concentration) a second over the share of its
// faces wet, f the share of its salt left. Each cell's carrier takes it up to its own saturation; the counts are whole
// units, so the salt in grains plus the salt in the liquid is kept exactly. A grain used up leaves the solver, its heat
// handed to the liquid that took its last salt.
@compute @workgroup_size(256)
fn dissolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || parts[k].x.y < 0.0 || in_band(parts[k].x)) { return; }
    let m = mats[material(k)];
    let given = state[k].w;
    if (m.solvent == 0u || !(m.rate > 0.0) || given >= m.units) { return; }
    let c = cell_of(parts[k].x);
    let i = i32(c % P.nx);
    let j = i32(c / P.nx);
    var wet: array<u32, 5>;
    var n = 0u;
    var water = 0.0;
    var salt = 0.0;
    for (var f = 0u; f < 5u; f++) {
        let ni = i + select(select(0, 1, f == 2u), -1, f == 1u);
        let nj = j + select(select(0, 1, f == 4u), -1, f == 3u);
        if (ni < 0 || nj < 0 || ni >= i32(P.nx) || nj >= i32(P.ny)) { continue; }
        let b = u32(nj) * P.nx + u32(ni);
        let wu = atomicLoad(&cells[CS * b + 4u]);
        if (wu <= 0) { continue; }
        wet[n] = b;
        n += 1u;
        water += f32(wu);
        salt += f32(max(atomicLoad(&cells[CS * b + 5u]), 0));
    }
    if (n == 0u) { return; }
    let short = m.sat - salt / water;
    if (!(short > 0.0)) { return; }
    let left = m.units - given;
    let f = f32(left) / f32(m.units);
    let rate = m.rate * f32(m.units) * pow(f, 1.0 / 3.0) * short * tick_s() * min(f32(n), 4.0) / 4.0;
    let want = min(u32(clamp(floor(rate), 1.0, 16777216.0)), left);
    var got = 0u;
    var last = 0u;
    for (var e = 0u; e < 5u; e++) {
        if (e >= n || got >= want) { break; }
        let r = (u32(atomicLoad(&cells[CS * wet[e] + 6u])) & 0xffffffu) - 1u;
        if (r >= P.np) { continue; }
        let rm = mats[material(r)];
        if (rm.solute == 0u || parts[r].x.y < 0.0 || in_band(parts[r].x)) { continue; }
        // Up to its own saturation: what another grain took first this tick is seen, and what is over is given back.
        let full = u32(floor(water_left(r, rm) * rm.sat));
        let ask = want - got;
        let had = atomicAdd(&state[r].s, ask);
        let g = min(ask, select(0u, full - had, full > had));
        if (g < ask) { atomicSub(&state[r].s, ask - g); }
        if (g > 0u) {
            got += g;
            last = r + 1u;
        }
    }
    if (got == 0u) { return; }
    state[k].w = given + got;
    atomicAdd(&out[4], i32(got));
    if (given + got >= m.units) {
        atomicAdd(&state[last - 1u].q, i32(round(m.cap / m.c * state[k].h / heat_unit())));
        state[k].h = 0.0;
        parts[k].x.y = -1.0;
    }
}
