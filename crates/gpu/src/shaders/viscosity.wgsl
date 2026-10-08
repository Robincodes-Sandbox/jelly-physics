// Implicit viscosity for thick liquids, jp-matter's viscosity.rs on the GPU (ADR 0039): backward Euler on each
// velocity component, rho u* + k sum mu (u* - u_n) = rho u, k = dt / h^2, over the faces of liquid whose viscosity
// passes viscosity_min_pa_s. A neighbour face on terrain holds zero (no slip); one outside the viscous liquid is left
// out (stress free). This module finds the faces and their viscosity; viscosity_mg.wgsl builds the rows and the
// shared multigrid-preconditioned CG solves them (ADR 0048 stage B).
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> count: array<u32>;
@group(0) @binding(4) var<storage, read_write> kind: array<u32>;
@group(0) @binding(5) var<storage, read_write> cell: array<i32>;
// The scatter's sums, [u weight | u momentum | v weight | v momentum | ...] (p2g.wgsl): a face with weight has matter.
@group(0) @binding(6) var<storage, read_write> acc: array<i32>;
// Per face, the reference density over the face's (mix.wgsl `weights`), over rho + 4 k mu where viscous (`stiff`).
@group(0) @binding(7) var<storage, read_write> wf: array<f32>;
@group(0) @binding(8) var<storage, read_write> vel: array<f32>;
// Per cell, two sums of mass times viscosity, masses relative to the reference's pixel (viscosity_mu.wgsl): the
// particles up to SPLIT Pa s at VFX, those above at mats[0].z.
@group(0) @binding(9) var<storage, read_write> vsum: array<atomic<i32>>;
// Per face: its viscosity, 0 where the face is not solved.
@group(0) @binding(10) var<storage, read_write> fv: array<f32>;
// Per material id, as viscosity_mu.wgsl reads them; slot 0 holds (the minimum, the reference density, the scale of
// the second sum, _).
@group(0) @binding(11) var<storage, read_write> mats: array<vec4<f32>>;

const VFX: f32 = 4096.0;

fn nf() -> u32 { return nu() + nv(); }
// A matter cell's viscosity, the mass-weighted mean of its particles' (grid.rs); negative where it is not matter.
fn cell_mu(i: i32, j: i32) -> f32 {
    if (kind_at(i, j) != MATTER) { return -1.0; }
    let c = u32(j) * P.nx + u32(i);
    let m = f32(count[c]) + f32(cell[c]) / FX;
    let sum = f32(atomicLoad(&vsum[2u * c])) / VFX + f32(atomicLoad(&vsum[2u * c + 1u])) / mats[0].z;
    return select(0.0, sum / m, m > 0.0);
}
// A face's viscosity, the mean over the matter cells beside it, where it passes the minimum, the face holds matter
// and touches no terrain; else 0 (not solved).
fn face_mu(f: u32) -> f32 {
    let l = lattice(f);
    let b = behind(f, l);
    let ma = cell_mu(b.x, b.y);
    let mb = cell_mu(l.x, l.y);
    var mu = 0.0;
    if (ma >= 0.0 && mb >= 0.0) { mu = 0.5 * (ma + mb); } else { mu = max(ma, mb); }
    let weight = select(acc[2u * nu() + f - nu()], acc[f], f < nu());
    return select(0.0, mu, !wall(f) && weight > 0 && mu >= mats[0].x);
}

// Before the projection (ADR 0047): a solved face's weight in the pressure solve becomes 1 / (rho + 4 k mu), the
// diagonal of its viscous row, so the projection sees what the viscosity will resist. Inside one liquid the factor is
// uniform and only scales the pressure; where tar meets gravel or water, the stiff side holds and the thin side goes
// round it. `rows` takes the 4 k mu back off.
@compute @workgroup_size(256)
fn stiff(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    let mu = face_mu(f);
    if (mu == 0.0) { return; }
    let k = P.dt / (P.h * P.h);
    wf[f] = mats[0].y / (mats[0].y / wf[f] + 4.0 * k * mu);
}

// Each face's viscosity, after the projection.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    fv[f] = face_mu(f);
}
