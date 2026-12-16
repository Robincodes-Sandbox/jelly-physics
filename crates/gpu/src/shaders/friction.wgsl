// Frictional yield for grains (ADR 0038), jp-matter's granular.rs on the GPU: after the projection, bounded stress
// rows that stop the grains' shear up to the Mohr-Coulomb limit. The normal deviatoric stress s at cell centres, the
// shear tau at corners, each a row over four faces; projected Gauss-Seidel in four colours (cell rows with i + j
// even, odd, then corner rows the same), no two rows of a colour sharing a face. Warm started from the last substep's
// impulses (ADR 0025). The limit takes the effective stress: the pore water's pressure comes off the projection's,
// and the grains' weight above counts buoyant where they are under water.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> count: array<u32>;
@group(0) @binding(4) var<storage, read_write> kind: array<u32>;
@group(0) @binding(5) var<storage, read_write> cell: array<i32>;
@group(0) @binding(6) var<storage, read_write> vel: array<f32>;
@group(0) @binding(7) var<storage, read_write> phi: array<f32>;
// Per cell, fixed point: [grain mass | grain mass sin(phi) | grain mass cohesion], masses relative to the reference's
// pixel; cohesion at CFX. Then the pore cells (pixel-game-4#160, g2p.wgsl `slip`): one over the least permeability of
// the cell's grains, 1/m2, as f32 bits, where grains are over half its mass and liquid is in it, else 0. The finest
// grains set the flow. A dry grain cell keeps 0, so grains among grains slip as before. Then the jam's exponent per
// cell (`jam`), f32 bits, 0 where it does not act; `column` leaves its support flag there for `jam`.
@group(0) @binding(8) var<storage, read_write> gsum: array<atomic<i32>>;
// [weight above each cell's bottom, grains buoyant | pore pressure at its bottom | cell row bound | corner row bound |
// per face 1 / density where the stress may move it, else 0 | per cell the law (sin phi, c cos phi, effective
// projected pressure, weight above its centre) | per corner the law (the same four, then the wall's vertical share) |
// per cell the mass per area of the bodies standing in it, kg/m2, written by the host (ground.rs, `body_load`, ADR
// 0119) | per cell 1 where `column` carries a body's weight through it, else 0 (lock.wgsl) | the bodies (grip_layout.wgsl) |
// per cell added cohesion from roots, Pa].
@group(0) @binding(9) var<storage, read_write> fr: array<f32>;
// [cell row impulses | corner row impulses | their substep | per-cell isotropic correction].
@group(0) @binding(10) var<storage, read_write> acc: array<f32>;
// Per material id two: (signed dry density ratio, sin(phi), cohesion Pa, permeability m2), slot 0's w the reference density, kg/m3;
// then its compression line (ADR 0102, jp-materials `Line`): (b, 1/sigma_c 1/Pa, least J, 1 + e0), b 0 for none.
// The last slot is the jam (`jam`): (0, rate 1/s, stress Pa, speed m/s), its x 0 so that no id reads it as a grain.
@group(0) @binding(11) var<storage, read_write> mats: array<vec4<f32>>;

const CFX: f32 = 256.0;
// A corner whose wall share is this has no wall: its bound is the material's yield, not a contact.
const NO_WALL: f32 = -1.0;

