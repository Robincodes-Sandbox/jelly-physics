// The viscous rows' faces (ADR 0039), shared by viscosity.wgsl and viscosity_mg.wgsl: where a face sits on its
// component's lattice and whether it touches terrain. Both bind the cell kinds as `kind`.
fn kind_at(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return AIR; }
    return kind[u32(j) * P.nx + u32(i)];
}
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
fn wall(f: u32) -> bool {
    let l = lattice(f);
    let b = behind(f, l);
    return kind_at(b.x, b.y) == SOLID || kind_at(l.x, l.y) == SOLID;
}

