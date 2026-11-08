// Bodies in the grains' friction rows (ADR 0121), cfg.b 1 with `matter.body_friction`: a body's face in a row takes
// the body's velocity there, as the rows of two colours back left it, and the row's stiffness has the body's mobility
// in it, times the body's faces against matter (mass splitting), so the rows of one colour cannot overshoot it
// together. The rows' j dp go into the body's sums; grip.wgsl gives the final impulses to the body's force.

// Most one row adds to a body's sum at once, impulse units: the integer sums stay far from overflow.
const GRIP_MOST: f32 = 1e4;
// Fastest a body's point moves in the sweeps, m/s, couple.wgsl's MAX_SPEED.
const MAX_GRIP_SPEED: f32 = 30.0;

fn grip_at() -> u32 { return load_at() + 2u * P.ncell; }
fn grip_sums() -> u32 { return 5u * P.ncell; }

// Slot + 1 of the body face f is on, 0 for none or with the bodies off.
fn grip_body(f: u32) -> u32 {
    if (cfg.b == 0u || f == NONE) { return 0u; }
    return u32(fr[grip_at() + f]);
}
fn grip_com(b: u32) -> vec2<f32> { let o = grip_rec(b); return vec2<f32>(fr[o], fr[o + 1u]); }

// Body b's velocity and spin as colour cfg.a's rows see it: its own at the substep's start less what the rows' folded
// impulses took from it, its speed and spin bounded as couple.wgsl bounds them.
fn grip_v(b: u32) -> vec3<f32> {
    let o = grip_rec(b); let c = grip_c(cfg.a & 1u, b);
    let m = vec3<f32>(fr[o + 5u], fr[o + 5u], fr[o + 6u]);
    var v = vec3<f32>(fr[o + 2u], fr[o + 3u], fr[o + 4u]) - m * vec3<f32>(fr[c], fr[c + 1u], fr[c + 2u]);
    let s = length(v.xy);
    if (!(s < 1e30) || !(abs(v.z) < 1e30)) { return vec3<f32>(0.0); }
    let most = fr[o + 7u];
    return vec3<f32>(select(v.xy, v.xy * (MAX_GRIP_SPEED / s), s > MAX_GRIP_SPEED), clamp(v.z, -most, most));
}
// The velocity a body face has in the sweeps.
fn grip_velf(f: u32, b: u32) -> f32 { return dot(grip_g(f, grip_com(b - 1u)), grip_v(b - 1u)); }

// The row's first body, slot + 1, 0 for none.
fn grip_row(o: Row) -> u32 {
    for (var n = 0u; n < 4u; n++) {
        let b = grip_body(o.f[n]);
        if (b > 0u) { return b; }
    }
    return 0u;
}

// j of the row over body b's faces in it, with the row's signs, or the isotropic coordinate's (`p`).
fn grip_j(o: Row, b: u32, p: bool) -> vec3<f32> {
    var j = vec3<f32>(0.0);
    let com = grip_com(b - 1u);
    for (var n = 0u; n < 4u; n++) {
        if (grip_body(o.f[n]) != b) { continue; }
        let c = select(o.c[n], select(-o.c[n], o.c[n], n >= 2u), p);
        j += c * grip_g(o.f[n], com);
    }
    return j;
}

// The body's share of the row's stiffness: its faces against matter times j W j^T.
fn grip_stiff(o: Row, b: u32, p: bool) -> f32 {
    if (b == 0u) { return 0.0; }
    let j = grip_j(o, b, p);
    let r = grip_rec(b - 1u);
    let n = f32(max(atomicLoad(&gsum[grip_n(b - 1u)]), 1));
    return n * (fr[r + 5u] * (j.x * j.x + j.y * j.y) + fr[r + 6u] * j.z * j.z);
}

// The row's impulse dp into its body's sum k.
fn grip_add(o: Row, b: u32, p: bool, dp: f32, k: u32) {
    if (b == 0u || dp == 0.0 || !(abs(dp) < 1e30)) { return; }
    let t = clamp(grip_j(o, b, p) * dp, vec3<f32>(-GRIP_MOST), vec3<f32>(GRIP_MOST)) * GFX;
    let d = grip_d(k, b - 1u);
    atomicAdd(&gsum[d], i32(round(t.x)));
    atomicAdd(&gsum[d + 1u], i32(round(t.y)));
    atomicAdd(&gsum[d + 2u], i32(round(t.z)));
}

// At a sweep's start, lane b: the last colour's sums into the copy the next colour reads, and that sum emptied for it.
// This colour reads and adds to the other copies, so no lane of the dispatch races the fold.
fn grip_fold(b: u32) {
    if (cfg.b == 0u || b >= GRIP_BODIES) { return; }
    let k = cfg.a & 1u; let n = k ^ 1u;
    let was = grip_c(k, b); let to = grip_c(n, b); let d = grip_d(n, b);
    for (var q = 0u; q < 3u; q++) {
        fr[to + q] = fr[was + q] + f32(atomicLoad(&gsum[d + q])) / GFX;
        atomicStore(&gsum[d + q], 0);
    }
}
