// Liquid crossing between flats (ADR 0050 stage C), one pair of neighbouring flats a tick, a in front of b. A unit is a
// column of b and the ka columns of a in front of it (ka 2 from the front to the first flat behind, at twice the
// scale; 1 between two back flats). Each column's occupancy, ground and matter, gives its surface, and its top liquid
// particle its head (xsurf); a unit's level is the median head over the wet columns about it, less the flat's sea level
// and times its pixel in metres its eta. A unit carries a discharge q, m^2/s from a to b, driven across the flats'
// spacing dz by the shallow-water law dq/dt = -g h (eta_b - eta_a) / dz, h the water over the higher of the two beds,
// damped over tau and by a laminar film's drag 3 nu q / h^2, nu the donor's kinematic viscosity as its particles' heat
// leaves it: nothing for water, and for lava or tar the slow lubrication flux g h^3 / (3 nu) of the slope. A viscous
// liquid's film must first creep across dz: a front per unit advances at the film's mean speed and lets it trade only
// once across. Owed volume gathers in an accumulator in b particles; at a whole one, ra particles of a's top
// liquid (ra = ka^2, a b particle standing for that many of a's) are taken out and one b particle added on b's surface, or
// the reverse. Whole particles of one material each way: mass per material is exact over the flats. Which top
// particles a donor gives depends on the order threads land in, as the leavers' slots do; the live view is no
// reference. Taken particles are put below the world and leave with the leavers after this.
//
// Grains cross by the BCRE thin-layer avalanche: where one side's bed, its ground or the top of its grains, stands over
// the other's by more than dz tan(phi), phi the donor grain's repose, the layer over repose rolls down across dz as a
// granular avalanche of its own thickness e, at the speed sqrt(g e): q = e sqrt(g e) / 2, the half of the excess that
// brings the two sides to repose, carried over the time a grain takes to cross. The same whole-particle trades, on a
// tick the unit trades no liquid; the grains are taken from the donor's top band under its bed and land on the
// receiver's surface, through any water over it.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
struct State { h: f32, w: u32, s: u32, q: i32 }
struct Count {
    np: atomic<u32>, n: u32, cap: u32, _w: u32,
    gone: atomic<u32>, holes: atomic<u32>, movers: atomic<u32>, _p: u32,
}
// The pair this tick, written by `live/cross.rs` before each: the look's columns and flats, the pair's sea levels in
// rows above each flat's floor and their pixels in front pixels, the spacing in metres, the pair's step and damping;
// then the spawned slots claimed and written.
struct Xp {
    w: u32, nflat: u32, fh: u32, fstride: u32,
    x0: i32, y0: i32, pair: u32, lmask: u32,
    ka: u32, ra: u32, la: f32, lb: f32,
    sa: f32, sb: f32, dz: f32, dt: f32,
    tau: f32, used: atomic<u32>, wrote: atomic<u32>, _p: u32,
    // Per material id: kinematic viscosity at the hot point, m^2/s (0 for thin liquids); enthalpy J/kg at the hot
    // point and the cold; d ln viscosity per J/kg of cooling, 0 for a fixed viscosity (viscosity_mu.wgsl's curve).
    visc: array<vec4<f32>, 32>,
    // Per material id, four to a vector: tan of a grain's angle of repose, 0 for anything that is no grain.
    tanphi: array<vec4<f32>, 8>,
}
// A unit's front is where its viscous film has crept to across dz, metres, positive toward b; fmat the film's liquid;
// _a to _d the levels, the film's depth and its viscosity, for the probes. grain is 1 where this tick's trade is grains;
// gacc owes grains as acc owes liquid, gq is their discharge, m^2/s from a to b, and gex the excess over repose, metres.
struct Unit {
    q: f32, acc: f32, want: i32, mat: u32, claim: atomic<u32>, _a: u32, _b: u32, _c: u32,
    front: f32, fmat: u32, _d: u32, grain: u32, gacc: f32, gq: f32, gex: f32, _g: u32,
}

