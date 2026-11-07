use super::*;
use crate::{Cell, Flown, Play, Props, guns};
use jp_bodies::{Bodies, MBT};
use jp_materials::{Settings, Table};

/// Open air, nothing in the matter, the bodies reached as the GPU shell reaches them (crates/webgpu/src/strike.rs).
struct Open {
    table: Table,
    bodies: Bodies,
    s: f32,
}

impl Matter for Open {
    fn table(&self) -> &Table {
        &self.table
    }
    fn body_hit(&self, x: f32, y: f32) -> Option<jp_bodies::Hit> {
        self.bodies.hit_at(x * self.s, y * self.s, self.s)
    }
    fn body_impulse(&mut self, id: u32, (x, y): (f32, f32), p_ns: [f32; 2]) -> bool {
        self.bodies.impulse_at(id, [x * self.s, y * self.s], p_ns).is_some()
    }
    fn body_share(&self, id: u32) -> f32 {
        self.bodies.share_of(id)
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
    fn at(&self, _: i32, _: i32) -> Cell {
        Cell { kind: Kind::Empty, material: 0 }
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
    (Open { table, bodies, s: settings.pixel_size_m }, settings, play, a, b, row)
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
