//! The shape tools on the live solver (pixel-game-4#245, ADR 0106): a drawn mask of any Draw-list row, packed from its
//! centre to its edge and at a temperature, dropped as grains at rest or hung as held ground. Glue only: the plan is
//! `jp_sim::shape`, the grains go in through `Live::place_shape`, the held pixels through the sim and `strike::ground`.

use crate::GpuView;
use jp_materials::{Family, MaterialId};
use jp_sim::Command;
use jp_sim::shape::{self, Gradient, Mask, Spec};
use wasm_bindgen::prelude::*;

fn num(v: f32) -> String {
    if v.is_finite() { format!("{v:.2}") } else { "null".to_string() }
}

fn opt(v: Option<f32>) -> String {
    v.map_or("null".to_string(), num)
}

fn text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[wasm_bindgen]
impl GpuView {
    /// What the shape panel needs for `material`, as JSON: its family, whether it packs and between which densities
    /// kg/m3 (loose, dense), why not where it does not, whether it hangs and why not, and what dropping it makes.
    pub fn shape_info(&self, material: u16) -> String {
        let Some(m) = self.sim.table.get(MaterialId(material)) else { return "null".to_string() };
        let family = match m.family {
            Family::Solid => "solid",
            Family::Liquid => "liquid",
            Family::Granular => "granular",
        };
        let packs = shape::compacts(m);
        let why = shape::no_compaction_because(m).map_or("null".to_string(), |s| text(&s));
        let (hangs, hang_why, drop) = match m.family {
            Family::Granular => (true, "null".to_string(), "grains at rest that fall"),
            // A solid keeps its current behaviour (pixel-game-4#52 not reopened): held is fixed ground, dropped a body.
            Family::Solid => (true, "null".to_string(), "one rigid body, as the body tool draws it"),
            Family::Liquid => (false, text(&format!("{} is a liquid: nothing holds it up", m.name)), "liquid at rest that falls"),
        };
        format!(
            "{{\"family\":\"{family}\",\"packs\":{packs},\"rho\":{},\"dense\":{},\"why\":{why},\"hangs\":{hangs},\"hang_why\":{hang_why},\"drop\":{}}}",
            num(m.density_kg_m3),
            num(if packs { m.dense_density_kg_m3 } else { m.density_kg_m3 }),
            text(drop),
        )
    }

    /// Spawns `material` over the `w` by `h` world pixels from (x0, y0), y up, rows from the bottom, where `mask` is
    /// non-zero: packed to `c_centre` at the distance-transform peak and `c_edge` at the edge (shares 0 to 1 of the
    /// row's loose-to-dense range), at `t_centre` and `t_edge` C (NaN for the spawn temperature), hung as held
    /// ground or dropped. Returns a JSON report: what it made, the particles and pixels, the mass kg against the
    /// density integral's, the densities and temperatures it used after clamping.
    #[allow(clippy::too_many_arguments)]
    pub fn shape(
        &mut self,
        material: u16,
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
        mask: &[u8],
        c_centre: f32,
        c_edge: f32,
        t_centre: f32,
        t_edge: f32,
        hang: bool,
    ) -> String {
        let id = MaterialId(material);
        let Some(row) = self.sim.table.get(id).cloned() else { return "{\"made\":\"nothing\",\"why\":\"no such row\"}".to_string() };
        let mask = Mask::from_bytes(x0, y0, w, h, mask);
        let temp = !(t_centre.is_nan() && t_edge.is_nan());
        let t = |v: f32, o: f32| if v.is_nan() { o } else { v };
        let spec = Spec { compact: Gradient::new(c_centre, c_edge), temp_c: temp.then(|| Gradient::new(t(t_centre, t_edge), t(t_edge, t_centre))) };
        let (x1, y1) = (x0 + w, y0 + h);
        let report = |made: &str, n: usize, px: usize, p: Option<&shape::Plan>| {
            let (kg, want, rc, re, tc, te) =
                p.map_or((0.0, 0.0, f32::NAN, f32::NAN, None, None), |p| (p.mass_kg, p.target_kg, p.rho_centre, p.rho_edge, p.temp_centre_c, p.temp_edge_c));
            format!(
                "{{\"made\":\"{made}\",\"particles\":{n},\"pixels\":{px},\"kg\":{kg:.6},\"want_kg\":{want:.6},\"rho_centre\":{},\"rho_edge\":{},\"t_centre\":{},\"t_edge\":{}}}",
                num(rc),
                num(re),
                opt(tc),
                opt(te)
            )
        };
        match (row.family, hang) {
            (Family::Solid, true) => {
                let open = shape::open(&self.sim.world, &mask).count();
                self.sim.edit(&Command::Shape { material: id, mask: Box::new(mask), spec, hang: false });
                self.ground(x0, y0, x1, y1);
                report("ground", 0, open, None)
            }
            (Family::Solid, false) => {
                let px = mask.count();
                let made = self.sim.add_shape(id, x0, y0, w, h, &mask.inside).is_some();
                report(if made { "body" } else { "nothing" }, 0, px, None)
            }
            (Family::Liquid, true) => "{\"made\":\"nothing\",\"why\":\"a liquid does not hang\"}".to_string(),
            (Family::Granular, true) => {
                // Held without a temperature it is the row's own, written down: released later through the pour, a
                // NaN would take whatever the temperature bar says by then.
                let spec = Spec { temp_c: spec.temp_c.or(Some(Gradient::flat(row.temperature_c))), ..spec };
                let Some(plan) = self.sim.hang(id, &mask, &spec) else { return report("nothing", 0, 0, None) };
                self.ground(x0, y0, x1, y1);
                self.hold.on = true;
                report("held", plan.grains.len(), plan.per_px.iter().filter(|&&n| n > 0).count(), Some(&plan))
            }
            (_, false) => {
                let open = shape::open(&self.sim.world, &mask);
                let range = (self.sim.settings.heat.tool_min_c, self.sim.settings.heat.tool_max_c);
                let plan = shape::plan(&row, &open, &spec, self.sim.settings.pixel_size_m, range);
                let grains: Vec<[f32; 4]> = plan.grains.iter().map(|g| [g.x_m, g.y_m, g.dilation, g.temp_c.unwrap_or(f32::NAN)]).collect();
                let n = self.live.place_shape(&grains, material) as usize;
                // Grains on ground or off the grid are not placed: the report says so rather than claim their mass.
                let r = report("grains", n, open.count(), Some(&plan));
                format!("{},\"refused\":{}}}", &r[..r.len() - 1], grains.len() - n)
            }
        }
    }
}
