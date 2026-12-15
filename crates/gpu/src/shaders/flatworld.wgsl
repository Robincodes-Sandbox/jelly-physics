// Flatworld (pixel-game-4#215, ADR 0138): the slab is a slice through a world `depth` deep, and a local disturbance in
// its liquid spreads in 3D as a ring. A ring of radius r carries the energy on a circumference 2 pi r, so the slice
// through the source keeps r0 / r of it (Lamb 1932, art. 255-256), until the ring meets the world's front and back at
// r = depth / 2 and travels on as a plane wave. As a rate on a packet moving at the group speed c_g: dE/dt = -(c_g / r) E.
// In a gravity wave a quarter of the energy is in the vertical motion, so damping the vertical velocity at 2 c_g / r
// takes the wave's energy at c_g / r, and leaves currents (which in 3D thin rather than slow) alone.
//
// Four kernels once a tick, before the substeps, on what the last substep left: `mark` and `spread` over 8 px blocks
// (4 by 4 cells, the sleep's regions), `keep`, then `damp` over the particles. Each block's decision reads only what
// the pass before wrote, and no atomics: deterministic per device. Only factors at most 1 touch only velocities:
// mass and position are untouched and energy never rises.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// The last substep's face velocities, u faces then v faces, m/s.
@group(0) @binding(3) var<storage, read_write> vel: array<f32>;
@group(0) @binding(4) var<storage, read_write> kind: array<u32>;
// The last pressure solve's potential (solver x[0]): vel -= wf (phi_b - phi_a), so one cell of hydrostatic head is g dt.
@group(0) @binding(5) var<storage, read_write> phi: array<f32>;
@group(0) @binding(6) var<storage, read_write> rest: array<u32>;
// Per block: the rms speed of its matter under pressure, m/s, or -1 for none; its average over the last LTA s; 1 when a
// body's cell is in it, else 0; unused.
@group(0) @binding(7) var<storage, read_write> speed: array<vec4<f32>>;
// Per block, as the last tick left it and as this one decides: r, the distance from its disturbance's source, m (-1:
// none); r0, the source's half-width, m; q, seconds since that source was last driven; w, -1 for a driven source,
// else seconds calm.
@group(0) @binding(8) var<storage, read_write> state: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> next: array<vec4<f32>>;
// [0] the tick's length, s. [1] skips the stale grid on the first tick of a new world.
@group(0) @binding(10) var<storage, read_write> clock: array<f32>;
// The terrain word per cell: 0 open, 1 ground, a body's slot plus 2 (bodies.wgsl).
@group(0) @binding(11) var<storage, read_write> solid: array<u32>;

// cfg: nx, ny the grid's cells; n the blocks; a the wake speed, m/s (f32 bits, `settle.wake_px_s`: the engine's line
// between rest and motion); b half the world's depth, m (f32 bits); c the blocks across; e and d the grain mask's
// words 0 and 1.
const BC: u32 = 4u;
// The longest run a source's width is walked each way, blocks: 64 is 512 px.
const RUN: i32 = 64;
// A source is the fastest block within SEED blocks (32 px) and CONTRAST times as fast as the blocks that far off.
const SEED: i32 = 4;
const CONTRAST: f32 = 2.0;
// The long-term average a source's onset is judged against, s: about a period of the waves sources make (length 4 r0,
// 0.5 to 2 m: 0.6 to 1.1 s). The short-term over long-term average trigger of seismic onset picking (Allen 1978).
const LTA: f32 = 1.0;
const PI: f32 = 3.14159265;
// A body's own flow, blocks round any block it is in: the flow past a cylinder falls as (a / r)^2 (potential flow), to
// a ninth at three radii, three blocks from an 8 px disc's middle.
const NEAR: i32 = 2;

