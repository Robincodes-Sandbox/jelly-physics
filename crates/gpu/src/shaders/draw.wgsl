// The live view's picture: the image `view.wgsl` drew, fitted to the screen, one world pixel a crisp square. With
// flats (ADR 0050) the frame is one flat tall and the image holds them stacked: each screen pixel looks through the
// flats front to back, each further one smaller, raised and fogged (`live/flats.rs`), and the first that is not
// background there is what it shows. In the 3D look the frame is `relief.wgsl`'s, shown as it is. With `clear` and one
// flat the air goes out see-through, for a page's backdrop behind the canvas.
struct GelatinLook {
    surface: vec4<f32>,
    wave: vec4<f32>,
    near: vec4<f32>,
    deep: vec4<f32>,
}
struct Ctl {
    vw: u32, vh: u32, vx0: i32, vy0: i32,
    bk: f32, bx: f32, by: f32, bvx: f32,
    bvy: f32, br: f32, sw: f32, sh: f32,
    scale: f32, offx: f32, offy: f32, wpx: f32,
    wpy: f32, vref: f32, thr: f32, nramp: u32,
    nmat: u32, gmask: u32, mode: u32, full: u32,
    fh: f32, nflat: u32, fstride: f32, pick: u32,
    fl: array<vec4<f32>, 5>,
    cam: array<vec4<f32>, 2>,
    prov: u32,
    clear: u32,
    light: u32,
    clock: f32,
    aa: u32,
    gmask_hi: u32,
    hdr: u32,
    pad: u32,
    lap: vec4<f32>,
    gelatin: array<GelatinLook, 4>,
}
@group(0) @binding(0) var<storage, read> ctl: Ctl;
@group(0) @binding(1) var<storage, read> img: array<u32>;
@group(0) @binding(2) var<storage, read> look: array<u32>;
@group(0) @binding(3) var<storage, read> deep: array<u32>;
// The view's density buffer, for the edge field `view.wgsl` leaves past what `column` reuses (`edge_at`).
@group(0) @binding(4) var<storage, read> field: array<u32>;
// The exposure `hdr.wgsl` metered, read while `ctl.hdr` is on.
struct Expo {
    lum: f32, mul: f32, ev: f32, dt: f32,
    seen: u32, level: f32, emit_max: f32, emit_mean: f32,
}
@group(0) @binding(5) var<storage, read> expo: Expo;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn rgb(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
}

fn gelatin_mottle(cell: vec2<i32>) -> f32 {
    let p = bitcast<vec2<u32>>(cell);
    let h = 1103515245u * (p.x ^ (p.y * 2654435761u));
    let mixed = (h ^ (h >> 16u)) * 2246822519u;
    return f32((mixed ^ (mixed >> 13u)) >> 8u) / 16777216.0;
}

fn gelatin_noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let lo = mix(gelatin_mottle(cell), gelatin_mottle(cell + vec2<i32>(1, 0)), t.x);
    let hi = mix(gelatin_mottle(cell + vec2<i32>(0, 1)), gelatin_mottle(cell + vec2<i32>(1, 1)), t.x);
    return mix(lo, hi, t.y);
}

// Sample in play pixels relative to the moving liquid surface. The wave carries the pattern with it.
// The mask owns this detail, so released particles use the regular material renderer.
fn gelatin_texture(gel: GelatinLook, x: f32, below: f32, rim: f32, attenuation: f32, dye: vec3<f32>) -> vec3<f32> {
    let density = gel.wave.z;
    let strength = smoothstep(0.0, 0.68, rim) * smoothstep(0.65, 2.8, below / density);
    if (strength <= 0.0) { return dye; }
    let side = x - gel.surface.x + gel.surface.w * below * 0.38 + 0.22 * gel.wave.x;
    let p = vec2<f32>(side * mix(1.0, 0.68, gel.wave.w), below * mix(1.0, 1.26, gel.wave.w)) / density;
    let folds = gelatin_noise(p * 0.13);
    let flecks = gelatin_noise(p * 0.29 + vec2<f32>(3.6, 5.1) + 0.8 * folds);
    let mottle = mix(folds, flecks, 0.37) - 0.5;
    let variation = mix(0.14, 0.47, attenuation);
    let embers = smoothstep(0.42, 0.85, 0.62 * folds + 0.38 * flecks);
    let hot = gel.deep.w;
    let mottled = dye * (1.0 + variation * mottle - 0.055 * hot);
    let glow = mix(mottled, vec3<f32>(1.0, 0.74, 0.29), 0.42 * embers * hot);
    return mix(dye, glow, strength);
}

