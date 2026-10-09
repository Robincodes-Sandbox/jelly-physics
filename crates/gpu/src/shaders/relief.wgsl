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
// it, a liquid surface in depth shows its bed through it where it is shallow.
@group(0) @binding(7) var<storage, read_write> deep: array<u32>;
@group(0) @binding(8) var<storage, read_write> steps: array<u32>;
// Flat columns either side a surface's colour is drawn from, and frame pixels either side its slope is taken over;
// a liquid's is taken wider, as its surface is level but for a row's step here and there.
const JITTER: f32 = 2.0;
const SLOPE: f32 = 5.0;
const SLOPE_WET: f32 = 12.0;
// How much a grain's light varies pixel to pixel, so a slope reads as grains rather than lines drawn out in depth.
const GRAIN: f32 = 0.22;
// The light, low from the upper left and behind, so shadows fall toward the eye and the sea glitters; the eye, in
// front and a little above. Axes: x across, y up, z into the depth.
const LIGHT = vec3<f32>(-0.38, 0.55, 0.74);
const EYE = vec3<f32>(0.0, 0.34, -0.94);
// Shadow: steps toward the light, frame pixels a step, what light the shade keeps, and how far a surface must stand
// over the march to shade it, so rough grains do not shade themselves.
const SHADOW_STEPS: u32 = 24u;
const SHADOW_STEP: f32 = 5.0;
const SHADE: f32 = 0.55;
const SHADOW_BIAS: f32 = 3.0;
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
// A surface colour's grain material plus one (`surface.wgsl` GRAIN_TOP).
const GRAINS_AT: u32 = 25u;
// Words a field step keeps.
const FW: u32 = 4u;

fn rgbf(c: u32) -> vec3<f32> {
    return vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)) / 255.0;
}

