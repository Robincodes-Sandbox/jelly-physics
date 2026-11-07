//! pixel-game-4#272: the loader of data/machines.toml, built from the parts and driven by its intent.
use super::*;
use jp_bodies::{Bodies, Intent};
use jp_materials::{Settings, Table};
use jp_world::{FLAG_ANCHORED, Pixel, World};

/// x10's world: 15 cm pixels.
fn x10() -> (Table, Settings) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m) = (0.15, 0.15);
    (table, settings)
}

/// Rock `cols` wide whose top at column x is `top(x)` pixels.
fn ground(table: &Table, cols: i32, top: impl Fn(i32) -> i32) -> World {
    let mut world = World::default();
    let rock = table.id("rock").unwrap();
    for x in 0..cols {
        for y in 0..top(x) {
            world.set_pixel(x, y, Pixel { material: rock, flags: FLAG_ANCHORED, ..Default::default() });
        }
    }
    world
}

fn run(b: &mut Bodies, world: &World, table: &Table, settings: &Settings, seconds: f32, mut each: impl FnMut(&Bodies, f32)) {
    let dt = 1.0 / settings.tick_hz as f32;
    for k in 0..(seconds / dt).round() as u32 {
        b.step(world, table, settings, dt);
        each(b, (k + 1) as f32 * dt);
    }
}

fn veh_share(b: &Bodies) -> f64 {
    b.vehicles()[0].share
}

fn arm_rate(spec: &MachineSpec) -> f32 {
    spec.joints.iter().find_map(|j| if let JointKind::Arm(a) = j.kind { Some(a.rate_rad_s) } else { None }).unwrap()
}

#[test]
fn the_data_reads_and_names_the_loader() {
    assert_eq!(check(MACHINES_TOML), Ok(kinds().len()));
    assert!(kinds().contains(&"Loader"));
    let l = machine("Loader").unwrap();
    assert!((l.mass_kg() - 5_500.0).abs() < 1e-9, "loader {} kg", l.mass_kg());
    assert!(machine("Bulldozer").is_err());
    let bad = MACHINES_TOML.replace("b = \"bucket\"", "b = \"scoop\"");
    assert!(check(&bad).unwrap_err().contains("names no part"));
    let two_kinds = MACHINES_TOML.replace("wheel = true", "wheel = true\nweld = { strength_n = 1.0 }");
    assert!(check(&two_kinds).is_err());
}

/// Every part's rigid mass is the slice's share of its row's, and the parts sum to the machine's.
#[test]
fn the_loader_carries_exactly_the_slices_mass() {
    let (table, settings) = x10();
    let spec = machine("Loader").unwrap();
    let mut b = Bodies::default();
    let v = b.add_machine(&table, &settings, &spec, 10.0, 1.5, 1.0).unwrap();
    let veh = b.vehicles().iter().find(|x| x.id == v).unwrap().clone();
    let share = f64::from(settings.pixel_size_m) / spec.depth_m;
    let parts: Vec<u32> = std::iter::once(veh.hull).chain(veh.stations.iter().copied()).chain(veh.gun).collect();
    assert_eq!(parts.len(), spec.parts.len());
    // The vehicle's order: the chassis, the stations (wheels and welded parts), the arm.
    let mut want: Vec<f64> = spec.parts.iter().map(|p| p.mass_kg * share).collect();
    let mut got: Vec<f64> = parts.iter().map(|id| b.get(*id).unwrap().0.mass.mass_kg).collect();
    want.sort_by(f64::total_cmp);
    got.sort_by(f64::total_cmp);
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() < 1e-9 * w, "a part of {g} kg, not {w}");
    }
    let total: f64 = parts.iter().map(|id| b.get(*id).unwrap().0.mass.mass_kg).sum();
    assert!((total - 5_500.0 * share).abs() < 1e-6, "slice {total} kg");
    assert!((veh.weight_n - 5_500.0 * share * f64::from(settings.gravity_m_s2)).abs() < 1e-6);
}

