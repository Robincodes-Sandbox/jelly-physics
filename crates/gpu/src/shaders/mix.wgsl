// Liquids of several densities (ADR 0037): each face's weight in the projection, the reference density over the
// face's, as jp-matter's face_rho finds it; and each mixed cell's mean density for the slip. A liquid of the
// reference density alone weighs exactly 1 everywhere, so it solves bit for bit as before.
@group(0) @binding(2) var<storage, read_write> count: array<u32>;
@group(0) @binding(3) var<storage, read_write> kind: array<u32>;
@group(0) @binding(4) var<storage, read_write> acc: array<i32>;
@group(0) @binding(5) var<storage, read_write> cell: array<i32>;
@group(0) @binding(6) var<storage, read_write> wf: array<f32>;
// The cell's density relative to the reference where it is MATTER and holds more than one material, a liquid among
// them, else 0. Grains with only grains have no fluid to settle through: a packing does not sort by density at rest
// (ADR 0075; without this gravel sank through soil and snow by position alone). cfg.e and cfg.d hold the grains, a bit per
// material id, 0 to 31 and 32 to 63.
@group(0) @binding(7) var<storage, read_write> slipc: array<f32>;

// The volume compacted grains in cell c gave up, in pixels (ADR 0096, `p2g.wgsl`).
fn deficit(c: u32) -> f32 { return f32(acc[3u * (nu() + nv()) + c]) / FX; }

// Relative density of cell (i, j) from its particles, mass over volume, 0 with none.
fn rel_at(i: i32, j: i32) -> f32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0.0; }
    let c = u32(j) * P.nx + u32(i);
    let n = count[c];
    if (n == 0u) { return 0.0; }
    let r = 1.0 + f32(cell[c]) / (f32(n) * FX);
    let dv = deficit(c);
    return select(r, r * f32(n) / max(f32(n) - dv, 0.01), dv != 0.0);
}

// From the particle weights on the face where there are any (over a twentieth of one particle's), else from the
// cells beside it.
@compute @workgroup_size(256)
fn weights(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    let nf = nu() + nv();
    if (f >= nf) { return; }
    var w: i32; var d: i32; var ra: f32; var rb: f32;
    if (f < nu()) {
        w = acc[f]; d = acc[2u * nf + f];
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        ra = rel_at(i - 1, j); rb = rel_at(i, j);
    } else {
        let e = f - nu();
        w = acc[2u * nu() + e]; d = acc[2u * nf + nu() + e];
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        ra = rel_at(i, j - 1); rb = rel_at(i, j);
    }
    var rel = max(ra, rb);
    if (f32(w) > 0.05 * FX) { rel = 1.0 + f32(d) / f32(w); } else if (ra > 0.0 && rb > 0.0) { rel = 0.5 * (ra + rb); }
    wf[f] = select(1.0, 1.0 / rel, rel > 0.0);
}

@compute @workgroup_size(256)
fn mixed(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let lo = bitcast<u32>(cell[P.ncell + c]);
    let hi = bitcast<u32>(cell[2u * P.ncell + c]);
    let many = countOneBits(lo) + countOneBits(hi) > 1u;
    let fluid = ((lo & ~cfg.e) | (hi & ~cfg.d)) != 0u;
    slipc[c] = select(0.0, rel_at(i32(c % P.nx), i32(c / P.nx)), many && fluid && kind[c] == MATTER);
    // No viscosity until the viscous module, if it runs, writes the cell's (viscosity_mu.wgsl).
    slipc[P.ncell + c] = 0.0;
    // The deficit for the friction's densities, which cannot bind the scatter (friction.wgsl `rho`).
    cell[3u * P.ncell + c] = acc[3u * (nu() + nv()) + c];
}
