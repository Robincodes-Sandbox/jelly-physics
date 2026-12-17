// The live view's control block (live.rs `Ctl`), shared by view.wgsl and airview.wgsl.
// The view: vw by vh world pixels from (vx0, vy0); the brush at (bx, by) m moving at (bvx, bvy), radius br m, weight
// bk per tick; the screen mapping; the box's size in pixels; the speed cap; the surface threshold; the ramps' length;
// the material slots; the grains, a bit per material id (`gmask` ids 0 to 31, `gmask_hi` 32 to 63); what the picture shows, 1 for temperature (ADR 0048); the
// flats (ADR 0050, `live/flats.rs`): a flat's height, how many, the rows from one to the next, the tools' flat, and
// each one's scale, shift, rise and fog on the screen; `full` 1 turns the picture's skip of hidden pixels off; the 3D look's camera (`flats.rs`);
// `prov` 1 has the 3D look write what it drew where (ADR 0059, prov.wgsl); `clear` 1 writes the air with alpha 0 for a
// page's backdrop behind the canvas, smoke and steam over it premultiplied (`look.rs` `set_clear_air`); `hdr` the picture's
// tonemap, 0 off, 1 ACES, 2 AgX, with emission written beside the picture while it is on (`emit.wgsl`, pixel-game-4#195).
struct GelatinLook {
    flow: vec4<f32>,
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
    runner_x: u32,
    lap: vec4<f32>,
    gelatin: array<GelatinLook, 4>,
    inspection: vec4<u32>,
    history: vec4<u32>,
}
