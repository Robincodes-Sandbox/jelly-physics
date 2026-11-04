// The air (ADR 0052), once a tick after heat: a grid of C by C matter cells over the box (cfg.nx by cfg.ny), Stam's
// stable fluids for the velocity, and the air's heat and species carried in fixed point by donor-cell fluxes, each
// face's flux computed alike from both sides so every quantity is conserved exactly. Species and heat arrive from the
// matter through `q`'s inbox (heat.wgsl), fuel vapour burns where the air is hot enough and has oxygen.
// The air's constants (air.rs `hdr`): its cell's heat capacity J/K, J per heat unit, the tick s, gravity, the
// confinement, the ignition point from 20 C, the burning share a second; per fuel unit burned the heat units and the
// oxygen, soot and water units; the hottest the air may be and the tool's hottest, from 20 C; the speed cap; the
// ambient oxygen units; the ambient air from 20 C; matter cells a side; the coldest from 20 C.
struct Hdr {
    tool_hi: f32, cap: f32, hu: f32, dt: f32, g: f32, conf: f32, ignite: f32, burn: f32,
    heat_per: f32, o2_per: f32, soot_per: f32, water_per: f32, t_max: f32, vmax: f32, o2_amb: f32, air_t: f32,
    c: f32, t_lo: f32, kappa: f32, glow: f32,
}
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
// Velocity m/s at cell centres: copy 0 then copy 1.
@group(0) @binding(3) var<storage, read_write> vel: array<vec2<f32>>;
// Pressure (two copies), divergence, curl.
@group(0) @binding(4) var<storage, read_write> scal: array<f32>;
// Per quantity, per cell: copy 0, copy 1, then the inbox heat.wgsl adds to (see `qi`); then the tick's tallies (`tl`).
@group(0) @binding(5) var<storage, read_write> q: array<atomic<i32>>;
@group(0) @binding(6) var<storage, read_write> blk: array<u32>;
@group(0) @binding(7) var<storage, read_write> hdr: Hdr;
// The heat tool's block (heat.wgsl): centre x, y m, radius m, K this tick at the centre; zero when not in use. Then
// the fire brush's four words, the puffs' count at word 8 and the puffs from PUFF_AT (heat.rs `puff`).
@group(0) @binding(8) var<storage, read_write> tool: array<f32>;

// The quantities, each zero in the ambient air so that air flowing in brings none and a velocity not quite free of
// divergence moves none about: heat in heat.wgsl's units from the ambient, then masses in units: fuel vapour, the
// oxygen used (short of the ambient's), soot, steam; then the fuel burned this tick, not carried.
const NQ: u32 = 6u;
const CARRIED: u32 = 5u;
const HEAT: u32 = 0u;
const FUEL: u32 = 1u;
const O2: u32 = 2u;
const SOOT: u32 = 3u;
const STEAM: u32 = 4u;
const BURN: u32 = 5u;
// Matter cells a side of an air cell, at most.
const MAXC: u32 = 4u;
// The share of a cell's content one face may pass in one advection substep, and those substeps a tick.
const COURANT: f32 = 0.25;
const QSTEPS: u32 = 4u;

// The puffs (#166): at most PUFF_MAX a tick, PUFF_WORDS each: centre x, y m, radius m, soot units, heat units.
const PUFF_MAX: u32 = 8u;
const PUFF_AT: u32 = 12u;
const PUFF_WORDS: u32 = 8u;
// A puff's cloud is at least this many cells in radius, so its share sums near the disc's integral.
const PUFF_MIN_CELLS: f32 = 1.5;

// The tick's tallies after the three copies, zeroed by `cover`: what left through the open sides and top of each
// carried quantity, the heat the guard took, the fuel burned, the heat the tool put in, the heat the soot radiated
// out of the box, the soot the puffs put in. Fewer words than a copy holds, so heat.wgsl and the view still find the grid's size from the
// buffer's length.
const TAIL: u32 = 10u;
const T_CLAMPED: u32 = 5u;
const T_BURNED: u32 = 6u;
const T_TOOL: u32 = 7u;
const T_RADIATED: u32 = 8u;
const T_PUFF: u32 = 9u;
const KELVIN: f32 = 293.15;

