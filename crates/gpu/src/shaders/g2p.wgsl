// Grid to particle (APIC blended with FLIP, ADR 0014) and advection: velocity and affine terms from the extrapolated
// faces, the particle's own velocity kept by P.flip and moved by the grid's change since the scatter, the position
// correction sampled the same way, the slip added, and capped at a quarter cell per substep, then a sweep in half-pixel steps that
// stops at solid pixels by cancelling the blocked component. Above the top edge, the band's flight instead (`fly`).
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> vel: array<f32>;
@group(0) @binding(4) var<storage, read_write> dvel: array<f32>;
@group(0) @binding(5) var<storage, read_write> solid_px: array<u32>;
@group(0) @binding(6) var<storage, read_write> stat: array<atomic<u32>>;
// The faces straight after the scatter, before any force, extrapolated like vel.
@group(0) @binding(7) var<storage, read_write> old: array<f32>;
// The cell's density where it mixes liquids, else 0 (mix.wgsl).
@group(0) @binding(8) var<storage, read_write> slipc: array<f32>;
// Cells held at rest by sleep (sleep.wgsl).
@group(0) @binding(9) var<storage, read_write> rest: array<u32>;
// The friction's grain sums (friction.wgsl): past three cells' worth, the pore cells, 1 / permeability as f32 bits;
// past four, the jam's exponent (friction.wgsl `jam`), f32 bits.
@group(0) @binding(10) var<storage, read_write> pore: array<i32>;
// Per material id (ADR 0038): grain diameter, particle density over the reference, the reference's kinematic
// viscosity, and a liquid's density over its viscosity, s/m2 (friction.rs `fluidity`, pixel-game-4#160); 0 for the rest.
@group(0) @binding(11) var<storage, read_write> settling: array<vec4<f32>>;
// Cells a particle may move in one substep before it counts as a blow-up: twice the most refined
// liquid sweep (settings `cfl`, 4, times two).
const WALK: f32 = 16.0;

// x: value, y and z: the affine sums (unscaled).
fn gather(field: ptr<function, array<f32, 9>>, fx: f32, fy: f32) -> vec3<f32> {
    let bx = bspline(fx); let by = bspline(fy);
    var wx = array<f32, 3>(bx.y, bx.z, bx.w);
    var wy = array<f32, 3>(by.y, by.z, by.w);
    var o = vec3<f32>(0.0);
    for (var b = 0u; b < 3u; b++) {
        let dy = (by.x + f32(b)) - fy;
        for (var a = 0u; a < 3u; a++) {
            let wt = wx[a] * wy[b];
            let val = (*field)[b * 3u + a];
            o += vec3<f32>(wt * val, wt * val * ((bx.x + f32(a)) - fx) * P.h, wt * val * dy * P.h);
        }
    }
    return o;
}

// Source 0 the solved faces, 1 the correction, 2 the faces before the solve.
fn load(off: u32, w: u32, fx: f32, fy: f32, src: u32) -> array<f32, 9> {
    let bx = u32(bspline(fx).x); let by = u32(bspline(fy).x);
    var o: array<f32, 9>;
    for (var b = 0u; b < 3u; b++) {
        for (var a = 0u; a < 3u; a++) {
            let f = off + (by + b) * w + bx + a;
            o[b * 3u + a] = select(select(vel[f], dvel[f], src == 1u), old[f], src == 2u);
        }
    }
    return o;
}

