//! Plan step 1 (pixel-game-4#11): the skeleton's table against Winter's adult, as numbers.

use jp_character::{Character, Side, data};

fn builtin() -> Character {
    Character::builtin().unwrap()
}

#[test]
fn total_mass_is_75_kg() {
    let m = builtin().skeleton.mass_kg();
    println!("mass {m}");
    assert!((m - 75.0).abs() <= 0.05, "{m}");
    assert_eq!(builtin().skeleton.segments.len(), 16);
}

#[test]
fn zero_pose_heights_match_winter() {
    let sk = builtin().skeleton;
    let p = sk.standing();
    let at = |name: &str| p[sk.index(name).unwrap()];
    let hip = at("pelvis").y;
    let shoulder = at("upper_arm_l").y;
    let crown = at("head").along(sk.segments[sk.index("head").unwrap()].length_m)[1];
    println!("hip {hip} shoulder {shoulder} crown {crown}");
    assert!((hip - 0.928).abs() <= 0.005, "hip {hip}");
    assert!((shoulder - 1.432).abs() <= 0.005, "shoulder {shoulder}");
    assert!((crown - 1.75).abs() <= 0.01, "crown {crown}");
    assert!(sk.lowest(&p).abs() < 1e-5);
    // the arms hang straight down
    for side in ["l", "r"] {
        let hand = at(&format!("hand_{side}"));
        assert!((hand.a - 1.5 * core::f32::consts::PI).abs() < 1e-5);
    }
}

#[test]
fn standing_com_is_0_97_to_1_00_m_up() {
    let sk = builtin().skeleton;
    let com = sk.com(&sk.standing());
    println!("standing com {com:?}");
    assert!((0.97..=1.00).contains(&com[1]), "{com:?}");
}

#[test]
fn sides_and_terminals() {
    let sk = builtin().skeleton;
    let terminal: Vec<&str> = sk.segments.iter().filter(|s| s.terminal).map(|s| s.name.as_str()).collect();
    assert_eq!(terminal, ["head", "hand_l", "hand_r", "foot_l", "foot_r"]);
    assert_eq!(sk.segments.iter().filter(|s| s.side == Side::Far).count(), 6);
    assert!(sk.joints[0].is_none() && sk.joints[1..].iter().all(|j| j.is_some()));
}

#[test]
fn joint_limits_clamp() {
    let sk = builtin().skeleton;
    let knee = sk.index("shank_l").unwrap();
    let mut q = vec![0.0; sk.segments.len()];
    q[knee] = -1.0;
    sk.clamp(&mut q);
    assert_eq!(q[knee], 0.0);
    q[knee] = 4.0;
    sk.clamp(&mut q);
    assert!((q[knee] - 135f32.to_radians()).abs() < 1e-5);
    // knee flexion takes the foot back (-x) facing +x
    let p = sk.pose([0.0, 1.0], &q);
    assert!(p[knee + 1].x < p[knee].x);
}

fn broken(from: &str, to: &str) -> String {
    assert!(data::CHARACTER_TOML.contains(from), "{from}");
    match Character::parse(&data::CHARACTER_TOML.replacen(from, to, 1)) {
        Ok(_) => panic!("{to} was accepted"),
        Err(e) => e,
    }
}

#[test]
fn malformed_toml_fails_naming_the_field() {
    let e = broken("mass_kg = 10.65", "mass_kg = \"heavy\"");
    assert!(e.contains("mass_kg"), "{e}");
    let e = broken("length_m = 0.12\n", "");
    assert!(e.contains("length_m"), "{e}");
    let e = broken("length_m = 0.12\n", "length_m = 0.12\nlenght_m = 1.0\n");
    assert!(e.contains("lenght_m"), "{e}");
    let e = broken("mass_kg = 10.65", "mass_kg = -10.65");
    assert!(e.contains("pelvis") && e.contains("mass_kg"), "{e}");
    let e = broken("com = 0.56", "com = 1.56");
    assert!(e.contains("abdomen") && e.contains("com"), "{e}");
    let e = broken("parent = \"abdomen\"", "parent = \"spine\"");
    assert!(e.contains("thorax") && e.contains("parent"), "{e}");
    let e = broken("mass_kg = 16.20", "mass_kg = 17.20");
    assert!(e.contains("mass_kg") && e.contains("sum"), "{e}");
    let e = broken("min_deg = 0.0\nmax_deg = 135.0", "min_deg = 135.0\nmax_deg = 0.0");
    assert!(e.contains("knee") && e.contains("min_deg"), "{e}");
    let e = broken("drive_n = 900.0", "drive_n = 0.0");
    assert!(e.contains("controller.drive_n"), "{e}");
}
