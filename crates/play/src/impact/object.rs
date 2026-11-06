//! One resolved mask contact spends the same Poncelet loss and ground work as a round (ADR 0096).
use super::*;

pub struct ContactStrike {
    pub at_px: [f32; 2],
    pub v: [f32; 2],
    pub mass_kg: f32,
    pub area_m2: f32,
    pub distance_m: f32,
}

pub fn object_strike(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, c: ContactStrike) -> Strike {
    let ContactStrike { at_px: [x, y], v, mass_kg: mass, area_m2: area, distance_m: dl } = c;
    let speed = v[0].hypot(v[1]);
    let mut out = Strike { end: [x, y, v[0], v[1]], ..Strike::default() };
    if speed <= 0.0 {
        return out;
    }
    let d = (v[0] / speed, v[1] / speed);
    let c = cell(m, x.floor() as i32, y.floor() as i32);
    let Some(p) = m.props(c.material) else { return out };
    let n = normal(m, x.floor() as i32, y.floor() as i32, d.0, d.1);
    let incidence = -(d.0 * n.0 + d.1 * n.1);
    let hard = c.kind == Kind::Ground && (p.impact_pa <= 0.0 || p.impact_pa >= HARD_PA && incidence < GLANCE_DEG.to_radians().sin());
    let (direction, next) = if hard {
        let dot = d.0 * n.0 + d.1 * n.1;
        if dot >= 0.0 {
            return out;
        }
        let tangent = (-n.1, n.0);
        let normal_impulse = -(1.0 + p.restitution) * mass * speed * dot;
        let cap = p.friction_mu * normal_impulse;
        let tangential_impulse = (-mass * (v[0] * tangent.0 + v[1] * tangent.1)).clamp(-cap, cap);
        let next_v =
            [v[0] + (normal_impulse * n.0 + tangential_impulse * tangent.0) / mass, v[1] + (normal_impulse * n.1 + tangential_impulse * tangent.1) / mass];
        let next = next_v[0].hypot(next_v[1]);
        (if next > 0.0 { (next_v[0] / next, next_v[1] / next) } else { (0.0, 0.0) }, next)
    } else {
        (d, poncelet_speed(speed, dl, mass, area, p.density_kg_m3, if c.kind == Kind::Liquid { 0.0 } else { p.impact_pa }, CD_SOLID))
    };
    let lost = 0.5 * mass * (speed * speed - next * next).max(0.0);
    out.spent_j = lost;
    if matches!(c.kind, Kind::Grains | Kind::Liquid) {
        let mut pushes = Pushes::new();
        share(
            m,
            if im.push_px == 0 { PUSH_MAX_PX } else { im.push_px.min(PUSH_MAX_PX) },
            &mut pushes,
            &mut out,
            Loss { at: (x, y), d, dp: mass * (speed - next), de: lost, radius: SHARE_RADIUS_PX, radial_share: RADIAL_SHARE_GRAINS, crown: 0.0, extrude: true },
        );
        hand_over(m, &pushes, &mut out, None);
    } else if !hard {
        hit(m, im, draws, &mut out.events, (x.floor() as i32, y.floor() as i32), lost, n, d);
    }
    out.end = [x, y, direction.0 * next, direction.1 * next];
    out
}