// Slip (jp-matter's slip.rs): a particle in a cell of mixed liquids sinks or rises through it at the terminal speed of
// a blob one pixel across, by Newton drag, up positive. It moves the position only, never the velocity. Capped at
// Stokes' speed g d^2 drho / 18 mu where the cell is viscous (slip.rs's `terminal`): gravel on tar stays on top.
// Where grains are over half the cell's mass and liquid is among them (pixel-game-4#160 stage 0) they are the matrix
// and keep their place; the liquid drains down through them at Darcy's speed under its own weight, k g rho / mu,
// never faster than the blob's. Sand passes water at about 8e-5 m/s, a pixel in a minute and a half, where the blob's
// law floated it up at 0.2 m/s.
fn slip(p: Part, g: vec2<f32>, grain: bool) -> f32 {
    let c = u32(g.y) * P.nx + u32(g.x);
    let rf = slipc[c];
    let row = settling[p.m & 0xffffu];
    if (row.x > 0.0 && rf > 0.0) {
        // Ferguson & Church 2004, ADR 0038: C1=18, C2=1 for natural grains.
        let d = min(row.x, P.s);
        let r = row.y / rf - 1.0;
        let g0 = grav(u32(g.y));
        let nu = max(row.z / rf, slipc[P.ncell + c] / rf);
        let speed = abs(r) * g0 * d * d / (18.0 * nu + sqrt(0.75 * abs(r) * g0 * d * d * d));
        return select(speed, -speed, r > 0.0);
    }
    let dr = 1.0 + p.d - rf;
    if (rf <= 0.0 || dr == 0.0) { return 0.0; }
    let gr = grav(u32(g.y));
    var speed = sqrt(4.0 / 3.0 * gr * P.s * abs(dr) / (P.cd * rf));
    let nu = slipc[P.ncell + c];
    if (nu > 0.0) { speed = min(speed, gr * P.s * P.s * abs(dr) / (18.0 * nu)); }
    let ik = bitcast<f32>(pore[3u * P.ncell + c]);
    if (ik > 0.0) {
        let darcy = gr * settling[min(p.m & 0xffffu, arrayLength(&settling) - 1u)].w / ik;
        return select(-min(speed, darcy), 0.0, grain);
    }
    return select(speed, -speed, dr > 0.0);
}

fn solid_at(p: vec2<f32>, start: vec2<f32>, liquid: bool) -> bool {
    let px = i32(floor((p.x - P.ox) / P.s));
    let py = i32(floor((p.y - P.oy) / P.s));
    let w = 2 * i32(P.nx);
    if (px < 0 || py < 0 || px >= w || py >= 2 * i32(P.ny)) { return false; }
    let at = py * w + px;
    if (solid_px[u32(at)] != 0u) { return true; }
    // A fixed half-cell is closed to pressure. Let existing occupants
    // leave its exposed pixels, but don't feed more liquid into them.
    if (!liquid) { return false; }
    let src = vec2<i32>(floor((start - vec2<f32>(P.ox, P.oy)) / P.h));
    if (all(src == vec2<i32>(px, py) / 2)) { return false; }
    let dx = 1 - 2 * (px & 1);
    let dy = w * (1 - 2 * (py & 1));
    let a = solid_px[u32(at + dx)] == 1u;
    let b = solid_px[u32(at + dy)] == 1u;
    let c = solid_px[u32(at + dx + dy)] == 1u;
    return (a && b) || ((a || b) && c);
}

// The move, in half-pixel steps, stopping at solid pixels by cancelling the blocked component. The steps are under
// 2 WALK h / s + 1: the callers cap the move at WALK cells first.
fn sweep(q: ptr<function, Part>, dx: vec2<f32>, liquid: bool) {
    var p = *q;
    let steps = u32(2.0 * max(abs(dx.x), abs(dx.y)) / P.s) + 1u;
    let st = dx / f32(steps);
    for (var n = 0u; n < steps; n++) {
        let x1 = p.x + st;
        if (!solid_at(x1, p.x, liquid)) { p.x = x1; }
        else if (!solid_at(vec2<f32>(p.x.x, x1.y), p.x, liquid)) { p.x.y = x1.y; p.v.x = 0.0; p.cu = vec2<f32>(0.0); break; }
        else if (!solid_at(vec2<f32>(x1.x, p.x.y), p.x, liquid)) { p.x.x = x1.x; p.v.y = 0.0; p.cv = vec2<f32>(0.0); break; }
        else { p.v = vec2<f32>(0.0); p.cu = p.v; p.cv = p.v; break; }
    }
    *q = p;
}

