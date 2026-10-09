// The 3D look (ADR 0050): the flats as samples of one landscape, drawn into `deep` a frame pixel at a time for
// `draw.wgsl` to show. Follows `surface.wgsl` in its module and reads its surfaces. One thread a frame column marches
// front to back through the depth, as a voxel-space renderer does: the front is the cut face, drawn as it is; behind
// it each step's surface, mixed between the two flats either side (`height`), fills the rows it rises above all
// nearer ones, shaded by its slope across and in depth, a cast shadow, ripples and glints on a liquid, and fog by
// depth. Spray over a back flat's surface shows from that flat's picture as the march passes it. Columns look along
// the camera's drift, so the nearer flats slide over the further ones. Each step's surface, its slope and its shadow
// are found first for every column at once (`field`), so the march itself is a load a step. `STEPS`, the depth steps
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
// No surface: far below any row.
const BARE: f32 = -1e6;
// Through the water: the share of the light a flat of depth keeps is exp(-ABSORB), and the front's own water counts
// as GLASS of a flat. A liquid surface in depth shows its bed through CLEAR frame rows of it, at most SHALLOW of it.
const ABSORB: f32 = 0.7;
const GLASS: f32 = 0.2;
const CLEAR: f32 = 7.0;
const SHALLOW: f32 = 0.7;
// Light on a bed under water: its share, and how much the caustics move it.
const UNDER: f32 = 0.75;
const CAUSTIC: f32 = 0.35;
// A front pixel the water lets through: its colour with this in the alpha byte until the bed march fills it.
const SEE: u32 = 0xfe000000u;
// Liquid rows under the front's surface drawn as they are, the line of its surface.
const MENISCUS: u32 = 2u;
// Words a surface keeps a flat column (`surface.wgsl`), and a field step.
const SW: u32 = 6u;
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

// Flat f's column under frame x at depth t, the edge column past its sides. A world column narrows toward the middle
// by the flats' ratio a flat back, smoothly in between, so what runs back in depth meets at the vanishing point, and
// two flats are mixed column by world column.
fn column(f: u32, t: f32, x: f32) -> u32 {
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = cx + (x - cx - q.y) / (q.x * pow(ctl.cam[1].w, t - f32(f)));
    return f * ctl.vw + u32(clamp(lx, 0.0, f32(ctl.vw - 1u)));
}

// Flat f's surface (k 0) or bed (k 3) in frame rows under frame x at depth t, and its smoothed shape; `BARE` over an
// empty column.
fn rise(f: u32, t: f32, x: f32, k: u32) -> vec2<f32> {
    let q = ctl.fl[f];
    let i = column(f, t, x);
    let h = surf[SW * i + k];
    if (surf[SW * i] == 0u || h == 0u) { return vec2<f32>(BARE); }
    return q.z + q.x * vec2<f32>(f32(h), bitcast<f32>(surf[SW * i + k + 2u]));
}

// The surface in frame rows at depth t (0 the front, k flat k) under frame x, or the one flat's that has a surface
// there. Between two flats their smoothed shapes are mixed, and each one's detail over its shape fades within a
// fraction of a flat of its own, so a landform morphs from one flat into the next while a grain or a drift of debris
// stays where it is rather than drawn out in depth. The last flat's skyline is the horizon.
fn height(t: f32, x: f32) -> f32 { return layer(t, x, 0u); }

// The surface (k 0) or the bed (k 3) at depth t under frame x, as `height`.
fn layer(t: f32, x: f32, k: u32) -> f32 {
    let last = min(ctl.nflat, 5u) - 1u;
    if (t >= f32(last)) { return rise(last, f32(last), x, k).x; }
    let f = u32(t);
    let a = rise(f, t, x, k);
    let b = rise(f + 1u, t, x, k);
    if (a.x == BARE) { return b.x; }
    if (b.x == BARE) { return a.x; }
    let u = t - f32(f);
    let v = 1.0 - u;
    return mix(a.y, b.y, u) + (a.x - a.y) * v * v * v + (b.x - b.y) * u * u * u;
}

// A hash of a cell to [0, 1).
fn hash(c: vec2<f32>) -> f32 { return fract(sin(dot(c, vec2<f32>(12.9898, 78.233))) * 43758.547); }

