use jp_play::entities::{BodyStep, Brush, EntitiesSpec, Entity, Kind, Loads, Skin, Space, Surface, step_cast};

const RIGID: Surface = Surface { grip: 0.7, bounce: 1.0, support_only: false, rigid: None };
const SPACE: Space = Space { pixel_m: 0.015, scale: 1.0, gravity_m_s2: 9.81, dt_s: 1.0 / 60.0 };

#[test]
fn lands_and_falls_when_its_support_disappears() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| (y < 10).then_some(Surface { grip: 0.7, bounce: 0.3, ..RIGID });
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
    let ground = |x: i32, y: i32| (y < (80 - x.div_euclid(2)).max(0)).then_some(RIGID);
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
    let solid = |x, y| (y < 10 || x == 80).then_some(RIGID);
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
    assert!(Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, |_, _| Some(RIGID)).is_none());
}

#[test]
fn a_swimmer_climbs_and_steers_sideways_under_a_ceiling() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let lift_ns = spec.mass_kg(SPACE) * (1000.0 / spec.density()) * SPACE.gravity_m_s2 * SPACE.dt_s;
    let water = Loads { immersion: 1.0, impulse_ns: [0.0, lift_ns], ..Loads::default() };
    let roof = |_, y| (y >= 70).then_some(RIGID);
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
    let wall = |x, _| (x >= 80).then_some(RIGID);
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
        let floor = |_, y| (y < 10).then_some(Surface { grip, ..RIGID });
        let mut e = Entity::spawn(Kind::Blob, [40.0, 18.1], spec, SPACE, floor).unwrap();
        e.step(spec, SPACE, Loads { impulse_ns: [1.5 * spec.mass_kg(SPACE), 0.0], ..Loads::default() }, floor);
        for _ in 0..5 {
            e.step(spec, SPACE, Loads::default(), floor);
        }
        spins[i] = e.spin_rad_s.abs();
    }
    assert!(spins[1] > 1.3 * spins[0], "{spins:?}");
}

#[test]
fn unequal_discs_exchange_momentum_and_rebound() {
    let props = EntitiesSpec::builtin().unwrap();
    let a_spec = props.blob.varied(0.7, props.personality[0]);
    let b_spec = props.blob.varied(1.4, props.personality[2]);
    let space = Space { gravity_m_s2: 0.0, ..SPACE };
    let empty = |_, _| None;
    let mut a = Entity::spawn(Kind::Blob, [38.0, 45.0], a_spec, space, empty).unwrap();
    let mut b = Entity::spawn(Kind::Blob, [60.0, 45.0], b_spec, space, empty).unwrap();
    a.velocity_m_s = [3.0, 0.0];
    let ma = a_spec.mass_kg(space);
    let mb = b_spec.mass_kg(space);
    let momentum = ma * a.velocity_m_s[0];
    for _ in 0..8 {
        step_cast(
            &mut [
                Some(BodyStep { entity: &mut a, spec: a_spec, loads: Loads::default() }),
                Some(BodyStep { entity: &mut b, spec: b_spec, loads: Loads::default() }),
            ],
            space,
            empty,
        );
        assert!(b.centre_px[0] - a.centre_px[0] + 0.01 >= a_spec.radius_px(space) + b_spec.radius_px(space));
    }
    assert!(a.velocity_m_s[0] < 0.0 && b.velocity_m_s[0] > 0.0);
    assert!((ma * a.velocity_m_s[0] + mb * b.velocity_m_s[0] - momentum).abs() < 1e-5);
    let e = (a_spec.bounce() * b_spec.bounce()).sqrt();
    assert!((b.velocity_m_s[0] - a.velocity_m_s[0] - 3.0 * e).abs() < 1e-4);
}

