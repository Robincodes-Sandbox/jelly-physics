// The 3D look's height field (ADR 0050, `live/flats.rs`): each flat's surface per column, read by `relief.wgsl`. From
// the flat's top down, the first pixel with RUN drawn pixels from it down that is held up is the surface: a lone drop or
// grain in the air is not, nor matter with AIRGAP rows of air under it before the ground (a falling block, a splash's
// blob), nor a sliver of liquid with air either side (a jet, a falling stream), and the box's terrain is not matter. Per flat and column WORDS words: the surface's row above the flat's
// floor (0 for none); its colour, with LIQUID_TOP set when it is a liquid's: a liquid's from BODY rows down,
// below the bright surface row, as water seen from above is its body's colour; the water's level (`shape`, an f32).
// Then the bed: under a liquid surface, the first of two pixels of matter not liquid within PORE rows, or the box's ground, and
// elsewhere the surface itself; its colour; and the ground's shape, the bed's opening (`shape`, an f32). The water's
// colour; the ground as the look takes it, the opening softened (`soften`; a working word before it); the bed's median
// across (`median`); the bed's slope, how steep its matter stands (an f32); then the heaps in depth (`heaps`). A liquid
// too viscous to level (a slope in the look's table, `Look::slopes`) is matter that stands, not water.
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
@group(0) @binding(4) var<storage, read_write> look: array<u32>;
@group(0) @binding(5) var<storage, read_write> flags: array<u32>;
@group(0) @binding(6) var<storage, read_write> surf: array<u32>;

const RUN: u32 = 3u;
// Rows of air under a run that leave it in the air (bug 30): more than a loose heap's pores, fewer than a block's fall.
const AIRGAP: u32 = 4u;
// Columns either side that vote on whether a run is in the air (`hung_vote`).
const VOTE: u32 = 2u;
// Liquid with air this many pixels either side in its row is a sliver in the air, not a body's top: a splash's jet.
// Falling liquid, a pour's stream, is taken wider; a dam break's column falls too but is wider than this.
const NARROW: u32 = 3u;
const NARROW_FALL: u32 = 16u;
// Heap slices in depth, a flat's worth (`heaps`), two words each from word HEAPS.
const SLICES: u32 = 9u;
const HEAPS: u32 = 10u;
const WORDS: u32 = HEAPS + 2u * SLICES;
const SMOOTH: u32 = 24u;
const OPEN: u32 = 40u;
// A liquid top within this of the window's mean colour, summed over the channels in 0..255, counts towards the water's
// colour; foam at a pour's foot is some 150 off.
const TOL: f32 = 48.0;
// The widest gap in a sea's liquid tops that is still sea: a grain or a dip under the surface for a column or three.
const REACH: u32 = 2u * RUN;
// The ground's shape is averaged over this many columns either side of its opening.
const SOFT: u32 = 12u;
// A liquid's colour is taken this many rows under its surface, where its body is, below the bright surface rows.
const BODY: u32 = 8u;
const PORE: u32 = 3u;
// A heap's side where its matter has no slope of its own (the box's ground, bodies): tan 35 degrees, rows a column
// across or in depth. Across, a heap is never drawn gentler than this: the front shows its true shape there.
const REPOSE: f32 = 0.7;
// No water level.
const DRY: f32 = -1.0;
const LIQUID: u32 = 2u;
const LIQUID_TOP: u32 = 0x1000000u;
// view.wgsl's flag on a drop's pixel: neither a surface nor a bed.
const SPRAY: u32 = 8u;
// A surface's colour word keeps its grain's material plus one in bits 25 to 30, from `view.wgsl`'s flags bits 8 to 13.
const GRAIN_AT: u32 = 8u;
const GRAIN_TOP: u32 = 25u;
// `view.wgsl`'s flags bits 14 to 18: a liquid pixel's material.
const LMAT_AT: u32 = 14u;
// `view.wgsl`'s flag on matter in flight: a pour's stream of matter that stands is not the heap it falls on. A liquid
// that levels keeps its pixels, falling or not: a dam break's whole column falls and is still the sea.
const FALLING: u32 = 0x80000u;
// The tallest flat a column is searched through, and the widest a flat's row is: the loops' ceiling.
const MAX_ROWS: u32 = 4096u;

