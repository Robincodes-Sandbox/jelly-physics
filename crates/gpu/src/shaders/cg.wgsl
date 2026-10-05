// Conjugate gradients over the fine level's MATTER cells, run over its active tiles. Every kernel writes zero to the
// non-MATTER cells of the tiles it runs on, so a dot over active tiles sees only MATTER. scal: 0 sigma, 1 d.q,
// 2 sigma new.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> scal: array<f32>;
@group(0) @binding(4) var<storage, read_write> x: array<f32>;
@group(0) @binding(5) var<storage, read_write> r: array<f32>;
@group(0) @binding(6) var<storage, read_write> z: array<f32>;
@group(0) @binding(7) var<storage, read_write> d: array<f32>;
@group(0) @binding(8) var<storage, read_write> q: array<f32>;
@group(0) @binding(9) var<storage, read_write> b: array<f32>;
@group(0) @binding(10) var<storage, read_write> list: array<u32>;
@group(0) @binding(11) var<storage, read_write> flags: array<u32>;

fn kind_l(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(cfg.nx) || j >= i32(cfg.ny)) { return AIR; }
    return kind[u32(j) * cfg.nx + u32(i)];
}

fn own(w: vec3<u32>, li: u32) -> u32 { return tile_cell(list[w.x], li, cfg.nx, cfg.ny); }

fn lap(c: u32) -> f32 {
    let i = i32(c % cfg.nx); let j = i32(c / cfg.nx);
    var dg = 0.0; var off = 0.0;
    let nb = array<vec2<i32>, 4>(vec2(i + 1, j), vec2(i - 1, j), vec2(i, j + 1), vec2(i, j - 1));
    for (var k = 0u; k < 4u; k++) {
        let kk = kind_l(nb[k].x, nb[k].y);
        if (kk == SOLID) { continue; }
        dg += 1.0;
        if (kk == MATTER) { off += x[u32(nb[k].y) * cfg.nx + u32(nb[k].x)]; }
    }
    return dg * x[c] - off;
}

// Cold (cfg.b = 0): x = 0, r = b. Warm (cfg.b = 1): x keeps the last substep's solution where its tile was active
// then and is zeroed elsewhere; `start_r` then forms r.
@compute @workgroup_size(256)
fn start(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    let m = kind[c] == MATTER;
    if (!m || cfg.b == 0u || (flags[list[w.x]] & 2u) == 0u) { x[c] = 0.0; }
    r[c] = select(0.0, b[c], m);
}

// r = b - A x
@compute @workgroup_size(256)
fn start_r(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE || kind[c] != MATTER) { return; }
    r[c] = b[c] - lap(c);
}

// q = A d
@compute @workgroup_size(256)
fn apply(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    if (kind[c] != MATTER) { q[c] = 0.0; return; }
    let i = i32(c % cfg.nx); let j = i32(c / cfg.nx);
    var dg = 0.0; var off = 0.0;
    let nb = array<vec2<i32>, 4>(vec2(i + 1, j), vec2(i - 1, j), vec2(i, j + 1), vec2(i, j - 1));
    for (var k = 0u; k < 4u; k++) {
        let kk = kind_l(nb[k].x, nb[k].y);
        if (kk == SOLID) { continue; }
        dg += 1.0;
        if (kk == MATTER) { off += d[u32(nb[k].y) * cfg.nx + u32(nb[k].x)]; }
    }
    q[c] = dg * d[c] - off;
}

@compute @workgroup_size(256)
fn step_x(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE || kind[c] != MATTER) { return; }
    let alpha = select(0.0, scal[0] / scal[1], scal[1] != 0.0);
    x[c] += alpha * d[c];
    r[c] -= alpha * q[c];
}

// d = z + beta d; cfg.a = 1 is the first direction (beta 0).
@compute @workgroup_size(256)
fn direction(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = own(w, li);
    if (c == NONE) { return; }
    var beta = select(0.0, scal[2] / scal[0], scal[0] != 0.0);
    if (cfg.a == 1u) { beta = 0.0; }
    d[c] = select(0.0, z[c] + beta * d[c], kind[c] == MATTER);
}

@compute @workgroup_size(1)
fn roll() { scal[0] = scal[2]; }
