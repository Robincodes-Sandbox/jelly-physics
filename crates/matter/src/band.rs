//! The overhead band on the CPU (ADR 0078, jp-world's `Band`): matter above the top edge leaves the grid for the
//! substep and flies as `g2p.wgsl`'s `fly` does. Gravity, Newton drag through still air taken implicitly, and a sweep
//! in half-pixel steps against the world's pixels, the blocked component cancelled. Past the ceiling it stops, at
//! rest, for the sim's edge to take.

use jp_base::dmath::{floor_i32, sqrt};
use jp_materials::{MaterialId, Table};
use jp_world::{Band, Particles, World};

/// The move a substep may make before it counts as a blow-up, in cells, as `g2p.wgsl`'s WALK.
const WALK: f32 = 16.0;

/// Which particles are in the band, or None when none are.
pub fn mask(p: &Particles, band: &Band) -> Option<Vec<bool>> {
    if !p.y_m.iter().any(|&y| band.holds(y)) {
        return None;
    }
    Some(p.y_m.iter().map(|&y| band.holds(y)).collect())
}

/// One substep of flight. `air_kg_m3` the still air's density, `cd` the drag coefficient of a sphere a pixel across.
pub fn fly(p: &mut Particles, world: &World, table: &Table, band: &Band, (s, g, dt): (f32, f32, f32), (air_kg_m3, cd): (f32, f32)) {
    let h = 2.0 * s;
    let solid = |x: f32, y: f32| world.material_at(floor_i32(x / s), floor_i32(y / s)) != MaterialId::EMPTY;
    for k in 0..p.len() {
        (p.cux[k], p.cuy[k], p.cvx[k], p.cvy[k]) = (0.0, 0.0, 0.0, 0.0);
        p.still_ticks[k] = 0;
        if p.y_m[k] > band.ceiling_m {
            (p.vx_m_s[k], p.vy_m_s[k]) = (0.0, 0.0);
            continue;
        }
        let rho = table.get(MaterialId(p.material[k])).map_or(1000.0, |m| m.density_kg_m3).max(1e-3);
        let kd = 0.75 * cd * air_kg_m3 / (rho * s);
        let (mut vx, mut vy) = (p.vx_m_s[k], p.vy_m_s[k] - g * dt);
        let damp = 1.0 + kd * sqrt(vx * vx + vy * vy) * dt;
        (vx, vy) = (vx / damp, vy / damp);
        let (mut dx, mut dy) = (dt * vx, dt * vy);
        let far = dx.abs().max(dy.abs());
        if far.is_nan() || far > WALK * h {
            let f = if far > 0.0 { WALK * h / far } else { 0.0 };
            (dx, dy, vx, vy) = (dx * f, dy * f, 0.0, 0.0);
        }
        let steps = (2.0 * dx.abs().max(dy.abs()) / s) as u32 + 1;
        let (sx, sy) = (dx / steps as f32, dy / steps as f32);
        let (mut x, mut y) = (p.x_m[k], p.y_m[k]);
        for _ in 0..steps {
            let (x1, y1) = (x + sx, y + sy);
            if !solid(x1, y1) {
                (x, y) = (x1, y1);
            } else if !solid(x, y1) {
                (y, vx) = (y1, 0.0);
                break;
            } else if !solid(x1, y) {
                (x, vy) = (x1, 0.0);
                break;
            } else {
                (vx, vy) = (0.0, 0.0);
                break;
            }
        }
        (p.x_m[k], p.y_m[k], p.vx_m_s[k], p.vy_m_s[k]) = (x, y, vx, vy);
    }
}
