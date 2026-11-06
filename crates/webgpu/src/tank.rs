//! Driven machines in the viewer (pixel-game-4#223, #234): a main battle tank put down, driven, and listed for the
//! control selector. The tank is jp-bodies' (crates/bodies/src/vehicle.rs); on rock it grips through rapier's
//! contacts, on loose ground through the matter's push (crates/scene/src/bodies.rs).

use crate::GpuView;
use jp_sim::MBT;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    /// A main battle tank with the middle of its tracks at world pixel x, standing on the ground surface at pixel
    /// row y (the top of the ground under it), facing +x for a positive `facing`. Returns its id, or -1 if it did
    /// not fit.
    pub fn tank(&mut self, x: f32, y: f32, facing: f32) -> i32 {
        let s = self.sim.settings.pixel_size_m;
        let sim = &mut self.sim;
        let f = if facing < 0.0 { -1.0 } else { 1.0 };
        sim.bodies.add_tank(&sim.table, &sim.settings, MBT, x * s, y * s, f).map_or(-1, |id| id as i32)
    }

    /// The driver's commands for vehicle `id`, each -1 to 1 and held: throttle (a speed demand, reverse below 0)
    /// and the gun's elevation rate.
    pub fn drive(&mut self, id: u32, throttle: f32, elevate: f32) {
        self.sim.bodies.steer(id, throttle, elevate);
    }

    /// Fires vehicle `id`'s gun: the world scale's round of the rifle row (at x10 the 120 mm APFSDS, docs/plans/scale.md)
    /// flown from the muzzle along the barrel by the game, as any gun's; the hull's slice takes the round's momentum
    /// back through the gun. Returns that momentum, N s, or 0 with no gun.
    pub fn tank_fire(&mut self, id: u32) -> f32 {
        let s = self.sim.settings.pixel_size_m;
        let Some((at, dir, _)) = self.sim.bodies.muzzle(id) else { return 0.0 };
        let Some(row) = self.play.guns.iter().position(|g| g.name == "rifle") else { return 0.0 };
        let j = self.play.fire(row, at[0] / s, at[1] / s, dir[1].atan2(dir[0]));
        self.sim.bodies.recoil(id, dir, j);
        j
    }

    /// Removes vehicle `id` and all its parts.
    pub fn remove_vehicle(&mut self, id: u32) {
        self.sim.bodies.remove_vehicle(id);
    }

    /// The vehicles in the world as JSON, for the control selector: id, kind, the hull's centre in world pixels,
    /// speed m/s, throttle, gun elevation in degrees, and the load on rock and on loose ground, N.
    pub fn vehicles(&self) -> String {
        let s = self.sim.settings.pixel_size_m;
        let rows: Vec<String> = self
            .sim
            .bodies
            .vehicles()
            .iter()
            .filter_map(|v| {
                let (b, p) = self.sim.bodies.get(v.hull)?;
                let (cx, cy) = (b.mask.w as f32 * 0.5 * s, b.mask.h as f32 * 0.5 * s);
                let (x, y) = (p.x_m + cx * p.cos - cy * p.sin, p.y_m + cx * p.sin + cy * p.cos);
                let loose: f32 = v.loose_n.iter().map(|l| l.1).sum();
                Some(format!(
                    "{{\"id\":{},\"kind\":\"{}\",\"x\":{:.1},\"y\":{:.1},\"speed\":{:.2},\"throttle\":{:.2},\"elevation\":{:.1},\"rock_n\":{:.0},\"loose_n\":{:.0}}}",
                    v.id,
                    v.kind,
                    x / s,
                    y / s,
                    p.vx_m_s.hypot(p.vy_m_s),
                    v.throttle,
                    v.elevation.to_degrees(),
                    v.rock_n,
                    loose
                ))
            })
            .collect();
        format!("[{}]", rows.join(","))
    }
}
