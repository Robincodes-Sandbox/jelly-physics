//! What a round does to one pixel or solver cell it reaches: break it, throw it, chip it, and the sparks off steel.

use super::*;

/// Spends up to `energy` on pixel (x, y): breaks ground or throws a grain once it has taken its `impact_pa` worth,
/// carrying damage over otherwise. Ground breaks a solver cell at a time (`Matter::cell_of`): a pixel broken alone
/// leaves its cell solid to the grid, and the chip put there is thrown out at hundreds of m/s. Returns the energy
/// spent.
#[allow(clippy::too_many_arguments)]
pub(super) fn hit(
    m: &mut impl Matter,
    im: &mut Impacts,
    draws: &mut Draws,
    events: &mut Vec<f32>,
    (x, y): (i32, i32),
    energy: f32,
    n: (f32, f32),
    d: (f32, f32),
) -> f32 {
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let c = cell(m, x, y);
    let Some(p) = m.props(c.material) else { return 0.0 };
    // A tick keeps only so many kick rectangles; past that the grain stays and the round spends nothing on it.
    if p.impact_pa <= 0.0 || matches!(c.kind, Kind::Empty | Kind::Liquid) || (c.kind == Kind::Grains && !m.room()) {
        return 0.0;
    }
    let (q, pixels, cost) = if c.kind == Kind::Ground {
        let q = m.cell_of(x, y);
        let (pixels, cost) = quad(m, q);
        (q, pixels, cost)
    } else {
        ((x, y), vec![(x, y, c.material)], p.impact_pa * cell_m3)
    };
    let taken = im.damage.get(&q).copied().unwrap_or(0.0);
    if take(m, im, draws, events, q, &pixels, cost, energy, false, n, d) { cost - taken } else { energy }
}

/// The breakable ground pixels of the solver cell whose lowest, leftmost pixel is `q`, and their cost to break, J.
pub(super) fn quad(m: &impl Matter, (qx, qy): (i32, i32)) -> (Vec<(i32, i32, u16)>, f32) {
    let s = m.pixel_m();
    let pixels: Vec<(i32, i32, u16)> = QUAD
        .iter()
        .map(|&(i, j)| (qx + i, qy + j))
        .filter_map(|(px, py)| {
            let q = cell(m, px, py);
            (q.kind == Kind::Ground && m.props(q.material).is_some_and(|t| t.impact_pa > 0.0)).then_some((px, py, q.material))
        })
        .collect();
    let cost = pixels.iter().filter_map(|p| m.props(p.2)).map(|t| t.impact_pa * s * s * s).sum();
    (pixels, cost)
}

/// Gives the cell at `q` `energy` J against its `cost`: breaks it once its damage reaches the cost, or at once when
/// `now`, and throws its pixels as chips; else carries the damage. True when it broke.
#[allow(clippy::too_many_arguments)]
pub(super) fn take(
    m: &mut impl Matter,
    im: &mut Impacts,
    draws: &mut Draws,
    events: &mut Vec<f32>,
    (qx, qy): (i32, i32),
    pixels: &[(i32, i32, u16)],
    cost: f32,
    energy: f32,
    now: bool,
    n: (f32, f32),
    d: (f32, f32),
) -> bool {
    let taken = im.damage.get(&(qx, qy)).copied().unwrap_or(0.0);
    if taken + energy < cost && !now {
        im.damage.insert((qx, qy), taken + energy);
        return false;
    }
    im.damage.remove(&(qx, qy));
    // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water standing
    // over it once the rectangles merge.
    let at: Vec<(i32, i32)> = pixels.iter().map(|&(px, py, _)| (px, py)).collect();
    m.break_cell((qx, qy), &at);
    // Where what nothing breaks still makes the cell solid, the debris goes as dust rather than into it.
    let left = QUAD.iter().filter(|&&(i, j)| cell(m, qx + i, qy + j).kind == Kind::Ground).count();
    if left < 2 {
        for &(px, py, pm) in pixels {
            chip(m, im, draws, events, (px, py), pm, n, d);
        }
    }
    true
}

