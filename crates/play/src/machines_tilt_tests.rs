//! pixel-game-4#301: the Loader's bucket on its tilt, crowded and tipped by its own servo, and the boom's and the
//! bucket's servos feeling a load in it.
use super::*;
use jp_bodies::{Bodies, Intent};
use jp_materials::{Settings, Table};
use jp_world::{FLAG_ANCHORED, Pixel, World};

fn x10() -> (Table, Settings) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m) = (0.15, 0.15);
    (table, settings)
}

fn flat(table: &Table) -> World {
    let mut world = World::default();
    let rock = table.id("rock").unwrap();
    for x in 0..300 {
        for y in 0..10 {
            world.set_pixel(x, y, Pixel { material: rock, flags: FLAG_ANCHORED, ..Default::default() });
        }
    }
    world
}

fn run(b: &mut Bodies, world: &World, table: &Table, settings: &Settings, seconds: f32, mut each: impl FnMut(&mut Bodies, f32)) {
    let dt = 1.0 / settings.tick_hz as f32;
    for k in 0..(seconds / dt).round() as u32 {
        each(b, (k + 1) as f32 * dt);
        b.step(world, table, settings, dt);
    }
}

fn tilt_spec(spec: &MachineSpec) -> jp_bodies::ArmSpec {
    spec.joints.iter().find_map(|j| if let JointKind::Tilt { arm, .. } = j.kind { Some(arm) } else { None }).unwrap()
}

/// The bucket tilted to an angle by the intent reaches it at its rate within two degrees and holds it, an angle past
/// its limit stops at the limit, and facing -x the same; the boom's order stands meanwhile.
#[test]
fn the_bucket_tilts_to_its_ordered_angle_at_its_rate() {
    let (table, settings) = x10();
    let world = flat(&table);
    let spec = machine("Loader").unwrap();
    let t = tilt_spec(&spec);
    let deg = jp_base::dmath::DEG;
    for facing in [1.0, -1.0] {
        let mut b = Bodies::default();
        let v = b.add_machine(&table, &settings, &spec, 20.0, 1.5, facing).unwrap();
        b.command(v, Intent { lay_to: Some(20.0 * deg), ..Intent::default() });
        run(&mut b, &world, &table, &settings, 2.5, |_, _| {});
        let want = -60.0 * deg;
        b.command(v, Intent { lay_to: Some(20.0 * deg), tilt_to: Some(want), ..Intent::default() });
        let mut reached = None;
        run(&mut b, &world, &table, &settings, 4.0, |b, t| {
            let (_, now) = b.machine(v).unwrap().tilt.unwrap();
            if reached.is_none() && (now - want).abs() < 2.0 * deg {
                reached = Some(t);
            }
        });
        let st = b.machine(v).unwrap();
        let (ordered, now) = st.tilt.unwrap();
        println!(
            "tilt facing {facing}: ordered {:.2} deg, at {:.2} deg, within two degrees at {reached:?} s; boom {:.2} deg",
            ordered / deg,
            now / deg,
            st.arm.unwrap().1 / deg
        );
        assert!((ordered - want).abs() < 1e-5 && (now - want).abs() < 2.0 * deg, "at {now}");
        assert!(reached.is_some_and(|s| s > 0.8 * want.abs() / t.rate_rad_s && s < want.abs() / t.rate_rad_s + 1.0), "reached at {reached:?}");
        assert!((st.arm.unwrap().1 - 20.0 * deg).abs() < 2.0 * deg, "the boom moved");
        b.command(v, Intent { lay_to: Some(20.0 * deg), tilt_to: Some(3.0), ..Intent::default() });
        run(&mut b, &world, &table, &settings, 6.0, |_, _| {});
        let (ordered, now) = b.machine(v).unwrap().tilt.unwrap();
        println!("tilt facing {facing} ordered past its limit: ordered {:.2} deg, at {:.2} deg", ordered / deg, now / deg);
        assert!((ordered - t.max_rad).abs() < 1e-5 && (now - ordered).abs() < 2.0 * deg, "high limit: at {now}");
    }
}

