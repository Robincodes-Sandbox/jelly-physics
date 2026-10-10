// The 3D look's colours (ADR 0050), for `relief.wgsl`'s march: a step's surface tinted from the flats either side,
// grained, lit, rippled and glinting where it is a liquid, the bed under the water with its caustics, the fog and the
// sky. Split from `relief.wgsl` (2026-10-10), which keeps the march.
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
// Light on a bed under water: its share, how much the caustics move it, and how much its slope to the light shades it.
const UNDER: f32 = 0.75;
const CAUSTIC: f32 = 0.35;
const BED_LIGHT: f32 = 0.7;
// A surface colour's grain material plus one (`surface.wgsl` GRAIN_TOP).
const GRAINS_AT: u32 = 25u;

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
    if (!shown(p) || (t3 != 0u && (t3 >> 24u) != 0xfeu)) { return top; }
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

