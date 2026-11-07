//! pixel-game-4#285: grip on loose ground (loose.rs), the tank's tracks and a machine's wheels on one law.
use super::*;
use crate::machine_tests::x10;
use jp_base::hash::StateHasher;

/// The matter's push on each of vehicle `vi`'s stations as the GPU would hand it: up, a share of the slice's weight
/// each, and a little against the way it faces.
fn pushes(b: &Bodies, vi: usize, ids: &[u32]) -> Vec<(u32, [f32; 2])> {
    let v = &b.vehicles()[vi];
    let each = v.weight_n as f32 / ids.len() as f32;
    ids.iter().map(|id| (*id, [-0.1 * v.facing * each, each])).collect()
}

/// The tank's tracks on loose ground are the tracks they were before the law was shared with wheels: a tank falling
/// through empty air (so no rapier contact) is handed the matter's push on its stations each tick and driven forward,
/// back and braked; every reaction for the grains and every body's pose hash to what the old vehicle.rs gave.
#[test]
fn the_tracks_on_loose_ground_are_bit_for_bit_what_they_were() {
    let (table, settings) = x10();
    let world = World::default();
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 15.0, 30.0, 1.0).unwrap();
    let dt = 1.0 / settings.tick_hz as f32;
    let s = settings.pixel_size_m;
    let stations = b.vehicles()[0].stations.clone();
    let mut h = StateHasher::default();
    for k in 0..60 {
        let throttle = match k {
            0..20 => 1.0,
            20..40 => -0.5,
            _ => 0.0,
        };
        b.steer(v, throttle, 0.0);
        let p = pushes(&b, 0, &stations);
        for r in b.loose_ground(&p, dt, s, 1600.0) {
            h.f32s(&r.rect_m);
            h.f32s(&r.dv_m_s);
        }
        h.f32s(&[b.vehicles()[0].loose_t_n]);
        b.step(&world, &table, &settings, dt);
    }
    b.hash(&mut h);
    println!("tracks on loose ground: traction {:.1} N, hash {:#x}", b.vehicles()[0].loose_t_n, h.finish());
    assert_eq!(h.finish(), LOOSE_TANK_HASH, "the tracks' loose-ground traction changed");
}

const LOOSE_TANK_HASH: u64 = 0x372e_88bb_95cb_6747;
