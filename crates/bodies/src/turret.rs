//! A placed gun (pixel-game-4#243, ADR 0104): a gun on a stand, put down in the world by a start or by the player, the
//! second kind of host after the tank (vehicle.rs). Two bodies of this crate: the stand, standing on whatever is under
//! it, and the gun on a revolute joint to it with a position motor for elevation, laid by the same law as the tank's
//! (`Lay`). It is not driven: no tracks, no stations, no throttle. A round's momentum goes back into the gun and through
//! the joint into the stand, which is a fixed body, anchored where it was placed: the ground takes the recoil.
//!
//! The plane is a slice through the stand, `depth_m` deep, so the slice carries `share = s / depth` of it, as the
//! tank's carries s / (2 b) of the tank: mass, inertia and recoil all take that share, here and nowhere else.
//!
//! The whole of it is a game choice: the size of a pintle-mounted machine gun at the game's own scale, taken to a world
//! scale by the laws the weapons go by (jp-play guns.rs `at_scale`): lengths k, masses k^3, the slew rate by Froude's
//! clock, 1 / sqrt(k). At x10 it is a 7.5 m gun on a 4.6 m stand; no real weapon is meant.

use crate::vehicle::{Drawing, Lay, Vehicle, groups};
use crate::{Bodies, MassProps};
use jp_base::dmath::{DEG, tan};
use jp_materials::{Settings, Table};
use rapier2d::prelude::*;

/// The turret at the game's own scale (x1). ESTIMATES and game choices, labelled each.
#[derive(Clone, Copy, Debug)]
pub struct TurretSpec {
    /// What the vehicle list calls it: "Turret", or "Range" for the test range's mount (data/mounts.toml).
    pub kind: &'static str,
    /// The world scale the drawing and masses are taken to; 1 is the game's own.
    pub k: f32,
    /// ESTIMATE: a steel pedestal with its base plate, as a pintle mount for a general-purpose machine gun, kg.
    pub stand_kg: f64,
    /// ESTIMATE: the gun with its cradle and the first belt, kg (a GPMG alone is 11 to 13 kg).
    pub gun_kg: f64,
    /// Game choice: the stand's depth across the plane, m; the slice is s / depth of it.
    pub depth_m: f64,
    /// Game choice: trunnion to muzzle, m.
    pub barrel_m: f32,
    /// Game choice: elevation limits, rad. Past the vertical the gun swings over the top to lay on the side behind, so
    /// one stand covers both sides of the box.
    pub elev_min: f32,
    pub elev_max: f32,
    /// ESTIMATE: how fast the powered mount lays, rad/s (about 90 degrees a second at the game's scale).
    pub elev_rate: f32,
}

pub const TURRET: TurretSpec = TurretSpec {
    kind: "Turret",
    k: 1.0,
    stand_kg: 40.0,
    gun_kg: 15.0,
    depth_m: 0.3,
    barrel_m: 0.75,
    elev_min: -10.0 * std::f32::consts::PI / 180.0,
    elev_max: 170.0 * std::f32::consts::PI / 180.0,
    elev_rate: 90.0 * std::f32::consts::PI / 180.0,
};

impl TurretSpec {
    /// The same stand with other lay limits, degrees, and another kind's name: the test range's mount, whose limits are
    /// a row of data/mounts.toml (the game turret's are not changed; checks that fire steeper than it lays use this).
    pub fn limited(&self, kind: &'static str, min_deg: f32, max_deg: f32) -> TurretSpec {
        TurretSpec { kind, elev_min: min_deg * DEG, elev_max: max_deg * DEG, ..*self }
    }

    /// The turret at world scale `k`: lengths k, masses k^3, the slew rate 1 / sqrt(k); the limits are angles, kept.
    pub fn at_scale(&self, k: f32) -> TurretSpec {
        let (l, m) = (f64::from(k), f64::from(k).powi(3));
        TurretSpec {
            k: self.k * k,
            stand_kg: self.stand_kg * m,
            gun_kg: self.gun_kg * m,
            depth_m: self.depth_m * l,
            barrel_m: self.barrel_m * k,
            elev_rate: self.elev_rate / k.sqrt(),
            ..*self
        }
    }
}

