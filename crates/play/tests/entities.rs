use jp_play::entities::{Brush, EntitiesSpec, Entity, Kind, Space};

const SPACE: Space = Space { pixel_m: 0.015, scale: 1.0, gravity_m_s2: 9.81, dt_s: 1.0 / 60.0 };

#[test]
fn lands_and_falls_when_its_support_disappears() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| y < 10;
    for density in [1.0, 2.0, 3.0] {
        for scale in [1.0, 2.5, 10.0] {
            let space = Space { pixel_m: SPACE.pixel_m * scale / density, scale, ..SPACE };
            let radius = spec.radius_px(space);
            let mut e = Entity::spawn(Kind::Blob, [80.0, 10.0 + radius + 12.0], spec, space, floor).unwrap();
            for _ in 0..85 {
                e.step(spec, space, [0.0; 2], None, floor);
            }
            assert!(e.grounded, "{density} {scale} at {:?}", e.centre_px);
            assert!((e.centre_px[1] - 10.0 - radius).abs() < 0.01);
            let y_before = e.centre_px[1];
            for _ in 0..12 {
                e.step(spec, space, [0.0; 2], None, |_, _| false);
            }
            assert!(!e.grounded && e.centre_px[1] < y_before);
            assert!((e.velocity_m_s[1] + 12.0 * space.dt_s * space.gravity_m_s2).abs() < 0.02);
        }
    }
}

#[test]
fn gravity_rolls_it_down_a_pixel_slope() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let ground = |x: i32, y: i32| y < (80 - x.div_euclid(2)).max(0);
    let mut e = Entity::spawn(Kind::Blob, [30.0, 82.0], spec, SPACE, ground).unwrap();
    for _ in 0..90 {
        e.step(spec, SPACE, [0.0; 2], None, ground);
    }
    assert!(e.centre_px[0] > 55.0 && e.centre_px[1] < 74.0, "{:?}", e.centre_px);
    assert!(e.angle_rad.abs() > 0.5);
}

#[test]
fn hops_along_a_floor_and_cannot_tunnel_through_a_wall() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let solid = |x, y| y < 10 || x == 80;
    let mut e = Entity::spawn(Kind::Blob, [40.0, 20.0], spec, SPACE, solid).unwrap();
    let mut peak = 20.0_f32;
    for _ in 0..150 {
        e.step(spec, SPACE, [0.0; 2], None, solid);
        peak = peak.max(e.centre_px[1]);
    }
    assert!(e.centre_px[0] > 53.0 && peak > 23.0, "{:?}, peak {peak}", e.centre_px);
    for _ in 0..30 {
        e.step(spec, SPACE, [1.0e6, 0.0], None, solid);
        assert!(e.centre_px[0] <= 80.0 - spec.radius_px(SPACE) + 0.01);
    }
}

#[test]
fn a_hit_is_an_impulse_and_a_brush_pushes_away() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let empty = |_, _| false;
    let mut e = Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, empty).unwrap();
    let mass = spec.mass_kg(SPACE);
    e.step(spec, SPACE, [mass, 0.0], None, empty);
    assert!((e.velocity_m_s[0] - 1.0).abs() < 0.00001);
    let brush = Brush { centre_px: [e.centre_px[0] - 5.0, e.centre_px[1]], radius_px: 9.0 };
    e.step(spec, SPACE, [0.0; 2], Some(brush), empty);
    assert!(e.velocity_m_s[0] > 1.0 && e.squash > 0.0);
    assert!(Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, |_, _| true).is_none());
}
