//! The GPU view's colours, made by `jp_render`'s own functions so the GPU draws what `jp_render::render` draws
//! (ADR 0032): each liquid by depth and its drops (ADR 0037), each grain by its seed (ADR 0038), the background, and
//! the fixed pixels over the view.

use jp_materials::{Family, MaterialId};
use jp_render::View;
use jp_sim::Sim;

/// `view` of `sim` as the GPU view takes it, with colours for every liquid in the table by its id, slot 0 water's
/// (the solver's reference liquid); settled grains count with the terrain, as they are drawn the same way.
pub fn gpu_look(sim: &Sim, view: View) -> jp_gpu::Look {
    let t = &sim.table;
    let s = sim.settings.pixel_size_m;
    let water = t.id("water").map_or(0, |m| m.0);
    let liquid = |id: usize| t.get(MaterialId(if id == 0 { water } else { id as u16 })).filter(|m| m.family == Family::Liquid);
    // A column is at most the view's height deep.
    let ids = 0..=t.len();
    let ramps = ids.clone().map(|id| liquid(id).map_or_else(Vec::new, |m| (0..view.h).map(|d| jp_render::liquid_rgb(m, d, s)).collect())).collect();
    let spray = ids.clone().map(|id| liquid(id).map_or(jp_render::BACKGROUND, jp_render::spray_rgb)).collect();
    let grain = |id: usize| t.get(MaterialId(id as u16)).filter(|m| m.family == Family::Granular);
    let grains = ids.map(|id| grain(id).map_or_else(Vec::new, |m| (0..=255).map(|k| jp_render::pixel_rgb(m, k)).collect())).collect();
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
        ramps,
        spray,
        grains,
        background: jp_render::BACKGROUND,
        terrain,
        flats: 1,
        flat_h: view.h,
        flat_stride: 0,
        flat_scale: 1.0,
        flat_level: [0.0; 2],
    }
}

/// The fixed ground of `sim` over world pixels x0..x1, y0..y1, rows from the bottom, in the colours `gpu_look` gives
/// it: what `jp_gpu::Live::set_ground` takes after an edit.
pub fn ground_colours(sim: &Sim, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Option<[u8; 3]>> {
    let t = &sim.table;
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = sim.world.pixel(x, y);
            out.push(t.get(p.material).filter(|m| m.family == Family::Solid).map(|m| jp_render::pixel_rgb(m, p.seed)));
        }
    }
    out
}
