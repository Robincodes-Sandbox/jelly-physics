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
// per cell the mass per area of the bodies standing in it, kg/m2, written by the host (ground.rs, ADR 0105) | per
// cell 1 where `column` carries a body's weight through it, else 0, then `widen` marks the failure zones beside a
// footing | per row E, the kept impulse `share` puts on before the projection (`bearing_early_under`) | per column the
// row of its topmost marked grain cell, else -1 (`foot`) | per column the nearest footing's edge column and width on
// its left, then on its right, -1 for none (`edges`)].
@group(0) @binding(9) var<storage, read_write> fr: array<f32>;
// [cell row impulses | corner row impulses | the substep they were made at].
@group(0) @binding(10) var<storage, read_write> acc: array<f32>;
// Per material id two: (granular, sin(phi), cohesion Pa, permeability m2), slot 0's w the reference density, kg/m3;
// then its compression line (ADR 0102, jp-materials `Line`): (b, 1/sigma_c 1/Pa, least J, 1 + e0), b 0 for none.
// The last slot is the jam (`jam`): (0, rate 1/s, stress Pa, speed m/s), its x 0 so that no id reads it as a grain.
@group(0) @binding(11) var<storage, read_write> mats: array<vec4<f32>>;

const CFX: f32 = 256.0;
// A corner whose wall share is this has no wall: its bound is the material's yield, not a contact.
const NO_WALL: f32 = -1.0;

fn nn() -> u32 { return (P.nx + 1u) * (P.ny + 1u); }
fn law_at() -> u32 { return 3u * P.ncell + nn() + nu() + nv(); }
fn load_at() -> u32 { return law_at() + 4u * P.ncell + 5u * nn(); }
fn cell_law(c: u32) -> vec4<f32> { let o = law_at() + 4u * c; return vec4<f32>(fr[o], fr[o + 1u], fr[o + 2u], fr[o + 3u]); }
fn corner_law(k: u32) -> vec4<f32> { let o = law_at() + 4u * P.ncell + 5u * k; return vec4<f32>(fr[o], fr[o + 1u], fr[o + 2u], fr[o + 3u]); }
fn corner_wall(k: u32) -> f32 { return fr[law_at() + 4u * P.ncell + 5u * k + 4u]; }
fn put_law(o: u32, l: vec4<f32>) { fr[o] = l.x; fr[o + 1u] = l.y; fr[o + 2u] = l.z; fr[o + 3u] = l.w; }
// The mean effective stress the law allows at a point whose normal deviator is s (Pa, + compressing across and
// stretching along the vertical): the projection's pressure, or what the weight above makes of it, sigma_yy = W so
// sigma_m = W - s, whichever is larger (ADR 0070).
fn mean_stress(l: vec4<f32>, s: f32) -> f32 { return max(l.z, l.w - s); }
// The most the cell row may carry, any s: the passive side, s = -sin(phi) (W + |s|) solved for |s|. Clamps the warm start.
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
fn grain_coh(c: u32) -> f32 { return f32(atomicLoad(&gsum[2u * P.ncell + c])) / CFX * FX / f32(atomicLoad(&gsum[c])); }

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
    atomicAdd(&gsum[c], i32(round(m * FX)));
    atomicAdd(&gsum[P.ncell + c], i32(round(m * mt.y * FX)));
    atomicAdd(&gsum[2u * P.ncell + c], i32(round(m * mt.z * CFX)));
    // Positive floats order as their bits, so the largest 1/k is the least k.
    if (mt.w > 0.0) { atomicMax(&gsum[3u * P.ncell + c], bitcast<i32>(1.0 / mt.w)); }
}

// Down each column from the top, through runs of matter: the grains' weight above (a dry grain cell its weight, a
// grain cell under liquid its buoyant weight, a liquid cell nothing), and the pore pressure, hydrostatic from the top
// of the run's liquid. Then each cell row's bound, sin(phi) max(p - u, W') + c cos(phi).
@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= P.nx) { return; }
    let rl = rho_ref();
    // Up the column first: which matter cells stand on something, solid or the grid's floor, through matter only (the
    // jam's support; a falling clump has air under it).
    var on = true;
    for (var j = 0; j < i32(P.ny); j++) {
        let c = u32(j) * P.nx + i;
        on = select(kind[c] == SOLID, on, kind[c] == MATTER);
        atomicStore(&gsum[4u * P.ncell + c], select(0, 1, on && kind[c] == MATTER));
    }
    // A body's cell passes the weight above on and adds its own (ADR 0105): a footing's load is vertical stress on
    // the grains under it, Terzaghi's surcharge. `carried` is the bodies' part of w; a liquid cell under a body takes
    // it off, the body floating on the liquid rather than standing on the grains below it.
    var w = 0.0; var u = 0.0; var wet = false; var carried = 0.0;
    for (var j = i32(P.ny) - 1; j >= 0; j--) {
        let c = u32(j) * P.nx + i;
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
                let sp = grain_sin(c);
                let l = vec4<f32>(sp, grain_coh(c) * sqrt(max(1.0 - sp * sp, 0.0)), pressure(c) - uc, wc);
                put_law(law_at() + 4u * c, l);
                bound = law_cap(l);
            }
        }
        fr[c] = w;
        fr[load_at() + P.ncell + c] = select(0.0, 1.0, carried > 0.0);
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
    var a = 0.0;
    if (o.bound > 0.0 && stiffness(o) > 0.0) { a = clamp(acc[r] * scale, -o.bound, o.bound); }
    acc[r] = a;
}

