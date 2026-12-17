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
    grip: vec4<u32>,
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

// A new membrane stamp transfers motion at the actual contact only.
// cv and cw are the published mesh motion before the fixed-domain solve.
fn sweep_v(b: u32, x: vec2<f32>) -> vec2<f32> {
    if (bodies[b].grip.y == 0u) { return point_v(b, x); }
    let r = x - bodies[b].com;
    return bodies[b].cv + bodies[b].cw * vec2<f32>(-r.y, r.x);
}

// After grid.wgsl's forces: a face between a body's cell and an open one holds the body's velocity there, where
// forces left it at zero.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    wall_flux(idx(id), false);
}

// Once per substep, before projection. The blocked half intercepts the
// incoming normal momentum flux. The tangential component passes freely.
@compute @workgroup_size(256)
fn incident(@builtin(global_invocation_id) id: vec3<u32>) {
    wall_flux(idx(id), true);
}

fn wall_flux(f: u32, incoming: bool) {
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
    if (a == 0u && b == 0u && incoming && i0 >= 0 && j0 >= 0 && i1 < i32(P.nx) && j1 < i32(P.ny)) {
        let lo = u32(j0) * P.nx + u32(i0);
        let hi = u32(j1) * P.nx + u32(i1);
        let l = solid[P.ncell + lo]; let r = solid[P.ncell + hi];
        if ((l == 0u) == (r == 0u) || kind[select(lo,hi,l!=0u)] != MATTER) { return; }
        let owner = max(l,r) - 2u;
        let pos = vec2<f32>(P.ox, P.oy) + at * P.h;
        let axis = select(vec2<f32>(0,1), vec2<f32>(1,0), f < nu());
        let speed = vel[f] - dot(point_v(owner,pos), axis);
        // At exit a jet expands into twice its cross-section, entraining
        // the wake at the trailing face. Both directions exchange half of
        // the swept volume's relative momentum with the shoulder.
        // The face control volume spans half of each adjoining cell.
        let blocked = 0.5;
        let fraction = 1.0 - 0.5 * blocked;
        let change = blocked * min(abs(speed) * P.dt / (fraction * P.h), 1.0) * speed;
        vel[f] -= change;
        let hit = axis * (fraction * change * bitcast<f32>(cfg.a) * P.h * P.h * P.s / P.dt);
        let arm = pos - bodies[owner].com;
        atomicAdd(&forces[4u * owner], i32(round(hit.x * FN)));
        atomicAdd(&forces[4u * owner + 1u], i32(round(hit.y * FN)));
        atomicAdd(&forces[4u * owner + 2u], i32(round((arm.x * hit.y - arm.y * hit.x) * FN)));
        return;
    }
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
        var word = cell_word(i + d.x, j + d.y);
        var area = 1.0;
        let a = i + d.x; let b_y = j + d.y;
        if (word == 0u && solid[P.ncell + c] == 0u && a >= 0 && b_y >= 0 && a < i32(P.nx) && b_y < i32(P.ny)) {
            // Only the blocked half of a section change loads the chamber.
            word = solid[P.ncell + u32(b_y) * P.nx + u32(a)];
            area = 0.5;
        }
        if (word < 2u) { continue; }
        let b = word - 2u;
        let n = vec2<f32>(d);
        // At the face, half a cell up or down from the centre, by the weight of the liquid between.
        // The potential is the stiffened projection's, which a stiffened body felt over its stiffness (couple.wgsl).
        let st = select(1.0, bitcast<f32>(bodies[b].pad), bodies[b].pad != 0u);
        let f = area * (p / st - 0.5 * P.h * rho * P.g * n.y) * P.h * P.s * n;
        let r = centre + 0.5 * P.h * n - bodies[b].com;
        atomicAdd(&forces[4u * b], i32(round(f.x * FN)));
        atomicAdd(&forces[4u * b + 1u], i32(round(f.y * FN)));
        atomicAdd(&forces[4u * b + 2u], i32(round((r.x * f.y - r.y * f.x) * FN)));
        atomicAdd(&forces[4u * b + 3u], 1);
    }
}

// A moving mask may cover its own escape path. It cannot push liquid
// through fixed ground, including a floor thinner than the search radius.
// Sample the segment between pixel centres, at most REACH - 1 pixels.
fn crosses_ground(x: i32, y: i32, dx: i32, dy: i32, r: i32) -> bool {
    for (var i = 1; i < r; i++) {
        let offset = vec2<i32>(round(vec2<f32>(f32(dx), f32(dy)) * (f32(i) / f32(r))));
        if (px_word(x + offset.x, y + offset.y) == 1u) { return true; }
    }
    return false;
}