#[test]
fn a_dropped_disc_bounces_off_a_supported_disc() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| (y < 10).then_some(RIGID);
    let mut upper = Entity::spawn(Kind::Blob, [80.0, 51.0], spec, SPACE, floor).unwrap();
    let mut lower = Entity::spawn(Kind::Blob, [80.0, 18.1], spec, SPACE, floor).unwrap();
    let mut bounce = 0.0f32;
    for _ in 0..52 {
        step_cast(
            &mut [Some(BodyStep { entity: &mut upper, spec, loads: Loads::default() }), Some(BodyStep { entity: &mut lower, spec, loads: Loads::default() })],
            SPACE,
            floor,
        );
        let gap = upper.centre_px[1] - lower.centre_px[1] - 2.0 * spec.radius_px(SPACE);
        assert!(gap > -0.12, "overlap {gap}");
        assert!((lower.centre_px[1] - 18.0).abs() < 0.1);
        bounce = bounce.max(upper.velocity_m_s[1]);
    }
    assert!(bounce > 0.25, "top blob only rebounded at {bounce} m/s");
}

#[test]
fn a_soft_bed_absorbs_an_impact_that_a_hard_surface_returns() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let mut returns = [0.0f32; 2];
    for (i, bounce) in [0.0, 0.55].into_iter().enumerate() {
        let bed = |_, y| (y < 10).then_some(Surface { bounce, ..RIGID });
        let mut e = Entity::spawn(Kind::Blob, [45.0, 33.0], spec, SPACE, bed).unwrap();
        for _ in 0..38 {
            e.step(spec, SPACE, Loads::default(), bed);
            returns[i] = returns[i].max(e.velocity_m_s[1]);
        }
    }
    assert!(returns[0] < 0.02 && returns[1] > 0.7, "{returns:?}");
}

#[test]
fn a_solid_cover_keeps_the_blob_in_place_even_with_nearby_open_space() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let empty = |_, _| None;
    let cover = |x, y| (y < 36 && (36..64).contains(&x)).then_some(RIGID);
    let mut blob = Entity::spawn(Kind::Blob, [50.0, 30.0], spec, SPACE, empty).unwrap();
    for _ in 0..15 {
        blob.step(spec, SPACE, Loads::default(), cover);
        assert!(blob.buried && blob.centre_px == [50.0, 30.0]);
        assert_eq!(blob.velocity_m_s, [0.0; 2]);
    }
    blob.step(spec, SPACE, Loads::default(), empty);
    assert!(!blob.buried && blob.centre_px[1] < 30.0);
}

#[test]
fn curious_and_wary_blobs_choose_opposite_hop_directions() {
    let set = EntitiesSpec::builtin().unwrap();
    let floor = |_, y| (y < 10).then_some(RIGID);
    let mut motions = [0.0; 2];
    for (i, motion) in motions.iter_mut().enumerate() {
        let spec = set.blob.varied(1.0, set.personality[i]);
        let other_spec = set.blob.varied(1.0, set.personality[3]);
        let mut a = Entity::spawn(Kind::Blob, [45.0, 18.1], spec, SPACE, floor).unwrap();
        let mut b = Entity::spawn(Kind::Blob, [76.0, 18.1], other_spec, SPACE, floor).unwrap();
        let mut crouched = false;
        for _ in 0..102 {
            step_cast(
                &mut [
                    Some(BodyStep { entity: &mut a, spec, loads: Loads::default() }),
                    Some(BodyStep { entity: &mut b, spec: other_spec, loads: Loads::default() }),
                ],
                SPACE,
                floor,
            );
            crouched |= a.grounded && a.squash > 0.15;
        }
        assert!(crouched, "pre-hop compression missing");
        *motion = a.centre_px[0] - 45.0;
    }
    assert!(motions[0] > 4.0 && motions[1] < -4.0, "{motions:?}");
}

#[test]
fn a_fully_buried_blob_waits_for_an_opening() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let air = |_, _| None;
    let mut blob = Entity::spawn(Kind::Blob, [50.0, 50.0], spec, SPACE, air).unwrap();
    let solid = |_, _| Some(RIGID);
    for _ in 0..90 {
        blob.step(spec, SPACE, Loads::default(), solid);
    }
    assert!(blob.buried);
    assert_eq!(blob.centre_px, [50.0, 50.0]);
    assert_eq!(blob.velocity_m_s, [0.0; 2]);
    blob.step(spec, SPACE, Loads::default(), air);
    assert!(!blob.buried && blob.velocity_m_s[1] < 0.0);
}