fn na() -> u32 { return cfg.nx * cfg.ny; }
fn tl(s: u32) -> u32 { return 3u * NQ * na() + s; }
fn qi(copy: u32, s: u32, c: u32) -> u32 { return (copy * NQ + s) * na() + c; }
fn ld(copy: u32, s: u32, c: u32) -> i32 { return atomicLoad(&q[qi(copy, s, c)]); }
fn st(copy: u32, s: u32, c: u32, v: i32) { atomicStore(&q[qi(copy, s, c)], v); }
fn inside(i: i32, j: i32) -> bool { return i >= 0 && j >= 0 && i < i32(cfg.nx) && j < i32(cfg.ny); }
fn at(i: i32, j: i32) -> u32 { return u32(j) * cfg.nx + u32(i); }
// The air's temperature from 20 C by its heat.
fn temp(c: u32) -> f32 { return clamp(hdr.air_t + f32(ld(0u, HEAT, c)) * hdr.hu / hdr.cap, hdr.t_lo, hdr.t_max); }

// Each tick first: which cells matter blocks, all of their matter cells, so that any air beside matter (where
// heat.wgsl puts vapour) is in an open cell.
@compute @workgroup_size(256)
fn cover(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    if (c == 0u) {
        for (var s = 0u; s < TAIL; s++) { atomicStore(&q[tl(s)], 0); }
    }
    let k = u32(hdr.c);
    let i = c % cfg.nx;
    let j = c / cfg.nx;
    var full = 0u;
    var seen = 0u;
    for (var b = 0u; b < MAXC; b++) {
        for (var a = 0u; a < MAXC; a++) {
            let mi = i * k + a;
            let mj = j * k + b;
            if (a < k && b < k && mi < P.nx && mj < P.ny) {
                seen += 1u;
                if (kind[mj * P.nx + mi] != AIR) { full += 1u; }
            }
        }
    }
    blk[c] = select(0u, 1u, full >= max(seen, 1u));
}

// Then the inbox taken in, and the heat tool warming the open air as it warms matter.
@compute @workgroup_size(256)
fn absorb(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let i = c % cfg.nx;
    let j = c / cfg.nx;
    for (var s = 0u; s < CARRIED; s++) {
        let got = atomicExchange(&q[qi(2u, s, c)], 0);
        st(0u, s, c, ld(0u, s, c) + got);
    }
    if (tool[3] != 0.0 && blk[c] == 0u) {
        let hc = hdr.c * P.h;
        let x = vec2<f32>(P.ox, P.oy) + (vec2<f32>(f32(i), f32(j)) + 0.5) * hc;
        let d = length(x - vec2<f32>(tool[0], tool[1])) / tool[2];
        if (d < 1.0) {
            let w = (1.0 - d * d) * (1.0 - d * d);
            let t = temp(c);
            // In the air the tool is what it stands for, a flame's gas or a cold plate's chill: half way to its
            // hottest or coldest at the centre each tick.
            let t1 = mix(t, select(hdr.t_lo, hdr.tool_hi, tool[3] > 0.0), 0.5 * w);
            let dq = i32(round((t1 - t) * hdr.cap / hdr.hu));
            st(0u, HEAT, c, ld(0u, HEAT, c) + dq);
            atomicAdd(&q[tl(T_TOOL)], dq);
        }
    }
    // Puffs: soot and heat shared by (1 - d²)², whose sum over a disc of R cells is pi R² / 3; a blocked cell takes
    // none, and what went in is tallied (the heat with the tool's).
    let np = min(u32(tool[8]), PUFF_MAX);
    if (np > 0u && blk[c] == 0u) {
        let hc = hdr.c * P.h;
        let x = vec2<f32>(P.ox, P.oy) + (vec2<f32>(f32(i), f32(j)) + 0.5) * hc;
        for (var k = 0u; k < PUFF_MAX && k < np; k++) {
            let o = PUFF_AT + k * PUFF_WORDS;
            let rc = max(tool[o + 2u] / hc, PUFF_MIN_CELLS);
            let d = length(x - vec2<f32>(tool[o], tool[o + 1u])) / (rc * hc);
            if (d < 1.0) {
                let w = (1.0 - d * d) * (1.0 - d * d) * 3.0 / (3.14159265 * rc * rc);
                let ds = i32(round(tool[o + 3u] * w));
                let dh = i32(round(tool[o + 4u] * w));
                st(0u, SOOT, c, ld(0u, SOOT, c) + ds);
                st(0u, HEAT, c, ld(0u, HEAT, c) + dh);
                atomicAdd(&q[tl(T_PUFF)], ds);
                atomicAdd(&q[tl(T_TOOL)], dh);
            }
        }
    }
}

