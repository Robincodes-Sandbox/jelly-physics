//! Hosts in the viewer (pixel-game-4#223, #234, #243): a main battle tank put down and driven, a gun placed on its
//! stand, each laid on a point and fired from its own gun station, and listed for the control selector. The tank is
//! jp-bodies' (crates/bodies/src/vehicle.rs), the placed gun turret.rs; on rock they grip through rapier's contacts,
//! on loose ground through the matter's push (crates/scene/src/bodies.rs). What each carries is data/mounts.toml; the
//! page's mounts (public/viewer/mount.js) keep their reloads and take their commands from a controller.

use crate::GpuView;
use jp_play::{Kind, Matter};
use jp_sim::{MBT, TURRET};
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
        // Drawn at x10 (ADR 0107): below it the tank goes by the toy factor, the same pixels as at x10.
        let b = jp_play::toy_factor(jp_play::world_scale_of(sim.settings.play_pixel_m));
        sim.bodies.add_tank(&sim.table, &sim.settings, MBT.at_scale(b), x * s, y * s, f).map_or(-1, |id| id as i32)
    }

    /// The driver's commands for vehicle `id`, each -1 to 1 and held: throttle (a speed demand, reverse below 0)
    /// and the gun's elevation rate.
    pub fn drive(&mut self, id: u32, throttle: f32, elevate: f32) {
        self.sim.bodies.steer(id, throttle, elevate);
    }

    /// A placed gun on its stand at world pixel column x, facing +x for a positive `facing`, standing on the first
    /// ground or grains at or below row y (or the top of the ground it is buried in). Returns its id, or -1 with
    /// nothing under it or nothing to stand on.
    pub fn turret(&mut self, x: f32, y: f32, facing: f32) -> i32 {
        self.place_turret(x, y, facing, None)
    }

    /// The test range's mount (data/mounts.toml `range`: the turret's stand with the row's own lay limits), put down as
    /// `turret` is. For checks that fire steeper than the game turret lays; the game never places one.
    pub fn range_mount(&mut self, x: f32, y: f32, facing: f32) -> i32 {
        let Some(h) = self.play.hosts.iter().find(|h| h.kind == "range") else { return -1 };
        let (lo, hi) = (h.elev_min_deg.unwrap_or(-10.0), h.elev_max_deg.unwrap_or(170.0));
        self.place_turret(x, y, facing, Some((lo, hi)))
    }

    fn place_turret(&mut self, x: f32, y: f32, facing: f32, limits: Option<(f32, f32)>) -> i32 {
        let s = self.sim.settings.pixel_size_m;
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let (world, _) = self.world();
        let (w, h) = world.size();
        let (xi, mut yi) = (x.floor() as i32, (y.floor() as i32).clamp(0, h.max(1) - 1));
        if xi < 0 || xi >= w {
            return -1;
        }
        let solid = |y: i32| matches!(world.at(xi, y).kind, Kind::Ground | Kind::Grains);
        if solid(yi) {
            while yi + 1 < h && solid(yi + 1) {
                yi += 1;
            }
            yi += 1;
        } else {
            while yi > 0 && !solid(yi - 1) {
                yi -= 1;
            }
            if yi == 0 {
                return -1;
            }
        }
        let sim = &mut self.sim;
        let f = if facing < 0.0 { -1.0 } else { 1.0 };
        sim.bodies
            .add_turret(&sim.table, &sim.settings, limits.map_or(TURRET, |(lo, hi)| TURRET.limited("Range", lo, hi)).at_scale(k), x * s, yi as f32 * s, f)
            .map_or(-1, |id| id as i32)
    }

    /// Lays host `id`'s gun on world pixel (x, y) at its slew rate within its limits, held until changed; a NaN
    /// coordinate drops the point and leaves the gun to the rate `drive` sets.
    pub fn aim_at(&mut self, id: u32, x: f32, y: f32) {
        let s = self.sim.settings.pixel_size_m;
        let t = (x.is_finite() && y.is_finite()).then_some([x * s, y * s]);
        self.sim.bodies.aim(id, t);
    }

    /// Fires gun row `row` (data/guns.toml, at this world's scale) from host `id`'s muzzle along its bore at `power`
    /// (pixel-game-4#266: a share of the muzzle speed, 0.1 to 1; not a number, 1): the game flies the shot as any
    /// gun's, and the host's gun takes back the momentum it carried (jp-play mounts.rs). Returns the shot's Σ m s,
    /// N s, or 0 with no muzzle or no such row.
    pub fn vehicle_fire(&mut self, id: u32, row: u32, power: f32) -> f32 {
        let s = self.sim.settings.pixel_size_m;
        let j = self.play.host_fire(&mut self.sim.bodies, s, id, row as usize, power);
        if j > 0.0 {
            self.game.fired(id, &self.play.flight);
        }
        j
    }

    /// What host `id` carries (data/mounts.toml), as JSON for its mount: see jp-play `mounts::json`.
    pub fn loadout(&self, id: u32) -> String {
        let Some(v) = self.sim.bodies.vehicles().iter().find(|v| v.id == id) else { return "[]".into() };
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        jp_play::mounts::json(&self.play.hosts, &self.play.guns, v.kind, k)
    }

    /// What host kind `kind` carries (data/mounts.toml), as `loadout`'s JSON: a figure's hand, which is no vehicle.
    pub fn loadout_of(&self, kind: &str) -> String {
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        jp_play::mounts::json(&self.play.hosts, &self.play.guns, kind, k)
    }

    /// Removes vehicle `id` and all its parts.
    pub fn remove_vehicle(&mut self, id: u32) {
        self.sim.bodies.remove_vehicle(id);
    }

    /// The hosts in the world as JSON, for the control selector and the mounts: id, kind, the hull's centre in world
    /// pixels, speed m/s, throttle, gun elevation in degrees, the load on rock and on loose ground, N; the facing, the
    /// muzzle in world pixels and the bore's angle from +x in degrees, the elevation the aim point asks for and the
    /// limits, degrees, the aim point in world pixels or null, and the hull's velocity, m/s; the middle of a tank's
    /// footprint (ADR 0119) in world pixels, or null, and the world's pixel, m.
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
                let (m, d, _) = self.sim.bodies.muzzle(v.id).unwrap_or(([x, y], [v.facing, 0.0], [0.0; 2]));
                let t = v.lay.target.map_or("null".into(), |t| format!("[{:.1},{:.1}]", t[0] / s, t[1] / s));
                let foot = self.sim.bodies.footprint_at(v.id).map_or("null".into(), |f| format!("[{:.2},{:.3}]", f[0] / s, f[1] / s));
                Some(format!(
                    "{{\"id\":{},\"kind\":\"{}\",\"x\":{:.1},\"y\":{:.1},\"speed\":{:.2},\"throttle\":{:.2},\"elevation\":{:.2},\"rock_n\":{:.0},\"loose_n\":{:.0},\"facing\":{},\"muzzle\":[{:.2},{:.2}],\"bore\":{:.3},\"wanted\":{:.2},\"limits\":[{:.1},{:.1}],\"target\":{t},\"hull_vx\":{:.4},\"hull_vy\":{:.4},\"foot\":{foot},\"pixel_m\":{s}}}",
                    v.id,
                    v.kind,
                    x / s,
                    y / s,
                    p.vx_m_s.hypot(p.vy_m_s),
                    v.throttle,
                    v.elevation.to_degrees(),
                    v.rock_n,
                    loose,
                    v.facing,
                    m[0] / s,
                    m[1] / s,
                    d[1].atan2(d[0]).to_degrees(),
                    v.lay.wanted.to_degrees(),
                    v.lay.elev_min.to_degrees(),
                    v.lay.elev_max.to_degrees(),
                    p.vx_m_s,
                    p.vy_m_s
                ))
            })
            .collect();
        format!("[{}]", rows.join(","))
    }
}
