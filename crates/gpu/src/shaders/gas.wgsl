// Fire and smoke as pixels (ADR 0074), put after heat.wgsl in the same module. No gas simulation: each pixel keeps
// its own place, speed, age and life and follows a set behaviour. Fire flickers upward for under a second, marks the
// cell it is in so conduct heats the matter beside it and hand_back burns the fuel it touches, and ends as smoke or
// nothing; smoke rises slowly, drifts and fades. Neither enters a cell holding matter from outside, nor a solid one.
// A ring of slots; out[8] is the next slot to write, never cleared, so the oldest pixel gives way when it is full. The
// last slot is not in the ring: its age is the fire's clock, for the shared flicker below (ADR 0083).
struct Gas { x: vec2<f32>, v: vec2<f32>, age: f32, life: f32, kind: u32, seed: u32 }
@group(0) @binding(11) var<storage, read_write> gas: array<Gas>;

const FIRE: u32 = 1u;
const SMOKE: u32 = 2u;
// A spark: a fleck thrown up out of the flame that glows, cools and goes out; it heats and burns nothing (ADR 0083).
const SPARK: u32 = 3u;
// The flame's rise and flicker, m/s, and how fast it takes them up, 1/s; its life, s. Look numbers: a flame's gases
// rise at a few m/s (McCaffrey's plume), slowed so a 1.5 cm pixel's flame stays low and lively. The rise grows with
// age by FIRE_LIFT (buoyancy), which draws a flame out into tongues.
const FIRE_RISE: f32 = 0.7;
const FIRE_LIFT: f32 = 1.4;
const FIRE_WANDER: f32 = 0.7;
const FIRE_TAKE: f32 = 25.0;
const FIRE_LIFE: vec2<f32> = vec2<f32>(0.25, 0.6);
// The shared flicker (ADR 0083): a value noise over space and time, the same for every pixel in an eddy, so
// neighbours sway together into tongues and smoke curls in wisps. Eddy sizes m, how fast it changes 1/s, and how much
// of a pixel's wander is the shared one rather than its own.
const FIRE_EDDY: f32 = 0.05;
const FIRE_FLICKER: f32 = 7.0;
const SMOKE_EDDY: f32 = 0.14;
const SMOKE_FLICKER: f32 = 0.8;
const SHARED: f32 = 0.75;
// The share of fire pixels that end as smoke; smoke's rise, drift, take-up and life. Look numbers: more of it and
// quicker up than before (Robin, 2026-11-03: "I think there is smoke there. I can't really see it. It should be
// rising up.").
const SMOKE_SHARE: f32 = 0.5;
const SMOKE_RISE: f32 = 0.45;
const SMOKE_WANDER: f32 = 0.3;
const SMOKE_TAKE: f32 = 3.0;
const SMOKE_LIFE: vec2<f32> = vec2<f32>(2.5, 5.0);
// The share of fire pixels lit as sparks instead, their rise m/s and life s.
const SPARK_SHARE: f32 = 0.012;
const SPARK_RISE: f32 = 1.6;
const SPARK_LIFE: vec2<f32> = vec2<f32>(0.6, 1.4);

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn unit(v: u32) -> f32 { return f32(v >> 8u) / 16777216.0; }

fn gas_life(kind: u32, seed: u32) -> f32 {
    let r = select(select(SMOKE_LIFE, SPARK_LIFE, kind == SPARK), FIRE_LIFE, kind == FIRE);
    return mix(r.x, r.y, unit(pcg(seed ^ 0x9e3779b9u)));
}

// The clock's slot, outside the ring.
fn clock_slot() -> u32 { return arrayLength(&gas) - 1u; }

// A new pixel of `kind` at x m; a fire pixel is now and then a spark.
fn gas_spawn_at(x: vec2<f32>, kind: u32, seed: u32) {
    if (kind == FIRE && drowned(gas_cell(x))) { return; }
    let s = bitcast<u32>(atomicAdd(&out[8], 1)) % clock_slot();
    let k = select(kind, SPARK, kind == FIRE && unit(pcg(seed ^ 0x5bd1e995u)) < SPARK_SHARE);
    gas[s] = Gas(x, vec2<f32>(0.0), 0.0, gas_life(k, seed), k, pcg(seed));
}

// Value noise in [-1, 1] over lattice point p, smoothly between corners.
fn hash3(p: vec3<i32>, salt: u32) -> f32 {
    return unit(pcg((bitcast<u32>(p.x) * 73856093u) ^ (bitcast<u32>(p.y) * 19349663u) ^ (bitcast<u32>(p.z) * 83492791u) ^ salt)) * 2.0 - 1.0;
}
fn vnoise(p: vec3<f32>, salt: u32) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash3(i, salt), hash3(i + vec3<i32>(1, 0, 0), salt), u.x);
    let x10 = mix(hash3(i + vec3<i32>(0, 1, 0), salt), hash3(i + vec3<i32>(1, 1, 0), salt), u.x);
    let x01 = mix(hash3(i + vec3<i32>(0, 0, 1), salt), hash3(i + vec3<i32>(1, 0, 1), salt), u.x);
    let x11 = mix(hash3(i + vec3<i32>(0, 1, 1), salt), hash3(i + vec3<i32>(1, 1, 1), salt), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}
// The shared flicker at x m and time t s for eddies of `eddy` m changing at `rate`: two numbers in [-1, 1].
fn eddies(x: vec2<f32>, t: f32, eddy: f32, rate: f32) -> vec2<f32> {
    let p = vec3<f32>(x / eddy, t * rate);
    return vec2<f32>(vnoise(p, 0x1b873593u), vnoise(p, 0xcc9e2d51u));
}