// Whether row r is where a body bears (`bearing_early_under`, cfg.c 1): its cell, or for a corner any of the cells
// around it, in a run of a column that carries a body's weight (`column`).
fn carries(i: i32, j: i32) -> bool {
    return in_grid(i, j) && fr[load_at() + P.ncell + u32(j) * P.nx + u32(i)] > 0.0;
}
fn borne(r: u32) -> bool {
    if (r < P.ncell) { return fr[load_at() + P.ncell + r] > 0.0; }
    let k = r - P.ncell;
    let i = i32(k % (P.nx + 1u)); let j = i32(k / (P.nx + 1u));
    return carries(i - 1, j - 1) || carries(i, j - 1) || carries(i - 1, j) || carries(i, j);
}

// Row r's kept impulse as `apply` puts it on: all of it (cfg.b 0), or with the kept impulses before the projection
// (ADR 0105 fix 3) its frictional share, sin(phi) of the mean stress over the bound with cohesion (1), then the rest,
// the cohesion's share, after it (2). The projection answers the frictional share with pressure; the cohesion's share
// needs none, so put before it the pressure it raised went into the next bound on top of the cohesion. With
// `bearing_early_under` (cfg.c 1) the early part is E, which `share` set (1), and after the projection, in the
// substep's schedule with the kept impulses after it, the rest of what `begin` made of the kept impulse (0).
fn kept(r: u32) -> f32 {
    let a = acc[r];
    if (cfg.c == 1u) {
        let e = fr[early_at() + r];
        if (cfg.b == 1u) { return e; }
        return select(a - e, a, e == 0.0);
    }
    if (cfg.b == 0u || a == 0.0) { return a; }
    let early = frictional(r, a);
    return select(a - early, early, cfg.b == 1u);
}

// The frictional share of impulse a at row r, from the row's law as the friction rows hold it.
fn frictional(r: u32, a: f32) -> f32 {
    let l = select(corner_law(r - P.ncell), cell_law(r), r < P.ncell);
    let f = l.x * max(max(l.z, l.w), 0.0);
    let all = f + max(l.y, 0.0);
    return select(a, a * (f / all), l.y > 0.0);
}

// Where `share` keeps E, one f32 a row, after the bodies' load and `column`'s marks.
fn early_at() -> u32 { return load_at() + 2u * P.ncell; }

// Where `foot` keeps each column's footing row, then `edges` each column's nearest footings, after E.
fn foot_at() -> u32 { return early_at() + P.ncell + nn(); }
fn foot_row(i: i32) -> f32 { return fr[foot_at() + u32(i)]; }

// Each column's footing (ADR 0105 tenth pass): the row of the topmost grain cell `column` marked as carrying a body's
// weight, the base of a body bearing in that column; -1 where there is none.
@compute @workgroup_size(256)
fn foot(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= P.nx) { return; }
    var t = -1;
    for (var j = i32(P.ny) - 1; j >= 0; j--) {
        let c = u32(j) * P.nx + i;
        if (kind[c] == MATTER && fr[load_at() + P.ncell + c] > 0.0) { t = j; break; }
    }
    fr[foot_at() + i] = f32(t);
}

