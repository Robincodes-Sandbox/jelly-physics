// Shared by every kernel. Grid cell (i, j) covers pixels 2i..2i+1, 2j..2j+1 from the box origin; u lives on vertical
// faces (i, j + 1/2), v on horizontal faces (i + 1/2, j). Face arrays hold u then v: u at [0, nu), v at [nu, nu + nv).

struct Params {
    nx: u32, ny: u32, np: u32, ncell: u32,
    ox: f32, oy: f32, h: f32, s: f32,
    dt: f32, g: f32, fill: f32, corr: f32,
    omega: f32, mgk: f32, flip: f32, cd: f32,
    grow: u32, gk: f32, anchor: f32, pour_sub: u32,
    top: f32, ceil: f32, kd: f32, head_v2: f32,
}

// Per dispatch: the grid level's size and a few kernel-specific words.
struct Cfg { nx: u32, ny: u32, n: u32, a: u32, b: u32, c: u32, d: u32, e: u32 }

@group(0) @binding(0) var<uniform> cfg: Cfg;
@group(0) @binding(1) var<uniform> P: Params;

const AIR: u32 = 0u;
const MATTER: u32 = 1u;
const SOLID: u32 = 2u;
// Fixed point for the scatter: integer atomics make the sum independent of the order threads land in.
const FX: f32 = 1048576.0;

// Non-aggregate r holds ln J <= 0. In rapid transit the sign is flipped
// (including +0 to -0 for a loose grain). Keep every magnitude bit, ADR 0156.
fn travelling(r: u32) -> bool { return r != 0u && r <= 0x80000000u; }
fn dilation(r: u32) -> f32 { return -abs(bitcast<f32>(r)); }
fn grain_state(d: f32, moving: bool) -> u32 {
    let rest = select(bitcast<u32>(d), 0u, d == 0.0);
    return select(rest, rest ^ 0x80000000u, moving);
}

// Gravity in cell row j: scaled by gk from row grow up, the flats behind the front (ADR 0050).
fn grav(j: u32) -> f32 { return select(P.g, P.g * P.gk, j >= P.grow); }

fn idx(id: vec3<u32>) -> u32 { return id.x + id.y * 65535u * 256u; }
fn nu() -> u32 { return (P.nx + 1u) * P.ny; }
fn nv() -> u32 { return P.nx * (P.ny + 1u); }

// Quadratic B-spline: the base index and the three weights.
fn bspline(f: f32) -> vec4<f32> {
    let b = floor(f - 0.5);
    let d = f - b;
    let a = 1.5 - d;
    let e = d - 1.0;
    let c = d - 0.5;
    return vec4<f32>(b, 0.5 * a * a, 0.75 - e * e, 0.5 * c * c);
}

// Grid coordinates of a particle, kept inside the stencil's reach of the box edge.
// The overhead band (ADR 0078): above the top edge there is no grid. Matter there scatters nothing, gathers nothing,
// sleeps not and exchanges no heat; g2p flies it, and it comes back by falling through the edge.
fn in_band(x: vec2<f32>) -> bool { return x.y > P.top; }

fn grid_xy(x: vec2<f32>) -> vec2<f32> {
    let g = (x - vec2<f32>(P.ox, P.oy)) / P.h;
    return clamp(g, vec2<f32>(1.5), vec2<f32>(f32(P.nx) - 2.5, f32(P.ny) - 2.5));
}

// Active tiles (shaders/tiles.wgsl): 16 x 16 cells, numbered row by row over a grid of nx by ny cells. The cell that
// invocation `li` of tile `t` owns, or NONE past the grid's edge or for t = NONE (a tile list's unused tail).
const TILE: u32 = 16u;
const NONE: u32 = 0xffffffffu;
fn tile_cell(t: u32, li: u32, nx: u32, ny: u32) -> u32 {
    if (t == NONE) { return NONE; }
    let tnx = (nx + TILE - 1u) / TILE;
    let i = (t % tnx) * TILE + li % TILE;
    let j = (t / tnx) * TILE + li / TILE;
    if (i >= nx || j >= ny) { return NONE; }
    return j * nx + i;
}

// Sleep (sleep.wgsl): a particle is frozen while it is ASLEEP (bit 31 of its material word) and its cell is held at
// rest; the substep's particle kernels skip it.
fn frozen(m: u32, rest_cell: u32) -> bool { return (m & 0x80000000u) != 0u && rest_cell != 0u; }

// Air's integrated cp(T), #154. beta is in settings, shared by air, heat, view and native readback.
fn air_heat_ratio(dt: f32, beta: f32) -> f32 { return dt * (1.0 + 0.5 * beta * dt); }
fn air_temperature_rise(h: f32, beta: f32) -> f32 {
    return 2.0 * h / (1.0 + sqrt(max(1.0 + 2.0 * beta * h, 0.0)));
}
