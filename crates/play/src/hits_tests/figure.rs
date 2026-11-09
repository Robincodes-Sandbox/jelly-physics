//! pixel-game-4#314: a character's puppet met by the figure's pistol round at the viewer's x2.5. The puppet is driven
//! (posed by its figure, not the rigid step) and keeps what it is given for its figure, up to its room, the figure's
//! `knock_max_m_s` times its mass; past it the world takes the rest, as a fixed body's. Since ADR 0118 `held` cut the
//! round as against a free 1.172 kg body: of its 72.1 N s it lost 65.2, the puppet took its room of 7.03, and the round
//! flew on at 55.6 m/s (a puppet lodges nothing), met the puppet again the next tick and filled a fresh room (5.60 N s
//! more). The figure took two knocks from one round, and characters-check saw 10.5 to 11.5 m/s against a knock_max of
//! 6. A driven body is not cut: the round stops in the first meeting and the room is filled once.
//!
//! pixel-game-4#316: the same double fill by another path. A round that ricochets off the puppet into the puppet (off
//! the underside of an arm and down into the body beneath it, as figure3 recorded at (339.6, 43.4)) meets it again the
//! next tick, and the room was fresh by then. A driven body takes from one round once: the round carries the driven
//! bodies it has knocked (`Round::knocked`), and the world takes what it loses to them after.

use super::*;

/// The toy figure at x2.5: 1.172 kg, knock_max 6 m/s (characters-check).
const FIGURE_KG: f64 = 1.172;
const KNOCK_MAX_M_S: f32 = 6.0;

/// A 3 by 11 pixel wood mask carrying `FIGURE_KG` exactly, the size of the toy figure's raster at 3.75 cm pixels.
fn raster(table: &Table) -> Mask {
    let mut mask = Mask::filled(3, 11, table.id("wood").unwrap(), |_, _| 0);
    let total = (FIGURE_KG / jp_bodies::KG_PER_UNIT).round() as u64;
    mask.units = Some((0..33).map(|i| total / 33 + u64::from(i < total % 33)).collect());
    mask
}

/// An 11 by 11 pixel wood mask carrying `FIGURE_KG` exactly: a body three pixels wide on the right (columns 8 to 10)
/// and an arm out to the left from it (columns 0 to 7, rows 6 and 7, y up), whose underside a round rising from the
/// left glances off and down into the body below it.
fn armed(table: &Table) -> Mask {
    let wood = table.id("wood").unwrap();
    let filled = |x: i32, y: i32| x >= 8 || (6..=7).contains(&y);
    let mut mask = Mask::filled(11, 11, wood, |_, _| 0);
    let cells: Vec<bool> = (0..121).map(|i| filled(i % 11, i / 11)).collect();
    let n = cells.iter().filter(|&&f| f).count() as u64;
    let total = (FIGURE_KG / jp_bodies::KG_PER_UNIT).round() as u64;
    let mut k = 0;
    mask.units = Some(
        cells
            .iter()
            .map(|&f| {
                if !f {
                    return 0;
                }
                k += 1;
                total / n + u64::from(k <= total % n)
            })
            .collect(),
    );
    for (i, &f) in cells.iter().enumerate() {
        if !f {
            mask.material[i] = 0;
        }
    }
    mask
}