fn wake() -> f32 { return bitcast<f32>(cfg.a); }
fn half_depth() -> f32 { return bitcast<f32>(cfg.b); }
fn across() -> i32 { return i32(cfg.c); }
fn down() -> i32 { return i32(cfg.n / cfg.c); }
fn block_m() -> f32 { return f32(BC) * P.h; }
fn inside(bx: i32, by: i32) -> bool { return bx >= 0 && by >= 0 && bx < across() && by < down(); }
fn at(bx: i32, by: i32) -> u32 { return u32(by * across() + bx); }
// Under pressure: over half a cell of hydrostatic head, so a falling stream, a crown, a jet and spray (at zero
// pressure, in the air) keep their speed; jet and crown heights are set by impact speed (Watson et al. 2018).
fn pressed(c: u32) -> bool { return kind[c] == MATTER && phi[c] > 0.5 * P.g * P.dt; }

@compute @workgroup_size(256)
fn mark(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = idx(id);
    if (b >= cfg.n) { return; }
    if (clock[1] > 0.0 || P.g <= 0.0) { speed[b] = vec4<f32>(-1.0, 0.0, 0.0, 0.0); state[b] = UNSET; return; }
    let bx = b % cfg.c;
    let by = b / cfg.c;
    var sum = 0.0;
    var n = 0u;
    var body = 0.0;
    for (var dj = 0u; dj < BC; dj++) {
        for (var di = 0u; di < BC; di++) {
            let i = bx * BC + di;
            let j = by * BC + dj;
            if (i >= cfg.nx || j >= cfg.ny) { continue; }
            let c = j * cfg.nx + i;
            if (solid[c] >= 2u) {
                // Only moving normal faces carry a body's flow (ADR 0148).
                let a = j * (cfg.nx + 1u) + i;
                let b = (cfg.nx + 1u) * cfg.ny + c;
                if (any(vec4<f32>(vel[a], vel[a+1u], vel[b], vel[b+cfg.nx]) != vec4<f32>(0.0))) { body = 1.0; }
            }
            if (!pressed(c)) { continue; }
            let u = 0.5 * (vel[j * (cfg.nx + 1u) + i] + vel[j * (cfg.nx + 1u) + i + 1u]);
            let o = (cfg.nx + 1u) * cfg.ny;
            let v = 0.5 * (vel[o + j * cfg.nx + i] + vel[o + (j + 1u) * cfg.nx + i]);
            sum += u * u + v * v;
            n += 1u;
        }
    }
    let now = select(-1.0, sqrt(sum / f32(max(n, 1u))), n > 0u);
    let lta = speed[b].y;
    speed[b] = vec4<f32>(now, lta + (max(now, 0.0) - lta) * min(clock[0] / LTA, 1.0), body, 0.0);
}

fn disturbed(b: u32) -> bool { return speed[b].x > wake(); }
fn speed_at(bx: i32, by: i32) -> f32 {
    if (!inside(bx, by)) { return -1.0; }
    return speed[at(bx, by)].x;
}

// One period of the source's wave, s: deep water, length 4 r0, T = sqrt(2 pi lambda / g). A block calm for less keeps
// its distance, so the troughs of a passing train do not cut it from its source.
fn period(r0: f32) -> f32 { return sqrt(8.0 * PI * max(r0, 0.5 * block_m()) / P.g); }
const UNSET: vec4<f32> = vec4<f32>(-1.0, 0.0, 0.0, 0.0);

