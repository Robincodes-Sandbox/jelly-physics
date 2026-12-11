use jp_play::entities::{Brush, EntitiesSpec, Entity, Kind, Loads, Skin, Space};

const SPACE: Space = Space { pixel_m: 0.015, scale: 1.0, gravity_m_s2: 9.81, dt_s: 1.0 / 60.0 };

#[test]
fn lands_and_falls_when_its_support_disappears() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| (y < 10).then_some(0.7);
    for density in [1.0, 2.0, 3.0] {
        for scale in [1.0, 2.5, 10.0] {
            let space = Space { pixel_m: SPACE.pixel_m * scale / density, scale, ..SPACE };
            let radius = spec.radius_px(space);
            let mut e = Entity::spawn(Kind::Blob, [80.0, 10.0 + radius + 12.0], spec, space, floor).unwrap();
            for _ in 0..85 {
                e.step(spec, space, Loads::default(), floor);
            }
            assert!(e.grounded, "{density} {scale} at {:?}", e.centre_px);
            assert!((e.centre_px[1] - 10.0 - radius).abs() < 0.01);
            let y_before = e.centre_px[1];
            for _ in 0..12 {
                e.step(spec, space, Loads::default(), |_, _| None);
            }
            assert!(!e.grounded && e.centre_px[1] < y_before);
            assert!((e.velocity_m_s[1] + 12.0 * space.dt_s * space.gravity_m_s2).abs() < 0.02);
        }
    }
}

#[test]
fn gravity_rolls_it_down_a_pixel_slope() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let ground = |x: i32, y: i32| (y < (80 - x.div_euclid(2)).max(0)).then_some(0.7);
    let mut e = Entity::spawn(Kind::Blob, [30.0, 82.0], spec, SPACE, ground).unwrap();
    for _ in 0..90 {
        e.step(spec, SPACE, Loads::default(), ground);
    }
    assert!(e.centre_px[0] > 55.0 && e.centre_px[1] < 74.0, "{:?}", e.centre_px);
    assert!(e.angle_rad.abs() > 0.5);
}

#[test]
fn hops_along_a_floor_and_cannot_tunnel_through_a_wall() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let solid = |x, y| (y < 10 || x == 80).then_some(0.7);
    let mut e = Entity::spawn(Kind::Blob, [40.0, 20.0], spec, SPACE, solid).unwrap();
    let mut peak = 20.0_f32;
    for _ in 0..150 {
        e.step(spec, SPACE, Loads::default(), solid);
        peak = peak.max(e.centre_px[1]);
    }
    assert!(e.centre_px[0] > 53.0 && peak > 23.0, "{:?}, peak {peak}", e.centre_px);
    for _ in 0..30 {
        e.step(spec, SPACE, Loads { impulse_ns: [1.0e6, 0.0], ..Loads::default() }, solid);
        assert!(e.centre_px[0] <= 80.0 - spec.radius_px(SPACE) + 0.01);
    }
}

#[test]
fn a_hit_is_an_impulse_and_a_brush_pushes_away() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let empty = |_, _| None;
    let mut e = Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, empty).unwrap();
    let mass = spec.mass_kg(SPACE);
    e.step(spec, SPACE, Loads { impulse_ns: [mass, 0.0], ..Loads::default() }, empty);
    assert!((e.velocity_m_s[0] - 1.0).abs() < 0.00001);
    let brush = Brush { centre_px: [e.centre_px[0] - 5.0, e.centre_px[1]], radius_px: 9.0 };
    e.step(spec, SPACE, Loads { brush: Some(brush), ..Loads::default() }, empty);
    assert!(e.velocity_m_s[0] > 1.0 && e.squash > 0.0);
    assert!(Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, |_, _| Some(0.7)).is_none());
}

#[test]
fn a_swimmer_climbs_and_steers_sideways_under_a_ceiling() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let water = Loads { immersion: 1.0, ..Loads::default() };
    let roof = |_, y| (y >= 70).then_some(0.3);
    let mut climbing = Entity::spawn(Kind::Blob, [40.0, 35.0], spec, SPACE, roof).unwrap();
    for _ in 0..25 {
        climbing.step(spec, SPACE, water, roof);
    }
    assert!(climbing.centre_px[1] > 40.0, "{:?}", climbing.centre_px);
    let mut blocked = Entity::spawn(Kind::Blob, [40.0, 61.0], spec, SPACE, roof).unwrap();
    for _ in 0..40 {
        blocked.step(spec, SPACE, water, roof);
    }
    assert!(blocked.centre_px[0] > 46.0 && blocked.centre_px[1] <= 62.01, "{:?}", blocked.centre_px);
}

#[test]
fn a_wall_hit_compresses_along_the_wall_normal_and_rebounds() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let wall = |x, _| (x >= 80).then_some(0.6);
    let mut e = Entity::spawn(Kind::Blob, [71.5, 30.0], spec, SPACE, wall).unwrap();
    let impulse = Loads { impulse_ns: [2.0 * spec.mass_kg(SPACE), 0.0], ..Loads::default() };
    e.step(spec, SPACE, impulse, wall);
    assert!(e.velocity_m_s[0] < 0.0 && e.squash > 0.18, "{:?}, {}", e.velocity_m_s, e.squash);
    assert!(e.squash_normal[0] < -0.99 && e.squash_normal[1].abs() < 0.05);
}

#[test]
fn heat_ignites_the_skin_fuel_and_immersion_quenches_it() {
    let spec = EntitiesSpec::builtin().unwrap();
    let mut skin = Skin::new(spec.skin);
    let fuel = skin.fuel_s;
    assert!(!skin.burning);
    let cap = spec.skin.capacity_j_k(spec.blob, SPACE);
    skin.exchange(210.0 * cap, cap);
    skin.step(spec.skin, 0.0, SPACE.dt_s);
    assert!(skin.burning && skin.fuel_s < fuel);
    let after_burn = skin.fuel_s;
    skin.step(spec.skin, 1.0, SPACE.dt_s);
    assert!(!skin.burning && skin.fuel_s == after_burn);
    skin.exchange(-210.0 * cap, cap);
    skin.step(spec.skin, 0.0, SPACE.dt_s);
    assert!(!skin.burning);
}

#[test]
fn a_high_grip_surface_turns_more_of_a_shove_into_roll() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let mut spins = [0.0; 2];
    for (i, grip) in [0.03, 0.9].into_iter().enumerate() {
        let floor = |_, y| (y < 10).then_some(grip);
        let mut e = Entity::spawn(Kind::Blob, [40.0, 18.1], spec, SPACE, floor).unwrap();
        e.step(spec, SPACE, Loads { impulse_ns: [1.5 * spec.mass_kg(SPACE), 0.0], ..Loads::default() }, floor);
        for _ in 0..5 {
            e.step(spec, SPACE, Loads::default(), floor);
        }
        spins[i] = e.spin_rad_s.abs();
    }
    assert!(spins[1] > 1.3 * spins[0], "{spins:?}");
}