// The drawing at x1, metres, in the stand's frame: x across, y up from the ground under it. A base plate, a column and
// the cradle's yoke at its top; the trunnion in the yoke.
const BASE: [f32; 4] = [-0.30, 0.0, 0.30, 0.06];
const COLUMN: [f32; 4] = [-0.05, 0.06, 0.05, 0.40];
const YOKE: [f32; 4] = [-0.09, 0.40, 0.09, 0.50];
const TRUNNION_Y: f32 = 0.46;
// The gun in its own frame, x along the bore from the trunnion: the receiver round the trunnion, the barrel ahead.
const RECEIVER: [f32; 4] = [-0.12, -0.04, 0.18, 0.04];
const TUBE_R: f32 = 0.015;

fn inside(r: [f32; 4], k: f32, x: f32, y: f32) -> bool {
    x >= r[0] * k && x < r[2] * k && y >= r[1] * k && y < r[3] * k
}

impl Bodies {
    /// Adds a turret of `spec` with the middle of its base on the ground at (x_m, ground_y_m), its gun level along +x
    /// or -x by `facing`. Returns the host's id, shared with the vehicles (`vehicles`, `aim`, `muzzle`, `recoil_ns`).
    pub fn add_turret(&mut self, table: &Table, settings: &Settings, spec: TurretSpec, x_m: f32, ground_y_m: f32, facing: f32) -> Option<u32> {
        let s = settings.pixel_size_m;
        let steel = table.id("steel")?.0;
        let dark = table.id("basalt").map_or(steel, |m| m.0);
        let k = spec.k;
        let share = f64::from(s) / spec.depth_m;
        let f = if facing < 0.0 { -1.0f32 } else { 1.0 };
        let vid = self.vehicles.iter().map(|v| v.id + 1).max().unwrap_or(0);
        let g = groups(vid);
        let origin = [x_m, ground_y_m];

        // The stand: dark base and column, the yoke steel.
        let stand_at = |x: f32, y: f32| -> u16 {
            if inside(YOKE, k, x, y) {
                steel
            } else if inside(BASE, k, x, y) || inside(COLUMN, k, x, y) {
                dark
            } else {
                0
            }
        };
        let stand_d = Drawing { x0: BASE[0] * k, y0: 0.0, x1: BASE[2] * k, y1: YOKE[3] * k, at: &stand_at };
        let stand_kg = spec.stand_kg * share;
        let (c, j) = stand_d.moments();
        let stand_mass = MassProps { mass_kg: stand_kg, com_m: c, inertia_kg_m2: stand_kg * j };
        let block = |r: [f32; 4]| {
            let (hx, hy) = ((r[2] - r[0]) * k / 2.0, (r[3] - r[1]) * k / 2.0);
            ColliderBuilder::cuboid(hx, hy)
                .translation(Vector::new(r[0] * k + hx, r[1] * k + hy))
                .friction(tan(31.0 * DEG))
                .restitution(0.0)
                .collision_groups(g)
        };
        let (stand, stand_h) = self.add_part(&stand_d, s, stand_mass, vec![block(BASE), block(COLUMN), block(YOKE)], origin);
        // Bolted to the ground where it was put (Robin, 6 Nov: the turret is fixed to the ground): a fixed body, so the
        // recoil goes through the joint into the world and the stand neither slides, tips nor sinks. Its mask is still
        // stamped into the grid by pose like any body's, and the gun on its motor is the only part that moves.
        if let Some(b) = self.world.bodies.get_mut(stand_h) {
            b.set_body_type(RigidBodyType::Fixed, true);
        }

        // The gun, drawn facing +x and mirrored for -x, its mass over its drawing.
        let tube_r = (TUBE_R * k).max(s / 2.0);
        let barrel = spec.barrel_m;
        let gun_at = |x: f32, y: f32| -> u16 {
            let xf = f * x;
            if inside(RECEIVER, k, xf, y) || ((0.0..barrel).contains(&xf) && y.abs() <= tube_r) { steel } else { 0 }
        };
        let (gx0, gx1) = if f > 0.0 { (RECEIVER[0] * k, barrel) } else { (-barrel, -RECEIVER[0] * k) };
        let gy0 = RECEIVER[1] * k;
        let gun_d = Drawing { x0: gx0, y0: gy0, x1: gx1, y1: -gy0, at: &gun_at };
        let gun_kg = spec.gun_kg * share;
        let (c, j) = gun_d.moments();
        let gun_mass = MassProps { mass_kg: gun_kg, com_m: c, inertia_kg_m2: gun_kg * j };
        let gun_shape = ColliderBuilder::capsule_from_endpoints(Vector::new(f * RECEIVER[2] * k, 0.0), Vector::new(f * barrel, 0.0), tube_r)
            .friction(tan(31.0 * DEG))
            .collision_groups(g);
        let trunnion = [origin[0], origin[1] + TRUNNION_Y * k];
        let (gun, gun_h) = self.add_part(&gun_d, s, gun_mass, vec![gun_shape], trunnion);
        // Elevation motor: as the tank's, a 4 Hz loop well damped (ESTIMATE), about the trunnion.
        let wg = 2.0 * std::f64::consts::PI * 4.0;
        let i_gun = gun_mass.inertia_kg_m2 + gun_kg * (c[0] * c[0] + c[1] * c[1]);
        let (lo, hi) = ((spec.elev_min * f).min(spec.elev_max * f), (spec.elev_min * f).max(spec.elev_max * f));
        let joint = RevoluteJointBuilder::new()
            .local_anchor1(Vector::new(-BASE[0] * k, TRUNNION_Y * k))
            .local_anchor2(Vector::new(-gx0, -gy0))
            .limits([lo, hi])
            .motor_model(MotorModel::ForceBased)
            .motor_position(0.0, (i_gun * wg * wg) as f32, (2.0 * 0.9 * i_gun * wg) as f32)
            .contacts_enabled(false);
        let gun_joint = self.world.insert_impulse_joint(stand_h, gun_h, joint);
        self.vehicles.push(Vehicle {
            id: vid,
            kind: spec.kind,
            spec: None,
            lay: Lay {
                elev_min: spec.elev_min,
                elev_max: spec.elev_max,
                elev_rate: spec.elev_rate,
                trunnion: [-gx0, -gy0],
                barrel_m: barrel,
                target: None,
                wanted: 0.0,
            },
            facing: f,
            share,
            weight_n: (spec.stand_kg + spec.gun_kg) * share * f64::from(settings.gravity_m_s2),
            hull: stand,
            stations: Vec::new(),
            gun: Some(gun),
            throttle: 0.0,
            elevate: 0.0,
            elevation: 0.0,
            gun_joint: Some(gun_joint),
            rock_n: 0.0,
            loose_n: Vec::new(),
            belt_m_s: 0.0,
            cap_n: 0.0,
            loose_t_n: 0.0,
        });
        Some(vid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Table, Settings) {
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m) = (0.15, 0.15);
        (table, settings)
    }