/// A load pressed down on the bucket's floor, as the matter in it presses (ADR 0042), is felt by both servos: the
/// boom's holding torque rises by about the load's moment about the boom's pivot and the bucket's by its moment about
/// the pins, and the machine still holds the bucket where it was ordered.
#[test]
fn a_load_in_the_bucket_raises_the_boom_and_tilt_torques_by_its_moment() {
    let (table, settings) = x10();
    let world = flat(&table);
    let spec = machine("Loader").unwrap();
    let deg = jp_base::dmath::DEG;
    let hold = Intent { lay_to: Some(20.0 * deg), tilt_to: Some(10.0 * deg), ..Intent::default() };
    let settle = |load_n: f32| {
        let mut b = Bodies::default();
        let v = b.add_machine(&table, &settings, &spec, 20.0, 1.5, 1.0).unwrap();
        b.command(v, hold);
        let veh = b.vehicles()[0].clone();
        let (bucket, boom) = (*veh.stations.last().unwrap(), veh.gun.unwrap());
        // The boom's pivot and the bucket's pins, in the boom's frame.
        let (pivot, pins) = (veh.lay.trunnion, [veh.lay.trunnion[0] + veh.lay.barrel_m, veh.lay.trunnion[1]]);
        let (mut arm_nm, mut tilt_nm, mut moments) = (0.0f32, 0.0f32, (0.0f32, 0.0f32));
        let n = 30;
        run(&mut b, &world, &table, &settings, 4.0 + n as f32 / settings.tick_hz as f32, |b, t| {
            // The load's point: the bucket's floor, mid-way between its back and its lip, in its own frame.
            let (bd, p) = b.get(bucket).unwrap();
            let s = settings.pixel_size_m;
            let local = [0.6 * bd.mask.w as f32 * s, 0.35];
            b.add_force(bucket, local, [0.0, -load_n]);
            if t > 4.0 {
                let st = b.machine(v).unwrap();
                arm_nm += st.arm_nm / n as f32;
                tilt_nm += st.tilt_nm / n as f32;
                let at = [p.x_m + local[0] * p.cos - local[1] * p.sin, p.y_m + local[0] * p.sin + local[1] * p.cos];
                let (_, q) = b.get(boom).unwrap();
                let world_x = |l: [f32; 2]| q.x_m + l[0] * q.cos - l[1] * q.sin;
                moments.0 += (at[0] - world_x(pivot)) * load_n / n as f32;
                moments.1 += (at[0] - world_x(pins)) * load_n / n as f32;
            }
        });
        let st = b.machine(v).unwrap();
        (arm_nm, tilt_nm, moments, st.arm.unwrap().1, st.tilt.unwrap().1)
    };
    let (arm0, tilt0, _, _, _) = settle(0.0);
    // 150 kg of sand in the slice, about what the bucket's 31 pixels hold.
    let load_n = 150.0 * settings.gravity_m_s2;
    let (arm1, tilt1, (m_arm, m_tilt), boom_now, tilt_now) = settle(load_n);
    println!(
        "empty: boom {arm0:.0} N m, tilt {tilt0:.0} N m; {load_n:.0} N in the bucket: boom {arm1:.0} N m (+{:.0}, its moment {m_arm:.0}), tilt {tilt1:.0} N m (+{:.0}, its moment {m_tilt:.0}); held at {:.1} / {:.1} deg",
        arm1 - arm0,
        tilt1 - tilt0,
        boom_now / deg,
        tilt_now / deg
    );
    assert!(arm1 - arm0 > 0.8 * m_arm && arm1 - arm0 < 1.2 * m_arm, "the boom felt {} N m of {m_arm}", arm1 - arm0);
    assert!(tilt1 - tilt0 > 0.7 * m_tilt && tilt1 - tilt0 < 1.3 * m_tilt, "the tilt felt {} N m of {m_tilt}", tilt1 - tilt0);
    assert!((boom_now - 20.0 * deg).abs() < 3.0 * deg && (tilt_now - 10.0 * deg).abs() < 3.0 * deg, "the load moved them");
}
