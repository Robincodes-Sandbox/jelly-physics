//! The muzzle blast: the propellant gas thrown out of the barrel, pushing and scorching the loose matter in front of it.

use super::*;
/// Gas momentum as a multiple of propellant mass times muzzle speed: the gas leaves faster than the bullet (Hornady and
/// the ballistics texts put the gas at about 1.5 times the muzzle speed; docs/plans/weapons.md section 1).
const GAS_FACTOR: f32 = 1.5;
/// How far the muzzle gas of a rifle's charge (`puff::CLOUD_PROPELLANT_KG`) blasts loose matter, m, and the half angle
/// of its cone, rad, from a base this many pixels wide. The reach goes as the cube root of the charge, the gas's
/// volume, as the smoke's cloud does: the same in pixels for a row Froude-scaled to the world.
const BLAST_REACH_M: f32 = 0.3;
const BLAST_CONE_RAD: f32 = 0.45;
const BLAST_BASE_PX: f32 = 2.0;
/// Pixels of loose matter behind the first the gas blows out, so a deep pile is not hollowed.
const BLAST_DEPTH_PX: f32 = 6.0;
/// Weight of the back-along-the-barrel throw against the sideways one: the gas finds its way out of the hole.
const BLAST_BACK: f32 = 0.6;
const BLAST_SIDE: f32 = 0.8;
/// Scorch of a powder burn: from `BURN_MIN` at the cone's end up by `BURN_SPAN` at the muzzle.
const BURN_MIN: f32 = 4.0;
const BURN_SPAN: f32 = 10.0;
/// Slowest throw worth making, m/s.
const BLAST_V_MIN_M_S: f32 = 0.5;

/// The propellant gas of one shot from the muzzle (x, y) along `aim` (rad from +x, y up): loose matter in a cone
/// within [`BLAST_REACH_M`] ahead, deeper than the first surface by at most [`BLAST_DEPTH_PX`], is thrown back and
/// out. The gas momentum `GAS_FACTOR propellant speed` is shared among the cells by (1 - d/reach)^2, so a muzzle
/// pressed into the pile digs the biggest hole and one a metre off touches nothing.
pub fn muzzle_blast(m: &mut impl Matter, draws: &mut Draws, (x, y): (f32, f32), aim: f32, propellant_kg: f32, speed: f32) -> Strike {
    let mut out = Strike::default();
    let s = m.pixel_m();
    let reach = BLAST_REACH_M * (propellant_kg.max(0.0) / super::puff::CLOUD_PROPELLANT_KG).cbrt() / s;
    let (ax, ay) = (aim.cos(), aim.sin());
    let momentum = GAS_FACTOR * propellant_kg * speed;
    if !(momentum.is_finite() && momentum > 0.0) {
        return out;
    }
    // The first loose cell along the barrel's line, within reach, and the cone's base is there.
    let mut first = None;
    let mut d = 0.0f32;
    while d <= reach {
        let c = cell(m, (x + ax * d).floor() as i32, (y + ay * d).floor() as i32);
        if c.kind == Kind::Ground {
            break;
        }
        if c.kind == Kind::Grains {
            first = Some(d);
            break;
        }
        d += 0.5;
    }
    let Some(d0) = first else { return out };
    let ri = reach.ceil() as i32;
    let mut cells: Vec<(i32, i32, f32, f32, f32)> = Vec::new();
    for j in -ri..=ri {
        for i in -ri..=ri {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let (rx, ry) = (cx as f32 + 0.5 - x, cy as f32 + 0.5 - y);
            let along = rx * ax + ry * ay;
            let perp = rx * -ay + ry * ax;
            let dist = rx.hypot(ry);
            if along < 0.0 || dist > reach || along > d0 + BLAST_DEPTH_PX || perp.abs() > BLAST_BASE_PX + BLAST_CONE_RAD.tan() * along {
                continue;
            }
            let c = cell(m, cx, cy);
            if c.kind == Kind::Grains && m.props(c.material).is_some_and(|p| p.impact_pa > 0.0) {
                cells.push((cx, cy, dist, perp, along));
            }
        }
    }
    cells.sort_by(|a, b| a.2.total_cmp(&b.2));
    cells.truncate(CRATER_MAX_CELLS);
    let weights: Vec<f32> = cells.iter().map(|c| (1.0 - c.2 / reach).max(0.0).powi(2)).collect();
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return out;
    }
    let dust_every = (cells.len() / DUST_MAX).max(1);
    for (k, (&(cx, cy, _, perp, _), w)) in cells.iter().zip(&weights).enumerate() {
        if !m.room() {
            break;
        }
        let c = cell(m, cx, cy);
        let Some(p) = m.props(c.material) else { continue };
        let mass = (p.density_kg_m3 * s * s * s).max(1e-6);
        let v = (momentum * w / total / mass).min(EJECT_MAX_M_S);
        if v < BLAST_V_MIN_M_S {
            continue;
        }
        let side = if perp.abs() > 1e-3 {
            perp.signum()
        } else if draws.unit() < 0.5 {
            -1.0
        } else {
            1.0
        };
        let (ux, uy) = (-ay * side * BLAST_SIDE - ax * BLAST_BACK, ax * side * BLAST_SIDE - ay * BLAST_BACK);
        let e = ux.hypot(uy).max(1e-6);
        let jitter = 0.7 + 0.6 * draws.unit();
        let vel = clamp_speed([ux / e * v * jitter, uy / e * v * jitter]);
        if m.kick_scorched(cx, cy, vel, SCORCH_TRACK) {
            m.vacate(cx, cy);
            out.pushed += 1;
            out.push_vmax = out.push_vmax.max(vel[0].hypot(vel[1]));
            if k % dust_every == 0 && out.dust() < DUST_MAX {
                out.events.extend_from_slice(&[DUST, cx as f32 + 0.5, cy as f32 + 0.5, vel[0], vel[1], f32::from(c.material)]);
            }
        }
    }
    // Powder burns on what the gas touched and left standing, darker nearer the muzzle.
    let mut burnt = 0;
    for j in -ri..=ri {
        for i in -ri..=ri {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let (rx, ry) = (cx as f32 + 0.5 - x, cy as f32 + 0.5 - y);
            let (along, perp, dist) = (rx * ax + ry * ay, rx * -ay + ry * ax, rx.hypot(ry));
            if along < 0.0 || dist > reach || along > d0 + 2.0 || perp.abs() > BLAST_BASE_PX + BLAST_CONE_RAD.tan() * along || burnt >= RIM_MAX {
                continue;
            }
            if !matches!(cell(m, cx, cy).kind, Kind::Grains | Kind::Ground) || !m.room() {
                continue;
            }
            let level = (BURN_MIN + BURN_SPAN * (1.0 - dist / reach)) as u8;
            if m.scorch(cx, cy, level) {
                burnt += 1;
            }
        }
    }
    out
}