    /// Both parts weigh exactly the slice's share of the turret, in rapier as in the mask's record.
    #[test]
    fn a_turret_carries_exactly_the_slices_mass() {
        let (table, settings) = world();
        let mut b = Bodies::default();
        let spec = TURRET.at_scale(10.0);
        let v = b.add_turret(&table, &settings, spec, 10.0, 3.0, -1.0).unwrap();
        b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
        let share = b.vehicles().iter().find(|x| x.id == v).unwrap().share;
        assert!((share - 0.15 / 3.0).abs() < 1e-7);
        let mut sum = 0.0;
        for body in &b.bodies {
            let rb = b.world.bodies.get(body.handle).unwrap();
            assert!((f64::from(rb.mass()) - body.mass.mass_kg).abs() < 1e-6 * body.mass.mass_kg, "part {}", body.id);
            sum += body.mass.mass_kg;
        }
        assert!((sum - (spec.stand_kg + spec.gun_kg) * share).abs() < 1e-6 * sum, "slice {sum} kg");
    }

    /// Laid on a point, the ordered elevation slews to it no faster than the mount's rate, stops at a limit when the
    /// point is out of reach, and the gun's bore follows (no gravity, so only the motor moves it).
    #[test]
    fn a_turret_lays_on_a_point_at_its_rate_within_its_limits() {
        let (table, mut settings) = world();
        settings.gravity_m_s2 = 0.0;
        let mut b = Bodies::default();
        let spec = TURRET.at_scale(10.0);
        let v = b.add_turret(&table, &settings, spec, 10.0, 3.0, 1.0).unwrap();
        let w = jp_world::World::default();
        let dt = 1.0 / 60.0;
        let trunnion = [10.0, 3.0 + TRUNNION_Y * 10.0];
        // Up and to the left, 135 degrees: past the vertical, the gun swings over the top.
        b.aim(v, Some([trunnion[0] - 10.0, trunnion[1] + 10.0]));
        let mut last = 0.0f32;
        for _ in 0..480 {
            b.step(&w, &table, &settings, dt);
            let e = b.vehicles()[0].elevation;
            assert!((e - last).abs() <= spec.elev_rate * dt * 1.0001, "slewed {} in a tick", e - last);
            last = e;
        }
        assert!((last - 135f32.to_radians()).abs() < 1e-3, "laid {}", last.to_degrees());
        let (_, dir, _) = b.muzzle(v).unwrap();
        assert!((dir[1].atan2(dir[0]) - 135f32.to_radians()).abs() < 0.02, "bore {}", dir[1].atan2(dir[0]).to_degrees());
        // Straight down is out of reach: the nearer limit, -10 degrees.
        b.aim(v, Some([trunnion[0] + 0.5, trunnion[1] - 20.0]));
        for _ in 0..480 {
            b.step(&w, &table, &settings, dt);
        }
        assert!((b.vehicles()[0].elevation - spec.elev_min).abs() < 1e-4);
        // Laying by rate drops the point.
        b.steer(v, 0.0, 1.0);
        assert!(b.vehicles()[0].lay.target.is_none());
    }

