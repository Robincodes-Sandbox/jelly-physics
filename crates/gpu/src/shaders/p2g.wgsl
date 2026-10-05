struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32> }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// [u weight | u momentum | v weight | v momentum], fixed point.
@group(0) @binding(3) var<storage, read_write> acc: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> count: array<atomic<u32>>;

fn scatter(ow: u32, om: u32, w: u32, fx: f32, fy: f32, vel: f32, c: vec2<f32>) {
    let bx = bspline(fx);
    let by = bspline(fy);
    var wx = array<f32, 3>(bx.y, bx.z, bx.w);
    var wy = array<f32, 3>(by.y, by.z, by.w);
    for (var b = 0u; b < 3u; b++) {
        let row = u32(by.x) + b;
        let dy = (f32(row) - fy) * P.h;
        for (var a = 0u; a < 3u; a++) {
            let col = u32(bx.x) + a;
            let wt = wx[a] * wy[b];
            let dx = (f32(col) - fx) * P.h;
            let f = row * w + col;
            atomicAdd(&acc[ow + f], i32(round(wt * FX)));
            atomicAdd(&acc[om + f], i32(round(wt * (vel + c.x * dx + c.y * dy) * FX)));
        }
    }
}

@compute @workgroup_size(256)
fn p2g(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let g = grid_xy(p.x);
    scatter(0u, nu(), P.nx + 1u, g.x, g.y - 0.5, p.v.x, p.cu);
    scatter(2u * nu(), 2u * nu() + nv(), P.nx, g.x - 0.5, g.y, p.v.y, p.cv);
    atomicAdd(&count[u32(g.y) * P.nx + u32(g.x)], 1u);
}
