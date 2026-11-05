// Pore water (pixel-game-4#160 stages 1 and 2, docs/adr/draft-pore-water.md): water held in a grain's pores as whole
// units in the low 24 bits of its `State.w`, the top byte its pore fluid (1, water). A pixel of liquid is U units, so a
// grain holds up to porosity x U. Once a tick, after the heat and before the sleep and the leavers, four kernels:
// `clear` and `gather` sum each cell's grains, room, held water, surplus over field capacity and liquid; `column`, a
// thread a column walking down it, decides how many liquid particles each cell's grains take in (Green-Ampt at the bed
// under a pond, the room left inside it) and how much water each cell drains to the cell below (Mualem-van Genuchten
// K(theta) at unit gradient, only what is over field capacity); `apply` makes it so: liquid particles claim a ticket
// and leave (x.y below zero, the leavers take them), grains give their drain and take their gain. Each budget is
// claimed with atomicSub and min(want, what was left), never given back, so a cell hands out exactly its budget, which
// `column` set no larger than its claimers want: the water in liquid particles plus the units held is exact.
//
// A grain's density excess is its dry one plus its water's, theta rho_w / rho_ref, written here; no other pass writes
// a grain's d except a change of form, which leaves the pore water behind (counted in `cells[LOST]`). Nothing wakes a
// grain: the liquid that leaves changes its region's count, which does.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
struct State { h: f32, w: u32, s: u32, q: i32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
// Per cell NW words, below.
@group(0) @binding(4) var<storage, read_write> cells: array<atomic<i32>>;
// Per column: the Green-Ampt credit in units, what the pond has earned and not yet taken.
@group(0) @binding(5) var<storage, read_write> cols: array<f32>;
// Row 0 the header (tick s, pixel m, the pore fluid's id); then per material id ROWW words, as pore.rs writes them.
@group(0) @binding(6) var<storage, read_write> tab: array<f32>;

// cfg: nx, ny the cells; n unused.
const NW: u32 = 10u;
const G: u32 = 0u;
const ROOM: u32 = 1u;
const HELD: u32 = 2u;
const LIQ: u32 = 3u;
const SUR: u32 = 4u;
const MAT: u32 = 5u;
const TICK: u32 = 6u;
const GAIN: u32 = 7u;
const DRAIN: u32 = 8u;
const LOST: u32 = 9u;
const ROWW: u32 = 12u;
// A pixel of liquid in units; the fluid byte.
const U: f32 = 8388608.0;
const UNITS: u32 = 0x00ffffffu;
const WATER: u32 = 0x01000000u;
// Every column walk stops here whatever the grid's height.
const MAX_ROWS: u32 = 4096u;
// A surface is a cell of at least this many pore grains (half a cell of pixels).
const BED: i32 = 2;

fn row(id: u32, w: u32) -> f32 { return tab[min(id, arrayLength(&tab) / ROWW - 1u) * ROWW + w]; }
fn kind(id: u32) -> u32 { return u32(row(id, 0u)); }
fn dt() -> f32 { return tab[0]; }
fn px() -> f32 { return tab[1]; }

// The particle's cell, or NONE for one gone, leaving or in the overhead band.
fn cell_of(p: Part) -> u32 {
    if (p.x.y < 0.0 || in_band(p.x)) { return NONE; }
    let g = floor((p.x - vec2<f32>(P.ox, P.oy)) / P.h);
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(cfg.nx) || g.y >= f32(cfg.ny)) { return NONE; }
    return u32(g.y) * cfg.nx + u32(g.x);
}

// 1 a grain that holds water, 2 a liquid particle the pores take (the pore fluid, none of it boiled off, no salt in it).
fn role(k: u32) -> u32 {
    let id = parts[k].m & 0xffffu;
    let r = kind(id);
    if (r == 3u) { return 0u; }
    if (r == 2u && (state[k].w != 0u || state[k].s != 0u)) { return 0u; }
    return r;
}

fn units(k: u32) -> i32 { return i32(state[k].w & UNITS); }
fn cap_units(id: u32) -> i32 { return i32(floor(row(id, 1u) * U)); }
fn fc_units(id: u32) -> i32 { return i32(floor(row(id, 7u) * U)); }

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= cfg.nx * cfg.ny * NW) { return; }
    atomicStore(&cells[k], 0);
}