fn terrain(c: u32) -> u32 { return look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + c]; }
// Material m's slope in the look's table, after the terrain; 0 for one that levels or has none.
fn top_rgb(c: u32) -> vec3<f32> { return vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)); }

fn top_pack(c: vec3<f32>) -> u32 {
    let v = vec3<u32>(round(clamp(c, vec3<f32>(0.0), vec3<f32>(255.0))));
    return v.x | (v.y << 8u) | (v.z << 16u);
}

fn slope(m: u32) -> f32 {
    return bitcast<f32>(look[1u + ctl.nmat * (1u + ctl.nramp) + ctl.nmat * 256u + ctl.vw * ctl.vh + min(m, ctl.nmat - 1u)]);
}
// How steep the matter drawn on pixel c stands: its grain's or its viscous liquid's slope, 0 for none.
fn stands(c: u32) -> f32 {
    let fl = flags[c];
    let g = (fl >> GRAIN_AT) & 63u;
    if (g != 0u) { return slope(g - 1u); }
    let l = (fl >> LMAT_AT) & 31u;
    if ((fl & LIQUID) != 0u && l != 0u) { return slope(l); }
    return 0.0;
}

// Pixel c shows nothing: no matter, the background, or a drop.
fn open(c: u32) -> bool {
    let p = img[c];
    return terrain(c) == 0u && (p == 0u || (p & 0xffffffu) == ctl_bg() || (flags[c] & SPRAY) != 0u);
}
fn ctl_bg() -> u32 { return look[0] & 0xffffffu; }

// Liquid on pixel c of row ly, column x, with nothing either side k pixels out: a sliver in the air. The box's edge is a
// wall, not air.
fn sliver(c: u32, x: u32, k: u32) -> bool {
    return x >= k && x + k < ctl.vw && open(c - k) && open(c + k);
}

// Whether pixel c is no part of a surface: a drop, falling matter that stands, or a sliver of liquid in the air.
fn loose(c: u32, x: u32, st: f32) -> bool {
    let fl = flags[c];
    if ((fl & SPRAY) != 0u || ((fl & FALLING) != 0u && st > 0.0)) { return true; }
    let wet = (fl & LIQUID) != 0u && st == 0.0;
    return wet && (sliver(c, x, NARROW) || ((fl & FALLING) != 0u && sliver(c, x, NARROW_FALL)));
}

// Air on pixel c and a neighbour beside it: under a run, the air of a fall, not a void a pixel wide in a body of liquid
// that a particle has just left. Both neighbours would miss the air under a curved splash. The box's edge counts.
fn wide(c: u32, x: u32) -> bool {
    return open(c) && (x == 0u || open(c - 1u) || x + 1u >= ctl.vw || open(c + 1u));
}

// From row ly down, the row where AIRGAP rows of air end under matter in the air, or 0 where the matter is held up by
// matter or ground all the way down (the flat's floor holds it).
fn hung(base: u32, x: u32, ly: u32) -> u32 {
    var gap = 0u;
    for (var k = 0u; k < MAX_ROWS; k++) {
        if (k > ly) { return 0u; }
        let y = ly - k;
        if (base + y >= ctl.vh) { continue; }
        let c = (base + y) * ctl.vw + x;
        let t = terrain(c);
        if (t != 0u && (t >> 24u) != 0xfeu) { return 0u; }
        // Air, a drop or a sliver of liquid; not matter that stands in flight, which in a crater under a pour is the heap.
        let st = stands(c);
        if (wide(c, x) || (st == 0.0 && loose(c, x, st))) {
            gap += 1u;
            if (gap >= AIRGAP) { return y + 1u; }
        } else {
            gap = 0u;
        }
    }
    return 0u;
}

// Whether liquid at row ly of column x is in the air, voted over VOTE columns either side: a block of water touches
// down column by column, and a column alone in having touched, or alone in not, drew as a dark line down the block for
// the frame it landed (bug 30), the one see-through glass to the back of the tank, the rest falling water as drawn.
// The row the gap ends at, as `hung`: the column's own, or under a vote the highest of its neighbours'.
fn hung_vote(base: u32, x: u32, ly: u32) -> u32 {
    var n = 0u;
    var votes = 0u;
    var own = 0u;
    var at = 0u;
    for (var d = 0u; d <= 2u * VOTE; d++) {
        let xn = i32(x) + i32(d) - i32(VOTE);
        if (xn < 0 || xn >= i32(ctl.vw)) { continue; }
        let g = hung(base, u32(xn), ly);
        n += 1u;
        if (d == VOTE) { own = g; }
        if (g != 0u) { votes += 1u; at = max(at, g); }
    }
    if (votes * 2u <= n) { return 0u; }
    return select(at, own, own != 0u);
}

