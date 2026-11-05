// Implicit viscosity for thick liquids, jp-matter's viscosity.rs on the GPU (ADR 0039): backward Euler on each
// velocity component, rho u* + k sum mu (u* - u_n) = rho u, k = dt / h^2, over the faces of liquid whose viscosity
// passes viscosity_min_pa_s. A neighbour face on terrain holds zero (no slip); one outside the viscous liquid is left
// out (stress free). Red-black Gauss-Seidel in place: faces of a component with (i + j) even, then odd, both
// components in one dispatch since their rows never meet.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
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
// Per face: [viscosity, 0 where the face is not solved | velocity before the solve | the residual, debug only].
@group(0) @binding(10) var<storage, read_write> fv: array<f32>;
// Per material id, as viscosity_mu.wgsl reads them; slot 0 holds (the minimum, the reference density, the scale of
// the second sum, _).
@group(0) @binding(11) var<storage, read_write> mats: array<vec4<f32>>;

const VFX: f32 = 4096.0;

fn nf() -> u32 { return nu() + nv(); }
fn kind_at(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return AIR; }
    return kind[u32(j) * P.nx + u32(i)];
}
// A matter cell's viscosity, the mass-weighted mean of its particles' (grid.rs); negative where it is not matter.
fn cell_mu(i: i32, j: i32) -> f32 {
    if (kind_at(i, j) != MATTER) { return -1.0; }
    let c = u32(j) * P.nx + u32(i);
    let m = f32(count[c]) + f32(cell[c]) / FX;
    let sum = f32(atomicLoad(&vsum[2u * c])) / VFX + f32(atomicLoad(&vsum[2u * c + 1u])) / mats[0].z;
    return select(0.0, sum / m, m > 0.0);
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
// round it. `sweep` takes the 4 k mu back off.
@compute @workgroup_size(256)
fn stiff(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    let mu = face_mu(f);
    if (mu == 0.0) { return; }
    let k = P.dt / (P.h * P.h);
    wf[f] = mats[0].y / (mats[0].y / wf[f] + 4.0 * k * mu);
}

// Each face's viscosity and its velocity before the solve.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    fv[f] = face_mu(f);
    fv[nf() + f] = vel[f];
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

// A solved face's row as (sum, diagonal): its value is sum / diagonal once its neighbours hold still.
fn row(f: u32, mu: f32, l: vec4<i32>) -> vec2<f32> {
    let k = P.dt / (P.h * P.h);
    let rho = mats[0].y / wf[f] - 4.0 * k * mu;
    var diag = rho;
    var sum = rho * fv[nf() + f];
    let base = i32(f) - (l.y * l.z + l.x);
    var di = array<i32, 4>(-1, 1, 0, 0);
    var dj = array<i32, 4>(0, 0, -1, 1);
    for (var n = 0; n < 4; n++) {
        let i = l.x + di[n];
        let j = l.y + dj[n];
        if (i < 0 || j < 0 || i >= l.z || j >= l.w) { continue; }
        let g = u32(base + j * l.z + i);
        let mg = fv[g];
        if (mg > 0.0) {
            let c = k * 0.5 * (mu + mg);
            diag += c;
            sum += c * vel[g];
        } else if (wall(g)) {
            // No slip at the terrain's face. Along the wall (u above or below, v beside) the neighbour's position is
            // a cell inside the terrain but the wall is half a cell away: the ghost holds -u, twice the pull. Across
            // it the neighbour is the wall's own face, holding zero a cell away.
            let along = (f < nu()) == (n >= 2);
            diag += k * mu * select(1.0, wall_pull(f, l, base, n), along);
        }
    }
    return vec2<f32>(sum, diag);
}

// One colour of a sweep: the faces with (i + j) % 2 == cfg.a take the value their row asks of their neighbours'.
@compute @workgroup_size(256)
fn sweep(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    let mu = fv[f];
    if (mu == 0.0) { return; }
    let l = lattice(f);
    if (u32(l.x + l.y) % 2u != cfg.a) { return; }
    let r = row(f, mu, l);
    vel[f] = r.x / r.y;
}

// Debug only (the energy ledger, pixel-game-4#161): each solved face's residual, sum - diagonal u, in kg/m^3 m/s,
// into fv's third part, 0 on faces not solved. Writes nothing the substep reads.
@compute @workgroup_size(256)
fn residual(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nf()) { return; }
    let mu = fv[f];
    var r = 0.0;
    if (mu != 0.0) {
        let w = row(f, mu, lattice(f));
        r = w.x - w.y * vel[f];
    }
    fv[2u * nf() + f] = r;
}
