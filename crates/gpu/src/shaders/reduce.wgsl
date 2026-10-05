// Dot products in a fixed tree: each workgroup sums 2048 products into a partial, one workgroup sums the partials
// into scal[cfg.a]. The order never depends on scheduling.
@group(0) @binding(2) var<storage, read_write> a: array<f32>;
@group(0) @binding(3) var<storage, read_write> b: array<f32>;
@group(0) @binding(4) var<storage, read_write> part: array<f32>;
@group(0) @binding(5) var<storage, read_write> scal: array<f32>;

var<workgroup> sh: array<f32, 256>;

fn tree(l: u32) {
    for (var st = 128u; st > 0u; st = st >> 1u) {
        if (l < st) { sh[l] += sh[l + st]; }
        workgroupBarrier();
    }
}

@compute @workgroup_size(256)
fn dot1(@builtin(local_invocation_id) l: vec3<u32>, @builtin(workgroup_id) w: vec3<u32>) {
    var s = 0.0;
    let base = w.x * 2048u + l.x;
    for (var j = 0u; j < 8u; j++) {
        let i = base + j * 256u;
        if (i < cfg.n) { s += a[i] * b[i]; }
    }
    sh[l.x] = s;
    workgroupBarrier();
    tree(l.x);
    if (l.x == 0u) { part[w.x] = sh[0]; }
}

@compute @workgroup_size(256)
fn dot2(@builtin(local_invocation_id) l: vec3<u32>) {
    var s = 0.0;
    for (var i = l.x; i < cfg.b; i += 256u) { s += part[i]; }
    sh[l.x] = s;
    workgroupBarrier();
    tree(l.x);
    if (l.x == 0u) { scal[cfg.a] = sh[0]; }
}
