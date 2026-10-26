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

// Fog for the flats behind: the background a little bluer.
const FOG = vec3<f32>(0.075, 0.09, 0.125);

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.fh - (pos.y - ctl.offy) / ctl.scale;
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    if (x < 0.0 || y < 0.0 || x >= f32(ctl.vw) || y >= ctl.fh) { return select(rgb(look[0]), vec4<f32>(0.0), clear); }
    if (ctl.nflat <= 1u) {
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
