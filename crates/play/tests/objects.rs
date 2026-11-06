//! ADR 0096: mask contact replaces the former point's fixed embed/seat tests.
use jp_play::impact::{ContactStrike, object_strike, poncelet_depth_m};
use jp_play::object::{Fuze, Motion};
use jp_play::{Draws, Flown, Impacts, Matter, Play};
use jp_world::{FLAG_ANCHORED, Pixel};

#[path = "objects/grid.rs"]
mod grid;
use grid::{DT, Grid};

fn play() -> (Play, usize) {
    let p = Play::new(1).unwrap();
    let k = p.guns.iter().position(|g| g.name == "launcher").unwrap();
    (p, k)
}

#[test]
fn mask_mass_and_forward_centre_are_derived_and_handover_has_one_owner() {
    let mut m = Grid::new();
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 3.0;
    p.fire(k, 100.0, 300.0, 0.0);
    p.fly(&mut m, DT);
    let n = &p.flight.nades[0];
    let o = n.object.as_ref().unwrap();
    let Motion::Coupled(id) = o.motion else { panic!("calm round never transferred") };
    assert_eq!(o.handovers, 1);
    let mask = &m.bodies.get(id).unwrap().0.mask;
    assert_eq!(mask.total_units(), Some(230_000_000));
    assert_eq!(o.remaining_units, 230_000_000);
    assert!((o.mass.mass_kg - 0.23).abs() < 1e-12);
    assert!(o.mass.com_m[0] > f64::from(mask.w as f32 * m.pixel_m()) / 2.0, "mass {:?} mask {}x{} px {}", o.mass, mask.w, mask.h, m.pixel_m());
    assert_eq!(m.bodies.len(), 1);
    assert!((n.v[0] - 3.0).abs() < 0.1);
}

#[test]
fn refused_mask_capacity_keeps_its_integer_mass_accounted() {
    let mut m = Grid::new();
    m.settings.pixel_size_m = 1e-6;
    let (mut p, k) = play();
    p.fire(k, 100.0, 300.0, 0.0);
    p.fly(&mut m, DT);
    assert!(p.flight.nades.is_empty());
    assert_eq!(p.flight.refused_objects, 1);
    assert_eq!(p.flight.retired_units, 230_000_000);
}

#[test]
fn motor_mass_moves_from_rear_cells_to_exhaust_in_exact_units() {
    let mut m = Grid::new();
    // The RPG burns out about 125 m downrange (#186): 12000 px is 180 m.
    m.width = 12000;
    let mut p = Play::new(1).unwrap();
    let k = p.guns.iter().position(|g| g.name == "rpg").unwrap();
    let gun = p.guns[k].clone();
    let motor = gun.motor.as_ref().unwrap();
    let row = gun.object.as_ref().unwrap();
    // The row's own accounting: 2.2 kg of units, 0.232 kg of them propellant, the rest the round after burn-out.
    assert_eq!(row.mass_units, 2_200_000_000);
    assert_eq!(motor.propellant_units, 232_000_000);
    assert!((row.mass_units as f64 * jp_bodies::KG_PER_UNIT - f64::from(gun.mass_kg)).abs() < 1e-6);
    p.fire(k, 100.0, 300.0, 0.02);
    let (mut start, mut initial_cg, mut age, mut lit, mut out) = (None, None, 0.0f32, None, None);
    // 0.68 s, past the motor's 0.14 s delay and 0.5 s burn.
    for tick in 1..=41 {
        let before = p.flight.exhaust_units;
        p.fly(&mut m, DT);
        age += DT;
        let o = p.flight.nades[0].object.as_ref().unwrap();
        initial_cg.get_or_insert(o.mass.com_m[0]);
        let Motion::Flight(mask) = &o.motion else { panic!("burning motor coupled") };
        // The mask is built on the first tick, still whole: the motor lights at 0.14 s.
        assert_eq!(start.get_or_insert_with(|| mask.clone()).total_units(), Some(row.mass_units));
        assert_eq!(mask.total_units(), Some(o.remaining_units));
        assert_eq!(o.remaining_units + p.flight.exhaust_units, o.initial_units);
        assert!((o.mass.mass_kg - o.remaining_units as f64 * jp_bodies::KG_PER_UNIT).abs() < 1e-12);
        // Each tick burns the units the row's even burn gives by then, rounded once: none before the delay, all at the end.
        let progress = ((f64::from(age) - f64::from(motor.delay_s)) / f64::from(motor.burn_s)).clamp(0.0, 1.0);
        assert_eq!(p.flight.exhaust_units, (motor.propellant_units as f64 * progress).round() as u64, "tick {tick}");
        if p.flight.exhaust_units > before {
            lit.get_or_insert(tick);
            out = Some(tick);
        }
    }
    // Lit on the first tick past 0.14 s (tick 9, 0.15 s) and burnt out on the tick that crosses 0.64 s (tick 39).
    assert_eq!((lit, out), (Some(9), Some(39)));
    let o = p.flight.nades[0].object.as_ref().unwrap();
    assert_eq!(p.flight.exhaust_units, 232_000_000);
    assert_eq!(o.remaining_units, 1_968_000_000);
    // Only the rear third's cells gave units; every forward cell holds what it held at launch.
    let Motion::Flight(end) = &o.motion else { unreachable!() };
    let start = start.unwrap();
    let (units0, units1) = (start.units.as_ref().unwrap(), end.units.as_ref().unwrap());
    let rear = start.w.div_euclid(3).max(1);
    let mut taken = 0u64;
    for (i, (a, b)) in units0.iter().zip(units1).enumerate() {
        assert!(b <= a);
        if a != b {
            assert!((i as i32 % start.w) < rear, "cell {i} outside the rear third gave units");
            taken += a - b;
        }
    }
    assert_eq!(taken, 232_000_000);
    assert!(o.mass.com_m[0] > initial_cg.unwrap());
}

