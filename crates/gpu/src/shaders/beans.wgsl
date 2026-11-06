// Pieces held as one (ADR 0086): a bean is a few particles sharing a slot (`Part.b`, the slot plus one), each with its
// place in the bean at rest (`Part.r`, pixels). After the gather, each bean is made rigid again: its particles take
// the bean's mean velocity and spin, and move to their rest places turned by the bean's best-fit angle and centred on
// its centre (2D shape matching, Mueller et al. 2005). Four passes over the particles, each skipping loose ones:
// clear the bean's sums, sum position and velocity, sum the fit and the spin about the centre, then hold.
// A bean pulled further apart than TORN is left loose that substep; a slot shared by two beans (the ring wrapped) is
// therefore never pulled across the world.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// Per bean slot, W words of fixed point: count, position sum (pixels from the box origin), velocity sum, then about
// the centre the fit's dot and cross sums, the spin's angular momentum and inertia, and a torn flag.
@group(0) @binding(3) var<storage, read_write> acc: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> solid_px: array<u32>;
@group(0) @binding(5) var<storage, read_write> rest: array<u32>;
// Per material id, a piece held soft (ADR 0100): its shear wave speed m/s, tear strain, one over its relaxation time
// 1/s, and 1 (0 for a rigid bean). A soft piece is pulled towards its fit by a damped spring at the wave speed over
// its radius rather than set rigid, lets go of a particle pulled past its tear strain for good, and for a Maxwell gel
// lets its rest shape follow the shape it is held in over the relaxation time.
@group(0) @binding(6) var<storage, read_write> soft: array<vec4<f32>>;

const W: u32 = 10u;
const XF: f32 = 1024.0;     // pixels
const VF: f32 = 65536.0;    // m/s, and pixel products
// Furthest a particle may be from its bean's centre and still be held, pixels: a 2 px bean's are 0.5 out.
const TORN: f32 = 3.0;
// Most a substep's hold moves a particle, pixels; more is a tear, left to the next substeps.
const STEP: f32 = 0.5;
// A soft piece's damping ratio: a look choice, a jelly wobbling a few times before it settles. Unmeasured.
const DAMP: f32 = 0.3;
// A soft piece's spring a substep at most, radians: past one the spring is stiffer than a substep resolves, and the
// implicit update below only makes it softer, so a tiny piece at a fine pixel is held a little loose.
const SPRING_MAX: f32 = 1.0;

fn slot(p: Part) -> u32 { return min(p.b - 1u, arrayLength(&acc) / W - 1u) * W; }
fn px(p: Part) -> vec2<f32> { return (p.x - vec2<f32>(P.ox, P.oy)) / P.s; }
fn fx(v: f32, f: f32) -> i32 { return i32(round(clamp(v * f, -2.0e9, 2.0e9))); }
fn centre(a: u32) -> vec2<f32> {
    let n = f32(max(atomicLoad(&acc[a]), 1));
    return vec2<f32>(f32(atomicLoad(&acc[a + 1u])), f32(atomicLoad(&acc[a + 2u]))) / (n * XF);
}

fn soft_of(p: Part) -> vec4<f32> { return soft[min(p.m & 0xffffu, arrayLength(&soft) - 1u)]; }

fn solid_at(p: vec2<f32>) -> bool {
    let x = i32(floor((p.x - P.ox) / P.s));
    let y = i32(floor((p.y - P.oy) / P.s));
    let w = 2 * i32(P.nx);
    if (x < 0 || y < 0 || x >= w || y >= 2 * i32(P.ny)) { return false; }
    return solid_px[u32(y * w + x)] != 0u;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || parts[k].b == 0u) { return; }
    let a = slot(parts[k]);
    for (var j = 0u; j < W; j++) { atomicStore(&acc[a + j], 0); }
}

@compute @workgroup_size(256)
fn sum(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || parts[k].b == 0u) { return; }
    let p = parts[k];
    let a = slot(p);
    let x = px(p);
    atomicAdd(&acc[a], 1);
    atomicAdd(&acc[a + 1u], fx(x.x, XF));
    atomicAdd(&acc[a + 2u], fx(x.y, XF));
    atomicAdd(&acc[a + 3u], fx(p.v.x, VF));
    atomicAdd(&acc[a + 4u], fx(p.v.y, VF));
}

