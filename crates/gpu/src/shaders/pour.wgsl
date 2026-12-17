// Matter into and out of the live view. The pour's candidates come from the CPU, spawned by its rule; each inside
// the grid and outside the ground takes a slot, as every spawn does on the CPU. Matter leaves as it does on the CPU,
// below the world's bottom edge and past the overhead band's ceiling (ADR 0078); and past the grid's sides and foot,
// which the solver cannot hold: piled into the clamped edge cells it would be crushed. Over the top edge it flies on
// in the band instead (g2p.wgsl's `fly`). The particle count lives here and is copied into Params.np.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
// Beside each particle, and the materials' heat as heat.wgsl reads them (ADR 0045): a poured particle takes its
// material's spawn enthalpy.
struct State { h: f32, w: u32, s: u32, q: i32 }
struct Mat {
    cap: f32, c: f32, k: f32, eps: f32, h0: f32, tm: f32, h_lo: f32, h_hi: f32,
    lo_to: u32, hi_to: u32, ratio: f32, d_lo: f32, d_hi: f32, boil: f32, lv: f32, _c: f32,
    _d: vec4<f32>, _e: vec4<f32>, _f: vec4<f32>,
}
// np, the candidates this tick, the slots there are, the saturation a poured pore grain spawns at (f32 bits, Live's
// `set_spawn_saturation`, pixel-game-4#153); then this tick's leavers, and the holes they leave below the new count and
// the particles above it that fill them, and the spawn temperature (`set_spawn_temperature`, pixel-game-4#198) as f32
// bits, C; the bits of NaN for each row's own.
struct Count {
    np: atomic<u32>, n: u32, cap: u32, _w: u32,
    gone: atomic<u32>, holes: atomic<u32>, movers: atomic<u32>, spawn_t: u32,
    depth: array<atomic<u32>, 64>,
    route: array<u32>,
}
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> count: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> cand: array<Part>;
@group(0) @binding(5) var<storage, read_write> live: Count;
// Holes at [0, cap), movers at [cap, 2 cap).
@group(0) @binding(6) var<storage, read_write> moves: array<u32>;
@group(0) @binding(7) var<storage, read_write> solid_px: array<u32>;
// This tick's eraser in metres (edit.rs `eraser`): the bounds x0 y0 x1 y1, empty when x1 <= x0; the count; then that
// many pairs of words (rectangle, edit). An edit is (vx, vy, 1, 0) for a kick that sets the velocity of
// the particles in it (ADR 0064). For an erase z is zero and w is zero or the material to remove.
@group(0) @binding(8) var<storage, read_write> erase: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> state: array<State>;
@group(0) @binding(10) var<storage, read_write> mats: array<Mat>;
// Per cell, the particles placed this tick, then those of them placed into a cell already full (four, as grid.wgsl
// counts occupancy): the volume the grid's b1 makes room for (ADR 0061). Cleared before the pour.
@group(0) @binding(11) var<storage, read_write> src: array<atomic<u32>>;

const NO_TEMP: u32 = 0x7fc00000u;
// A drawn shape's grain (shape.rs, ADR 0106) carries this in cu.y and its temperature in cu.x, NaN for the set one.
const DEPTH_MARK: f32 = 2.0e38;
const TRANSFER_MARK: f32 = 1.0e38;
const DEPARTED: u32 = 0xffffffffu;
const SHAPE_MARK: f32 = 3.0e38;
const AMBIENT_C: f32 = 20.0;

// The enthalpy a poured particle of m takes: its row's own, or that of the set temperature, the inverse of heat.wgsl's
// `temp` (which counts from 20 C): either side of the melting point on its form's line, at it mid-plateau; past the
// boiling point the vapour plateau's width is added, as `boiled` takes it off. Nothing is clamped to the row's form:
// the heat tick changes the phase of what lands past its limit.
fn spawn_h(m: Mat) -> f32 {
    if (live.spawn_t == NO_TEMP) { return m.h0; }
    return spawn_h_at(m, bitcast<f32>(live.spawn_t));
}

