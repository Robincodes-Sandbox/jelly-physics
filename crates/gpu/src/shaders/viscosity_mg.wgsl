// The viscous rows (ADR 0039) for the shared multigrid-preconditioned CG (solve.rs, ADR 0048 stage B). Both
// components on one lattice of cells, nx + 1 wide: u faces in rows 0 to ny - 1 at their own index, v faces from row
// cfg.b (a multiple of the tile, so no tile and no aggregate of the first four levels holds both), nx wide and
// ny + 1 rows. A lattice cell is MATTER where its face is solved; its row is (diag, minus the coupling to the right,
// minus the coupling above, 1), the multigrid's format, so the CG and the V-cycle need nothing of their own.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> count: array<u32>;
@group(0) @binding(4) var<storage, read_write> wf: array<f32>;
@group(0) @binding(5) var<storage, read_write> vel: array<f32>;
@group(0) @binding(6) var<storage, read_write> fv: array<f32>;
@group(0) @binding(7) var<storage, read_write> mats: array<vec4<f32>>;
@group(0) @binding(8) var<storage, read_write> coef: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> lkind: array<u32>;
// The right-hand side, rho u_n, and the solution, which starts at u_n.
@group(0) @binding(10) var<storage, read_write> lb: array<f32>;
@group(0) @binding(11) var<storage, read_write> lx: array<f32>;

// The face lattice cell c holds, or NONE.
fn face_of(c: u32) -> u32 {
    let w = P.nx + 1u;
    let i = c % w;
    let j = c / w;
    if (j < P.ny) { return c; }
    if (j < cfg.b || j - cfg.b > P.ny || i >= P.nx) { return NONE; }
    return nu() + (j - cfg.b) * P.nx + i;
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

// Each lattice cell's row: rho u* + k sum mu (u* - u_g) = rho u_n over the solved neighbours g, the terrain's pull on
// the diagonal. A neighbour outside the viscous liquid is left out (stress free). The coupling of a pair is
// k (mu_f + mu_g) / 2 from either side, so the matrix is symmetric.
@compute @workgroup_size(256)
fn rows(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= cfg.n) { return; }
    let f = face_of(c);
    if (f == NONE || fv[f] == 0.0) { coef[c] = vec4<f32>(0.0); lkind[c] = AIR; return; }
    let mu = fv[f];
    let l = lattice(f);
    let k = P.dt / (P.h * P.h);
    let rho = mats[0].y / wf[f] - 4.0 * k * mu;
    var diag = rho;
    var right = 0.0;
    var above = 0.0;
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
            let a = k * 0.5 * (mu + mg);
            diag += a;
            if (n == 1) { right = a; }
            if (n == 3) { above = a; }
        } else if (wall(g)) {
            // No slip at the terrain's face. Along the wall (u above or below, v beside) the neighbour's position is
            // a cell inside the terrain but the wall is half a cell away: the ghost holds -u, twice the pull. Across
            // it the neighbour is the wall's own face, holding zero a cell away.
            let along = (f < nu()) == (n >= 2);
            diag += k * mu * select(1.0, wall_pull(f, l, base, n), along);
        }
    }
    coef[c] = vec4<f32>(diag, -right, -above, 1.0);
    lkind[c] = MATTER;
    lb[c] = rho * vel[f];
    lx[c] = vel[f];
}

// The solved faces take the solution.
@compute @workgroup_size(256)
fn out(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= cfg.n || lkind[c] != MATTER) { return; }
    vel[face_of(c)] = lx[c];
}