fn nn() -> u32 { return (P.nx + 1u) * (P.ny + 1u); }
// Pressure correction accumulated inside the friction solve, in the same impulse units as the stress rows.
fn pressure_slot(c: u32) -> u32 { return P.ncell + nn() + 1u + c; }
fn law_at() -> u32 { return 3u * P.ncell + nn() + nu() + nv(); }
fn load_at() -> u32 { return law_at() + 4u * P.ncell + 5u * nn(); }
fn cell_law(c: u32) -> vec4<f32> { let o = law_at() + 4u * c; return vec4<f32>(fr[o], fr[o + 1u], fr[o + 2u], fr[o + 3u]); }
fn corner_law(k: u32) -> vec4<f32> { let o = law_at() + 4u * P.ncell + 5u * k; return vec4<f32>(fr[o], fr[o + 1u], fr[o + 2u], fr[o + 3u]); }
fn corner_wall(k: u32) -> f32 { return fr[law_at() + 4u * P.ncell + 5u * k + 4u]; }
fn put_law(o: u32, l: vec4<f32>) { fr[o] = l.x; fr[o + 1u] = l.y; fr[o + 2u] = l.z; fr[o + 3u] = l.w; }
// The effective mean stress is solved jointly with friction (ADR0097). Column weight is only a warm-start predictor.
fn mean_stress(l: vec4<f32>) -> f32 { return max(l.z, 0.0); }
// Existing conservative passive estimate for the initial warm start; the sweeps use their solved mean pressure.
fn law_cap(l: vec4<f32>) -> f32 { return max(l.x * l.z, l.x * l.w / max(1.0 - l.x, 0.05)) + l.y; }
fn rho_ref() -> f32 { return mats[0].w; }
fn in_grid(i: i32, j: i32) -> bool { return i >= 0 && j >= 0 && i < i32(P.nx) && j < i32(P.ny); }
fn kind_at(i: i32, j: i32) -> u32 {
    if (!in_grid(i, j)) { return AIR; }
    return kind[u32(j) * P.nx + u32(i)];
}
// Density of a cell from its particles, mass over volume, kg/m3; 0 with none. Compacted grains' deficit (ADR 0102) is
// the cell buffer's fourth plane (mix.wgsl `mixed`).
fn rho(c: u32) -> f32 {
    let n = count[c];
    if (n == 0u) { return 0.0; }
    let r = rho_ref() * (1.0 + f32(cell[c]) / (f32(n) * FX));
    let dv = f32(cell[3u * P.ncell + c]) / FX;
    return select(r, r * f32(n) / max(f32(n) - dv, 0.01), dv != 0.0);
}
// The density a cell weighs at in the column (grid.rs `heft`): with compacted grains, its mass over the larger of
// their volume and the lesser of their loose volume and the cell's four pixels.
fn heft(c: u32) -> f32 {
    let n = f32(count[c]);
    let dv = f32(cell[3u * P.ncell + c]) / FX;
    if (dv == 0.0 || n == 0.0) { return rho(c); }
    return rho_ref() * (n + f32(cell[c]) / FX) / max(n - dv, min(n, 4.0));
}
// The projection's pressure, Pa: the potential is dt p / (rho_ref h) (update.wgsl `gradient`).
fn pressure(c: u32) -> f32 { return phi[c] * rho_ref() * P.h / P.dt; }
// Grains are over half the cell's mass, as grid.rs decides.
fn granular(c: u32) -> bool {
    let gm = f32(atomicLoad(&gsum[c])) / FX;
    let all = f32(count[c]) + f32(cell[c]) / FX;
    return gm > 0.0 && 2.0 * gm > all;
}
// A grain cell with liquid in its pores: over a quarter of a pixel's mass in it is not grain (oil's pixel is 0.83).
fn pore_liquid(c: u32) -> bool {
    let gm = f32(atomicLoad(&gsum[c])) / FX;
    return f32(count[c]) + f32(cell[c]) / FX - gm > 0.25;
}
fn grain_sin(c: u32) -> f32 { return f32(atomicLoad(&gsum[P.ncell + c])) / f32(atomicLoad(&gsum[c])); }
fn grain_coh(c: u32) -> f32 {
    let roots = fr[arrayLength(&fr) - P.ncell + c];
    return f32(atomicLoad(&gsum[2u * P.ncell + c])) / CFX * FX / f32(atomicLoad(&gsum[c])) + roots;
}

// Each grain adds its mass, friction and cohesion to its cell.
@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let mt = mats[2u * min(p.m & 0xffffu, arrayLength(&mats) / 2u - 1u)];
    if (mt.x == 0.0 || in_band(p.x)) { return; }
    let g = grid_xy(p.x);
    let c = u32(g.y) * P.nx + u32(g.x);
    let m = 1.0 + p.d;
    if (cfg.c != 0u) {
        let bound = p.b != 0u || mt.x < 0.0 || p.d > mt.x - 1.0;
        var incident = 0.0;
        if (p.b == 0u) {
            // A lateral stream must first overcome the jamming stress.
            // Stay in transit through a deflection until grain-scale settling.
            let lateral = max(0.0, p.v.x * p.v.x - p.v.y * p.v.y);
            let release = lateral * rho_ref() > 2.0 * mats[arrayLength(&mats) - 1u].z;
            let moving = (release || travelling(p.r)) && !bound && dot(p.v, p.v) > 0.25 * grav(u32(g.y)) * P.h;
            parts[k].r = grain_state(dilation(p.r), moving);
            incident = select(0.0, lateral, moving);
        }
        atomicMax(&gsum[4u * P.ncell + c], select(bitcast<i32>(incident), 0x7fffffff, bound));
    }
    atomicAdd(&gsum[c], i32(round(m * FX)));
    atomicAdd(&gsum[P.ncell + c], i32(round(m * mt.y * FX)));
    atomicAdd(&gsum[2u * P.ncell + c], i32(round(m * mt.z * CFX)));
    // Positive floats order as their bits, so the largest 1/k is the least k.
    if (mt.w > 0.0) { atomicMax(&gsum[3u * P.ncell + c], bitcast<i32>(1.0 / mt.w)); }
}

