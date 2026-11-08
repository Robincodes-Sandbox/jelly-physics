//! Machines in the viewer (pixel-game-4#272, ADR 0113): a machine of data/machines.toml put down and driven through
//! its intent (jp-bodies `Intent`, the seam a CPU driver fills too), and its state for the page and the checks. A
//! machine is a host as the tank is, so `vehicles`, `remove_vehicle` and the control selector take it unchanged.

use crate::GpuView;
use jp_bodies::Intent;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    /// The machine kinds data/machines.toml has, as a JSON array of names.
    pub fn machine_kinds(&self) -> String {
        let names: Vec<String> = jp_play::machines::kinds().iter().map(|k| format!("\"{k}\"")).collect();
        format!("[{}]", names.join(","))
    }

    /// A machine of `kind` with the middle of its wheels at world pixel x, standing on the ground surface at pixel row
    /// y, facing +x for a positive `facing`. Returns its id, or -1 with no such kind or if it did not fit.
    pub fn machine(&mut self, kind: &str, x: f32, y: f32, facing: f32) -> i32 {
        let s = self.sim.settings.pixel_size_m;
        let f = if facing < 0.0 { -1.0 } else { 1.0 };
        // Drawn at x10 (ADR 0107), as the tank: below it the machine goes by the toy factor.
        let b = jp_play::toy_factor(jp_play::world_scale_of(self.sim.settings.play_pixel_m));
        let Ok(spec) = jp_play::machines::machine(kind) else { return -1 };
        let sim = &mut self.sim;
        sim.bodies.add_machine(&sim.table, &sim.settings, &spec.at_scale(b), x * s, y * s, f).map_or(-1, |id| id as i32)
    }

    /// Host `id`'s intent, held until the next: throttle -1 to 1 (a speed demand, reverse below 0), the arm's rate
    /// -1 to 1, and an angle to lay the arm to, degrees from its drawn pose (not a number: none, the rate moves it).
    pub fn command(&mut self, id: u32, throttle: f32, lay: f32, lay_to_deg: f32) {
        let finite = |q: f32| if q.is_finite() { q } else { 0.0 };
        let lay_to = lay_to_deg.is_finite().then(|| lay_to_deg.to_radians());
        let held = self.sim.bodies.machine(id).map(|m| m.intent).unwrap_or_default();
        self.sim.bodies.command(id, Intent { throttle: finite(throttle), lay: finite(lay), lay_to, ..held });
    }

    /// Host `id`'s bucket order, held until the next (pixel-game-4#301): the tilt's rate -1 to 1 (positive crowds
    /// back) and an angle to tilt it to, degrees from its drawn pose (not a number: none, the rate moves it). The
    /// throttle and the arm's order stand.
    pub fn tilt(&mut self, id: u32, rate: f32, to_deg: f32) {
        let Some(held) = self.sim.bodies.machine(id).map(|m| m.intent) else { return };
        let tilt = if rate.is_finite() { rate } else { 0.0 };
        let tilt_to = to_deg.is_finite().then(|| to_deg.to_radians());
        self.sim.bodies.command(id, Intent { tilt, tilt_to, ..held });
    }

    /// The machines in the world as JSON, for the page and the checks: id, the intent, the drive's pull, N, each
    /// wheel's turn on the chassis, rad/s, each weld's load, N, how many welds and how many broken, and the arm's
    /// ordered and actual angles, degrees (null without an arm), the body ids of the parts whose welds broke, and the
    /// wheels' grip on loose ground last tick, N (ADR 0114); the bucket's tilt as the arm's, and the boom's and the
    /// bucket's servo torques, N m the slice's (pixel-game-4#301); and
    /// the bucket's frame, [x, y, cos, sin, w, h, its pixels]: its mask's corner, world px, and its box, px.
    pub fn machines(&self) -> String {
        let num = |q: f32| if q.is_finite() { q } else { 0.0 };
        let list = |v: &[f32], d: usize| v.iter().map(|q| format!("{:.d$}", num(*q))).collect::<Vec<_>>().join(",");
        let rows: Vec<String> = self
            .sim
            .bodies
            .vehicles()
            .iter()
            .filter_map(|v| {
                let m = self.sim.bodies.machine(v.id)?;
                let arm = m.arm.map_or("null".into(), |(o, a)| format!("[{:.3},{:.3}]", num(o).to_degrees(), num(a).to_degrees()));
                let tilt = m.tilt.map_or("null".into(), |(o, a)| format!("[{:.3},{:.3}]", num(o).to_degrees(), num(a).to_degrees()));
                // The tilted part's frame for the checks: its mask's corner, world px, its turn, and its box, px, and
                // how many of the box's pixels are its own.
                let s = self.sim.settings.pixel_size_m;
                let tool = m.tilted.and_then(|id| self.sim.bodies.get(id)).map_or("null".into(), |(bd, p)| {
                    format!("[{:.2},{:.2},{:.4},{:.4},{},{},{}]", num(p.x_m / s), num(p.y_m / s), num(p.cos), num(p.sin), bd.mask.w, bd.mask.h, bd.mask.pixels())
                });
                let lay_to = m.intent.lay_to.map_or("null".into(), |q| format!("{:.3}", num(q).to_degrees()));
                Some(format!(
                    "{{\"id\":{},\"kind\":\"{}\",\"throttle\":{:.3},\"lay\":{:.3},\"lay_to\":{lay_to},\"pull_n\":{:.0},\"wheels\":[{}],\"weld_n\":[{}],\"welds\":{},\"broken\":{},\"arm\":{arm},\"freed\":[{}],\"grip_n\":{:.0},\"tilt\":{tilt},\"arm_nm\":{:.0},\"tilt_nm\":{:.0},\"bucket\":{tool}}}",
                    v.id,
                    v.kind,
                    num(m.intent.throttle),
                    num(m.intent.lay),
                    num(m.pull_n),
                    list(&m.wheel_rad_s, 3),
                    list(&m.weld_n, 0),
                    m.welds,
                    m.broken,
                    m.freed.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
                    num(v.loose_t_n),
                    num(m.arm_nm),
                    num(m.tilt_nm)
                ))
            })
            .collect();
        format!("[{}]", rows.join(","))
    }
}
