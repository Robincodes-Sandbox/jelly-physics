//! pixel-game-4#285: grip on loose ground (loose.rs), the tank's tracks and a machine's wheels on one law.
use super::*;
use crate::machine_tests::x10;
use jp_base::hash::StateHasher;
use std::collections::HashMap;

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
/// Re-pinned for the footprint strip on the hull mask and the stations' wheels drawn above it (#258, ADR 0119): with
/// the masks left out of the hash, the reactions, traction and poses hash the same (0x419d_f257_bbfb_cda8) on train
/// at be131a7a and with footing merged, so the masks are all that moved it.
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

const LOOSE_TANK_HASH: u64 = 0xdc5e_08a2_234e_3e15;

/// A wheeled cart of the Loader's class, in code: a frame, two driven wheels and a plate welded on the front that is
/// not a wheel. Figures the whole machine's, as data/machines.toml gives them.
fn cart() -> MachineSpec {
    let part = |name: &str, mass_kg: f64, form: Form| PartSpec {
        name: name.into(),
        mass_kg,
        friction: 0.8,
        shapes: vec![Shape { form, material: "steel".into(), solid: true }],
    };
    let joint = |b: &str, at: [f32; 2], kind: JointKind| JointSpec { a: "frame".into(), b: b.into(), at, kind };
    MachineSpec {
        kind: "Cart",
        depth_m: 0.81,
        parts: vec![
            part("frame", 4_600.0, Form::Rect([0.0, 0.70, 3.6, 1.40])),
            part("rear wheel", 220.0, Form::Disc([0.90, 0.55, 0.55])),
            part("front wheel", 220.0, Form::Disc([3.10, 0.55, 0.55])),
            part("plate", 460.0, Form::Rect([3.6, 0.70, 3.8, 1.40])),
        ],
        joints: vec![
            joint("rear wheel", [0.90, 0.55], JointKind::Wheel),
            joint("front wheel", [3.10, 0.55], JointKind::Wheel),
            joint("plate", [3.6, 1.05], JointKind::Weld { strength_n: 1.0e9 }),
        ],
        drive: DriveSpec {
            power_w: 55_000.0,
            driveline_eff: 0.65,
            governed_m_s: 20.0 / 3.6,
            reverse_m_s: 20.0 / 3.6,
            max_tractive: 0.75,
            rolling: 0.025,
            brake: 0.5,
        },
        k: 1.0,
    }
}

