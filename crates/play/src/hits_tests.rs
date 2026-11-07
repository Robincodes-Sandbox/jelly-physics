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
    fn body_lodge(&mut self, id: u32, (x, y): (f32, f32), units: u64) -> Option<u32> {
        let settings = self.damage.as_ref()?;
        self.bodies.lodge(&self.table, settings, id, [x * self.s, y * self.s], units).ok()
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

/// The main gun's round fired from one tank at the other: leaving its own muzzle it gives its own tank nothing, and
/// where it meets the other, that tank's parts change their momentum by the slice's share of exactly what the round
/// lost (its m v in less its m v out), to 1e-3; the round is stopped or turned there, not flown through.
#[test]
fn a_round_gives_the_tank_it_meets_what_it_lost_and_its_own_nothing() {
    let (mut m, settings, mut play, a, b, row) = duel();
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    assert!(play.host_fire(&mut m.bodies, m.s, a, row) > 0.0);
    let share = m.bodies.vehicles().iter().find(|v| v.id == b).unwrap().share;
    let mut hits = 0;
    let (mut own, mut theirs, mut lost) = ([0.0f64; 2], [0.0f64; 2], [0.0f64; 2]);
    for _ in 0..10 {
        let before: Vec<(i64, [f32; 2], f32)> = play.flight.rounds.iter().map(|r| (r.id, r.v, r.mass_kg)).collect();
        let (pa, pb) = (host_p(&m.bodies, a), host_p(&m.bodies, b));
        let flown = play.fly(&mut m, dt);
        let (qa, qb) = (host_p(&m.bodies, a), host_p(&m.bodies, b));
        for k in 0..2 {
            own[k] += qa[k] - pa[k];
            theirs[k] += qb[k] - pb[k];
        }
        for f in &flown {
            let Flown::Round { id, strike, .. } = f else { continue };
            if strike.p_lost == [0.0; 2] {
                continue;
            }
            let (_, v, kg) = before.iter().find(|r| r.0 == *id).unwrap();
            let d = [f64::from(kg * (v[0] - strike.end[2])), f64::from(kg * (v[1] - strike.end[3]))];
            assert!((d[0] - f64::from(strike.p_lost[0])).hypot(d[1] - f64::from(strike.p_lost[1])) <= 1e-4 * d[0].hypot(d[1]));
            lost = [lost[0] + d[0], lost[1] + d[1]];
            hits += 1;
        }
        m.bodies.step(&w, &m.table, &settings, dt);
    }
    assert_eq!(hits, 1, "the round met the other tank once");
    assert!(play.flight.rounds.is_empty(), "the main gun's round went through a whole MBT slice");
    assert_eq!(own, [0.0; 2], "the firing tank was struck by its own round");
    let mag = lost[0].hypot(lost[1]) * share;
    assert!(mag > 0.0);
    for k in 0..2 {
        let d = theirs[k] - share * lost[k];
        assert!(d.abs() <= 1e-3 * mag, "axis {k}: the tank took {} of {} N s", theirs[k], share * lost[k]);
    }
    println!("round lost {lost:?} N s, the slice {share:.5} of it: {theirs:?}");
}

/// A round carrying its host passes that host's bodies until it has once been clear of them: from inside its own
/// barrel outward it meets nothing, and the same round turned back at its own gun from outside meets it.
#[test]
fn a_round_spares_its_host_only_until_it_is_clear() {
    let (mut m, _, mut play, a, _, row) = duel();
    let mut draws = Draws::new(3);
    play.host_fire(&mut m.bodies, m.s, a, row);
    let r0 = play.flight.rounds[0].clone();
    assert_eq!(r0.host, Some(a));
    let speed = r0.v[0].hypot(r0.v[1]);
    let (dx, dy) = (r0.v[0] / speed, r0.v[1] / speed);
    let mine = parts(&m.bodies, a);
    // Out of the muzzle, from a pixel back inside the barrel, for 5 px: nothing met, and the host forgotten.
    let mut r = r0.clone();
    (r.x, r.y) = (r0.x - dx, r0.y - dy);
    assert!(m.body_hit(r.x, r.y).is_some_and(|h| mine.contains(&h.id)), "start inside the barrel");
    let dt = 5.0 * m.s / speed;
    assert!(meet(&mut m, &mut draws, &mut r, dt, &mut Strike::default()).is_none());
    assert_eq!(r.host, None);
    // Back at the muzzle from 5 px out, still carrying its host: it meets its own gun.
    let mut r = r0.clone();
    (r.x, r.y, r.v) = (r0.x + 5.0 * dx, r0.y + 5.0 * dy, [-r0.v[0], -r0.v[1]]);
    let met = meet(&mut m, &mut draws, &mut r, dt * 2.0, &mut Strike::default()).expect("its own gun is met");
    assert!(mine.contains(&met.body) && met.taken);
    // The same round with no host, from inside the barrel outward: it meets the barrel at once.
    let mut r = r0.clone();
    (r.x, r.y, r.host) = (r0.x - 2.0 * dx, r0.y - 2.0 * dy, None);
    assert!(meet(&mut m, &mut draws, &mut r, dt, &mut Strike::default()).is_some_and(|h| mine.contains(&h.body)));
}

/// A charge beside a tank, nothing else near: the tank's parts change their momentum by the slice's share of exactly
/// the push the rays that met it handed over (to 1e-3), which points away from the charge, is no more than the
/// products' momentum over the rays that met it, and is less from further off.
#[test]
fn a_blast_beside_a_tank_pushes_it_by_what_its_rays_hand_over() {
    let (mut m, _, _, a, b, _) = duel();
    let share = m.bodies.vehicles().iter().find(|v| v.id == a).unwrap().share;
    let (w_kg, air_j) = (1.0f32, 2.0e6f64);
    let p0 = (2.0 * f64::from(w_kg) * air_j).sqrt();
    let mut last = f64::INFINITY;
    for x_m in [14.0f32, 10.0, 6.0] {
        let at = (x_m / m.s, 4.5 / m.s);
        let (pa, pb) = (host_p(&m.bodies, a), host_p(&m.bodies, b));
        let mut out = crate::blast::Blast::default();
        crate::blast::push(&mut m, at, w_kg, air_j, &mut out);
        let (qa, qb) = (host_p(&m.bodies, a), host_p(&m.bodies, b));
        let given = [f64::from(out.body_ns[0]), f64::from(out.body_ns[1])];
        let mag = given[0].hypot(given[1]);
        assert!(out.body_rays > 0 && mag > 0.0, "no ray met the tank from {x_m} m");
        assert!(given[0] > 0.0, "the push points away from the charge");
        assert!(mag <= p0 * f64::from(out.body_rays) / crate::blast::RAYS as f64);
        for k in 0..2 {
            let d = qa[k] - pa[k] - share * given[k];
            assert!(d.abs() <= 1e-3 * share * mag, "axis {k}: {} against {}", qa[k] - pa[k], share * given[k]);
        }
        assert_eq!(qb, pb, "the far tank, behind the first, was pushed");
        assert!(mag < last, "the push grew with distance");
        last = mag;
        println!("charge at {x_m} m: {} rays, {mag:.2} N s to the tank, its slice {:.3}", out.body_rays, share * mag);
    }
}

/// Lanz-Odermatt's long-rod fit (longrods.ch/peneq.php, the equation image, read 7 Nov 2026), tungsten: `P / L = a /
/// tanh(b0 + b1 L/D) sqrt(rho_p / rho_t) exp(-s^2 / v^2)`, `s^2 = (c0 + c1 BHN) BHN / rho_p`, rho kg/m3, v km/s.
/// Fitted to 148 tests at 3.9 % standard deviation, for L/D from 4 and BHN 150 to 500.
const LO_A: f32 = 0.921;
const LO_B0: f32 = 0.283;
const LO_B1: f32 = 0.0656;
const LO_C0: f32 = 138.0;
const LO_C1: f32 = -0.10;
/// Sintered tungsten heavy alloy, kg/m3 (Lanz-Odermatt's own range for tungsten penetrators is 17 000 to 19 300).
const TUNGSTEN_KG_M3: f32 = 17_600.0;
/// Brinell hardness of rolled homogeneous armour, the middle of the fit's range.
const RHA_BHN: f32 = 300.0;
/// How far the bodies' law may stray from the fit: a rigid nose against an eroding rod (docs/plans/hits.md).
const LO_BAND: f32 = 0.35;

fn lanz_odermatt_m(l_m: f32, d_m: f32, v_m_s: f32, rho_t: f32) -> f32 {
    let s2 = (LO_C0 + LO_C1 * RHA_BHN) * RHA_BHN / TUNGSTEN_KG_M3;
    let v = v_m_s * 1e-3;
    l_m * LO_A / (LO_B0 + LO_B1 * l_m / d_m).tanh() * (TUNGSTEN_KG_M3 / rho_t).sqrt() * (-s2 / (v * v)).exp()
}

/// The law a round bores a body by, with steel's own row (its density and `target_resistance_pa`) and nothing fitted
/// for bodies, goes as deep into steel as Lanz-Odermatt's long-rod fit has tungsten rods go into armour, within the band.
#[test]
fn a_rod_bores_steel_as_deep_as_lanz_odermatt_within_the_band() {
    let table = Table::builtin().unwrap();
    let steel = Props::of(&table, table.id("steel").unwrap().0).unwrap();
    assert!(steel.target_resistance_pa > 0.0);
    let d_m = 0.025;
    let calibre = std::f32::consts::FRAC_PI_4 * d_m * d_m;
    for ld in [15.0f32, 25.0] {
        for v in [1400.0f32, 1600.0, 1800.0] {
            let mass = TUNGSTEN_KG_M3 * calibre * ld * d_m;
            let ours = poncelet_depth_m(v, mass, calibre * GROUND_AREA, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            let fit = lanz_odermatt_m(ld * d_m, d_m, v, steel.density_kg_m3);
            println!("L/D {ld} at {v} m/s: {:.0} mm against Lanz-Odermatt's {:.0} mm", ours * 1e3, fit * 1e3);
            assert!((ours / fit - 1.0).abs() <= LO_BAND, "L/D {ld} at {v} m/s: {ours} m against {fit} m");
        }
    }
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

/// The main gun's round over-matches a 6 cm plate: it leaves the far face along its line at the speed the law gives
/// for 6 cm of steel (to 1e-3), the plate takes exactly the momentum it lost (to 1e-3), and in an 18 cm plate it stops
/// at the law's closed-form depth (to a step), the plate taking all it had.
#[test]
fn the_main_gun_bores_a_plate_and_the_plate_takes_what_it_lost() {
    let steel = {
        let t = Table::builtin().unwrap();
        Props::of(&t, t.id("steel").unwrap().0).unwrap()
    };
    for (w_px, through) in [(4, true), (12, false)] {
        let (mut m, mut r, id) = plate(w_px);
        let (v0, kg) = (r.v[0], r.mass_kg);
        let area = std::f32::consts::FRAC_PI_4 * r.diameter_m * r.diameter_m * GROUND_AREA;
        let before = body_p(&m.bodies, id);
        let mut out = Strike::default();
        let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut out).expect("the plate is met");
        let after = body_p(&m.bodies, id);
        let took = [after[0] - before[0], after[1] - before[1]];
        let lost = [f64::from(kg * (v0 - r.v[0])), f64::from(kg * -r.v[1])];
        assert!(met.taken && met.body == id);
        for k in 0..2 {
            assert!((took[k] - lost[k]).abs() <= 1e-3 * lost[0].abs(), "axis {k}: the plate took {} of {} N s", took[k], lost[k]);
        }
        let thick = w_px as f32 * m.s;
        if through {
            let law = poncelet_speed(v0, thick, kg, area, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            assert!(!met.stopped && (met.bored_m - thick).abs() <= 1e-4, "bored {} m of {thick}", met.bored_m);
            assert!((r.v[0] / law - 1.0).abs() <= 1e-3 && r.v[1] == 0.0, "left at {:?} m/s, the law {law}", r.v);
            assert!(r.x >= (3.0 + thick) / m.s, "it left the plate at {} px", r.x);
        } else {
            let depth = poncelet_depth_m(v0, kg, area, steel.density_kg_m3, steel.target_resistance_pa, CD_SOLID);
            assert!(met.stopped && r.v == [0.0; 2]);
            assert!((met.bored_m - depth).abs() <= m.s / 2.0, "stopped after {} m, the law {depth}", met.bored_m);
        }
        println!("{} cm plate: in at {v0:.0} m/s, out at {:.0}, bored {:.3} m, took {:.1} N s", thick * 100.0, r.v[0], met.bored_m, took[0]);
    }
}

/// The same round meeting the plate's face at 5 degrees, under `GLANCE_DEG`, glances off it: nothing bored, the round
/// turned away, and the plate still takes what it lost.
#[test]
fn a_round_glances_off_steel_it_meets_under_the_glance_angle() {
    let (mut m, mut r, id) = plate(4);
    let speed = r.v[0];
    let a = 5.0f32.to_radians();
    // Down the plate's left face, from above it, closing on it at 5 degrees.
    (r.x, r.y, r.v) = (3.0 / m.s - 20.0 * a.tan() - 0.25, 1.1 / m.s, [speed * a.sin(), -speed * a.cos()]);
    let before = body_p(&m.bodies, id);
    let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut Strike::default()).expect("the face is met");
    let after = body_p(&m.bodies, id);
    assert!(!met.stopped && met.bored_m == 0.0, "{met:?}");
    assert!(r.v[0] < 0.0, "turned away from the face: {:?}", r.v);
    assert!((after[0] - before[0] - f64::from(met.p_ns[0])).abs() <= 1e-3 * f64::from(met.p_ns[0].abs()));
}

/// The laser held on the plate from 1 m off: every ray stops at its face, the plate's steel absorbing by its
/// emissivity and reflecting the rest, and the slab's share of the beam is all accounted for (to 1e-9).
#[test]
fn the_laser_stops_at_a_body_and_books_what_it_absorbs() {
    let (mut m, _, _) = plate(4);
    let mut play = Play::new(7).unwrap();
    let (power_w, d_m, dt) = (play.laser.row.power_w, play.laser.row.diameter_mm * 1e-3, 1.0 / 60.0);
    let from = (2.0 / m.s, 0.75 / m.s);
    let shot = play.laser.fire(&mut m, from, 0.0, power_w, d_m, None, 0.0, dt);
    let face = 3.0 / m.s;
    assert!(shot.rays.iter().all(|r| r[2] >= face && r[2] < face + 1.0), "rays stopped at {:?}", shot.rays);
    let g = play.laser.ledger;
    let e = f64::from(Props::of(&m.table, m.table.id("steel").unwrap().0).unwrap().emissivity);
    assert!((g.body_j - e * g.slab_j).abs() <= 1e-9 * g.slab_j && g.body_j > 0.0);
    assert!((g.body_j + g.reflected_j - g.slab_j).abs() <= 1e-9 * g.slab_j);
    println!("laser {power_w} W: the plate absorbed {:.1} J of the slab's {:.1} J this tick", g.body_j, g.slab_j);
}

/// pixel-game-4#261: Turret 1's basalt foot standing on the ground at x10 (tankfield), and the main gun's round
/// skimming the ground into it half a pixel up. The face it meets is the foot's side; the ground under the foot is no
/// face, so the normal there leans no way down: the round is stopped at the foot or turned back up, never down into
/// the ground.
#[test]
fn a_round_skimming_the_ground_into_a_foot_is_not_turned_into_the_ground() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.15, 0.15, 0.0);
    let s = settings.pixel_size_m;
    let ground_px = 20;
    let mut bodies = Bodies::default();
    bodies.add_turret(&table, &settings, TURRET.at_scale(10.0), 30.0, ground_px as f32 * s, 1.0).unwrap();
    bodies.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
    let mut m = Open { table, bodies, s, ground_px, damage: None };
    let basalt = m.table.id("basalt").unwrap().0;
    let mut play = Play::new(7).unwrap();
    play.at_scale(10.0).unwrap();
    let row = guns::index(&play.guns, "rifle").unwrap();
    play.guns[row].spread_rad = 0.0;
    let y = ground_px as f32 + 0.5;
    play.fire(row, 25.0 / s, y, 0.0);
    let mut r = play.flight.rounds[0].clone();
    (r.x, r.y, r.v) = (25.0 / s, y, [r.v[0].hypot(r.v[1]), 0.0]);
    let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut Strike::default()).expect("the foot is met");
    let hit = m.body_hit(met.at[0], met.at[1]).expect("met in a body pixel");
    assert_eq!(hit.material, basalt, "met the foot's basalt");
    assert!(hit.normal[1] >= 0.0 && hit.normal[0] < 0.0, "the foot's face normal leans into the ground: {:?}", hit.normal);
    assert!(r.v[1] >= 0.0, "turned down into the ground: {:?} m/s", r.v);
    println!("foot met at {:?}, normal {:?}, stopped {}, out {:?} m/s", met.at, hit.normal, met.stopped, r.v);
}

