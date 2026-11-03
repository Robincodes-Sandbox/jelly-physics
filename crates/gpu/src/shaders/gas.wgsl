// Fire and smoke as pixels (ADR 0074), put after heat.wgsl in the same module. No gas simulation: each pixel keeps
// its own place, speed, age and life and follows a set behaviour. Fire flickers upward for under a second, marks the
// cell it is in so conduct heats the matter beside it and hand_back burns the fuel it touches, and ends as smoke or
// nothing; smoke rises slowly, drifts and fades. Neither enters a cell holding matter from outside, nor a solid one.
// A ring of slots; out[8] is the next slot to write, never cleared, so the oldest pixel gives way when it is full.
struct Gas { x: vec2<f32>, v: vec2<f32>, age: f32, life: f32, kind: u32, seed: u32 }
@group(0) @binding(11) var<storage, read_write> gas: array<Gas>;

const FIRE: u32 = 1u;
const SMOKE: u32 = 2u;
// The flame's rise and flicker, m/s, and how fast it takes them up, 1/s; its life, s. Look numbers: a flame's gases
// rise at a few m/s (McCaffrey's plume), slowed so a 1.5 cm pixel's flame stays low and lively.
const FIRE_RISE: f32 = 0.9;
const FIRE_WANDER: f32 = 0.7;
const FIRE_TAKE: f32 = 25.0;
const FIRE_LIFE: vec2<f32> = vec2<f32>(0.25, 0.6);
// The share of fire pixels that end as smoke; smoke's rise, drift, take-up and life. Look numbers.
const SMOKE_SHARE: f32 = 0.3;
const SMOKE_RISE: f32 = 0.3;
const SMOKE_WANDER: f32 = 0.25;
const SMOKE_TAKE: f32 = 3.0;
const SMOKE_LIFE: vec2<f32> = vec2<f32>(2.5, 5.0);

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn unit(v: u32) -> f32 { return f32(v >> 8u) / 16777216.0; }

fn gas_life(kind: u32, seed: u32) -> f32 {
    let r = select(SMOKE_LIFE, FIRE_LIFE, kind == FIRE);
    return mix(r.x, r.y, unit(pcg(seed ^ 0x9e3779b9u)));
}

// A new pixel of `kind` at x m.
fn gas_spawn_at(x: vec2<f32>, kind: u32, seed: u32) {
    let s = bitcast<u32>(atomicAdd(&out[8], 1)) % arrayLength(&gas);
    gas[s] = Gas(x, vec2<f32>(0.0), 0.0, gas_life(kind, seed), kind, pcg(seed));
}

// The matter cell at x m, or the grid's count past the end outside it.
fn gas_cell(x: vec2<f32>) -> u32 {
    let g = floor((x - vec2<f32>(P.ox, P.oy)) / P.h);
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { return P.nx * P.ny; }
    return u32(g.y) * P.nx + u32(g.x);
}
fn holds(c: u32) -> bool { return atomicLoad(&cells[CS * c]) > 0; }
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
    var g = gas[k];
    if (g.kind == 0u) { return; }
    let dt = tick_s();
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
    // Flicker: a new aim each tick from the pixel's own noise, taken up fast for fire and slowly for smoke.
    let n = vec2<f32>(unit(pcg(g.seed ^ 0x68e31da4u)), unit(pcg(g.seed ^ 0xb5297a4du))) * 2.0 - 1.0;
    let aim = select(vec2<f32>(SMOKE_WANDER * n.x, SMOKE_RISE * (1.0 + 0.5 * n.y)), vec2<f32>(FIRE_WANDER * n.x, FIRE_RISE * (1.0 + 0.8 * n.y)), fire);
    g.v = mix(g.v, aim, min(select(SMOKE_TAKE, FIRE_TAKE, fire) * dt, 1.0));
    let here = gas_cell(g.x);
    var to = g.x + g.v * dt;
    if (!passes(here, gas_cell(to))) {
        // Blocked: slide along it, sideways first, then stall and bounce a little.
        let side = vec2<f32>(to.x, g.x.y);
        if (passes(here, gas_cell(side))) { to = side; g.v.y = 0.0; } else { to = g.x; g.v = -0.3 * g.v; }
    }
    let c = gas_cell(to);
    if (c >= P.nx * P.ny) { gas[k].kind = 0u; return; }
    g.x = to;
    gas[k] = g;
    if (fire) {
        atomicAdd(&cells[CS * c + 8u], 1);
        atomicAdd(&out[6], 1);
    } else {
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
