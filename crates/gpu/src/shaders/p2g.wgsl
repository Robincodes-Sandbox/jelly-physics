// m is the material, d its density relative to the reference liquid's less one (ADR 0037): zero for the reference.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// [u weight | u momentum | v weight | v momentum | u density excess | v density excess], fixed point. Weight and
// excess are by volume, momentum by mass, as jp-matter's scatter: velocity is momentum over weight plus excess.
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

@compute @workgroup_size(256)
fn p2g(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (in_band(p.x) || loose_flight(p.b, p.r)) { return; }
    let g = grid_xy(p.x);
    let c = u32(g.y) * P.nx + u32(g.x);
    // Frozen: counted, for the pour's room and the cell's kind, and nothing scattered (its cell is solid).
    if (frozen(p.m, rest[c])) { atomicAdd(&count[c], 1u); return; }
    let nf = nu() + nv();
    scatter(0u, nu(), 2u * nf, P.nx + 1u, g.x, g.y - 0.5, p.v.x, p.cu, p.d);
    scatter(2u * nu(), 2u * nu() + nv(), 2u * nf + nu(), P.nx, g.x - 0.5, g.y, p.v.y, p.cv, p.d);
    atomicAdd(&count[c], 1u);
    if (p.d != 0.0) { atomicAdd(&cell[c], i32(round(p.d * FX))); }
    // The cell's materials, a bit per id: ids 0 to 31 in the plane after the densities, 32 to 63 in the one after.
    let mid = min(p.m & 0xffffu, 63u);
    atomicOr(&cell[(1u + mid / 32u) * P.ncell + c], i32(1u << (mid % 32u)));
}
