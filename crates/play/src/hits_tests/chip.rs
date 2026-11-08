//! pixel-game-4#295: a one pixel chip, made by a hit beside the body it came from, just above the ground, met by the
//! main gun's round. In the viewer's duel at cpuerr=0.3 the 62.5 g round, turned inside the turret, came down through
//! it at 630 m/s into a 0.0998 kg chip under it. The chip's normal, from its open cells, pointed down, along the
//! round's path: `meet` took that for a glance and turned the round back up, and the chip took 60.7 N s, 608 m/s,
//! held to rapier's 400 m/s cap the next tick, and the runaway guard paused the page. `through_the_body_beside_it`
//! rebuilds that; `by_the_ground` holds the free-body limit a chip met from its open side takes (ADR 0118).

use super::*;
use jp_world::{FLAG_ANCHORED, Pixel, World};

/// The ground's top, world pixels.
const GROUND_PX: i32 = 20;

/// Basalt anchored below `GROUND_PX` for the rigid step, as the matter's ground in `Open` is for the march.
fn ground(table: &Table, cols: i32) -> World {
    let mut world = World::default();
    let basalt = table.id("basalt").unwrap();
    for x in 0..cols {
        for y in 0..GROUND_PX {
            world.set_pixel(x, y, Pixel { material: basalt, flags: FLAG_ANCHORED, ..Default::default() });
        }
    }
    world
}

/// The viewer's runaway guard on bodies, m/s: viewer.js `RUNAWAY_M_S` at its `SCALE` of 2.5.
const GUARD_M_S: f32 = 30.0 * 2.5;

/// The fastest any point of any body moves, m/s: its centre's speed and its spin times its mask's diagonal.
fn fastest(b: &Bodies, s: f32) -> f32 {
    b.iter().map(|(x, p)| p.vx_m_s.hypot(p.vy_m_s) + p.spin_rad_s.abs() * (x.mask.w as f32).hypot(x.mask.h as f32) * s).fold(0.0, f32::max)
}

/// A 10 pixel steel bar lying two pixels above the ground at the viewer's 3.75 cm pixels, each pixel `units` (None:
/// full steel), struck at its second pixel, a tick later: the open matter, the ground, the settings, and the one pixel
/// chip the strike cut off its end, with the bar beside it.
fn chip_by_the_ground(units: Option<u64>) -> (Open, World, Settings, u32) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m) = (0.0375, 0.0375);
    let s = settings.pixel_size_m;
    let world = ground(&table, 400);
    let dt = 1.0 / settings.tick_hz as f32;
    let steel = table.id("steel").unwrap();
    let mut bodies = Bodies::default();
    let mut mask = Mask::filled(10, 1, steel, |_, _| 0);
    mask.units = units.map(|u| vec![u; 10]);
    let bar = bodies.add(&table, &settings, mask, 100.0 * s, (GROUND_PX + 2) as f32 * s, Launch::default()).unwrap();
    bodies.step(&world, &table, &settings, dt);
    let mut m = Open { table: table.clone(), bodies, s, ground_px: GROUND_PX, damage: Some(settings.clone()) };
    let (_, p) = m.bodies.get(bar).unwrap();
    let d = m.body_damage(bar, &[[p.x_m / s + 1.5, p.y_m / s + 0.5]]).expect("the bar is struck");
    // The bar's end, cut off by the strike: a one pixel chip with the struck pixel's chip and the bar beside it.
    let ones = d.debris.iter().filter_map(|&(id, _)| m.bodies.get(id).filter(|(b, _)| b.mask.w * b.mask.h == 1).map(|(_, p)| (id, p.x_m)));
    let chip = ones.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id).expect("a one pixel chip");
    // A tick old, as the duel's chip was three.
    m.bodies.step(&world, &table, &settings, dt);
    assert!(m.bodies.get(bar).is_some(), "the bar it came from is still beside it");
    (m, world, settings, chip)
}

/// The fastest any body moves over the second after, stepped on the ground, m/s.
fn worst_over_a_second(m: &mut Open, world: &World, settings: &Settings) -> f32 {
    let dt = 1.0 / settings.tick_hz as f32;
    let mut worst = fastest(&m.bodies, m.s);
    for _ in 0..settings.tick_hz {
        m.bodies.step(world, &m.table, settings, dt);
        worst = worst.max(fastest(&m.bodies, m.s));
    }
    worst
}

