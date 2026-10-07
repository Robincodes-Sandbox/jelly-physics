// Heat (ADR 0045), once a tick after the substeps, on the matter grid. Each particle carries enthalpy in J/kg from
// 20 C in `state`, beside `parts`; temperature is h / c until phase change (stage 3). Gather sums each cell's heat
// capacity and heat in fixed point; conduct moves heat across the cell faces from the old temperatures, capped so no
// face overshoots; the hand-back gives every particle in a cell the cell's change of temperature.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
struct State { h: f32, w: u32 }
// Per material id: a particle's heat capacity J/K, specific heat J/kg K, conductivity W/m K, emissivity, spawn
// enthalpy J/kg. Slot 0 holds the tick's settings instead, read through the functions below.
struct Mat { cap: f32, c: f32, k: f32, eps: f32, h0: f32, _a: f32, _b: f32, _c: f32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
@group(0) @binding(4) var<storage, read_write> mats: array<Mat>;
// Per cell: capacity, heat, capacity times conductivity, capacity times emissivity, in fixed point.
@group(0) @binding(5) var<storage, read_write> cells: array<atomic<i32>>;
@group(0) @binding(6) var<storage, read_write> dtemp: array<f32>;
@group(0) @binding(7) var<storage, read_write> solid: array<u32>;
// The heat that left to the air this tick, in heat units.
@group(0) @binding(8) var<storage, read_write> out: array<atomic<i32>>;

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
const SIGMA: f32 = 5.670374e-8;
const KELVIN: f32 = 293.15;

fn cell_of(x: vec2<f32>) -> u32 {
    let g = clamp(floor((x - vec2<f32>(P.ox, P.oy)) / P.h), vec2<f32>(0.0), vec2<f32>(f32(P.nx) - 1.0, f32(P.ny) - 1.0));
    return u32(g.y) * P.nx + u32(g.x);
}

// Slot 0 is not a material: an id past the table reads the last row, and the table's rows all have c > 0.
fn material(k: u32) -> u32 { return clamp(parts[k].m & 0xffffu, 1u, arrayLength(&mats) - 1u); }

@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let m = mats[material(k)];
    let t = clamp(state[k].h / m.c, t_lo(), t_hi());
    let w = round(m.cap / cap_unit());
    let c = 4u * cell_of(parts[k].x);
    atomicAdd(&cells[c], i32(w));
    atomicAdd(&cells[c + 1u], i32(round(m.cap * t / heat_unit())));
    atomicAdd(&cells[c + 2u], i32(round(w * m.k / k_max())));
    atomicAdd(&cells[c + 3u], i32(round(w * m.eps)));
}

// Capacity J/K, temperature from 20 C, conductivity, emissivity of cell c; capacity zero where it holds nothing.
fn cell(c: u32) -> vec4<f32> {
    let w = atomicLoad(&cells[4u * c]);
    if (w <= 0) { return vec4<f32>(0.0); }
    let fw = f32(w);
    let cap = fw * cap_unit();
    let t = clamp(f32(atomicLoad(&cells[4u * c + 1u])) * heat_unit() / cap, t_lo(), t_hi());
    let k = max(f32(atomicLoad(&cells[4u * c + 2u])) / fw * k_max(), 1e-6);
    let e = clamp(f32(atomicLoad(&cells[4u * c + 3u])) / fw, 0.0, 1.0);
    return vec4<f32>(cap, t, k, e);
}

@compute @workgroup_size(256)
fn conduct(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.nx * P.ny) { return; }
    let a = cell(c);
    if (a.x <= 0.0) { dtemp[c] = 0.0; return; }
    let dt = tick_s();
    let i = c % P.nx;
    let j = c / P.nx;
    var dq = 0.0;
    var lost = 0.0;  // heat units
    for (var f = 0u; f < 4u; f++) {
        let di = select(select(0, 1, f == 1u), -1, f == 0u);
        let dj = select(select(0, 1, f == 3u), -1, f == 2u);
        let ni = i32(i) + di;
        let nj = i32(j) + dj;
        // The box's edge and the ground hold heat in: no flux.
        if (ni < 0 || nj < 0 || ni >= i32(P.nx) || nj >= i32(P.ny)) { continue; }
        let n = u32(nj) * P.nx + u32(ni);
        let b = cell(n);
        if (b.x > 0.0) {
            // Two half cells of conduction in series across a face h long and a pixel deep; at most a quarter of what
            // would equalise the pair, the same on both sides, so the pair's transfers cancel exactly.
            let g = min(P.s * 2.0 * (a.z * b.z) / (a.z + b.z), 0.25 * min(a.x, b.x) / dt);
            dq += g * (b.y - a.y) * dt;
        } else if (solid[n] == 0u) {
            // Open to the air: convection plus radiation, sigma (T^4 - Ta^4) = sigma (T^2 + Ta^2)(T + Ta)(T - Ta).
            let tk = a.y + KELVIN;
            let ta = air_t() + KELVIN;
            let hr = a.w * SIGMA * (tk * tk + ta * ta) * (tk + ta);
            // Rounded to whole heat units first, so the tally is exactly what the cell gives up.
            let g = min((air_h() + hr) * P.h * P.s, 0.25 * a.x / dt);
            let q = round(g * (air_t() - a.y) * dt / heat_unit());
            dq += q * heat_unit();
            lost -= q;
        }
    }
    dtemp[c] = dq / a.x;
    atomicAdd(&out[0], i32(lost));
}

@compute @workgroup_size(256)
fn hand_back(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let m = mats[material(k)];
    let h = state[k].h + m.c * dtemp[cell_of(parts[k].x)];
    state[k].h = clamp(h, m.c * t_lo(), m.c * t_hi());
}