#[test]
fn every_munition_unit_has_one_owner_through_burst_fragments_retirement_and_clear() {
    for seed in [1, 2, 3] {
        let mut m = Grid::new();
        let mut p = Play::new(seed).unwrap();
        let k = p.guns.iter().position(|g| g.name == "launcher").unwrap();
        p.guns[k].object.as_mut().unwrap().fuze = Fuze::TimedLaunch;
        p.guns[k].fuse_s = Some(0.05);
        p.guns[k].speed_m_s = 0.0;
        p.fire(k, 100.0, 300.0, 0.0);
        p.fire(0, 100.0, 300.0, 0.0);
        assert_eq!(p.flight.source_units, 234_000_000);
        for _ in 0..180 {
            assert_eq!(p.flight.owned_units(), p.flight.source_units);
            p.fly(&mut m, DT);
            m.rigid_step();
        }
        assert_eq!(p.flight.owned_units(), p.flight.source_units);
        assert_eq!(p.flight.burst_outflow_units, 206_000_000);
        assert!(p.flight.round_retired_units > 0);
        p.fire(k, 100.0, 300.0, 0.0);
        p.clear();
        assert_eq!(p.flight.owned_units(), p.flight.source_units);
    }
}

#[test]
fn simultaneous_symmetric_face_contacts_do_not_invent_an_off_axis_arm() {
    let mut m = Grid::new();
    m.floor("steel", 40);
    let (mut p, k) = play();
    p.fire(k, 100.5, 42.0, -std::f32::consts::FRAC_PI_2);
    let mut n = p.flight.nades[0].clone();
    n.v = [0.0, -76.0];
    let object = jp_play::object::Projectile::new(&m, &p.guns[k], -std::f32::consts::FRAC_PI_2).unwrap();
    let contact = jp_play::object::contact::first(&m, &n, &object, [0.0; 2], 0.0).unwrap();
    assert!(contact.arm_m[0].abs() < 1e-6, "biased face arm {:?}", contact.arm_m);
}

#[test]
fn a_hard_contact_caps_tangential_impulse_by_coulomb_friction() {
    let mut m = Grid::new();
    m.floor("steel", 40);
    let props = m.props(m.table.id("steel").unwrap().0).unwrap();
    let v = [50.0, -10.0];
    let mass = 0.23;
    let st = object_strike(
        &mut m,
        &mut Impacts::default(),
        &mut Draws::new(1),
        ContactStrike { at_px: [100.5, 39.5], v, mass_kg: mass, area_m2: 0.001, distance_m: 0.001, diameter_m: 0.04, near_surface: false },
    );
    let jn = mass * (st.end[3] - v[1]);
    let jt = mass * (st.end[2] - v[0]);
    assert!(jn > 0.0 && st.end[3] >= 0.0);
    assert!(jt.abs() <= props.friction_mu * jn + 1e-6);
    assert!(st.end[2].hypot(st.end[3]) <= v[0].hypot(v[1]));
}

