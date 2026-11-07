//! The round's reaction on loose matter: the momentum and energy a march loses, shared among the pixels near its
//! nose and handed to the solver as capped impulses (#142, #166).

use super::*;
/// Most of its momentum loss a round sends back up its path as a crown while it is in the liquid's first
/// [`SHARE_RADIUS_LIQUID_PX`] pixels: the displaced liquid has nowhere to go but up the hole it came down.
pub(super) const CROWN_MAX: f32 = 0.5;
/// Reynolds number at which the crown is half what it could be: inertia makes a crown and viscosity (lava, oil) smothers it.
const CROWN_RE: f32 = 1.0e4;

/// The crown's share for a round at `speed`, `near` the surface it entered by, in a liquid of density `rho` and viscosity `mu`.
pub(super) fn crown_share(near: bool, speed: f32, diameter_m: f32, rho: f32, mu: f32) -> f32 {
    let re = rho * speed * diameter_m / mu.max(1e-6);
    if near { CROWN_MAX * re / (re + CROWN_RE) } else { 0.0 }
}

/// What a march accumulates to hand the matter: the change of velocity per pixel, in the order of the pixels.
/// Each pixel's total change of velocity and, apart, the forward part of it (the round's reaction).
pub(super) type Pushes = std::collections::BTreeMap<(i32, i32), [f32; 4]>;

/// A loose pixel near the nose: its cell, weight, distance and direction from the nose.
type Candidate = ((i32, i32), f32, f32, (f32, f32));

/// What one `share` call gives away: where, along what, how much momentum and energy, over what reach.
pub(super) struct Loss {
    pub(super) at: (f32, f32),
    pub(super) d: (f32, f32),
    pub(super) dp: f32,
    pub(super) de: f32,
    pub(super) radius: f32,
    pub(super) radial_share: f32,
    /// Share of `dp` sent back up the path by the liquid behind the nose, with the same again added to the push forward so
    /// the net is still `dp`; zero past the entry zone and in the grains.
    pub(super) crown: f32,
    /// Grains: the slice is one pixel thick through a 3D world extruded across it, so the loss is shared over the
    /// sphere of pixels about the nose and the slice keeps its column's part (#166). Liquid keeps the 2D share.
    pub(super) extrude: bool,
}

/// The weight of pixel column at in-plane distance squared `d2` px² through an extruded world: the sum over the
/// slices k = -R..R in front of and behind the plane of `1 - (r/R)² / 2` at r² = d2 + k², within `radius`. The plane's
/// own pixel is the k = 0 term; the slice is given that term's share of the sphere's sum.
fn column(d2: f32, radius: f32) -> f32 {
    let r2 = radius * radius;
    let k = radius.floor() as i32;
    (-k..=k).map(|k| d2 + (k * k) as f32).filter(|&q| q <= r2).map(|q| 1.0 - 0.5 * q / r2).sum()
}

/// Shares the momentum `dp` (N s along `d`) a round lost over a half-pixel step at `at`, and the energy `de` (J) it
/// lost, among the loose pixels within `radius` px of its nose: the reaction is forward, `dp` shared by 1 - (d/R)^2 / 2, and
/// `radial_share` of `de` is outward kinetic energy from the nose, by the same weights. Records the sums.
pub(super) fn share(m: &impl Matter, cap: usize, pushes: &mut Pushes, out: &mut Strike, loss: Loss) {
    let Loss { at, d, dp, de, radius, radial_share, crown, extrude } = loss;
    let s = m.pixel_m();
    let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
    let r = radius.ceil() as i32;
    let mut cells: Vec<Candidate> = Vec::new();
    for j in -r..=r {
        for i in -r..=r {
            let (x, y) = (cx + i, cy + j);
            let c = cell(m, x, y);
            if !matches!(c.kind, Kind::Grains | Kind::Liquid) {
                continue;
            }
            let (rx, ry) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
            let dist = rx.hypot(ry);
            if dist > radius {
                continue;
            }
            let Some(p) = m.props(c.material) else { continue };
            let w = 1.0 - 0.5 * (dist / radius).powi(2);
            let dir = if dist > 0.3 { (rx / dist, ry / dist) } else { (0.0, 0.0) };
            cells.push(((x, y), w, (p.density_kg_m3 * s * s * s).max(1e-6), dir));
        }
    }
    let plane: f32 = cells.iter().map(|c| c.1).sum();
    if plane <= 0.0 {
        return;
    }
    let total =
        if extrude { cells.iter().map(|c| column((c.0.0 as f32 + 0.5 - at.0).powi(2) + (c.0.1 as f32 + 0.5 - at.1).powi(2), radius)).sum() } else { plane };
    let slice = plane / total;
    // The liquid behind the nose, between it and the free surface, is where displaced liquid can go back up the path.
    let behind = |dir: (f32, f32)| crown > 0.0 && dir.0 * d.0 + dir.1 * d.1 < -0.2;
    let total_back: f32 = cells.iter().filter(|c| behind(c.3)).map(|c| c.1).sum();
    let crown = if total_back > 0.0 { crown } else { 0.0 };
    for &((x, y), w, mass, dir) in &cells {
        if pushes.len() >= cap && !pushes.contains_key(&(x, y)) {
            continue;
        }
        let f = dp * (1.0 + crown) * w / total / mass;
        let back = if behind(dir) { crown * dp * w / total_back / mass } else { 0.0 };
        let vr = (2.0 * radial_share * de * w / total / mass).sqrt();
        let e = pushes.entry((x, y)).or_insert([0.0; 4]);
        e[0] += d.0 * (f - back) + dir.0 * vr;
        e[1] += d.1 * (f - back) + dir.1 * vr;
        e[2] += d.0 * (f - back);
        e[3] += d.1 * (f - back);
    }
    out.radial_budget_j += radial_share * de * slice;
    out.unslab_j += de * (1.0 - slice);
    out.p_lost[0] += d.0 * dp;
    out.p_lost[1] += d.1 * dp;
    out.p_slice[0] += d.0 * dp * slice;
    out.p_slice[1] += d.1 * dp * slice;
}

