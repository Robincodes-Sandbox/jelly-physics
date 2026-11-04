// Conjugate gradients over the fine level's MATTER cells, run over its active tiles. Every kernel writes zero to the
// non-MATTER cells of the tiles it runs on, so a dot over active tiles sees only MATTER. scal: 0 sigma, 1 d.q,
// 2 sigma new, 4 to 6 diagnosis (`roll`).
// The fine level's coefficients (tiles.wgsl `coefs`): (diag, minus the weight to the right, minus the weight above,
// matter).
@group(0) @binding(2) var<storage, read_write> coef: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> scal: array<f32>;
@group(0) @binding(4) var<storage, read_write> x: array<f32>;
@group(0) @binding(5) var<storage, read_write> r: array<f32>;
@group(0) @binding(6) var<storage, read_write> z: array<f32>;
@group(0) @binding(7) var<storage, read_write> d: array<f32>;
@group(0) @binding(8) var<storage, read_write> q: array<f32>;
@group(0) @binding(9) var<storage, read_write> b: array<f32>;
@group(0) @binding(10) var<storage, read_write> list: array<u32>;
@group(0) @binding(11) var<storage, read_write> flags: array<u32>;
// The dots' per-tile partials (reduce.wgsl).
@group(0) @binding(12) var<storage, read_write> part: array<f32>;

fn matter(c: u32) -> bool { return coef[c].w > 0.5; }

fn own(w: vec3<u32>, li: u32) -> u32 { return tile_cell(list[w.x], li, cfg.nx, cfg.ny); }

fn pick(c: u32, which: u32) -> f32 { return select(x[c], d[c], which == 1u); }

// (A v)_c for v = x (which 0) or d (which 1). The neighbours are summed in the order the unit Laplacian summed them,
// right, left, above, below, so weights of exactly 1 give the same bits.
fn lap(c: u32, which: u32) -> f32 {
    let i = c % cfg.nx; let j = c / cfg.nx;
    let k = coef[c];
    var off = 0.0;
    if (i + 1u < cfg.nx && matter(c + 1u)) { off += -k.y * pick(c + 1u, which); }
    if (i > 0u && matter(c - 1u)) { off += -coef[c - 1u].y * pick(c - 1u, which); }
    if (j + 1u < cfg.ny && matter(c + cfg.nx)) { off += -k.z * pick(c + cfg.nx, which); }
    if (j > 0u && matter(c - cfg.nx)) { off += -coef[c - cfg.nx].z * pick(c - cfg.nx, which); }
    return k.x * pick(c, which) - off;
}

// Cold (cfg.b = 0): x = 0, r = b. Warm (cfg.b = 1): x keeps the last substep's solution where its tile was active
// then and is zeroed elsewhere; `start_r` then forms r.
@compute @workgroup_size(256)
fn start(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    let m = matter(c);
    if (!m || cfg.b == 0u || (flags[list[w.x]] & 2u) == 0u) { x[c] = 0.0; }
    r[c] = select(0.0, b[c], m);
}

// r = b - A x
@compute @workgroup_size(256)
fn start_r(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE || !matter(c)) { return; }
    r[c] = b[c] - lap(c, 0u);
}

// q = A d, and the tile's d.q into part[tile] as `dot1` would sum it, so d.q takes `dot2` alone. A body's term goes
// into q after this; with bodies, `dot1` sums the tile again after it (`Hooks::redot`).
@compute @workgroup_size(256)
fn apply(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = list[w.x];
    let c = tile_cell(t, li, cfg.nx, cfg.ny);
    var s = 0.0;
    if (c != NONE) {
        let m = matter(c);
        let v = select(0.0, lap(c, 1u), m);
        q[c] = v;
        if (m) { s = d[c] * v; }
    }
    sh[li] = s;
    workgroupBarrier();
    tree(li);
    if (li == 0u && t != NONE) { part[t] = sh[0]; }
}

// x += alpha d, r -= alpha q. cfg.a = 2 is the solve's last step, which no `roll` follows: one thread takes its
// part of the diagnosis, d.q's breakdown and |alpha|, as no other thread here writes scal.
@compute @workgroup_size(256)
fn step_x(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (cfg.a == 2u && w.x == 0u && li == 0u) {
        if (!(scal[1] > 0.0)) { let s = select(7u, 4u, cfg.b == 1u); scal[s] += 1.0; }
        scal[5] = max(scal[5], abs(select(0.0, scal[0] / scal[1], scal[1] != 0.0)));
    }
    let c = own(w, li);
    if (c == NONE || !matter(c)) { return; }
    // A preconditioner that is not quite SPD in f32 can give d.q or r.z at or below zero: CG has broken down, and
    // stepping on would move x along d by any amount. No step then.
    let alpha = select(0.0, scal[0] / scal[1], scal[1] > 0.0 && scal[0] > 0.0);
    x[c] += alpha * d[c];
    r[c] -= alpha * q[c];
}

// d = z + beta d; cfg.a = 1 is the first direction (beta 0).
@compute @workgroup_size(256)
fn direction(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    // After a breakdown, restart from z alone.
    var beta = select(0.0, scal[2] / scal[0], scal[0] > 0.0 && scal[2] > 0.0);
    if (cfg.a == 1u) { beta = 0.0; }
    d[c] = select(0.0, z[c] + beta * d[c], matter(c));
}

// Also counts breakdowns into scal[4] (the warm solve, b1) or 7 (the cold, b2) and keeps the largest |alpha| and |beta| in 5 and 6, for diagnosis
// (`GpuMatter::solver_scalars`); nothing reads them back in a run. The last iteration has no roll and no new r.z:
// its `step_x` counts d.q's breakdown and its alpha.
@compute @workgroup_size(1)
fn roll() {
    if (!(scal[1] > 0.0) || !(scal[2] >= 0.0)) { let s = select(7u, 4u, cfg.b == 1u); scal[s] += 1.0; }
    scal[5] = max(scal[5], abs(select(0.0, scal[0] / scal[1], scal[1] != 0.0)));
    scal[6] = max(scal[6], abs(select(0.0, scal[2] / scal[0], scal[0] != 0.0)));
    scal[0] = scal[2];
}
