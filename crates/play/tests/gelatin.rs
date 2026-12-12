//! ADR 0130: a closed squared membrane keeps its fill volume until the strain tears it.

use jp_play::gelatin::{Membrane, NODES, POINTS_PER_NODE, Point, Wall, contour, dot, length, sub, unit};

const DT: f32 = 1.0 / 60.0;
const GRAVITY: f32 = 9.81 / 0.015;
const MAX_SPEED: f32 = 300.0;
const FLOOR: f32 = 8.0;

fn test_wall() -> Wall {
    Wall { body: 0, grip: 0.55, restitution: 0.5, velocity_px_s: [0.; 2] }
}

fn height(m: &Membrane) -> f32 {
    let rim = contour(&m.points);
    let lo = rim.iter().map(|p| p.at[1]).fold(f32::INFINITY, f32::min);
    let hi = rim.iter().map(|p| p.at[1]).fold(f32::NEG_INFINITY, f32::max);
    hi - lo
}

#[test]
fn drop_compresses_rebounds_and_recovers() {
    let mut m = Membrane::square([64., 63.], 24., 1.);
    let mut low = 63.0f32;
    let mut flat = 48.0f32;
    let mut rebound = 0.0f32;
    for _ in 0..160 {
        assert!(m.step(DT, GRAVITY, MAX_SPEED, [[0.; 2]; NODES], |p| (p[1] < FLOOR).then(test_wall), |_| {}).is_none());
        flat = flat.min(height(&m));
        low = low.min(m.centre()[1]);
        rebound = rebound.max(m.centre()[1] - low);
        assert!(contour(&m.points).iter().all(|p| p.at[1] >= FLOOR - 0.6));
    }
    assert!(low < 32. && flat < 47.9 && rebound > 1., "low={low:.3}, height={flat:.3}, rebound={rebound:.3}");
    assert!((m.area() / 2304. - 1.).abs() < 0.05);
    assert!(height(&m) > flat + 0.15);
}

#[test]
fn moderate_compression_widens_the_cube_and_a_hard_squeeze_tears_it() {
    let mut m = Membrane::square([64., 38.], 24., 1.);
    let mut max_width = 48.0f32;
    let mut torn_at = None;
    for tick in 0..110 {
        let ceiling = 62. - 0.6 * tick as f32;
        let torn = m.step(DT, GRAVITY, MAX_SPEED, [[0.; 2]; NODES], |p| (p[1] < FLOOR || p[1] >= ceiling).then(test_wall), |_| {});
        let width = m.points.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max) - m.points.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        if tick < 22 {
            assert!(torn.is_none(), "moderate compression at {tick}, strain {}", m.strain);
            assert!(m.area() > 0.88 * 2304., "area {:.3} at tick {tick}", m.area());
            max_width = max_width.max(width);
        }
        if torn.is_some() {
            torn_at = Some(tick);
            break;
        }
    }
    assert!(max_width > 51., "width {max_width}");
    assert!(torn_at.is_some_and(|t| (22..86).contains(&t)), "tore at {torn_at:?}");
}

#[test]
fn corner_contact_rotates_the_membrane_off_a_ledge() {
    let mut m = Membrane::square([88., 85.], 24., 1.);
    m.velocity.fill([25., 0.]);
    let ledge_x = 74.;
    let ledge_y = 45.;
    let wall = |p: Point| (p[1] < FLOOR || (p[0] < ledge_x && p[1] < ledge_y)).then(test_wall);
    let mut tilt = 0.0f32;
    let mut right = 88.0f32;
    for _ in 0..110 {
        assert!(m.step(DT, GRAVITY, MAX_SPEED, [[0.; 2]; NODES], wall, |_| {}).is_none());
        let edge = sub(m.points[2], m.points[0]);
        tilt = tilt.max(dot(edge, [0., 1.]).abs() / length(edge).max(1.));
        right = right.max(m.centre()[0]);
    }
    assert!(tilt > 0.55 && right > ledge_x + m.half_px, "rotation sine {tilt}, rightmost x {right}");
    assert!(m.centre()[1] < ledge_y, "the centre fell below the ledge after tipping");
}

