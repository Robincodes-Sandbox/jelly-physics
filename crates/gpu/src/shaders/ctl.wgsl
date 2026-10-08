// The live view's control block (live.rs `Ctl`), shared by view.wgsl and airview.wgsl.
// The view: vw by vh world pixels from (vx0, vy0); the brush at (bx, by) m moving at (bvx, bvy), radius br m, weight
// bk per tick; the screen mapping; the box's size in pixels; the speed cap; the surface threshold; the ramps' length;
// the material slots; the grains, a bit per material id; what the picture shows, 1 for temperature (ADR 0048).
struct Ctl {
    vw: u32, vh: u32, vx0: i32, vy0: i32,
    bk: f32, bx: f32, by: f32, bvx: f32,
    bvy: f32, br: f32, sw: f32, sh: f32,
    scale: f32, offx: f32, offy: f32, wpx: f32,
    wpy: f32, vref: f32, thr: f32, nramp: u32,
    nmat: u32, gmask: u32, mode: u32, _pad: u32,
}