#[test]
fn calm_superquick_uses_surface_contact_without_waiting_for_rest() {
    let mut m = Grid::new();
    m.floor("rock", 20);
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 3.0;
    p.guns[k].object.as_mut().unwrap().fuze = Fuze::Superquick;
    p.guns[k].frags = 0;
    p.fire(k, 100.0, 35.0, -std::f32::consts::FRAC_PI_2);
    let mut first_impulse = None;
    let mut burst = None;
    for tick in 0..120 {
        for event in p.fly(&mut m, DT) {
            if let Flown::Blast { at, .. } = event {
                burst = Some((tick, at));
            }
        }
        if burst.is_some() {
            break;
        }
        let before = m.bodies.iter().next().map(|(b, p)| (b.id, p.vy_m_s));
        m.rigid_step();
        if let Some((id, vy)) = before {
            let now = m.bodies.get(id).unwrap().1;
            if now.vy_m_s - vy + m.settings.gravity_m_s2 * DT > 0.001 {
                first_impulse.get_or_insert(tick);
            }
        }
    }
    let (tick, at) = burst.expect("calm superquick did not initiate");
    assert!((at[1] - 20.0).abs() < 1.0, "burst off the surface {at:?}");
    if let Some(hit) = first_impulse {
        assert!(tick <= hit + 1, "impact {hit}, burst {tick}");
    }
}

#[test]
fn fragments_share_the_blast_energy_and_inherit_the_munitions_translation() {
    for name in ["grenade", "launcher", "rpg"] {
        let mut m = Grid::new();
        let mut p = Play::new(3).unwrap();
        let k = p.guns.iter().position(|g| g.name == name).unwrap();
        p.guns[k].object.as_mut().unwrap().fuze = Fuze::TimedLaunch;
        p.guns[k].fuse_s = Some(0.0);
        p.guns[k].speed_m_s = 3.0;
        p.charge_g = Some(5.0);
        p.fire(k, 100.0, 300.0, 0.0);
        let blast = p.fly(&mut m, DT).into_iter().find_map(|f| if let Flown::Blast { blast, .. } = f { Some(blast) } else { None }).unwrap();
        let inherited = p.flight.object_samples[0].velocity_m_s;
        let mut momentum = [0.0f64; 2];
        let mut kinetic = 0.0;
        for r in &p.flight.rounds {
            let mass = r.mass_units as f64 * jp_bodies::KG_PER_UNIT;
            let relative = [f64::from(r.v[0]) - f64::from(inherited[0]), f64::from(r.v[1]) - f64::from(inherited[1])];
            kinetic += 0.5 * mass * (relative[0].powi(2) + relative[1].powi(2));
            for axis in 0..2 {
                momentum[axis] += mass * relative[axis];
            }
        }
        assert!(momentum[0].hypot(momentum[1]) < 1e-5, "{name}: relative momentum {momentum:?}");
        assert!((kinetic - blast.fragment_j).abs() < 1e-6 * kinetic.max(1.0));
        let total = blast.bond_j + blast.throw_j + blast.heat_j + blast.air_j + blast.fragment_j;
        assert!((total - blast.energy_j).abs() < 1e-9 * total.max(1.0));
        assert!(blast.air_j >= 0.0);
        if name == "rpg" {
            assert!(kinetic < 0.5 * 0.096 * 800.0f64.powi(2), "tiny charge created full-speed RPG fragments");
        }
        assert_eq!(p.flight.owned_units(), p.flight.source_units);
    }
}

#[test]
fn contact_before_the_arming_distance_is_a_dud_and_later_contact_can_start_the_fuze() {
    let mut m = Grid::new();
    m.floor("steel", 20);
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 3.0;
    p.guns[k].object.as_mut().unwrap().arming_m = 2.0;
    p.guns[k].object.as_mut().unwrap().self_destruct_s = 100.0;
    p.fire(k, 100.0, 30.0, 0.0);
    let mut dud = false;
    let mut triggered = false;
    for _ in 0..300 {
        p.fly(&mut m, DT);
        let n = p.flight.nades.first().expect("dud disappeared before arming");
        let object = n.object.as_ref().unwrap();
        dud |= object.contacted && !n.armed;
        if n.armed {
            assert!(dud && object.travelled_m >= 2.0);
            triggered = true;
            break;
        }
        if dud && let Motion::Coupled(id) = object.motion {
            let mu = m.props(m.table.id("steel").unwrap().0).unwrap().friction_mu;
            // A controlled external push continues the path after the first unarmed impact.
            let force = object.mass.mass_kg as f32 * (m.gravity_m_s2() * mu + 1.0);
            m.bodies.add_force(id, object.mass.com_m.map(|v| v as f32), [force, 0.0]);
        }
        m.rigid_step();
    }
    assert!(triggered, "travel after a dud never armed the contact fuze");
}

