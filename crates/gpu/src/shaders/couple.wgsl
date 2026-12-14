// Bodies in the pressure solve (ADR 0042). A body's velocity is an unknown of the projection: the pressure on its
// faces changes it in the same solve that moves the matter out of its way, so the solve is a projection in the kinetic
// energy of matter and bodies together and cannot add energy. The operator is A + K, K = sum over bodies of
// j W j^T: j at a cell is the sum over its faces with the body of (n, r x n), n from the cell into the body and r from
// the centre of mass to the face; W = rho_ref h^2 s (1/M, 1/M, 1/I). The body keeps its velocity from one substep to
// the next on the GPU; the CPU's rigid step gets the same push as impulses, late, and `tick_open` adds back the ones it
// has not yet seen.
struct Body {
    com: vec2<f32>, v: vec2<f32>, w: f32, cw: f32, cv: vec2<f32>,
    wm: f32, wi: f32, im: f32, ii: f32, rim: f32, first: u32, count: u32, pad: u32,
    grip: vec4<u32>,
}
// One cell beside a body: j, and its turn among up to four owners. Turn one gathers turns two and three.
struct Entry { cell: u32, turn: u32, jx: f32, jy: f32, jw: f32, slot: u32, p0: u32, p1: u32 }

@group(0) @binding(2) var<storage, read_write> bodies: array<Body>;
@group(0) @binding(3) var<storage, read_write> entries: array<Entry>;
@group(0) @binding(4) var<storage, read_write> kind: array<u32>;
// The vector K acts on, and the one the product goes into: d into q (cfg.b 0, added), or x into r (cfg.b 1, taken).
@group(0) @binding(5) var<storage, read_write> vin: array<f32>;
@group(0) @binding(6) var<storage, read_write> vout: array<f32>;
// Per body, W j^T vin: the change of velocity and spin the potential vin would give it.
@group(0) @binding(7) var<storage, read_write> jd: array<vec4<f32>>;
// The force sums of bodies.wgsl, a tick's so far, and the part of them already in the velocity.
@group(0) @binding(8) var<storage, read_write> forces: array<i32>;
@group(0) @binding(9) var<storage, read_write> seen: array<i32>;
// Per frame slot and body: the matter's change of velocity and spin over that tick as bits, and the frame.
@group(0) @binding(10) var<storage, read_write> hist: array<vec4<u32>>;
// The frame being run, the last the CPU has applied, bodies, entries, substeps and last slot change.
@group(0) @binding(11) var<storage, read_write> state: array<u32>;

const FN: f32 = 1024.0;
const ROUNDS: u32 = 16u;
const MAX_BODIES: u32 = 256u;
const HIST: u32 = 8u;
// Fastest a body's point may move, m/s, as live/bodies.rs bounds the CPU's.
const MAX_SPEED: f32 = 30.0;

var<workgroup> sx: array<f32, 256>;
var<workgroup> sy: array<f32, 256>;
var<workgroup> sw: array<f32, 256>;

fn bounded(b: u32) {
    var v = bodies[b].v; var w = bodies[b].w;
    if (!(abs(v.x) < 1e30 && abs(v.y) < 1e30)) { v = vec2<f32>(0.0); }
    if (!(abs(w) < 1e30)) { w = 0.0; }
    let speed = length(v) + abs(w) * bodies[b].rim;
    let scale = MAX_SPEED / max(MAX_SPEED, speed);
    bodies[b].v = v * scale;
    bodies[b].w = w * scale;
}

// The body's weight in the solve is over its stiffness (bodyvisc.wgsl `stiffen`), as a viscous face's is over its
// (ADR 0047): `pad` holds it as bits, 0 for 1.
fn stiffness(b: u32) -> f32 {
    let s = bodies[b].pad;
    return select(1.0, bitcast<f32>(s), s != 0u);
}

// One workgroup a body: jd = W j^T vin by a fixed tree, then vout += or -= j jd on the cells no earlier body shares.
@compute @workgroup_size(256)
fn couple(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let b = wid.x;
    let first = bodies[b].first; let count = bodies[b].count;
    var acc = vec3<f32>(0.0);
    for (var r = 0u; r < ROUNDS; r++) {
        let k = r * 256u + li;
        if (k < count) {
            let e = entries[first + k];
            if (kind[e.cell] == MATTER) { acc += vec3<f32>(e.jx, e.jy, e.jw) * vin[e.cell]; }
        }
    }
    sx[li] = acc.x; sy[li] = acc.y; sw[li] = acc.z;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (li < s) { sx[li] += sx[li + s]; sy[li] += sy[li + s]; sw[li] += sw[li + s]; }
        workgroupBarrier();
    }
    let t = vec3<f32>(sx[0] * bodies[b].wm, sy[0] * bodies[b].wm, sw[0] * bodies[b].wi) / stiffness(b);
    if (li == 0u) { jd[b] = vec4<f32>(t, 0.0); }
    let sg = select(1.0, -1.0, cfg.b == 1u);
    for (var r = 0u; r < ROUNDS; r++) {
        let k = r * 256u + li;
        if (k < count) {
            let e = entries[first + k];
            if (e.turn == 0u && kind[e.cell] == MATTER) { vout[e.cell] += sg * dot(vec3<f32>(e.jx, e.jy, e.jw), t); }
        }
    }
}