// For a column with no footing, the nearest footing on each side (ADR 0105 tenth pass): the column at its edge and the
// footing's width B, the run of adjacent columns with a footing, in cells; -1 and 0 where there is none.
@compute @workgroup_size(256)
fn edges(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = i32(idx(id));
    if (i >= i32(P.nx)) { return; }
    let o = foot_at() + P.nx + 4u * u32(i);
    var e = vec4<f32>(-1.0, 0.0, -1.0, 0.0);
    if (foot_row(i) < 0.0) {
        var k = -1;
        for (var s = i - 1; s >= 0; s--) { if (foot_row(s) >= 0.0) { k = s; break; } }
        if (k >= 0) {
            var a = -1;
            for (var s = k - 1; s >= 0; s--) { if (foot_row(s) < 0.0) { a = s; break; } }
            e.x = f32(k); e.y = f32(k - a);
        }
        k = i32(P.nx);
        for (var s = i + 1; s < i32(P.nx); s++) { if (foot_row(s) >= 0.0) { k = s; break; } }
        if (k < i32(P.nx)) {
            var a = i32(P.nx);
            for (var s = k + 1; s < i32(P.nx); s++) { if (foot_row(s) < 0.0) { a = s; break; } }
            e.z = f32(k); e.w = f32(a - k);
        }
    }
    put_law(o, e);
}

// Whether cell (i, j)'s centre is in Prandtl's failure mechanism beside the footing whose edge column is k and width
// b cells, no more than R footprint widths out (`matter.bearing_under_reach`, cfg.d's bits): below the base, inside
// the log spiral of the radial shear fan centred on the edge, or the passive Rankine triangle beyond it, at the base
// cell's angle of friction (docs/plans/bearing.md, tenth pass).
fn prandtl(i: i32, j: i32, k: f32, b: f32) -> bool {
    if (k < 0.0) { return false; }
    let t = foot_row(i32(k));
    let x = abs(f32(i) - k) - 0.5;
    let z = t - f32(j) + 0.5;
    if (z <= 0.0 || x > bitcast<f32>(cfg.d) * b) { return false; }
    let sp = clamp(cell_law(u32(t) * P.nx + u32(k)).x, 0.342, 0.707);
    let phi = asin(sp);
    let tp = tan(phi);
    let low = 0.7853982 - 0.5 * phi;
    let r0 = 0.5 * b / sin(low);
    let r1 = r0 * exp(1.5707964 * tp);
    let a = atan2(z, x);
    if (a >= low) { return length(vec2<f32>(x, z)) <= r0 * exp((low + 1.5707964 - a) * tp); }
    return z <= (2.0 * r1 * cos(low) - x) * tan(low);
}

// The failure zones beside each footing marked as where a body bears (ADR 0105 tenth pass), on top of `column`'s marks:
// a grain cell in a column with no footing of its own, inside Prandtl's mechanism of the nearest footing on either side.
@compute @workgroup_size(256)
fn widen(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let i = i32(c % P.nx); let j = i32(c / P.nx);
    if (kind[c] != MATTER || foot_row(i) >= 0.0 || fr[load_at() + P.ncell + c] > 0.0) { return; }
    let o = foot_at() + P.nx + 4u * u32(i);
    if (prandtl(i, j, fr[o], fr[o + 1u]) || prandtl(i, j, fr[o + 2u], fr[o + 3u])) { fr[load_at() + P.ncell + c] = 1.0; }
}

// E[r] before the projection (`bearing_early_under`, ADR 0105 ninth pass): for a row where a body bears by the last
// substep's `column`, the frictional share of its kept impulse, scaled to this substep and clamped to the last
// substep's bound as `begin` does, under the last substep's law; 0 elsewhere. `apply` puts E on before the projection
// (cfg.b 1) and, after it, the rest of what `begin` made of the kept impulse (cfg.b 0), so that the substep's total is
// the one it has with the kept impulses after the projection. With no body E is 0 everywhere and nothing changes.
@compute @workgroup_size(256)
fn share(@builtin(global_invocation_id) id: vec3<u32>) {
    let r = idx(id);
    if (r >= P.ncell + nn()) { return; }
    var e = 0.0;
    if (borne(r)) {
        let o = row(r);
        let last = acc[P.ncell + nn()];
        let scale = select(0.0, P.dt / last, last > 0.0);
        if (o.bound > 0.0 && stiffness(o) > 0.0) {
            let a = clamp(acc[r] * scale, -o.bound, o.bound);
            if (a != 0.0) { e = frictional(r, a); }
        }
    }
    fr[early_at() + r] = e;
}

