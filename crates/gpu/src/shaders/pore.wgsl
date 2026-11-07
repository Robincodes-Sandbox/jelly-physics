// Pore liquid (pixel-game-4#160 stages 1 and 2, #193 M1, docs/adr/draft-pore-water.md, draft-mixture.md): liquid held
// in a grain's pores as whole units in the low 24 bits of its `State.w`, the top byte its pore fluid's slot (1 water,
// the reference; pore.rs `fluids` the rest), one liquid a grain. One pass of these kernels per slot, each reading its
// own block of the table (the (grain, liquid) pairs) and its own column credit, and touching only the grains dry or
// holding its liquid. A pixel of liquid is U units, so a
// grain holds up to porosity x U. Once a tick, after the heat and before the sleep and the leavers, four kernels:
// `clear` and `gather` sum each cell's grains, room, held water, surplus over field capacity and liquid; `column`, a
// thread a column walking down it, decides how many liquid particles each cell's grains take in (Green-Ampt at the bed
// under a pond, the room left inside it) and how much water each cell drains to the cell below (Mualem-van Genuchten
// K(theta) at unit gradient, only what is over field capacity); `apply` makes it so: liquid particles claim a ticket
// and leave (x.y below zero, the leavers take them), grains give their drain and take their gain. Each budget goes out
// greedily in a fixed order of the cell's particles (docs/adr/0109-pore-share-out.md): `gather` links each cell's
// grains and its liquid particles into two lists with what each wants, and in `apply` every particle walks its cell's
// list and takes what is left of the budget after the ones before it, so a cell hands out exactly its budget, which
// `column` set no larger than they want, whatever order the threads run in. The water in liquid particles plus the
// units held is exact, and the same from the same start (ADR 0011).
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
// Per fluid a block of cfg.b rows from row cfg.a: row 0 the header (tick s, pixel m, the slot); then per material id
// ROWW words, as pore.rs writes them.
@group(0) @binding(6) var<storage, read_write> tab: array<f32>;
// Per slot whether its liquid is in the world this tick (pixel-game-4#193): slot 1's gather marks them, pore_arm.wgsl's
// `arm` reads and clears them and dispatches slots 2 and on only where marked.
@group(0) @binding(7) var<storage, read_write> pres: array<atomic<u32>>;
// The cells' lists (ADR 0109): per cell two heads, its grains' and its liquid particles' (particle index + 1, 0 for
// none), then per particle LINKW words, the next in its list, its key and, for a grain, what it may drain and its room.
@group(0) @binding(8) var<storage, read_write> links: array<atomic<u32>>;

// cfg: nx, ny the cells; n unused; a the block's first row, b its rows; c the slot; d the column credit's first word.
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
const LINKW: u32 = 4u;
// The longest list a walk follows; a cell holds a few tens of particles at most.
const MAX_WALK: u32 = 4096u;
// A pixel of liquid in units; the fluid byte.
const U: f32 = 8388608.0;
const UNITS: u32 = 0x00ffffffu;
const WATER: u32 = 0x01000000u;
// This pass's fluid byte; WATER for slot 1.
fn fluid() -> u32 { return cfg.c << 24u; }
// The most fluid slots (pore.rs MAX_FLUIDS); a material's slot-1 row word 10 is its presence code: a pore fluid's slot,
// HOLDS for a grain that may hold one (its slot byte says which), 0 for neither.
const MAX_SLOT: u32 = 8u;
const HOLDS: u32 = 255u;
// Every column walk stops here whatever the grid's height.
const MAX_ROWS: u32 = 4096u;
// A surface is a cell of at least this many pore grains (half a cell of pixels).
const BED: i32 = 2;
// A run's level is its highest cell with at least this many liquid particles in it, half its pixels (pixel-game-4#199).
const LEVEL: i32 = 2;
// A pond at least this many liquid particles deep in its column (two cells, 3 cm at 1.5 cm a pixel) has grains under
// it, not a splash (pixel-game-4#199).
const SUNK: i32 = 8;
// The thickest pocket of dry sand inside wet sand under a pond that fills at once, in cells (pixel-game-4#199).
const POCKET: u32 = 3u;