@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
@group(0) @binding(4) var<storage, read_write> live: Count;
@group(0) @binding(5) var<storage, read_write> solid_px: array<u32>;
@group(0) @binding(6) var<storage, read_write> xp: Xp;
// Per side (0 a, 1 b) and column, WORDS words: the matter count, the liquid count, the top liquid particle's
// (row + 1) << 8 | material, the surface's height in rows, then a bit per row under OCC_ROWS for whether anything is
// there, ground or matter; past those (see WORDS) the grains' and the ground's.
@group(0) @binding(7) var<storage, read_write> col: array<atomic<u32>>;
// Per pair and b column.
@group(0) @binding(8) var<storage, read_write> units: array<Unit>;
// Per b column, the donors claimed this tick.
@group(0) @binding(9) var<storage, read_write> sel: array<u32>;
// The particle-wide kernels' workgroups, from the count: the slots past it are never launched.
@group(0) @binding(10) var<storage, read_write> args: array<u32>;

// Rows under a column's counted height a donor particle may sit: the top band, deeper than a tick's trade.
const BAND: i32 = 12;
// b particles a unit trades a tick at most, and the donors it may claim (QMAX quanta of up to 16).
const QMAX: i32 = 4;
const SEL: u32 = 64u;
// Units either side whose wet columns a level is averaged over.
const SPAN: u32 = 3u;
// The tallest flat a column's solid pixels are counted through.
const MAX_ROWS: u32 = 4096u;
// Words a column keeps, and the rows its occupancy covers (8 words of 32): matter, liquid, top, surface, occupancy,
// head, viscous liquid, the top thin liquid's row plus one, the viscous liquid's thinness summed in RFX; the top
// standing grain's (row + 1) << 8 | material, the ground's top row plus one, the bed's height in rows.
const WORDS: u32 = 20u;
const OCC_ROWS: u32 = 256u;
// The fastest a crossing particle arrives, m/s.
const VMAX: f32 = 4.0;
// A grain falling faster than this, m/s, is in the air: no part of any bed.
const VFALL: f32 = 0.5;
// Empty rows between a column's top liquid particle and its surface that make that particle a drop over the column
// rather than the top of the water in it.
const GAP: u32 = 4u;
// Liquid falling faster than from rest through GAP of its flat's rows is a jet or a drop: no part of a column's height,
// no donor. Own units, sqrt(2 g GAP s / scale): 1.1 m/s in front, 1.5 m/s a flat behind (bug 37: a slosh falls ~1).
fn vfall(side: u32) -> f32 { return sqrt(2.0 * P.g * f32(GAP) * P.s / select(xp.sa, xp.sb, side == 1u)); }
// A viscous particle's thinness, its material's hot viscosity over its own, in fixed point, at most RMAX (past the hot
// point it thins on): 4095 particles a column before the sum overflows.
const RFX: f32 = 65536.0;
const RMAX: f32 = 16.0;
// The least mean thinness a column is taken at: a crust at the cold point, lava's 3e-4, still crawls.
const RMIN: f32 = 1e-5;
// Units either side whose beds a grain level takes the median of: a stray grain is no heap, a heap is wider.
const GSPAN: u32 = 1u;

fn liquid(m: u32) -> bool { return m < 32u && ((xp.lmask >> m) & 1u) != 0u; }
fn tan_phi(m: u32) -> f32 { let k = min(m, 31u); return xp.tanphi[k / 4u][k % 4u]; }
fn cell(side: u32, x: u32, k: u32) -> u32 { return WORDS * (side * xp.w + x) + k; }
fn flat_of(side: u32) -> u32 { return xp.pair + side; }
// The first of a unit's a columns; the unit of an a column.
fn first_a(u: u32) -> i32 { return i32(xp.ka * u) - i32((xp.ka - 1u) * (xp.w / 2u)); }
fn unit_of(x: u32) -> u32 { return (x + (xp.ka - 1u) * (xp.w / 2u)) / xp.ka; }

