//! pixel-game-4#314: a character's puppet met by the figure's pistol round at the viewer's x2.5. The puppet is driven
//! (posed by its figure, not the rigid step) and keeps what it is given for its figure, up to its room, the figure's
//! `knock_max_m_s` times its mass; past it the world takes the rest, as a fixed body's. Since ADR 0118 `held` cut the
//! round as against a free 1.172 kg body: of its 72.1 N s it lost 65.2, the puppet took its room of 7.03, and the round
//! flew on at 55.6 m/s (a puppet lodges nothing), met the puppet again the next tick and filled a fresh room (5.60 N s
//! more). The figure took two knocks from one round, and characters-check saw 10.5 to 11.5 m/s against a knock_max of
//! 6. A driven body is not cut: the round stops in the first meeting and the room is filled once.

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
