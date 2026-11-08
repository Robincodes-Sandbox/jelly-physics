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
        self.sim.bodies.command(id, Intent { throttle: finite(throttle), lay: finite(lay), lay_to });
    }

    /// The machines in the world as JSON, for the page and the checks: id, the intent, the drive's pull, N, each
    /// wheel's turn on the chassis, rad/s, each weld's load, N, how many welds and how many broken, and the arm's
    /// ordered and actual angles, degrees (null without an arm), the body ids of the parts whose welds broke, and the
    /// wheels' grip on loose ground last tick, N (ADR 0114).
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
                let lay_to = m.intent.lay_to.map_or("null".into(), |q| format!("{:.3}", num(q).to_degrees()));
                Some(format!(
                    "{{\"id\":{},\"kind\":\"{}\",\"throttle\":{:.3},\"lay\":{:.3},\"lay_to\":{lay_to},\"pull_n\":{:.0},\"wheels\":[{}],\"weld_n\":[{}],\"welds\":{},\"broken\":{},\"arm\":{arm},\"freed\":[{}],\"grip_n\":{:.0}}}",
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
                    num(v.loose_t_n)
                ))
            })
            .collect();
        format!("[{}]", rows.join(","))
    }
}