// A particle's side of the pair (-1 for neither), look column and row above its flat's floor.
fn place(p: Part) -> vec3<i32> {
    let none = vec3<i32>(-1);
    if (!(abs(p.x.x) < 1e6 && abs(p.x.y) < 1e6)) { return none; }
    let px = i32(floor(p.x.x / P.s)) - xp.x0;
    let py = i32(floor(p.x.y / P.s)) - xp.y0;
    if (px < 0 || px >= i32(xp.w) || py < 0) { return none; }
    let f = py / i32(xp.fstride);
    let r = py - f * i32(xp.fstride);
    let side = f - i32(xp.pair);
    if (r >= i32(xp.fh) || side < 0 || side > 1) { return none; }
    return vec3<i32>(side, px, r);
}

// The ground's pixel at a look pixel of flat f, row r: whether it is solid.
fn solid(x: i32, f: u32, r: i32) -> bool {
    let wx = (f32(xp.x0 + x) + 0.5) * P.s;
    let wy = (f32(xp.y0 + i32(f * xp.fstride) + r) + 0.5) * P.s;
    let gx = i32(floor((wx - P.ox) / P.s));
    let gy = i32(floor((wy - P.oy) / P.s));
    let w = 2 * i32(P.nx);
    if (gx < 0 || gy < 0 || gx >= w || gy >= 2 * i32(P.ny)) { return true; }
    return solid_px[u32(gy * w + gx)] == 1u;
}

// Each column of the pair starts at its solid pixels.
@compute @workgroup_size(256)
fn xclear(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i == 0u) {
        args[0] = min((atomicLoad(&live.np) + 255u) / 256u, 65535u);
        args[1] = 1u;
        args[2] = 1u;
    }
    if (i >= 2u * xp.w) { return; }
    let side = i / xp.w;
    let x = i % xp.w;
    var n = 0u;
    var ground = 0u;
    var bits = array<u32, 8>();
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= xp.fh) { break; }
        if (solid(i32(x), flat_of(side), i32(r))) {
            n += 1u;
            ground = r + 1u;
            if (r < OCC_ROWS) { bits[r / 32u] |= 1u << (r % 32u); }
        }
    }
    atomicStore(&col[cell(side, x, 0u)], n);
    atomicStore(&col[cell(side, x, 1u)], 0u);
    atomicStore(&col[cell(side, x, 2u)], 0u);
    atomicStore(&col[cell(side, x, 3u)], 0u);
    atomicStore(&col[cell(side, x, 13u)], 0u);
    atomicStore(&col[cell(side, x, 14u)], 0u);
    atomicStore(&col[cell(side, x, 15u)], 0u);
    atomicStore(&col[cell(side, x, 16u)], 0u);
    atomicStore(&col[cell(side, x, 17u)], ground);
    atomicStore(&col[cell(side, x, 18u)], 0u);
    for (var k = 0u; k < 8u; k++) { atomicStore(&col[cell(side, x, 4u + k)], bits[k]); }
}

@compute @workgroup_size(256)
fn xcount(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    let p = parts[k];
    let at = place(p);
    if (at.x < 0) { return; }
    let side = u32(at.x);
    let x = u32(at.y);
    atomicAdd(&col[cell(side, x, 0u)], 1u);
    let m = p.m & 0xffffu;
    if (liquid(m)) {
        atomicAdd(&col[cell(side, x, 1u)], 1u);
        // A viscous film is what stands on the column, not a pour's jet falling through it.
        if (xp.visc[min(m, 31u)].x > 0.0) {
            if (p.v.y >= -vfall(side)) {
                atomicAdd(&col[cell(side, x, 13u)], 1u);
                atomicAdd(&col[cell(side, x, 15u)], u32(round(thinness(m, state[k].h) * RFX)));
            }
        } else { atomicMax(&col[cell(side, x, 14u)], u32(at.z) + 1u); }
        if (p.v.y < -vfall(side)) { return; }
        atomicMax(&col[cell(side, x, 2u)], ((u32(at.z) + 1u) << 8u) | min(m, 255u));
    } else if (p.v.y >= -VFALL) {
        atomicMax(&col[cell(side, x, 16u)], ((u32(at.z) + 1u) << 8u) | min(m, 255u));
    }
    let r = u32(at.z);
    if (r < OCC_ROWS) { atomicOr(&col[cell(side, x, 4u + r / 32u)], 1u << (r % 32u)); }
}