#[test]
fn intact_contact_depth_matches_poncelet_for_two_materials_and_two_speeds() {
    for ground in ["packed sand", "packed soil"] {
        for speed in [76.0f32, 241.0] {
            let mut m = Grid::new();
            m.floor(ground, 20);
            let props = m.props(m.table.id(ground).unwrap().0).unwrap();
            let area = std::f32::consts::FRAC_PI_4 * 0.04f32.powi(2);
            let expected = poncelet_depth_m(speed, 0.23, area, props.density_kg_m3, props.impact_pa, 1.0);
            let mut v = speed;
            let mut depth = 0.0;
            let mut spent = 0.0;
            let (mut impacts, mut draws) = (Impacts::default(), Draws::new(1));
            // Constant material coefficients; reset the target pixel after each energy handover.
            for _ in 0..1024 {
                let dl = (expected - depth).clamp(0.0, expected / 512.0);
                if dl == 0.0 || v < 0.01 {
                    break;
                }
                let material = m.table.id(ground).unwrap();
                for y in 8..=12 {
                    for x in 8..=12 {
                        m.world.set_pixel(x, y, Pixel { material, flags: FLAG_ANCHORED, ..Pixel::default() });
                    }
                }
                let st = object_strike(
                    &mut m,
                    &mut impacts,
                    &mut draws,
                    ContactStrike { at_px: [10.5, 10.5], v: [v, 0.0], mass_kg: 0.23, area_m2: area, distance_m: dl, diameter_m: 0.04, near_surface: false },
                );
                spent += st.spent_j;
                v = st.end[2].hypot(st.end[3]);
                depth += dl;
            }
            assert!((depth - expected).abs() <= expected / 500.0, "{ground} {speed}: {depth} vs {expected}");
            assert!((spent / (0.5 * 0.23 * speed * speed) - 1.0).abs() < 0.001);
            println!("Poncelet {ground}, {speed} m/s: depth {depth:.6} m, analytic {expected:.6} m, spent {spent:.3} J");
        }
    }
}

#[test]
fn calm_grenade_contacts_arm_the_fuze_and_rest_depends_on_launch_motion() {
    let mut rests = Vec::new();
    for (speed, angle) in [(2.0, 0.0), (4.0, 0.4)] {
        let mut m = Grid::new();
        m.floor("steel", 20);
        let (mut p, k) = play();
        p.guns[k].speed_m_s = speed;
        p.guns[k].fuse_s = Some(10.0);
        p.guns[k].object.as_mut().unwrap().self_destruct_s = 20.0;
        p.fire(k, 100.0, 35.0, angle);
        for _ in 0..300 {
            p.fly(&mut m, DT);
            m.rigid_step();
        }
        let n = &p.flight.nades[0];
        assert!(n.armed && n.object.as_ref().unwrap().contacted);
        assert_eq!(n.object.as_ref().unwrap().handovers, 1);
        assert!(n.y >= 20.0 && n.y < 25.0, "rest y {}", n.y);
        rests.push(n.x);
    }
    assert!((rests[1] - rests[0]).abs() > 2.0, "identical rest {rests:?}");
    println!("coarse grenade rest: {rests:?} px for (2 m/s, 0 rad), (4 m/s, 0.4 rad)");
}

#[test]
fn superquick_fires_on_touch_and_delay_uses_physical_time() {
    let mut delays = Vec::new();
    for fuze in [Fuze::Superquick, Fuze::Delay] {
        let mut m = Grid::new();
        m.floor("packed soil", 40);
        let (mut p, k) = play();
        p.guns[k].frags = 0;
        // 40x53-class speed: enough Poncelet depth in this soil to bury the charge centre, not only the nose.
        p.guns[k].speed_m_s = 241.0;
        let row = p.guns[k].object.as_mut().unwrap();
        row.fuze = fuze;
        row.delay_s = 0.01;
        p.fire(k, 100.0, 60.0, -std::f32::consts::FRAC_PI_2);
        let mut age = 0.0;
        let mut contact = None;
        let mut blast = None;
        for _ in 0..200 {
            for f in p.fly(&mut m, DT) {
                if let Flown::Blast { at, .. } = f {
                    blast = Some(at);
                }
            }
            if let Some(n) = p.flight.nades.first() {
                age = n.age_s;
                if n.object.as_ref().unwrap().contacted {
                    contact.get_or_insert(age);
                }
            }
            if blast.is_some() {
                break;
            }
            m.rigid_step();
        }
        assert!(blast.is_some());
        if fuze == Fuze::Superquick {
            assert!(contact.is_none());
        } else {
            assert!((p.flight.object_samples[0].contact_s - 0.01).abs() < 1e-6, "sample {:?}, age {age}, contact {contact:?}", p.flight.object_samples[0]);
        }
        assert_eq!(p.flight.burst_units, 230_000_000);
        assert!(m.bodies.is_empty());
        delays.push(blast.unwrap()[1]);
    }
    assert!(delays[1] < delays[0], "delay {delays:?}");
}