/// The duel's situation: the viewer's 62.5 g round (the rifle at the viewer's world scale of 2.5) at the 630 m/s it
/// had comes into a chip of the duel's 0.0998 kg through the bar beside it, down and to the left as it came through
/// the turret. The chip's normal faces along the round's path, so the round meets the chip's near face square (steel:
/// it bores through), and the chip is given exactly what the round lost. Its struck-out pixel, at 196 m/s, flies on
/// as a fragment with the chip's units and that momentum (`throw`), and every body stays under a tenth of rapier's
/// `max_speed_m_s` and under the viewer's runaway guard over the next second. Before, the round was turned back
/// along the normal and the chip moved at the speed cap.
#[test]
fn a_round_coming_into_a_one_pixel_chip_through_the_body_beside_it_does_not_throw_it() {
    // The duel's chip, kg: a turret pixel, its slice's share of the turret's mass.
    const DUEL_CHIP_KG: f64 = 0.099837038;
    let (mut m, world, settings, chip) = chip_by_the_ground(Some((DUEL_CHIP_KG / jp_bodies::KG_PER_UNIT).round() as u64));
    let (s, dt) = (m.s, 1.0 / settings.tick_hz as f32);
    let (chip_kg, p) = m.bodies.get(chip).map(|(b, p)| (b.mass.mass_kg, p)).unwrap();
    assert!((chip_kg - DUEL_CHIP_KG).abs() < 1e-6, "the chip is the duel's mass: {chip_kg} kg");
    let chip_v = [p.vx_m_s, p.vy_m_s];

    let mut play = Play::new(7).unwrap();
    play.at_scale(2.5).unwrap();
    let row = guns::index(&play.guns, "rifle").unwrap();
    play.fire(row, 1.0 / s, 0.75 / s, 0.0);
    let mut r = play.flight.rounds[0].clone();
    // The duel's velocity at the chip, m/s, from the instrumented viewer.
    let v_in = [-379.54892f32, -503.13736];
    // At the chip's right face, the bar's side, half a pixel up: the march's first step is in the chip.
    let (cx, cy) = (p.x_m / s + 0.5 * (p.cos - p.sin), p.y_m / s + 0.5 * (p.sin + p.cos));
    (r.x, r.y, r.v, r.host) = (cx + 0.5 + 0.05, cy + 0.2, v_in, None);
    let speed = v_in[0].hypot(v_in[1]);
    let first = m.body_hit(r.x + v_in[0] / speed / 2.0, r.y + v_in[1] / speed / 2.0).expect("the chip is the first step");
    assert_eq!(first.id, chip);
    assert!(first.normal[0] * v_in[0] + first.normal[1] * v_in[1] > 0.0, "the chip's normal faces along the path: {:?}", first.normal);
    let (kg, units) = (r.mass_kg, (chip_kg / jp_bodies::KG_PER_UNIT).round() as u64);
    let mut st = Strike::default();
    let met = meet(&mut m, &mut Draws::new(3), &mut r, dt, &mut st).expect("the chip is met");
    assert_eq!(met.body, chip, "{met:?}");
    assert!(met.bored_m > 0.0 && !met.stopped && met.holed == 1, "square on steel, the round bores through it: {met:?}");
    let gave = [kg * (v_in[0] - r.v[0]), kg * (v_in[1] - r.v[1])];
    assert_eq!(met.p_ns, gave, "the chip was given what the round lost");
    // Its struck-out pixel, too fast for a body, flies on as a fragment with its units and the momentum it was given.
    assert!(m.bodies.get(chip).is_none() && st.thrown.len() == 1, "the chip's pixel is thrown: {:?}", st.thrown);
    let f = &st.thrown[0];
    println!("{met:?}: the round left at {:?} m/s; the chip, given {gave:?} N s, flies on at {:?} m/s", r.v, f.v);
    assert_eq!(f.mass_units, units, "the fragment keeps the chip's units");
    for k in 0..2 {
        let p = f.mass_kg * f.v[k] - chip_kg as f32 * chip_v[k];
        assert!((p - gave[k]).abs() <= 1e-3 * kg * speed, "axis {k}: the fragment took {p} N s, the round lost {}", gave[k]);
    }

    let cap = settings.bodies.max_speed_m_s;
    let worst = worst_over_a_second(&mut m, &world, &settings);
    println!("fastest body over the second after: {worst:.2} m/s (cap {cap}, guard {GUARD_M_S})");
    assert!(worst < 0.1 * cap && worst < GUARD_M_S, "a body reached {worst} m/s");
}

