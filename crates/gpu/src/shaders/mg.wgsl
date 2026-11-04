// The multigrid V-cycle that preconditions the pressure solve (after McAdams et al. 2010), as `jp-matter`'s
// (ADR 0008): coarse levels aggregate 2 x 2 cells and their operator is the Galerkin product R A P with
// piecewise-constant P and R = P^T, read off the finer level's coefficients. Air (Dirichlet) and solid (Neumann)
// boundaries carry down with no special case. Each level holds (diag, ax, ay, matter) per cell: ax couples a cell to
// its right neighbour, ay to the one above. Restriction sums the children's residuals; prolongation adds the parent's
// value times `mgk`; Jacobi sweeps the same number before and after, so the cycle stays symmetric for CG.
// Each level binds two sets: (b, src y, dst x, res r, coarse = coarser b) and (b, src x, dst y, res r, coarse =
// coarser y); the ping-pong between x and y is which set is bound. Every kernel but `coarsen` and `bottom` runs over
// active tiles only: `list` is this level's, `listc` the coarser level's. Cells outside active tiles keep stale
// values that nothing reads, since every coupling to a non-MATTER cell is zero.
@group(0) @binding(2) var<storage, read_write> coef: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> kindc: array<u32>;
@group(0) @binding(4) var<storage, read_write> b: array<f32>;
@group(0) @binding(5) var<storage, read_write> src: array<f32>;
@group(0) @binding(6) var<storage, read_write> dst: array<f32>;
@group(0) @binding(7) var<storage, read_write> res: array<f32>;
@group(0) @binding(8) var<storage, read_write> coarse: array<f32>;
@group(0) @binding(9) var<storage, read_write> list: array<u32>;
@group(0) @binding(10) var<storage, read_write> listc: array<u32>;
@group(0) @binding(11) var<storage, read_write> coefc: array<vec4<f32>>;

fn matter(c: u32) -> bool { return coef[c].w > 0.5; }

// (A v)_c for v = src (which 0) or dst (which 1).
fn apply_at(c: u32, which: u32) -> f32 {
    let i = c % cfg.nx; let j = c / cfg.nx;
    let k = coef[c];
    var s = k.x * pick(c, which);
    if (i + 1u < cfg.nx) { s += k.y * pick(c + 1u, which); }
    if (i > 0u) { s += coef[c - 1u].y * pick(c - 1u, which); }
    if (j + 1u < cfg.ny) { s += k.z * pick(c + cfg.nx, which); }
    if (j > 0u) { s += coef[c - cfg.nx].z * pick(c - cfg.nx, which); }
    return s;
}

fn pick(c: u32, which: u32) -> f32 { return select(src[c], dst[c], which == 1u); }

fn inv_diag(c: u32) -> f32 { let d = coef[c].x; return select(0.0, 1.0 / d, d > 0.0); }

fn sweep_cell(c: u32) {
    if (!matter(c)) { dst[c] = 0.0; return; }
    dst[c] = src[c] + P.omega * (b[c] - apply_at(c, 0u)) * inv_diag(c);
}

fn first_cell(c: u32) {
    if (!matter(c)) { dst[c] = 0.0; return; }
    dst[c] = P.omega * b[c] * inv_diag(c);
}

// The coarser level's coefficients and kinds, cfg.c by cfg.d: a coupling between two children of one aggregate
// folds into its diagonal twice (both off-diagonal entries), one across aggregates adds to theirs.
@compute @workgroup_size(256)
fn coarsen(@builtin(global_invocation_id) id: vec3<u32>) {
    let cc = idx(id);
    if (cc >= cfg.c * cfg.d) { return; }
    let ci = cc % cfg.c; let cj = cc / cfg.c;
    var k = vec4<f32>(0.0);
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let i = 2u * ci + x; let j = 2u * cj + y;
            if (i >= cfg.nx || j >= cfg.ny) { continue; }
            let f = coef[j * cfg.nx + i];
            if (f.w < 0.5) { continue; }
            k.x += f.x;
            k.w = 1.0;
            if (x == 0u) { k.x += 2.0 * f.y; } else { k.y += f.y; }
            if (y == 0u) { k.x += 2.0 * f.z; } else { k.z += f.z; }
        }
    }
    coefc[cc] = k;
    kindc[cc] = select(AIR, MATTER, k.w > 0.5);
}

fn own(w: vec3<u32>, li: u32) -> u32 { return tile_cell(list[w.x], li, cfg.nx, cfg.ny); }

// dst = omega b / diag: a sweep from zero.
@compute @workgroup_size(256)
fn first(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c != NONE) { first_cell(c); }
}

// dst = src + omega (b - A src) / diag
@compute @workgroup_size(256)
fn sweep(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c != NONE) { sweep_cell(c); }
}

// `sweep` as the fine level's last, with the tile's z.r (dst.b, b being CG's r) into the solver's scal[PART + tile]
// as `dot1` would sum it, so CG's r.z takes `dot2` alone. Bound with the scalars in `res`'s slot (solve.rs `s_dot`):
// a sweep never reads res, and a buffer of its own would be an eleventh binding.
@compute @workgroup_size(256)
fn sweep_dot(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = list[w.x];
    let c = tile_cell(t, li, cfg.nx, cfg.ny);
    var s = 0.0;
    if (c != NONE) {
        sweep_cell(c);
        if (matter(c)) { s = dst[c] * b[c]; }
    }
    sh[li] = s;
    workgroupBarrier();
    tree(li);
    if (li == 0u && t != NONE) { res[PART + t] = sh[0]; }
}

// res = b - A src
@compute @workgroup_size(256)
fn residual(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    res[c] = select(0.0, b[c] - apply_at(c, 0u), matter(c));
}

// coarse = the sum of the children's residuals, over the coarser level's active tiles. A MATTER coarse cell's
// children all lie in one fine tile (tiles are even), which is active, so their residuals are fresh.
@compute @workgroup_size(256)
fn restrict_residual(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let cc = tile_cell(listc[w.x], li, cfg.c, cfg.d);
    if (cc == NONE) { return; }
    if (coefc[cc].w < 0.5) { coarse[cc] = 0.0; return; }
    let ci = cc % cfg.c; let cj = cc / cfg.c;
    var s = 0.0;
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let i = 2u * ci + x; let j = 2u * cj + y;
            if (i < cfg.nx && j < cfg.ny) { s += res[j * cfg.nx + i]; }
        }
    }
    coarse[cc] = s;
}

// dst += mgk coarse[parent]
@compute @workgroup_size(256)
fn prolong(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE || !matter(c)) { return; }
    let i = c % cfg.nx; let j = c / cfg.nx;
    dst[c] += P.mgk * coarse[(j / 2u) * cfg.c + i / 2u];
}

// The coarsest level in one workgroup: a sweep from zero into dst, then cfg.a pairs of sweeps (dst to src to dst).

@compute @workgroup_size(256)
fn bottom(@builtin(local_invocation_id) l: vec3<u32>) {
    for (var c = l.x; c < cfg.n; c += 256u) { first_cell(c); }
    storageBarrier();
    for (var k = 0u; k < cfg.a; k++) {
        for (var c = l.x; c < cfg.n; c += 256u) {
            src[c] = select(0.0, dst[c] + P.omega * (b[c] - apply_at(c, 1u)) * inv_diag(c), matter(c));
        }
        storageBarrier();
        for (var c = l.x; c < cfg.n; c += 256u) { sweep_cell(c); }
        storageBarrier();
    }
}