#[test]
fn a_pistol_round_ricocheting_into_a_figure_fills_its_room_once() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.0375, 0.0375, 0.0);
    let (s, dt) = (settings.pixel_size_m, 1.0 / settings.tick_hz as f32);
    let room = KNOCK_MAX_M_S * FIGURE_KG as f32;
    let colours = vec![Some([1, 2, 3]); 121];
    let mut bodies = Bodies::default();
    let mut origin = [100.0 * s, 10.0 * s];
    let id = bodies.add_puppet(&table, &settings, armed(&table), colours.clone(), origin, room).unwrap();
    bodies.step(&jp_world::World::default(), &table, &settings, dt);
    let mut m = Open { table: table.clone(), bodies, s, ground_px: 0, damage: Some(settings.clone()) };
    assert!((m.body_state(id).unwrap().0.mass_kg - FIGURE_KG).abs() < 1e-9, "weighed from its units exactly");
    let mut play = Play::new(7).unwrap();
    play.at_scale(2.5).unwrap();
    let row = guns::index(&play.guns, "pistol").unwrap();
    play.guns[row].spread_rad = 0.0;
    play.fire(row, 60.0, 4.5, 0.0);
    let mut r = play.flight.rounds[0].clone();
    // Rising at 15 degrees: under the arm's tip, onto its underside at about x 103.
    let (speed, aim) = (r.v[0].hypot(r.v[1]), 15f32.to_radians());
    r.v = [speed * aim.cos(), speed * aim.sin()];
    let p_round = r.mass_kg * speed;
    assert!(p_round > 2.0 * room, "the round carries more than the room twice over: {p_round} N s");
    let mut draws = Draws::new(7);
    let (mut meets, mut got, mut knock, mut lost) = (Vec::new(), 0.0f32, [0.0f32; 2], [0.0f32; 2]);
    for tick in 0..60 {
        let mut out = Strike::default();
        let v_in = r.v;
        let met = meet(&mut m, &mut draws, &mut r, dt, &mut out);
        let j = m.bodies.take_puppet(id).unwrap();
        got += j[0].hypot(j[1]);
        if let Some(met) = met {
            meets.push((tick, met, v_in, r.v));
            lost = [lost[0] + met.p_ns[0], lost[1] + met.p_ns[1]];
        } else {
            (r.x, r.y) = (r.x + r.v[0] * dt / s, r.y + r.v[1] * dt / s);
        }
        // The figure's step: the knock it was given moves it (its decay left out, the worst case).
        knock = [knock[0] + j[0] / FIGURE_KG as f32, knock[1] + j[1] / FIGURE_KG as f32];
        origin = [origin[0] + knock[0] * dt, origin[1] + knock[1] * dt];
        assert!(m.bodies.pose_puppet(&table, &settings, id, armed(&table), colours.clone(), origin, [0.0, 0.0]));
        m.bodies.step(&jp_world::World::default(), &table, &settings, dt);
        if r.v == [0.0; 2] {
            break;
        }
    }
    // The case: turned off the arm, then met again.
    assert!(meets.len() >= 2, "ricocheted into it: {meets:?}");
    let (_, first, v_in, v_out) = meets[0];
    assert!(!first.stopped && v_out[0] > 0.0 && v_out[1] < 0.0 && v_in[1] > 0.0, "turned down off the arm: {meets:?}");
    assert!(meets.iter().all(|q| q.1.body == id), "{meets:?}");
    // Exact: what the round lost is what it had less what it keeps, the puppet kept one room and the world the rest.
    let keep = [r.mass_kg * r.v[0], r.mass_kg * r.v[1]];
    let had = [r.mass_kg * meets[0].2[0], r.mass_kg * meets[0].2[1]];
    assert!((lost[0] + keep[0] - had[0]).hypot(lost[1] + keep[1] - had[1]) < 1e-4 * p_round, "{lost:?} {keep:?} {had:?}");
    assert!((got - room).abs() < 1e-4 * room, "the puppet took {got} N s, its room {room}: {meets:?}");
    assert!(meets[1..].iter().all(|q| !q.1.taken), "the world took the later meetings: {meets:?}");
    assert!(knock[0].hypot(knock[1]) <= KNOCK_MAX_M_S * (1.0 + 1e-4), "knocked to {knock:?} m/s");
}

#[test]
fn a_pistol_round_fills_a_figures_room_once() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.0375, 0.0375, 0.0);
    let (s, dt) = (settings.pixel_size_m, 1.0 / settings.tick_hz as f32);
    let room = KNOCK_MAX_M_S * FIGURE_KG as f32;
    let colours = vec![Some([1, 2, 3]); 33];
    let mut bodies = Bodies::default();
    let mut origin = [100.0 * s, 10.0 * s];
    let id = bodies.add_puppet(&table, &settings, raster(&table), colours.clone(), origin, room).unwrap();
    bodies.step(&jp_world::World::default(), &table, &settings, dt);
    let mut m = Open { table: table.clone(), bodies, s, ground_px: 0, damage: Some(settings.clone()) };
    assert!((m.body_state(id).unwrap().0.mass_kg - FIGURE_KG).abs() < 1e-9, "weighed from its units exactly");
    let mut play = Play::new(7).unwrap();
    play.at_scale(2.5).unwrap();
    let row = guns::index(&play.guns, "pistol").unwrap();
    play.guns[row].spread_rad = 0.0;
    play.fire(row, 60.0, 15.5, 0.0);
    let mut r = play.flight.rounds[0].clone();
    r.v = [r.v[0].hypot(r.v[1]), 0.0];
    let p_round = r.mass_kg * r.v[0];
    assert!(p_round > 2.0 * room, "the round carries more than the room twice over: {p_round} N s");
    let mut draws = Draws::new(7);
    let (mut meets, mut got, mut knock) = (Vec::new(), 0.0f32, 0.0f32);
    for tick in 0..60 {
        let mut out = Strike::default();
        let met = meet(&mut m, &mut draws, &mut r, dt, &mut out);
        let j = m.bodies.take_puppet(id).unwrap();
        got += j[0].hypot(j[1]);
        if let Some(met) = met {
            meets.push((tick, met, r.v));
        } else {
            r.x += r.v[0] * dt / s;
        }
        // The figure's step: the knock it was given moves it (its decay left out, the worst case).
        knock += j[0] / FIGURE_KG as f32;
        origin[0] += knock * dt;
        assert!(m.bodies.pose_puppet(&table, &settings, id, raster(&table), colours.clone(), origin, [knock, 0.0]));
        m.bodies.step(&jp_world::World::default(), &table, &settings, dt);
        if r.v == [0.0; 2] {
            break;
        }
    }
    assert_eq!(meets.len(), 1, "met once: {meets:?}");
    let (_, met, v_out) = meets[0];
    assert!(met.taken && met.stopped && v_out == [0.0; 2], "stopped in it: {met:?} {v_out:?}");
    // Exact: the round lost all it had, the puppet kept its room and the world the rest.
    assert!((met.p_ns[0] - p_round).abs() < 1e-4 * p_round && met.p_ns[1] == 0.0, "{met:?} against {p_round}");
    assert!((got - room).abs() < 1e-4 * room, "the puppet took {got} N s, its room {room}");
    assert!(knock <= KNOCK_MAX_M_S * (1.0 + 1e-4), "knocked to {knock} m/s");
}