@compute @workgroup_size(256)
fn fit(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || parts[k].b == 0u) { return; }
    let p = parts[k];
    let a = slot(p);
    let r = px(p) - centre(a);
    let q = unpack2x16float(p.r);
    let k_soft = soft_of(p);
    if (k_soft.w == 0.0) {
        if (length(r) > TORN) { atomicStore(&acc[a + 9u], 1); return; }
    } else if (length(r) > length(q) * (1.0 + k_soft.y) + TORN) {
        // Far past its place even before the fit: torn off for good, the rest of the piece held without it.
        parts[k].b = 0u;
        return;
    }
    atomicAdd(&acc[a + 5u], fx(dot(q, r), VF));
    atomicAdd(&acc[a + 6u], fx(q.x * r.y - q.y * r.x, VF));
    atomicAdd(&acc[a + 7u], fx(r.x * p.v.y - r.y * p.v.x, VF));
    atomicAdd(&acc[a + 8u], fx(dot(r, r), VF));
}

@compute @workgroup_size(256)
fn hold(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || parts[k].b == 0u) { return; }
    var p = parts[k];
    let a = slot(p);
    let n = atomicLoad(&acc[a]);
    let g = grid_xy(p.x);
    if (n < 2 || atomicLoad(&acc[a + 9u]) != 0 || in_band(p.x) || frozen(p.m, rest[u32(g.y) * P.nx + u32(g.x)])) { return; }
    let c = centre(a);
    let th = atan2(f32(atomicLoad(&acc[a + 6u])), f32(atomicLoad(&acc[a + 5u])));
    let q = unpack2x16float(p.r);
    let cs = cos(th); let sn = sin(th);
    let t = vec2<f32>(cs * q.x - sn * q.y, sn * q.x + cs * q.y);
    let inertia = f32(atomicLoad(&acc[a + 8u]));
    // Spin in m/s a pixel out: the angular momentum over the inertia, both about the centre in pixels.
    let w = select(0.0, f32(atomicLoad(&acc[a + 7u])) / inertia, inertia > 0.0);
    let v = vec2<f32>(f32(atomicLoad(&acc[a + 3u])), f32(atomicLoad(&acc[a + 4u]))) / (f32(n) * VF);
    let dx = c + t - px(p);
    let k_soft = soft_of(p);
    if (k_soft.w != 0.0) {
        // The piece's radius of gyration, pixels, from the inertia summed about the centre.
        let rg = max(sqrt(max(inertia, 0.0) / (VF * f32(n))), 1.0);
        if (length(dx) > k_soft.y * rg + 1.0) {
            p.b = 0u;
            parts[k] = p;
            return;
        }
        // Damped spring on the velocity relative to the fit's rigid motion, implicit so it never overshoots: the
        // displacement closes at the shear wave speed over the radius.
        let wd = min(P.dt * k_soft.x / (P.s * rg), SPRING_MAX);
        let vr = v + w * vec2<f32>(-t.y, t.x);
        let e = dx * P.s / P.dt;
        p.v = vr + (p.v - vr + wd * wd * e) / (1.0 + 2.0 * DAMP * wd + wd * wd);
        if (k_soft.z > 0.0) {
            // Maxwell relaxation: the rest place follows the place held, turned back by the fit's angle.
            let h = px(p) - c;
            let back = vec2<f32>(cs * h.x + sn * h.y, -sn * h.x + cs * h.y);
            p.r = pack2x16float(mix(q, back, min(P.dt * k_soft.z, 1.0)));
        }
        parts[k] = p;
        return;
    }
    let to = p.x + clamp(dx, vec2<f32>(-STEP), vec2<f32>(STEP)) * P.s;
    if (!solid_at(to)) { p.x = to; }
    p.v = v + w * vec2<f32>(-t.y, t.x);
    parts[k] = p;
}
