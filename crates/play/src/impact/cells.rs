//! What a round does to one pixel or solver cell it reaches: break it, throw it, chip it, and the sparks off steel.

use super::*;

/// Sparks (pixel-game-4#206): a material's `sparks_per_hit` is the mean count for this much energy dissipated on it,
/// a 5.56 mm round's whole (4 g at 900 m/s, data/guns.toml), and a strike throws in proportion to what it dissipates
/// there: the flecks are heated by the plastic work and fracture of the impact, all of the kinetic energy that is lost
/// (Finney et al. 2013, "A study of ignition by rifle bullets", USDA RMRS-RP-104, eq. 4 and p. 3), so a pistol round
/// throws a third of a rifle round's and a glance only its share.
const SPARK_REF_KG: f32 = 0.004;
const SPARK_REF_M_S: f32 = 900.0;
const SPARK_REF_J: f32 = 0.5 * SPARK_REF_KG * SPARK_REF_M_S * SPARK_REF_M_S;
/// Most sparks one call throws: what the page's overlay holds at once (public/viewer/sparks.js `SPARK_MAX`). The count
/// goes with the energy, which goes as k^4 for the Froude-scaled rows; uncapped, one rifle shot on steel at x10 threw
/// 47,000 (docs/plans/ejecta.md).
pub(super) const SPARKS_MAX: usize = 120;
/// How far one strike's count strays either way from its mean, as a share of it, before the draw rounds it.
const SPARK_COUNT_SPREAD: f32 = 0.4;
/// Half the cone sparks leave in, rad, and their speeds for the reference round, m/s: `SPARK_MIN_M_S` plus a draw of
/// up to `SPARK_DRAW_M_S`. A fleck is a piece of the round or of the face it tore (Finney et al. 2013, p. 3), so the
/// speeds go with the round's at the face against the reference's [`SPARK_REF_M_S`] ([`sparks`]): a pistol's
/// sparks leave slower than a rifle's, and a row Froude-scaled to the world (ADR 0107) throws them sqrt(k) faster,
/// landing in the same pixels.
const SPARK_SPREAD_RAD: f32 = 0.8;
const SPARK_MIN_M_S: f32 = 4.0;
const SPARK_DRAW_M_S: f32 = 10.0;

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
pub(crate) fn spark_count(draws: &mut Draws, per_hit: f32, spent_j: f32) -> usize {
    if per_hit <= 0.0 || spent_j.is_nan() || spent_j <= 0.0 {
        return 0;
    }
    let mean = per_hit * spent_j / SPARK_REF_J;
    let x = mean * (1.0 + SPARK_COUNT_SPREAD * (2.0 * draws.unit() - 1.0));
    ((x + draws.unit()).floor().max(0.0) as usize).min(SPARKS_MAX)
}

/// `n` sparks from (x, y) in a cone about (dx, dy), off a round meeting the face at `struck_m_s`; the event's last
/// number is the struck material, whose columns the page flies and cools them by.
pub(crate) fn sparks(events: &mut Vec<f32>, draws: &mut Draws, (x, y): (f32, f32), (dx, dy): (f32, f32), (n, struck_m_s): (usize, f32), material: u16) {
    let pace = (struck_m_s / SPARK_REF_M_S).max(0.0);
    for _ in 0..n {
        let a = (draws.unit() - 0.5) * 2.0 * SPARK_SPREAD_RAD;
        let v = (SPARK_MIN_M_S + SPARK_DRAW_M_S * draws.unit()) * pace;
        events.extend_from_slice(&[SPARK, x, y, (dx * a.cos() - dy * a.sin()) * v, (dx * a.sin() + dy * a.cos()) * v, f32::from(material)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However much energy a strike leaves on steel, it throws no more sparks than the overlay holds.
    #[test]
    fn a_strike_throws_no_more_sparks_than_the_page_holds() {
        let mut draws = Draws::new(5);
        for j in [1.0, SPARK_REF_J, 1e3 * SPARK_REF_J, 1e6 * SPARK_REF_J] {
            assert!(spark_count(&mut draws, 40.0, j) <= SPARKS_MAX);
        }
        assert_eq!(spark_count(&mut draws, 40.0, 1e6 * SPARK_REF_J), SPARKS_MAX);
    }

    /// The same draws off a round at twice the speed leave at twice the speed: the flecks are pieces of the round.
    #[test]
    fn sparks_leave_at_the_rounds_pace() {
        let speeds = |struck_m_s: f32| {
            let mut events = Vec::new();
            sparks(&mut events, &mut Draws::new(9), (0.0, 0.0), (0.0, 1.0), (32, struck_m_s), 1);
            events.as_chunks::<6>().0.iter().map(|e| e[3].hypot(e[4])).collect::<Vec<f32>>()
        };
        let (slow, fast) = (speeds(SPARK_REF_M_S / 2.0), speeds(SPARK_REF_M_S));
        assert_eq!(slow.len(), 32);
        for (a, b) in slow.iter().zip(&fast) {
            assert!((b / a - 2.0).abs() < 1e-4, "{a} {b}");
            assert!(*b >= SPARK_MIN_M_S && *b <= SPARK_MIN_M_S + SPARK_DRAW_M_S);
        }
    }
}