// The enthalpy at temperature `c`, C, as `spawn_h` takes the set one.
fn spawn_h_at(m: Mat, c: f32) -> f32 {
    let t = c - AMBIENT_C;
    if (t == m.tm) { return 0.5 * (m.h_lo + m.h_hi); }
    var u = t;
    if (m.lv > 0.0 && t > m.boil) { u = t + m.lv / m.c; }
    return select(m.h_hi, m.h_lo, u < m.tm) + (u - m.tm) * m.c;
}

@compute @workgroup_size(256)
fn pour(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= live.n) { return; }
    let p = cand[k];
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / P.h;
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { return; }
    // One placed in the ground or inside a rigid body would sit there at rest or be expelled across thin walls
    // (bug 25; moving vessels).
    // A reserved fragment already belonged to this pixel. If a moving body
    // overtakes it, resolve the overlap in the same pass as existing grains.
    let transfer = p.cu.y == TRANSFER_MARK;
    if (in_solid(p.x) && (!transfer || in_ground(p.x))) { return; }
    let i = atomicAdd(&live.np, 1u);
    if (i < live.cap) {
        let mat = mats[clamp(p.m & 0xffffu, 1u, arrayLength(&mats) - 1u)];
        // A pore grain (porosity in _f.y, its water's rho_w / rho_ref in _f.z) holds S x porosity x U units, as
        // pore.wgsl counts them, and their weight; the water is new, counted in the pore balance as held.
        let room = floor(mat._f.y * 8388608.0);
        let u = u32(min(floor(clamp(bitcast<f32>(live._w), 0.0, 1.0) * mat._f.y * 8388608.0), room));
        let wet = select(0u, 0x01000000u | u, u > 0u);
        var q = p;
        if (transfer) { q.cu.y = 0.0; }
        live.route[i] = 0u;
        if (p.cu.y == DEPTH_MARK) {
            q.cu.y = 0.0;
            if (wet == 0u) { live.route[i] = p.m & 63u; }
        }
        q.d += f32(u) / 8388608.0 * mat._f.z;
        parts[i] = q;
        let c = u32(g.y) * P.nx + u32(g.x);
        if (abs(p.cu.y) == SHAPE_MARK) {
            // Packed by its dilation, not poured into a full cell: no volume source, and at rest.
            parts[i].cu = vec2<f32>(0.0);
            parts[i].cv = vec2<f32>(0.0);
            // NaN by its bits: a shader may take x != x as false.
            let unset = (bitcast<u32>(p.cu.x) & 0x7f800000u) == 0x7f800000u;
            let h = select(spawn_h_at(mat, p.cu.x), spawn_h(mat), unset);
            state[i] = State(h, wet, 0u, 0);
            // Negative marks are queued matter displaced by fresh terrain.
            // Do not charge their destination for extra inlet volume.
            if (p.cu.y > 0.0) { atomicAdd(&src[c], 1u); }
            return;
        }
        state[i] = State(spawn_h(mat), wet, 0u, 0);
        if (atomicLoad(&count[c]) + atomicAdd(&src[c], 1u) >= 4u) { atomicAdd(&src[P.ncell + c], 1u); }
    }
}

// Claims past the last slot were not written: the count stops at the capacity.
@compute @workgroup_size(1)
fn commit() {
    atomicMin(&live.np, live.cap);
}