// Down each column from the top, through runs of matter: the grains' weight above (a dry grain cell its weight, a
// grain cell under liquid its buoyant weight, a liquid cell nothing), and the pore pressure, hydrostatic from the top
// of the run's liquid. Store the initial pressure and weight and the conservative warm-start cap.
@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i < 4u) { atomicStore(&gsum[arrayLength(&gsum) - 4u + i], 0); }
    if (i >= P.nx) { return; }
    let rl = rho_ref();
    // Up the column first: which matter cells stand on something, solid or the grid's floor, through matter only (the
    // jam's support; a falling clump has air under it).
    var on = true;
    for (var j = 0; j < i32(P.ny); j++) {
        let c = u32(j) * P.nx + i;
        on = select(kind[c] == SOLID, on, kind[c] == MATTER);
        // Borrow the bound until the return pass. Reserve the jam word for support again.
        if (cfg.c != 0u) {
            let mark = atomicLoad(&gsum[4u * P.ncell + c]);
            fr[2u * P.ncell + c] = bitcast<f32>(select(mark, 0, mark == 0x7fffffff));
        }
        atomicStore(&gsum[4u * P.ncell + c], select(0, 1, on && kind[c] == MATTER));
    }
    // A body's cell passes the weight above on and adds its own (`body_load`, ADR 0119): a footing's load is vertical
    // stress on the grains under it, Terzaghi's surcharge. `carried` is the bodies' part of w; a liquid cell under a
    // body takes it off, the body floating on the liquid rather than standing on the grains below it. With no body
    // the host leaves the masses 0 and the column is as before, bit for bit.
    var w = 0.0; var u = 0.0; var wet = false; var carried = 0.0;
    for (var j = i32(P.ny) - 1; j >= 0; j--) {
        let c = u32(j) * P.nx + i;
        let incident = fr[2u * P.ncell + c];
        let gh = grav(u32(j)) * P.h;
        var bound = 0.0;
        let body = fr[load_at() + c];
        if (kind[c] == SOLID && body > 0.0) {
            let b = body * grav(u32(j));
            w += b; carried += b; u = 0.0; wet = false;
            atomicStore(&gsum[3u * P.ncell + c], 0);
        } else if (kind[c] != MATTER) {
            w = 0.0; u = 0.0; wet = false; carried = 0.0;
            atomicStore(&gsum[3u * P.ncell + c], 0);
        } else {
            let g = granular(c);
            if (!g || !pore_liquid(c)) { atomicStore(&gsum[3u * P.ncell + c], 0); }
            if (!g) { wet = true; w -= carried; carried = 0.0; }
            // A body's edge pixels in a matter cell, too few to make it the body's.
            if (body > 0.0 && g) { let b = body * grav(u32(j)); w += b; carried += b; }
            let r = heft(c);
            let rb = select(0.0, select(r, max(r - rl, 0.0), wet), g);
            let wc = w + 0.5 * rb * gh;
            let uc = select(0.0, u + 0.5 * rl * gh, wet);
            w += rb * gh;
            if (wet) { u += rl * gh; }
            if (g) {
                // Use the mean squared lateral face speed, including shear.
                // A parcel crossing its radius can fall g/2 * (radius/u)^2
                // back into contact. Full yield returns as it slows (ADR 0156).
                if (cfg.c != 0u && !wet && !pore_liquid(c) && incident > 0.25 * gh &&
                    fr[arrayLength(&fr) - P.ncell + c] == 0.0) {
                    let face = c + u32(j);
                    let speed2 = 0.5 * (vel[face] * vel[face] + vel[face + 1u] * vel[face + 1u]);
                    let free = max(incident, speed2) - grain_coh(c) / r;
                    let radius = 0.5 * P.s;
                    let head = 0.5 * grav(u32(j)) * radius;
                    if (free > head && head > 0.0) {
                        let contact = head / free;
                        for (var plane = 1u; plane <= 2u; plane++) {
                            let slot = plane * P.ncell + c;
                            atomicStore(&gsum[slot], i32(round(f32(atomicLoad(&gsum[slot])) * contact)));
                        }
                    }
                }
                let sp = grain_sin(c);
                let l = vec4<f32>(sp, grain_coh(c) * sqrt(max(1.0 - sp * sp, 0.0)), pressure(c) - uc, wc);
                put_law(law_at() + 4u * c, l);
                bound = law_cap(l);
            }
        }
        fr[c] = w;
        fr[load_at() + P.ncell + c] = select(0.0, 1.0, carried > 0.0 && atomicLoad(&gsum[4u * P.ncell + c]) == 1 && !pore_liquid(c));
        fr[P.ncell + c] = u;
        fr[2u * P.ncell + c] = bound;
    }
}

