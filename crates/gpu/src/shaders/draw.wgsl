// The live view's picture: the image `view.wgsl` drew, fitted to the screen, one world pixel a crisp square. With
// flats (ADR 0050) the frame is one flat tall and the image holds them stacked: each screen pixel looks through the
// flats front to back, each further one smaller, raised and fogged (`live/flats.rs`), and the first that is not
// background there is what it shows. In the 3D look the frame is `relief.wgsl`'s, shown as it is. With `clear` and one
// flat the air goes out see-through, for a page's backdrop behind the canvas.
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
}
@group(0) @binding(0) var<storage, read> ctl: Ctl;
@group(0) @binding(1) var<storage, read> img: array<u32>;
@group(0) @binding(2) var<storage, read> look: array<u32>;
@group(0) @binding(3) var<storage, read> deep: array<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn rgb(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
}

// The plain view's pixel (i, j), clamped to the image, premultiplied: the air see-through with `clear`.
fn at(i: i32, j: i32, clear: bool) -> vec4<f32> {
    let c = img[u32(clamp(j, 0, i32(ctl.vh) - 1)) * ctl.vw + u32(clamp(i, 0, i32(ctl.vw) - 1))];
    if (clear && (c >> 24u) < 0xfeu) { return vec4<f32>(rgb(c).rgb, f32(c >> 24u) / 255.0); }
    return rgb(c);
}

// Whether two pixels are the same thing for smoothing: both air, or both matter of near enough a colour that grain
// speckle and the light's gradients count as one.
fn same(a: vec4<f32>, b: vec4<f32>, bg: vec4<f32>) -> bool {
    let air_a = a.a < 0.99 || all(abs(a.rgb - bg.rgb) < vec3<f32>(0.002));
    let air_b = b.a < 0.99 || all(abs(b.rgb - bg.rgb) < vec3<f32>(0.002));
    if (air_a != air_b) { return false; }
    return air_a || dot(abs(a.rgb - b.rgb), vec3<f32>(1.0)) < SAME;
}
const SAME: f32 = 0.3;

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

// Fog for the flats behind: the background a little bluer.
const FOG = vec3<f32>(0.075, 0.09, 0.125);

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.fh - (pos.y - ctl.offy) / ctl.scale;
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    if (x < 0.0 || y < 0.0 || x >= f32(ctl.vw) || y >= ctl.fh) { return select(rgb(look[0]), vec4<f32>(0.0), clear); }
    if (ctl.nflat <= 1u) {
        if (ctl.aa != 0u) { return smoothed(x, y, clear); }
        let px = min(u32(x), ctl.vw - 1u); let py = min(u32(y), ctl.vh - 1u);
        let c = img[py * ctl.vw + px];
        // With `clear`, alpha under 0xfe is the air's, the colour already premultiplied by it (view.wgsl, airview.wgsl).
        if (clear && (c >> 24u) < 0xfeu) { return vec4<f32>(rgb(c).rgb, f32(c >> 24u) / 255.0); }
        return rgb(c);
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
