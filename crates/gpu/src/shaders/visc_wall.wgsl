// The viscous rows' walls, shared by viscosity.wgsl and bodyvisc.wgsl, which both declare `fv`, `count` and `solid`.
// A wall face is ground or a body (the terrain word of a cell: 0 open, 1 ground, slot + 2 a body). Ground holds zero;
// a body's face holds the body's velocity at the wall, v + w x r, from the body's row at fv's tail, which the sweeps
// and bodyvisc.wgsl's `vbody` solve in turn (block Gauss-Seidel, the body one unknown of three).

fn nf() -> u32 { return nu() + nv(); }
// The face's lattice position and the two cells beside it: u faces (i, j) between (i - 1, j) and (i, j), v faces
// between (i, j - 1) and (i, j). Returns (i, j, lattice width, lattice height).
fn lattice(f: u32) -> vec4<i32> {
    if (f < nu()) { return vec4<i32>(i32(f % (P.nx + 1u)), i32(f / (P.nx + 1u)), i32(P.nx + 1u), i32(P.ny)); }
    let e = f - nu();
    return vec4<i32>(i32(e % P.nx), i32(e / P.nx), i32(P.nx), i32(P.ny + 1u));
}
fn behind(f: u32, l: vec4<i32>) -> vec2<i32> {
    return select(vec2<i32>(l.x, l.y - 1), vec2<i32>(l.x - 1, l.y), f < nu());
}

// The pull of a terrain face along the flow, in units of k mu. Twice the cell's where the liquid above is solved too
// (the ghost holds -u). A film on the floor thinner than a cell (no solved face above) shears across its own
// thickness H, not the cell's: lubrication's wall stress 3 mu u / H^2, H the fill of the two cells beside the face
// at four particles a full cell, held to a quarter cell at least.
fn wall_pull(f: u32, l: vec4<i32>, base: i32, n: i32) -> f32 {
    if (f >= nu() || n != 2) { return 2.0; }
    if (l.y + 1 < l.w && fv[u32(base + (l.y + 1) * l.z + l.x)] > 0.0) { return 2.0; }
    let b = behind(f, l);
    var full = 0.0;
    for (var s = 0; s < 2; s++) {
        let i = select(l.x, b.x, s == 0);
        if (i >= 0 && i < i32(P.nx)) { full += f32(count[u32(l.y) * P.nx + u32(i)]); }
    }
    let phi = clamp(full / 8.0, 0.25, 1.0);
    return max(2.0, 3.0 / (phi * phi));
}

// A body's row in fv's tail, after the faces' three parts: the centre of mass, the velocity and spin the sweeps see,
// those before the solve, and bodyvisc.wgsl's sum a j j^T (six), two spare.
const BODY_ROW: u32 = 16u;
fn body_row(b: u32) -> u32 { return 3u * nf() + BODY_ROW * b; }

fn word_at(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0u; }
    return solid[u32(j) * P.nx + u32(i)];
}
// Whose wall a face is: the larger word of its two cells, a body's slot + 2 where one of them is a body.
fn owner(g: u32) -> u32 {
    let l = lattice(g);
    let b = behind(g, l);
    return max(word_at(b.x, b.y), word_at(l.x, l.y));
}
fn face_pos(f: u32) -> vec2<f32> {
    let l = lattice(f);
    let o = vec2<f32>(P.ox, P.oy);
    if (f < nu()) { return o + vec2<f32>(f32(l.x), f32(l.y) + 0.5) * P.h; }
    return o + vec2<f32>(f32(l.x) + 0.5, f32(l.y)) * P.h;
}
// The link between solved face f and body b's wall through neighbour g: the face's direction and r x it, r from the
// centre of mass to where the wall is, g itself across the wall, half way between f and g along it. The wall's
// velocity in f's component is j . (v, w).
fn link_j(f: u32, g: u32, along: bool, b: u32) -> vec3<f32> {
    let pg = face_pos(g);
    let at = select(pg, 0.5 * (face_pos(f) + pg), along);
    let r = at - vec2<f32>(fv[body_row(b)], fv[body_row(b) + 1u]);
    return select(vec3<f32>(0.0, 1.0, r.x), vec3<f32>(1.0, 0.0, -r.y), f < nu());
}
fn body_x(b: u32) -> vec3<f32> {
    let o = body_row(b);
    return vec3<f32>(fv[o + 2u], fv[o + 3u], fv[o + 4u]);
}
