use super::*;

/// The main gun's round fired from one tank at the other: leaving its own muzzle it gives its own tank nothing, and
/// where it meets the other, that tank's parts change their momentum by the slice's share of exactly what the round
/// lost (its m v in less its m v out), to 1e-3; the round is stopped or turned there, not flown through.
#[test]
fn a_round_gives_the_tank_it_meets_what_it_lost_and_its_own_nothing() {
    let (mut m, settings, mut play, a, b, row) = duel();
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    assert!(play.host_fire(&mut m.bodies, m.s, a, row, 1.0) > 0.0);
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
    play.host_fire(&mut m.bodies, m.s, a, row, 1.0);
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

/// pixel-game-4#275: a chip of rock one pixel across, shed by a hit, standing near a charge, at the toy tank's 3.75 cm
/// pixels and nearer to farther. A ray's band at that reach is wider than the chip, so the chip takes the share of the
/// band it covers, not the band's whole: its momentum is the products' over the rays, times its width over the
/// band's, times its depth share. And the push goes through its centre, as a front far wider than it pushes a square:
/// no spin to speak of (it was thousands of rad/s, the push taken at the ray's own point).
#[test]
fn a_blast_pushes_a_one_pixel_chip_through_its_centre_by_what_it_covers() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.0375, 0.0375, 0.0);
    let s = settings.pixel_size_m;
    let basalt = table.id("basalt").unwrap();
    let (w_kg, air_j) = (0.5f32, 1.0e6f64);
    let p0 = (2.0 * f64::from(w_kg) * air_j).sqrt();
    for (r_px, off) in [(12.0f32, 0.0f32), (30.0, 0.3), (60.0, -0.4), (90.0, 0.17)] {
        let mut bodies = Bodies::default();
        let id = bodies.add(&table, &settings, Mask::filled(1, 1, basalt, |_, _| 0), 15.0, 1.875, Launch::default()).unwrap();
        bodies.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
        let (b, p) = bodies.get(id).unwrap();
        let (mass, centre) = (b.mass.mass_kg, [p.x_m / s + 0.5, p.y_m / s + 0.5]);
        let mut m = Open { table: table.clone(), bodies, s, ground_px: 0, damage: None };
        let at = (centre[0] - r_px, centre[1] + off);
        let mut out = crate::blast::Blast::default();
        crate::blast::push(&mut m, at, w_kg, air_j, &mut out);
        let (_, q) = m.bodies.get(id).unwrap();
        let v = f64::from(q.vx_m_s).hypot(f64::from(q.vy_m_s));
        let band = f64::from(r_px) * std::f64::consts::TAU / crate::blast::RAYS as f64;
        let half = f64::from(s) / (2.0 * f64::from(r_px * s));
        let most = p0 / crate::blast::RAYS as f64 * half / (1.0 + half * half).sqrt() * (1.0 / band).min(1.0) * f64::from(out.body_rays.max(1));
        println!("{r_px} px: {} rays, {v:.2} m/s (at most {:.2}), spin {:.3} rad/s", out.body_rays, most / mass, q.spin_rad_s);
        assert!(out.body_rays > 0, "no ray met the chip from {r_px} px");
        assert!(v * mass <= most * (1.0 + 1e-3), "{r_px} px: {:.4} N s over the covered share {most:.4}", v * mass);
        assert!(f64::from(q.spin_rad_s.abs()) * f64::from(s) < 1e-3 * v, "{r_px} px: spin {} at {v} m/s", q.spin_rad_s);
    }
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