fn gelatin_pixel(gel: GelatinLook, skin: u32, depth: u32, at_px: u32, clear: bool) -> vec4<f32> {
    let x = f32(i32(at_px % ctl.vw) + ctl.vx0) + 0.5;
    let y = f32(i32(at_px / ctl.vw) + ctl.vy0) + 0.5;
    let u = clamp((x - gel.surface.x) / max(gel.surface.z, 0.5), -1.0, 1.0);
    let level = gel.surface.y + gel.surface.w * gel.surface.z * u * (1.14 - 0.14 * u * u) + gel.wave.x * (u * u - 0.333333);
    let below = level - y;
    let rim = f32(depth) / 31.0;
    let path = gel.wave.y * smoothstep(0.0, 0.88, rim);
    let wet = smoothstep(-0.65, 0.65, below);
    let attenuation = 1.0 - exp(-max(gel.near.w, 0.7) * path);
    let liquid_depth = clamp(below / max(gel.surface.z * 1.55, 1.0), 0.0, 1.0);
    let dye = mix(gel.near.rgb, gel.deep.rgb, attenuation * (0.1 + 0.77 * liquid_depth));
    let lit_dye = gelatin_texture(gel, x, below, rim, attenuation, dye) * (1.04 - 0.10 * liquid_depth - 0.03 * u);
    let liquid_alpha = wet * max(attenuation, gel.deep.w * smoothstep(0.0, 0.7, rim));
    let glaze = rgb(skin).rg;
    let meniscus = wet * (1.0 - smoothstep(0.22, 1.7 * gel.wave.z, abs(below))) * smoothstep(0.0, 0.5, rim);
    let shell_alpha = clamp(0.075 + 0.035 * rim + 0.26 * glaze.y + 0.24 * meniscus, 0.0, 0.55);
    let shell = mix(vec3<f32>(0.37, 0.64, 0.64), vec3<f32>(0.85, 0.99, 0.96), clamp(glaze.x * 0.42 + glaze.y * 0.5 + meniscus, 0.0, 1.0));
    let rgb_premul = lit_dye * (liquid_alpha * (1.0 - shell_alpha)) + shell * shell_alpha;
    let alpha = liquid_alpha + shell_alpha * (1.0 - liquid_alpha);
    if (clear) { return vec4<f32>(min(rgb_premul, vec3<f32>(alpha)), alpha); }
    return vec4<f32>(rgb_premul + rgb(look[0]).rgb * (1.0 - alpha), 1.0);
}

// The plain view's pixel (i, j), clamped to the image, premultiplied: the air see-through with `clear`.
fn at(i: i32, j: i32, clear: bool) -> vec4<f32> {
    let at_px = u32(clamp(j, 0, i32(ctl.vh) - 1)) * ctl.vw + u32(clamp(i, 0, i32(ctl.vw) - 1));
    let c = img[at_px];
    if ((c >> 24u) == 0xfeu && ctl.mode == 0u) {
        let terrain_at = 1u + ctl.nmat * (257u + ctl.nramp);
        let skin = look[terrain_at + at_px];
        let tag = skin >> 24u;
        if (tag >= 96u && tag < 224u) {
            return gelatin_pixel(ctl.gelatin[(tag - 96u) >> 5u], skin, tag & 31u, at_px, clear);
        }
    }
    if (clear && (c >> 24u) < 0xfeu) { return vec4<f32>(rgb(c).rgb, f32(c >> 24u) / 255.0); }
    return rgb(c);
}