fn row(id: u32, w: u32) -> f32 { return tab[(cfg.a + min(id, cfg.b - 1u)) * ROWW + w]; }
fn kind(id: u32) -> u32 { return u32(row(id, 0u)); }
fn dt() -> f32 { return tab[cfg.a * ROWW]; }
fn px() -> f32 { return tab[cfg.a * ROWW + 1u]; }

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

// A grain this pass may fill or drain: dry, or holding this pass's liquid.
fn mine(k: u32) -> bool { let b = state[k].w & 0xff000000u; return b == 0u || b == fluid(); }
// The units of this pass's liquid a grain holds; none for a grain holding another.
fn units(k: u32) -> i32 { return select(0, i32(state[k].w & UNITS), (state[k].w & 0xff000000u) == fluid()); }
fn cap_units(id: u32) -> i32 { return i32(floor(row(id, 1u) * U)); }
fn fc_units(id: u32) -> i32 { return i32(floor(row(id, 7u) * U)); }

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= cfg.nx * cfg.ny * NW) { return; }
    atomicStore(&cells[k], 0);
    if (k < cfg.nx * cfg.ny * 2u) { atomicStore(&links[k], 0u); }
}

// A particle's key, from where it is: the order a cell's budgets go out in, pseudo-random over a cell's pixels so no
// corner of a cell always wets first.
fn scramble(a: u32) -> u32 {
    var x = a * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
fn key_of(p: Part) -> u32 { return scramble(bitcast<u32>(p.x.x) ^ scramble(bitcast<u32>(p.x.y))); }
fn node(k: u32) -> u32 { return cfg.nx * cfg.ny * 2u + k * LINKW; }
// Puts particle k at the head of list `h` with its key and, for a grain, its drain and room.
fn link(h: u32, k: u32, key: u32, s: i32, room: i32) {
    let n = node(k);
    atomicStore(&links[n], atomicExchange(&links[h], k + 1u));
    atomicStore(&links[n + 1u], key);
    atomicStore(&links[n + 2u], u32(s));
    atomicStore(&links[n + 3u], u32(room));
}
// Whether particle j goes before particle k: by key, then by x (which `apply` never writes), then by index, which
// only two particles at one x with one key in one cell could reach.
fn before(j: u32, kj: u32, k: u32, kk: u32) -> bool {
    if (kj != kk) { return kj < kk; }
    let xj = bitcast<u32>(parts[j].x.x);
    let xk = bitcast<u32>(parts[k].x.x);
    if (xj != xk) { return xj < xk; }
    return j < k;
}

// Slot 1's gather marks the slot of every pore liquid particle and of every grain holding liquid of a later slot, so
// a world without them runs one pass. Marks only what is unmarked, so few threads write.
fn mark(k: u32, id: u32) {
    let code = u32(row(id, 10u));
    let s = select(code, state[k].w >> 24u, code == HOLDS);
    if (s >= 2u && s <= MAX_SLOT && atomicLoad(&pres[s]) == 0u) { atomicStore(&pres[s], 1u); }
}

@compute @workgroup_size(256)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (cfg.c == 1u) { mark(k, p.m & 0xffffu); }
    let c = cell_of(p);
    let r = role(k);
    // A grain that changed form (kind 3: what a pore grain melts or freezes into, none of which boils or dissolves)
    // keeps the word it held: its water is gone with it, tallied, and the word cleared.
    if (kind(p.m & 0xffffu) == 3u && (state[k].w & 0xff000000u) == fluid()) {
        atomicAdd(&cells[LOST], units(k));
        state[k].w = 0u;
        return;
    }
    if (c == NONE || r == 0u) { return; }
    let o = c * NW;
    if (r == 2u) {
        atomicAdd(&cells[o + LIQ], 1);
        link(c * 2u + 1u, k, key_of(p), 0, 0);
        return;
    }
    let mid = p.m & 0xffffu;
    let u = units(k);
    // A grain holding another liquid is full to this one.
    let room = select(0, max(cap_units(mid) - u, 0), mine(k));
    let s = max(u - fc_units(mid), 0);
    atomicAdd(&cells[o + G], 1);
    atomicAdd(&cells[o + ROOM], room);
    atomicAdd(&cells[o + HELD], u);
    atomicAdd(&cells[o + SUR], s);
    atomicMax(&cells[o + MAT], i32(mid));
    if (mine(k)) { link(c * 2u, k, key_of(p), s, room); }
}