/// A solver cell's pixels from its lowest, leftmost.
const QUAD: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

/// The velocity a broken pixel of `material` leaves at: back out of the surface, between the normal and the round's
/// reflection, spread by a draw, from a share of the energy that broke it.
pub(super) fn eject(m: &impl Matter, draws: &mut Draws, material: u16, n: (f32, f32), d: (f32, f32)) -> [f32; 2] {
    let Some(p) = m.props(material) else { return [0.0, 0.0] };
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let mass = p.density_kg_m3 * cell_m3;
    let v = (2.0 * EJECT_SHARE * p.impact_pa * cell_m3 / mass.max(1e-6)).sqrt().min(EJECT_MAX_M_S);
    let dot = d.0 * n.0 + d.1 * n.1;
    let (rx, ry) = (d.0 - 2.0 * dot * n.0, d.1 - 2.0 * dot * n.1);
    let a = (draws.unit() - 0.5) * 2.0 * EJECT_SPREAD_RAD;
    let (bx, by) = (EJECT_REFLECT * rx + n.0, EJECT_REFLECT * ry + n.1);
    let (ex, ey) = (bx * a.cos() - by * a.sin(), bx * a.sin() + by * a.cos());
    let e = (ex * ex + ey * ey).sqrt().max(1e-6);
    let k = v * (EJECT_SPEED_MIN + (1.0 - EJECT_SPEED_MIN) * draws.unit()) / e;
    clamp_speed([ex * k, ey * k])
}

/// The debris of broken ground pixel (x, y) joins the engine in that pixel, now empty and its cell open, and the
/// engine flies it.
#[allow(clippy::too_many_arguments)]
pub(super) fn chip(
    m: &mut impl Matter,
    im: &mut Impacts,
    draws: &mut Draws,
    events: &mut Vec<f32>,
    (x, y): (i32, i32),
    material: u16,
    n: (f32, f32),
    d: (f32, f32),
) {
    let Some(into) = m.props(material).and_then(|p| p.debris) else { return };
    let v = eject(m, draws, material, n, d);
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    if !m.place(cx, cy, v, into) {
        im.refused += 1;
    }
    events.extend_from_slice(&[CHIP, cx, cy, v[0], v[1], f32::from(into)]);
}

/// How many sparks `spent_j` dissipated on a material of `per_hit` throws: its mean scaled by the energy, spread by
/// [`SPARK_COUNT_SPREAD`], and rounded by a draw so the mean holds exactly (floor of x plus a unit draw averages x).
pub(super) fn spark_count(draws: &mut Draws, per_hit: f32, spent_j: f32) -> usize {
    if per_hit <= 0.0 || spent_j.is_nan() || spent_j <= 0.0 {
        return 0;
    }
    let mean = per_hit * spent_j / SPARK_REF_J;
    let x = mean * (1.0 + SPARK_COUNT_SPREAD * (2.0 * draws.unit() - 1.0));
    (x + draws.unit()).floor().max(0.0) as usize
}

/// `n` sparks from (x, y) in a cone about (dx, dy); the event's last number is the struck material, whose columns the
/// page flies and cools them by.
pub(super) fn sparks(events: &mut Vec<f32>, draws: &mut Draws, (x, y): (f32, f32), (dx, dy): (f32, f32), n: usize, material: u16) {
    for _ in 0..n {
        let a = (draws.unit() - 0.5) * 2.0 * SPARK_SPREAD_RAD;
        let v = SPARK_MIN_M_S + SPARK_DRAW_M_S * draws.unit();
        events.extend_from_slice(&[SPARK, x, y, (dx * a.cos() - dy * a.sin()) * v, (dx * a.sin() + dy * a.cos()) * v, f32::from(material)]);
    }
}