// The surface's colour at depth t under frame x, `d` frame rows down a face below its top: the nearer flat's or the
// further one's by a dither on the frame pixel `cell`, from a column up to JITTER either side by another, so a shore
// morphs pixel by pixel and what lies between two flats reads as grains of their surfaces rather than their columns
// drawn out in depth. Down a face, the flat's picture that far under its surface: a steep slope shows its section
// as the cards do, not its top grain drawn down the face.
fn tint(t: f32, x: f32, cell: vec2<f32>, d: f32) -> u32 {
    let last = min(ctl.nflat, 5u) - 1u;
    let lo = min(u32(t), last);
    let hi = min(lo + 1u, last);
    var f = select(lo, hi, hash(cell) < t - f32(lo));
    if (rise(f, t, x, 0u).x == BARE) { f = select(lo, hi, f == lo); }
    var j = column(f, t, x + ctl.fl[f].x * JITTER * (2.0 * hash(cell + vec2<f32>(0.5, 7.25)) - 1.0));
    if (surf[SW * j] == 0u) { j = column(f, t, x); }
    let h = surf[SW * j];
    let top = surf[SW * j + 1u];
    let dy = u32(max(d, 0.0) / ctl.fl[f].x);
    if (dy == 0u || dy >= h) { return top; }
    let c = (u32(f32(f) * ctl.fstride) + h - 1u - dy) * ctl.vw + j % ctl.vw;
    let p = img[c];
    let t3 = terrain(c);
    if (!shown(p) || (t3 != 0u && (t3 >> 24u) != 0xfeu)) { return top; }
    return (p & 0xffffffu) | (top & LIQUID_TOP);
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
        if (tk < 0.0 || tk > last) { return false; }
        if (y + l.y * d + c.x * l.z * d / c.z < height(tk, x + l.x * d) - SHADOW_BIAS) { return true; }
    }
    return false;
}

fn fogged(c: vec3<f32>, t: f32) -> u32 {
    return pack(mix(c, FOG, 1.0 - pow(1.0 - ctl.fl[1].w, t)));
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
    let hx = (height(t, x + sx) - height(t, x - sx)) / (2.0 * sx);
    let ta = max(t - 0.04, 0.0);
    let tb = min(t + 0.04, last);
    let ht = (height(tb, x) - height(ta, x)) / (tb - ta);
    return Lit(normalize(vec3<f32>(-hx, 1.0, -(ht - c.x) / c.z)), select(1.0, SHADE, shadowed(t, x, y)));
}

// The bed's colour at depth t under frame x, from the nearer flat, lit as under water: dimmed, with moving caustics.
fn bed(t: f32, x: f32, row: u32) -> vec3<f32> {
    let f = min(u32(t + 0.5), min(ctl.nflat, 5u) - 1u);
    let c = rgbf(surf[SW * column(f, t, x) + 4u]);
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

// Where column x's march stands at step k and what light falls there: its row, its normal across and in depth, and
// whether it is in shade. A surface's wetness, which widens its slope, is taken from the flat nearer at the step.
@compute @workgroup_size(256)
fn field(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = min(ctl.nflat, 5u);
    if (n <= 1u || ctl.cam[0].w == 0.0 || i >= (STEPS + 1u) * ctl.vw) { return; }
    let k = i / ctl.vw;
    let t = f32(k) * f32(n - 1u) / f32(STEPS);
    let drift = ctl.cam[0].xy;
    let px = f32(i % ctl.vw) + 0.5 + drift.x * t;
    let y = height(t, px);
    let wet = (surf[SW * column(min(u32(t + 0.5), n - 1u), t, px) + 1u] & LIQUID_TOP) != 0u;
    let s = lighting(t, px, y, wet);
    let b = layer(t, px, 3u);
    steps[FW * i] = bitcast<u32>(y - drift.y * t);
    steps[FW * i + 1u] = pack2x16snorm(s.n.xz);
    steps[FW * i + 2u] = bitcast<u32>(s.lit);
    steps[FW * i + 3u] = bitcast<u32>(select(b - drift.y * t, BARE, b == BARE));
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
    // The front as drawn: its image rows are the frame's. Its liquid under the surface line is seen through.
    let front = surf[SW * column(0u, 0.0, cx)];
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh) { break; }
        let c = img[r * w + x];
        let see = (flags[r * w + x] & LIQUID) != 0u && r + MENISCUS < front;
        deep[r * w + x] = select(select(0u, c, shown(c)), (c & 0xffffffu) | SEE, see && shown(c));
    }
    var top = height(0.0, cx);
    var under = layer(0.0, cx, 3u);
    let dt = f32(n - 1u) / f32(STEPS);
    var t0 = 0.0;
    for (var k = 1u; k <= STEPS; k++) {
        let t = f32(k) * dt;
        // Passing flat j: what its picture shows over its surface, above everything nearer.
        let j = u32(t + 1e-4);
        if (j >= 1u && j < n && f32(j) > t0) {
            let r0 = u32(clamp(round(top), 0.0, f32(fh)));
            for (var r = r0; r < MAX_ROWS; r++) {
                if (r >= fh) { break; }
                let p = vec2<f32>(cx, f32(r) + 0.5) + drift * f32(j);
                let c = card(j, p);
                if (deep[r * w + x] == 0u && shown(c) && p.y > height(f32(j), p.x)) {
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
            for (var r = b0; r < MAX_ROWS; r++) {
                if (r >= b1) { break; }
                let c = deep[r * w + x];
                if ((c & 0xff000000u) != SEE) { continue; }
                let g = bed(t, cx + drift.x * t, r);
                deep[r * w + x] = fogged(mix(g, rgbf(c), 1.0 - exp(-ABSORB * (t + GLASS))), t);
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