fn pack(c: vec3<f32>) -> u32 {
    let v = vec3<u32>(round(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    return v.x | (v.y << 8u) | (v.z << 16u) | 0xff000000u;
}

fn shown(c: u32) -> bool { return c != 0u && (c & 0xffffffu) != (look[0] & 0xffffffu); }

// Flat f's picture at frame point p, placed as the cards place it.
fn card(f: u32, p: vec2<f32>) -> u32 {
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = cx + (p.x - cx - q.y) / q.x;
    let ly = (p.y - q.z) / q.x;
    if (lx < 0.0 || ly < 0.0 || lx >= f32(ctl.vw) || ly >= ctl.fh) { return 0u; }
    let py = u32(ly + f32(f) * ctl.fstride);
    if (py >= ctl.vh) { return 0u; }
    return img[py * ctl.vw + u32(lx)];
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
        let c = surf[WORDS * column(f, t, x) + 6u];
        if (c != 0u) { return c; }
        let o = surf[WORDS * column(select(lo, hi, f == lo), t, x) + 6u];
        return select(surf[WORDS * column(f, t, x) + 1u] | LIQUID_TOP, o, o != 0u);
    }
    if (gr.heaped) { return grained(surf[WORDS * gr.src + 4u], gr.f, gr.src, t); }
    var j = column(f, t, x + ctl.fl[f].x * JITTER * (2.0 * hash(cell + vec2<f32>(0.5, 7.25)) - 1.0));
    if (surf[WORDS * j] == 0u) { j = column(f, t, x); }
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

// Whether the surface point at depth t, frame x, row y has the light blocked: a march toward it over the surface,
// the ground rising in the frame by the flats' rise as it comes forward.
fn shadowed(t: f32, x: f32, y: f32) -> bool {
    let c = ctl.cam[1];
    let l = normalize(LIGHT);
    let last = f32(min(ctl.nflat, 5u) - 1u);
    for (var k = 1u; k <= SHADOW_STEPS; k++) {
        let d = f32(k) * SHADOW_STEP;
        let tk = t + l.z * d / c.z;
        if (tk < -FORE || tk > last) { return false; }
        if (y + l.y * d + c.x * l.z * d / c.z < sampled(tk, x + l.x * d) - SHADOW_BIAS) { return true; }
    }
    return false;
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

// What a step's surface looks like: its normal, whether it is lit, at depth t under frame x, row y.
struct Lit { n: vec3<f32>, lit: f32 }

fn lighting(t: f32, x: f32, y: f32, wet: bool) -> Lit {
    let c = ctl.cam[1];
    let last = f32(min(ctl.nflat, 5u) - 1u);
    let sx = select(SLOPE, SLOPE_WET, wet);
    let hx = (sampled(t, x + sx) - sampled(t, x - sx)) / (2.0 * sx);
    let ta = max(t - 0.04, -FORE);
    let tb = min(t + 0.04, last);
    let ht = (sampled(tb, x) - sampled(ta, x)) / (tb - ta);
    // A level surface rises in the frame by the flats' rise behind the front, not over the slab before it.
    let level = select(c.x, 0.0, t < 0.0);
    return Lit(normalize(vec3<f32>(-hx, 1.0, -(ht - level) / c.z)), select(1.0, SHADE, shadowed(t, x, y)));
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
    let gr = ground(t, x);
    let f = select(min(u32(max(t, 0.0) + 0.5), min(ctl.nflat, 5u) - 1u), gr.f, gr.heaped);
    let j = select(column(f, t, x), gr.src, gr.heaped);
    return rgbf(grained(surf[WORDS * j + 4u], f, j, t));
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
    var col = rgbf(w) * (0.4 + 0.75 * s.lit * max(dot(nrm, normalize(LIGHT)), 0.0));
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

// What light falls where `rise` stands: its normal across and in depth, and whether it is in shade.
@compute @workgroup_size(256)
fn field(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (min(ctl.nflat, 5u) <= 1u || ctl.cam[0].w == 0.0 || i >= (STEPS + 1u) * ctl.vw) { return; }
    let t = depth_at(i / ctl.vw);
    let drift = ctl.cam[0].xy;
    let y = bitcast<f32>(steps[FW * i]);
    let b = bitcast<f32>(steps[FW * i + 3u]);
    let s = lighting(t, f32(i % ctl.vw) + 0.5 + drift.x * t, y + drift.y * t, y > b + 0.5);
    steps[FW * i + 1u] = pack2x16snorm(s.n.xz);
    steps[FW * i + 2u] = bitcast<u32>(s.lit);
}

// The light `field` left at entry e.
fn lit(e: u32) -> Lit {
    let nxz = unpack2x16snorm(steps[e + 1u]);
    return Lit(vec3<f32>(nxz.x, sqrt(max(1.0 - dot(nxz, nxz), 0.0)), nxz.y), bitcast<f32>(steps[e + 2u]));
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
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh) { break; }
        let c = img[r * w + x];
        let y = f32(r) + 0.5;
        let liquid = (flags[r * w + x] & LIQUID) != 0u;
        var d = select(0u, c, shown(c));
        if (!wet0 && y > top && y < hm) {
            d = 0u;
        } else if (y > under && y < hi) {
            // Seen through as the water's one colour, not its pixels': the picture's flow shading would show as streaks.
            if (!liquid || (shown(c) && y + f32(MENISCUS) < h0)) { d = water; }
        } else if (d == 0u && y > under && y < top) {
            // A dip in the front's surface under the sea's level there.
            d = water;
        } else if (d == 0u && y < under && below != 0u) {
            d = pack(rgbf(below) * CRACK);
        }
        if (shown(c) && !liquid) { below = c; }
        deep[r * w + x] = d;
    }
    var t0 = -FORE;
    for (var k = 1u; k <= STEPS; k++) {
        let t = depth_at(k);
        // Passing flat j: what its picture shows over its surface, above everything nearer.
        let j = select(0u, u32(t + 1e-4), t > 0.0);
        if (j >= 1u && j < n && f32(j) > t0) {
            let r0 = u32(clamp(round(top), 0.0, f32(fh)));
            let hj = height(f32(j), cx + drift.x * f32(j));
            for (var r = r0; r < MAX_ROWS; r++) {
                if (r >= fh) { break; }
                let p = vec2<f32>(cx, f32(r) + 0.5) + drift * f32(j);
                let c = card(j, p);
                if (deep[r * w + x] == 0u && shown(c) && p.y > hj) {
                    deep[r * w + x] = fogged(rgbf(c), f32(j));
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
            let s = Lit(normalize(mix(a.n, b.n, u)), mix(a.lit, b.lit, u));
            let yb0 = mix(bitcast<f32>(steps[ep + 3u]), yb, u);
            deep[r * w + x] = paint(t, cx + drift.x * t, r, y - f32(r) - 0.5, s, y - yb0);
        }
    }
    // Above the horizon the sky; a hole under a nearer surface shows the background.
    let sky_from = u32(clamp(round(top), 0.0, f32(fh)));
    // Water seen through to the back of the tank: all its colour, darkened by the depth.
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh) { break; }
        let c = deep[r * w + x];
        if (c == 0u) { deep[r * w + x] = select(look[0], sky(f32(r) + 0.5), r >= sky_from); }
        if ((c & 0xff000000u) == SEE) {
            deep[r * w + x] = fogged(rgbf(c) * (1.0 - 0.3 * (1.0 - exp(-ABSORB * f32(n - 1u)))), f32(n - 1u));
        }
    }
}