#[test]
fn filler_heating_conserves_energy_and_cookoff_bypasses_arming() {
    let mut m = Grid::new();
    m.thermal_k = 1500.0;
    let (mut p, k) = play();
    p.guns[k].speed_m_s = 0.0;
    let row = p.guns[k].object.as_mut().unwrap();
    row.arming_m = 100.0;
    row.self_destruct_s = 100.0;
    p.fire(k, 100.0, 300.0, 0.0);
    let mut burst = false;
    for tick in 0..3000 {
        for f in p.fly(&mut m, DT) {
            burst |= matches!(f, Flown::Blast { .. });
        }
        if burst {
            println!(
                "dud cookoff: {:.3} game s, filler {:.3} K, environment debit {:.3} J",
                (tick + 1) as f32 * DT,
                p.flight.object_samples[0].filler_k,
                -m.heat_j
            );
            break;
        }
        let o = p.flight.nades[0].object.as_ref().unwrap();
        let heat = o.mass.mass_kg * (0.6 * 500.0 * f64::from(o.thermal.casing_k - 293.15) + 0.4 * 1000.0 * f64::from(o.thermal.filler_k - 293.15));
        assert!((heat + m.heat_j).abs() < 0.5, "body {heat}, environment {}", m.heat_j);
    }
    assert!(burst, "filler never reached cookoff");
}

#[test]
fn liquid_contact_pays_viscous_drag_and_returns_an_energy_bounded_entry_crown() {
    use jp_play::impact::{CD_LIQUID, liquid_cd, poncelet_speed};
    let diameter = 0.04;
    let area = std::f32::consts::PI * diameter * diameter / 4.0;
    for speed in [76.0, 241.0] {
        let mut endings = Vec::new();
        for name in ["water", "honey"] {
            let mut m = Grid::new();
            m.floor(name, 40);
            let props = m.props(m.table.id(name).unwrap().0).unwrap();
            let cd = liquid_cd(speed, diameter, props.density_kg_m3, props.viscosity_pa_s);
            let next = poncelet_speed(speed, 0.001, 0.23, area, props.density_kg_m3, 0.0, cd);
            if name == "water" {
                assert!((cd - CD_LIQUID).abs() < 1e-6);
            }
            let st = object_strike(
                &mut m,
                &mut Impacts::default(),
                &mut Draws::new(1),
                ContactStrike {
                    at_px: [100.5, 37.5],
                    v: [0.0, -speed],
                    mass_kg: 0.23,
                    area_m2: area,
                    distance_m: 0.001,
                    diameter_m: diameter,
                    near_surface: true,
                },
            );
            assert!((st.end[3] + next).abs() < 1e-4);
            assert!((st.wet_j - 0.5 * 0.23 * (speed * speed - next * next)).abs() < 1e-4);
            assert!(st.spent_j == 0.0 && st.wet_j > 0.0 && st.pushed > 0);
            assert!((st.p_slice[1] + 0.23 * (speed - next)).abs() < 1e-5, "liquid must retain its full in-plane reaction");
            assert!(st.push_j <= st.wet_j * 1.001, "{} J push from {} J loss", st.push_j, st.wet_j);
            if name == "water" {
                assert!(st.back_px > 0 && m.pushed.iter().any(|v| v[1] > 0.0), "no entry splash");
            }
            endings.push(next);
            println!("liquid {name} at {speed} m/s: after 1 mm {next:.6} m/s, loss {:.6} J, back pixels {}", st.wet_j, st.back_px);
        }
        assert!(endings[1] < endings[0], "viscosity did not slow the grenade");
    }
}

#[test]
fn a_spinning_grenade_on_an_anchored_staircase_slope_never_freezes_in_flight() {
    // The 30 degree slope recording of 6 Nov 2026: a fast round pivoting over its nose was held in flight at 20 m/s
    // because the sweep refused every advance while the contact law saw no approach to resolve.
    let mut stuck = Vec::new();
    for seed in 1..=3 {
        for step in 0..=20 {
            let aim = -(25.0f32 + step as f32 * 0.5).to_radians();
            let mut m = Grid::new();
            let rock = m.table.id("rock").unwrap();
            for x in 0..m.width {
                let top = 4 + 26.4f32.max(77.0 - ((x - 84).max(0) as f32) / 8.0).round() as i32;
                for y in 0..top {
                    m.world.set_pixel(x, y, Pixel { material: rock, flags: FLAG_ANCHORED, ..Pixel::default() });
                }
            }
            let mut p = Play::new(seed).unwrap();
            let k = p.guns.iter().position(|g| g.name == "launcher").unwrap();
            p.guns[k].fuse_s = Some(10.0);
            p.fire(k, 84.0, 109.6, aim);
            let (mut held, mut last) = (0, [f32::NAN; 2]);
            // 1 s, and a freeze held 2 ticks: 240 and 10 on the 4x slowed clock before #217, rounded to the stricter side.
            for t in 0..60 {
                p.fly(&mut m, DT);
                m.rigid_step();
                let Some(n) = p.flight.nades.first() else { break };
                let o = n.object.as_ref().unwrap();
                let moved = (n.x - last[0]).hypot(n.y - last[1]);
                last = [n.x, n.y];
                held = if matches!(o.motion, Motion::Flight(_)) && n.v[0].hypot(n.v[1]) > 1.0 && moved < 1e-3 { held + 1 } else { 0 };
                if held == 2 {
                    stuck.push((seed, aim.to_degrees(), t, n.x, n.y, n.v));
                    break;
                }
            }
        }
    }
    assert!(stuck.is_empty(), "frozen in flight: {stuck:?}");
}

