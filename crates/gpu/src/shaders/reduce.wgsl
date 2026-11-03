// Dot products over the fine level's active tiles in a fixed tree: each tile's workgroup sums its MATTER cells'
// products into part[tile], one workgroup sums the parts of the tiles active now, in tile order, into scal[cfg.a].
// The order never depends on scheduling or on the order of the tile list.
@group(0) @binding(2) var<storage, read_write> a: array<f32>;
@group(0) @binding(3) var<storage, read_write> b: array<f32>;
@group(0) @binding(4) var<storage, read_write> part: array<f32>;
@group(0) @binding(5) var<storage, read_write> scal: array<f32>;
@group(0) @binding(6) var<storage, read_write> kind: array<u32>;
@group(0) @binding(7) var<storage, read_write> list: array<u32>;
@group(0) @binding(8) var<storage, read_write> flags: array<u32>;

var<workgroup> sh: array<f32, 256>;

fn tree(l: u32) {
    for (var st = 128u; st > 0u; st = st >> 1u) {
        if (l < st) { sh[l] += sh[l + st]; }
        workgroupBarrier();
    }
}

@compute @workgroup_size(256)
fn dot1(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = list[w.x];
    let c = tile_cell(t, li, cfg.nx, cfg.ny);
    var s = 0.0;
    if (c != NONE && kind[c] == MATTER) { s = a[c] * b[c]; }
    sh[li] = s;
    workgroupBarrier();
    tree(li);
    if (li == 0u && t != NONE) { part[t] = sh[0]; }
}

// cfg.b tiles in the level.
@compute @workgroup_size(256)
fn dot2(@builtin(local_invocation_index) li: u32) {
    var s = 0.0;
    for (var t = li; t < cfg.b; t += 256u) {
        if ((flags[t] & 1u) == 1u) { s += part[t]; }
    }
    sh[li] = s;
    workgroupBarrier();
    tree(li);
    if (li == 0u) { scal[cfg.a] = sh[0]; }
}