/// pixel-game-4#259: the main gun's round at x10 over-matching a 6 cm plate (4 pixels at 1.5 cm) strikes out exactly
/// the pixels its swept strip crossed, the plate's whole width over the rows its calibre covers, and nothing else; the
/// plate's larger half keeps its id; every unit of the plate and the round is in the plate, a debris body or the round
/// after (u64, the ledger's `KG_PER_UNIT`), the world taking none. An 18 cm plate the round stops in is holed only up
/// to where it rests, and the round's units stay there, in a body of its own in the last cell it holed
/// (pixel-game-4#262).
#[test]
fn a_bore_strikes_out_the_pixels_it_crossed_and_keeps_every_unit() {
    for (w_px, through) in [(4, true), (12, false)] {
        let (mut m, mut r, id) = plate(w_px);
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (m.s, m.s, 0.0);
        m.damage = Some(settings);
        // A quarter pixel off the rows' edges, so which rows the strip covers is not a rounding question.
        r.y += 0.25;
        let (y, half) = (r.y, r.diameter_m / 2.0 / m.s);
        let plate0 = m.bodies.get(id).unwrap();
        let (y0_px, units0) = (plate0.1.y_m / m.s, (plate0.0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64);
        let ids0: Vec<u32> = m.bodies.iter().map(|(b, _)| b.id).collect();
        let round0 = r.mass_units;
        let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut Strike::default()).expect("the plate is met");
        assert_eq!((met.body, met.stopped), (id, !through));
        let rows = ((y - half - y0_px).floor() as i32)..=((y + half - y0_px).floor() as i32);
        let units: u64 = m.bodies.iter().map(|(b, _)| b.mask.total_units().unwrap()).sum();
        assert_eq!(units + r.mass_units, units0 + round0, "units before against the plate's, debris's and round's after");
        assert_eq!((met.lodged, r.mass_units), if through { (0, round0) } else { (round0, 0) }, "what the round left");
        for (b, _) in m.bodies.iter() {
            assert_eq!(b.mass.mass_kg, b.mask.total_units().unwrap() as f64 * jp_bodies::KG_PER_UNIT, "body {}", b.id);
        }
        assert!(ids0.iter().all(|i| m.bodies.get(*i).is_some()), "the plate kept its id");
        if through {
            assert_eq!(
                met.holed,
                (w_px * (rows.end() - rows.start() + 1)) as usize,
                "{} rows of the strip, {} holed",
                rows.end() - rows.start() + 1,
                met.holed
            );
            // The plate below the hole keeps its id: its rows are the rows under the strip.
            assert_eq!(m.bodies.get(id).unwrap().0.mask.h, *rows.start());
        } else {
            // Blind: the bore's columns up to where it rests, under the plate's width.
            let cols = met.holed / (rows.end() - rows.start() + 1) as usize;
            assert!(met.holed % (rows.end() - rows.start() + 1) as usize == 0 && cols > 0 && cols < w_px as usize, "{} holed", met.holed);
            assert!((cols as f32 - met.bored_m / m.s).abs() <= 1.0, "{cols} columns holed, bored {} px", met.bored_m / m.s);
            // The round's own body, at rest in a cell the bore emptied: not inside the plate.
            let (lodged, at) = m.bodies.iter().find(|(b, _)| b.mask.total_units() == Some(round0) && !ids0.contains(&b.id)).expect("the round's body");
            let (body, pose) = m.bodies.get(id).unwrap();
            let (u, v) = (((at.x_m - pose.x_m) / m.s + 0.5).floor() as i32, ((at.y_m - pose.y_m) / m.s + 0.5).floor() as i32);
            assert_eq!(body.mask.at(u, v), 0, "the round's body {} sits in plate cell ({u}, {v}), still filled", lodged.id);
            assert!((u as f32 + 1.0 - met.bored_m / m.s).abs() <= 1.0 && at.vx_m_s == 0.0 && at.vy_m_s == 0.0);
        }
        println!(
            "{} cm plate: strip {half:.2} px each side, rows {rows:?}, {} pixels holed, {units0} units kept across {} bodies",
            w_px as f32 * m.s * 100.0,
            met.holed,
            m.bodies.len()
        );
    }
}

