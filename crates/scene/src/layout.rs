//! Layouts (pixel-game-4#224): a world laid out in metres from data (`data/layouts/`), fitted to the sandbox and
//! rasterised to the fills a shell applies. Every pixel a layout lays is held ground (`Sim::hold`), but for each
//! platform's anchor spans, which are roots: the ground rests on the sandbox's floor and walls, a platform on its
//! anchors, and what a cut leaves joined to neither falls (`Sim::detach`).

use crate::scenes::{SANDBOX_W, WALL, sandbox_density};
use jp_materials::{Family, MaterialId, Table};
use jp_sim::{Command, PixelRect, Sim};
use serde::Deserialize;

/// A GAME CHOICE (pixel-game-4#224): every edge a layout lays is on a whole cell of the GPU's terrain, which breaks two
/// by two (`jp_gpu` `Live::cell_px`); a platform starting on an odd row kept a skin a pixel thick under every crater.
const CELL_PX: f32 = 2.0;

/// The layouts by name.
pub const LAYOUTS: [(&str, &str); 1] = [("platforms", include_str!("../../../data/layouts/platforms.toml"))];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    #[allow(dead_code)]
    title: String,
    width_m: f32,
    height_m: f32,
    #[serde(default)]
    ground: Vec<Ground>,
    #[serde(default)]
    platform: Vec<Platform>,
}

/// A run of ground from the floor up, its layers bottom to top as [material, thickness m].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ground {
    x_m: [f32; 2],
    layers: Vec<(String, f32)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Platform {
    #[allow(dead_code)]
    name: String,
    x_m: [f32; 2],
    y_m: f32,
    layers: Vec<(String, f32)>,
    #[serde(default)]
    anchors_m: Vec<[f32; 2]>,
    #[serde(default)]
    dip: Option<Dip>,
}

/// A hollow `depth_m` deep in a platform's top over `x_m`, filled with `fill` at rest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dip {
    x_m: [f32; 2],
    depth_m: f32,
    fill: Option<String>,
}

/// A layout in world pixels: solid fills, the parts of them that are held, and loose matter placed at rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub solid: Vec<(MaterialId, PixelRect)>,
    pub held: Vec<PixelRect>,
    pub loose: Vec<(MaterialId, PixelRect)>,
    /// World pixels a layout metre: 1 / 0.15 m at the working scale's fit.
    pub px_per_m: f32,
}

/// `name` fitted to the sandbox at `pixel_size_m`.
pub fn lay(name: &str, table: &Table, pixel_size_m: f32) -> Result<Laid, String> {
    let src = LAYOUTS.iter().find(|(n, _)| *n == name).ok_or(format!("no layout {name}"))?.1;
    let l: Layout = toml::from_str(src).map_err(|e| format!("layout {name}: {e}"))?;
    let d = sandbox_density(pixel_size_m);
    let k = (SANDBOX_W * d) as f32 / l.width_m;
    let o = WALL * d;
    if !(l.width_m > 0.0 && l.height_m * k <= (crate::scenes::SANDBOX_H * d) as f32 + 0.5) {
        return Err(format!("layout {name}: {} by {} m does not fit the sandbox", l.width_m, l.height_m));
    }
    // Whole cells at the sandbox's density 1, so a layout at density d is the one at 1 scaled d times.
    let snap = CELL_PX * d as f32;
    let px = |m: f32| ((m * k / snap).round() * snap) as i32 + o;
    let id = |n: &str, fam: Option<Family>| {
        table.id(n).filter(|m| fam.is_none_or(|f| table.family(*m) == Some(f))).ok_or(format!("layout {name}: no material {n} here"))
    };
    let mut out = Laid { px_per_m: k, ..Laid::default() };
    let stack = |x: [f32; 2], y0: f32, layers: &[(String, f32)], out: &mut Laid| -> Result<PixelRect, String> {
        let (x0, x1) = (px(x[0]), px(x[1]));
        let mut y = y0;
        for (m, t) in layers {
            let rect = PixelRect { x0, y0: px(y), x1, y1: px(y + t) };
            out.solid.push((id(m, Some(Family::Solid))?, rect));
            y += t;
        }
        Ok(PixelRect { x0, y0: px(y0), x1, y1: px(y) })
    };
    for g in &l.ground {
        let all = stack(g.x_m, 0.0, &g.layers, &mut out)?;
        out.held.push(all);
    }
    for p in &l.platform {
        let all = stack(p.x_m, p.y_m, &p.layers, &mut out)?;
        if let Some(dip) = &p.dip {
            let top_m = p.y_m + p.layers.iter().map(|l| l.1).sum::<f32>();
            let hollow = PixelRect { x0: px(dip.x_m[0]), y0: px(top_m - dip.depth_m), x1: px(dip.x_m[1]), y1: all.y1 };
            out.solid = out.solid.drain(..).flat_map(|(m, r)| minus(r, hollow).into_iter().map(move |r| (m, r))).collect();
            if let Some(f) = &dip.fill {
                out.loose.push((id(f, None)?, hollow));
            }
        }
        // Held but for the anchors' columns.
        let mut x = all.x0;
        let mut anchors: Vec<(i32, i32)> = p.anchors_m.iter().map(|a| (px(a[0]).max(all.x0), px(a[1]).min(all.x1))).collect();
        anchors.sort_unstable();
        for (a0, a1) in anchors.into_iter().chain([(all.x1, all.x1)]) {
            if a0 > x {
                out.held.push(PixelRect { x0: x, x1: a0, ..all });
            }
            x = x.max(a1);
        }
    }
    out.solid.retain(|(_, r)| r.x1 > r.x0 && r.y1 > r.y0);
    Ok(out)
}

/// `a` less `b`, as up to four rectangles.
fn minus(a: PixelRect, b: PixelRect) -> Vec<PixelRect> {
    let (x0, x1, y0, y1) = (b.x0.max(a.x0), b.x1.min(a.x1), b.y0.max(a.y0), b.y1.min(a.y1));
    if x0 >= x1 || y0 >= y1 {
        return vec![a];
    }
    [PixelRect { y1: y0, ..a }, PixelRect { y0: y1, ..a }, PixelRect { x1: x0, y0, y1, ..a }, PixelRect { x0: x1, y0, y1, ..a }]
        .into_iter()
        .filter(|r| r.x1 > r.x0 && r.y1 > r.y0)
        .collect()
}

/// Lays the solid ground into `sim`, marked laid (`FLAG_LAID`, for the look), and marks what is held; the loose matter is the caller's to place, as its solver
/// takes it. Returns the rectangles of ground laid.
pub fn apply(sim: &mut Sim, laid: &Laid) -> Vec<PixelRect> {
    for &(material, rect) in &laid.solid {
        sim.edit(&Command::Fill { material, rect });
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let mut p = sim.world.pixel(x, y);
                p.flags |= jp_world::FLAG_LAID;
                sim.world.set_pixel(x, y, p);
            }
        }
    }
    for &r in &laid.held {
        sim.hold(r);
    }
    laid.solid.iter().map(|(_, r)| *r).collect()
}