// After g2p: a particle inside a body goes to the nearest open pixel within REACH, at the body's velocity there. Of open
// pixels as near on opposite faces, the one on the side it came in from, against its motion through the body: a plate
// one pixel thick (a bucket's floor rising under its load) has open pixels as near on both faces, and taken in scan
// order the one below won, so the load went through the floor (pixel-game-4#301). Other ties keep the scan's order:
// at a track's leading corner, ahead and below are as near, and sending grains ahead made the tank plough. Where in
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
    // A membrane or a filled beam seals half-cells to the pressure solve.
    // Exposed pixels would collect fluid indefinitely. Hollow rigid vessels
    // need the exact pixel face to keep their load on the inside (#301).
    var word = px_word(x, y);
    if (word == 0u) {
        word = cell_word(x / 2, y / 2);
        if (word < 2u || all(bodies[word - 2u].grip.yz == vec2<u32>(0u))) { return; }
    }
    if (word < 2u) { return; }
    // Back along its motion through the body: where it came in. Prefer the nearest open pixel in that entry
    // half-space (dot >= 0, so perpendicular escapes like "below" at a moving tread corner keep their scan-order tie,
    // pixel-game-4#301) so a thin 3-8 px vessel wall moving onto fluid never teleports particles out the opposite face.
    let filled = any(bodies[word - 2u].grip.yz != vec2<u32>(0u));
    let back = sweep_v(word - 2u, p.x) - p.v;
    let has_back = dot(back, back) > 1e-4;
    var best = vec2<i32>(0); var bd = 1 << 30;
    var any_best = vec2<i32>(0); var any_bd = 1 << 30;
    for (var r = 1; r <= REACH; r++) {
        if (bd < (1 << 30)) { break; }
        if (!has_back && any_bd < (1 << 30)) { break; }
        for (var dy = -r; dy <= r; dy++) {
            for (var dx = -r; dx <= r; dx++) {
                if (max(abs(dx), abs(dy)) != r || px_word(x + dx, y + dy) != 0u || (filled && cell_word((x + dx) / 2, (y + dy) / 2) != 0u)) { continue; }
                let d2 = dx * dx + dy * dy;
                if (r > 1 && crosses_ground(x, y, dx, dy, r)) { continue; }
                if (d2 < any_bd) { any_bd = d2; any_best = vec2<i32>(dx, dy); }
                if (has_back && dot(vec2<f32>(f32(dx), f32(dy)), back) >= 0.0 && d2 < bd) {
                    bd = d2;
                    best = vec2<i32>(dx, dy);
                }
            }
        }
    }
    if (bd == (1 << 30)) {
        if (any_bd == (1 << 30)) { return; }
        best = any_best;
    }
    p.x = relocate(p.m, p.x, vec2<i32>(x, y) + best);
    let wall = sweep_v(word - 2u, p.x);
    if (bodies[word - 2u].grip.y != 0u) {
        let normal = normalize(vec2<f32>(best));
        p.v += max(0.0, dot(wall - p.v, normal)) * normal;
    } else {
        p.v = wall;
    }
    // The incoming affine field belongs to the old cell.
    p.cu = vec2<f32>(0.0);
    p.cv = vec2<f32>(0.0);
    parts[k] = p;
}

fn relocate(material: u32, p: vec2<f32>, dest: vec2<i32>) -> vec2<f32> {
    let o = vec2<f32>(P.ox, P.oy);
    // Append slots depend on GPU scheduling. Use only incoming particle state.
    // Use the spatial lattice so motion within a pixel preserves separation.
    let cell = vec2<u32>(max(floor((p - o) / P.s), vec2<f32>(0.0)));
    let k = ((cell.x + 2u * P.nx * cell.y) << 8u) | ((material >> 16u) & 255u);
    let h = k * 747796405u + 2891336453u;
    let turn = vec2<f32>(f32(h >> 8u), f32(((h ^ (h >> 16u)) * 2246822519u) >> 8u)) / 16777216.0;
    return o + (vec2<f32>(dest) + fract((p - o) / P.s + turn)) * P.s;
}

// During an edit, kind holds the destination pressure cells from live/displace.rs.
@compute @workgroup_size(256)
fn displace(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    var p = parts[k];
    let xy = vec2<i32>(floor((p.x - vec2<f32>(P.ox, P.oy)) / P.s));
    if (any(xy < vec2<i32>(0)) || xy.x >= 2 * i32(P.nx) || xy.y >= 2 * i32(P.ny) || px_word(xy.x, xy.y) == 0u) { return; }
    let src = xy / 2;
    let dst = kind[u32(src.y) * P.nx + u32(src.x)];
    if (dst <= 3u || dst >= P.ncell) { return; }
    let cell = vec2<i32>(i32(dst % P.nx), i32(dst / P.nx));
    p.x = relocate(p.m, p.x, 2 * cell + (xy % 2));
    p.cu = vec2<f32>(0.0);
    p.cv = vec2<f32>(0.0);
    parts[k] = p;
}
