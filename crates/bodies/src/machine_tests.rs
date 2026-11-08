//! pixel-game-4#272: the machine parts (machine.rs) and the machines built from them.
use super::*;
use jp_base::hash::StateHasher;

pub(crate) fn flat(table: &Table, rows: i32, cols: i32) -> World {
    let mut world = World::default();
    let rock = table.id("rock").unwrap();
    for x in 0..cols {
        for y in 0..rows {
            world.set_pixel(x, y, jp_world::Pixel { material: rock, flags: FLAG_ANCHORED, ..Default::default() });
        }
    }
    world
}

pub(crate) fn x10() -> (Table, Settings) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m) = (0.15, 0.15);
    (table, settings)
}

/// The tank built through the machine parts is the tank it was: driven on rock for 3 s with the gun laid up, every
/// part's pose and motion hash to what they did before the parts were taken out of vehicle.rs
/// (train at 50ea97e0, re-pinned at the merge: train's own changes since 0ffd8ee4 moved it, and the same test on train
/// without the machine parts gives this hash; re-pinned for the footprint strip on the hull mask, #258, whose poses
/// hash as they did, TANK_POSE_HASH).
#[test]
fn the_tank_is_bit_for_bit_the_tank_it_was() {
    let (table, settings) = x10();
    let world = flat(&table, 10, 400);
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 15.0, 1.5, 1.0).unwrap();
    let dt = 1.0 / settings.tick_hz as f32;
    for k in 0..180 {
        if k == 30 {
            b.steer(v, 1.0, 1.0);
        }
        b.step(&world, &table, &settings, dt);
    }
    let mut h = StateHasher::default();
    b.hash(&mut h);
    let hull = b.get(b.vehicles()[0].hull).unwrap().1;
    println!("tank after 3 s: x {:.4} m, vx {:.4} m/s, elevation {:.4} rad, hash {:#x}", hull.x_m, hull.vx_m_s, b.vehicles()[0].elevation, h.finish());
    let mut poses = StateHasher::default();
    for (b, p) in b.iter() {
        poses.u64(u64::from(b.id));
        poses.f32s(&[p.x_m, p.y_m, p.cos, p.sin, p.vx_m_s, p.vy_m_s, p.spin_rad_s]);
        poses.u64(u64::from(p.sleeping));
    }
    println!("tank poses hash {:#x}", poses.finish());
    assert_eq!(poses.finish(), TANK_POSE_HASH, "the tank's motion changed");
    assert_eq!(h.finish(), TANK_HASH, "the tank's masks changed");
}

const TANK_HASH: u64 = 0x23d8_52bc_2532_b297;

/// Every part's pose and motion alone, without the masks: the same at the merge base 9c254e66 as with the footprint
/// strip on the hull mask (#258), so the mask is all that moved TANK_HASH.
const TANK_POSE_HASH: u64 = 0xcf24_1e84_7d53_87a4;

/// The placed turret's gun goes on the same axle: laid on a point for 2 s, it hashes as it did on train at 50ea97e0.
#[test]
fn the_turret_is_bit_for_bit_the_turret_it_was() {
    let (table, settings) = x10();
    let world = flat(&table, 10, 400);
    let mut b = Bodies::default();
    let v = b.add_turret(&table, &settings, TURRET.at_scale(10.0), 20.0, 1.5, -1.0).unwrap();
    b.aim(v, Some([5.0, 12.0]));
    for _ in 0..120 {
        b.step(&world, &table, &settings, 1.0 / settings.tick_hz as f32);
    }
    let mut h = StateHasher::default();
    b.hash(&mut h);
    println!("turret after 2 s: elevation {:.4} rad, hash {:#x}", b.vehicles()[0].elevation, h.finish());
    assert_eq!(h.finish(), TURRET_HASH, "the turret's motion changed");
}

const TURRET_HASH: u64 = 0xc7e2_b9c7_0dd6_28f2;