fn w(j: u32, i: u32, word: u32) -> i32 { return atomicLoad(&cells[(j * cfg.nx + i) * NW + word]); }
fn put(j: u32, i: u32, word: u32, v: i32) { atomicStore(&cells[(j * cfg.nx + i) * NW + word], v); }

// A hash in [0, 1) for dithering a fraction of a unit.
fn hash01(a: u32) -> f32 { return f32(scramble(a)) / 4294967296.0; }

// Mualem-van Genuchten K(theta), m/s, for material `id` (jp_materials Pores::conductivity).
fn conductivity(id: u32, theta: f32) -> f32 {
    let n = row(id, 1u);
    let tr = row(id, 2u);
    let se = clamp((theta - tr) / max(n - tr, 1e-6), 0.0, 1.0);
    let m = 1.0 - 1.0 / row(id, 4u);
    let f = 1.0 - pow(max(1.0 - pow(se, 1.0 / m), 0.0), m);
    return row(id, 6u) * sqrt(se) * f * f;
}

fn net(j: u32, i: u32) -> i32 { return w(j, i, ROOM); }
// A cell at least half liquid: half its four pixels, and no fewer liquid particles than grains (pixel-game-4#199).
fn half(j: u32, i: u32) -> bool { let l = w(j, i, LIQ); return l >= 2 && l >= w(j, i, G); }
// A cell with water beside it: a neighbouring column's cell at the same height at least half liquid.
fn beside(j: u32, i: u32) -> bool { return (i > 0u && half(j, i - 1u)) || (i + 1u < cfg.nx && half(j, i + 1u)); }
// Whole liquid particles that fit in `units` of room, rounded down: no grain is given more than it holds.
fn whole(units: i32) -> i32 { return units / i32(U); }
// A sum of rooms that stops short of overflowing: a deep dry bed's would pass i32's top.
fn sat(a: i32, b: i32) -> i32 { return select(a + b, 2147483647, a > 2147483647 - b); }