// Velocity of copy `copy` at (i, j): blocked cells are still; past the box's sides and top the air flows on as it
// does at the edge, below the floor it is still.
fn vat(copy: u32, i: i32, j: i32, ci: i32, cj: i32) -> vec2<f32> {
    if (!inside(i, j)) {
        if (j < 0) { return vec2<f32>(0.0); }
        return vel[copy * na() + at(ci, cj)];
    }
    let n = at(i, j);
    if (blk[n] != 0u) { return vec2<f32>(0.0); }
    return vel[copy * na() + n];
}

@compute @workgroup_size(256)
fn curl(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let dv = vat(0u, i + 1, j, i, j).y - vat(0u, i - 1, j, i, j).y;
    let du = vat(0u, i, j + 1, i, j).x - vat(0u, i, j - 1, i, j).x;
    scal[3u * na() + c] = (dv - du) / (2.0 * hc);
}

fn curl_at(i: i32, j: i32, ci: i32, cj: i32) -> f32 {
    if (!inside(i, j)) { return scal[3u * na() + at(ci, cj)]; }
    return scal[3u * na() + at(i, j)];
}

// Buoyancy, g (1 - T0 / T) up, and vorticity confinement, eps h (N x w) with N the unit gradient of |w|.
@compute @workgroup_size(256)
fn force(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    if (blk[c] != 0u) { vel[c] = vec2<f32>(0.0); return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let tk = temp(c) + 293.15;
    let t0 = hdr.air_t + 293.15;
    var f = vec2<f32>(0.0, hdr.g * (1.0 - t0 / tk));
    let w = curl_at(i, j, i, j);
    let gx = abs(curl_at(i + 1, j, i, j)) - abs(curl_at(i - 1, j, i, j));
    let gy = abs(curl_at(i, j + 1, i, j)) - abs(curl_at(i, j - 1, i, j));
    let gl = length(vec2<f32>(gx, gy));
    if (gl > 1e-12) {
        let n = vec2<f32>(gx, gy) / gl;
        f += hdr.conf * hc * vec2<f32>(n.y * w, -n.x * w);
    }
    vel[c] += f * hdr.dt;
}

fn clamp_speed(v: vec2<f32>) -> vec2<f32> {
    let l = length(v);
    if (!(l <= hdr.vmax)) { return select(vec2<f32>(0.0), v * (hdr.vmax / l), l > 0.0 && l < 1e30); }
    return v;
}

// Semi-Lagrangian: copy 1 is copy 0 traced back a tick, bilinear between centres.
@compute @workgroup_size(256)
fn advect(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    if (blk[c] != 0u) { vel[na() + c] = vec2<f32>(0.0); return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let back = vec2<f32>(f32(i), f32(j)) - vel[c] * hdr.dt / hc;
    let p = clamp(back, vec2<f32>(0.0), vec2<f32>(f32(cfg.nx) - 1.001, f32(cfg.ny) - 1.001));
    let b = vec2<i32>(floor(p));
    let f = p - vec2<f32>(b);
    let v0 = mix(vat(0u, b.x, b.y, i, j), vat(0u, b.x + 1, b.y, i, j), f.x);
    let v1 = mix(vat(0u, b.x, b.y + 1, i, j), vat(0u, b.x + 1, b.y + 1, i, j), f.x);
    vel[na() + c] = clamp_speed(mix(v0, v1, f.y));
}

@compute @workgroup_size(256)
fn divergence(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let du = vat(1u, i + 1, j, i, j).x - vat(1u, i - 1, j, i, j).x;
    let dv = vat(1u, i, j + 1, i, j).y - vat(1u, i, j - 1, i, j).y;
    scal[2u * na() + c] = select((du + dv) / (2.0 * hc), 0.0, blk[c] != 0u);
}

// Pressure of copy cfg.b at (i, j) seen from (ci, cj): zero past the open sides and top, the cell's own below the
// floor and in blocked cells (no flow through them).
fn pat(copy: u32, i: i32, j: i32, ci: i32, cj: i32) -> f32 {
    let own = scal[copy * na() + at(ci, cj)];
    if (!inside(i, j)) { return select(0.0, own, j < 0); }
    let n = at(i, j);
    return select(scal[copy * na() + n], own, blk[n] != 0u);
}

// One Jacobi sweep from pressure copy cfg.b into the other; the count is fixed and even.
@compute @workgroup_size(256)
fn jacobi(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let s = cfg.b;
    let sum = pat(s, i + 1, j, i, j) + pat(s, i - 1, j, i, j) + pat(s, i, j + 1, i, j) + pat(s, i, j - 1, i, j);
    scal[(1u - s) * na() + c] = select((sum - hc * hc * scal[2u * na() + c]) * 0.25, 0.0, blk[c] != 0u);
}

// Copy 0 is copy 1 less the pressure's gradient: free of divergence as far as the sweeps went.
@compute @workgroup_size(256)
fn project(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    if (blk[c] != 0u) { vel[c] = vec2<f32>(0.0); return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let hc = hdr.c * P.h;
    let g = vec2<f32>(pat(0u, i + 1, j, i, j) - pat(0u, i - 1, j, i, j), pat(0u, i, j + 1, i, j) - pat(0u, i, j - 1, i, j));
    vel[c] = clamp_speed(vel[na() + c] - g / (2.0 * hc));
}

// The face between (i, j) and its neighbour by (di, dj): the Courant number out of (i, j), signed, the same seen from
// either side; zero where either side is blocked or below the floor.
fn face(i: i32, j: i32, di: i32, dj: i32) -> f32 {
    let ni = i + di;
    let nj = j + dj;
    let c = at(i, j);
    if (blk[c] != 0u || nj < 0) { return 0.0; }
    var u = vel[c];
    if (inside(ni, nj)) {
        let n = at(ni, nj);
        if (blk[n] != 0u) { return 0.0; }
        u = 0.5 * (u + vel[n]);
    }
    let along = u.x * f32(di) + u.y * f32(dj);
    return clamp(along * hdr.dt / (f32(QSTEPS) * hdr.c * P.h), -COURANT, COURANT);
}

// The amount that crosses a face out of a cell holding `a` into one holding `b` at Courant number `k` (negative
// means inward): taken from the donor, rounded down, so both sides agree to the unit.
fn flux(a: i32, b: i32, k: f32) -> i32 {
    if (k >= 0.0) { return i32(floor(f32(a) * k)); }
    return -i32(floor(f32(b) * -k));
}

// Where a blocked cell's content goes: its first open neighbour of above, left, right, below; NONE without one.
fn drain(i: i32, j: i32) -> u32 {
    for (var f = 0u; f < 4u; f++) {
        let ni = i + select(select(0, 1, f == 2u), -1, f == 1u);
        let nj = j + select(select(0, -1, f == 3u), 1, f == 0u);
        if (inside(ni, nj) && blk[at(ni, nj)] == 0u) { return at(ni, nj); }
    }
    return NONE;
}

// One substep of the carried quantities from copy cfg.a into copy cfg.b. Past the sides and top the air outside is
// the ambient, holding none; what blocked cells held moves to their drains.
@compute @workgroup_size(256)
fn carry(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let i = i32(c % cfg.nx);
    let j = i32(c / cfg.nx);
    let src = cfg.a;
    var k: array<f32, 4>;
    var n: array<i32, 4>;
    for (var f = 0u; f < 4u; f++) {
        let di = select(select(0, 1, f == 1u), -1, f == 0u);
        let dj = select(select(0, 1, f == 3u), -1, f == 2u);
        k[f] = face(i, j, di, dj);
        n[f] = select(-1, i32(at(i + di, j + dj)), inside(i + di, j + dj));
    }
    // A blocked cell empties into its drain; an open one takes in what drains to it.
    let gone = blk[c] != 0u && drain(i, j) != NONE;
    var fed: array<bool, 4>;
    for (var f = 0u; f < 4u; f++) {
        fed[f] = n[f] >= 0 && blk[u32(max(n[f], 0))] != 0u && drain(i32(u32(n[f]) % cfg.nx), i32(u32(n[f]) / cfg.nx)) == c;
    }
    for (var s = 0u; s < CARRIED; s++) {
        let a = ld(src, s, c);
        var out = select(0, a, gone);
        for (var f = 0u; f < 4u; f++) {
            let b = select(0, ld(src, s, u32(max(n[f], 0))), n[f] >= 0);
            let fl = flux(a, b, k[f]);
            out += fl;
            if (n[f] < 0 && fl > 0) { atomicAdd(&q[tl(s)], fl); }
            if (fed[f]) { out -= b; }
        }
        st(cfg.b, s, c, a - out);
    }
}

// Fuel vapour burns where the air is past the ignition point: mixing-limited at `burn` a second, never more than the
// oxygen allows; the heat goes into the air (less the share radiated away), soot and water into theirs. Then the
// guard on every cell, since heat carried in can pass it as well as heat made; what it takes is tallied.
@compute @workgroup_size(256)
fn combust(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= na()) { return; }
    let fuel = ld(0u, FUEL, c);
    let used = ld(0u, O2, c);
    let o2 = i32(hdr.o2_amb) - used;
    var b = 0;
    if (fuel > 0 && o2 > 0 && temp(c) > hdr.ignite) {
        let rate = max(i32(floor(f32(fuel) * clamp(hdr.burn * hdr.dt, 0.0, 1.0))), 1);
        b = min(min(fuel, rate), i32(floor(f32(o2) / hdr.o2_per)));
    }
    st(0u, BURN, c, b);
    var heat = ld(0u, HEAT, c);
    if (b > 0) {
        let fb = f32(b);
        st(0u, FUEL, c, fuel - b);
        st(0u, O2, c, used + i32(round(fb * hdr.o2_per)));
        st(0u, SOOT, c, ld(0u, SOOT, c) + i32(round(fb * hdr.soot_per)));
        st(0u, STEAM, c, ld(0u, STEAM, c) + i32(round(fb * hdr.water_per)));
        heat += i32(round(fb * hdr.heat_per));
        atomicAdd(&q[tl(T_BURNED)], b);
    }
    // The soot glows (ADR 0054): kappa = 1862 fv T per m, and the cell gives off through the box's two faces, a pixel
    // apart, (1 - exp(-2 kappa s)) sigma (T^4 - Ta^4) each: 4 kappa sigma (T^4 - Ta^4) a unit volume while thin. In
    // whole heat units, never more than a quarter of what it holds above the ambient in one tick.
    let soot = ld(0u, SOOT, c);
    if (soot > 0 && heat > 0) {
        let tk = clamp(hdr.air_t + f32(heat) * hdr.hu / hdr.cap, hdr.t_lo, hdr.t_max) + KELVIN;
        let ta = hdr.air_t + KELVIN;
        let eps = 1.0 - exp(-2.0 * hdr.kappa * f32(soot) * tk * P.s);
        let r = i32(min(round(hdr.glow * eps * (tk * tk + ta * ta) * (tk + ta) * (tk - ta)), floor(0.25 * f32(heat))));
        heat -= r;
        atomicAdd(&q[tl(T_RADIATED)], r);
    }
    let top = i32(floor((hdr.t_max - hdr.air_t) * hdr.cap / hdr.hu));
    if (heat > top) {
        atomicAdd(&q[tl(T_CLAMPED)], heat - top);
        heat = top;
    }
    st(0u, HEAT, c, heat);
}