// Whether two pixels are the same thing for smoothing: both air, or both matter of near enough a colour that grain
// speckle and the light's gradients count as one.
fn same(a: vec4<f32>, b: vec4<f32>, bg: vec4<f32>) -> bool {
    let air_a = air(a, bg);
    let air_b = air(b, bg);
    if (air_a != air_b) { return false; }
    return air_a || dot(abs(a.rgb - b.rgb), vec3<f32>(1.0)) < SAME;
}
const SAME: f32 = 0.3;

// Air (see-through, or the background's colour), as `same` tells it.
fn air(a: vec4<f32>, bg: vec4<f32>) -> bool { return a.a < 0.99 || all(abs(a.rgb - bg.rgb) < vec3<f32>(0.002)); }

// The silhouette's agree rule for `slopes`: both air or both matter, whatever their colours, so the rule follows the
// outline of matter against air and leaves grain speckle and boundaries between matters as the picture has them.
fn kin(a: vec4<f32>, b: vec4<f32>, bg: vec4<f32>) -> bool { return air(a, bg) == air(b, bg); }

// Smoothing (ADR 0079), an EPX corner rule made continuous: in the quarter of a world pixel nearest a corner whose two
// neighbours across it agree with each other and not with it, nor with the pixels beyond it, the corner is cut along
// the diagonal through the quarter's edge midpoints, the cut antialiased over one screen pixel. A stair of steps
// becomes a slope; straight edges, single-pixel lines and the pixels themselves stay crisp.
fn smoothed(x: f32, y: f32, clear: bool) -> vec4<f32> {
    let i = i32(floor(x)); let j = i32(floor(y));
    let f = vec2<f32>(x - floor(x), y - floor(y));
    let s = vec2<i32>(select(-1, 1, f.x >= 0.5), select(-1, 1, f.y >= 0.5));
    let bg = rgb(look[0]);
    let c = at(i, j, clear);
    let h = at(i + s.x, j, clear);
    let v = at(i, j + s.y, clear);
    if (!same(h, v, bg) || same(c, h, bg)) { return c; }
    if (same(h, at(i - s.x, j, clear), bg) || same(v, at(i, j - s.y, clear), bg)) { return c; }
    let d = abs(f.x - 0.5) + abs(f.y - 0.5);
    let w = 0.5 / ctl.scale;
    return mix(c, 0.5 * (h + v), smoothstep(0.5 - w, 0.5 + w, d));
}

// Slopes (pixel-game-4#157), an MLAA-style stair rule from the xBR / ScaleFX family. Across the edge on the fragment's
// side of its pixel p, the other pixel q = p + n: when one is air and the other matter (`kin`: all matter counts as
// one, so grain speckle and boundaries between matters stay as drawn), the edge is followed along the row (or column)
// while p's line and q's line both continue, up to RUN pixels each way. At each end the stair steps into p's side, into
// q's, or stops (a block's corner, the search's reach); a step is the next tread over, one pixel across, or up to DEEP
// across where the far end steps the other way (a steep stair seen along its risers). The line the stair approximates
// runs through the middle of its edge: a step at each end in opposite ways is a tread of a slope, its slope from the
// end steps, or where both are one pixel and the next treads end in steps the same way, from theirs, so treads of
// uneven length (30 degrees' 2, 2, 1) give the slope they average. The same way at both ends is a bump or a dent, cut
// along a parabola through the end steps' middles, as curved as the next treads say (the top of a disc), else rising to
// the edge at the middle. A step at one end only runs to the far end. An edge with no step at either end is straight
// and left crisp, and so is any edge of a pixel one thick across it (a line, a lone grain, a one-pixel gap). Of the
// row's and the column's edges the one with the longer run decides, so a shallow stair is cut along its treads and a
// steep one along its risers. The fragment takes q's colour by how far it lies past the line, antialiased over one
// screen pixel.
const RUN: i32 = 12;
const DEEP: i32 = 3;

// Pixel p + d, as `at` reads it.
fn pix(p: vec2<i32>, d: vec2<i32>, clear: bool) -> vec4<f32> { return at(p.x + d.x, p.y + d.y, clear); }