// Each column's surface: the highest filled row, ground or matter, with at least two of the three rows under it filled.
// Water stands 0.85 to 1.15 particles a pixel from column to column at rest under a flat surface, so its count is no
// measure of height, and holes in its top rows would put a first run of filled rows a row or two under the top. Spray
// and droplets above a hole are not counted, nor are the holes in loose soil that a scan up from the floor stops at.
fn filled(side: u32, x: u32, r: u32) -> u32 {
    return (atomicLoad(&col[cell(side, x, 4u + r / 32u)]) >> (r % 32u)) & 1u;
}

@compute @workgroup_size(256)
fn xsurf(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= 2u * xp.w) { return; }
    let side = i / xp.w;
    let x = i % xp.w;
    let top = min(xp.fh, OCC_ROWS);
    var h = 0u;
    for (var k = 0u; k < OCC_ROWS; k++) {
        if (k + 3u >= top) { break; }
        let r = top - 1u - k;
        if (filled(side, x, r) == 1u && filled(side, x, r - 1u) + filled(side, x, r - 2u) + filled(side, x, r - 3u) >= 2u) {
            h = r + 1u;
            break;
        }
    }
    atomicStore(&col[cell(side, x, 3u)], h);
    // The head: the top liquid particle where it stands in pores under the surface, or over it with no GAP empty rows
    // between, as a thin film over soil does whose sparse rows the window misses; else the surface. A droplet the
    // median in level() drops; a jet's slow head over the air under it fails the gap.
    let t = min(atomicLoad(&col[cell(side, x, 2u)]) >> 8u, top);
    var head = h;
    if (t > 0u && t <= h) { head = t; }
    if (t > h) {
        var run = 0u;
        var most = 0u;
        for (var k = 0u; k < OCC_ROWS; k++) {
            let r = t - 1u - k;
            if (r < h || k >= t) { break; }
            run = select(0u, run + 1u, filled(side, x, r) == 0u);
            most = max(most, run);
        }
        head = select(h, t, most < GAP);
    }
    atomicStore(&col[cell(side, x, 12u)], head);
    // The bed: the ground, or the grains' top found as the surface is, scanning down from the top standing grain, so
    // one grain resting over the heap or in the water over it is not its height.
    let g = min(atomicLoad(&col[cell(side, x, 16u)]) >> 8u, top);
    var bed = atomicLoad(&col[cell(side, x, 17u)]);
    for (var k = 0u; k < OCC_ROWS; k++) {
        if (k >= g || g - k <= bed + 3u) { break; }
        let r = g - 1u - k;
        if (filled(side, x, r) == 1u && filled(side, x, r - 1u) + filled(side, x, r - 2u) + filled(side, x, r - 3u) >= 2u) {
            bed = r + 1u;
            break;
        }
    }
    atomicStore(&col[cell(side, x, 18u)], bed);
}

// The height that drives liquid in column x, as xsurf found it.
fn head(side: u32, x: u32) -> u32 {
    return atomicLoad(&col[cell(side, x, 12u)]);
}

// A side's head and liquid count over columns x0 to x0 + n - 1. Where they hold liquid, over the wet columns within
// SPAN units either side: the median head, which drops droplets and stray columns, and the mean count. Where they are
// dry, their own.
fn level(side: u32, x0: i32, n: u32) -> vec2<f32> {
    var own = vec2<f32>(0.0);
    var heads = array<f32, 28>();
    var m = 0u;
    var wet = 0.0;
    for (var k = 0u; k < 4u * (2u * SPAN + 1u); k++) {
        if (k >= n * (2u * SPAN + 1u)) { break; }
        let x = x0 + i32(k) - i32(n * SPAN);
        if (x < 0 || x >= i32(xp.w)) { continue; }
        let c = vec2<f32>(f32(head(side, u32(x))), f32(atomicLoad(&col[cell(side, u32(x), 1u)])));
        if (x >= x0 && x < x0 + i32(n)) { own += c / f32(n); }
        if (c.y > 0.0) {
            // Insertion into the sorted heads.
            var j = m;
            for (var t = 0u; t < 28u; t++) {
                if (j == 0u || heads[j - 1u] <= c.x) { break; }
                heads[j] = heads[j - 1u];
                j -= 1u;
            }
            heads[j] = c.x;
            m += 1u;
            wet += c.y;
        }
    }
    if (own.y <= 0.0 || m == 0u) { return own; }
    let mid = 0.5 * (heads[(m - 1u) / 2u] + heads[m / 2u]);
    return vec2<f32>(mid, wet / f32(m));
}

