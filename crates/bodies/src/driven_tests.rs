//! pixel-game-4#252: a driven (kinematic) body follows its path and nothing moves it off.
use super::*;

#[test]
fn a_driven_body_follows_its_path_and_is_not_pushed_off_it() {
    let table = Table::builtin().unwrap();
    let settings = Settings { pixel_size_m: 0.015, ..Settings::builtin().unwrap() };
    let s = settings.pixel_size_m;
    let world = World::default();
    let dt = 1.0 / 60.0;
    let path = Path::new([10.0 * s, 0.0], [6.0 * s, 0.0], 2.5);
    let mask = Mask::filled(8, 100, table.id("steel").unwrap(), |_, _| 0);
    let mut bodies = Bodies::default();
    let id = bodies.add_driven(&table, &settings, mask, path).unwrap();
    assert!(bodies.get(id).unwrap().0.driven());
    let (mut lo, mut hi, mut worst, mut worst_v) = (f32::MAX, f32::MIN, 0.0f32, 0.0f32);
    for k in 1..=900u32 {
        // A shove and gravity are what a dynamic body would answer; this one must not.
        bodies.add_wrench(id, [1.0e6, -1.0e6], 1.0e5);
        bodies.step(&world, &table, &settings, dt);
        let p = bodies.get(id).unwrap().1;
        let want = path.at(k, dt);
        worst = worst.max((p.x_m - want[0]).abs()).max((p.y_m - want[1]).abs());
        // The velocity the matter is handed: the path's own derivative, to within a step of curvature.
        let v = 6.0 * s * std::f32::consts::TAU / 2.5 * (std::f32::consts::TAU * k as f32 * dt / 2.5).cos();
        worst_v = worst_v.max((p.vx_m_s - v).abs());
        assert!(p.cos == 1.0 && p.sin == 0.0 && p.vy_m_s.abs() < 1e-4, "turned or lifted at {k}");
        lo = lo.min(p.x_m);
        hi = hi.max(p.x_m);
    }
    println!("15 s, 900 steps: worst position error {worst:.2e} m, worst velocity error {worst_v:.4} m/s, x from {:.4} to {:.4} m", lo, hi);
    assert!(worst < 1e-5, "off the path by {worst} m");
    assert!(worst_v < 0.02, "velocity {worst_v} m/s from the path's");
    assert!((hi - lo - 12.0 * s).abs() < 2e-3, "stroke {} m, want {}", hi - lo, 12.0 * s);
}
