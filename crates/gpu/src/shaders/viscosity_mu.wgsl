// Each particle's viscosity into its cell's sums (viscosity.wgsl reads them): a material's own, or for one that
// thickens as it cools (ADR 0045) log-linear in enthalpy through its hot and cold points, held below the cold one.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
struct State { h: f32, w: u32, s: u32, q: i32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
// Per material id: (viscosity Pa s at the hot point, 0 below the minimum; enthalpy J/kg at the hot point, at the cold
// point; d ln viscosity per J/kg of cooling), zero slope for a fixed viscosity. Slot 0: viscosity.wgsl's. Then as many
// again, the shear-rate rows (ADR 0077): (sheared over rest viscosity less one, one over the critical rate s, the
// exponent m, 0), m zero where the viscosity does not follow the rate.
@group(0) @binding(4) var<storage, read_write> mats: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> vsum: array<atomic<i32>>;
@group(0) @binding(6) var<storage, read_write> count: array<u32>;
@group(0) @binding(7) var<storage, read_write> cell: array<i32>;
// Per cell, [relative density of a mixed cell (mix.wgsl) | viscosity over the reference density, written here].
@group(0) @binding(8) var<storage, read_write> slipc: array<f32>;
// This substep's faces straight after the scatter, and which of them any particle reached (grid.wgsl's faces).
@group(0) @binding(9) var<storage, read_write> vel: array<f32>;
@group(0) @binding(10) var<storage, read_write> valid: array<u32>;

const VFX: f32 = 4096.0;

// The scattered field's gradient at (fx, fy) in one component's face grid of width w from `off`, unscaled as g2p's
// affine sums (times 4 / h^2 gives 1/s), over the faces a particle reached: a face no particle reached stands at the
// weighted mean of those that were, so the free surface adds no shear. The quadratic B-spline's weights times their
// offsets sum to zero, so that is the reached faces' sums less the mean times their weights' offsets.
fn rate_sums(off: u32, w: u32, fx: f32, fy: f32) -> vec2<f32> {
    let bx = bspline(fx); let by = bspline(fy);
    var wx = array<f32, 3>(bx.y, bx.z, bx.w);
    var wy = array<f32, 3>(by.y, by.z, by.w);
    var sw = 0.0; var sv = 0.0; var o = vec2<f32>(0.0); var d = vec2<f32>(0.0);
    for (var b = 0u; b < 3u; b++) {
        let dy = (by.x + f32(b)) - fy;
        for (var a = 0u; a < 3u; a++) {
            let f = off + (u32(by.x) + b) * w + u32(bx.x) + a;
            if (valid[f] == 0u) { continue; }
            let wt = wx[a] * wy[b];
            let val = vel[f];
            let dd = vec2<f32>((bx.x + f32(a)) - fx, dy) * P.h;
            sw += wt; sv += wt * val; o += wt * val * dd; d += wt * dd;
        }
    }
    return select(vec2<f32>(0.0), o - (sv / sw) * d, sw > 0.0);
}
// Up to here a particle goes in the fine sum; above, in the coarse one, at mats[0].z.
const SPLIT: f32 = 4096.0;

@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let n = arrayLength(&mats) / 2u;
    let mid = min(p.m & 0xffffu, n - 1u);
    let c = mats[mid];
    if ((p.m & 0xffffu) == 0u || c.x == 0.0 || in_band(p.x)) { return; }
    // Held at the cold point; past the hot (spawn) point the line runs on, thinner, to water's (THINNEST_PA_S).
    var mu = max(c.x * exp(c.w * (c.y - max(state[k].h, c.z))), 1e-3);
    // The shear rate's factor (ADR 0077), Material::rate_factor: the strain rate's second invariant,
    // sqrt(2 ux^2 + 2 vy^2 + (uy + vx)^2), from this substep's scattered faces at the particle (a jet that has just
    // arrived counts, which the gradient g2p left a substep ago misses); s = rate over the critical, held to 1e3 so
    // s^m stays finite; a step s^m / (1 + s^m) of the way to the sheared viscosity. At most 8 multiplications.
    let r = mats[n + mid];
    if (r.z > 0.0) {
        let gx = grid_xy(p.x);
        let k4 = 4.0 / (P.h * P.h);
        let cu = k4 * rate_sums(0u, P.nx + 1u, gx.x, gx.y - 0.5);
        let cv = k4 * rate_sums(nu(), P.nx, gx.x - 0.5, gx.y);
        let sh = cu.y + cv.x;
        let gd = sqrt(2.0 * cu.x * cu.x + 2.0 * cv.y * cv.y + sh * sh);
        let s = min(max(gd * r.y, 0.0), 1e3);
        var sm = 1.0;
        for (var e = 0u; e < 8u; e++) {
            if (f32(e) >= r.z) { break; }
            sm *= s;
        }
        mu *= 1.0 + r.x * sm / (1.0 + sm);
    }
    let g = grid_xy(p.x);
    let cell = 2u * (u32(g.y) * P.nx + u32(g.x));
    if (mu <= SPLIT) {
        atomicAdd(&vsum[cell], i32(round((1.0 + p.d) * mu * VFX)));
    } else {
        atomicAdd(&vsum[cell + 1u], i32(round((1.0 + p.d) * mu * mats[0].z)));
    }
}

// Each cell's viscosity, the mass-weighted mean of its particles' as viscosity.wgsl's cell_mu, over the reference
// density, for the Stokes cap on g2p's slip: a stone in tar, water under it, move at the creeping speed.
@compute @workgroup_size(256)
fn slip_mu(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let m = f32(count[c]) + f32(cell[c]) / FX;
    let sum = f32(atomicLoad(&vsum[2u * c])) / VFX + f32(atomicLoad(&vsum[2u * c + 1u])) / mats[0].z;
    slipc[P.ncell + c] = select(0.0, sum / m / mats[0].y, m > 0.0);
}