#[test]
fn a_grenade_fired_from_inside_the_floor_wall_starts_clear_of_it_and_stays_above_it() {
    // pad-check fires with the cursor on the box floor, y 0, inside the viewer's 8 px wall: the round must start at
    // the first spot where its whole mask is free, not in the rock, from which it left through the bottom and the
    // boundary rule burst it on tick 0 (#184). Level at 76 m/s it skids, tumbles off the rock and bursts in the air
    // when its contact fuze runs out; what is asserted is that it never enters the floor and never meets an edge.
    for y0 in [0.0f32, 2.0, 5.0] {
        let mut m = Grid::new();
        m.width = 12000;
        m.floor("rock", 8);
        let (mut p, k) = play();
        p.fire(k, 300.0, y0, 0.0);
        let (mut burst, mut low, mut first) = (None, f32::INFINITY, None);
        for tick in 0..900 {
            for f in p.fly(&mut m, DT) {
                if let Flown::Blast { at, .. } = f {
                    burst.get_or_insert((tick, at));
                }
            }
            assert_eq!(p.flight.owned_units(), p.flight.source_units);
            if burst.is_some() {
                break;
            }
            m.rigid_step();
            let n = p.flight.nades.first().unwrap();
            first.get_or_insert(n.y);
            low = low.min(n.y);
            assert!(n.x > 1.0 && n.x < m.width as f32 - 1.0, "y0 {y0}: at the edge at tick {tick}, {} {}", n.x, n.y);
        }
        let (tick, at) = burst.unwrap_or_else(|| panic!("y0 {y0}: never burst"));
        println!("fired from y {y0}: first tick at y {:.2}, lowest {low:.2}, burst at tick {tick} at {at:?}", first.unwrap());
        // Contact tests each mask cell at its centre, and the 40 mm mask is three cells across at 1.5 cm: its middle
        // row's centre is the object's, so out of the rock means at least half a cell above the 8 px floor's face.
        assert!(low >= 8.5, "y0 {y0}: the centre went to y {low}, inside the floor");
        assert!(at[1] >= 8.0 && at[0] > 300.0 && at[0] < m.width as f32 - 1.0, "y0 {y0}: burst at {at:?}");
        assert_eq!(p.flight.retired_units, 0);
    }
    // The RPG takes the same launch: fired level from y 0, its first tick finds its centre above the floor's face. Its
    // 85 mm mask starts flush on the rock, so the tick's first drop under gravity, with or without its fins, grazes the
    // face it lies on, and its delay fuze takes it there (#186): on the face, never in the floor.
    let mut m = Grid::new();
    m.floor("rock", 8);
    let mut p = Play::new(1).unwrap();
    let k = p.guns.iter().position(|g| g.motor.is_some()).unwrap();
    p.fire(k, 300.0, 0.0, 0.0);
    let burst = p.fly(&mut m, DT).into_iter().find_map(|f| if let Flown::Blast { at, .. } = f { Some(at) } else { None });
    let first = p.flight.object_samples.first().map(|s| s.at_px).or_else(|| p.flight.nades.first().map(|n| [n.x, n.y])).unwrap();
    println!("rpg fired from y 0: first tick at {:.2} {:.2}, burst {burst:?}", first[0], first[1]);
    assert!(first[1] >= 8.5, "the rpg started in the floor at y {}", first[1]);
    assert!(burst.is_none_or(|at| at[1] >= 8.0), "burst in the floor at {burst:?}");
    assert_eq!(p.flight.owned_units(), p.flight.source_units);
}