@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= cfg.nx) { return; }
    let ny = min(cfg.ny, MAX_ROWS);
    // The bed under a pond: walking down, liquid in cells short of a bed adds to the pond, a cell without breaks it;
    // the first cell of BED grains is the surface. The pond's loose grains' room and its top cell come with it.
    var pond = 0;
    var proom = 0;
    var ptop = -1;
    var js = -1;
    for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
        let j = ny - 1u - t;
        if (w(j, i, G) >= BED) { js = i32(j); break; }
        let l = w(j, i, LIQ);
        if (l > 0) {
            if (pond == 0) { ptop = i32(j); proom = 0; }
            pond += l;
            proom = sat(proom, net(j, i));
        } else {
            pond = 0;
            proom = 0;
            ptop = -1;
        }
    }
    var credit = cols[cfg.d + i];
    var tickets = 0;
    // Grains in liquid (pixel-game-4#194): the pond's loose grains and the wetted top of the bed under it (the surface
    // cell and the cells below it already half full or more, so never past the front) fill at once, as many whole
    // particles as their room holds, taken from the pond. `sub` is that water and `fill` the bed's part of it, water
    // through the face, so a debt on the Green-Ampt credit; it goes down the run with the Green-Ampt water.
    var sub = 0;
    var subn = 0;
    var fill = 0;
    if (js >= 0) {
        let s = u32(js);
        pond += w(s, i, LIQ);
        if (ptop < 0) { ptop = js; }
        // The bed's run of BED cells below the surface: its room, and the water under its surface cell as the depth
        // infiltrated, F. The surface cell is in the pond and fills at once, so it is not water through the face: counted
        // in F it would put the front past the stop before Green-Ampt began, under any depth of water (#200).
        var room = 0;
        var held = 0;
        var wroom = 0;
        var wet = true;
        var bot = s;
        for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
            if (t > s || w(s - t, i, G) < BED) { break; }
            let r = net(s - t, i);
            // A cell with a half-full one under it, within POCKET cells, is a pocket in wet sand, not the front: water is
            // all round it (sand that sank through water and was buried with dry grains among it).
            var under = false;
            for (var k = 1u; k <= POCKET && t + k <= s; k++) {
                let jk = s - t - k;
                if (w(jk, i, G) < BED) { break; }
                if (w(jk, i, HELD) >= net(jk, i)) { under = true; break; }
            }
            wet = wet && (t == 0u || w(s - t, i, HELD) >= r || under);
            if (wet) { wroom = sat(wroom, r); }
            room = sat(room, r);
            if (t > 0u) { held = sat(held, w(s - t, i, HELD)); }
            bot = s - t;
        }
        // A run with water under it and a pond of SUNK over it is not a bed but grains sinking through the pool (a dense
        // stream gone under, #199): all of it is in the water and fills at once. A splash on a stream still in the air is
        // not a pond.
        if (bot > 0u && half(bot - 1u, i) && pond >= SUNK) { wroom = room; }
        if (pond > 0) {
            subn = min(pond, whole(sat(proom, wroom)));
            sub = subn * i32(U);
            fill = sub - min(sub, proom);
            credit -= f32(fill);
            // Green-Ampt (Green and Ampt 1911; the form in Rawls et al. 1983): f = K (1 + (h0 + psi_f) dtheta / F), taken
            // over the tick as F' = sqrt(F^2 + 2 K A dt) + K dt with A = (h0 + psi_f) dtheta, exact for each term alone.
            // A column is two pixels wide, so U units are s / 2 of depth. The bed starts dry: dtheta is the porosity.
            let mid = u32(w(s, i, MAT));
            let k = row(mid, 6u);
            let depth = px() * 0.5 / U;
            let f = f32(held) * depth;
            let a = (f32(pond) * px() * 0.5 + row(mid, 5u)) * row(mid, 1u);
            // Robin's rule for #160: no soaking that takes an hour. The front stops once it is slower than a pixel in
            // two seconds, f / dtheta < px / 2 s: what would be wet in the first ten seconds or so, then no more.
            let fast = k * (1.0 + a / max(f, 1e-9)) / max(row(mid, 1u), 1e-6) >= px() / 2.0;
            let df = select(0.0, sqrt(f * f + 2.0 * k * a * dt()) + k * dt() - f, fast);
            credit += df / depth;
            tickets = max(min(i32(floor(credit / U)), min(pond - subn, (room - fill) / i32(U))), 0);
            credit -= f32(tickets) * U;
            if (tickets < i32(floor(credit / U))) { credit = min(credit, U); }
            if (!fast) { credit = 0.0; }
            // The tickets go to the pond's lowest liquid first: the surface cell, then up through the pond.
            var rest = tickets + subn;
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
    cols[cfg.d + i] = credit;
    // Down the column: each bed cell drains what is over field capacity to the bed cell below at K(theta) (unit
    // gradient), takes the Green-Ampt water in from the top of its run, then the liquid inside the run. A run is the
    // cells of BED grains one under another; its grains give their drain before they take, so what a cell can take is
    // its room, plus its drain, less what drains into it, and over a run that sums to the run's room. The Green-Ampt
    // tickets and a run's own liquid are kept within it, handed out greedily from the top (the liquid from its level
    // down): exact.
    // Liquid cells short of a bed away from the surface's pond are segments
    // whose loose grains take their own segment's liquid at once, as the pond's do.
    var ga = tickets * i32(U) + fill;
    var carry = 0;
    var lvl = -1;
    var res = 0;
    var resj = -1;
    var resb = i32(ny);
    var inflow = 0;
    var subl = sub - fill;
    var segl = 0;
    var seg_end = -1;
    for (var t = 0u; t < MAX_ROWS && t < ny; t++) {
        let j = ny - 1u - t;
        let g = w(j, i, G);
        let l = w(j, i, LIQ);
        let in_pond = js >= 0 && i32(j) > js && i32(j) <= ptop;
        if (!in_pond && g < BED && l > 0 && seg_end < 0 && i32(j) < resb) {
            // A segment's top: its loose grains' room and its liquid, the tickets from its top down.
            var sroom = 0;
            var sliq = 0;
            var e = -1;
            var sb = i32(j);
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (t2 > j || w(j - t2, i, G) >= BED || w(j - t2, i, LIQ) == 0) { break; }
                sb = i32(j - t2);
                sroom = sat(sroom, net(j - t2, i));
                sliq += w(j - t2, i, LIQ);
                if (w(j - t2, i, G) > 0) { e = i32(j - t2); }
            }
            var rest = select(0, min(sliq, whole(sroom)), e >= 0);
            segl = rest * i32(U);
            seg_end = select(-1, e, rest > 0);
            // Once the run over it has its tickets here, the segment is done: a second top inside it would write them over.
            if (i32(j) == resj) { rest += res; res = 0; resj = -1; resb = sb; }
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (rest == 0 || t2 > j || w(j - t2, i, G) >= BED || w(j - t2, i, LIQ) == 0) { break; }
                let take = min(rest, w(j - t2, i, LIQ));
                put(j - t2, i, TICK, take);
                rest -= take;
            }
        }
        if (g >= BED && (j + 1u >= ny || w(j + 1u, i, G) < BED)) {
            // The run's top: the liquid in it below the surface, as whole liquid particles, goes only to grains in it
            // (pixel-game-4#199). A run with water on it (the cell over its top at least half liquid) is under water to
            // its top; any other run's level is its highest cell with LEVEL liquid particles in it. The cells from the
            // level down are in the water and take the liquid in them, and nothing above takes any (a stream that runs
            // from the air into a pool is one run, and its dry top is not in the water). The room they can take: theirs,
            // less what the Green-Ampt water spills past the cells above, less the most the cell over the level can
            // drain into it. A run whose bottom is in the pool, water beside it and under it, is plunging into the water
            // (a stream poured in): the water under it is the water it is in, so what its own grains' room leaves of it
            // comes into the run's cells in the water too, by the tickets of the segment under it.
            var above = 0;
            var below = 0;
            var liq = 0;
            var bot = j;
            for (var t2 = 1u; t2 < MAX_ROWS && t2 <= j; t2++) {
                if (w(j - t2, i, G) < BED) { break; }
                bot = j - t2;
            }
            let plunge = bot > 0u && beside(bot, i) && w(bot - 1u, i, LIQ) > 0;
            lvl = select(-1, i32(j), j + 1u < ny && half(j + 1u, i));
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (t2 > j || w(j - t2, i, G) < BED) { break; }
                let jj = j - t2;
                if (lvl < 0 && i32(jj) != js && (w(jj, i, LIQ) >= LEVEL || (jj == bot && plunge))) {
                    lvl = i32(jj);
                    if (jj < j) { below = -min(w(jj + 1u, i, SUR), w(jj, i, ROOM)); }
                }
                if (lvl < 0) { above = sat(above, net(jj, i)); } else { below = sat(below, net(jj, i)); }
                if (lvl >= 0 && i32(jj) != js) { liq += w(jj, i, LIQ); }
            }
            var avail = 0;
            if (plunge) {
                var sroom = 0;
                var sliq = 0;
                var e = -1;
                for (var t2 = 1u; t2 < MAX_ROWS && t2 <= bot; t2++) {
                    let jj = bot - t2;
                    if (w(jj, i, G) >= BED || w(jj, i, LIQ) == 0) { break; }
                    sroom = sat(sroom, net(jj, i));
                    sliq += w(jj, i, LIQ);
                    if (w(jj, i, G) > 0) { e = i32(jj); }
                }
                avail = sliq - select(0, min(sliq, whole(sroom)), e >= 0);
            }
            let n = min(liq + avail, whole(max(below - max(ga - above, 0), 0)));
            carry = n * i32(U);
            res = n - min(liq, n);
            resj = select(-1, i32(bot) - 1, res > 0);
            var rest = n - res;
            for (var t2 = 0u; t2 < MAX_ROWS && t2 < ny; t2++) {
                if (rest == 0 || t2 > j || w(j - t2, i, G) < BED) { break; }
                let jj = j - t2;
                if (i32(jj) == js || i32(jj) > lvl) { continue; }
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
        var free = max(w(j, i, ROOM) + drain - inflow, 0);
        var gain = inflow;
        if (in_pond) {
            let take = min(subl, free);
            subl -= take;
            gain += take;
            free = max(free - take, 0);
        }
        if (seg_end >= 0) {
            let take = select(min(segl, free), segl, i32(j) == seg_end);
            segl -= take;
            gain += take;
            free = max(free - take, 0);
            if (i32(j) == seg_end) { seg_end = -1; }
        }
        if (g >= BED) {
            let a = min(ga, free);
            let b = select(0, min(carry, free - a), i32(j) <= lvl);
            ga -= a;
            carry -= b;
            gain += a + b;
            if (j == 0u || w(j - 1u, i, G) < BED) {
                gain += ga + carry;
                ga = 0;
                carry = 0;
            }
        }
        put(j, i, GAIN, gain);
        put(j, i, DRAIN, drain);
        inflow = drain;
    }
}