/// pixel-game-4#259 on a tank: the x10 main gun's round from one MBT into the other, with damage on. The part it meets
/// is holed and keeps its id and its joints, the tank keeps every part, and every unit of the parts it met and of the
/// round is in them or in debris after (u64), the round's own in a body where it stopped.
#[test]
fn a_round_holes_the_tank_it_meets_and_the_part_keeps_its_joints() {
    let (mut m, settings, mut play, a, b, row) = duel();
    m.damage = Some(settings.clone());
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    let theirs = parts(&m.bodies, b);
    let joints0: Vec<usize> = theirs.iter().map(|&id| m.bodies.joints_of(id)).collect();
    let units0: u64 = theirs.iter().map(|&id| (m.bodies.get(id).unwrap().0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64).sum();
    let ids0: Vec<u32> = m.bodies.iter().map(|(x, _)| x.id).collect();
    play.host_fire(&mut m.bodies, m.s, a, row);
    let round = play.flight.rounds[0].mass_units;
    let mut holed = 0;
    for _ in 0..10 {
        for f in play.fly(&mut m, dt) {
            if let Flown::Round { strike, .. } = f {
                holed += usize::from(strike.p_lost != [0.0; 2]);
            }
        }
        m.bodies.step(&w, &m.table, &settings, dt);
    }
    assert_eq!(holed, 1, "the round met the other tank once");
    assert_eq!(parts(&m.bodies, b), theirs, "the tank lost a part");
    let joints: Vec<usize> = theirs.iter().map(|&id| m.bodies.joints_of(id)).collect();
    assert_eq!(joints, joints0, "a part lost a joint");
    let debris: Vec<u32> = m.bodies.iter().map(|(x, _)| x.id).filter(|i| !ids0.contains(i)).collect();
    assert!(!debris.is_empty(), "nothing was struck out");
    let units = |id: u32| m.bodies.get(id).unwrap().0.mask.total_units();
    // Parts never struck have no units yet: their mass is still what they were given.
    let after: u64 = theirs
        .iter()
        .map(|&id| units(id).unwrap_or_else(|| (m.bodies.get(id).unwrap().0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64))
        .chain(debris.iter().map(|&id| units(id).unwrap()))
        .sum();
    assert_eq!(after, units0 + round, "units before and the round's against the parts' and debris's after");
    let struck: Vec<u32> = theirs.iter().copied().filter(|&id| m.bodies.get(id).unwrap().0.edits > 0).collect();
    println!("struck {struck:?}, {} debris bodies, joints {joints:?}, {units0} units kept", debris.len());
}

/// pixel-game-4#262: a round that stops in a body leaves its mass there. The duel with damage on, flown through
/// `Play::fly`: the units of every body, the world (none: `Open` takes no matter) and the rounds in flight are the
/// same each tick before the hit and after it; the round's units are the flight's `lodged_units`, none retired, and the
/// flight owns what it was given (`source_units == owned_units`). The round's body is at rest where it stopped, in the
/// hole it bored in Tank 2.
#[test]
fn a_round_that_stops_in_a_tank_leaves_its_mass_there() {
    let (mut m, settings, mut play, a, b, row) = duel();
    m.damage = Some(settings.clone());
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    play.host_fire(&mut m.bodies, m.s, a, row);
    let round = play.flight.rounds[0].mass_units;
    let total = |m: &Open, play: &Play| -> u64 {
        let bodies: u64 = m.bodies.iter().map(|(x, _)| x.mask.total_units().unwrap_or_else(|| (x.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64)).sum();
        bodies + play.flight.rounds.iter().map(|r| r.mass_units).sum::<u64>()
    };
    let (total0, retired0, ids0) = (total(&m, &play), play.flight.round_retired_units, m.bodies.iter().map(|(x, _)| x.id).collect::<Vec<_>>());
    let (mut at, mut in_part) = (None, None);
    for _ in 0..10 {
        for f in play.fly(&mut m, dt) {
            if let Flown::Round { strike, done: true, .. } = f {
                at = Some([strike.end[0], strike.end[1]]);
                // Where it stopped, as it stopped: a pixel of Tank 2's, or one the bore struck out of it.
                in_part = m.body_hit(strike.end[0], strike.end[1]).map(|h| h.id);
            }
        }
        m.bodies.step(&w, &m.table, &settings, dt);
        assert_eq!(total(&m, &play), total0, "units of the bodies and rounds");
        assert_eq!(play.flight.source_units, play.flight.owned_units(), "the flight's ledger");
    }
    let at = at.expect("the round stopped");
    assert!(play.flight.rounds.is_empty());
    assert_eq!((play.flight.lodged_units, play.flight.round_retired_units - retired0), (round, 0), "lodged, retired");
    let (lodged, p) = m.bodies.iter().find(|(x, _)| !ids0.contains(&x.id) && x.mask.total_units() == Some(round)).expect("the round's body");
    let off = (p.x_m / m.s - at[0]).hypot(p.y_m / m.s - at[1]);
    let speed = p.vx_m_s.hypot(p.vy_m_s);
    println!(
        "round of {round} units stopped at {at:?} px in part {in_part:?}, lodged in body {} {off:.2} px off at {speed} m/s, {total0} units throughout",
        lodged.id
    );
    assert!(in_part.is_some_and(|id| parts(&m.bodies, b).contains(&id) || !ids0.contains(&id)), "it stopped inside Tank 2");
    assert!(off <= 2.0, "the round's body is {off} px from where it stopped");
    assert!(speed < 1e-3, "the round's body moves at {speed} m/s, ten ticks on");
}