// The median bed over n columns from x0 and GSPAN units of them either side, rows.
fn bed_level(side: u32, x0: i32, n: u32) -> f32 {
    var beds = array<f32, 12>();
    var m = 0u;
    for (var k = 0u; k < 4u * (2u * GSPAN + 1u); k++) {
        if (k >= n * (2u * GSPAN + 1u)) { break; }
        let x = x0 + i32(k) - i32(n * GSPAN);
        if (x < 0 || x >= i32(xp.w)) { continue; }
        let b = f32(atomicLoad(&col[cell(side, u32(x), 18u)]));
        var j = m;
        for (var t = 0u; t < 12u; t++) {
            if (j == 0u || beds[j - 1u] <= b) { break; }
            beds[j] = beds[j - 1u];
            j -= 1u;
        }
        beds[j] = b;
        m += 1u;
    }
    if (m == 0u) { return 0.0; }
    return 0.5 * (beds[(m - 1u) / 2u] + beds[m / 2u]);
}

// A column's viscous film, rows: from its top liquid down to the top thin liquid under it, as lava sinking through
// the sea or crude floating on it; where it holds none, its viscous liquid, about a particle a pixel.
fn film_of(side: u32, x: u32) -> f32 {
    let top = atomicLoad(&col[cell(side, x, 2u)]) >> 8u;
    let thin = atomicLoad(&col[cell(side, x, 14u)]);
    if (thin == 0u || thin > top) { return f32(atomicLoad(&col[cell(side, x, 13u)])); }
    return f32(top - thin);
}

// How much thinner a viscous particle of material m at enthalpy h is than at its hot point, as viscosity_mu.wgsl's
// curve: under 1 as it cools, held at the cold point.
fn thinness(m: u32, h: f32) -> f32 {
    let c = xp.visc[min(m, 31u)];
    let r = exp(-c.w * (c.y - max(h, c.z)));
    return select(1.0, clamp(r, 0.0, RMAX), r == r && c.w != 0.0);
}

// The viscosity of the viscous liquid over n columns from x0 of `side`: its hot one over its particles' mean thinness.
fn viscosity(side: u32, x0: u32, n: u32, hot: f32) -> f32 {
    var count = 0.0;
    var sum = 0.0;
    for (var k = 0u; k < 4u; k++) {
        if (k >= n) { break; }
        count += f32(atomicLoad(&col[cell(side, x0 + k, 13u)]));
        sum += f32(atomicLoad(&col[cell(side, x0 + k, 15u)])) / RFX;
    }
    return hot / select(1.0, max(sum / count, RMIN), count > 0.0);
}