/// On flat rock, full throttle: the loader gets to its governed 20 km/h and holds it, and off the throttle the brakes
/// stop it.
#[test]
fn on_flat_rock_the_loader_reaches_its_governed_speed_and_stops() {
    let (table, settings) = x10();
    let world = ground(&table, 900, |_| 10);
    let spec = machine("Loader").unwrap();
    let mut b = Bodies::default();
    let v = b.add_machine(&table, &settings, &spec, 6.0, 1.5, 1.0).unwrap();
    run(&mut b, &world, &table, &settings, 1.0, |_, _| {});
    b.command(v, Intent { throttle: 1.0, ..Intent::default() });
    let hull = b.vehicles()[0].hull;
    let (mut top, mut at_5) = (0.0f32, 0.0f32);
    run(&mut b, &world, &table, &settings, 12.0, |b, t| {
        let p = b.get(hull).unwrap().1;
        top = top.max(p.vx_m_s);
        if (t - 5.0).abs() < 1e-3 {
            at_5 = p.vx_m_s;
        }
    });
    let p = b.get(hull).unwrap().1;
    let gov = spec.drive.governed_m_s as f32;
    println!("loader on flat: {at_5:.2} m/s at 5 s, {:.2} m/s at 12 s (top {top:.2}), governed {gov:.2}; x {:.1} m", p.vx_m_s, p.x_m);
    assert!(p.vx_m_s > 0.95 * gov && top < 1.05 * gov, "{} m/s against {gov}", p.vx_m_s);
    b.command(v, Intent::default());
    run(&mut b, &world, &table, &settings, 3.0, |_, _| {});
    let p = b.get(hull).unwrap().1;
    assert!(p.vx_m_s.abs() < 0.05, "still {} m/s braked", p.vx_m_s);
}

/// Up a 25% grade (14 degrees) from a run on the flat at full throttle, the bucket carried up: the loader climbs it
/// to the top, slower than on the flat. The ground is pixels, so the grade is a stair of 15 cm steps every 60 cm.
#[test]
fn the_loader_climbs_a_twenty_five_percent_grade() {
    let (table, settings) = x10();
    // Flat to 18 m, up 25% to 45 m, 6.75 m higher, then flat.
    let world = ground(&table, 1200, |x| match x {
        ..120 => 10,
        120..300 => 10 + (f64::from(x - 120) * 0.25).round() as i32,
        _ => 55,
    });
    let spec = machine("Loader").unwrap();
    let mut b = Bodies::default();
    let v = b.add_machine(&table, &settings, &spec, 6.0, 1.5, 1.0).unwrap();
    let up = Some(35.0 * jp_base::dmath::DEG);
    b.command(v, Intent { lay_to: up, ..Intent::default() });
    run(&mut b, &world, &table, &settings, 3.0, |_, _| {});
    b.command(v, Intent { throttle: 1.0, lay_to: up, ..Intent::default() });
    let hull = b.vehicles()[0].hull;
    let (mut on_grade, mut top_at) = (Vec::new(), None);
    run(&mut b, &world, &table, &settings, 45.0, |b, t| {
        let Some((_, p)) = b.get(hull) else { return };
        if p.x_m > 20.0 && p.x_m < 40.0 {
            on_grade.push(p.vx_m_s.hypot(p.vy_m_s));
        }
        if top_at.is_none() && p.x_m > 48.0 && p.y_m > 8.5 {
            top_at = Some(t);
        }
    });
    let mean = on_grade.iter().sum::<f32>() / on_grade.len().max(1) as f32;
    println!("loader up 25%: over the top at {top_at:?} s; {mean:.2} m/s on the grade");
    assert!(top_at.is_some(), "never got over the top");
    assert!(mean > 0.3 && mean < 0.8 * spec.drive.governed_m_s as f32, "{mean} m/s on the grade");
}