// The corner (i, j)'s bound, granular.rs `corner_limit` with the effective stress: the projection's pressure over the
// matter cells around it less the pore pressure at the corner's height, or the grains' weight above it averaged
// over its two columns, whichever is larger; friction and cohesion the grains' mean. Zero where no grain meets it,
// and on the free surface (ADR 0044): a corner that touches air carries no shear unless it also touches a wall, where
// it is the grains' Coulomb contact.
@compute @workgroup_size(256)
fn corners(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= nn()) { return; }
    let i = i32(k % (P.nx + 1u)); let j = i32(k / (P.nx + 1u));
    var p = 0.0; var sp = 0.0; var co = 0.0; var nm = 0.0; var ng = 0.0; var wall = false; var wn = vec2<f32>(0.0);
    let bl = kind_at(i - 1, j - 1) == AIR; let br = kind_at(i, j - 1) == AIR;
    let tl = kind_at(i - 1, j) == AIR; let tr = kind_at(i, j) == AIR;
    // On the free surface where a face of the corner has air on both sides (ADR 0070): a concave step, one air cell,
    // reads only faces the projection holds and lies under the surface, not on it.
    let surface = (tl && tr) || (bl && br) || (tl && bl) || (tr && br);
    for (var n = 0; n < 4; n++) {
        let a = i - 1 + n % 2; let b = j - 1 + n / 2;
        if (kind_at(a, b) == SOLID) { wall = true; wn += vec2<f32>(f32(2 * (n % 2) - 1), f32(2 * (n / 2) - 1)); }
        if (kind_at(a, b) != MATTER) { continue; }
        let c = u32(b) * P.nx + u32(a);
        p += max(pressure(c), 0.0);
        nm += 1.0;
        if (granular(c)) { sp += grain_sin(c); co += grain_coh(c); ng += 1.0; }
    }
    var bound = 0.0;
    if (ng > 0.0 && (!surface || wall)) {
        var w = 0.0; var u = 0.0; var nc = 0.0; var nu_ = 0.0;
        for (var a = i - 1; a <= i; a++) {
            let kd = kind_at(a, j);
            if (kd == SOLID) { continue; }
            nc += 1.0;
            if (kd == MATTER) {
                let c = u32(j) * P.nx + u32(a);
                w += fr[c];
                u += fr[P.ncell + c];
                nu_ += 1.0;
            }
        }
        w = select(0.0, w / nc, nc > 0.0);
        u = select(0.0, u / nu_, nu_ > 0.0);
        sp /= ng; co /= ng;
        let l = vec4<f32>(sp, co * sqrt(max(1.0 - sp * sp, 0.0)), p / nm - u, w);
        let n2 = wn * wn;
        var share = NO_WALL;
        if (wall) { share = select(1.0, n2.y / (n2.x + n2.y), n2.x + n2.y > 0.0); }
        put_law(law_at() + 4u * P.ncell + 5u * k, l);
        fr[law_at() + 4u * P.ncell + 5u * k + 4u] = share;
        bound = law_cap(l);
    }
    fr[3u * P.ncell + k] = bound;
}

// What a unit impulse does to each face: 1 / the heavier matter cell's density, as granular.rs `face_rho`; nothing
// on terrain or where no matter touches.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var i0: i32; var j0: i32; var i1: i32; var j1: i32;
    if (f < nu()) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
    }
    let a = kind_at(i0, j0); let b = kind_at(i1, j1);
    var r = 0.0;
    if (a == MATTER) { r = max(r, rho(u32(j0) * P.nx + u32(i0))); }
    if (b == MATTER) { r = max(r, rho(u32(j1) * P.nx + u32(i1))); }
    let held = a == SOLID || b == SOLID || (a != MATTER && b != MATTER);
    fr[3u * P.ncell + nn() + f] = select(1.0 / r, 0.0, held || r <= 0.0);
}

// A row: its four faces (or NONE off the grid), their signs, and its impulse's slot and bound.
struct Row { f: array<u32, 4>, c: array<f32, 4>, slot: u32, bound: f32 }