// Each unit's discharge and what it trades this tick.
@compute @workgroup_size(256)
fn xflow(@builtin(global_invocation_id) id: vec3<u32>) {
    let u = idx(id);
    if (u >= xp.w) { return; }
    let un = &units[xp.pair * xp.w + u];
    atomicStore(&(*un).claim, 0u);
    let x0 = first_a(u);
    if (x0 < 0 || x0 + i32(xp.ka) > i32(xp.w)) {
        (*un).q = 0.0; (*un).acc = 0.0; (*un).want = 0; (*un).gacc = 0.0; (*un).gq = 0.0; (*un).grain = 0u;
        return;
    }
    var ta = 0u;
    for (var k = 0u; k < 4u; k++) {
        if (k >= xp.ka) { break; }
        ta = max(ta, atomicLoad(&col[cell(0u, u32(x0) + k, 2u)]));
    }
    let tb = atomicLoad(&col[cell(1u, u, 2u)]);
    let a = level(0u, x0, xp.ka);
    let b = level(1u, i32(u), 1u);
    let na = a.x; let wa = a.y; let nb = b.x; let wb = b.y;
    let ea = (na - xp.la) * xp.sa * P.s;
    let eb = (nb - xp.lb) * xp.sb * P.s;
    let ha = wa * xp.sa * P.s;
    let hb = wb * xp.sb * P.s;
    // The depth the flow passes through: the water over the higher of the two beds, the same whichever side stands
    // higher, so noise in the counts drives no net flow toward the shallower side.
    let h = max(0.0, max(ea, eb) - max(ea - ha, eb - hb));
    let dt = xp.dt;
    // One b particle's volume per metre of x is sb s dz; QMAX of them a step is the fastest discharge.
    let quantum = xp.sb * P.s * xp.dz;
    let qmax = f32(QMAX) * quantum / dt;
    // A difference under one pixel of the coarser flat is below what the counts resolve: no drive.
    let d = eb - ea;
    let band = max(xp.sa, xp.sb) * P.s;
    let drive = sign(d) * max(abs(d) - band, 0.0);
    // The donor is the side the flow leaves, which its momentum may carry against the levels; a new material at its top
    // starts from rest, so water's momentum never carries lava. Where the donor's top liquid is viscous, its film is
    // driven over its own depth (at least a pixel) and drags on the flow, 3 nu q / h^2: at rest that is the film's
    // lubrication flux, g h^3 / (3 nu) of the slope. The drag only scales q, so the side stays the donor.
    var free = (*un).q - dt * P.g * h * drive / xp.dz;
    var m = select(tb, ta, free > 0.0) & 255u;
    // Last tick's donor is fmat; mat is what traded, the receiver's top on a tick that traded nothing.
    if (m != (*un).fmat) {
        free = -dt * P.g * h * drive / xp.dz;
        m = select(tb, ta, free > 0.0) & 255u;
    }
    var nu = viscosity(1u, u, 1u, xp.visc[min(m, 31u)].x);
    var film = film_of(1u, u) * xp.sb;
    if (free > 0.0) {
        nu = viscosity(0u, u32(x0), xp.ka, xp.visc[min(m, 31u)].x);
        var sum = 0.0;
        for (var k = 0u; k < 4u; k++) {
            if (k >= xp.ka) { break; }
            sum += film_of(0u, u32(x0) + k);
        }
        film = sum / f32(xp.ka) * xp.sa;
    }
    let hf = max(select(h, min(h, film * P.s), nu > 0.0), P.s);
    if (nu > 0.0) { free = select((*un).q, 0.0, m != (*un).fmat) - dt * P.g * hf * drive / xp.dz; }
    var q = free / (1.0 + dt / xp.tau + dt * 3.0 * nu / (hf * hf));
    q = clamp(select(0.0, q, abs(q) < 1e9), -qmax, qmax);
    if ((q > 0.0 && ta == 0u) || (q < 0.0 && tb == 0u)) { q = 0.0; }
    // A viscous film creeps across dz at its mean speed, the lubrication flux over its depth, g hf^2 slope / (3 nu),
    // the way the levels drive it, and back when they drive the other way; undriven, it drains back over tau. It
    // trades only once its front is across, and only that way; held, it owes nothing, so what a thin liquid left owed
    // is not paid in lava. Water has no front.
    var front = 0.0;
    var held = false;
    if (nu > 0.0) {
        front = select(0.0, (*un).front, (*un).fmat == m);
        let push = -sign(drive);
        let speed = min(P.g * hf * hf * abs(drive) / (3.0 * nu * xp.dz), VMAX);
        if (push != 0.0 && speed == speed) { front = clamp(front + push * dt * speed, -xp.dz, xp.dz); }
        else { front /= 1.0 + dt / xp.tau; }
        held = abs(front) < xp.dz || front * q <= 0.0;
        if (held) { q = 0.0; }
    }
    let acc = clamp((*un).acc + q * dt / quantum, -f32(QMAX + 1), f32(QMAX + 1));
    var want = clamp(i32(trunc(acc)), -QMAX, QMAX);
    let top = select(tb, ta, want > 0);
    // A viscous liquid gives only through its own open front: never on what a thin liquid's flow left owed.
    let gives = top & 255u;
    let stiff = xp.visc[min(gives, 31u)].x > 0.0;
    if (top == 0u || held || (stiff && (nu == 0.0 || gives != m || f32(want) * front <= 0.0))) { want = 0; }
    (*un).q = q;
    (*un).acc = select(0.0, acc, q != 0.0);
    (*un).want = want;
    (*un).mat = top & 255u;
    (*un).front = front;
    (*un).fmat = m;
    // Each side's level against its sea, front pixels, for the probes.
    (*un)._a = bitcast<u32>(ea / P.s);
    (*un)._b = bitcast<u32>(eb / P.s);
    // The depth the drag acts over, front pixels, and the donor's viscosity, for the probes.
    (*un)._c = bitcast<u32>(select(0.0, hf / P.s, nu > 0.0));
    (*un)._d = bitcast<u32>(nu);
    grains(xp.pair * xp.w + u, x0, u, want, quantum, qmax);
}