// The matter cell at x m, or the grid's count past the end outside it.
fn gas_cell(x: vec2<f32>) -> u32 {
    let g = floor((x - vec2<f32>(P.ox, P.oy)) / P.h);
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { return P.nx * P.ny; }
    return u32(g.y) * P.nx + u32(g.x);
}
fn holds(c: u32) -> bool { return atomicLoad(&cells[CS * c]) > 0; }
// Gather records solvent mass here, including brine. A transient empty cell
// surrounded by water is a submerged bubble, not an exposed pool surface.
fn wet(c: u32) -> bool {
    return c < P.nx * P.ny && atomicLoad(&cells[CS * c + 4u]) > 0;
}
fn drowned(c: u32) -> bool {
    return wet(c) || (c < P.nx * P.ny && wet(c + P.nx) && c % P.nx > 0u && c % P.nx + 1u < P.nx && wet(c - 1u) && wet(c + 1u));
}
// Whether a pixel in cell `from` may move into cell `to`: never into a solid, nor into matter from outside it, so a
// flame lit inside a pool's surface cell still comes out.
fn passes(here: u32, to: u32) -> bool {
    if (to >= P.nx * P.ny || solid[to] != 0u) { return false; }
    return here == to || !holds(to) || (here < P.nx * P.ny && holds(here));
}

@compute @workgroup_size(256)
fn gas_move(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= arrayLength(&gas)) { return; }
    if (k == 0u) {
        atomicStore(&out[11], 0); atomicStore(&out[12], 0); atomicStore(&out[13], 0);
    }
    let dt = tick_s();
    if (k == clock_slot()) {
        // The clock, wrapped well inside f32's precision; the noise's jump at the wrap is once in 17 minutes.
        gas[k].age = (gas[k].age + dt) % 1024.0;
        gas[k].kind = 0u;
        return;
    }
    var g = gas[k];
    if (g.kind == 0u) { return; }
    g.age += dt;
    g.seed = pcg(g.seed);
    if (g.age >= g.life) {
        if (g.kind == FIRE && unit(g.seed) < SMOKE_SHARE) {
            g.kind = SMOKE;
            g.age = 0.0;
            g.life = gas_life(SMOKE, g.seed);
            g.v *= 0.4;
        } else {
            gas[k].kind = 0u;
            return;
        }
    }
    let fire = g.kind == FIRE;
    let spark = g.kind == SPARK;
    // Flicker: a new aim each tick, mostly the shared eddies' and partly the pixel's own noise, taken up fast for fire
    // and slowly for smoke. Fire rises faster as it ages; a spark keeps its own wander and slows as it cools.
    let own = vec2<f32>(unit(pcg(g.seed ^ 0x68e31da4u)), unit(pcg(g.seed ^ 0xb5297a4du))) * 2.0 - 1.0;
    let t = gas[clock_slot()].age;
    let f = g.age / max(g.life, 1e-3);
    var aim: vec2<f32>;
    if (fire) {
        let n = mix(own, eddies(g.x - vec2<f32>(0.0, FIRE_RISE * t), t, FIRE_EDDY, FIRE_FLICKER), SHARED);
        aim = vec2<f32>(FIRE_WANDER * n.x, FIRE_RISE * (1.0 + FIRE_LIFT * f) * (1.0 + 0.6 * n.y));
    } else if (spark) {
        aim = vec2<f32>(0.5 * own.x, SPARK_RISE * (1.0 - 0.7 * f) * (1.0 + 0.3 * own.y));
    } else {
        let n = mix(own, eddies(g.x - vec2<f32>(0.0, SMOKE_RISE * t), t, SMOKE_EDDY, SMOKE_FLICKER), SHARED);
        aim = vec2<f32>(SMOKE_WANDER * n.x, SMOKE_RISE * (1.0 + 0.5 * n.y));
    }
    g.v = mix(g.v, aim, min(select(select(SMOKE_TAKE, 6.0, spark), FIRE_TAKE, fire) * dt, 1.0));
    let here = gas_cell(g.x);
    var to = g.x + g.v * dt;
    if (!passes(here, gas_cell(to))) {
        // Blocked: slide along it, sideways first, then stall and bounce a little.
        let side = vec2<f32>(to.x, g.x.y);
        if (passes(here, gas_cell(side))) { to = side; g.v.y = 0.0; } else { to = g.x; g.v = -0.3 * g.v; }
    }
    let c = gas_cell(to);
    if (c >= P.nx * P.ny || ((fire || spark) && (drowned(here) || (here != c && drowned(c))))) {
        gas[k].kind = 0u;
        return;
    }
    g.x = to;
    gas[k] = g;
    if (fire) {
        atomicAdd(&cells[CS * c + 8u], 1);
        atomicAdd(&out[6], 1);
    } else if (!spark) {
        atomicAdd(&out[7], 1);
    }
}

// The fire brush (ADR 0074): tool words 4 to 7, centre x, y m, radius m and the pixels to light this tick.
@compute @workgroup_size(256)
fn gas_light(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (f32(i) >= tool[7] || tool[6] <= 0.0) { return; }
    let s = pcg((i * 0x2c1b3c6du) ^ bitcast<u32>(atomicLoad(&out[8])));
    let a = 6.2831853 * unit(s);
    let r = tool[6] * sqrt(unit(pcg(s)));
    let x = vec2<f32>(tool[4], tool[5]) + r * vec2<f32>(cos(a), sin(a));
    let c = gas_cell(x);
    if (c >= P.nx * P.ny || solid[c] != 0u || holds(c)) { return; }
    gas_spawn_at(x, FIRE, s);
}