// A source this tick: the fastest block within SEED of it (ties to the lower index), at least twice the wake speed,
// and at least CONTRAST times the blocks SEED past either end of its run along the row (the blocks at half its speed
// or more, which give its width). Whatever moves the liquid locally (a pour, a round, a body, a stream landing) is
// fastest where it enters. Deep-water waves, progressive or standing, move the water at one speed along their length
// (circular orbits; u and v a quarter period apart), so a passing train, a seiche or a river run to the walls and make
// no source of their own; along the row, since the speed falls with depth anyway. The run's ends, or (1, 0) for none.
fn seed(bx: i32, by: i32) -> vec2<i32> {
    let b = at(bx, by);
    let s = speed[b].x;
    if (s < 2.0 * wake()) { return vec2<i32>(1, 0); }
    for (var dy = -SEED; dy <= SEED; dy++) {
        for (var dx = -SEED; dx <= SEED; dx++) {
            let t = speed_at(bx + dx, by + dy);
            if (t > s || (t == s && inside(bx + dx, by + dy) && at(bx + dx, by + dy) < b)) { return vec2<i32>(1, 0); }
        }
    }
    var lo = bx;
    var hi = bx;
    for (var k = 0; k < RUN && speed_at(lo - 1, by) >= 0.5 * s; k++) { lo -= 1; }
    for (var k = 0; k < RUN && speed_at(hi + 1, by) >= 0.5 * s; k++) { hi += 1; }
    var ring = 0.0;
    var n = 0.0;
    let l = speed_at(lo - SEED, by);
    let h = speed_at(hi + SEED, by);
    if (l >= 0.0) { ring += l; n += 1.0; }
    if (h >= 0.0) { ring += h; n += 1.0; }
    return select(vec2<i32>(1, 0), vec2<i32>(lo, hi), n > 0.0 && s >= CONTRAST * ring / n);
}

// A source is driven when it starts, its block's speed CONTRAST times its average over the last LTA (a pour arriving,
// a round or a body striking), and while a driven source was next to it last tick (a pour's stream wanders). A block
// already in the waves of a source, more than a block outside it, is not one: a crest running up a wall or into calm
// water starts as sharply as a strike, but it is what the source made, and its ring is the source's.
fn driven(bx: i32, by: i32) -> bool {
    let own = state[at(bx, by)];
    if (own.x >= 0.0 && own.x > own.y + block_m()) { return false; }
    let v = speed[at(bx, by)];
    if (v.x >= CONTRAST * v.y) { return true; }
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if (inside(bx + dx, by + dy) && state[at(bx + dx, by + dy)].w < 0.0) { return true; }
        }
    }
    return false;
}

@compute @workgroup_size(256)
fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = idx(id);
    if (b >= cfg.n) { return; }
    let dt = clock[0];
    let own = state[b];
    if (!disturbed(b)) {
        let calm = max(own.w, 0.0) + dt;
        if (own.x < 0.0) { next[b] = UNSET; return; }
        next[b] = select(vec4<f32>(own.x, own.y, own.z + dt, calm), UNSET, calm > period(own.y));
        return;
    }
    let bx = i32(b % cfg.c);
    let by = i32(b / cfg.c);
    let run = seed(bx, by);
    if (run.x <= run.y && driven(bx, by)) {
        // r0 is half the run, r the distance from its middle.
        let lo = run.x;
        let hi = run.y;
        let mid = 0.5 * f32(lo + hi + 1) * block_m();
        next[b] = vec4<f32>(abs((f32(bx) + 0.5) * block_m() - mid), 0.5 * f32(hi - lo + 1) * block_m(), 0.0, -1.0);
        return;
    }
    // Else the shortest way back to a source through what was disturbed lately, one block a tick: a continuous pour
    // stays the source while its waves spread from it, and once no source is left the distances run up past depth / 2
    // in a few ticks. q, the time since the source was last one, comes along the same way.
    var r = -1.0;
    var r0 = 0.0;
    var q = 1e9;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if ((dx == 0 && dy == 0) || !inside(bx + dx, by + dy)) { continue; }
            let t = state[at(bx + dx, by + dy)];
            if (t.x < 0.0) { continue; }
            let d = t.x + block_m() * select(1.0, 1.41421356, dx != 0 && dy != 0);
            if (r < 0.0 || d < r) { r = d; r0 = t.y; q = t.z + dt; }
        }
    }
    next[b] = select(vec4<f32>(r, r0, q, 0.0), UNSET, r < 0.0);
}