// A unit's grains: the avalanche across dz where one bed stands over the other past repose, owed in b particles, and
// traded on a tick the liquid is not.
fn grains(i: u32, x0: i32, u: u32, want: i32, quantum: f32, qmax: f32) {
    let un = &units[i];
    var ga = 0u;
    for (var k = 0u; k < 4u; k++) {
        if (k >= xp.ka) { break; }
        ga = max(ga, atomicLoad(&col[cell(0u, u32(x0) + k, 16u)]));
    }
    let gb = atomicLoad(&col[cell(1u, u, 16u)]);
    // Each bed over its flat's sea, metres: the level the flats are lined up on.
    let d = (bed_level(0u, x0, xp.ka) - xp.la) * xp.sa * P.s - (bed_level(1u, i32(u), 1u) - xp.lb) * xp.sb * P.s;
    let top = select(gb, ga, d > 0.0);
    let m = top & 255u;
    // A difference under one pixel of the coarser flat is below what the beds resolve.
    let e = abs(d) - xp.dz * tan_phi(m) - max(xp.sa, xp.sb) * P.s;
    var gq = 0.0;
    if (top != 0u && tan_phi(m) > 0.0 && e > 0.0) { gq = clamp(sign(d) * 0.5 * e * sqrt(P.g * e), -qmax, qmax); }
    let gacc = select(0.0, clamp((*un).gacc + gq * xp.dt / quantum, -f32(QMAX + 1), f32(QMAX + 1)), gq != 0.0);
    (*un).gacc = gacc;
    (*un).gq = gq;
    (*un).gex = max(e, 0.0);
    (*un).grain = 0u;
    let gwant = clamp(i32(trunc(gacc)), -QMAX, QMAX);
    if (want != 0 || gwant == 0) { return; }
    (*un).want = gwant;
    (*un).mat = m;
    (*un).grain = 1u;
}

// Liquid particles in a donor's top band claim a place in its unit's trade.
@compute @workgroup_size(256)
fn xclaim(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= atomicLoad(&live.np)) { return; }
    let p = parts[k];
    let at = place(p);
    if (at.x < 0) { return; }
    let side = u32(at.x);
    let x = u32(at.y);
    let u = select(x, unit_of(x), side == 0u);
    if (u >= xp.w) { return; }
    let un = &units[xp.pair * xp.w + u];
    let want = (*un).want;
    let need = select(u32(max(-want, 0)), u32(max(want, 0)) * xp.ra, side == 0u);
    if (need == 0u || (p.m & 0xffffu) != (*un).mat || p.v.y < -select(vfall(side), VFALL, (*un).grain == 1u)) { return; }
    // A liquid's band is under its surface, a grain's under its bed, which may lie deep under water.
    let band_top = atomicLoad(&col[cell(side, x, select(3u, 18u, (*un).grain == 1u))]);
    if (at.z < i32(band_top) - BAND) { return; }
    let c = atomicAdd(&(*un).claim, 1u);
    if (c < min(need, SEL)) { sel[u * SEL + c] = k; }
}

// The row the k-th new particle goes on in column x of `side`: on its surface.
fn spawn_row(side: u32, x: i32, k: u32) -> i32 {
    return i32(atomicLoad(&col[cell(side, u32(x), 3u)]) + k);
}