/// The cart held up by loose ground alone: no ground in the world, so no rapier contact, and each tick the matter's
/// push holds its wheels on a bed (`bed`, each wheel's rest height kept in `rest` from the first tick) and carries
/// `lift_plate` of the weight on the plate, and pushes each wheel forward by `paddle` of its load, as the GPU's push on
/// its turning pixels does. The push is put on the parts as the GPU's kick would, and handed to `loose_ground`.
/// Returns, per tick, (hull vx m/s, grip N, the most grip Coulomb allows on the wheels' loads, N, the grains' momentum
/// change N s, the wheels' grip torque N m, and the most any wheel's grip and paddle together take of Coulomb's on it).
fn float(b: &mut Bodies, rest: &mut HashMap<u32, f32>, throttle: f32, seconds: f32, lift_plate: f32, paddle: f32) -> Vec<[f32; 6]> {
    let (table, settings) = x10();
    let world = World::default();
    let dt = 1.0 / settings.tick_hz as f32;
    let s = settings.pixel_size_m;
    let v = b.vehicles()[0].id;
    b.command(v, Intent { throttle, ..Intent::default() });
    let wheels: Vec<u32> = b.machines[0].wheels.iter().map(|w| w.part).collect();
    let plate = b.vehicles()[0].stations.iter().copied().find(|id| !wheels.contains(id)).unwrap();
    let mut out = Vec::new();
    for _ in 0..(seconds / dt).round() as u32 {
        let weight = b.vehicles()[0].weight_n as f32;
        let mut pushes: Vec<(u32, [f32; 2])> = wheels
            .iter()
            .map(|id| {
                let (body, _) = b.get(*id).unwrap();
                let com = body.mass.com_m.map(|q| q as f32);
                let (at, vel) = b.point_motion(*id, com).unwrap();
                let n = bed(weight / wheels.len() as f32, *rest.get(id).unwrap_or(&at[1]), at[1], vel[1]);
                (*id, [paddle * n, n])
            })
            .collect();
        if rest.is_empty() {
            *rest = pushes.iter().map(|p| (p.0, b.point_motion(p.0, b.get(p.0).unwrap().0.mass.com_m.map(|q| q as f32)).unwrap().0[1])).collect();
        }
        if lift_plate > 0.0 {
            pushes.push((plate, [0.0, lift_plate * weight]));
        }
        for (id, f) in &pushes {
            b.add_wrench(*id, *f, 0.0);
        }
        let reactions = b.loose_ground(&pushes, dt, s, 1600.0);
        // The grains' momentum change, along the grip's line (the hull's forward, which tilts as it floats).
        let kg = |r: &Reaction| 1600.0 * (r.rect_m[2] - r.rect_m[0]) * (r.rect_m[3] - r.rect_m[1]) * s;
        let (px, py) = reactions.iter().fold((0.0f32, 0.0f32), |(x, y), r| (x + kg(r) * r.dv_m_s[0], y + kg(r) * r.dv_m_s[1]));
        let p = -px.hypot(py).copysign(-px);
        let torque: f32 = b.pending.iter().map(|q| q.2).sum();
        let veh = &b.vehicles()[0];
        let coulomb = crate::loose::loose_mu() * veh.loose_n.iter().map(|l| l.1).sum::<f32>();
        let grip = veh.loose_t_n;
        let shared = wheels
            .iter()
            .filter_map(|id| {
                let push = pushes.iter().find(|q| q.0 == *id)?.1;
                let g: f32 = b.pending.iter().filter(|q| q.0 == *id).map(|q| q.1[0]).sum();
                (push[1] > 0.0).then(|| (g + push[0]).abs() / (crate::loose::loose_mu() * push[1]))
            })
            .fold(0.0f32, f32::max);
        b.step(&world, &table, &settings, dt);
        let hull = b.get(b.vehicles()[0].hull).unwrap().1;
        out.push([hull.vx_m_s, grip, coulomb, p, torque, shared]);
    }
    out
}

/// The bed of loose matter under a wheel carrying `share_n` at rest at `rest_m`: a spring and damper on the slice
/// (3 Hz, 0.7 of critical on a quarter of the cart's slice, a wheel's share of the pitch), which the matter's push is
/// near enough to for a test of the grip, and never pulls.
fn bed(share_n: f32, rest_m: f32, y_m: f32, vy_m_s: f32) -> f32 {
    let m = share_n / 9.81;
    let w = std::f32::consts::TAU * 3.0;
    (share_n + m * w * w * (rest_m - y_m) - 2.0 * 0.7 * m * w * vy_m_s).max(0.0)
}

pub(crate) fn add_cart(facing: f32) -> Bodies {
    let (table, settings) = x10();
    let mut b = Bodies::default();
    b.add_machine(&table, &settings, &cart(), 10.0, 20.0, facing).unwrap();
    b
}

/// On loose ground the wheels grip as the tracks do: full throttle takes the cart up to its governed speed, the grip
/// never past Coulomb's on the wheels' loads, the grains taking the grip's momentum back, the grip's torque on the
/// wheels against the drive; off the throttle the brakes, through the same grip, stop it.
#[test]
fn on_loose_ground_wheels_drive_a_machine_to_its_speed_and_brake_it() {
    let (mut b, mut rest) = (add_cart(1.0), HashMap::new());
    let run = float(&mut b, &mut rest, 1.0, 8.0, 0.0, 0.0);
    let gov = 20.0 / 3.6;
    let last = run.last().unwrap()[0];
    let dt = 1.0 / 60.0;
    for (k, r) in run.iter().enumerate() {
        assert!(r[1].abs() <= r[2] * (1.0 + 1e-5) + 1e-3, "tick {k}: grip {} N past Coulomb's {} N", r[1], r[2]);
        assert!((r[3] + r[1] * dt).abs() <= 1e-3 * (r[1] * dt).abs() + 1e-4, "tick {k}: grains took {} N s for a grip of {} N", r[3], r[1]);
        assert!(r[4] * r[1] >= 0.0, "tick {k}: the grip's torque {} N m with the drive's grip {} N", r[4], r[1]);
    }
    let t_half = run.iter().position(|r| r[0] > 0.5 * gov).map(|k| k as f32 / 60.0);
    println!(
        "cart on loose ground: half speed at {t_half:?} s, {last:.3} m/s at 8 s against {gov:.3}; grip at the start {:.0} N of {:.0} N",
        run[0][1], run[0][2]
    );
    assert!((last - gov).abs() < 0.05 * gov, "{last} m/s against the governed {gov}");
    let stop = float(&mut b, &mut rest, 0.0, 3.0, 0.0, 0.0);
    let after = stop.last().unwrap()[0];
    println!("braked: {after:.3} m/s after 3 s");
    assert!(after.abs() < 0.05, "still {after} m/s braked");
}