fn u_face(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i > i32(P.nx) || j >= i32(P.ny)) { return NONE; }
    return u32(j) * (P.nx + 1u) + u32(i);
}
fn v_face(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j > i32(P.ny)) { return NONE; }
    return nu() + u32(j) * P.nx + u32(i);
}

// Row r: cells first, then corners. s: u right +, u left -, v top -, v bottom +. tau at corner (i, j): u above +, u
// below -, v right +, v left -.
fn row(r: u32) -> Row {
    var o: Row;
    if (r < P.ncell) {
        let i = i32(r % P.nx); let j = i32(r / P.nx);
        o.f = array<u32, 4>(u_face(i + 1, j), u_face(i, j), v_face(i, j + 1), v_face(i, j));
        o.c = array<f32, 4>(1.0, -1.0, -1.0, 1.0);
        o.bound = fr[2u * P.ncell + r] * P.dt / P.h;
    } else {
        let k = r - P.ncell;
        let i = i32(k % (P.nx + 1u)); let j = i32(k / (P.nx + 1u));
        o.f = array<u32, 4>(u_face(i, j), u_face(i, j - 1), v_face(i, j), v_face(i - 1, j));
        o.c = array<f32, 4>(1.0, -1.0, 1.0, -1.0);
        o.bound = fr[3u * P.ncell + k] * P.dt / P.h;
    }
    o.slot = r;
    return o;
}

fn fw(f: u32) -> f32 {
    if (f == NONE) { return 0.0; }
    return fr[3u * P.ncell + nn() + f];
}
fn velf(f: u32) -> f32 {
    if (f == NONE) { return 0.0; }
    let b = grip_body(f);
    if (b > 0u) { return grip_velf(f, b); }
    return vel[f];
}

// The sum of c^2 / density over the row's free faces; zero for a row that moves nothing.
fn stiffness(o: Row) -> f32 {
    var k = 0.0;
    for (var n = 0u; n < 4u; n++) { k += o.c[n] * o.c[n] * fw(o.f[n]); }
    return k;
}

// The kept impulses, scaled to this substep and clamped to this substep's bound; zero for a row that does not exist.
@compute @workgroup_size(256)
fn begin(@builtin(global_invocation_id) id: vec3<u32>) {
    let r = idx(id);
    if (r >= P.ncell + nn()) { return; }
    let o = row(r);
    let last = acc[P.ncell + nn()];
    let scale = select(0.0, P.dt / last, last > 0.0);
    if (r < P.ncell) {
        var p = 0.0;
        if (kind[r] == MATTER && granular(r) && cell_law(r).y > 0.0) {
            let l = cell_law(r);
            let base = pressure(r);
            let q = P.dt / P.h;
            let cap = max(base, l.w + law_cap(l));
            p = clamp(acc[pressure_slot(r)] * scale, -max(base, 0.0) * q, (cap - base) * q);
        }
        acc[pressure_slot(r)] = p;
        grip_add(o, grip_row(o), true, p, 1u);
    }
    var a = 0.0;
    let st = stiffness(o);
    if (o.bound > 0.0 && st > 0.0) {
        a = clamp(acc[r] * scale, -o.bound, o.bound);
        queue_row(r, st);
    }
    acc[r] = a;
    grip_add(o, grip_row(o), false, a, 1u);
}

// The kept impulses onto the faces: each face sums the four rows that touch it, so no two threads write one face.
@compute @workgroup_size(256)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    // Publish each size once. All lanes of all sweeps reading the same atomic serializes on Metal.
    if (f < 4u) {
        acc[arrayLength(&acc) - 4u + f] = f32(atomicLoad(&gsum[arrayLength(&gsum) - 4u + f]));
    }
    if (f >= nu() + nv()) { return; }
    let w = fw(f);
    if (w == 0.0) { return; }
    let cn = P.ncell;
    var s = 0.0;
    if (f < nu()) {
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        if (in_grid(i - 1, j)) { let c = u32(j) * P.nx + u32(i - 1); s += acc[c] - acc[pressure_slot(c)]; }
        if (in_grid(i, j)) { let c = u32(j) * P.nx + u32(i); s -= acc[c] - acc[pressure_slot(c)]; }
        s += acc[cn + u32(j) * (P.nx + 1u) + u32(i)];
        s -= acc[cn + u32(j + 1) * (P.nx + 1u) + u32(i)];
    } else {
        let e = f - nu();
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        if (in_grid(i, j - 1)) { let c = u32(j - 1) * P.nx + u32(i); s -= acc[c] + acc[pressure_slot(c)]; }
        if (in_grid(i, j)) { let c = u32(j) * P.nx + u32(i); s += acc[c] + acc[pressure_slot(c)]; }
        s += acc[cn + u32(j) * (P.nx + 1u) + u32(i)];
        s -= acc[cn + u32(j) * (P.nx + 1u) + u32(i + 1)];
    }
    vel[f] -= w * s;
}