// A new particle of side `side` in column x, the k-th there this tick, like `like` moving at v.
fn spawn(slot: u32, side: u32, x: i32, k: u32, like: u32, v: vec2<f32>, salt: u32) {
    let r = spawn_row(side, x, k);
    let wx = (f32(xp.x0 + x) + 0.5) * P.s;
    let wy = (f32(xp.y0 + i32(flat_of(side) * xp.fstride) + r) + 0.5) * P.s;
    let d = parts[like];
    let seed = (((d.m >> 16u) + salt * 61u) & 255u) << 16u;
    parts[slot] = Part(vec2<f32>(wx, wy), clamp(v, vec2<f32>(-VMAX), vec2<f32>(VMAX)), vec2<f32>(0.0), vec2<f32>(0.0), (d.m & 0xffffu) | seed, d.d);
    let s = state[like];
    state[slot] = State(s.h, s.w, 0u, 0);
}

// Whether `n` particles fit in column x of side `side` where `spawn_row` puts them: inside the flat, off the ground.
fn room(side: u32, x: i32, n: u32) -> bool {
    for (var k = 0u; k < 16u; k++) {
        if (k >= n) { break; }
        let r = spawn_row(side, x, k);
        if (r < 0 || r + 2 >= i32(xp.fh) || solid(x, flat_of(side), r)) { return false; }
    }
    return true;
}

// Each unit's whole trades: the donors taken out, the new particles written past the count.
@compute @workgroup_size(256)
fn xmove(@builtin(global_invocation_id) id: vec3<u32>) {
    let u = idx(id);
    if (u >= xp.w) { return; }
    let un = &units[xp.pair * xp.w + u];
    let want = (*un).want;
    if (want == 0) { return; }
    let got = min(atomicLoad(&(*un).claim), SEL);
    let back = want > 0;
    let quanta = select(min(got, u32(-want)), min(got / xp.ra, u32(want)), back);
    if (quanta == 0u) { return; }
    let x0 = first_a(u);
    let per = xp.ra / xp.ka;
    if (back) {
        if (!room(1u, i32(u), quanta)) { return; }
    } else {
        for (var k = 0u; k < 4u; k++) {
            if (k >= xp.ka) { break; }
            if (!room(0u, x0 + i32(k), quanta * per)) { return; }
        }
    }
    let n = select(quanta * xp.ra, quanta, back);
    let np0 = atomicLoad(&live.np);
    let o = atomicAdd(&xp.used, n);
    if (np0 + o + n > live.cap) { return; }
    atomicAdd(&xp.wrote, n);
    // Speeds in each flat's own units: a back flat's metre is sb / sa of the front's, so the same motion is that much
    // slower there.
    let scale = select(xp.sb / xp.sa, xp.sa / xp.sb, back);
    for (var j = 0u; j < 4u; j++) {
        if (j >= quanta) { break; }
        if (back) {
            var v = vec2<f32>(0.0);
            for (var t = 0u; t < 16u; t++) {
                if (t >= xp.ra) { break; }
                let d = sel[u * SEL + j * xp.ra + t];
                v += parts[d].v;
                parts[d].x = vec2<f32>(parts[d].x.x, -1.0);
            }
            spawn(np0 + o + j, 1u, i32(u), j, sel[u * SEL + j * xp.ra], v * scale / f32(xp.ra), j);
        } else {
            let d = sel[u * SEL + j];
            let v = parts[d].v * scale;
            for (var t = 0u; t < 16u; t++) {
                if (t >= xp.ra) { break; }
                spawn(np0 + o + j * xp.ra + t, 0u, x0 + i32(t % xp.ka), j * per + t / xp.ka, d, v, t);
            }
            parts[d].x = vec2<f32>(parts[d].x.x, -1.0);
        }
    }
    let paid = select(-f32(quanta), f32(quanta), back);
    if ((*un).grain == 1u) { (*un).gacc -= paid; } else { (*un).acc -= paid; }
}

@compute @workgroup_size(1)
fn xcommit() {
    atomicAdd(&live.np, atomicLoad(&xp.wrote));
    atomicStore(&xp.used, 0u);
    atomicStore(&xp.wrote, 0u);
}