@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let c = cell_of(p);
    let r = role(k);
    // A grain that changed form (kind 3: what a pore grain melts or freezes into, none of which boils or dissolves)
    // keeps the word it held: its water is gone with it, tallied, and the word cleared.
    if (kind(p.m & 0xffffu) == 3u && (state[k].w & 0xff000000u) == WATER) {
        atomicAdd(&cells[LOST], units(k));
        state[k].w = 0u;
        return;
    }
    if (c == NONE || r == 0u) { return; }
    let o = c * NW;
    if (r == 2u) {
        atomicAdd(&cells[o + LIQ], 1);
        return;
    }
    let mid = p.m & 0xffffu;
    let u = units(k);
    atomicAdd(&cells[o + G], 1);
    atomicAdd(&cells[o + ROOM], max(cap_units(mid) - u, 0));
    atomicAdd(&cells[o + HELD], u);
    atomicAdd(&cells[o + SUR], max(u - fc_units(mid), 0));
    atomicMax(&cells[o + MAT], i32(mid));
}

fn w(j: u32, i: u32, word: u32) -> i32 { return atomicLoad(&cells[(j * cfg.nx + i) * NW + word]); }
fn put(j: u32, i: u32, word: u32, v: i32) { atomicStore(&cells[(j * cfg.nx + i) * NW + word], v); }

// A hash in [0, 1) for dithering a fraction of a unit.
fn hash01(a: u32) -> f32 {
    var x = a * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return f32((x >> 22u) ^ x) / 4294967296.0;
}

// Mualem-van Genuchten K(theta), m/s, for material `id` (jp_materials Pores::conductivity).
fn conductivity(id: u32, theta: f32) -> f32 {
    let n = row(id, 1u);
    let tr = row(id, 2u);
    let se = clamp((theta - tr) / max(n - tr, 1e-6), 0.0, 1.0);
    let m = 1.0 - 1.0 / row(id, 4u);
    let f = 1.0 - pow(max(1.0 - pow(se, 1.0 / m), 0.0), m);
    return row(id, 6u) * sqrt(se) * f * f;
}

