// Matter into and out of the live view. The pour's candidates come from the CPU, spawned by its rule; each inside
// the grid and outside the ground takes a slot, as every spawn does on the CPU. Matter leaves as it does on the CPU, below the world's bottom edge, and also past
// the grid's, which the solver cannot hold: piled into the clamped edge cells it would be crushed. The particle
// count lives here and is copied into Params.np.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
// Beside each particle, and the materials' heat as heat.wgsl reads them (ADR 0045): a poured particle takes its
// material's spawn enthalpy.
struct State { h: f32, w: u32, s: u32, q: i32 }
struct Mat {
    cap: f32, c: f32, k: f32, eps: f32, h0: f32, tm: f32, h_lo: f32, h_hi: f32,
    lo_to: u32, hi_to: u32, ratio: f32, d_lo: f32, d_hi: f32, _a: f32, _b: f32, _c: f32,
    _d: vec4<f32>, _e: vec4<f32>,
}
// np, the candidates this tick, the slots there are, a spare word; then this tick's leavers, and
// the holes they leave below the new count and the particles above it that fill them; then per eraser rectangle the
// mass an impulse is shared over, in MASS_FX of a reference particle (ADR 0066), summed and cleared each tick.
struct Count {
    np: atomic<u32>, n: u32, cap: u32, _w: u32,
    gone: atomic<u32>, holes: atomic<u32>, movers: atomic<u32>, _p: u32,
    mass: array<atomic<u32>, ERASE_RECTS>,
}
// Fixed point for the mass sums: a particle's (1 + d) to a 1024th, and four million particles before a sum overflows.
const MASS_FX: f32 = 1024.0;
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> count: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> cand: array<Part>;
@group(0) @binding(5) var<storage, read_write> live: Count;
// Holes at [0, cap), movers at [cap, 2 cap).
@group(0) @binding(6) var<storage, read_write> moves: array<u32>;
@group(0) @binding(7) var<storage, read_write> solid_px: array<u32>;
// This tick's eraser in metres (edit.rs `eraser`): the bounds x0 y0 x1 y1, empty when x1 <= x0; the count; then that
// many rectangles; then from 2 + ERASE_RECTS a word per rectangle, (vx, vy, 1, 0) for a kick that sets the velocity of
// the particles in it (ADR 0064), (px, py, 2, 0) for an impulse, momentum over rho_ref s^3, shared over their mass
// (ADR 0066), zero for an erase.
@group(0) @binding(8) var<storage, read_write> erase: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> state: array<State>;
@group(0) @binding(10) var<storage, read_write> mats: array<Mat>;
// Per cell, the particles placed this tick, then those of them placed into a cell already full (four, as grid.wgsl
// counts occupancy): the volume the grid's b1 makes room for (ADR 0061). Cleared before the pour.
@group(0) @binding(11) var<storage, read_write> src: array<atomic<u32>>;

@compute @workgroup_size(256)
fn pour(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= live.n) { return; }
    let p = cand[k];
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / P.h;
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { return; }
    // One placed in the ground would sit there at rest through the tick's substeps until the leavers take it, its
    // weight on the faces inside the solid pulling the FLIP increment of the matter beside it (bug 25).
    if (in_ground(p.x)) { return; }
    let i = atomicAdd(&live.np, 1u);
    if (i < live.cap) {
        parts[i] = p;
        state[i] = State(mats[clamp(p.m & 0xffffu, 1u, arrayLength(&mats) - 1u)].h0, 0u, 0u, 0);
        let c = u32(g.y) * P.nx + u32(g.x);
        if (atomicLoad(&count[c]) + atomicAdd(&src[c], 1u) >= 4u) { atomicAdd(&src[P.ncell + c], 1u); }
    }
}

// Claims past the last slot were not written: the count stops at the capacity.
@compute @workgroup_size(1)
fn commit() {
    atomicMin(&live.np, live.cap);
}