    /// The test range's mount lays past the game turret's floor: straight down, -90 degrees, is reached and held.
    #[test]
    fn the_range_mount_lays_steeper_than_the_game_turret() {
        let (table, mut settings) = world();
        settings.gravity_m_s2 = 0.0;
        let mut b = Bodies::default();
        let spec = TURRET.limited("Range", -90.0, 170.0).at_scale(10.0);
        let v = b.add_turret(&table, &settings, spec, 10.0, 3.0, 1.0).unwrap();
        assert_eq!(b.vehicles()[0].kind, "Range");
        let w = jp_world::World::default();
        let trunnion = [10.0, 3.0 + TRUNNION_Y * 10.0];
        b.aim(v, Some([trunnion[0] + 0.01, trunnion[1] - 20.0]));
        for _ in 0..600 {
            b.step(&w, &table, &settings, 1.0 / 60.0);
        }
        let (_, dir, _) = b.muzzle(v).unwrap();
        assert!((dir[1].atan2(dir[0]) + 90f32.to_radians()).abs() < 0.03, "bore {}", dir[1].atan2(dir[0]).to_degrees());
    }

    /// Fired with gravity on, the stand does not move: a fixed body, whatever the recoil.
    #[test]
    fn the_stand_stays_where_it_was_placed_under_recoil() {
        let (table, settings) = world();
        let mut b = Bodies::default();
        let v = b.add_turret(&table, &settings, TURRET.at_scale(10.0), 10.0, 3.0, 1.0).unwrap();
        let stand = b.vehicles()[0].hull;
        let h = b.bodies.iter().find(|x| x.id == stand).unwrap().handle;
        let w = jp_world::World::default();
        let at = b.world.bodies.get(h).unwrap().translation();
        for i in 0..240 {
            if i % 20 == 0 {
                b.recoil_ns(v, [-5.0e4, 2.0e4]);
            }
            b.step(&w, &table, &settings, 1.0 / 60.0);
        }
        let rb = b.world.bodies.get(h).unwrap();
        assert!(rb.is_fixed());
        assert_eq!(rb.translation(), at);
        assert_eq!(rb.rotation().angle(), 0.0);
    }
}
