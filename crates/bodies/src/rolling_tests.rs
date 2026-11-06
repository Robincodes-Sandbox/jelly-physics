//! ADR 0096: resolved round mask on a pixel slope, with contact owning spin.
use super::*;

#[test]
fn a_resolved_circle_rolls_down_a_slope_without_creating_energy() {
    let table = Table::builtin().unwrap();
    let settings = Settings { pixel_size_m: 0.0075, ..Settings::builtin().unwrap() };
    let s = settings.pixel_size_m;
    let mut world = World::default();
    let ground = table.id("steel").unwrap();
    for x in 0..800 {
        for y in 0..100 - x / 8 {
            world.set_pixel(x, y, jp_world::Pixel { material: ground, flags: FLAG_ANCHORED, ..Default::default() });
        }
    }
    let mut mask = Mask::filled(49, 49, table.id("rock").unwrap(), |_, _| 0);
    let radius_px = 24.5;
    for y in 0..49 {
        for x in 0..49 {
            if (x as f32 + 0.5 - radius_px).hypot(y as f32 + 0.5 - radius_px) > radius_px {
                mask.material[(y * 49 + x) as usize] = 0;
            }
        }
    }
    let mut bodies = Bodies::default();
    let id = bodies.add(&table, &settings, mask, (100.0 - radius_px) * s, 90.0 * s, Launch::default()).unwrap();
    let (body, initial) = bodies.get(id).unwrap();
    let mass = body.mass;
    let energy = |p: Pose| {
        let cy = f64::from(p.y_m) + f64::from(p.sin) * mass.com_m[0] + f64::from(p.cos) * mass.com_m[1];
        mass.mass_kg * (f64::from(settings.gravity_m_s2) * cy + 0.5 * f64::from(p.vx_m_s * p.vx_m_s + p.vy_m_s * p.vy_m_s))
            + 0.5 * mass.inertia_kg_m2 * f64::from(p.spin_rad_s).powi(2)
    };
    let e0 = energy(initial);
    let mut ratios = Vec::new();
    for tick in 0..120 {
        bodies.step(&world, &table, &settings, 1.0 / 60.0);
        let pose = bodies.get(id).unwrap().1;
        assert!(energy(pose) <= 1.01 * e0, "contact created energy at {tick}");
        if tick >= 90 {
            let speed = (pose.vx_m_s - pose.vy_m_s / 8.0) / (1.0f32 + 1.0 / 64.0).sqrt();
            assert!(speed > 0.1, "circle did not descend: {pose:?}");
            ratios.push(-pose.spin_rad_s * radius_px * s / speed);
        }
    }
    let mean = ratios.iter().sum::<f32>() / ratios.len() as f32;
    println!("resolved circle: mean omega R / v = {mean:.6}; energy never exceeds initial by 1%");
    assert!((mean - 1.0).abs() < 0.12, "omega R / v = {mean}, samples {ratios:?}");
}