// The entries on cells an earlier body has too, after `couple`: one per cell, so no two threads write one.
@compute @workgroup_size(256)
fn couple_shared(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= state[3]) { return; }
    let e = entries[k];
    if (e.turn != 1u || kind[e.cell] != MATTER) { return; }
    let sg = select(1.0, -1.0, cfg.b == 1u);
    var sum = dot(vec3<f32>(e.jx, e.jy, e.jw), jd[e.slot].xyz);
    for (var n = 0u; n < 2u; n++) {
        let next = select(e.p0, e.p1, n == 1u);
        if (next == 0u) { break; }
        let other = entries[next];
        sum += dot(vec3<f32>(other.jx, other.jy, other.jw), jd[other.slot].xyz);
    }
    vout[e.cell] += sg * sum;
}

// Tick start: the CPU's velocity plus the matter's pushes it has not yet applied, ticks after `applied` and before
// this one, at most HIST - 1 of them.
@compute @workgroup_size(256)
fn tick_open(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = id.x;
    if (b >= min(state[2], MAX_BODIES)) { return; }
    var v = bodies[b].cv; var w = bodies[b].cw;
    let frame = state[0];
    let since = max(state[1] + 1u, select(0u, frame - (HIST - 1u), frame >= HIST - 1u));
    for (var k = 0u; k < HIST - 1u; k++) {
        let f = since + k;
        if (f >= frame || bodies[b].grip.y != 0u || bodies[b].grip.w != 0u) { break; }
        let h = hist[(f % HIST) * MAX_BODIES + b];
        if (h.w == f) { v += bitcast<vec2<f32>>(h.xy); w += bitcast<f32>(h.z); }
    }
    bodies[b].v = v; bodies[b].w = w;
    bounded(b);
    for (var k = 0u; k < 4u; k++) { seen[4u * b + k] = 0; }
}

// A membrane has one constrained pose. Its four sides do not free-fall
// independently. At rest predict the support balancing last tick's fluid
// load, including torque. Keep finite mobility in the solve for new impacts.
// Fade to free fall over four ticks of gravitational speed and bound the
// reaction to eight gravities so a sharp impulse cannot be replayed in reverse.
@compute @workgroup_size(256)
fn fall(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = id.x;
    if (b >= min(state[2], MAX_BODIES)) { return; }
    // The pivot cannot fall. The rigid joint advances its gravity torque.
    if (bodies[b].grip.w != 0u) { return; }
    let gravity = vec3<f32>(0.0, -P.g * P.dt, 0.0);
    var change = gravity;
    if (bodies[b].grip.y != 0u && state[0] > state[5]) {
        let prev = state[0] - 1u;
        let h = hist[(prev % HIST) * MAX_BODIES + b];
        if (prev > state[5] && h.w == prev) {
            let speed = length(bodies[b].cv) + abs(bodies[b].cw) * bodies[b].rim;
            let n = f32(max(1u, state[4]));
            let reaction = -bitcast<vec3<f32>>(h.xyz) / n;
            let scale = min(1.0, 8.0 * abs(P.g) * P.dt / max(0.001, length(reaction.xy) + abs(reaction.z) * bodies[b].rim));
            change = mix(reaction * scale, gravity, smoothstep(0.0, 4.0 * abs(P.g) * P.dt * n + 0.001, speed));
        }
    }
    bodies[b].v += change.xy;
    bodies[b].w += change.z;
}

// After the pressure solve and bodies.wgsl's force: the push of this substep, the sums' growth since the last kick.
@compute @workgroup_size(256)
fn kick(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = id.x;
    if (b >= min(state[2], MAX_BODIES)) { return; }
    // Bound the actual impulse, including spin, before the force is copied to history or the
    // rigid solver. A pressure singularity must not move the stamped rim several cells in one kick.
    let at = 4u * b;
    let raw = vec3<i32>(forces[at], forces[at + 1u], forces[at + 2u]);
    let last = vec3<i32>(seen[at], seen[at + 1u], seen[at + 2u]);
    let step = P.dt / FN * vec3<f32>(bodies[b].im, bodies[b].im, bodies[b].ii);
    let delta = vec3<f32>(raw - last) * step;
    let change = length(delta.xy) + abs(delta.z) * bodies[b].rim;
    let limit = min(6.0, P.h / P.dt);
    var accepted = raw;
    if (change > limit) {
        accepted = last + vec3<i32>(round(vec3<f32>(raw - last) * (limit / change)));
    }
    for (var k = 0u; k < 3u; k++) {
        forces[at + k] = accepted[k];
        seen[at + k] = accepted[k];
    }
    let dv = vec3<f32>(accepted - last) * step;
    bodies[b].v += dv.xy;
    bodies[b].w += dv.z;
    bounded(b);
}

// Tick end: the tick's push as a change of velocity and spin, for `tick_open` while the CPU has not yet applied it.
@compute @workgroup_size(256)
fn tick_close(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = id.x;
    if (b >= min(state[2], MAX_BODIES)) { return; }
    let k = P.dt / FN;
    let dv = vec2<f32>(f32(forces[4u * b]), f32(forces[4u * b + 1u])) * k * bodies[b].im;
    let dw = f32(forces[4u * b + 2u]) * k * bodies[b].ii;
    hist[(state[0] % HIST) * MAX_BODIES + b] = vec4<u32>(bitcast<vec2<u32>>(dv), bitcast<u32>(dw), state[0]);
}