// Inside fixed ground OR any stamped rigid body (solid_px != 0): used by `pour` so the hose never spawns
// particles inside a rigid body's walls.
fn in_solid(p: vec2<f32>) -> bool {
    let px = i32(floor((p.x - P.ox) / P.s));
    let py = i32(floor((p.y - P.oy) / P.s));
    let w = 2 * i32(P.nx);
    if (px < 0 || py < 0 || px >= w || py >= 2 * i32(P.ny)) { return false; }
    return solid_px[u32(py * w + px)] != 0u;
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
// Fastest an impulse leaves a particle, m/s: the game's own cap (jp_play EJECT_MAX_M_S) with a little over.
const IMPULSE_VMAX: f32 = 8.0;

// Whether p is inside the bounds of the tick's edit rects; the rects themselves are tested past that.
fn in_edits(p: vec2<f32>) -> bool {
    let b = erase[0];
    return b.z > b.x && all(p >= b.xy) && all(p < b.zw);
}

fn edit_holds(i: u32, p: vec2<f32>) -> bool {
    let r = erase[2u + 2u * i];
    return all(p >= r.xy) && all(p < r.zw);
}

fn kick(i: u32) -> vec4<f32> {
    return erase[3u + 2u * i];
}

// In any erase rect (pixel-game-4#315: every rect holding a particle applies, not the first alone).
fn erased(p: Part, brush: bool) -> bool {
    if (!in_edits(p.x)) { return false; }
    let n = u32(erase[1].x);
    for (var i = 0u; i < ERASE_RECTS; i++) {
        if (i >= n) { break; }
        let e = kick(i);
        if (e.z != 0.0 || (e.w == 0.0) != brush) { continue; }
        if ((brush || u32(e.w) == (p.m & 0xffffu)) && edit_holds(i, p.x)) { return true; }
    }
    return false;
}

// ADR 0175. Pre-step selection uses the same packed removal as final departures.
// Erase overlapping strokes once. Filtered drains keep their end-of-step timing.
@compute @workgroup_size(256)
fn brush_count(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    if (erased(parts[k], true)) {
        live.route[k] = DEPARTED;
        atomicAdd(&live.gone, 1u);
    }
}

// Below y = 0, above the band's ceiling, or where grid_xy would clamp at the sides and foot; a position that is not a
// number is out too. Then the edits.
fn out(p: Part) -> bool {
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / P.h;
    let inside = g.x >= 1.5 && g.x <= f32(P.nx) - 2.5 && g.y >= 1.5;
    return !(p.x.y >= 0.0 && p.x.y <= P.ceil && inside) || in_ground(p.x) || erased(p, false);
}

// One-way flux out of the plane (ADR 0140). A fresh pour first delivers its
// full momentum. Require sustained support with little vertical motion for 1/12 to 1/6 second.
// Low six bits are its original material, then ten bits of contact and 16 of age.
fn spread(k: u32) -> bool {
    let route = live.route[k];
    if (route == 0u) { return false; }
    let p = parts[k];
    let m = route & 63u;
    let age = (route >> 16u) + 1u;
    // Do not drain old beds, transformed material or grains carrying other mass.
    if (age > cfg.b * 48u || m != (p.m & 0xffffu) || p.b != 0u ||
        state[k].w != 0u || state[k].s != 0u || state[k].q != 0) {
        live.route[k] = 0u;
        return false;
    }
    var contact = 0u;
    let g = vec2<i32>(floor((p.x - vec2<f32>(P.ox, P.oy)) / P.h));
    let slow = p.v.y * p.v.y + 0.125 * p.v.x * p.v.x < bitcast<f32>(cfg.a);
    if (slow && g.y >= 1 && g.y < i32(P.ny) && g.x >= 1 && g.x + 1 < i32(P.nx)) {
        let c = u32(g.y) * P.nx + u32(g.x);
        let wide = atomicLoad(&count[c-1u]) >= 2u || atomicLoad(&count[c+1u]) >= 2u;
        if (atomicLoad(&count[c]) >= 2u && ((wide && atomicLoad(&count[c - P.nx]) >= 2u) || in_solid(p.x - vec2<f32>(0.0, P.h)))) {
            contact = ((route >> 6u) & 1023u) + 1u;
        }
    }
    if (contact >= cfg.b + ((p.m >> 16u) & 255u) % cfg.b) {
        atomicAdd(&live.depth[m], 1u);
        return true;
    }
    live.route[k] = (age << 16u) | (contact << 6u) | m;
    return false;
}

@compute @workgroup_size(256)
fn leave_count(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    let p = parts[k].x;
    if (in_edits(p)) {
        // Every rect holding the particle applies, in the order they were queued (pixel-game-4#315): z is 1 for a
        // kick, which sets the velocity (what came before it is replaced, the cap with it); 2 for a mark alone; 3 for an impulse, a
        // change of velocity (the matter's share of a round's or a reaction's momentum) added to what it has, so two
        // reactions over one patch give it both. w is the scorch level (bits 24-27 of the material word), the highest
        // of them kept.
        let n = u32(erase[1].x);
        var v = parts[k].v;
        var kicked = false;
        var pushed = false;
        var lv = 0u;
        var compact_frac = 0.0;
        for (var i = 0u; i < ERASE_RECTS; i++) {
            if (i >= n) { break; }
            let e = kick(i);
            if (e.z == 0.0 || !edit_holds(i, p)) { continue; }
            if (e.z == 1.0) {
                v = e.xy;
                kicked = true;
                pushed = false;
            }
            if (e.z == 3.0) {
                v += e.xy;
                pushed = true;
            }
            if (e.z == 4.0) {
                compact_frac = max(compact_frac, clamp(e.x, 0.0, 1.0));
            }
            lv = max(lv, u32(e.w));
        }
        if (kicked) {
            parts[k].cu = vec2<f32>(0.0);
            parts[k].cv = vec2<f32>(0.0);
        }
        // Shock compaction (ADR 0102 hook): compresses compactable non-bean grains toward their dense limit.
        if (compact_frac > 0.0 && parts[k].b == 0u) {
            let mat = mats[clamp(parts[k].m & 0xffffu, 1u, arrayLength(&mats) - 1u)];
            if (mat._f.w < 0.0) {
                let target_ln_j = mat._f.w * compact_frac;
                let cur_ln_j = dilation(parts[k].r);
                if (target_ln_j < cur_ln_j) {
                    parts[k].r = grain_state(target_ln_j, travelling(parts[k].r));
                }
            }
        }
        // Bounded so no blow, nor any sum of them, leaves it past IMPULSE_VMAX.
        let s = length(v);
        parts[k].v = select(v, v * (IMPULSE_VMAX / s), pushed && s > IMPULSE_VMAX);
        if (lv != 0u) {
            let cur = (parts[k].m >> 24u) & 15u;
            parts[k].m = (parts[k].m & ~0x0f000000u) | (max(cur, min(lv, 15u)) << 24u);
        }
    }
    if (out(parts[k]) || spread(k)) {
        live.route[k] = DEPARTED;
        atomicAdd(&live.gone, 1u);
    }
}

// The particles stay packed below the new count: each leaver under it is a hole, and as many stayers sit at or
// above it. Which stayer fills which hole depends on the order threads land in; the live view is not a reference.
@compute @workgroup_size(256)
fn leave_pair(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    let np = atomicLoad(&live.np);
    if (k >= np) { return; }
    let gone = atomicLoad(&live.gone);
    if (gone == 0u) { return; }
    let m = np - gone;
    let o = live.route[k] == DEPARTED;
    if (k < m && o) { moves[atomicAdd(&live.holes, 1u)] = k; }
    if (k >= m && !o) { moves[live.cap + atomicAdd(&live.movers, 1u)] = k; }
    // A crossing can reuse the tail without going through pour.
    if (k >= m && o) { live.route[k] = 0u; }
}

@compute @workgroup_size(256)
fn leave_move(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.holes)) { return; }
    parts[moves[k]] = parts[moves[live.cap + k]];
    state[moves[k]] = state[moves[live.cap + k]];
    live.route[moves[k]] = live.route[moves[live.cap + k]];
}

@compute @workgroup_size(1)
fn leave_commit() {
    atomicSub(&live.np, atomicLoad(&live.gone));
    atomicStore(&live.gone, 0u);
    atomicStore(&live.holes, 0u);
    atomicStore(&live.movers, 0u);
}
