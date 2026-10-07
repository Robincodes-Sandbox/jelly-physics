//! The GPU view's colours, made by `jp_render`'s own functions so the GPU draws what `jp_render::render` draws
//! (ADR 0032): the one liquid by depth, its drops, the background, and the fixed pixels over the view.

use jp_materials::{Family, MaterialId};
use jp_render::View;
use jp_sim::Sim;

/// `view` of `sim` as the GPU view takes it. The liquid is the first particle's, else water; settled grains count
/// with the terrain, as they are drawn the same way.
pub fn gpu_look(sim: &Sim, view: View) -> jp_gpu::Look {
    let t = &sim.table;
    let s = sim.settings.pixel_size_m;
    let liquid = sim.world.particles.material.first().map(|&m| MaterialId(m)).or_else(|| t.id("water"));
    let m = liquid.and_then(|id| t.get(id)).filter(|m| m.family == Family::Liquid);
    // A column is at most the view's height deep.
    let ramp = m.map_or_else(Vec::new, |m| (0..view.h).map(|d| jp_render::liquid_rgb(m, d, s)).collect());
    let mut terrain = Vec::with_capacity(view.w * view.h);
    for y in 0..view.h as i32 {
        for x in 0..view.w as i32 {
            let p = sim.world.pixel(view.x0 + x, view.y0 + y);
            let fixed = t.get(p.material).filter(|m| m.family != Family::Liquid);
            terrain.push(fixed.map(|m| jp_render::pixel_rgb(m, p.seed)));
        }
    }
    jp_gpu::Look {
        x0: view.x0,
        y0: view.y0,
        w: view.w,
        h: view.h,
        threshold: jp_render::SURFACE_THRESHOLD,
        ramp,
        spray: m.map_or(jp_render::BACKGROUND, jp_render::spray_rgb),
        background: jp_render::BACKGROUND,
        terrain,
    }
}
