// The live view's picture: the image `view.wgsl` drew, fitted to the screen, one world pixel a crisp square.
struct Ctl {
    vw: u32, vh: u32, vx0: i32, vy0: i32,
    bk: f32, bx: f32, by: f32, bvx: f32,
    bvy: f32, br: f32, sw: f32, sh: f32,
    scale: f32, offx: f32, offy: f32, wpx: f32,
    wpy: f32, vref: f32, thr: f32, nramp: u32,
    nmat: u32, gmask: u32, mode: u32, _pad: u32,
}
@group(0) @binding(0) var<storage, read> ctl: Ctl;
@group(0) @binding(1) var<storage, read> img: array<u32>;
@group(0) @binding(2) var<storage, read> look: array<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn rgb(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = f32(ctl.vh) - (pos.y - ctl.offy) / ctl.scale;
    if (x < 0.0 || y < 0.0 || x >= f32(ctl.vw) || y >= f32(ctl.vh)) { return rgb(look[0]); }
    let px = min(u32(x), ctl.vw - 1u); let py = min(u32(y), ctl.vh - 1u);
    return rgb(img[py * ctl.vw + px]);
}