// The overhead band (ADR 0078): no grid, so gravity at the top row's strength, Newton drag through still air taken
// implicitly (v / (1 + k |v| dt), which never reverses it), and the same sweep. Past the ceiling it stops where it is,
// at rest, for the leavers to take (pour.wgsl's `out`, the plain step's `drop_gone`).
fn fly(k: u32, q: Part) {
    var p = q;
    // Never asleep here: it may have been launched from rest by a tool, and must not land frozen.
    p.m = p.m & 0x7fffffffu;
    if (p.x.y > P.ceil) {
        p.v = vec2<f32>(0.0);
        parts[k] = p;
        return;
    }
    p.v.y -= grav(P.ny - 1u) * P.dt;
    let kd = P.kd / max(1.0 + p.d, 0.01);
    p.v = p.v / (1.0 + kd * length(p.v) * P.dt);
    p.cu = vec2<f32>(0.0);
    p.cv = vec2<f32>(0.0);
    var dx = P.dt * p.v;
    let far = max(abs(dx.x), abs(dx.y));
    if (!(far <= WALK * P.h)) {
        dx = select(vec2<f32>(0.0), dx * (WALK * P.h / far), far > 0.0);
        p.v = vec2<f32>(0.0);
    }
    sweep(&p, dx, false);
    parts[k] = p;
    let speed = bitcast<u32>(dot(p.v, p.v));
    atomicMax(&peak, speed);
}

var<workgroup> peak: atomic<u32>;
var<workgroup> grain_peak: atomic<u32>;