@compute @workgroup_size(256)
fn surface(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let f = i / ctl.vw;
    let x = i % ctl.vw;
    let base = u32(f32(f) * ctl.fstride);
    let fh = u32(ctl.fh);
    let bg = look[0] & 0xffffffu;
    var run = 0u;
    var h = 0u;
    var col = 0u;
    var bed = 0u;
    var bcol = 0u;
    var solid = 0xffffffffu;
    var nwet = 0u;
    var first = 0u;
    var topwet = false;
    var body = 0u;
    var tops = 0.0;
    var beds = 0.0;
    // Rows at and above this were matter in the air or the air under it.
    var below = 0xffffffffu;
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh || bed != 0u || (run >= RUN && (col & LIQUID_TOP) == 0u)) { break; }
        let ly = fh - 1u - r;
        let c = (base + ly) * ctl.vw + x;
        if (base + ly >= ctl.vh || ly >= below) { continue; }
        let t = terrain(c);
        let p = img[c];
        let ground = t != 0u && (t >> 24u) != 0xfeu;
        let st = stands(c);
        // A liquid that stands is matter, as a grain is.
        let wet = (flags[c] & LIQUID) != 0u && st == 0.0;
        let drop = loose(c, x, st);
        if (run >= RUN) {
            // Under a liquid surface, down to its bed: the box's ground, or two pixels of matter that is not liquid within
            // PORE rows, so a heap with water in its pores is the bed and a grain sinking through the water is not.
            if (ground) {
                if (solid != 0xffffffffu && solid <= ly + PORE) { bed = solid + 1u; }
                else { bed = ly + 1u; bcol = t & 0xffffffu; beds = 0.0; }
                break;
            }
            if (wet && body == 0u && ly + BODY <= h) { body = p & 0xffffffu; }
            if (p != 0u && (p & 0xffffffu) != bg && !wet && !drop) {
                if (solid != 0xffffffffu && solid <= ly + PORE) { bed = solid + 1u; continue; }
                solid = ly;
                bcol = (p & 0xffffffu) | (((flags[c] >> GRAIN_AT) & 63u) << GRAIN_TOP);
                beds = st;
            }
            continue;
        }
        if (p == 0u || (p & 0xffffffu) == bg || ground || drop) { run = 0u; continue; }
        if (run == 0u) {
            h = ly + 1u;
            first = (p & 0xffffffu) | (((flags[c] >> GRAIN_AT) & 63u) << GRAIN_TOP);
            col = first;
            tops = st;
            nwet = 0u;
            topwet = wet;
        }
        if (wet) {
            // Most of the run liquid is a liquid's surface, under a bright surface row or a floating grain all the same;
            // a wet pixel here and there in soil is not.
            nwet += 1u;
            if (nwet * 2u > RUN || (run == 0u && RUN == 1u)) { col = (p & 0xffffffu) | LIQUID_TOP; }
        }
        run += 1u;
        if (run == RUN && (col & LIQUID_TOP) != 0u) {
            // Liquid in the air is not the surface: look on under the air beneath it. Matter that stands is left out of
            // the run in flight, and a heap's pores stacked deep would read as air.
            let gap = hung_vote(base, x, ly);
            if (gap != 0u) { run = 0u; below = gap - 1u; }
        }
    }
    if (run < RUN) { h = 0u; }
    // A wet top with its bed close under it is a heap standing in the water, its pores full: ground.
    if ((col & LIQUID_TOP) != 0u && !topwet && bed != 0u && bed + 2u * RUN > h) {
        col = first;
    }
    if ((col & LIQUID_TOP) == 0u || h == 0u) { bed = h; bcol = col; beds = tops; }
    if (bed == 0u && h != 0u) { bed = 1u; bcol = col & 0xffffffu; }
    if ((col & LIQUID_TOP) != 0u && body != 0u) { col = body | LIQUID_TOP; }
    surf[WORDS * i] = h;
    surf[WORDS * i + 1u] = col;
    surf[WORDS * i + 3u] = bed;
    surf[WORDS * i + 4u] = bcol;
    surf[WORDS * i + 9u] = bitcast<u32>(select(REPOSE, beds, beds > 0.0 && beds < 8.0));
}

