// Bodies as moving terrain (ADR 0041). A body's pixels and cells are written into the terrain each tick as its slot
// plus 2 (ground.rs); here the faces on a body's boundary take the body's velocity, so the projection moves the
// matter out of its way; the pressure on those faces is summed into each body's force and torque, for the rigid
// step on the CPU; and a particle left inside a body is put back at the nearest open pixel, moving with it.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
// Mirrors `BodyRow` in bodies.rs: the centre of mass in metres, its velocity, and the spin, rad/s anticlockwise, as
// the pressure solve leaves them (couple.wgsl, which uses the rest).
struct Body {
    com: vec2<f32>, v: vec2<f32>, w: f32, cw: f32, cv: vec2<f32>,
    wm: f32, wi: f32, im: f32, ii: f32, rim: f32, first: u32, count: u32, pad: u32,
}

@group(0) @binding(2) var<storage, read_write> solid: array<u32>;
@group(0) @binding(3) var<storage, read_write> solid_px: array<u32>;
@group(0) @binding(4) var<storage, read_write> vel: array<f32>;
@group(0) @binding(5) var<storage, read_write> phi: array<f32>;
@group(0) @binding(6) var<storage, read_write> parts: array<Part>;
@group(0) @binding(7) var<storage, read_write> kind: array<u32>;
@group(0) @binding(8) var<storage, read_write> bodies: array<Body>;
// Per body, summed over a tick's substeps: force x and y, N, and torque about the centre, N m, in fixed point; and
// the count of wet faces, a matter cell beside a body cell, for the liquid it carries.
@group(0) @binding(9) var<storage, read_write> forces: array<atomic<i32>>;
// The grains' friction impulses (friction.wgsl `acc`): cell rows, corner rows, their substep, then each cell's isotropic
// correction (ADR 0097).
@group(0) @binding(10) var<storage, read_write> acc: array<f32>;

// Fixed point for the force sums: units per newton.
const FN: f32 = 1024.0;
// How far a particle inside a body looks for open space, in pixels.
const REACH: i32 = 6;

// The terrain word at cell (i, j): 0 open, 1 ground, slot + 2 a body.
fn cell_word(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0u; }
    return solid[u32(j) * P.nx + u32(i)];
}

fn px_word(x: i32, y: i32) -> u32 {
    let w = 2 * i32(P.nx);
    if (x < 0 || y < 0 || x >= w || y >= 2 * i32(P.ny)) { return 1u; }
    return solid_px[u32(y * w + x)];
}

fn point_v(b: u32, x: vec2<f32>) -> vec2<f32> {
    let r = x - bodies[b].com;
    return bodies[b].v + bodies[b].w * vec2<f32>(-r.y, r.x);
}

// After grid.wgsl's forces: a face between a body's cell and an open one holds the body's velocity there, where
// forces left it at zero.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var i1: i32; var j1: i32; var i0: i32; var j0: i32; var at: vec2<f32>;
    if (f < nu()) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
        at = vec2<f32>(f32(i1), f32(j1) + 0.5);
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
        at = vec2<f32>(f32(i1) + 0.5, f32(j1));
    }
    let a = cell_word(i0, j0); let b = cell_word(i1, j1);
    var slot = 0u;
    if (a >= 2u && b == 0u) { slot = a - 2u; } else if (b >= 2u && a == 0u) { slot = b - 2u; } else { return; }
    let v = point_v(slot, vec2<f32>(P.ox, P.oy) + at * P.h);
    vel[f] = select(v.y, v.x, f < nu());
}

// After the pressure solve, before couple.wgsl's kick: the pressure in each matter cell pushes on every body face it
// touches, p h s along the face's normal into the body. phi is the potential the projection solved for (update.wgsl):
// p = phi rho_ref h / dt, cfg.a holding rho_ref's bits.
@compute @workgroup_size(256)
fn force(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell || kind[c] != MATTER) { return; }
    let i = i32(c % P.nx); let j = i32(c / P.nx);
    let rho = bitcast<f32>(cfg.a);
    let p = phi[c] * rho * P.h / P.dt;
    let centre = vec2<f32>(P.ox, P.oy) + (vec2<f32>(f32(i), f32(j)) + 0.5) * P.h;
    var dirs = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
    for (var k = 0u; k < 4u; k++) {
        let d = dirs[k];
        let word = cell_word(i + d.x, j + d.y);
        if (word < 2u) { continue; }
        let b = word - 2u;
        let n = vec2<f32>(d);
        // At the face, half a cell up or down from the centre, by the weight of the liquid between.
        // The potential is the stiffened projection's, which a stiffened body felt over its stiffness (couple.wgsl).
        let st = select(1.0, bitcast<f32>(bodies[b].pad), bodies[b].pad != 0u);
        let f = (p / st - 0.5 * P.h * rho * P.g * n.y) * P.h * P.s * n;
        let r = centre + 0.5 * P.h * n - bodies[b].com;
        atomicAdd(&forces[4u * b], i32(round(f.x * FN)));
        atomicAdd(&forces[4u * b + 1u], i32(round(f.y * FN)));
        atomicAdd(&forces[4u * b + 2u], i32(round((r.x * f.y - r.y * f.x) * FN)));
        atomicAdd(&forces[4u * b + 3u], 1);
    }
}