// The other component of the deviatoric stress at row r's point, as impulse: the mean of the four corner rows around
// a cell, or of the four cell rows around a corner.
fn other(r: u32) -> f32 {
    var t = 0.0;
    if (r < P.ncell) {
        let i = r % P.nx; let j = r / P.nx;
        let k = P.ncell + j * (P.nx + 1u) + i;
        t = acc[k] + acc[k + 1u] + acc[k + P.nx + 1u] + acc[k + P.nx + 2u];
    } else {
        let k = r - P.ncell;
        let i = i32(k % (P.nx + 1u)); let j = i32(k / (P.nx + 1u));
        var m = 0.0;
        for (var n = 0; n < 4; n++) {
            let a = i - 1 + n % 2; let b = j - 1 + n / 2;
            if (kind_at(a, b) == MATTER) { t += acc[u32(b) * P.nx + u32(a)]; m += 1.0; }
        }
        return t / max(m, 1.0);
    }
    return 0.25 * t;
}

fn corner_pressure(k: u32) -> f32 {
    let i = i32(k % (P.nx + 1u)); let j = i32(k / (P.nx + 1u));
    var p = 0.0; var m = 0.0;
    for (var n = 0; n < 4; n++) {
        let a = i - 1 + n % 2; let b = j - 1 + n / 2;
        if (kind_at(a, b) == MATTER) { p += acc[pressure_slot(u32(b) * P.nx + u32(a))]; m += 1.0; }
    }
    return p / max(m, 1.0);
}

// A corner's bound now, with its mean normal deviator (`ot`) and coupled isotropic correction. Mohr-Coulomb radius
// sin(phi) sigma_m + c cos(phi). On a wall, Coulomb on the wall's own plane, tan(phi) sigma_n + c, a clamp on tau
// alone, with the wall's normal stress: sigma_yy = sigma_m + s on a floor, sigma_xx = sigma_m - s on a side, which is
// the active earth pressure when the grains are at yield and nothing when they stand free beside it; a corner wall
// takes the two by its share of each.
fn corner_bound(r: u32, ot: f32) -> f32 {
    let q = P.dt / P.h;
    let k = r - P.ncell;
    var l = corner_law(k);
    if (l.y > 0.0) { l.z += corner_pressure(k) / q; }
    let s = ot / q;
    let sm = select(max(l.z, l.w - s), mean_stress(l), l.y > 0.0);
    let share = corner_wall(k);
    if (share == NO_WALL) { return max(l.x * sm + l.y, 0.0) * q; }
    let sn = share * (sm + s) + (1.0 - share) * max(sm - s, 0.0);
    let cs = sqrt(max(1.0 - l.x * l.x, 0.01));
    return max((l.x * sn + l.y) / cs, 0.0) * q;
}

// A cohesionless cell's split-solve bound with its row impulse `a`, in the arithmetic of the established `law` (ADR 0070),
// so the dry path rounds as it did before the coupled solve.
fn dry_bound(l: vec4<f32>, a: f32) -> f32 {
    let q = P.dt / P.h;
    return max(l.x * max(l.z, l.w - a / q) + l.y, 0.0) * q;
}

// With the mean pressure held, the normal coordinate has a true disc interval. Pressure is a separate coordinate
// of the same solve, rather than a radius inferred from the old normal stress (ADR0097).
fn project_normal(l: vec4<f32>, tw: f32, tau: f32) -> f32 {
    let radius = max(l.x * mean_stress(l) + l.y, 0.0) * P.dt / P.h;
    let room = sqrt(max(radius * radius - tau * tau, 0.0));
    return clamp(tw, -room, room);
}

// The pressure coordinate removes the divergence introduced by friction. Positive compression is unrestricted;
// a correction may unload the initial positive pressure but cannot pull a grain cell below that zero-pressure
// limit. This is the same constrained kinetic-energy minimum as each shear coordinate, not another volume source.
fn pressure_trial(base_pa: f32, previous: f32, rate: f32, stiffness: f32) -> f32 {
    return max(previous + rate / stiffness, -max(base_pa, 0.0) * P.dt / P.h);
}

