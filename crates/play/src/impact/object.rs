//! One resolved mask contact spends the same Poncelet loss and ground work as a round (ADR 0096).
use super::*;

pub struct ContactStrike {
    pub at_px: [f32; 2],
    pub v: [f32; 2],
    pub mass_kg: f32,
    pub area_m2: f32,
    pub distance_m: f32,
    pub diameter_m: f32,
    pub near_surface: bool,
}

pub fn object_strike(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, c: ContactStrike) -> Strike {
    let ContactStrike { at_px: [x, y], v, mass_kg: mass, area_m2: area, distance_m: dl, diameter_m, near_surface } = c;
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
    let liquid = (c.kind == Kind::Liquid).then(|| {
        liquid_exchange(LiquidContact {
            speed_m_s: speed,
            distance_m: dl,
            mass_kg: mass,
            diameter_m,
            area_m2: area,
            density_kg_m3: p.density_kg_m3,
            viscosity_pa_s: p.viscosity_pa_s,
            tumbling: false,
            near_surface,
        })
    });
    let (direction, next) = if let Some(exchange) = &liquid {
        (d, exchange.speed_m_s)
    } else if hard {
        let film = coating(m, [x, y], [n.0, n.1]);
        out.film_exhausted = u32::from(film.exhausted);
        let exchange = surface_exchange(SurfaceContact {
            v,
            normal: [n.0, n.1],
            mass_kg: mass,
            diameter_m,
            restitution: p.restitution,
            friction_mu: p.friction_mu,
            coating: film.coating,
        });
        out.capture = exchange.captured.then_some(SurfaceCapture { at_px: [x, y], normal: [n.0, n.1] });
        out.surface = true;
        let next_v = exchange.velocity_m_s;
        let next = next_v[0].hypot(next_v[1]);
        (if next > 0.0 { (next_v[0] / next, next_v[1] / next) } else { (0.0, 0.0) }, next)
    } else {
        (d, poncelet_speed(speed, dl, mass, area, p.density_kg_m3, p.impact_pa, CD_SOLID))
    };
    let lost = 0.5 * mass * (speed * speed - next * next).max(0.0);
    if liquid.is_some() {
        out.wet_j = lost;
        if near_surface {
            out.entry_wet_j = lost;
        }
    } else {
        out.spent_j = lost;
    }
    if matches!(c.kind, Kind::Grains | Kind::Liquid) {
        let mut pushes = Pushes::new();
        share(
            m,
            if im.push_px == 0 { PUSH_MAX_PX } else { im.push_px.min(PUSH_MAX_PX) },
            &mut pushes,
            &mut out,
            Loss {
                at: (x, y),
                d,
                dp: mass * (speed - next),
                de: lost,
                radius: if liquid.is_some() { SHARE_RADIUS_LIQUID_PX } else { SHARE_RADIUS_PX },
                radial_share: if liquid.is_some() { RADIAL_SHARE_LIQUID } else { RADIAL_SHARE_GRAINS },
                crown: liquid.as_ref().map_or(0.0, |e| e.crown_share),
                extrude: liquid.is_none(),
            },
        );
        hand_over(m, &pushes, &mut out, (liquid.is_some() && near_surface).then_some(((x, y), d)));
    } else if !hard {
        hit(m, im, draws, &mut out.events, (x.floor() as i32, y.floor() as i32), lost, n, d);
    }
    out.end = [x, y, direction.0 * next, direction.1 * next];
    out
}