// Past the end step e (-0.5 into p's side, 0.5 into q's) of a run `len` long on `side` (0 back along a, 1 on), the
// next tread's length where it ends in a one-pixel step the same way, else -1.
fn tread(p: vec2<i32>, n: vec2<i32>, a: vec2<i32>, c: vec4<f32>, o: vec4<f32>, bg: vec4<f32>, clear: bool, side: i32, len: i32, e: f32) -> i32 {
    let w = select(-a, a, side == 1);
    let m = select(-n, n, e > 0.0);
    let k0 = len + 1;
    var k = k0 + RUN;
    for (var i = 0; i < RUN; i++) {
        let j = k0 + i;
        if (!kin(pix(p, j * w + m, clear), c, bg) || !kin(pix(p, j * w + m + n, clear), o, bg)) { k = j; break; }
    }
    if (k >= k0 + RUN) { return -1; }
    let pe = pix(p, k * w + m, clear);
    let qe = pix(p, k * w + m + n, clear);
    let down = e < 0.0 && kin(pe, o, bg) && kin(qe, o, bg) && kin(pix(p, k * w + m - n, clear), c, bg);
    let up = e > 0.0 && kin(pe, c, bg) && kin(qe, c, bg) && kin(pix(p, k * w + m + 2 * n, clear), o, bg);
    return select(-1, k - k0, down || up);
}

// The line of the stair whose edge lies between p (colour c) and p + n (colour o), followed along a, at u pixels along
// p: (offset from the edge at u, positive into o's side; its slope; the run's length), the length 0 for no cut.
fn stair(p: vec2<i32>, n: vec2<i32>, a: vec2<i32>, u: f32, c: vec4<f32>, o: vec4<f32>, bg: vec4<f32>, clear: bool) -> vec3<f32> {
    if (kin(pix(p, -n, clear), o, bg) || kin(pix(p, 2 * n, clear), c, bg)) { return vec3<f32>(0.0); }
    var e = vec2<f32>(0.0);
    var len = vec2<i32>(0);
    for (var side = 0; side < 2; side++) {
        let w = select(-a, a, side == 1);
        var k = RUN + 1;
        for (var i = 1; i <= RUN; i++) {
            if (!kin(pix(p, i * w, clear), c, bg) || !kin(pix(p, i * w + n, clear), o, bg)) { k = i; break; }
        }
        len[side] = k - 1;
        if (k > RUN) { continue; }
        let pe = pix(p, k * w, clear);
        let qe = pix(p, k * w + n, clear);
        if (kin(pe, o, bg) && kin(qe, o, bg)) {
            for (var d = 1; d <= DEEP; d++) {
                if (kin(pix(p, k * w - d * n, clear), c, bg)) { e[side] = -0.5 * f32(d); break; }
                if (!kin(pix(p, k * w - d * n - w, clear), c, bg)) { break; }
            }
        } else if (kin(pe, c, bg) && kin(qe, c, bg)) {
            for (var d = 1; d <= DEEP; d++) {
                if (kin(pix(p, k * w + (d + 1) * n, clear), o, bg)) { e[side] = 0.5 * f32(d); break; }
                if (!kin(pix(p, k * w + (d + 1) * n - w, clear), o, bg)) { break; }
            }
        }
    }
    // Only a slope's steps may be more than a pixel across: a box two high on a floor keeps its corners.
    if (e.x * e.y >= 0.0) { e = select(vec2<f32>(0.0), e, abs(e) == vec2<f32>(0.5)); }
    if (e.x == 0.0 && e.y == 0.0) { return vec3<f32>(0.0); }
    let l0 = -f32(len.x);
    let r0 = f32(len.y) + 1.0;
    let n_run = f32(len.x + len.y + 1);
    let mid = 0.5 * (l0 + r0);
    if (e.x * e.y < 0.0) {
        var a0 = l0; var a1 = r0; var h0 = e.x; var h1 = e.y;
        if (abs(e.x) == 0.5 && abs(e.y) == 0.5) {
            let tl = tread(p, n, a, c, o, bg, clear, 0, len.x, e.x);
            let tr = tread(p, n, a, c, o, bg, clear, 1, len.y, e.y);
            if (tl >= 0) { a0 = l0 - f32(tl); h0 = 3.0 * e.x; }
            if (tr >= 0) { a1 = r0 + f32(tr); h1 = 3.0 * e.y; }
            let slope = (h1 - h0) / (a1 - a0);
            return vec3<f32>(slope * (u - mid), slope, n_run);
        }
        let slope = (h1 - h0) / (a1 - a0);
        return vec3<f32>(h0 + slope * (u - a0), slope, n_run);
    }
    if (e.x * e.y > 0.0) {
        let side = select(1, 0, u < mid);
        let t = tread(p, n, a, c, o, bg, clear, side, len[side], e[side]);
        let half = 0.5 * n_run;
        var kap = 2.0 / (n_run * n_run);
        if (t >= 0) { kap = 1.0 / ((half + f32(t)) * (half + f32(t)) - half * half); }
        kap = min(kap, 4.0 / (n_run * n_run));
        let sg = sign(e.x);
        let x = u - mid;
        return vec3<f32>(sg * (0.5 - kap * (half * half - x * x)), -sg * 2.0 * kap * x, n_run);
    }
    let slope = (e.y - e.x) / (r0 - l0);
    return vec3<f32>(e.x + slope * (u - l0), slope, n_run);
}