// Each budget goes out greedily down the cell's list in `before` order, every particle working out from the ones before
// it what is left for it (ADR 0109): no particle reads another's state, which this kernel writes, only the list.
@compute @workgroup_size(256)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let c = cell_of(p);
    let r = role(k);
    if (c == NONE || r == 0u) { return; }
    let o = c * NW;
    let me = atomicLoad(&links[node(k) + 1u]);
    if (r == 2u) {
        // The first TICK liquid particles in the list leave.
        let tick = atomicLoad(&cells[o + TICK]);
        if (tick <= 0) { return; }
        var ahead = 0;
        var j = atomicLoad(&links[c * 2u + 1u]);
        for (var t = 0u; t < MAX_WALK && j != 0u && ahead < tick; t++) {
            let n = node(j - 1u);
            if (j - 1u != k && before(j - 1u, atomicLoad(&links[n + 1u]), k, me)) { ahead += 1; }
            j = atomicLoad(&links[n]);
        }
        if (ahead < tick && j == 0u) { parts[k].x.y = -1.0; }
        return;
    }
    if (!mine(k)) { return; }
    // What the grains before this one may drain, and their room. Greedy, the ones before drain min(DRAIN, that) between
    // them, and want their room plus their drain.
    var sur = 0;
    var room = 0;
    var j = atomicLoad(&links[c * 2u]);
    for (var t = 0u; t < MAX_WALK && j != 0u; t++) {
        let n = node(j - 1u);
        if (j - 1u != k && before(j - 1u, atomicLoad(&links[n + 1u]), k, me)) {
            sur = sat(sur, i32(atomicLoad(&links[n + 2u])));
            room = sat(room, i32(atomicLoad(&links[n + 3u])));
        }
        j = atomicLoad(&links[n]);
    }
    // Past the walk's end this grain cannot know what is left; it takes nothing (no cell comes near it).
    if (j != 0u) { return; }
    let n = node(k);
    let s = i32(atomicLoad(&links[n + 2u]));
    let budget = atomicLoad(&cells[o + DRAIN]);
    let drain = clamp(budget - sur, 0, s);
    let gain = clamp(atomicLoad(&cells[o + GAIN]) - sat(room, min(budget, sur)), 0, i32(atomicLoad(&links[n + 3u])) + drain);
    if (gain != drain) {
        let mid = p.m & 0xffffu;
        let u = units(k) - drain + gain;
        state[k].w = select(0u, fluid() | u32(u), u > 0);
        parts[k].d = row(mid, 8u) + f32(u) / U * row(mid, 9u);
    }
}