// The box's walls hold no surface: each flat's columns out to its walls take the nearest one that has one, so the
// 3D look's ground runs on under them to the frame's edges. One thread a flat, after `surface`.
@compute @workgroup_size(256)
fn edges(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || f >= n) { return; }
    let w = min(ctl.vw, MAX_ROWS);
    let o = f * ctl.vw;
    var a = 0u;
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (x >= w || surf[WORDS * (o + x)] != 0u) { break; }
        a = x + 1u;
    }
    if (a >= w) { return; }
    var b = w;
    for (var k = 0u; k < MAX_ROWS; k++) {
        if (b == 0u || surf[WORDS * (o + b - 1u)] != 0u) { break; }
        b -= 1u;
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (x >= a) { break; }
        for (var k = 0u; k < WORDS; k++) { surf[WORDS * (o + x) + k] = surf[WORDS * (o + a) + k]; }
    }
    for (var x = 0u; x < MAX_ROWS; x++) {
        if (b + x >= w) { break; }
        for (var k = 0u; k < WORDS; k++) { surf[WORDS * (o + b + x) + k] = surf[WORDS * (o + b - 1u) + k]; }
    }
}

// Each column's bed as the ground takes it, after `edges`: the median of five columns, so a column the scan found low
// through a gap in the soil's grains, or high on one standing grain, is neither a hollow nor a heap.
@compute @workgroup_size(256)
fn median(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var v = array<f32, 5>();
    for (var d = 0u; d < 5u; d++) {
        let xd = u32(clamp(i32(x) + i32(d) - 2, 0, i32(ctl.vw) - 1));
        v[d] = f32(surf[WORDS * (o + xd) + 3u]);
    }
    for (var a = 0u; a < 5u; a++) {
        for (var b = a + 1u; b < 5u; b++) {
            let lo = min(v[a], v[b]);
            v[b] = max(v[a], v[b]);
            v[a] = lo;
        }
    }
    surf[WORDS * i + 8u] = bitcast<u32>(select(v[2], 0.0, surf[WORDS * i] == 0u));
}

// Each column's lowest bed over the columns OPEN either side that have a surface, after `edges`: the first half of an
// opening.
@compute @workgroup_size(256)
fn low(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var m = 1e9;
    for (var d = 0u; d <= 2u * OPEN; d++) {
        let xd = i32(x) + i32(d) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { m = min(m, bitcast<f32>(surf[j + 8u])); }
    }
    surf[WORDS * i + 7u] = bitcast<u32>(m);
}

// Each column's ground and water, after `low`. The ground's shape is the opening of its bed, the highest of the lows
// OPEN either side: the ground with every heap narrower than the window lifted off it, slopes and hollows kept as they
// are. The water's level is the average of the liquid surfaces SMOOTH either side, under what the tops within REACH
// hold up, DRY without one; its colour their tops' mean, one colour where the picture shades its top row by the flow.
@compute @workgroup_size(256)
fn shape(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var sum = 0.0;
    var k = 0.0;
    // The water's colour: the mean of the open water's tops over the window, a shallow edge's only where there is
    // none, then again over the tops within TOL of that, so a few columns of foam at a pour's foot are left out.
    var cap = 0.0;
    var held = false;
    var mean = vec4<f32>(0.0);
    var edge = vec4<f32>(0.0);
    for (var d = 0u; d <= 2u * SMOOTH; d++) {
        let xd = i32(x) + i32(d) - i32(SMOOTH);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] == 0u || (surf[j + 1u] & LIQUID_TOP) == 0u) { continue; }
        sum += f32(surf[j]);
        k += 1.0;
        let r = u32(abs(i32(d) - i32(SMOOTH)));
        if (r <= REACH) { cap = max(cap, f32(surf[j]) - f32(r)); held = true; }
        let c = vec4<f32>(top_rgb(surf[j + 1u]), 1.0);
        if (surf[j] < surf[j + 3u] + 2u * RUN) { edge += c; } else { mean += c; }
    }
    let open = mean.w > 0.0;
    let m0 = select(edge.xyz / max(edge.w, 1.0), mean.xyz / max(mean.w, 1.0), open);
    var near = vec4<f32>(0.0);
    for (var d = 0u; d <= 2u * SMOOTH; d++) {
        let xd = i32(x) + i32(d) - i32(SMOOTH);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] == 0u || (surf[j + 1u] & LIQUID_TOP) == 0u || (surf[j] < surf[j + 3u] + 2u * RUN) == open) { continue; }
        let c = top_rgb(surf[j + 1u]);
        let e = abs(c - m0);
        if (e.x + e.y + e.z < TOL) { near += vec4<f32>(c, 1.0); }
    }
    let rgb = select(m0, near.xyz / max(near.w, 1.0), near.w > 0.0);
    let wcol = select(0u, top_pack(rgb) | LIQUID_TOP, k > 0.0);
    var m = 0.0;
    for (var d = 0u; d <= 2u * OPEN; d++) {
        let xd = i32(x) + i32(d) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { m = max(m, bitcast<f32>(surf[j + 7u])); }
    }
    // Water stands only where it is: no higher than a liquid top within REACH holds it, falling a pixel a column away
    // from it, and dry further than that, however high the water in the window stands. Without the cap a film running
    // down from a raised pool takes the pool's level and the sea ends past it in a wall.
    surf[WORDS * i + 2u] = bitcast<u32>(select(DRY, min(sum / k, cap), held));
    surf[WORDS * i + 5u] = bitcast<u32>(min(m, bitcast<f32>(surf[WORDS * i + 8u])));
    surf[WORDS * i + 6u] = wcol;
}