// One colour of one sweep, cfg.a: 0 and 1 the cell rows with (i + j) % 2 that, 2 and 3 the corner rows. Each row
// takes the impulse that would stop its shear, clamped to the interval the Mohr-Coulomb disc leaves it with the other
// component at its point held, |own| <= sqrt(bound^2 - other^2) (ADR 0044, ADR 0090): the row's own minimum of the
// kinetic energy within the disc, so the new pair is inside it. None where the other component alone is past it.
@compute @workgroup_size(256)
fn sweep(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    grip_fold(k);
    if (k >= u32(acc[arrayLength(&acc) - 4u + cfg.a])) { return; }
    let at = active_at(cfg.a) + 2u * k;
    let r = u32(acc[at]);
    let o = row(r);
    let st = acc[at + 1u];
    let gb = grip_row(o);
    if (r < P.ncell && cell_law(r).y > 0.0) {
        var rate = 0.0;
        for (var n = 0u; n < 4u; n++) {
            let c = select(-o.c[n], o.c[n], n >= 2u);
            rate += c * velf(o.f[n]);
        }
        let previous = acc[pressure_slot(r)];
        let want = pressure_trial(pressure(r), previous, rate, st + grip_stiff(o, gb, true));
        let dp = want - previous;
        acc[pressure_slot(r)] = want;
        grip_add(o, gb, true, dp, cfg.a & 1u);
        for (var n = 0u; n < 4u; n++) {
            let f = o.f[n];
            let c = select(-o.c[n], o.c[n], n >= 2u);
            if (f != NONE) { vel[f] -= c * fw(f) * dp; }
        }
    }
    var rate = 0.0;
    for (var n = 0u; n < 4u; n++) { rate += o.c[n] * velf(o.f[n]); }
    let tw = acc[r] + rate / (st + grip_stiff(o, gb, false));
    let ot = other(r);
    var want: f32;
    if (r < P.ncell) {
        var l = cell_law(r);
        if (l.y > 0.0) {
            l.z += acc[pressure_slot(r)] * P.h / P.dt;
            want = project_normal(l, tw, ot);
        } else {
            // Preserve the established cohesionless split solve (ADR0090). Coupling its pressure changes dry
            // column runout and requires a separate validation, rather than retuning those existing bands here.
            let bound = dry_bound(l, acc[r]);
            let room = sqrt(max(bound * bound - ot * ot, 0.0));
            want = clamp(tw, -room, room);
        }
    } else {
        let contact = corner_wall(r - P.ncell) != NO_WALL;
        let oc = select(ot, 0.0, contact);
        let bound = corner_bound(r, ot);
        let room = sqrt(max(bound * bound - oc * oc, 0.0));
        want = clamp(tw, -room, room);
    }
    let dp = want - acc[r];
    acc[r] = want;
    if (dp == 0.0) { return; }
    grip_add(o, gb, false, dp, cfg.a & 1u);
    for (var n = 0u; n < 4u; n++) {
        let f = o.f[n];
        if (f != NONE) { vel[f] -= o.c[n] * fw(f) * dp; }
    }
}

// A row's bound after the sweeps, as `sweep` clamps it: a cohesive cell's disc radius with its coupled pressure, a dry
// cell's split-solve bound, a corner's `corner_bound`.
fn law(r: u32, ot: f32) -> f32 {
    let q = P.dt / P.h;
    if (r >= P.ncell) { return corner_bound(r, ot); }
    var l = cell_law(r);
    if (l.y > 0.0) {
        l.z += acc[pressure_slot(r)] * P.h / P.dt;
        return max(l.x * mean_stress(l) + l.y, 0.0) * q;
    }
    return dry_bound(l, acc[r]);
}

// A row's share of its yield, |(own, other)| / bound, from the impulses the sweeps left; 1 for a row without room.
fn used(r: u32) -> f32 {
    let o = row(r);
    if (o.bound <= 0.0 || stiffness(o) <= 0.0) { return 0.0; }
    let ot = other(r);
    let b = law(r, ot);
    if (b <= 0.0) { return 1.0; }
    return length(vec2<f32>(acc[r], ot)) / b;
}

