// The multigrid V-cycle that preconditions the pressure solve (after McAdams et al. 2010). Every level's operator is
// the 5-point Laplacian in potential form over its MATTER cells: diag = non-solid neighbours, -1 per MATTER
// neighbour, AIR held at zero. Coarse cells are MATTER if any child is, SOLID if all are. Restriction sums the
// children's residuals (halved: the Galerkin operator of piecewise-constant transfer is twice the rediscretised one);
// prolongation adds the parent's value times `mgk`, the same at both ends, so the cycle stays symmetric for CG.
// Each level binds two sets: (b, src y, dst x, res r, coarse = coarser b) and (b, src x, dst y, res r, coarse =
// coarser y); the ping-pong between x and y is which set is bound. Every kernel but `coarsen` and `bottom` runs over
// active tiles only: `list` is this level's, `listc` the coarser level's. Cells outside active tiles keep stale
// values that nothing reads, since every stencil reads only MATTER neighbours.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> kindc: array<u32>;
@group(0) @binding(4) var<storage, read_write> b: array<f32>;
@group(0) @binding(5) var<storage, read_write> src: array<f32>;
@group(0) @binding(6) var<storage, read_write> dst: array<f32>;
@group(0) @binding(7) var<storage, read_write> res: array<f32>;
@group(0) @binding(8) var<storage, read_write> coarse: array<f32>;
@group(0) @binding(9) var<storage, read_write> list: array<u32>;
@group(0) @binding(10) var<storage, read_write> listc: array<u32>;

fn kind_l(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(cfg.nx) || j >= i32(cfg.ny)) { return AIR; }
    return kind[u32(j) * cfg.nx + u32(i)];
}

// diag in .x, (A src)_c in .y
fn lap(c: u32) -> vec2<f32> {
    let i = i32(c % cfg.nx); let j = i32(c / cfg.nx);
    var d = 0.0; var off = 0.0;
    let nb = array<vec2<i32>, 4>(vec2(i + 1, j), vec2(i - 1, j), vec2(i, j + 1), vec2(i, j - 1));
    for (var q = 0u; q < 4u; q++) {
        let k = kind_l(nb[q].x, nb[q].y);
        if (k == SOLID) { continue; }
        d += 1.0;
        if (k == MATTER) { off += src[u32(nb[q].y) * cfg.nx + u32(nb[q].x)]; }
    }
    return vec2<f32>(d, d * src[c] - off);
}

fn sweep_cell(c: u32) {
    if (kind[c] != MATTER) { dst[c] = 0.0; return; }
    let l = lap(c);
    dst[c] = src[c] + P.omega * (b[c] - l.y) / l.x;
}

fn first_cell(c: u32) {
    if (kind[c] != MATTER) { dst[c] = 0.0; return; }
    let l = lap(c);
    dst[c] = P.omega * b[c] / l.x;
}

// Coarse grid size: cfg.c by cfg.d.
@compute @workgroup_size(256)
fn coarsen(@builtin(global_invocation_id) id: vec3<u32>) {
    let cc = idx(id);
    if (cc >= cfg.c * cfg.d) { return; }
    let ci = cc % cfg.c; let cj = cc / cfg.c;
    var any_matter = false; var all_solid = true;
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let k = kind_l(i32(2u * ci + x), i32(2u * cj + y));
            any_matter = any_matter || k == MATTER;
            all_solid = all_solid && k == SOLID;
        }
    }
    kindc[cc] = select(select(AIR, SOLID, all_solid), MATTER, any_matter);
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

// res = b - A src
@compute @workgroup_size(256)
fn residual(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    res[c] = select(0.0, b[c] - lap(c).y, kind[c] == MATTER);
}

// coarse = half the sum of the children's residuals, over the coarser level's active tiles. A MATTER coarse cell's
// children all lie in one fine tile (tiles are even), which is active, so their residuals are fresh.
@compute @workgroup_size(256)
fn restrict_residual(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let cc = tile_cell(listc[w.x], li, cfg.c, cfg.d);
    if (cc == NONE) { return; }
    if (kindc[cc] != MATTER) { coarse[cc] = 0.0; return; }
    let ci = cc % cfg.c; let cj = cc / cfg.c;
    var s = 0.0;
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let i = 2u * ci + x; let j = 2u * cj + y;
            if (i < cfg.nx && j < cfg.ny) { s += res[j * cfg.nx + i]; }
        }
    }
    coarse[cc] = 0.5 * s;
}

// dst += mgk coarse[parent]
@compute @workgroup_size(256)
fn prolong(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE || kind[c] != MATTER) { return; }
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
            if (kind[c] != MATTER) { src[c] = 0.0; continue; }
            let i = i32(c % cfg.nx); let j = i32(c / cfg.nx);
            var d = 0.0; var off = 0.0;
            let nb = array<vec2<i32>, 4>(vec2(i + 1, j), vec2(i - 1, j), vec2(i, j + 1), vec2(i, j - 1));
            for (var q = 0u; q < 4u; q++) {
                let kk = kind_l(nb[q].x, nb[q].y);
                if (kk == SOLID) { continue; }
                d += 1.0;
                if (kk == MATTER) { off += dst[u32(nb[q].y) * cfg.nx + u32(nb[q].x)]; }
            }
            src[c] = dst[c] + P.omega * (b[c] - (d * dst[c] - off)) / d;
        }
        storageBarrier();
        for (var c = l.x; c < cfg.n; c += 256u) { sweep_cell(c); }
        storageBarrier();
    }
}