#[test]
fn a_grenade_aimed_into_the_floor_from_inside_its_wall_starts_above_it_and_is_still_flying_after_200_ms() {
    // pad-check's case: the cursor on the box floor, the stick aiming 60 degrees down. Along the aim there is no free
    // spot inside the box (cells past the box read as free, so the search must not walk out through the bottom), so
    // the round starts straight above the wall and meets the rock face in flight (#184). The 4 px wall is low
    // quality's, 8 px high's.
    for wall in [4.0f32, 8.0] {
        let mut m = Grid::new();
        m.width = 12000;
        m.floor("rock", wall as _);
        let (mut p, k) = play();
        p.fire(k, 300.0, 0.0, -std::f32::consts::FRAC_PI_3);
        for tick in 0..12 {
            for f in p.fly(&mut m, DT) {
                assert!(!matches!(f, Flown::Blast { .. }), "wall {wall}: burst at tick {tick}");
            }
            assert_eq!(p.flight.owned_units(), p.flight.source_units);
            m.rigid_step();
            let n = p.flight.nades.first().unwrap_or_else(|| panic!("wall {wall}: gone at tick {tick}"));
            assert!(n.y >= wall + 0.5 && n.x > 300.0, "wall {wall}: tick {tick} at {} {}", n.x, n.y);
        }
        assert_eq!(p.flight.retired_units, 0);
    }
}

/// A loose block of `name` over `x` and `y`, px: unanchored grains, which the test grid leaves where they are.
fn block(m: &mut Grid, name: &str, x: (i32, i32), y: (i32, i32)) {
    let material = m.table.id(name).unwrap();
    for yy in y.0..y.1 {
        for xx in x.0..x.1 {
            m.world.set_pixel(xx, yy, Pixel { material, ..Pixel::default() });
        }
    }
}

/// The launcher fired level from (150, `y0`) at `speed` m/s, its fuze held off.
fn level_shot(speed: f32, y0: f32) -> (Play, usize) {
    let (mut p, k) = play();
    p.guns[k].speed_m_s = speed;
    p.guns[k].fuse_s = Some(10.0);
    p.guns[k].object.as_mut().unwrap().self_destruct_s = 20.0;
    p.fire(k, 150.0, y0, 0.0);
    (p, k)
}

#[test]
fn a_grenade_bores_into_a_grain_pile_as_far_as_poncelet_says_and_hands_the_pile_the_momentum_it_loses() {
    // The mask flies the shared impact path: each half-pixel segment in sand or soil is a Poncelet strike on its
    // frontal area, and the mask covers the distance that strike was charged for. It must stop where the closed form
    // stops it, never jump there, with every joule it loses booked and the momentum handed to the grains.
    for ground in ["sand", "soil"] {
        for speed in [76.0f32, 241.0] {
            let mut m = Grid::new();
            m.floor("rock", 8);
            block(&mut m, ground, (200, 400), (8, 200));
            let (mut p, k) = level_shot(speed, 100.0);
            let (mut v0, mut end, mut spent, mut push_j, mut strikes) = (None, f32::NAN, 0.0f32, 0.0f32, 0);
            let (mut lost, mut slice, mut handed) = ([0.0f32; 2], [0.0f32; 2], 0.0f32);
            for f in p.fly(&mut m, DT) {
                if let Flown::Round { v0: s0, strike: s, .. } = f {
                    v0.get_or_insert(s0);
                    end = s.end[2].hypot(s.end[3]);
                    spent += s.spent_j;
                    push_j += s.push_j;
                    strikes += 1;
                    for i in 0..2 {
                        lost[i] += s.p_lost[i];
                        slice[i] += s.p_slice[i];
                    }
                    // What the grains were given along the shot (+x), and what the per-pixel cap or no room kept back.
                    handed += s.p_given[0] + s.clipped_ns + s.unhanded_ns;
                }
            }
            assert_eq!(p.flight.owned_units(), p.flight.source_units);
            let n = &p.flight.nades[0];
            let o = n.object.as_ref().unwrap();
            let Motion::Coupled(id) = o.motion else { panic!("{ground} {speed}: not handed over at rest in the pile") };
            let mask = m.body_mask(id).unwrap();
            let mass = o.mass.mass_kg as f32;
            let v0 = v0.expect("no strike");
            let props = m.props(m.table.id(ground).unwrap().0).unwrap();
            let area = std::f32::consts::FRAC_PI_4 * (p.guns[k].diameter_mm * 1e-3).powi(2);
            let expected = poncelet_depth_m(v0, mass, area, props.density_kg_m3, props.impact_pa, jp_play::impact::CD_SOLID);
            // The nose is the forward column of mask cells, whose centre is what meets the pile's face at x 200.
            let nose = n.x + mask.w as f32 - 0.5 - o.mass.com_m[0] as f32 / m.pixel_m();
            let depth = (nose - 200.0) * m.pixel_m();
            println!(
                "{ground} at {speed} m/s: {strikes} strikes, {v0:.2} -> {end:.2} m/s, nose {depth:.4} m in, Poncelet {expected:.4} m; \
                 lost {:.3} of {:.3} N s, slice {:.4}, handed {:.4}; spent {spent:.2} J of {:.2}, push {push_j:.3} J",
                lost[0],
                mass * v0,
                slice[0],
                handed,
                0.5 * mass * v0 * v0
            );
            assert!(end < 0.01, "{ground} {speed}: still moving at {end} m/s");
            // The sweep finds the face to within one half-pixel segment, and charges that whole segment.
            assert!((depth - expected).abs() <= 0.5 * m.pixel_m(), "{ground} {speed}: nose {depth} m in, Poncelet {expected} m");
            assert!(n.y > 99.5 && n.y < 100.5, "{ground} {speed}: the bore left the line of fire, y {}", n.y);
            assert!((spent / (0.5 * mass * (v0 * v0 - end * end)) - 1.0).abs() < 1e-3, "{ground} {speed}: {spent} J booked");
            assert!((lost[0] / (mass * (v0 - end)) - 1.0).abs() < 1e-3 && lost[1].abs() < 0.02 * lost[0], "{ground} {speed}: {lost:?} N s lost");
            // The slice keeps its column's share of the 3D sphere (#166); the grains get all of it, forward.
            assert!(slice[0] > 0.0 && slice[0] < lost[0]);
            assert!((handed / slice[0] - 1.0).abs() < 1e-4, "{ground} {speed}: handed {handed} of {} N s", slice[0]);
            assert!(push_j > 0.0 && push_j < spent, "{ground} {speed}: the push's energy is part of the loss");
        }
    }
}