fn advance(k: u32) {
    if (k >= P.np) { return; }
    var p = parts[k];
    if (in_band(p.x)) { fly(k, p); return; }
    let g = grid_xy(p.x);
    if (frozen(p.m, rest[u32(g.y) * P.nx + u32(g.x)])) { return; }
    let incoming = p.v;
    let k4 = 4.0 / (P.h * P.h);
    var f = load(0u, P.nx + 1u, g.x, g.y - 0.5, 0u);
    let gu = gather(&f, g.x, g.y - 0.5);
    f = load(nu(), P.nx, g.x - 0.5, g.y, 0u);
    let gv = gather(&f, g.x - 0.5, g.y);
    let vg = vec2<f32>(gu.x, gv.x);
    // FLIP for liquids only: grains take the grid's velocity, so the friction the grid applied stays applied. cfg.e
    // holds the grains, a bit per material id.
    let mat = p.m & 0xffffu;
    let grain = select(mat < 64u && ((cfg.d >> (mat - 32u)) & 1u) != 0u, ((cfg.e >> mat) & 1u) != 0u, mat < 32u);
    // A liquid in a pore cell (pixel-game-4#182) keeps no velocity of its own either: it moves with the matrix, and its
    // only motion through it is the Darcy slip. With FLIP it carried its momentum through the grains.
    let in_pore = bitcast<f32>(pore[3u * P.ncell + u32(g.y) * P.nx + u32(g.x)]) > 0.0;
    if (P.flip > 0.0 && !grain && !in_pore) {
        // The old field is the scatter before gravity and the walls, so the increment carries both.
        f = load(0u, P.nx + 1u, g.x, g.y - 0.5, 2u);
        let ou = gather(&f, g.x, g.y - 0.5).x;
        f = load(nu(), P.nx, g.x - 0.5, g.y, 2u);
        let ov = gather(&f, g.x - 0.5, g.y).x;
        p.v = P.flip * (p.v + vg - vec2<f32>(ou, ov)) + (1.0 - P.flip) * vg;
    } else {
        p.v = vg;
    }
    p.cu = k4 * gu.yz;
    p.cv = k4 * gv.yz;
    let v2 = dot(p.v, p.v);
    // The pressure solve connects every open cell. A change of chamber
    // footprint can spend the whole tank's head in one substep. Bound the
    // speed gained above the incident flow, inlet and local chamber drift.
    // A fast corner elsewhere does not drive this pool.
    var allowance = P.head_v2;
    if (P.chamber_drive >= 0.0 && allowance > 0.0) {
        let gdt = P.g * P.dt;
        let free = incoming - vec2<f32>(0.0, gdt);
        let px = p.x / P.s;
        var drift = -1.0;
        var near = 0.0;
        var contact = 0.0;
        var changing = false;
        for (var i=0u; i<4u; i++) {
            let region = P.chamber_regions[i];
            let delta = px - region.xy;
            let r2 = dot(delta, delta);
            if (r2 < region.z) {
                drift = max(drift, region.w);
                changing = changing || (P.chamber_changes & (1u << i)) != 0u;
                // region.z is (4 * side)^2. Fade direct drag from the
                // face to just past the corners. Affine spin travels farther.
                // Overlapping chambers charge each loss only once.
                let sides2 = 16.0 * r2 / region.z;
                near = max(near, 1.0 - smoothstep(1.0, 9.0, sides2));
                contact = max(contact, 1.0 - smoothstep(0.25, 0.5625, sides2));
            }
        }
        // ADR 0147. Away from contact, free fall and hydrostatic support
        // cost zero and one gravity step. Only brake exceptional impulses
        // (four to eight gravity steps), or the pool stalls on a slope.
        let pool = P.chamber_drive == 0.0 && !grain && !in_pore;
        var brake = 1.0;
        if (drift >= 0.0) {
            if (pool) {
                let impulse = p.v - free;
                let force2 = dot(impulse, impulse) / (gdt * gdt);
                // Retain the stronger guard while a changed mask's load
                // is still in flight, except for unsupported falling water.
                let response = select(0.0, smoothstep(0.0, 0.25, force2), changing);
                brake = max(contact, max(response, smoothstep(16.0, 64.0, force2)));
            }
            let gain = max(length(free), P.chamber_drive) + mix(0.6, 0.2, brake) * gdt;
            allowance = min(allowance, max(gain*gain, drift*drift));
        }
        // Short eddies at a quiet mask otherwise feed their affine spin
        // back into its next pressure solve. Leave direct jets alone.
        if (near > 0.0 && pool) {
            let quiet = 1.0 - smoothstep(0.25, 0.75, drift);
            let decay = exp(-12.0 * P.dt * near * quiet);
            // A returning pulse can lift water across the tank. Keep
            // horizontal flow and free fall out of this loss.
            let rise = max(0.0, p.v.y);
            let lift = smoothstep(0.0, P.g * P.h, rise * rise);
            p.v.x *= mix(1.0, decay, brake);
            p.v.y *= mix(1.0, decay, max(brake, lift));
            p.cu *= decay * decay;
            p.cv *= decay * decay;
        }
    }
    if (allowance > 0.0 && v2 > allowance) {
        let head = max(allowance, dot(incoming, incoming));
        let scale = sqrt(min(1.0, head / v2));
        p.v *= scale;
        p.cu *= scale;
        p.cv *= scale;
    }
    // The jam (ADR 0103): a loaded grain inside its yield keeps exp(-d) of its motion this substep. Not of the density
    // correction below: that moves no momentum, and held it left overfilled heaps shuffling awake (flour/heap).
    var keep = 1.0;
    if (grain) {
        keep = exp(-bitcast<f32>(pore[4u * P.ncell + u32(g.y) * P.nx + u32(g.x)]));
        p.v *= keep;
        p.cu *= keep;
        p.cv *= keep;
    }
    f = load(0u, P.nx + 1u, g.x, g.y - 0.5, 1u);
    let cx = gather(&f, g.x, g.y - 0.5).x;
    f = load(nu(), P.nx, g.x - 0.5, g.y, 1u);
    let sl = slip(p, g, grain);
    let cy = gather(&f, g.x - 0.5, g.y).x + sl;
    let cap = 0.25 * P.h / P.dt;
    let c2 = cx * cx + cy * cy;
    let kc = select(1.0, cap / sqrt(c2), c2 > cap * cap);
    var dx = P.dt * (p.v + kc * vec2<f32>(cx, cy));
    // The substeps keep a move under `cfl` cells; one past WALK cells is a blow-up, and walking it a half pixel at a time
    // would hold the GPU for seconds (the whole machine, on macOS). Cut short, and stopped there.
    let far = max(abs(dx.x), abs(dx.y));
    if (!(far <= WALK * P.h)) {
        dx = select(vec2<f32>(0.0), dx * (WALK * P.h / far), far > 0.0);
        p.v = vec2<f32>(0.0);
    }
    sweep(&p, dx, !grain);
    parts[k] = p;
    let speed = bitcast<u32>(dot(p.v, p.v));
    atomicMax(&peak, speed);
    if (grain) { atomicMax(&grain_peak, speed); }
}

// One pair of device atomics per workgroup. The two independent maxima include every substep.
@compute @workgroup_size(256)
fn g2p(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    advance(idx(id));
    workgroupBarrier();
    if (lane == 0u) {
        atomicMax(&stat[0], atomicLoad(&peak));
        atomicMax(&stat[1], atomicLoad(&grain_peak));
    }
}