// After g2p: a particle inside a body goes to the nearest open pixel within REACH, at the body's velocity there. Where in
// that pixel is its own place in the old one turned by a hash of its index: on one point (the pixel's centre, or the
// same place for particles filled at pixel centres) every particle sent there would move as one for ever, a point mass
// that ploughs through the liquid (pixel-game-4#247).
@compute @workgroup_size(256)
fn push(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    var p = parts[k];
    let x = i32(floor((p.x.x - P.ox) / P.s));
    let y = i32(floor((p.x.y - P.oy) / P.s));
    let word = px_word(x, y);
    if (word < 2u) { return; }
    var best = vec2<i32>(0); var bd = 1 << 30;
    for (var r = 1; r <= REACH && bd == (1 << 30); r++) {
        for (var dy = -r; dy <= r; dy++) {
            for (var dx = -r; dx <= r; dx++) {
                if (max(abs(dx), abs(dy)) != r || px_word(x + dx, y + dy) != 0u) { continue; }
                let d2 = dx * dx + dy * dy;
                if (d2 < bd) { bd = d2; best = vec2<i32>(dx, dy); }
            }
        }
    }
    if (bd == (1 << 30)) { return; }
    let o = vec2<f32>(P.ox, P.oy);
    let h = k * 747796405u + 2891336453u;
    let turn = vec2<f32>(f32(h >> 8u), f32(((h ^ (h >> 16u)) * 2246822519u) >> 8u)) / 16777216.0;
    p.x = o + (vec2<f32>(vec2<i32>(x, y) + best) + fract((p.x - o) / P.s + turn)) * P.s;
    p.v = point_v(word - 2u, p.x);
    parts[k] = p;
}

// The kept impulse of the cell row at (i, j) as it moves a u face (side 0) or a v face (side 1), with the cell's
// isotropic correction as friction.wgsl `apply` adds it; 0 for a cell that isn't matter. And of the corner row at (i, j).
fn cell_row(i: i32, j: i32, side: u32) -> f32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return 0.0; }
    let c = u32(j) * P.nx + u32(i);
    let p = acc[P.ncell + (P.nx + 1u) * (P.ny + 1u) + 1u + c];
    return select(0.0, acc[c] + select(-p, p, side == 1u), kind[c] == MATTER);
}
fn corner_row(i: i32, j: i32) -> f32 {
    if (i < 0 || j < 0 || i > i32(P.nx) || j > i32(P.ny)) { return 0.0; }
    return acc[P.ncell + u32(j) * (P.nx + 1u) + u32(i)];
}

// After `force` (`body_friction`, ADR 0119): the grains' friction stress on every body face, from the last substep's
// rows as the warm start keeps them. A row moves its free faces by -c dp / rho; a body face it cannot move takes the
// same push as a force, -sum(c lambda) h / dt over the face's area h s along its axis, the rows' signs as friction.wgsl
// `row`.
@compute @workgroup_size(256)
fn react(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    let nn = (P.nx + 1u) * (P.ny + 1u);
    let dk = acc[P.ncell + nn];
    if (!(dk > 0.0)) { return; }
    var i1: i32; var j1: i32; var i0: i32; var j0: i32; var at: vec2<f32>;
    let u = f < nu();
    if (u) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
        at = vec2<f32>(f32(i1), f32(j1) + 0.5);
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
        at = vec2<f32>(f32(i1) + 0.5, f32(j1));
    }
    let a = cell_word(i0, j0); let b = cell_word(i1, j1);
    var slot = 0u;
    if (a >= 2u && b == 0u) { slot = a - 2u; } else if (b >= 2u && a == 0u) { slot = b - 2u; } else { return; }
    var lam: f32;
    if (u) {
        lam = cell_row(i0, j0, 0u) - cell_row(i1, j1, 0u) + corner_row(i1, j1) - corner_row(i1, j1 + 1);
    } else {
        lam = -cell_row(i0, j0, 1u) + cell_row(i1, j1, 1u) + corner_row(i1, j1) - corner_row(i1 + 1, j1);
    }
    if (lam == 0.0) { return; }
    let push = -lam * P.h / dk * P.h * P.s;
    let fv = select(vec2<f32>(0.0, push), vec2<f32>(push, 0.0), u);
    let r = vec2<f32>(P.ox, P.oy) + at * P.h - bodies[slot].com;
    atomicAdd(&forces[4u * slot], i32(round(fv.x * FN)));
    atomicAdd(&forces[4u * slot + 1u], i32(round(fv.y * FN)));
    atomicAdd(&forces[4u * slot + 2u], i32(round((r.x * fv.y - r.y * fv.x) * FN)));
}