#[test]
fn an_off_centre_hit_on_a_pile_edge_spins_the_grenade_the_way_the_drag_turns_it() {
    // Level at 76 m/s, one row of the three-cell mask meets the pile: on a pile's top edge the lower row is held back
    // and the nose pitches down (clockwise, negative spin); on an overhang's underside the upper row is, and it pitches
    // up. r x J at the contact, bounded by the work there: the motion after the hit never holds more energy than came in.
    let mut spins = Vec::new();
    for (label, y0, rows, sign) in [("top edge", 100.6f32, (8, 100), -1.0f32), ("underside", 99.4, (100, 200), 1.0)] {
        let mut m = Grid::new();
        m.floor("rock", 8);
        block(&mut m, "sand", (200, 400), rows);
        let (mut p, _) = level_shot(76.0, y0);
        let (mut spent, mut v0) = (0.0, None);
        for f in p.fly(&mut m, DT) {
            if let Flown::Round { v0: s0, strike: s, .. } = f {
                v0.get_or_insert(s0);
                spent += s.spent_j;
            }
        }
        assert_eq!(p.flight.owned_units(), p.flight.source_units);
        let n = &p.flight.nades[0];
        let o = n.object.as_ref().unwrap();
        let (mass, inertia) = (o.mass.mass_kg as f32, o.mass.inertia_kg_m2 as f32);
        let ke0 = 0.5 * mass * v0.expect("no strike").powi(2);
        let after = 0.5 * mass * (n.v[0] * n.v[0] + n.v[1] * n.v[1]) + 0.5 * inertia * o.spin_rad_s * o.spin_rad_s;
        println!("{label}: spin {:.1} rad/s, v {:?}, motion {after:.1} J + spent {spent:.1} J of {ke0:.1} J", o.spin_rad_s, n.v);
        assert!(spent > 0.0, "{label}: never met the pile");
        assert!(o.spin_rad_s * sign > 100.0, "{label}: spin {} rad/s", o.spin_rad_s);
        assert!(after + spent <= ke0 * 1.001, "{label}: {after} J of motion after {spent} J spent from {ke0} J");
        spins.push(o.spin_rad_s);
    }
    // Mirror hits, mirror spins, to within the mask's own raster asymmetry.
    assert!((spins[0] + spins[1]).abs() < 0.1 * spins[1], "{spins:?}");
    // Centred on the face, the same shot barely turns it.
    let mut m = Grid::new();
    m.floor("rock", 8);
    block(&mut m, "sand", (200, 400), (8, 200));
    let (mut p, _) = level_shot(76.0, 100.0);
    p.fly(&mut m, DT);
    let centred = p.flight.nades[0].object.as_ref().unwrap().spin_rad_s;
    assert!(centred.abs() < 0.02 * spins[1].abs(), "centred hit spun {centred} rad/s");
}
