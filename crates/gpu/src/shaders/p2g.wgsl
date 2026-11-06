// m is the material, d its density relative to the reference liquid's less one (ADR 0037): zero for the reference.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// [u weight | u momentum | v weight | v momentum | u density excess | v density excess | cell volume deficit], fixed
// point. Weight and excess are by volume, momentum by mass, as jp-matter's scatter: velocity is momentum over weight
// plus excess. A compacted grain (ADR 0096) weighs J of a pixel's volume and its excess makes up the rest of its mass;
// its cell's deficit is 1 - J, so the cell's volume is its count less that.
@group(0) @binding(3) var<storage, read_write> acc: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> count: array<atomic<u32>>;
// Per cell: [density excess, fixed point | the materials in it, a bit each].
@group(0) @binding(5) var<storage, read_write> cell: array<atomic<i32>>;
// Cells held at rest by sleep (sleep.wgsl).
@group(0) @binding(6) var<storage, read_write> rest: array<u32>;

fn scatter(ow: u32, om: u32, od: u32, w: u32, fx: f32, fy: f32, vel: f32, c: vec2<f32>, d: f32) {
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
            atomicAdd(&acc[om + f], i32(round(wt * (1.0 + d) * (vel + c.x * dx + c.y * dy) * FX)));
            if (d != 0.0) { atomicAdd(&acc[od + f], i32(round(wt * d * FX))); }
        }
    }
}

// A compacted grain's, as `scatter` with its volume j of a loose pixel's and its excess dv = 1 + d - j. Kept apart so
// the loose path's arithmetic, and so every scene without a compacted grain, stays bit for bit as before.
fn scatter_compacted(ow: u32, om: u32, od: u32, w: u32, fx: f32, fy: f32, vel: f32, c: vec2<f32>, d: f32, j: f32, dv: f32) {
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
            atomicAdd(&acc[ow + f], i32(round(wt * j * FX)));
            atomicAdd(&acc[om + f], i32(round(wt * (1.0 + d) * (vel + c.x * dx + c.y * dy) * FX)));
            atomicAdd(&acc[od + f], i32(round(wt * dv * FX)));
        }
    }
}

@compute @workgroup_size(256)
fn p2g(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (in_band(p.x)) { return; }
    let g = grid_xy(p.x);
    let c = u32(g.y) * P.nx + u32(g.x);
    // Frozen: counted, for the pour's room and the cell's kind, and nothing scattered (its cell is solid).
    if (frozen(p.m, rest[c])) { atomicAdd(&count[c], 1u); return; }
    let nf = nu() + nv();
    let mid = min(p.m & 0xffffu, 63u);
    // The volume over a loose pixel's: its dilation's exp for a material in cfg's compaction mask (ids 0 to 31 in e,
    // 32 to 63 in d) and not in a bean, whose r is its rest place; 1 otherwise.
    let mask = select(cfg.e, cfg.d, mid >= 32u);
    let dil = select(0.0, min(bitcast<f32>(p.r), 0.0), p.b == 0u && (mask & (1u << (mid % 32u))) != 0u);
    if (dil < 0.0) {
        let j = exp(dil);
        let dv = 1.0 + p.d - j;
        scatter_compacted(0u, nu(), 2u * nf, P.nx + 1u, g.x, g.y - 0.5, p.v.x, p.cu, p.d, j, dv);
        scatter_compacted(2u * nu(), 2u * nu() + nv(), 2u * nf + nu(), P.nx, g.x - 0.5, g.y, p.v.y, p.cv, p.d, j, dv);
        atomicAdd(&acc[3u * nf + c], i32(round((1.0 - j) * FX)));
    } else {
        scatter(0u, nu(), 2u * nf, P.nx + 1u, g.x, g.y - 0.5, p.v.x, p.cu, p.d);
        scatter(2u * nu(), 2u * nu() + nv(), 2u * nf + nu(), P.nx, g.x - 0.5, g.y, p.v.y, p.cv, p.d);
    }
    atomicAdd(&count[c], 1u);
    if (p.d != 0.0) { atomicAdd(&cell[c], i32(round(p.d * FX))); }
    // The cell's materials, a bit per id: ids 0 to 31 in the plane after the densities, 32 to 63 in the one after.
    atomicOr(&cell[(1u + mid / 32u) * P.ncell + c], i32(1u << (mid % 32u)));
}