/// The radius of the half disc a strike's pushed pixels would fill, px: the crater a gravity-regime spray scales
/// with (`crate::ejecta`). At least a pixel.
pub(super) fn pushed_radius_px(pushes: &Pushes) -> f32 {
    (2.0 * pushes.len() as f32 / std::f32::consts::PI).sqrt().max(1.0)
}

/// Hands the matter what was shared: each pixel's change of velocity, capped, as an impulse the solver adds.
pub(super) fn hand_over(m: &mut impl Matter, pushes: &Pushes, out: &mut Strike, entry: Option<((f32, f32), (f32, f32))>) {
    let s = m.pixel_m();
    // Velocities added by successive steps add up coherently, and their energy as the square: the outward parts are
    // scaled so that together they carry no more than the energy the march set aside for them.
    let mut raw_j = 0.0f32;
    for (&(x, y), dv) in pushes {
        if let Some(p) = m.props(cell(m, x, y).material) {
            let (rx, ry) = (dv[0] - dv[2], dv[1] - dv[3]);
            raw_j += 0.5 * (p.density_kg_m3 * s * s * s) * (rx * rx + ry * ry);
        }
    }
    let kr = if raw_j > out.radial_budget_j { (out.radial_budget_j / raw_j).sqrt() } else { 1.0 };
    // A liquid's splash, the outward part, goes no faster than water's ejecta median for the crater its pushes fill
    // (Housen and Holsapple 2011, case C1): the solver carries the bulk, the drawn droplets the fast tail. As sqrt(g R),
    // so the splash lands in the same pixels at every world scale. The forward part is the round's momentum going on
    // into the liquid and keeps the wake's cap.
    let splash_cap = crate::ejecta::WATER.median() * crate::ejecta::froude_m_s(m.gravity_m_s2(), pushed_radius_px(pushes) * s);
    for (&(x, y), &dv) in pushes {
        let c = cell(m, x, y);
        let Some(p) = m.props(c.material) else { continue };
        let mass = (p.density_kg_m3 * s * s * s).max(1e-6);
        let (rx, ry) = ((dv[0] - dv[2]) * kr, (dv[1] - dv[3]) * kr);
        let rr = rx.hypot(ry);
        let kl = if c.kind == Kind::Liquid && rr > splash_cap { splash_cap / rr } else { 1.0 };
        out.radial_clipped_j += 0.5 * mass * rr * rr * (1.0 - kl * kl);
        let dv = [dv[2] + rx * kl, dv[3] + ry * kl, dv[2], dv[3]];
        let cap = if c.kind == Kind::Liquid { PUSH_MAX_LIQUID_M_S } else { PUSH_MAX_GRAINS_M_S };
        let raw = dv[0].hypot(dv[1]);
        out.raw_vmax = out.raw_vmax.max(raw);
        // Over the cap, the outward (radial) part gives way first, and the reaction's forward part only when it
        // alone is over: what is cut is counted, the radial as energy and the forward as momentum.
        let (f, r) = ([dv[2], dv[3]], [dv[0] - dv[2], dv[1] - dv[3]]);
        let mut v = [dv[0], dv[1]];
        let mut kf = 1.0;
        if raw > cap {
            out.clipped_px += 1;
            let (a, b, c) = (r[0] * r[0] + r[1] * r[1], 2.0 * (f[0] * r[0] + f[1] * r[1]), f[0] * f[0] + f[1] * f[1] - cap * cap);
            let q = if c > 0.0 {
                kf = cap / (c + cap * cap).sqrt();
                0.0
            } else if a > 1e-12 {
                ((-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            v = [f[0] * kf + r[0] * q, f[1] * kf + r[1] * q];
            out.radial_clipped_j += 0.5 * mass * a * (1.0 - q * q);
            out.clipped_ns += mass * (1.0 - kf) * (f[0] * f[0] + f[1] * f[1]).sqrt();
        }
        if !m.room() || !m.push(x, y, v, 0) {
            out.unhanded_ns += mass * dv[2].hypot(dv[3]) * kf;
            continue;
        }
        out.p_given[0] += mass * dv[2] * kf;
        out.p_given[1] += mass * dv[3] * kf;
        out.p_net[0] += mass * v[0];
        out.p_net[1] += mass * v[1];
        out.pushed += 1;
        out.push_vmax = out.push_vmax.max(v[0].hypot(v[1]));
        out.push_j += 0.5 * mass * (v[0] * v[0] + v[1] * v[1]);
        if let Some((at, d)) = entry
            && c.kind == Kind::Liquid
            && v[0] * d.0 + v[1] * d.1 < 0.0
            && (x as f32 + 0.5 - at.0).hypot(y as f32 + 0.5 - at.1) < 2.0 * SHARE_RADIUS_LIQUID_PX
        {
            out.back_px += 1;
        }
    }
}
