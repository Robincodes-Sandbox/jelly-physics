//! Tests of rounds meeting bodies (hits.rs): the mock shell and the setups here, the tests by subject in the files
//! beside it: `meeting` (momentum to the tank met, the host spared, blasts, a foot on the ground), `penetration` (the
//! bore law against Lanz-Odermatt, plates, glances, the laser), `damage` (pixels struck out, a round's mass left),
//! `chip` (a round stopping in a one pixel chip by the ground, pixel-game-4#295) and `figure` (a character's puppet
//! knocked once by a pistol round, pixel-game-4#314).

use super::*;
use crate::impact::{CD_SOLID, GROUND_AREA, poncelet_depth_m, poncelet_speed};
use crate::{Cell, Flown, Play, Props, guns};
use jp_bodies::{Bodies, Launch, MBT, Mask, TURRET};
use jp_materials::{Settings, Table};

/// Open air, nothing in the matter, the bodies reached as the GPU shell reaches them (crates/webgpu/src/strike.rs).
struct Open {
    table: Table,
    bodies: Bodies,
    s: f32,
    /// Basalt ground below this world row, pixels; 0 for none.
    ground_px: i32,
    /// With the settings, bores strike pixels out of the bodies (pixel-game-4#259); without, bodies take no damage.
    damage: Option<Settings>,
}

impl Matter for Open {
    fn table(&self) -> &Table {
        &self.table
    }
    fn body_hit(&self, x: f32, y: f32) -> Option<jp_bodies::Hit> {
        self.bodies.hit_at(x * self.s, y * self.s, self.s, |x, y| crate::matter_at(self, x / self.s, y / self.s))
    }
    fn body_impulse(&mut self, id: u32, (x, y): (f32, f32), p_ns: [f32; 2]) -> bool {
        self.bodies.impulse_at(id, [x * self.s, y * self.s], p_ns).is_some()
    }
    fn body_share(&self, id: u32) -> f32 {
        self.bodies.share_of(id)
    }
    fn body_driven(&self, id: u32) -> bool {
        self.bodies.get(id).is_some_and(|(b, _)| b.driven())
    }
    fn body_state(&self, id: u32) -> Option<(jp_bodies::MassProps, jp_bodies::Pose)> {
        self.bodies.get(id).map(|(b, p)| (b.mass, p))
    }
    fn body_mask(&self, id: u32) -> Option<&jp_bodies::Mask> {
        self.bodies.get(id).map(|(b, _)| &b.mask)
    }
    fn body_lodge(&mut self, id: u32, (x, y): (f32, f32), units: u64) -> Option<u32> {
        let settings = self.damage.as_ref()?;
        self.bodies.lodge(&self.table, settings, id, [x * self.s, y * self.s], units).ok()
    }
    fn body_take(&mut self, id: u32) -> Option<(jp_bodies::Mask, jp_bodies::Pose)> {
        self.bodies.take(id)
    }
    fn body_min_px(&self) -> u32 {
        self.damage.as_ref().map_or(0, |s| s.hold.body_min_px)
    }
    fn body_damage(&mut self, id: u32, at: &[[f32; 2]]) -> Option<jp_bodies::Damage> {
        let settings = self.damage.as_ref()?;
        let points: Vec<[f32; 2]> = at.iter().map(|q| [q[0] * self.s, q[1] * self.s]).collect();
        self.bodies.damage(&self.table, settings, id, &points).ok()
    }
    fn size(&self) -> (i32, i32) {
        (600, 100)
    }
    fn pixel_m(&self) -> f32 {
        self.s
    }
    fn gravity_m_s2(&self) -> f32 {
        0.0
    }
    fn at(&self, _: i32, y: i32) -> Cell {
        if y < self.ground_px {
            Cell { kind: Kind::Ground, material: self.table.id("basalt").map_or(1, |m| m.0) }
        } else {
            Cell { kind: Kind::Empty, material: 0 }
        }
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
    fn room(&self) -> bool {
        true
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        false
    }
}

/// Two MBTs facing each other 40 m apart at x10, no gravity and nothing under them, after one settling step.
fn duel() -> (Open, Settings, Play, u32, u32, usize) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.15, 0.15, 0.0);
    let mut play = Play::new(7).unwrap();
    play.at_scale(10.0).unwrap();
    let row = guns::index(&play.guns, "rifle").unwrap();
    // On the bore line, so the round is sure to meet the other tank: the spread is not what is tested.
    play.guns[row].spread_rad = 0.0;
    let mut bodies = Bodies::default();
    let a = bodies.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    let b = bodies.add_tank(&table, &settings, MBT, 60.0, 3.0, -1.0).unwrap();
    bodies.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
    (Open { table, bodies, s: settings.pixel_size_m, ground_px: 0, damage: None }, settings, play, a, b, row)
}

fn parts(b: &Bodies, host: u32) -> Vec<u32> {
    let v = b.vehicles().iter().find(|v| v.id == host).unwrap();
    std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun).collect()
}

fn host_p(b: &Bodies, host: u32) -> [f64; 2] {
    let ids = parts(b, host);
    b.iter()
        .filter(|(x, _)| ids.contains(&x.id))
        .fold([0.0; 2], |p, (x, pose)| [p[0] + x.mass.mass_kg * f64::from(pose.vx_m_s), p[1] + x.mass.mass_kg * f64::from(pose.vy_m_s)])
}

/// A steel plate `w_px` pixels thick (full: a placed body is drawn at its material's density), standing free at 3 m
/// in open air at 1.5 cm pixels, and the main gun's round flying at it from 1 m along +x.
fn plate(w_px: i32) -> (Open, Round, u32) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.015, 0.015, 0.0);
    let steel = table.id("steel").unwrap();
    let mut bodies = Bodies::default();
    let id = bodies.add(&table, &settings, Mask::filled(w_px, 60, steel, |_, _| 0), 3.0, 0.3, Launch::default()).unwrap();
    bodies.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
    let s = settings.pixel_size_m;
    let mut play = Play::new(7).unwrap();
    play.at_scale(10.0).unwrap();
    let row = guns::index(&play.guns, "rifle").unwrap();
    play.guns[row].spread_rad = 0.0;
    play.fire(row, 1.0 / s, 0.75 / s, 0.0);
    let mut r = play.flight.rounds[0].clone();
    r.v = [r.v[0].hypot(r.v[1]), 0.0];
    (Open { table, bodies, s, ground_px: 0, damage: None }, r, id)
}

fn body_p(b: &Bodies, id: u32) -> [f64; 2] {
    let (x, pose) = b.iter().find(|(x, _)| x.id == id).unwrap();
    [x.mass.mass_kg * f64::from(pose.vx_m_s), x.mass.mass_kg * f64::from(pose.vy_m_s)]
}

mod chip;
mod damage;
mod figure;
mod meeting;
mod penetration;