@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= cfg.nx) { return; }
    let ny = min(cfg.ny, MAX_ROWS);
    // The bed under a pond: walking down, liquid in cells short of a bed adds to the pond, a cell without breaks it;
    // the first cell of BED grains is the surface.
    var pond = 0;
    var js = -1;
    for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
        let j = ny - 1u - t;
        if (w(j, i, G) >= BED) { js = i32(j); break; }
        let l = w(j, i, LIQ);
        pond = select(0, pond + l, l > 0);
    }
    var credit = cols[i];
    var tickets = 0;
    if (js >= 0) {
        let s = u32(js);
        pond += w(s, i, LIQ);
        // The bed's run of BED cells below the surface: its room, and its water as the depth infiltrated, F.
        var room = 0;
        var held = 0;
        for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
            if (t > s || w(s - t, i, G) < BED) { break; }
            room += w(s - t, i, ROOM);
            held += w(s - t, i, HELD);
        }
        if (pond > 0) {
            // Green-Ampt (Green and Ampt 1911; the form in Rawls et al. 1983): f = K (1 + (h0 + psi_f) dtheta / F), taken
            // over the tick as F' = sqrt(F^2 + 2 K A dt) + K dt with A = (h0 + psi_f) dtheta, exact for each term alone.
            // A column is two pixels wide, so U units are s / 2 of depth. The bed starts dry: dtheta is the porosity.
            let mid = u32(w(s, i, MAT));
            let k = row(mid, 6u);
            let depth = px() * 0.5 / U;
            let f = f32(held) * depth;
            let a = (f32(pond) * px() * 0.5 + row(mid, 5u)) * row(mid, 1u);
            let df = sqrt(f * f + 2.0 * k * a * dt()) + k * dt() - f;
            credit += df / depth;
            tickets = min(i32(floor(credit / U)), min(pond, room / i32(U)));
            credit -= f32(tickets) * U;
            if (tickets < i32(floor(credit / U))) { credit = min(credit, U); }
            // The tickets go to the pond's lowest liquid first: the surface cell, then up through the pond.
            var rest = tickets;
            for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
                let j = s + t;
                if (rest == 0 || j >= ny) { break; }
                let l = w(j, i, LIQ);
                if (t > 0u && l == 0) { break; }
                let take = min(rest, l);
                put(j, i, TICK, take);
                rest -= take;
            }
        } else {
            credit = 0.0;
        }
    } else {
        credit = 0.0;
    }
    cols[i] = credit;
    // Down the column: each bed cell drains what is over field capacity to the bed cell below at K(theta) (unit
    // gradient), takes the Green-Ampt water in from the top of its run, then the liquid inside the run. A run is the
    // cells of BED grains one under another; its grains give their drain before they take, so what a cell can take is
    // its room, plus its drain, less what drains into it, and over a run that sums to the run's room. The Green-Ampt
    // tickets and a run's own liquid are kept within it, and handed out greedily from the top: exact.
    var ga = tickets * i32(U);
    var carry = 0;
    var inflow = 0;
    for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
        let j = ny - 1u - t;
        let g = w(j, i, G);
        if (g >= BED && (j + 1u >= ny || w(j + 1u, i, G) < BED)) {
            // The run's top: its room and the liquid in it below the surface, as whole liquid particles.
            var room = 0;
            var liq = 0;
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (t2 > j || w(j - t2, i, G) < BED) { break; }
                room += w(j - t2, i, ROOM);
                if (i32(j - t2) != js) { liq += w(j - t2, i, LIQ); }
            }
            let n = min(liq, max(room - ga, 0) / i32(U));
            carry = n * i32(U);
            var rest = n;
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (rest == 0 || t2 > j || w(j - t2, i, G) < BED) { break; }
                let jj = j - t2;
                if (i32(jj) == js) { continue; }
                let take = min(rest, w(jj, i, LIQ));
                put(jj, i, TICK, take);
                rest -= take;
            }
        }
        var drain = 0;
        if (g >= BED && j > 0u && w(j - 1u, i, G) >= BED) {
            let mid = u32(w(j, i, MAT));
            let theta = f32(w(j, i, HELD)) / (f32(g) * U);
            let q = conductivity(mid, theta) * dt() * 2.0 / px() * U;
            let dither = hash01((j * cfg.nx + i) ^ u32(w(j, i, HELD)));
            drain = min(i32(min(floor(q + dither), 1e9)), min(w(j, i, SUR), w(j - 1u, i, ROOM)));
        }
        var free = w(j, i, ROOM) + drain - inflow;
        var gain = inflow;
        if (g >= BED) {
            let a = min(ga, free);
            let b = min(carry, free - a);
            ga -= a;
            carry -= b;
            gain += a + b;
        } else if (g > 0 && (i32(j) < js || js < 0)) {
            // A grain or so on its own, out of the bed: whole liquid particles into its own room.
            let take = min(w(j, i, LIQ), free / i32(U));
            put(j, i, TICK, take);
            gain += take * i32(U);
        }
        put(j, i, GAIN, gain);
        put(j, i, DRAIN, drain);
        inflow = drain;
    }
}

// What is left of `want` in the budget at `o`: exact over all claimers since nothing is handed back.
fn claim(o: u32, want: i32) -> i32 {
    if (want <= 0) { return 0; }
    let old = atomicSub(&cells[o], want);
    return clamp(old, 0, want);
}

@compute @workgroup_size(256)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let c = cell_of(p);
    let r = role(k);
    if (c == NONE || r == 0u) { return; }
    let o = c * NW;
    if (r == 2u) {
        if (claim(o + TICK, 1) == 1) { parts[k].x.y = -1.0; }
        return;
    }
    let mid = p.m & 0xffffu;
    var u = units(k);
    let was = u;
    u -= claim(o + DRAIN, u - fc_units(mid));
    u += claim(o + GAIN, cap_units(mid) - u);
    if (u != was) {
        state[k].w = select(0u, WATER | u32(u), u > 0);
        parts[k].d = row(mid, 8u) + f32(u) / U * row(mid, 9u);
    }
}
