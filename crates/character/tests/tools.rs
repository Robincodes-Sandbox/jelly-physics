//! Plan step 2 (pixel-game-4#11): the planar tools, each against its own law.

use jp_base::rng::random_unit;
use jp_character::ik::{REACH_MARGIN_M, SPINE_ITERS, dls, two_bone, two_bone_tip};
use jp_character::inertial::Inertial;
use jp_character::raster::{Cone, MASK_MAX_PX, code, fill, raster};
use jp_character::{Character, Pose2};

const PI: f32 = core::f32::consts::PI;

fn u(k: u64, purpose: u32) -> f32 {
    random_unit(11, k, 0, purpose)
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

#[test]
fn two_bone_lands_within_0_1_mm_of_10000_reachable_targets() {
    let mut worst = 0.0f32;
    for k in 0..10_000u64 {
        // the leg, then the arm
        let (l1, l2): (f32, f32) = if k % 2 == 0 { (0.429, 0.431) } else { (0.326, 0.256) };
        let (lo, hi) = ((l1 - l2).abs() + REACH_MARGIN_M, l1 + l2 - REACH_MARGIN_M);
        let d = lo + u(k, 0) * (hi - lo);
        let a = (u(k, 1) * 2.0 - 1.0) * PI;
        let t = [d * a.cos(), d * a.sin()];
        let bend = if u(k, 2) < 0.5 { 1.0 } else { -1.0 };
        let s = two_bone(l1, l2, t, bend);
        assert!(s.reached, "{k}: {t:?}");
        assert!(s.a2 * bend >= 0.0, "{k}: bent the wrong way");
        worst = worst.max(dist(two_bone_tip(l1, l2, &s), t));
    }
    println!("two-bone worst miss {worst:e} m");
    assert!(worst <= 1e-4, "{worst}");
}

#[test]
fn two_bone_clamps_unreachable_targets_and_never_gives_nan() {
    let (l1, l2) = (0.429, 0.431);
    for t in [[0.0, 0.0], [6.0, -8.0], [f32::NAN, 1.0], [f32::INFINITY, 0.0]] {
        let s = two_bone(l1, l2, t, -1.0);
        assert!(!s.reached && s.a1.is_finite() && s.a2.is_finite(), "{t:?}: {s:?}");
    }
    // at 10 m the chain points straight at the target, at full stretch less the margin
    let s = two_bone(l1, l2, [6.0, -8.0], -1.0);
    let tip = two_bone_tip(l1, l2, &s);
    let reach = (tip[0] * tip[0] + tip[1] * tip[1]).sqrt();
    assert!((reach - (l1 + l2 - REACH_MARGIN_M)).abs() < 1e-5, "{reach}");
    assert!((tip[0] / reach - 0.6).abs() < 1e-4 && (tip[1] / reach + 0.8).abs() < 1e-4, "{tip:?}");
    // just short of the root: folded as far as it goes
    let s = two_bone(0.4, 0.4, [1e-6, 0.0], 1.0);
    assert!(!s.reached && s.a2.is_finite());
}

#[test]
fn the_spine_solve_reaches_in_limit_targets_in_8_steps() {
    let ch = Character::builtin().unwrap();
    let sk = &ch.skeleton;
    let chain: Vec<usize> = ["abdomen", "thorax", "head"].iter().map(|n| sk.index(n).unwrap()).collect();
    let lengths: Vec<f32> = chain.iter().map(|&i| sk.segments[i].length_m).collect();
    // from-parent angles: flexion bends forward, which facing +x is clockwise
    let limits: Vec<(f32, f32)> = chain
        .iter()
        .map(|&i| {
            let j = sk.joints[i].as_ref().unwrap();
            let (a, b) = (j.flex * j.min_rad, j.flex * j.max_rad);
            (a.min(b), a.max(b))
        })
        .collect();
    let (mut close, n) = (0, 2000u64);
    let mut errs = Vec::new();
    for k in 0..n {
        let want: Vec<f32> = limits.iter().enumerate().map(|(i, (lo, hi))| lo + u(k, 10 + i as u32) * (hi - lo)).collect();
        let mut probe = want.clone();
        let target = {
            let mut p = [0.0f32, 0.0];
            let mut a = PI / 2.0;
            for (l, q) in lengths.iter().zip(&probe) {
                a += q;
                p = [p[0] + l * a.cos(), p[1] + l * a.sin()];
            }
            p
        };
        probe.iter_mut().for_each(|q| *q = 0.0);
        let mut last = f32::INFINITY;
        for _ in 0..SPINE_ITERS {
            let d = dls([0.0, 0.0], PI / 2.0, &lengths, &mut probe, &limits, target, 1);
            assert!(d <= last + 1e-6, "{k}: {d} after {last}");
            last = d;
        }
        assert!(probe.iter().zip(&limits).all(|(q, (lo, hi))| q >= lo && q <= hi), "{k}: {probe:?}");
        close += usize::from(last < 0.01);
        errs.push(last);
    }
    errs.sort_by(f32::total_cmp);
    println!("spine: {close} of {n} within 1 cm in {SPINE_ITERS} steps; median {} m, p90 {} m, worst {} m", errs[1000], errs[1800], errs[1999]);
    assert!(close as f32 >= 0.97 * n as f32 && errs[1800] < 1e-3, "{close}");
}

#[test]
fn inertialization_is_continuous_at_the_switch_and_zero_from_t1() {
    // the old target sin 3t, the new one 0.5 + cos 2t, switched at ts over 0.15 s
    let (ts, t1) = (0.4f32, 0.15f32);
    let old = |t: f32| (3.0 * t).sin();
    let old_v = |t: f32| 3.0 * (3.0 * t).cos();
    let new = |t: f32| 0.5 + (2.0 * t).cos();
    let new_v = |t: f32| -2.0 * (2.0 * t).sin();
    let i = Inertial::switch(old(ts), old_v(ts), new(ts), new_v(ts), t1);
    let pose = |t: f32| new(t) + i.offset(t - ts);
    let pose_v = |t: f32| new_v(t) + i.velocity(t - ts);
    let jump = (pose(ts) - old(ts)).abs();
    let jump_v = (pose_v(ts) - old_v(ts)).abs();
    println!("inertialization: value jump {jump:e}, velocity jump {jump_v:e}");
    assert!(jump < 1e-6 && jump_v < 1e-6, "{jump} {jump_v}");
    // the velocity is the value's derivative
    for k in 1..15 {
        let t = ts + k as f32 * 0.01;
        let h = 1e-3;
        let fd = (pose(t + h) - pose(t - h)) / (2.0 * h);
        assert!((fd - pose_v(t)).abs() < 2e-3, "{t}: {fd} {}", pose_v(t));
    }
    assert_eq!(i.offset(t1), 0.0);
    assert_eq!(i.velocity(t1), 0.0);
    assert_eq!(i.offset(t1 + 1.0), 0.0);
    assert!(i.offset(t1 - 1e-4).abs() < 1e-6 && i.velocity(t1 - 1e-4).abs() < 1e-4);
    // angles take the short way: 179 to -179 degrees is 2 degrees, not 358
    let a = Inertial::switch_angle(179f32.to_radians(), 0.0, -179f32.to_radians(), 0.0, t1);
    assert!((a.offset(0.0) - (-2f32).to_radians()).abs() < 1e-5, "{}", a.offset(0.0));
    assert_eq!(Inertial::new(1.0, 0.0, 0.0).offset(0.0), 0.0);
    assert_eq!(Inertial::new(f32::NAN, 0.0, 0.1).offset(0.0), 0.0);
}

/// The raster is unbiased: over placements and angles a capsule's pixels average its area within 3 %, and no single
/// placement is off by more than a quarter pixel along its outline (a straight edge on the grid's rows is the worst).
#[test]
fn a_capsule_covers_its_area_in_pixels() {
    let (r, l) = (0.08f32, 0.43f32);
    let area = 2.0 * r * l + PI * r * r;
    let outline = 2.0 * l + 2.0 * PI * r;
    for p in [0.015f32, 0.03] {
        let (want, n) = (area / (p * p), 64);
        let (mut sum, mut worst) = (0.0f32, 0.0f32);
        for k in 0..n as u64 {
            let a = [0.3 + u(k, 50) * p, 0.5 + u(k, 51) * p];
            let deg = u(k, 52) * 180.0;
            let b = [a[0] + l * deg.to_radians().cos(), a[1] + l * deg.to_radians().sin()];
            let m = fill(&[Cone { a, b, ra: r, rb: r, far: false }], p, 0.02, [-1, 1]).unwrap();
            assert_eq!(m.count(code::FAR), 0);
            let got = m.filled() as f32;
            sum += got;
            worst = worst.max((got - want).abs());
        }
        let mean = sum / n as f32;
        println!("capsule at {p} m: mean {mean:.1} px against {want:.1}, worst placement off by {worst} px, outline {:.0} px", outline / p);
        assert!((mean - want).abs() <= 0.03 * want, "{p}: {mean} {want}");
        assert!(worst <= 0.25 * outline / p, "{p}: {worst}");
    }
}

#[test]
fn the_standing_figure_is_57_to_59_px_tall_at_3_cm() {
    let ch = Character::builtin().unwrap();
    let poses = ch.skeleton.standing();
    let m = raster(&ch, &poses, 1.0, 0.03).unwrap();
    println!("standing at 3 cm: {} px tall, {} x {}, {} drawn", m.height_px(), m.w, m.h, m.filled());
    assert!((57..=59).contains(&m.height_px()), "{}", m.height_px());
    assert!(!m.clipped && m.w <= MASK_MAX_PX && m.h <= MASK_MAX_PX);
    assert_eq!(m.count(code::EYE), 1);
    assert!(m.count(code::RIM) > 0 && m.count(code::BODY) > m.count(code::RIM));
    // the far arm and leg hide behind the near ones standing; facing -x the eye moves to the other side of the head
    let mirrored = jp_character::mirror(&poses, 0.0);
    let back = raster(&ch, &mirrored, -1.0, 0.03).unwrap();
    assert_eq!(back.count(code::EYE), 1);
    let eye_x =
        |m: &jp_character::raster::Mask| (0..m.h).flat_map(|y| (0..m.w).map(move |x| (x, y))).find(|&(x, y)| m.at(x, y) == code::EYE).map(|(x, _)| x + m.x0);
    assert!(eye_x(&m).unwrap() > 0 && eye_x(&back).unwrap() < 0);
}

#[test]
fn the_mask_never_exceeds_160_px_and_refuses_bad_poses() {
    let ch = Character::builtin().unwrap();
    let sk = &ch.skeleton;
    let mut clipped = 0;
    for k in 0..500u64 {
        let flex: Vec<f32> = (0..sk.segments.len()).map(|i| (u(k, 20 + i as u32) * 2.0 - 1.0) * PI).collect();
        let root = [u(k, 40) * 50.0 - 25.0, u(k, 41) * 50.0 - 25.0];
        let poses = sk.pose(root, &flex);
        for p in [0.005f32, 0.015, 0.03] {
            let m = raster(&ch, &poses, 1.0, p).unwrap();
            assert!(m.w <= MASK_MAX_PX && m.h <= MASK_MAX_PX && m.cells.len() == (m.w * m.h) as usize, "{k} {p}");
            clipped += usize::from(m.clipped);
        }
    }
    println!("random poses: {clipped} of 1500 masks clipped");
    assert!(clipped > 0);
    let mut bad = sk.standing();
    bad[3] = Pose2 { x: f32::NAN, ..bad[3] };
    assert!(raster(&ch, &bad, 1.0, 0.03).is_err());
    assert!(raster(&ch, &sk.standing(), 1.0, 0.0).is_err());
    assert!(raster(&ch, &sk.standing()[..3], 1.0, 0.03).is_err());
}