#[test]
fn a_sloped_surface_redirects_a_landing_downhill() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let ramp = |x: i32, y| (y < 62 - x.div_euclid(2)).then_some(RIGID);
    let mut blob = Entity::spawn(Kind::Blob, [40.5, 76.0], spec, SPACE, ramp).unwrap();
    let mut bounced = false;
    for _ in 0..33 {
        blob.step(spec, SPACE, Loads::default(), ramp);
        if blob.velocity_m_s[1] > 0.4 {
            assert!(blob.velocity_m_s[0] > 0.5 && blob.squash_normal[0] > 0.25, "{:?}", blob.velocity_m_s);
            bounced = true;
            break;
        }
    }
    assert!(bounced);
}

#[test]
fn loose_cover_does_not_project_a_supported_blob_into_the_floor() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| (y < 16).then_some(RIGID);
    let mut blob = Entity::spawn(Kind::Blob, [50.0, 24.1], spec, SPACE, floor).unwrap();
    let underneath = |_, y| match y {
        ..16 => Some(RIGID),
        24..40 => Some(Surface { grip: 0.6, bounce: 0.0, support_only: true, rigid: None }),
        _ => None,
    };
    for _ in 0..40 {
        blob.step(spec, SPACE, Loads::default(), underneath);
        assert!(!blob.buried && blob.centre_px[1] >= 24.0);
    }
    assert!(blob.grounded);
}

#[test]
fn a_particle_snapshot_overlapping_the_centre_cannot_lift_the_blob() {
    let spec = EntitiesSpec::builtin().unwrap().blob;
    let floor = |_, y| (y < 10).then_some(RIGID);
    let mut blob = Entity::spawn(Kind::Blob, [50.0, 18.01], spec, SPACE, floor).unwrap();
    let filled = |_, y| {
        if y < 10 {
            Some(RIGID)
        } else if y < 45 {
            Some(Surface { support_only: true, bounce: 0.0, ..RIGID })
        } else {
            None
        }
    };
    for _ in 0..65 {
        blob.step(spec, SPACE, Loads::default(), filled);
        assert!(!blob.buried);
        assert!((blob.centre_px[1] - 18.0).abs() < 0.05);
    }
}

#[test]
fn a_cube_lands_on_its_flat_face_below_the_equivalent_circle() {
    use jp_play::entities::Shape;
    let floor = |_, y| (y < 10).then_some(Surface { bounce: 0.3, ..RIGID });
    let base = EntitiesSpec::builtin().unwrap().blob;
    let cube = base.with_shape(Shape::Cube);
    let mut blob = Entity::spawn(Kind::Blob, [50.0, 29.0], cube, SPACE, floor).unwrap();
    for _ in 0..76 {
        blob.step(cube, SPACE, Loads::default(), floor);
    }
    let expected = 10.0 + cube.radius_px(SPACE) * core::f32::consts::FRAC_1_SQRT_2;
    assert!(blob.grounded && (blob.centre_px[1] - expected).abs() < 0.05, "{:?}", blob.centre_px);
    assert!(cube.mass_kg(SPACE) < base.mass_kg(SPACE));
}

#[test]
fn a_circle_can_approach_a_cube_corner_closer_than_its_circumcircle() {
    use jp_play::entities::Shape;
    let base = EntitiesSpec::builtin().unwrap().blob;
    let cube = base.with_shape(Shape::Cube);
    let space = Space { gravity_m_s2: 0.0, ..SPACE };
    let air = |_, _| None;
    let mut boxy = Entity::spawn(Kind::Blob, [50.0, 50.0], cube, space, air).unwrap();
    let mut ball = Entity::spawn(Kind::Blob, [64.4, 50.0], base, space, air).unwrap();
    ball.velocity_m_s = [-0.3, 0.0];
    let step = |boxy: &mut Entity, ball: &mut Entity| {
        step_cast(
            &mut [Some(BodyStep { entity: boxy, spec: cube, loads: Loads::default() }), Some(BodyStep { entity: ball, spec: base, loads: Loads::default() })],
            space,
            air,
        );
    };
    step(&mut boxy, &mut ball);
    assert_eq!(boxy.velocity_m_s, [0.0; 2]);
    for _ in 0..10 {
        step(&mut boxy, &mut ball);
    }
    assert!(boxy.velocity_m_s[0] < -0.1 && ball.velocity_m_s[0] > boxy.velocity_m_s[0]);
}