// The kept impulses onto the faces: each face sums the four rows that touch it, so no two threads write one face.
@compute @workgroup_size(256)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    let w = fw(f);
    if (w == 0.0) { return; }
    let cn = P.ncell;
    var s = 0.0;
    if (f < nu()) {
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        if (in_grid(i - 1, j)) { s += kept(u32(j) * P.nx + u32(i - 1)); }
        if (in_grid(i, j)) { s -= kept(u32(j) * P.nx + u32(i)); }
        s += kept(cn + u32(j) * (P.nx + 1u) + u32(i));
        s -= kept(cn + u32(j + 1) * (P.nx + 1u) + u32(i));
    } else {
        let e = f - nu();
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        if (in_grid(i, j - 1)) { s -= kept(u32(j - 1) * P.nx + u32(i)); }
        if (in_grid(i, j)) { s += kept(u32(j) * P.nx + u32(i)); }
        s += kept(cn + u32(j) * (P.nx + 1u) + u32(i));
        s -= kept(cn + u32(j) * (P.nx + 1u) + u32(i + 1));
    }
    // E alone (`bearing_early_under`) leaves a face it puts nothing on untouched.
    if (cfg.c == 1u && cfg.b == 1u && s == 0.0) { return; }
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

// Row r's bound now, as impulse, from its law and the normal deviator at its point as the rows hold it (ADR 0070): a
// cell row's own, a corner's the mean of its cells' (`ot`). Within the grains, the Mohr-Coulomb radius
// sin(phi) sigma_m + c cos(phi). On a wall, Coulomb on the wall's own plane, tan(phi) sigma_n + c, a clamp on tau
// alone, with the wall's normal stress: sigma_yy = sigma_m + s on a floor, sigma_xx = sigma_m - s on a side, which is
// the active earth pressure when the grains are at yield and nothing when they stand free beside it; a corner wall
// takes the two by its share of each.
fn law(r: u32, ot: f32) -> f32 {
    let q = P.dt / P.h;
    if (r < P.ncell) {
        let l = cell_law(r);
        return max(l.x * mean_stress(l, acc[r] / q) + l.y, 0.0) * q;
    }
    let k = r - P.ncell;
    let l = corner_law(k);
    let s = ot / q;
    let sm = mean_stress(l, s);
    let share = corner_wall(k);
    if (share == NO_WALL) { return max(l.x * sm + l.y, 0.0) * q; }
    let sn = share * (sm + s) + (1.0 - share) * max(sm - s, 0.0);
    let cs = sqrt(max(1.0 - l.x * l.x, 0.01));
    return max((l.x * sn + l.y) / cs, 0.0) * q;
}

// One colour of one sweep, cfg.a: 0 and 1 the cell rows with (i + j) % 2 that, 2 and 3 the corner rows. Each row
// takes the impulse that would stop its shear, clamped to the interval the Mohr-Coulomb disc leaves it with the other
// component at its point held, |own| <= sqrt(bound^2 - other^2) (ADR 0044, ADR 0090): the row's own minimum of the
// kinetic energy within the disc, so the new pair is inside it. None where the other component alone is past it.
@compute @workgroup_size(256)
fn sweep(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    var r: u32;
    if (cfg.a < 2u) {
        if (k >= P.ncell || ((k % P.nx + k / P.nx) & 1u) != cfg.a) { return; }
        r = k;
    } else {
        if (k >= nn() || ((k % (P.nx + 1u) + k / (P.nx + 1u)) & 1u) != cfg.a - 2u) { return; }
        r = P.ncell + k;
    }
    let o = row(r);
    if (o.bound <= 0.0) { return; }
    let st = stiffness(o);
    if (st <= 0.0) { return; }
    var rate = 0.0;
    for (var n = 0u; n < 4u; n++) { rate += o.c[n] * velf(o.f[n]); }
    let tw = acc[r] + rate / st;
    let ot = other(r);
    let contact = r >= P.ncell && corner_wall(r - P.ncell) != NO_WALL;
    let oc = select(ot, 0.0, contact);
    let bound = law(r, ot);
    let room = sqrt(max(bound * bound - oc * oc, 0.0));
    let want = clamp(tw, -room, room);
    let dp = want - acc[r];
    acc[r] = want;
    if (dp == 0.0) { return; }
    for (var n = 0u; n < 4u; n++) {
        let f = o.f[n];
        if (f != NONE) { vel[f] -= o.c[n] * fw(f) * dp; }
    }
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

// The substep the kept impulses belong to, for the next one's scale.
@compute @workgroup_size(1)
fn keep() {
    acc[P.ncell + nn()] = P.dt;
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
    if (d < bitcast<f32>(p.r)) { parts[k].r = bitcast<u32>(d); atomicStore(&gsum[4u * P.ncell + c], 0); }
}

// A grain's porosity from its dilation, as jp-matter's `compact::porosity`: the hook for pore flow and strength by
// density (ADR 0102), not yet read.
fn porosity(line: vec4<f32>, dil: f32) -> f32 { return 1.0 - 1.0 / (line.w * exp(min(dil, 0.0))); }