fn slopes(x: f32, y: f32, clear: bool) -> vec4<f32> {
    let i = i32(floor(x)); let j = i32(floor(y));
    let p = vec2<i32>(i, j);
    let f = vec2<f32>(x - floor(x), y - floor(y));
    let s = vec2<i32>(select(-1, 1, f.x >= 0.5), select(-1, 1, f.y >= 0.5));
    let bg = rgb(look[0]);
    let c = at(i, j, clear);
    let oh = at(i + s.x, j, clear);
    let ov = at(i, j + s.y, clear);
    let eh = !kin(c, oh, bg);
    let ev = !kin(c, ov, bg);
    if (!eh && !ev) { return c; }
    // How far the fragment lies from each edge, inward (at most 0): t.x from the column's, t.y from the row's.
    let t = vec2<f32>(select(-f.x, f.x - 1.0, s.x > 0), select(-f.y, f.y - 1.0, s.y > 0));
    var row = vec3<f32>(0.0);
    var col = vec3<f32>(0.0);
    if (ev) { row = stair(p, vec2<i32>(0, s.y), vec2<i32>(1, 0), f.x, c, ov, bg, clear); }
    if (eh) { col = stair(p, vec2<i32>(s.x, 0), vec2<i32>(0, 1), f.y, c, oh, bg, clear); }
    if (row.z == 0.0 && col.z == 0.0) { return c; }
    let w = 0.5 / ctl.scale;
    let kr = smoothstep(-w, w, (t.y - row.x) / sqrt(1.0 + row.y * row.y));
    let kc = smoothstep(-w, w, (t.x - col.x) / sqrt(1.0 + col.y * col.y));
    if (col.z == 0.0 || (row.z != 0.0 && (row.z > col.z || (row.z == col.z && kr >= kc)))) { return mix(c, ov, kr); }
    return mix(c, oh, kc);
}

// Contours (pixel-game-4#157): where a liquid's body meets the air, the edge drawn where the particles put it. The
// view's box-summed density (`boxsum`, the field that makes the body) is read bilinearly between the four pixel
// centres about the fragment, and the edge is its LEVEL crossing, half the bulk's particles a pixel, where a resting
// pool's flat top lies; antialiased over one screen pixel by the field's gradient. Each corner's density is held on its
// side of the level (a liquid pixel at least LEVEL + HOLD, the air at most LEVEL - HOLD), so every pixel centre keeps
// the side the picture gave it: a thin stream or a drop is not lost, and the contour only moves the edge between
// them. Anywhere else (a cell with matter that is not the body, or no edge in it) the slopes rule.
const SEG: u32 = 32u;
const EDGE_ONE: f32 = 4096.0;
const EDGE_LIQUID: u32 = 0x10000u;
const LEVEL: f32 = 0.5;
const HOLD: f32 = 0.05;

fn edge_at() -> u32 { return max(ctl.vw * ctl.vh, 7u * ((ctl.vh + SEG - 1u) / SEG) * ctl.vw); }