@compute @workgroup_size(256)
fn keep(@builtin(global_invocation_id) id: vec3<u32>) {
    let b = idx(id);
    if (b >= cfg.n) { return; }
    state[b] = next[b];
}

@compute @workgroup_size(256)
fn damp(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let mat = p.m & 0xffffu;
    let grain = select(mat < 64u && ((cfg.d >> (mat - 32u)) & 1u) != 0u, ((cfg.e >> mat) & 1u) != 0u, mat < 32u);
    // Grains are left: a slide or a heap's flank spreading in 3D thins rather than slows (its speed is set by slope
    // and friction), and a grain sinking through water keeps its terminal velocity. Their energy reaches the water,
    // whose waves this spreads.
    if (grain || mat == 0u || in_band(p.x) || P.g <= 0.0) { return; }
    let g = clamp(floor((p.x - vec2<f32>(P.ox, P.oy)) / P.h), vec2<f32>(0.0), vec2<f32>(f32(cfg.nx) - 1.0, f32(cfg.ny) - 1.0));
    let c = u32(g.y) * cfg.nx + u32(g.x);
    if (frozen(p.m, rest[c]) || !pressed(c)) { return; }
    let bx = i32(u32(g.x) / BC);
    let by = i32(u32(g.y) / BC);
    let b = at(bx, by);
    let st = state[b];
    // A body moving through the liquid carries its own flow, the body's speed (intensive) and its drag; the slab is
    // already the body's slice, so the law leaves it. Its waves, once clear of it, are spread like any other.
    for (var dy = -NEAR; dy <= NEAR; dy++) {
        for (var dx = -NEAR; dx <= NEAR; dx++) {
            if (inside(bx + dx, by + dy) && speed[at(bx + dx, by + dy)].z > 0.0) { return; }
        }
    }
    // Dissipate the slow reflected motion left behind by a wave, even after
    // its source has gone. Exclude impact blocks and moving body contacts.
    let block = speed[b];
    let u = sqrt(P.g * P.h);
    let quiet = 1.0 - smoothstep(0.6 * u, 2.7 * u, max(block.x, length(p.v)));
    if (quiet > 0.0 && clock[1] == 0.0 && (st.x < 0.0 || st.z > 0.2)) {
        // Scale with the cell's gravity time. A large-scale shallow
        // pool needs longer to level before its reflections fade.
        let rate = min(1.0, 0.056 * u / P.h);
        let decay = exp(-rate * quiet * clock[0]);
        parts[k].v = p.v * decay;
        parts[k].cu = p.cu * decay;
        parts[k].cv = p.cv * decay;
    }
    if (st.x < st.y || st.x >= half_depth()) { return; }
    let r = st.x;
    let r0 = max(st.y, 0.5 * block_m());
    // The deep-water group speed of the wave a source of width 2 r0 makes, its length taken as twice that width.
    let cg = 0.5 * sqrt(2.0 * P.g * r0 / PI);
    // Inside the source the slice is what 3D sees (Heller and Spinneken 2015: impact-zone waves alike for fast
    // slides); past depth / 2 the ring is a plane wave between the world's faces; and once even the last waves from
    // the source was last driven have travelled that far, what is left (reflections, a seiche) is plane too.
    if (r < r0 || cg * st.z >= half_depth()) { return; }
    // A wave's motion falls as exp(-k z) below the surface (Lamb 1932, art. 229): at half its length, 2 r0, to 4 % and
    // its energy to 0.2 %. Below that the motion is a current or a body's own flow (a stone sinking), not the wave, and
    // keeps its speed. Depth from the pressure: one cell of hydrostatic head is g dt of phi.
    if (phi[c] > P.g * P.dt * 2.0 * r0 / P.h) { return; }
    let f = exp(-2.0 * (cg / r) * clock[0]);
    parts[k].v.y *= f;
    parts[k].cv *= f;
}