// The jam (pixel-game-4#230, ADR 0103), a game choice and not a law of grains. Per grain cell, the share of its
// grains' motion this substep takes out, as the exponent d of keep = exp(-d), for g2p:
//   d = rate dt  W / (W + stress)  (1 - u)  (1 - |v| / speed)
// W the weight above the cell (the overburden, `column`), counted only where the column stands on something; u the
// largest share of yield the rows at the cell (its own and its four corners) use; |v| the cell's speed. g2p scales
// the grains' velocity and affine terms by keep, not the position correction (it carries no momentum). The rows,
// swept a fixed number of times, leave a tall heap creeping and swaying without end; this holds slow, loaded grains inside
// their yield where they lie. The free surface (no weight), a falling clump (air under it), grains at yield
// (flowing, avalanching), fast grains (thrown, falling, splashing) and grains with liquid in their pores or beside
// them (a sea's bed and shore, melting snow: held, they move the water) keep their motion. It only slows grains, so it
// adds no energy, and it moves no mass.
// Matter that is not dry grain: a liquid's cell, or grains with liquid in their pores.
fn wet(c: u32) -> bool { return kind[c] == MATTER && (!granular(c) || pore_liquid(c)); }

@compute @workgroup_size(256)
fn jam(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let on = atomicLoad(&gsum[4u * P.ncell + c]) == 1;
    atomicStore(&gsum[4u * P.ncell + c], 0);
    if (!on || !granular(c) || pore_liquid(c)) { return; }
    let i = c % P.nx; let j = c / P.nx;
    if ((i > 0u && wet(c - 1u)) || (i + 1u < P.nx && wet(c + 1u)) || (j > 0u && wet(c - P.nx)) || (j + 1u < P.ny && wet(c + P.nx))) { return; }
    let jm = mats[arrayLength(&mats) - 1u];
    let w = max(cell_law(c).w, 0.0);
    let fu = j * (P.nx + 1u) + i;
    let fv = nu() + c;
    let speed = length(0.5 * vec2<f32>(vel[fu] + vel[fu + 1u], vel[fv] + vel[fv + P.nx]));
    let slow = max(1.0 - speed / jm.w, 0.0);
    if (w <= 0.0 || slow <= 0.0) { return; }
    let k = P.ncell + j * (P.nx + 1u) + i;
    let u = max(max(used(c), max(used(k), used(k + 1u))), max(used(k + P.nx + 1u), used(k + P.nx + 2u)));
    let d = jm.y * P.dt * w / (w + jm.z) * max(1.0 - u, 0.0) * slow;
    atomicStore(&gsum[4u * P.ncell + c], bitcast<i32>(d));
}

// Keep the full tensor and publish its final effective mean pressure for native diagnostics. The next assembly
// overwrites these initial-law words before another solve, so the correction is added exactly once.
@compute @workgroup_size(256)
fn keep(@builtin(global_invocation_id) id: vec3<u32>) {
    let r = idx(id);
    if (r == 0u) { acc[P.ncell + nn()] = P.dt; }
    if (r < P.ncell) {
        if (kind[r] == MATTER && granular(r)) { fr[law_at() + 4u * r + 2u] += acc[pressure_slot(r)] * P.h / P.dt; }
    } else if (r < P.ncell + nn()) {
        let k = r - P.ncell;
        if (fr[3u * P.ncell + k] > 0.0) { fr[law_at() + 4u * P.ncell + 5u * k + 2u] += corner_pressure(k) * P.h / P.dt; }
    }
}

// Compaction (ADR 0102), after `column`: each grain of a line in a grain cell takes the buoyant weight above it, the
// sustained vertical effective stress an oedometer loads with, and its dilation falls to the line's ln J if that is
// lower. Not the projection's pressure: one-way, the line would ratchet on its transient peaks and keep a heap awake.
// A bean's r is its rest place, not this.
@compute @workgroup_size(256)
fn compact(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (p.b != 0u || in_band(p.x)) { return; }
    let line = mats[2u * min(p.m & 0xffffu, arrayLength(&mats) / 2u - 1u) + 1u];
    if (line.x <= 0.0) { return; }
    let g = grid_xy(p.x);
    let c = u32(g.y) * P.nx + u32(g.x);
    if (kind[c] != MATTER || !granular(c)) { return; }
    let l = cell_law(c);
    let j = max(1.0 - line.x * log(1.0 + l.w * line.y), line.z);
    let d = log(j);
    // A cell still compacting is not jammed (ADR 0103): compaction frees space that its grains move into, and held,
    // they reach it by the density correction alone, a drift that keeps a flour heap from sleeping.
    if (d < dilation(p.r)) {
        parts[k].r = grain_state(d, travelling(p.r));
        atomicStore(&gsum[4u * P.ncell + c], 0);
    }
}

// A grain's porosity from its dilation, as jp-matter's `compact::porosity`: the hook for pore flow and strength by
// density (ADR 0102), not yet read.
fn porosity(line: vec4<f32>, dil: f32) -> f32 { return 1.0 - 1.0 / (line.w * exp(min(dil, 0.0))); }
