use super::*;

/// pixel-game-4#259: the main gun's round at x10 over-matching a 6 cm plate (4 pixels at 1.5 cm) strikes out exactly
/// the pixels its swept strip crossed, the plate's whole width over the rows its calibre covers, and nothing else; the
/// plate's larger half keeps its id; every unit of the plate and the round is in the plate, a debris body or the round
/// after (u64, the ledger's `KG_PER_UNIT`), the world taking none. An 18 cm plate the round stops in is holed only up
/// to where it rests, and the round's units stay there, in a body of its own in the last cell it holed
/// (pixel-game-4#262), moving with the plate.
#[test]
fn a_bore_strikes_out_the_pixels_it_crossed_and_keeps_every_unit() {
    for (w_px, through) in [(4, true), (12, false)] {
        let (mut m, mut r, id) = plate(w_px);
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (m.s, m.s, 0.0);
        m.damage = Some(settings);
        // A quarter pixel off the rows' edges, so which rows the strip covers is not a rounding question.
        r.y += 0.25;
        let (y, half) = (r.y, r.diameter_m / 2.0 / m.s);
        let plate0 = m.bodies.get(id).unwrap();
        let (y0_px, units0) = (plate0.1.y_m / m.s, (plate0.0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64);
        let ids0: Vec<u32> = m.bodies.iter().map(|(b, _)| b.id).collect();
        let round0 = r.mass_units;
        let met = meet(&mut m, &mut Draws::new(3), &mut r, 1.0 / 60.0, &mut Strike::default()).expect("the plate is met");
        assert_eq!((met.body, met.stopped), (id, !through));
        let rows = ((y - half - y0_px).floor() as i32)..=((y + half - y0_px).floor() as i32);
        let units: u64 = m.bodies.iter().map(|(b, _)| b.mask.total_units().unwrap()).sum();
        assert_eq!(units + r.mass_units, units0 + round0, "units before against the plate's, debris's and round's after");
        assert_eq!((met.lodged, r.mass_units), if through { (0, round0) } else { (round0, 0) }, "what the round left");
        for (b, _) in m.bodies.iter() {
            assert_eq!(b.mass.mass_kg, b.mask.total_units().unwrap() as f64 * jp_bodies::KG_PER_UNIT, "body {}", b.id);
        }
        assert!(ids0.iter().all(|i| m.bodies.get(*i).is_some()), "the plate kept its id");
        if through {
            assert_eq!(
                met.holed,
                (w_px * (rows.end() - rows.start() + 1)) as usize,
                "{} rows of the strip, {} holed",
                rows.end() - rows.start() + 1,
                met.holed
            );
            // The plate below the hole keeps its id: its rows are the rows under the strip.
            assert_eq!(m.bodies.get(id).unwrap().0.mask.h, *rows.start());
        } else {
            // Blind: the bore's columns up to where it rests, under the plate's width.
            let cols = met.holed / (rows.end() - rows.start() + 1) as usize;
            assert!(met.holed % (rows.end() - rows.start() + 1) as usize == 0 && cols > 0 && cols < w_px as usize, "{} holed", met.holed);
            assert!((cols as f32 - met.bored_m / m.s).abs() <= 1.0, "{cols} columns holed, bored {} px", met.bored_m / m.s);
            // The round's own body, at rest in a cell the bore emptied: not inside the plate.
            let (lodged, at) = m.bodies.iter().find(|(b, _)| b.mask.total_units() == Some(round0) && !ids0.contains(&b.id)).expect("the round's body");
            let (body, pose) = m.bodies.get(id).unwrap();
            let (u, v) = (((at.x_m - pose.x_m) / m.s + 0.5).floor() as i32, ((at.y_m - pose.y_m) / m.s + 0.5).floor() as i32);
            assert_eq!(body.mask.at(u, v), 0, "the round's body {} sits in plate cell ({u}, {v}), still filled", lodged.id);
            // Moving with the plate (ADR 0118: the free 19 kg plate cannot stop the 4 kg round to rest), to 1e-3.
            let (vx, vy) = (at.vx_m_s - pose.vx_m_s, at.vy_m_s - pose.vy_m_s);
            assert!((u as f32 + 1.0 - met.bored_m / m.s).abs() <= 1.0 && vx.hypot(vy) <= 1e-3 * pose.vx_m_s.abs(), "{vx} {vy} m/s off the plate's");
        }
        println!(
            "{} cm plate: strip {half:.2} px each side, rows {rows:?}, {} pixels holed, {units0} units kept across {} bodies",
            w_px as f32 * m.s * 100.0,
            met.holed,
            m.bodies.len()
        );
    }
}

/// pixel-game-4#259 on a tank: the x10 main gun's round from one MBT into the other, with damage on. The part it meets
/// is holed and keeps its id and its joints, the tank keeps every part, and every unit of the parts it met and of the
/// round is in them or in debris after (u64), the round's own in a body where it stopped.
#[test]
fn a_round_holes_the_tank_it_meets_and_the_part_keeps_its_joints() {
    let (mut m, settings, mut play, a, b, row) = duel();
    m.damage = Some(settings.clone());
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    let theirs = parts(&m.bodies, b);
    let joints0: Vec<usize> = theirs.iter().map(|&id| m.bodies.joints_of(id)).collect();
    let units0: u64 = theirs.iter().map(|&id| (m.bodies.get(id).unwrap().0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64).sum();
    let ids0: Vec<u32> = m.bodies.iter().map(|(x, _)| x.id).collect();
    play.host_fire(&mut m.bodies, m.s, a, row, 1.0);
    let round = play.flight.rounds[0].mass_units;
    let mut holed = 0;
    for _ in 0..10 {
        for f in play.fly(&mut m, dt) {
            if let Flown::Round { strike, .. } = f {
                holed += usize::from(strike.p_lost != [0.0; 2]);
            }
        }
        m.bodies.step(&w, &m.table, &settings, dt);
    }
    assert_eq!(holed, 1, "the round met the other tank once");
    assert_eq!(parts(&m.bodies, b), theirs, "the tank lost a part");
    let joints: Vec<usize> = theirs.iter().map(|&id| m.bodies.joints_of(id)).collect();
    assert_eq!(joints, joints0, "a part lost a joint");
    let debris: Vec<u32> = m.bodies.iter().map(|(x, _)| x.id).filter(|i| !ids0.contains(i)).collect();
    assert!(!debris.is_empty(), "nothing was struck out");
    let units = |id: u32| m.bodies.get(id).unwrap().0.mask.total_units();
    // Parts never struck have no units yet: their mass is still what they were given.
    let after: u64 = theirs
        .iter()
        .map(|&id| units(id).unwrap_or_else(|| (m.bodies.get(id).unwrap().0.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64))
        .chain(debris.iter().map(|&id| units(id).unwrap()))
        .sum();
    assert_eq!(after, units0 + round, "units before and the round's against the parts' and debris's after");
    let struck: Vec<u32> = theirs.iter().copied().filter(|&id| m.bodies.get(id).unwrap().0.edits > 0).collect();
    println!("struck {struck:?}, {} debris bodies, joints {joints:?}, {units0} units kept", debris.len());
}

/// pixel-game-4#262: a round that stops in a body leaves its mass there. The duel with damage on, flown through
/// `Play::fly`: the units of every body, the world (none: `Open` takes no matter) and the rounds in flight are the
/// same each tick before the hit and after it; the round's units are the flight's `lodged_units`, none retired, and the
/// flight owns what it was given (`source_units == owned_units`). The round's body is at rest where it stopped, in the
/// hole it bored in Tank 2.
#[test]
fn a_round_that_stops_in_a_tank_leaves_its_mass_there() {
    let (mut m, settings, mut play, a, b, row) = duel();
    m.damage = Some(settings.clone());
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    play.host_fire(&mut m.bodies, m.s, a, row, 1.0);
    let round = play.flight.rounds[0].mass_units;
    let total = |m: &Open, play: &Play| -> u64 {
        let bodies: u64 = m.bodies.iter().map(|(x, _)| x.mask.total_units().unwrap_or_else(|| (x.mass.mass_kg / jp_bodies::KG_PER_UNIT).round() as u64)).sum();
        bodies + play.flight.rounds.iter().map(|r| r.mass_units).sum::<u64>()
    };
    let (total0, retired0, ids0) = (total(&m, &play), play.flight.round_retired_units, m.bodies.iter().map(|(x, _)| x.id).collect::<Vec<_>>());
    let (mut at, mut in_part) = (None, None);
    for _ in 0..10 {
        for f in play.fly(&mut m, dt) {
            if let Flown::Round { strike, done: true, .. } = f {
                at = Some([strike.end[0], strike.end[1]]);
                // Where it stopped, as it stopped: a pixel of Tank 2's, or one the bore struck out of it.
                in_part = m.body_hit(strike.end[0], strike.end[1]).map(|h| h.id);
            }
        }
        m.bodies.step(&w, &m.table, &settings, dt);
        assert_eq!(total(&m, &play), total0, "units of the bodies and rounds");
        assert_eq!(play.flight.source_units, play.flight.owned_units(), "the flight's ledger");
    }
    let at = at.expect("the round stopped");
    assert!(play.flight.rounds.is_empty());
    assert_eq!((play.flight.lodged_units, play.flight.round_retired_units - retired0), (round, 0), "lodged, retired");
    let (lodged, p) = m.bodies.iter().find(|(x, _)| !ids0.contains(&x.id) && x.mask.total_units() == Some(round)).expect("the round's body");
    let off = (p.x_m / m.s - at[0]).hypot(p.y_m / m.s - at[1]);
    let speed = p.vx_m_s.hypot(p.vy_m_s);
    println!(
        "round of {round} units stopped at {at:?} px in part {in_part:?}, lodged in body {} {off:.2} px off at {speed} m/s, {total0} units throughout",
        lodged.id
    );
    assert!(in_part.is_some_and(|id| parts(&m.bodies, b).contains(&id) || !ids0.contains(&id)), "it stopped inside Tank 2");
    assert!(off <= 2.0, "the round's body is {off} px from where it stopped");
    assert!(speed < 1e-3, "the round's body moves at {speed} m/s, ten ticks on");
}