// Inside ground drawn over it since: the particle is taken out, as the CPU's erase takes matter out. A body's pixels
// (slot + 2, ADR 0041) push their particles out instead.
fn in_ground(p: vec2<f32>) -> bool {
    let px = i32(floor((p.x - P.ox) / P.s));
    let py = i32(floor((p.y - P.oy) / P.s));
    let w = 2 * i32(P.nx);
    if (px < 0 || py < 0 || px >= w || py >= 2 * i32(P.ny)) { return false; }
    return solid_px[u32(py * w + px)] == 1u;
}

const ERASE_RECTS: u32 = 1024u;

// The rectangle holding p, or ERASE_RECTS for none.
fn edit_at(p: vec2<f32>) -> u32 {
    let b = erase[0];
    if (!(b.z > b.x && all(p >= b.xy) && all(p < b.zw))) { return ERASE_RECTS; }
    let n = u32(erase[1].x);
    for (var i = 0u; i < ERASE_RECTS; i++) {
        if (i >= n) { break; }
        let r = erase[2u + i];
        if (all(p >= r.xy) && all(p < r.zw)) { return i; }
    }
    return ERASE_RECTS;
}

fn kick(i: u32) -> vec4<f32> {
    return erase[2u + ERASE_RECTS + i];
}

fn erased(p: vec2<f32>) -> bool {
    let i = edit_at(p);
    return i < ERASE_RECTS && kick(i).z == 0.0;
}

// Below y = 0, or where grid_xy would clamp; a position that is not a number is out too. Then the edits.
fn out(p: Part) -> bool {
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / P.h;
    let lo = vec2<f32>(1.5);
    let hi = vec2<f32>(f32(P.nx) - 2.5, f32(P.ny) - 2.5);
    return !(p.x.y >= 0.0 && all(g >= lo) && all(g <= hi)) || in_ground(p.x) || erased(p.x);
}

// The mass in each impulse's rectangle, in reference particles, before any of it moves.
@compute @workgroup_size(256)
fn impulse_sum(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    let i = edit_at(parts[k].x);
    if (i < ERASE_RECTS && kick(i).z == 2.0) {
        atomicAdd(&live.mass[i], u32(round(max(1.0 + parts[k].d, 0.0) * MASS_FX)));
    }
}

@compute @workgroup_size(256)
fn leave_count(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    let i = edit_at(parts[k].x);
    if (i < ERASE_RECTS && kick(i).z == 1.0) {
        parts[k].v = kick(i).xy;
        parts[k].cu = vec2<f32>(0.0);
        parts[k].cv = vec2<f32>(0.0);
    }
    if (i < ERASE_RECTS && kick(i).z == 2.0) {
        let n = f32(atomicLoad(&live.mass[i])) / MASS_FX;
        if (n > 0.0) { parts[k].v += kick(i).xy / n; }
    }
    if (out(parts[k])) { atomicAdd(&live.gone, 1u); }
}

// The particles stay packed below the new count: each leaver under it is a hole, and as many stayers sit at or
// above it. Which stayer fills which hole depends on the order threads land in; the live view is not a reference.
@compute @workgroup_size(256)
fn leave_pair(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    let np = atomicLoad(&live.np);
    if (k >= np) { return; }
    let m = np - atomicLoad(&live.gone);
    let o = out(parts[k]);
    if (k < m && o) { moves[atomicAdd(&live.holes, 1u)] = k; }
    if (k >= m && !o) { moves[live.cap + atomicAdd(&live.movers, 1u)] = k; }
}

@compute @workgroup_size(256)
fn leave_move(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.holes)) { return; }
    parts[moves[k]] = parts[moves[live.cap + k]];
    state[moves[k]] = state[moves[live.cap + k]];
}

@compute @workgroup_size(1)
fn leave_commit() {
    atomicSub(&live.np, atomicLoad(&live.gone));
    atomicStore(&live.gone, 0u);
    atomicStore(&live.holes, 0u);
    atomicStore(&live.movers, 0u);
    for (var i = 0u; i < ERASE_RECTS; i++) {
        atomicStore(&live.mass[i], 0u);
    }
}