fn contours(x: f32, y: f32, clear: bool) -> vec4<f32> {
    let g = vec2<f32>(x - 0.5, y - 0.5);
    let b = vec2<i32>(floor(g));
    let f = g - floor(g);
    let i0 = clamp(b.x, 0, i32(ctl.vw) - 1); let i1 = clamp(b.x + 1, 0, i32(ctl.vw) - 1);
    let r0 = edge_at() + u32(clamp(b.y, 0, i32(ctl.vh) - 1)) * ctl.vw;
    let r1 = edge_at() + u32(clamp(b.y + 1, 0, i32(ctl.vh) - 1)) * ctl.vw;
    let ws = vec4<u32>(field[r0 + u32(i0)], field[r0 + u32(i1)], field[r1 + u32(i0)], field[r1 + u32(i1)]);
    let wet_k = (ws & vec4<u32>(EDGE_LIQUID)) != vec4<u32>(0u);
    // Most cells are all air or all body: the slopes rule, before anything else is read.
    if (!any(wet_k) || all(wet_k)) { return slopes(x, y, clear); }
    let liquid = select(0u, 1u, wet_k.x) | select(0u, 2u, wet_k.y) | select(0u, 4u, wet_k.z) | select(0u, 8u, wet_k.w);
    let bg = rgb(look[0]);
    var d = array<f32, 4>(f32(ws.x & 0xffffu), f32(ws.y & 0xffffu), f32(ws.z & 0xffffu), f32(ws.w & 0xffffu));
    var at_k = array<vec2<i32>, 4>(vec2<i32>(i0, b.y), vec2<i32>(i1, b.y), vec2<i32>(i0, b.y + 1), vec2<i32>(i1, b.y + 1));
    for (var k = 0u; k < 4u; k++) { d[k] = d[k] / EDGE_ONE; }
    var cols = array<vec4<f32>, 4>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    var dry_k = 0u;
    var best = 0u;
    for (var k = 0u; k < 4u; k++) {
        cols[k] = at(at_k[k].x, at_k[k].y, clear);
        if ((liquid & (1u << k)) != 0u) {
            d[k] = max(d[k], LEVEL + HOLD);
            if ((liquid & (1u << best)) == 0u || d[k] > d[best]) { best = k; }
        } else if (same(cols[k], bg, bg)) {
            dry_k |= 1u << k;
            d[k] = min(d[k], LEVEL - HOLD);
        }
    }
    if (dry_k == 0u || (liquid | dry_k) != 15u) { return slopes(x, y, clear); }
    let lo = mix(d[0], d[1], f.x);
    let hi = mix(d[2], d[3], f.x);
    let v = mix(lo, hi, f.y);
    let grad = vec2<f32>(mix(d[1] - d[0], d[3] - d[2], f.y), hi - lo);
    let w = 0.5 / ctl.scale;
    let cover = smoothstep(-w, w, (v - LEVEL) / max(length(grad), 1e-3));
    // The liquid's colour its own where the fragment's pixel is the body, else the densest corner's; the air's likewise.
    let own = u32(select(0, 1, f.x >= 0.5)) | u32(select(0, 2, f.y >= 0.5));
    var wet = cols[best];
    var dry = bg;
    if ((liquid & (1u << own)) != 0u) { wet = cols[own]; }
    if ((dry_k & (1u << own)) != 0u) { dry = cols[own]; } else {
        for (var k = 0u; k < 4u; k++) { if ((dry_k & (1u << k)) != 0u) { dry = cols[k]; break; } }
    }
    return mix(dry, wet, cover);
}

// Fog for the flats behind: the background a little bluer.
const FOG = vec3<f32>(0.075, 0.09, 0.125);

