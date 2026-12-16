//! The GPU view's colours, made by `jp_render`'s own functions so the GPU draws what `jp_render::render` draws
//! (ADR 0032): each liquid by depth and its drops (ADR 0037), each grain by its seed (ADR 0038), the background, and
//! the fixed pixels over the view.

use jp_materials::{Family, Material, MaterialId};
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
    let slopes = ids.clone().map(|id| t.get(MaterialId(id as u16)).map_or(0.0, slope)).collect();
    let grains = ids.map(|id| grain(id).map_or_else(Vec::new, |m| (0..=255).map(|k| jp_render::pixel_rgb(m, k)).collect())).collect();
    let mut silhouettes = Vec::with_capacity(view.w * view.h);
    let mut terrain = Vec::with_capacity(view.w * view.h);
    for y in 0..view.h as i32 {
        for x in 0..view.w as i32 {
            let p = sim.world.pixel(view.x0 + x, view.y0 + y);
            let fixed = t.get(p.material).filter(|m| m.family != Family::Liquid);
            silhouettes.push(is_silhouette(p.flags));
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
        extinction: (0..=t.len()).map(|id| liquid(id).map_or(0., |m| m.absorption_per_m)).collect(),
        pieces: (0..=t.len()).map(|id| liquid(id).and_then(|m| t.id(m.carries.as_deref()?)).map_or(0, |id| u32::from(id.0))).collect(),
        density: crate::scenes::sandbox_density_at(s, sim.settings.play_pixel_m) as u32,
        spray,
        grains,
        slopes,
        background: jp_render::BACKGROUND,
        terrain,
        silhouettes,
        flats: 1,
        flat_h: view.h,
        flat_stride: 0,
        flat_scale: 1.0,
        flat_level: [0.0; 2],
    }
}

/// The view may continue a foreground layer over placed structures.
pub fn is_silhouette(flags: u8) -> bool {
    flags & (jp_world::FLAG_VESSEL | jp_world::FLAG_LAID) != 0
}

/// A liquid this viscous or less settles level in the 3D look between the flats (ADR 0050): water, oil, crude, honey
/// level within seconds at the box's scale. Above it, lava and tar stand as ground.
const LEVELS_PA_S: f32 = 10.0;
/// A viscous liquid's slope in the 3D look, rows a pixel, per decade of viscosity over `LEVELS_PA_S`: a look constant
/// (Robin, 2026-10-09: "water settles level; lava, tar and gravel stay undulating"), so lava at 300 Pa s stands at
/// about 0.22 and tar at 1e5 Pa s at 0.6, under any grain's repose.
const SLOPE_PER_DECADE: f32 = 0.15;

/// How steep `m`'s surface stands in the 3D look between flats: a grain's angle of repose; a liquid's 0, or a gentle
/// slope when it is too viscous to level; 0 for anything else.
fn slope(m: &Material) -> f32 {
    match m.family {
        Family::Granular => m.friction_angle_deg.to_radians().tan(),
        Family::Liquid if m.viscosity_pa_s > LEVELS_PA_S => (SLOPE_PER_DECADE * (m.viscosity_pa_s / LEVELS_PA_S).log10()).min(0.7),
        _ => 0.0,
    }
}

/// The fixed ground of `sim` over world pixels x0..x1, y0..y1, rows from the bottom, in the colours `gpu_look` gives
/// it, laid ground with its edges (`edged`): what `jp_gpu::Live::set_ground` takes after an edit.
pub fn ground_colours(sim: &Sim, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Option<[u8; 3]>> {
    let t = &sim.table;
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = sim.world.pixel(x, y);
            // A hung shape's grains (ADR 0106) are anchored ground of a loose row, drawn as the row.
            out.push(
                t.get(p.material)
                    .filter(|m| m.family == Family::Solid || p.flags & jp_world::FLAG_ANCHORED != 0)
                    .map(|m| edged(sim, x, y, p.flags, jp_render::pixel_rgb(m, p.seed))),
            );
        }
    }
    out
}

/// Laid ground's look (pixel-game-4#224), look constants and a game choice, per pixel as ADR 0015 draws: a platform's
/// faces that the sun from above does not light, under and beside, a darker rim, so its edge reads over any backdrop;
/// the rows over its underside darker, the thickness in shade; its top row a shade lighter; and its anchor spans a
/// shade darker, so a player can see what it hangs from. The sun (ADR 0076) shades over these.
const RIM: f32 = 0.62;
const UNDER: [f32; 2] = [0.78, 0.9];
const LIP: f32 = 1.12;
const ANCHOR: f32 = 0.9;
/// How far from a face the look reaches: a cut changes the colours this far round it.
pub const EDGE_REACH_PX: i32 = 1 + UNDER.len() as i32;

fn edged(sim: &Sim, x: i32, y: i32, flags: u8, rgb: [u8; 3]) -> [u8; 3] {
    if flags & jp_world::FLAG_LAID == 0 {
        return rgb;
    }
    let open = |dx: i32, dy: i32| sim.table.family(sim.world.material_at(x + dx, y + dy)) != Some(Family::Solid);
    let mut k = if flags & jp_world::FLAG_HELD == 0 { ANCHOR } else { 1.0 };
    if open(0, -1) || open(-1, 0) || open(1, 0) {
        k *= RIM;
    } else if let Some(u) = (0..UNDER.len()).find(|&i| open(0, -2 - i as i32)) {
        k *= UNDER[u];
    } else if open(0, 1) {
        k *= LIP;
    }
    rgb.map(|v| (f32::from(v) * k).round().min(255.0) as u8)
}