/// A 10 pixel steel bar lying two pixels above the ground at the viewer's 3.75 cm pixels is struck, leaving 1 pixel
/// chips beside it; the x10 rifle's 4 kg round comes down on the end one from its open side at 15 m/s and stops in it.
/// Momentum is kept (the chip and the round's lodged pixel carry what the round had, to 1e-3), the chip takes no more
/// than the two meeting free can share (`m u / (1 + m/M')`, to 1e-3), and over the next second on the ground every
/// body stays under a tenth of rapier's `max_speed_m_s` and under the viewer's runaway guard. Before ADR 0118 the chip
/// took the 60 N s the round lost and moved at 145 m/s.
#[test]
fn a_round_stopping_in_a_one_pixel_chip_by_the_ground_does_not_throw_it() {
    let (mut m, world, settings, chip) = chip_by_the_ground(None);
    let (s, dt) = (m.s, 1.0 / settings.tick_hz as f32);
    let (chip_kg, at, chip_v) = {
        let (b, p) = m.bodies.get(chip).unwrap();
        (b.mass.mass_kg as f32, [p.x_m / s + 0.5, p.y_m / s + 0.5], [p.vx_m_s, p.vy_m_s])
    };
    let mut play = Play::new(7).unwrap();
    play.at_scale(10.0).unwrap();
    let row = guns::index(&play.guns, "rifle").unwrap();
    play.fire(row, 1.0 / s, 0.75 / s, 0.0);
    let mut r = play.flight.rounds[0].clone();
    // Down onto it from the open side at 45 degrees, square enough to its face not to glance.
    let v = 15.0 * std::f32::consts::FRAC_1_SQRT_2;
    (r.x, r.y, r.v, r.host) = (at[0] - 1.2, at[1] + 1.2, [v, -v], None);
    let (kg, v_in) = (r.mass_kg, r.v);
    let bodies_before: Vec<u32> = m.bodies.iter().map(|(b, _)| b.id).collect();
    let met = meet(&mut m, &mut Draws::new(3), &mut r, dt, &mut Strike::default()).expect("the chip is met");
    assert_eq!(met.body, chip, "{met:?}");
    assert!(met.stopped && met.lodged > 0, "the round stops in the chip and leaves its matter: {met:?}");

    // What the round had is now the chip's and its lodged pixel's.
    let p_now = m
        .bodies
        .iter()
        .filter(|(b, _)| b.id == chip || !bodies_before.contains(&b.id))
        .fold([0.0f64; 2], |a, (b, p)| [a[0] + b.mass.mass_kg * f64::from(p.vx_m_s), a[1] + b.mass.mass_kg * f64::from(p.vy_m_s)]);
    let p_had = [f64::from(kg * v_in[0] + chip_kg * chip_v[0]), f64::from(kg * v_in[1] + chip_kg * chip_v[1])];
    let size = p_had[0].hypot(p_had[1]);
    for k in 0..2 {
        assert!((p_now[k] - p_had[k]).abs() <= 1e-3 * size, "axis {k}: {} N s of the round's {}", p_now[k], p_had[k]);
    }
    let (_, q) = m.bodies.get(chip).unwrap();
    let took = f64::from(chip_kg) * f64::from(q.vx_m_s - chip_v[0]).hypot(f64::from(q.vy_m_s - chip_v[1]));
    let u = (v_in[0] - chip_v[0]).hypot(v_in[1] - chip_v[1]);
    let shared = f64::from(kg * u) / (1.0 + f64::from(kg / chip_kg));
    println!(
        "chip {chip_kg:.4} kg met at {:.1} m/s by {kg} kg: took {took:.3} N s, at most {shared:.3}; it moves at {:.2} m/s",
        v_in[0].hypot(v_in[1]),
        f64::from(q.vx_m_s).hypot(f64::from(q.vy_m_s))
    );
    assert!(took <= shared * (1.0 + 1e-3), "the chip took {took} N s, more than the {shared} two free masses share");

    let cap = settings.bodies.max_speed_m_s;
    let worst = worst_over_a_second(&mut m, &world, &settings);
    println!("fastest body over the second after: {worst:.2} m/s (cap {cap}, guard {GUARD_M_S})");
    assert!(worst < 0.1 * cap && worst < GUARD_M_S, "a body reached {worst} m/s");
}