// HDR (pixel-game-4#195), the picture past the bytes: the colour decoded to linear, the emission beside it added
// (`emit.wgsl`; the plain view only), times the metered exposure, tonemapped and encoded to sRGB by hand, since the
// surface is the plain unorm format. Over a page's backdrop the colour stays premultiplied, emission adding cover.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = base(pos);
    if (ctl.hdr == 0u) { return c; }
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.fh - (pos.y - ctl.offy) / ctl.scale;
    var e = vec3<f32>(0.0);
    if (ctl.nflat <= 1u && x >= 0.0 && y >= 0.0 && x < f32(ctl.vw) && y < ctl.fh) {
        e = unpack9e5(field[emit_at() + min(u32(y), ctl.vh - 1u) * ctl.vw + min(u32(x), ctl.vw - 1u)]);
    }
    let m = select(1.0, expo.mul, expo.seen != 0u && expo.mul > 0.0 && expo.mul < 64.0);
    let lin = m * (to_linear(c.rgb / max(c.a, 1.0 / 255.0)) * c.a + e);
    let cover = max(c.a, min(max(lin.x, max(lin.y, lin.z)), 1.0));
    if (cover <= 0.0) { return c; }
    return vec4<f32>(tonemap(lin / cover) * cover, cover);
}

// The tonemap, linear in and display sRGB out: `ctl.hdr` 1 ACES fitted, 2 AgX.
fn tonemap(v: vec3<f32>) -> vec3<f32> {
    if (ctl.hdr == 2u) { return agx(v); }
    return to_srgb(aces(ACES_IN * v));
}

// ACES fitted (Narkowicz 2015, "ACES Filmic Tone Mapping Curve"). ACES_IN takes mid grey 0.18 to 0.18, the root of
// f(x) = 0.18, so the exposure means the same under both curves.
const ACES_IN: f32 = 0.7234;
fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

// AgX (Troy Sobotka 2022), in Benjamin Wrensch's fit ("Minimal AgX implementation", 2023): the inset matrix, log2
// encoded over AGX_LO to AGX_HI stops, the sigmoid's sixth-order polynomial, the outset; its output is display encoded.
const AGX_LO: f32 = -12.47393;
const AGX_HI: f32 = 4.026069;
// The saturation of Wrensch's "punchy" look, without its power, so mid grey stays put: AgX alone takes glowing lava
// to pale yellow.
const AGX_SAT: f32 = 1.4;
fn agx(c: vec3<f32>) -> vec3<f32> {
    let inset = mat3x3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let outset = mat3x3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    let v = clamp((log2(max(inset * c, vec3<f32>(1e-10))) - AGX_LO) / (AGX_HI - AGX_LO), vec3<f32>(0.0), vec3<f32>(1.0));
    let v2 = v * v;
    let v4 = v2 * v2;
    let s = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
    let y = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
    return clamp(outset * (y + AGX_SAT * (s - y)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn base(pos: vec4<f32>) -> vec4<f32> {
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.fh - (pos.y - ctl.offy) / ctl.scale;
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    if (x < 0.0 || y < 0.0 || x >= f32(ctl.vw) || y >= ctl.fh) { return select(rgb(look[0]), vec4<f32>(0.0), clear); }
    if (ctl.nflat <= 1u) {
        if (ctl.aa == 1u) { return smoothed(x, y, clear); }
        if (ctl.aa == 2u) { return slopes(x, y, clear); }
        if (ctl.aa == 3u) { return contours(x, y, clear); }
        return at(i32(x), i32(y), clear);
    }
    if (ctl.cam[0].w != 0.0) { return rgb(deep[u32(y) * ctl.vw + u32(x)]); }
    let cx = 0.5 * f32(ctl.vw);
    for (var f = 0u; f < 5u; f++) {
        if (f >= ctl.nflat) { break; }
        let q = ctl.fl[f];
        let lx = cx + (x - cx - q.y) / q.x;
        let ly = (y - q.z) / q.x;
        if (lx < 0.0 || ly < 0.0 || lx >= f32(ctl.vw) || ly >= ctl.fh) { continue; }
        let py = u32(ly + f32(f) * ctl.fstride);
        if (py >= ctl.vh) { continue; }
        let c = img[py * ctl.vw + min(u32(lx), ctl.vw - 1u)];
        if ((c & 0xffffffu) == (look[0] & 0xffffffu)) { continue; }
        return vec4<f32>(mix(rgb(c).rgb, FOG, q.w), 1.0);
    }
    return rgb(look[0]);
}