// Each column's ground, after `shape`: its opening averaged over SOFT columns either side and kept under its bed, so
// the opening's plateaus meet in slopes rather than steps. In the low word, which `shape` has done with.
@compute @workgroup_size(256)
fn soften(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= ctl.vw * n) { return; }
    let o = (i / ctl.vw) * ctl.vw;
    let x = i % ctl.vw;
    var sum = 0.0;
    var k = 0.0;
    for (var d = 0u; d <= 2u * SOFT; d++) {
        let xd = i32(x) + i32(d) - i32(SOFT);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = WORDS * (o + u32(xd));
        if (surf[j] != 0u) { sum += bitcast<f32>(surf[j + 5u]); k += 1.0; }
    }
    let own = bitcast<f32>(surf[WORDS * i + 5u]);
    surf[WORDS * i + 7u] = bitcast<u32>(min(select(own, sum / k, k > 0.0), bitcast<f32>(surf[WORDS * i + 8u])));
}

// Each column's heaps in depth, after `soften`: what the ground holds over its opening spreads as a cone at its matter's
// slope in depth, and across at that or REPOSE, the steeper, so a pile poured on a flat is a mound that falls away round it rather than its column drawn out
// through the depth. Slice s is s / (SLICES - 1) of a flat of depth away: the highest any cone within OPEN columns
// stands there over this column, in the flat's rows, and the column whose cone it is, for its colour.
@compute @workgroup_size(256)
fn heaps(@builtin(global_invocation_id) id: vec3<u32>) {
    let g = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || g >= ctl.vw * n * SLICES) { return; }
    let s = g / (ctl.vw * n);
    let i = g % (ctl.vw * n);
    let f = i / ctl.vw;
    let o = f * ctl.vw;
    let x = i % ctl.vw;
    // A flat of depth in this flat's pixels.
    let dz = ctl.cam[1].z * pow(ctl.cam[1].w, f32(f)) / ctl.fl[f].x;
    let d = dz * f32(s) / f32(SLICES - 1u);
    var best = 0.0;
    var src = i;
    for (var k = 0u; k <= 2u * OPEN; k++) {
        let xd = i32(x) + i32(k) - i32(OPEN);
        if (xd < 0 || xd >= i32(ctl.vw)) { continue; }
        let j = o + u32(xd);
        if (surf[WORDS * j] == 0u) { continue; }
        let e = bitcast<f32>(surf[WORDS * j + 8u]) - bitcast<f32>(surf[WORDS * j + 7u]);
        let k = bitcast<f32>(surf[WORDS * j + 9u]);
        let dx = (f32(xd) - f32(x)) * max(k, REPOSE);
        let c = e - sqrt(dx * dx + k * k * d * d);
        if (c > best) { best = c; src = j; }
    }
    surf[WORDS * i + HEAPS + 2u * s] = bitcast<u32>(best);
    surf[WORDS * i + HEAPS + 2u * s + 1u] = src;
}
