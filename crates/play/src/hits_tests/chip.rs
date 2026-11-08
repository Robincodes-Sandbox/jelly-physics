//! pixel-game-4#295: a one pixel chip, made by a hit beside the body it came from, just above the ground, met by the
//! main gun's round. In the viewer's duel at cpuerr=0.3 the round bored the barrel twice, bounced off the ground, came
//! back down at about 15 m/s and stopped in a 0.1 kg chip, which took all the 60.7 N s it lost: 608 m/s, held to
//! rapier's 400 m/s cap the next tick, and the runaway guard paused the page.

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

/// The fastest any point of any body moves, m/s: its centre's speed and its spin times its mask's diagonal.
fn fastest(b: &Bodies, s: f32) -> f32 {
    b.iter().map(|(x, p)| p.vx_m_s.hypot(p.vy_m_s) + p.spin_rad_s.abs() * (x.mask.w as f32).hypot(x.mask.h as f32) * s).fold(0.0, f32::max)
}

/// A 10 pixel steel bar lying two pixels above the ground at the viewer's 3.75 cm pixels is struck, leaving 1 pixel
/// chips beside it; the main gun's 4 kg round comes down on the end one at 15 m/s and stops in it. Momentum is kept (the chip
/// and the round's lodged pixel carry what the round had, to 1e-3), the chip takes no more than the two meeting free
/// can share (`m u / (1 + m/M')`, to 1e-3), and over the next second on the ground every body stays under a tenth of
/// rapier's `max_speed_m_s` and under the viewer's runaway guard (30 m/s at its scale of 2.5, 75 m/s).
#[test]
fn a_round_stopping_in_a_one_pixel_chip_by_the_ground_does_not_throw_it() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m) = (0.0375, 0.0375);
    let s = settings.pixel_size_m;
    let world = ground(&table, 400);
    let dt = 1.0 / settings.tick_hz as f32;
    let steel = table.id("steel").unwrap();
    let mut bodies = Bodies::default();
    let bar = bodies.add(&table, &settings, Mask::filled(10, 1, steel, |_, _| 0), 100.0 * s, (GROUND_PX + 2) as f32 * s, Launch::default()).unwrap();
    bodies.step(&world, &table, &settings, dt);
    let mut m = Open { table: table.clone(), bodies, s, ground_px: GROUND_PX, damage: Some(settings.clone()) };
    let (_, p) = m.bodies.get(bar).unwrap();
    let d = m.body_damage(bar, &[[p.x_m / s + 1.5, p.y_m / s + 0.5]]).expect("the bar is struck");
    // The bar's end, cut off by the strike: a one pixel chip with the struck pixel's chip and the bar beside it.
    let ones = d.debris.iter().filter_map(|&(id, _)| m.bodies.get(id).filter(|(b, _)| b.mask.w * b.mask.h == 1).map(|(_, p)| (id, p.x_m)));
    let chip = ones.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id).expect("a one pixel chip");
    // A tick old, as the duel's chip was three.
    m.bodies.step(&world, &table, &settings, dt);
    let (chip_kg, at, chip_v) = {
        let (b, p) = m.bodies.get(chip).unwrap();
        (b.mass.mass_kg as f32, [p.x_m / s + 0.5, p.y_m / s + 0.5], [p.vx_m_s, p.vy_m_s])
    };
    assert!(m.bodies.get(bar).is_some(), "the bar it came from is still beside it");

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

    let (cap, guard) = (settings.bodies.max_speed_m_s, 30.0 * 2.5);
    let mut worst = fastest(&m.bodies, s);
    for _ in 0..settings.tick_hz {
        m.bodies.step(&world, &table, &settings, dt);
        worst = worst.max(fastest(&m.bodies, s));
    }
    println!("fastest body over the second after: {worst:.2} m/s (cap {cap}, guard {guard})");
    assert!(worst < 0.1 * cap && worst < guard, "a body reached {worst} m/s");
}
