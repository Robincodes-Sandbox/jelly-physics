use super::*;
#[test]
fn a_second_robot_cannot_stack_damage_or_knockback() {
    let mut r = Runner::new([0., 0.], 1);
    r.robot_contact(1.);
    for _ in 0..29 {
        let previous = r.v;
        r.robot_contact(-1.);
        assert_eq!(r.v, previous);
        assert_eq!(r.health, 96.);
        r.step(1. / 60., 0.0375, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
    }
    for _ in 0..2 {
        r.step(1. / 60., 0.0375, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
    }
    r.robot_contact(-1.);
    assert_eq!(r.health, 92.);
    assert_eq!(spray_damage(0.01), 0.);
    assert!(spray_damage(1.) > spray_damage(0.3));
}
#[test]
fn loose_row_cannot_support_a_runner_but_a_pile_can() {
    for d in [1, 2, 3] {
        for backed in [false, true] {
            let mut r = Runner::new([0., 0.], d);
            r.step(1. / 60., 0.015 / d as f32, 9.81, [0.; 2], |_, y| Cell { grain: y == -1 || (backed && y < 0), ..Cell::default() }, |_, _, _| {});
            assert_eq!(r.grounded, backed);
        }
    }
}
#[test]
fn swim_honours_a_roof_and_dive_reverses_the_stroke() {
    let water = |_: i32, y: i32| Cell { wet: y < 50, hard: y >= 50, ..Cell::default() };
    let mut r = Runner::new([0., 0.], 1);
    r.input.swim_held = true;
    let step = |r: &mut Runner| r.step(1. / 60., 0.015, 9.81, [0.; 2], water, |_, _, _| {});
    for _ in 0..30 {
        step(&mut r);
    }
    let crown = r.shape().pixels.iter().map(|v| v[1]).max().expect("sprite");
    assert_eq!(r.at[1].round() as i32 + crown, 49);
    assert!(!r.grounded);
    r.input.duck = true;
    for _ in 0..15 {
        step(&mut r);
    }
    assert!(r.v[1] < 0. && r.at[1] < 0.);
}
#[test]
fn rising_mask_lifts_the_soles_but_a_low_ceiling_blocks_them() {
    for roof in [35, 50] {
        let mut a = Runner::new([20., 0.], 1);
        let mut reaction = 0.;
        a.step(
            1. / 60.,
            0.03,
            9.81,
            [0.; 2],
            |_, y| {
                if y < 1 { Cell { hard: true, body: 1, velocity: [0., 1.], ..Cell::default() } } else { Cell { hard: y >= roof, ..Cell::default() } }
            },
            |_, _, j| reaction += j[1],
        );
        assert!(reaction < 0.);
        assert_eq!(a.trapped, roof == 35);
        if a.trapped {
            assert!(a.health < 100.);
            assert_eq!(a.at[1], 0.);
        } else {
            assert!((1.0..=2.).contains(&a.at[1]));
        }
    }
}
#[test]
fn alpha_drives_contact_and_a_low_roof_blocks_standing() {
    let mut a = Runner::new([20., 0.], 1);
    let f = a.shape();
    let test = |u, v| f.hit(a.at, &|x, y| Cell { hard: x == 20 + u && y == v, ..Cell::default() }).is_some();
    assert!(test(0, 22));
    assert!(!test(-12, 35));
    assert!(!test(-1, 1));
    a.input.duck = true;
    a.step(1. / 60., 0.03, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
    assert_eq!(a.frame, 5);
    a.input.duck = false;
    a.step(1. / 60., 0.03, 9.81, [0.; 2], |_, y| Cell { hard: !(0..30).contains(&y), ..Cell::default() }, |_, _, _| {});
    assert_eq!(a.frame, 5);
}