#[test]
fn larger_walls_bend_farther_and_keep_oscillating_after_a_side_impact() {
    let response = |half_px: f32, ratio: f32| {
        let mut m = Membrane::square([160., 160.], half_px, ratio);
        let mut impulse = [[0.; 2]; NODES];
        Membrane::side_kick(&mut impulse, 1, [-270., 0.]);
        let mut peak_bend = 0.0f32;
        let mut late_energy = 0.;
        let mut crossings = 0;
        let mut previous = 0.0f32;
        for tick in 0..100 {
            assert!(m.step(DT, 0., MAX_SPEED, impulse, |_| None, |_| {}).is_none());
            impulse.fill([0.; 2]);
            let edge = sub(m.points[4], m.points[2]);
            let to_mid = sub(m.points[3], m.points[2]);
            let bend = jp_play::gelatin::cross(edge, to_mid) / length(edge) / half_px;
            peak_bend = peak_bend.max(bend.abs());
            if tick >= 18 {
                late_energy += bend * bend;
            }
            if bend.abs() > 0.01 {
                if previous * bend < 0. {
                    crossings += 1;
                }
                previous = bend;
            }
            assert!((m.area() / (4. * half_px * half_px) - 1.).abs() < 0.06);
        }
        (peak_bend, late_energy, crossings)
    };
    let small = response(24., 1.);
    let large = response(48., 2.);
    assert!(small.0 > 0.025 && large.0 > small.0 * 1.2, "{small:?} vs {large:?}");
    assert!(large.1 > small.1 * 2. && large.2 >= 2, "{small:?} vs {large:?}");
}

#[test]
fn rounded_corners_and_a_bent_side_have_continuous_tangents() {
    let mut m = Membrane::square([80., 80.], 24., 1.);
    let rest = contour(&m.points);
    let middle = POINTS_PER_NODE / 2;
    let corner = rest[middle].at;
    assert!(corner[0] > 57.5 && corner[1] > 57.5, "the contact contour rounds off the corner");
    assert_eq!(rest[POINTS_PER_NODE - 1].normal, [0., -1.]);
    assert_eq!(rest[POINTS_PER_NODE].normal, [0., -1.]);

    m.points[3][0] -= 10.;
    let bent = contour(&m.points);
    let crest = 3 * POINTS_PER_NODE + middle;
    let at = bent[crest].at;
    let incoming = unit(sub(at, bent[crest - 1].at));
    let outgoing = unit(sub(bent[crest + 1].at, at));
    assert_eq!(at, m.points[3], "the curve keeps the full deflection under load");
    assert!(dot(incoming, outgoing) > 0.92, "the side should curve through the former hinge");
    assert!((bent[crest].normal[0] - 1.).abs() < 1e-5);
}

#[test]
fn water_slops_back_after_acceleration_and_honey_damps_faster() {
    use jp_play::gelatin::Slosh;
    let mut water = Slosh::default();
    let mut honey = Slosh::default();
    let mut tail = [0.; 2];
    let mut lowest = 0.0f32;
    let mut highest = 0.0f32;
    for tick in 0..140 {
        let push = if tick < 12 { 14. } else { 0. };
        for (i, (wave, viscosity)) in [(&mut water, 0.000001), (&mut honey, 0.023)].into_iter().enumerate() {
            wave.step(DT, 9.81, 0.72, 0.82, viscosity, [push, 0.], 0.);
            if tick >= 35 {
                tail[i] += wave.record()[0].powi(2);
            }
        }
        lowest = lowest.min(water.record()[0]);
        highest = highest.max(water.record()[0]);
    }
    assert!(lowest < -0.25 && highest > 0.08, "{lowest} to {highest}");
    assert!(tail[0] > 2. * tail[1], "{tail:?}");
    assert_eq!(Slosh::restore(water.record()), water);
}

#[test]
fn a_rolling_wave_preserves_fill_area() {
    use jp_play::gelatin::Slosh;
    let mut m = Membrane::square([52., 63.], 24., 1.);
    m.points = m.points.map(|[x, y]| {
        let (x, y) = (x - 52., y - 63.);
        [52. + 0.8 * x - 0.6 * y, 63. + 0.6 * x + 0.8 * y]
    });
    let rim = contour(&m.points);
    let wave = Slosh::restore([-0.6, 3., 0., 0.]);
    let surface = wave.surface(&rim, 0.82);
    let rests = wave.surface(&rim, 1.);
    let mut wet = 0;
    let mut area = 0;
    for yi in 112..392 {
        for xi in 72..352 {
            let p = [xi as f32 * 0.25, yi as f32 * 0.25];
            let inside = rim.iter().zip(rim.iter().cycle().skip(1)).all(|(a, b)| jp_play::gelatin::cross(sub(b.at, a.at), sub(p, a.at)) >= -0.001);
            if inside {
                area += 1;
                wet += u32::from(p[1] < surface.at(p[0]));
                assert!(p[1] < rests.at(p[0]));
            }
        }
    }
    let fraction = wet as f32 / area as f32;
    assert!((fraction - 0.82).abs() < 0.015, "{fraction}");
}