/// The boom laid to an angle by the intent reaches it at its rate within a degree and holds it, and an angle past its
/// limit stops at the limit; facing -x the same.
#[test]
fn the_boom_reaches_its_ordered_angle_and_holds_it() {
    let (table, settings) = x10();
    let world = ground(&table, 300, |_| 10);
    let spec = machine("Loader").unwrap();
    let deg = jp_base::dmath::DEG;
    for facing in [1.0, -1.0] {
        let mut b = Bodies::default();
        let v = b.add_machine(&table, &settings, &spec, 20.0, 1.5, facing).unwrap();
        run(&mut b, &world, &table, &settings, 1.0, |_, _| {});
        let want = 30.0 * deg;
        b.command(v, Intent { lay_to: Some(want), ..Intent::default() });
        let mut reached = None;
        run(&mut b, &world, &table, &settings, 4.0, |b, t| {
            let (_, now) = b.machine(v).unwrap().arm.unwrap();
            if reached.is_none() && (now - want).abs() < deg {
                reached = Some(t);
            }
        });
        let (ordered, now) = b.machine(v).unwrap().arm.unwrap();
        println!("boom facing {facing}: ordered {:.2} deg, at {:.2} deg, within a degree at {reached:?} s", ordered / deg, now / deg);
        assert!((ordered - want).abs() < 1e-5 && (now - want).abs() < deg, "at {now}");
        let rate = arm_rate(&spec);
        assert!(reached.is_some_and(|t| t > 0.8 * want / rate && t < want / rate + 1.0), "reached at {reached:?}");
        b.command(v, Intent { lay_to: Some(1.5), ..Intent::default() });
        run(&mut b, &world, &table, &settings, 4.0, |_, _| {});
        let (ordered, now) = b.machine(v).unwrap().arm.unwrap();
        println!("boom facing {facing} ordered past its limit: ordered {:.2} deg, at {:.2} deg", ordered / deg, now / deg);
        assert!((ordered - 45.0 * deg).abs() < 1e-5 && (now - ordered).abs() < 1.5 * deg, "high limit: at {now}");
    }
}

/// The bucket's weld: struck at its pins it lets go and the bucket leaves the machine's parts; overloaded (a weld weaker
/// than the bucket's own weight) it lets go on its own.
#[test]
fn the_bucket_weld_breaks_when_struck_or_overloaded() {
    let (table, settings) = x10();
    let world = ground(&table, 300, |_| 10);
    let spec = machine("Loader").unwrap();
    let mut b = Bodies::default();
    let v = b.add_machine(&table, &settings, &spec, 20.0, 1.5, 1.0).unwrap();
    run(&mut b, &world, &table, &settings, 1.0, |_, _| {});
    let state = b.machine(v).unwrap();
    assert_eq!((state.welds, state.broken), (1, 0));
    let held_n = state.weld_n[0];
    let bucket_n = 350.0 * veh_share(&b) * f64::from(settings.gravity_m_s2);
    let veh = b.vehicles()[0].clone();
    let strength = 150_000.0 * veh.share;
    let boom = veh.gun.unwrap();
    let bucket = *veh.stations.last().unwrap();
    // The pins: the boom's end, in the world.
    let (_, p) = b.get(boom).unwrap();
    let local = [veh.lay.trunnion[0] + veh.lay.barrel_m, veh.lay.trunnion[1]];
    let at = [p.x_m + local[0] * p.cos - local[1] * p.sin, p.y_m + local[0] * p.sin + local[1] * p.cos];
    let s = settings.pixel_size_m;
    let points: Vec<[f32; 2]> = (-4..=4).flat_map(|i| (-4..=4).map(move |j| [at[0] + i as f32 * s * 0.5, at[1] + j as f32 * s * 0.5])).collect();
    b.damage(&table, &settings, boom, &points).unwrap();
    let state = b.machine(v).unwrap();
    println!(
        "bucket weld held {held_n:.0} N of {strength:.0} N at rest (the bucket weighs {bucket_n:.0} N); struck at the pins: {} of {} broken",
        state.broken, state.welds
    );
    assert!(f64::from(held_n) > 0.4 * bucket_n && f64::from(held_n) < 2.5 * bucket_n && f64::from(held_n) < strength, "{held_n} N for a {bucket_n} N bucket");
    assert_eq!(state.broken, 1);
    assert!(!b.vehicles()[0].stations.contains(&bucket), "the bucket is still a part");

    let mut weak = spec.clone();
    for j in &mut weak.joints {
        if let JointKind::Weld { strength_n } | JointKind::Tilt { strength_n, .. } = &mut j.kind {
            *strength_n = 100.0;
        }
    }
    let mut b = Bodies::default();
    let v = b.add_machine(&table, &settings, &weak, 20.0, 1.5, 1.0).unwrap();
    run(&mut b, &world, &table, &settings, 1.0, |_, _| {});
    assert_eq!(b.machine(v).unwrap().broken, 1, "a 100 N weld held a 350 kg bucket");
}