/// Facing -x the same: forward is -x, and reverse goes the other way.
#[test]
fn wheels_grip_loose_ground_facing_either_way() {
    let (mut b, mut rest) = (add_cart(-1.0), HashMap::new());
    let fwd = float(&mut b, &mut rest, 1.0, 2.0, 0.0, 0.0).last().unwrap()[0];
    let (mut b, mut rest) = (add_cart(1.0), HashMap::new());
    let back = float(&mut b, &mut rest, -1.0, 2.0, 0.0, 0.0).last().unwrap()[0];
    println!("facing -x forward {fwd:.3} m/s; facing +x in reverse {back:.3} m/s");
    assert!(fwd < -1.0 && back < -1.0);
}

/// Only the wheels grip: a plate pushed on by the matter is a load on it, not a footing, and is not driven.
#[test]
fn a_part_that_is_not_a_wheel_takes_no_grip() {
    let (mut b, mut rest) = (add_cart(1.0), HashMap::new());
    float(&mut b, &mut rest, 1.0, 0.5, 0.05, 0.0);
    let wheels: Vec<u32> = b.machines[0].wheels.iter().map(|w| w.part).collect();
    let plate = b.vehicles()[0].stations.iter().copied().find(|id| !wheels.contains(id)).unwrap();
    // One more tick by hand, the plate pushed on as hard as a wheel: no grip goes on it.
    let each = b.vehicles()[0].weight_n as f32 / 2.0;
    let pushes: Vec<(u32, [f32; 2])> = wheels.iter().chain([&plate]).map(|id| (*id, [0.0, each])).collect();
    let reactions = b.loose_ground(&pushes, 1.0 / 60.0, x10().1.pixel_size_m, 1600.0);
    let loose: Vec<u32> = b.vehicles()[0].loose_n.iter().map(|l| l.0).collect();
    let pushed: Vec<u32> = b.pending.iter().map(|q| q.0).collect();
    assert_eq!(loose, wheels, "the footings");
    assert_eq!(pushed, wheels, "the parts the grip goes on");
    assert_eq!(reactions.len(), wheels.len());
}

/// The GPU's push on a wheel's turning pixels (the paddle) and the grip share one Coulomb budget: with the paddle
/// already passing on 0.4 of a wheel's load forward, grip and paddle together never pass mu on it (0.65), and the cart
/// still goes; with a paddle past mu on its own (0.8 forward), the grip adds nothing forward.
#[test]
fn the_paddle_and_the_grip_share_one_coulomb_budget() {
    let mu = crate::loose::loose_mu();
    for paddle in [0.4, 0.8] {
        let (mut b, mut rest) = (add_cart(1.0), HashMap::new());
        let run = float(&mut b, &mut rest, 1.0, 2.0, 0.0, paddle);
        let worst = run.iter().map(|r| r[5]).fold(0.0f32, f32::max);
        println!("paddle {paddle}: grip and paddle at most {worst:.4} of Coulomb's; {:.3} m/s at 2 s", run.last().unwrap()[0]);
        assert!(worst <= (paddle / mu).max(1.0) * (1.0 + 1e-5), "paddle {paddle}: {worst} of Coulomb's");
        if paddle < mu {
            assert!(worst > 0.99, "the grip did not take up the rest of the budget: {worst}");
        }
    }
}
