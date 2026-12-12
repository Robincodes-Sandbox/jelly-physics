// The 3D look (ADR 0050): the flats as samples of one landscape, drawn into `deep` a frame pixel at a time for
// `draw.wgsl` to show. Follows `surface.wgsl` in its module and reads its surfaces. One thread a frame column marches
// front to back through the depth, as a voxel-space renderer does: the front is the cut face, drawn as it is; behind
// it each step's surface, mixed between the two flats either side (`height`), fills the rows it rises above all
// nearer ones, shaded by its slope across and in depth, a cast shadow, ripples and glints on a liquid, and fog by
// depth. Spray over a back flat's surface shows from that flat's picture as the march passes it. Columns look along
// the camera's drift, so the nearer flats slide over the further ones. Each step's surface, its slope and its shadow
// are found first for every column at once (`rise`, then `field`), so the march itself is a load a step. `STEPS`, the depth steps
// a column across all the flats, comes before this file from `live/look.rs`, which sizes the field by it.
//
// The fish tank (Robin, 2026-10-09): the eye is at half the flat's height, so what lies under the water is seen through
// it. Below the front's surface its liquid is glass tinted by its own colour: a second march over each step's bed
// (the ground under the water) fills those rows, mixed further toward the water the deeper into the tank it lies. Above
// it, a liquid surface in depth shows its bed through it where it is shallow. `glass.wgsl` follows and finishes each
// column: the sky, the water seen through to the back, the meniscus at the glass.
@group(0) @binding(7) var<storage, read_write> deep: array<u32>;
@group(0) @binding(8) var<storage, read_write> steps: array<u32>;
// Flat columns either side a surface's colour is drawn from, and frame pixels either side its slope is taken over;
// a liquid's is taken wider, as its surface is level but for a row's step here and there.
const JITTER: f32 = 2.0;
const SLOPE: f32 = 5.0;
const SLOPE_WET: f32 = 12.0;
// How much a grain's light varies pixel to pixel, so a slope reads as grains rather than lines drawn out in depth.
const GRAIN: f32 = 0.22;
// Ripples on a liquid's surface: their slope.
const RIPPLE: f32 = 0.09;
// Fog: the background a little bluer; how much of it the sky holds at the horizon, and how fast that fades upward
// as a share of the frame.
const FOG = vec3<f32>(0.075, 0.09, 0.125);
const HAZE: f32 = 0.8;
const HAZE_FADE: f32 = 0.12;
// Through the water: the share of the light a flat of depth keeps is exp(-ABSORB), and the front's own water counts
// as GLASS of a flat. A liquid surface in depth shows its bed through CLEAR frame rows of it, at most SHALLOW of it.
const ABSORB: f32 = 0.7;
const GLASS: f32 = 0.2;
const CLEAR: f32 = 7.0;
const SHALLOW: f32 = 0.7;
// Light on a bed under water: its share, how much the caustics move it, and how much its slope to the light shades it.
const UNDER: f32 = 0.75;
const CAUSTIC: f32 = 0.35;
const BED_LIGHT: f32 = 0.7;
// A front pixel the water lets through: its colour with this in the alpha byte until the bed march fills it.
const SEE: u32 = 0xfe000000u;
// A crack in the front's matter: the light the matter under it keeps.
const CRACK: f32 = 0.6;
// Liquid rows under the front's surface drawn as they are, the line of its surface.
const MENISCUS: u32 = 2u;
// A pocket of the front's liquid under the water's level, at least this many pixels of the flat deep, is water seen
// through, not a pore; the frame rows it may span at most.
const POCKET: f32 = 4.0;
const POCKET_ROWS: u32 = 64u;
// The frame rows the line at the glass may move to the level's at most, and the columns either side whose level it
// takes the highest of.
const LEVEL_ROWS: u32 = 16u;
const LINE_REACH: u32 = 3u;
// A surface colour's grain material plus one (`surface.wgsl` GRAIN_TOP).
const GRAINS_AT: u32 = 25u;
// Words a field step keeps.
const FW: u32 = 4u;
// Provenance (ADR 0059, `prov.wgsl`): the kind `tint` decided and the flat and picture word its colour came from, and
// the flat and column `card` last read; written after the frame's own words in `deep`, only while `ctl.prov` is set.
var<private> prov_kind: u32;
var<private> prov_src: vec2<u32>;

