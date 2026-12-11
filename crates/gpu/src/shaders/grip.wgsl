// A gripping body's faces in the grains' friction (ADR 0121): before the friction, each body's
// velocity and mobility into the rows (`open`) and each face its body (`mark`); after it, the impulse every row left on
// a body's faces into the body's force sums (`push`), as -lambda h^2 s / dt along the face with its torque. The sand's
// faces took -c lambda h^2 s from the same impulses (friction.wgsl `apply`, `sweep`), so the momentum is exact to the
// sums' fixed point, as the pressure's is (bodies.wgsl `force`). couple.wgsl's `kick` then moves the body.
struct Body {
    com: vec2<f32>, v: vec2<f32>, w: f32, cw: f32, cv: vec2<f32>,
    wm: f32, wi: f32, im: f32, ii: f32, rim: f32, first: u32, count: u32, pad: u32,
    grip: vec4<u32>,
}

// The terrain word per cell: 0 open, 1 ground, slot + 2 a body (bodies.wgsl).
@group(0) @binding(2) var<storage, read_write> solid: array<u32>;
@group(0) @binding(3) var<storage, read_write> kind: array<u32>;
@group(0) @binding(4) var<storage, read_write> bodies: array<Body>;
// friction.wgsl's rows, grain sums and impulses; the region grip_layout.wgsl lays out from cfg.c in fr.
@group(0) @binding(5) var<storage, read_write> fr: array<f32>;
@group(0) @binding(6) var<storage, read_write> gsum: array<atomic<i32>>;
@group(0) @binding(7) var<storage, read_write> acc: array<f32>;
// bodies.wgsl's force sums: force x, y, N, torque N m, wet faces, at FN.
@group(0) @binding(8) var<storage, read_write> forces: array<atomic<i32>>;

const FN: f32 = 1024.0;
// Fastest a body's point moves, m/s (couple.wgsl MAX_SPEED).
const MAX_GRIP_SPEED: f32 = 30.0;

fn grip_at() -> u32 { return cfg.c; }
fn grip_sums() -> u32 { return 5u * P.ncell; }
fn finite(x: f32) -> f32 { return select(0.0, x, abs(x) < 1e30); }

fn word(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0u; }
    return solid[u32(j) * P.nx + u32(i)];
}
fn matter(i: i32, j: i32) -> bool {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return false; }
    return kind[u32(j) * P.nx + u32(i)] == MATTER;
}

// Per body slot: its centre, velocity, spin and mobilities into the rows, its sums and face count at zero.
@compute @workgroup_size(256)
fn open(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = idx(id);
    if (b >= GRIP_BODIES) { return; }
    let d = bodies[b];
    let q = P.h * P.h * P.s;
    let o = grip_rec(b);
    fr[o] = finite(d.com.x); fr[o + 1u] = finite(d.com.y);
    fr[o + 2u] = finite(d.v.x); fr[o + 3u] = finite(d.v.y); fr[o + 4u] = finite(d.w);
    fr[o + 5u] = finite(max(d.im, 0.0) * q); fr[o + 6u] = finite(max(d.ii, 0.0) * q);
    fr[o + 7u] = finite(MAX_GRIP_SPEED / max(d.rim, 1e-6));
    for (var k = 0u; k < 2u; k++) {
        for (var n = 0u; n < 3u; n++) {
            fr[grip_c(k, b) + n] = 0.0;
            atomicStore(&gsum[grip_d(k, b) + n], 0);
        }
    }
    atomicStore(&gsum[grip_n(b)], 0);
}

// Per face: the slot + 1 of the body it is on, between a body's cell and an open one or two of one body's cells, else
// 0 (terrain, two bodies, a body and terrain: held, as before); and each body's count of faces against matter.
@compute @workgroup_size(256)
fn mark(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var i1: i32; var j1: i32; var i0: i32; var j0: i32;
    if (f < nu()) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
    }
    let a = word(i0, j0); let b = word(i1, j1);
    var s = 0u; var wet = false;
    if (a >= 2u && b == 0u) { s = a - 1u; wet = matter(i1, j1); }
    else if (b >= 2u && a == 0u) { s = b - 1u; wet = matter(i0, j0); }
    else if (a >= 2u && a == b) { s = a - 1u; }
    if (s > GRIP_BODIES) { s = 0u; }
    if (s != 0u && bodies[s - 1u].grip.x == 0u) { s = 0u; }
    fr[grip_at() + f] = f32(s);
    if (wet && s != 0u) { atomicAdd(&gsum[grip_n(s - 1u)], 1); }
}

fn nn() -> u32 { return (P.nx + 1u) * (P.ny + 1u); }
// The cell row (i, j)'s impulse as it moves a u face (side 0) or a v face (side 1), with its isotropic correction, as
// friction.wgsl `apply` sums it; 0 off the grid.
fn cell_row(i: i32, j: i32, side: u32) -> f32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0.0; }
    let c = u32(j) * P.nx + u32(i);
    let p = acc[P.ncell + nn() + 1u + c];
    return acc[c] + select(-p, p, side == 1u);
}
fn corner_row(i: i32, j: i32) -> f32 { return acc[P.ncell + u32(j) * (P.nx + 1u) + u32(i)]; }

// After the friction (and the lock's `after`): each body face's final impulse as a force and torque on its body.
@compute @workgroup_size(256)
fn push(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    let s = u32(fr[grip_at() + f]);
    if (s == 0u || s > GRIP_BODIES) { return; }
    var lam: f32;
    if (f < nu()) {
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        lam = cell_row(i - 1, j, 0u) - cell_row(i, j, 0u) + corner_row(i, j) - corner_row(i, j + 1);
    } else {
        let e = f - nu();
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        lam = -cell_row(i, j - 1, 1u) + cell_row(i, j, 1u) + corner_row(i, j) - corner_row(i + 1, j);
    }
    let push = finite(-lam * P.h * P.h * P.s / P.dt);
    if (push == 0.0) { return; }
    let o = grip_rec(s - 1u);
    let g = grip_g(f, vec2<f32>(fr[o], fr[o + 1u]));
    let b = 4u * (s - 1u);
    atomicAdd(&forces[b], i32(round(g.x * push * FN)));
    atomicAdd(&forces[b + 1u], i32(round(g.y * push * FN)));
    atomicAdd(&forces[b + 2u], i32(round(g.z * push * FN)));
}