fn note(i: u32, kind: u32, t: f32, f: u32, col: u32) {
    deep[ctl.vw * ctl.vh + i] = prov_word(kind, t, f, col);
}

fn rgbf(c: u32) -> vec3<f32> {
    return vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)) / 255.0;
}

fn pack(c: vec3<f32>) -> u32 {
    let v = vec3<u32>(round(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    return v.x | (v.y << 8u) | (v.z << 16u) | 0xff000000u;
}

fn shown(c: u32) -> bool { return c != 0u && (c & 0xffffffu) != (look[0] & 0xffffffu); }

const NO_GAP: u32 = 0xffffffffu;

// A front pixel's provenance: `prov_front`, but a liquid that stands is matter to the look (`surface.wgsl`), not water.
fn front_kind(i: u32) -> u32 {
    return select(prov_front(flags[i], terrain(i)), P_FRONT, (flags[i] & LIQUID) != 0u && stands(i) > 0.0);
}

// The front's picture holds matter, drawn and not liquid, at row r of column x.
fn solid(r: u32, x: u32) -> bool {
    let i = r * ctl.vw + x;
    return shown(img[i]) && (flags[i] & LIQUID) == 0u;
}

// The widest hole in the front's picture drawn as the matter beside it, in look pixels: where no particle fell this
// tick, between grains of a settled pile. Wider is a hole the picture means (a crack, a cave, the sky between grains in
// flight).
const GAP: u32 = 2u;

// A hole at row r of column x with matter either side of it, across or down, at most GAP wide: the index of the
// nearest matter on the left or above, NO_GAP otherwise.
fn gap(r: u32, x: u32, fh: u32) -> u32 {
    let w = ctl.vw;
    var l = 0u;
    var rt = 0u;
    var u = 0u;
    var dn = 0u;
    for (var k = GAP; k >= 1u; k--) {
        if (x >= k && solid(r, x - k)) { l = k; }
        if (x + k < w && solid(r, x + k)) { rt = k; }
        if (r >= k && solid(r - k, x)) { u = k; }
        if (r + k < fh && solid(r + k, x)) { dn = k; }
    }
    if (l > 0u && rt > 0u && l + rt <= GAP + 1u) { return r * w + x - l; }
    if (u > 0u && dn > 0u && u + dn <= GAP + 1u) { return (r - u) * w + x; }
    return NO_GAP;
}

// Flat f's picture at frame point p, placed as the cards place it.
fn card(f: u32, p: vec2<f32>) -> u32 {
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = cx + (p.x - cx - q.y) / q.x;
    let ly = (p.y - q.z) / q.x;
    if (lx < 0.0 || ly < 0.0 || lx >= f32(ctl.vw) || ly >= ctl.fh) { return 0u; }
    let py = u32(ly + f32(f) * ctl.fstride);
    if (py >= ctl.vh) { return 0u; }
    prov_src = vec2<u32>(f, u32(lx));
    return img[py * ctl.vw + u32(lx)];
}

// Flat f's picture at p, a gap at most GAP (two) of its pixels wide in it, the picture either side across or down,
// drawn as the nearest on the left or above, as `gap` does for the front. Such a gap has the picture next to it on one
// side, so the second pixel out is read only then: the sky costs two reads an axis.
fn card_filled(f: u32, p: vec2<f32>) -> u32 {
    let c = card(f, p);
    if (shown(c)) { return c; }
    let src = prov_src;
    let s = ctl.fl[f].x;
    for (var a = 0u; a < 2u; a++) {
        let e = select(vec2<f32>(s, 0.0), vec2<f32>(0.0, s), a == 1u);
        if (shown(card(f, p - e))) {
            if (shown(card(f, p + e)) || shown(card(f, p + 2.0 * e))) { return card(f, p - e); }
        } else if (shown(card(f, p + e))) {
            let l = card(f, p - 2.0 * e);
            if (shown(l)) { return l; }
        }
    }
    prov_src = src;
    return c;
}

// A hash of a cell to [0, 1).
fn hash(c: vec2<f32>) -> f32 { return fract(sin(dot(c, vec2<f32>(12.9898, 78.233))) * 43758.547); }

// The surface's colour at depth t under frame x, `d` frame rows down a face below its top. Water takes the colour of
// the nearer or further flat's by a dither on the frame pixel `cell`; a heap its own column's grains. Other ground
// takes the nearer or further flat's by the dither, from a column up to JITTER either side by another, so a shore
// morphs pixel by pixel and what lies between two flats reads as grains of their surfaces rather than their columns
// drawn out in depth. Down a face, the flat's picture that far under its ground: a steep slope shows its section as
// the cards do, not its top grain drawn down the face.
fn tint(t: f32, x: f32, cell: vec2<f32>, d: f32) -> u32 {
    let gr = ground(t, x);
    let last = min(ctl.nflat, 5u) - 1u;
    let lo = min(u32(max(t, 0.0)), last);
    let hi = min(lo + 1u, last);
    var f = select(lo, hi, hash(cell) < t - f32(lo));
    if (surf[WORDS * column(f, t, x)] == 0u) { f = select(lo, hi, f == lo); }
    if (wet(gr)) {
        prov_kind = P_SEA;
        prov_src = vec2<u32>(f, column(f, t, x));
        let c = surf[WORDS * column(f, t, x) + 6u];
        if (c != 0u) { return c; }
        let o = surf[WORDS * column(select(lo, hi, f == lo), t, x) + 6u];
        if (o != 0u) { prov_src = vec2<u32>(select(lo, hi, f == lo), column(select(lo, hi, f == lo), t, x)); }
        return select(surf[WORDS * column(f, t, x) + 1u] | LIQUID_TOP, o, o != 0u);
    }
    if (gr.heaped) {
        prov_kind = P_HEAP;
        prov_src = vec2<u32>(gr.f, gr.src);
        return grained(surf[WORDS * gr.src + 4u], gr.f, gr.src, t);
    }
    var j = column(f, t, x + ctl.fl[f].x * JITTER * (2.0 * hash(cell + vec2<f32>(0.5, 7.25)) - 1.0));
    if (surf[WORDS * j] == 0u) { j = column(f, t, x); }
    prov_kind = P_GROUND;
    prov_src = vec2<u32>(f, j);
    let h = surf[WORDS * j + 3u];
    let top = surf[WORDS * j + 4u];
    let dy = u32(max(d, 0.0) / ctl.fl[f].x);
    if (dy == 0u || dy >= h) { return grained(top, f, j, t); }
    let c = (u32(f32(f) * ctl.fstride) + h - 1u - dy) * ctl.vw + j % ctl.vw;
    let p = img[c];
    let t3 = terrain(c);
    if (!shown(p) || (t3 != 0u && (t3 >> 24u) == 0xffu)) { return top; }
    return p & 0xffffffu;
}

// A grain's surface colour seen from above: one of its material's grain colours by a hash of the world pixel under it,
// across and in depth, so a pile's top reads as grains each way rather than its column's colour drawn out in depth.
fn grained(top: u32, f: u32, j: u32, t: f32) -> u32 {
    let g = (top >> GRAINS_AT) & 63u;
    if (g == 0u) { return top; }
    let world = ctl.fl[f].x / pow(ctl.cam[1].w, f32(f));
    let wz = floor(t * ctl.cam[1].z / max(world, 0.25));
    let seed = u32(hash(vec2<f32>(f32(j % ctl.vw) + 0.37, wz + 0.61)) * 256.0) & 255u;
    let m = min(g - 1u, ctl.nmat - 1u);
    return (look[1u + ctl.nmat * (1u + ctl.nramp) + m * 256u + seed] & 0xffffffu) | (top & LIQUID_TOP);
}

fn fogged(c: vec3<f32>, t: f32) -> u32 {
    return pack(mix(c, FOG, 1.0 - pow(1.0 - ctl.fl[1].w, max(t, 0.0))));
}

// Above the horizon: the background, hazed toward the fog just over the last flat's sea.
fn sky(y: f32) -> u32 {
    let q = ctl.fl[min(ctl.nflat, 5u) - 1u];
    let above = max(y - (q.z + q.x * ctl.cam[1].y), 0.0);
    return pack(mix(rgbf(look[0]), FOG * 1.6, HAZE * exp(-above / (HAZE_FADE * ctl.fh))));
}

// Step k's depth: from the glass, FORE before the front flat, to the last flat.
fn depth_at(k: u32) -> f32 {
    return -FORE + f32(k) * (f32(min(ctl.nflat, 5u) - 1u) + FORE) / f32(STEPS);
}

// The surface's row at depth t under frame x as `rise` left it: mixed from the steps and columns either side, so
// the light and the shadow read the field rather than the landscape again.
fn sampled(t: f32, x: f32) -> f32 {
    let w = ctl.vw;
    let span = f32(min(ctl.nflat, 5u) - 1u) + FORE;
    let kf = clamp((t + FORE) / span * f32(STEPS), 0.0, f32(STEPS));
    let k0 = min(u32(kf), STEPS - 1u);
    let u = kf - f32(k0);
    let xf = clamp(x - 0.5 - ctl.cam[0].x * t, 0.0, f32(w - 1u));
    let x0 = min(u32(xf), w - 2u);
    let v = xf - f32(x0);
    let e = FW * (k0 * w + x0);
    let a = mix(bitcast<f32>(steps[e]), bitcast<f32>(steps[e + FW]), v);
    let b = mix(bitcast<f32>(steps[e + FW * w]), bitcast<f32>(steps[e + FW * (w + 1u)]), v);
    return mix(a, b, u) + ctl.cam[0].y * t;
}

// The bed's colour at depth t under frame x, a heap's or the nearer flat's, lit as under water: dimmed, with moving caustics.
fn bed(t: f32, x: f32, row: u32) -> vec3<f32> {
    return caustics(bed_colour(t, x), t, x, row);
}

fn bed_colour(t: f32, x: f32) -> vec3<f32> {
    let s = bed_src(t, x);
    return rgbf(grained(surf[WORDS * s.y + 4u], s.x, s.y, t));
}

// The flat and surface word the bed's colour comes from at depth t under frame x.
fn bed_src(t: f32, x: f32) -> vec2<u32> {
    let gr = ground(t, x);
    let f = select(min(u32(max(t, 0.0) + 0.5), min(ctl.nflat, 5u) - 1u), gr.f, gr.heaped);
    return vec2<u32>(f, select(column(f, t, x), gr.src, gr.heaped));
}

fn caustics(c: vec3<f32>, t: f32, x: f32, row: u32) -> vec3<f32> {
    let wx = (floor(x) - 0.5 * f32(ctl.vw)) / pow(ctl.cam[1].w, t);
    let wz = f32(row) / max(ctl.cam[1].x, 1.0) + 4.0 * t;
    let clock = ctl.cam[0].z;
    let k = sin(0.9 * wx + 1.3 * clock + 7.0 * wz) * sin(0.7 * wx - 1.1 * clock + 11.0 * wz);
    return c * (UNDER + CAUSTIC * max(k, 0.0)) * (1.0 + GRAIN * (hash(vec2<f32>(floor(x), f32(row)) + 1.7) - 0.5));
}

// One frame pixel of a step's surface: colour by `tint`, lit, rippled and glinting where it is a liquid, and a liquid
// `deep` frame rows over its bed showing that through it where it is shallow.
fn paint(t: f32, x: f32, row: u32, d: f32, s: Lit, deep: f32) -> u32 {
    let cell = vec2<f32>(floor(x), f32(row));
    let w = tint(t, x, cell, d);
    var nrm = s.n;
    let wet = (w & LIQUID_TOP) != 0u;
    if (wet) {
        // In world columns across and flats in depth, a frame pixel at a time, so they stay as crisp as the rest.
        let wx = (floor(x) - 0.5 * f32(ctl.vw)) / pow(ctl.cam[1].w, t);
        let wz = f32(row) / ctl.cam[1].x + t;
        let clock = ctl.cam[0].z;
        let a = sin(0.43 * wx + 0.9 * clock + 31.0 * wz) + 0.6 * sin(-0.29 * wx + 1.4 * clock + 53.0 * wz);
        let b = sin(67.0 * wz - 1.9 * clock + 0.11 * wx) + 0.5 * sin(0.21 * wx - 37.0 * wz + 0.7 * clock);
        nrm = normalize(nrm + RIPPLE * vec3<f32>(a, 0.0, b));
    }
    var col = shine(rgbf(w), nrm, s, !wet);
    if (wet) {
        col = mix(col, bed(t, x, row), SHALLOW * exp(-max(deep, 0.0) / CLEAR));
        let hv = normalize(normalize(LIGHT) + normalize(EYE));
        col += vec3<f32>(1.0, 0.95, 0.85) * 0.7 * s.lit * pow(max(dot(nrm, hv), 0.0), 60.0);
    } else {
        col *= 1.0 + GRAIN * (hash(cell + vec2<f32>(3.1, 0.7)) - 0.5);
    }
    return fogged(col, t);
}

// Where column x's march stands at step k: its row and the ground's row under the water.
@compute @workgroup_size(256)
fn rise(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (min(ctl.nflat, 5u) <= 1u || ctl.cam[0].w == 0.0 || i >= (STEPS + 1u) * ctl.vw) { return; }
    let t = depth_at(i / ctl.vw);
    let drift = ctl.cam[0].xy;
    let gr = ground(t, f32(i % ctl.vw) + 0.5 + drift.x * t);
    let b = gr.g;
    steps[FW * i] = bitcast<u32>(max(gr.g, gr.w) - drift.y * t);
    steps[FW * i + 3u] = bitcast<u32>(select(b - drift.y * t, BARE, b == BARE));
}

// What light falls where `rise` stands: its normal across and in depth, its sun and its sky (`light.wgsl`).
@compute @workgroup_size(256)
fn field(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (min(ctl.nflat, 5u) <= 1u || ctl.cam[0].w == 0.0 || i >= (STEPS + 1u) * ctl.vw) { return; }
    let t = depth_at(i / ctl.vw);
    let drift = ctl.cam[0].xy;
    let y = bitcast<f32>(steps[FW * i]);
    let b = bitcast<f32>(steps[FW * i + 3u]);
    let s = lighting(t, f32(i % ctl.vw) + 0.5 + drift.x * t, y + drift.y * t, y > b + 0.5);
    keep(FW * i, s);
}

@compute @workgroup_size(64)
fn relief(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || x >= ctl.vw) { return; }
    let fh = min(u32(ctl.fh), ctl.vh);
    let w = ctl.vw;
    let drift = ctl.cam[0].xy;
    let cx = f32(x) + 0.5;
    let pv = ctl.prov != 0u;
    // The front as drawn, its image rows the frame's, cut by the glass: what the front's heaps hold over their side at
    // the glass is left to the march, which draws them in depth. Under the water's level at the glass its liquid is
    // seen through, and so is any matter over the ground there, for the bed march to draw. A liquid's own surface line
    // and the spray over it stay as drawn.
    let q0 = ctl.fl[0];
    let i0 = WORDS * column(0u, 0.0, cx);
    let wet0 = (surf[i0 + 1u] & LIQUID_TOP) != 0u;
    let h0 = select(BARE, q0.z + q0.x * f32(surf[i0]), surf[i0] != 0u);
    // A grain standing on the ground, over its median, stays as drawn.
    let hm = select(BARE, q0.z + q0.x * bitcast<f32>(surf[i0 + 8u]), surf[i0] != 0u);
    let wc = surf[i0 + 6u];
    let water = (select(surf[i0 + 1u], wc, wc != 0u) & 0xffffffu) | SEE;
    let g0 = ground(-FORE, cx);
    var under = g0.g;
    var top = max(g0.g, g0.w);
    let hi = select(g0.w, h0, wet0);
    // A hole in the front's matter below its ground is a crack: the matter under it in shade, where the cards show the
    // flat behind through it.
    var below = 0u;
    // One over the top row of the front's surface line as drawn, for the glass's meniscus (`finish`).
    var line = 0u;
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh) { break; }
        let c = img[r * w + x];
        let y = f32(r) + 0.5;
        let liquid = (flags[r * w + x] & LIQUID) != 0u;
        var d = select(0u, c, shown(c));
        var fill = NO_GAP;
        if (!wet0 && y > top && y < hm) {
            d = 0u;
        } else if (y > under && y < hi) {
            // Seen through as the water's one colour, not its pixels': the picture's flow shading would show as streaks.
            if (!liquid || (shown(c) && y + f32(MENISCUS) < h0)) { d = water; } else if (wet0 && shown(c)) { line = r + 1u; }
        } else if (d == 0u && y > under && y < top) {
            // A dip in the front's surface under the sea's level there, the line over it: a notch where a void reached
            // the surface is the sea's, not a tooth in the meniscus (bug 34).
            d = water;
            if (wet0) { line = r + 1u; }
        } else if (d == 0u && y < under && below != 0u) {
            // A gap a pixel wide, matter either side of it across or down, is where no particle fell this tick, not a
            // crack: drawn as the matter beside it, or it flickers as the grains settle.
            fill = gap(r, x, fh);
            d = select(pack(rgbf(below) * CRACK), img[fill], fill != NO_GAP);
        } else if (d == 0u && below != 0u) {
            // The same between the grains of a heap's fringe, over its median: left to the march, it finds the heap's
            // smoothed cone lower and draws the sky through the pile.
            fill = gap(r, x, fh);
            d = select(0u, img[fill], fill != NO_GAP);
        }
        if (shown(c) && !liquid) { below = c; }
        deep[r * w + x] = d;
        if (pv) {
            // Left to the march, seen through, as drawn, or a crack.
            let at = select(r * w + x, fill, fill != NO_GAP);
            let kind = select(select(select(P_CRACK, P_THROUGH, d == water), front_kind(at), d == c || fill != NO_GAP), P_NONE, d == 0u);
            note(r * w + x, kind, -FORE, 0u, select(x, (i0 / WORDS) % w, d == water));
        }
    }
    // At rest the front sea's top is rough by a pixel where its particles jostle, and the line at the glass followed it
    // in teeth; a tank's is level. Within a pixel of the flat of the column's level, waves left out, the line is the level's row,
    // the picture's water over it left to the march and a dip under it filled (bug 34). A taller wave keeps its own.
    // The highest level LINE_REACH columns either side: a notch's own level drops with it (`shape`'s cap).
    var lv0 = bitcast<f32>(surf[i0 + 2u]);
    let c0 = i32((i0 / WORDS) % ctl.vw);
    for (var k = 0u; k <= 2u * LINE_REACH; k++) {
        let c = c0 + i32(k) - i32(LINE_REACH);
        if (c < 0 || c >= i32(ctl.vw)) { continue; }
        lv0 = max(lv0, bitcast<f32>(surf[WORDS * u32(c) + 2u]));
    }
    let level0 = q0.z + q0.x * lv0;
    if (wet0 && line != 0u && bitcast<f32>(surf[i0 + 2u]) >= 0.0 && abs(f32(line) - level0) <= q0.x + 0.5) {
        let lv = u32(clamp(round(level0), 1.0, f32(fh)));
        for (var k = 0u; k < LEVEL_ROWS; k++) {
            let r = min(lv, line) + k;
            if (r >= max(lv, line) || r >= fh) { break; }
            let i = r * w + x;
            if (r >= lv && deep[i] == img[i] && (flags[i] & LIQUID) != 0u) {
                deep[i] = 0u;
                if (pv) { note(i, P_NONE, -FORE, 0u, x); }
            } else if (r < lv && deep[i] == 0u) {
                deep[i] = water;
                if (pv) { note(i, P_THROUGH, -FORE, 0u, (i0 / WORDS) % w); }
            }
        }
        line = lv;
    }
    // The front's liquid straight under its water seen through is seen through too, down to the first matter, and so is
    // its liquid under its level over its own bed, and a pocket of it under the level at least POCKET deep: under the
    // ground at the glass it was drawn as it is, and where a heap's cone beside it spread over the water's columns, as
    // under a block landing, that was a box of the picture's water at the bed, under the block and in the water it
    // trapped (bug 33). Pores in the bed stay as drawn. Top down.
    let hb = q0.z + q0.x * f32(surf[i0 + 3u]);
    let deep_px = u32(min(ceil(POCKET * q0.x), f32(POCKET_ROWS)));
    var through = false;
    for (var k = 0u; k < MAX_ROWS; k++) {
        if (k >= fh) { break; }
        let r = fh - 1u - k;
        let i = r * w + x;
        let c = deep[i];
        if (c == water) { through = true; continue; }
        let y = f32(r) + 0.5;
        let wet = c == img[i] && shown(c) && (flags[i] & LIQUID) != 0u;
        var sea = wet && y < hi && wet0 && y > hb;
        if (wet && !sea && y < hi && r >= deep_px) {
            sea = true;
            for (var j = 1u; j < POCKET_ROWS; j++) {
                if (j > deep_px) { break; }
                let b = (r - j) * w + x;
                sea = sea && deep[b] == img[b] && shown(img[b]) && (flags[b] & LIQUID) != 0u;
            }
        }
        through = wet && (through || sea);
        if (through) {
            deep[i] = water;
            if (pv) { note(i, P_THROUGH, -FORE, 0u, (i0 / WORDS) % w); }
        }
    }
    var t0 = -FORE;
    for (var k = 1u; k <= STEPS; k++) {
        horizon(x, k, top);
        let t = depth_at(k);
        // Passing flat j: what its picture shows over its surface, above everything nearer.
        let j = select(0u, u32(t + 1e-4), t > 0.0);
        if (j >= 1u && j < n && f32(j) > t0) {
            let r0 = u32(clamp(round(top), 0.0, f32(fh)));
            let hj = height(f32(j), cx + drift.x * f32(j));
            for (var r = r0; r < MAX_ROWS; r++) {
                if (r >= fh) { break; }
                if (deep[r * w + x] != 0u) { continue; }
                let p = vec2<f32>(cx, f32(r) + 0.5) + drift * f32(j);
                let c = card_filled(j, p);
                if (shown(c) && p.y > hj && !drifting(j, p)) {
                    deep[r * w + x] = fogged(rgbf(c), f32(j));
                    if (pv) { note(r * w + x, P_CARD, f32(j), j, prov_src.y); }
                }
            }
        }
        t0 = t;
        let e = FW * (k * w + x);
        // Under the water: the bed rising in the frame fills the rows the front lets through above all nearer bed.
        let yb = bitcast<f32>(steps[e + 3u]);
        if (yb > under) {
            let b0 = u32(clamp(round(under), 0.0, f32(fh)));
            let b1 = u32(clamp(round(yb), 0.0, f32(fh)));
            under = yb;
            var bc = vec3<f32>(-1.0);
            for (var r = b0; r < MAX_ROWS; r++) {
                if (r >= b1) { break; }
                let c = deep[r * w + x];
                if ((c & 0xff000000u) != SEE) { continue; }
                if (bc.x < 0.0) {
                    // Its light, once a step: the bed's slope across from the columns either side, and in depth from
                    // the last step, less the rise a level bed takes in the frame.
                    let ybp = bitcast<f32>(steps[e - FW * w + 3u]);
                    let hx = 0.5 * (bitcast<f32>(steps[min(e + FW, e + FW * (w - 1u - x)) + 3u]) - bitcast<f32>(steps[e - FW * min(x, 1u) + 3u]));
                    let ht = (yb - max(ybp, yb - f32(fh))) * f32(STEPS) / (f32(n - 1u) + FORE) - select(ctl.cam[1].x, 0.0, t < 0.0);
                    let nb = normalize(vec3<f32>(-clamp(hx, -4.0, 4.0), 1.0, -ht / ctl.cam[1].z));
                    let shade = mix(1.0, 0.45 + 0.8 * max(dot(nb, normalize(LIGHT)), 0.0), BED_LIGHT);
                    bc = bed_colour(t, cx + drift.x * t) * shade;
                }
                let g = caustics(bc, t, cx + drift.x * t, r);
                deep[r * w + x] = fogged(mix(g, rgbf(c), 1.0 - exp(-ABSORB * (t + FORE + GLASS))), t);
                if (pv) { let s = bed_src(t, cx + drift.x * t); note(r * w + x, P_SEABED, t, s.x, s.y % w); }
            }
        }
        let y = bitcast<f32>(steps[e]);
        if (y <= top) { continue; }
        let r0 = u32(clamp(round(top), 0.0, f32(fh)));
        let r1 = u32(clamp(round(y), 0.0, f32(fh)));
        top = y;
        if (r1 <= r0) { continue; }
        // A face that rises several rows in one step: its light runs from the last step's to this one's down it.
        let ep = e - FW * w;
        let yp = max(bitcast<f32>(steps[ep]), y - f32(fh));
        let a = lit(ep);
        let b = lit(e);
        for (var r = r0; r < MAX_ROWS; r++) {
            if (r >= r1) { break; }
            if (deep[r * w + x] != 0u) { continue; }
            let u = clamp((f32(r) + 0.5 - yp) / max(y - yp, 1e-3), 0.0, 1.0);
            let s = blend(a, b, u);
            let yb0 = mix(bitcast<f32>(steps[ep + 3u]), yb, u);
            deep[r * w + x] = paint(t, cx + drift.x * t, r, y - f32(r) - 0.5, s, y - yb0);
            if (pv) { note(r * w + x, prov_kind, t, prov_src.x, prov_src.y % w); }
        }
    }
    finish(x, fh, n, top, line, g0.g);
}
