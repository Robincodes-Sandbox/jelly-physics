//! Shared entrained-air trails (#175). Every mover supplies a swept path; the same
//! bounded sampler clips it to liquid, then native fixed ticks carry bubbles to the
//! actual free surface. Air is an external reservoir; no liquid mass is converted.
use crate::{Kind, Matter, cell};

/// GAME CHOICES: wake markers spaced 3.75 cm; entrained bubbles 0.2–1 mm,
/// one tenth of the mover diameter. The renderer gives subpixel bubbles a 1 px marker.
const SPACING_M: f32 = 0.0375;
const DIAMETER_SHARE: f32 = 0.1;
const DIAMETER_M: (f32, f32) = (0.0002, 0.001);
/// Queue and swept-path budgets. Refusals are reported, never silently dropped.
const MAX_BUBBLES: usize = 2048;
const PATH_SAMPLES: usize = 4096;
/// Surface ring duration, s, a presentation choice.
const POP_S: f32 = 0.06;
/// Air at 20 C, kg/m3 (ISA); Schiller–Naumann spherical drag, 1933,
/// with Cd >= 0.44 for Re > 1000 (needed in low-viscosity cryogens).
const AIR_KG_M3: f32 = 1.204;

#[derive(Clone, Debug)]
pub struct Bubble {
    pub x: f32,
    pub y: f32,
    pub diameter_m: f32,
    pub rise_m_s: f32,
    pub material: u16,
    /// Negative while submerged; nonnegative after bursting at a free surface.
    pub pop_s: f32,
}

#[derive(Default)]
pub struct Bubbles {
    pub rows: Vec<Bubble>,
    pub emitted: u64,
    pub refused: u64,
}

/// Terminal rise of a contaminated spherical bubble, by buoyancy = drag. Stokes
/// is the upper bound; 48 bisections also cover viscous liquids without a time step
/// dependent relaxation. 1 mm maximum keeps the model in its spherical regime.
pub fn rise_speed(diameter_m: f32, density_kg_m3: f32, viscosity_pa_s: f32, gravity_m_s2: f32) -> f32 {
    if diameter_m <= 0.0 || viscosity_pa_s <= 0.0 || density_kg_m3 <= AIR_KG_M3 {
        return 0.0;
    }
    let stokes = (density_kg_m3 - AIR_KG_M3) * gravity_m_s2 * diameter_m * diameter_m / (18.0 * viscosity_pa_s);
    let (mut lo, mut hi) = (0.0, stokes);
    for _ in 0..48 {
        let v = 0.5 * (lo + hi);
        let re = density_kg_m3 * v * diameter_m / viscosity_pa_s;
        let required = (v * (1.0 + 0.15 * re.powf(0.687))).max(0.44 * density_kg_m3 * diameter_m * v * v / (24.0 * viscosity_pa_s));
        if required > stokes {
            hi = v;
        } else {
            lo = v;
        }
    }
    0.5 * (lo + hi)
}

impl Bubbles {
    /// World pixels, y up. Samples every half pixel before spacing the markers so
    /// even a fast slowed round cannot bridge a solid or a narrow liquid layer.
    pub fn trail(&mut self, m: &impl Matter, from: [f32; 2], to: [f32; 2], diameter_m: f32) {
        let len = (to[0] - from[0]).hypot(to[1] - from[1]);
        if !len.is_finite() || len <= 0.0 || !diameter_m.is_finite() {
            return;
        }
        let wanted = (len * 2.0).ceil() as usize;
        let n = wanted.min(PATH_SAMPLES);
        if wanted > n {
            self.refused += 1;
        }
        let spacing_px = SPACING_M / m.pixel_m();
        // World-anchored spacing survives splitting a path across ticks. Tiny
        // fragment steps must not restart the spacing and emit 60 bubbles/s.
        let axis = usize::from((to[1] - from[1]).abs() > (to[0] - from[0]).abs());
        let mut previous_bin = (from[axis] / spacing_px).floor() as i32;
        for k in 0..n {
            let along = ((k as f32 + 1.0) * 0.5).min(len);
            let u = (along / len).min(1.0);
            let (x, y) = (from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * u);
            let coordinate = if axis == 0 { x } else { y };
            let bin = (coordinate / spacing_px).floor() as i32;
            if bin == previous_bin {
                continue;
            }
            previous_bin = bin;
            let c = cell(m, x.floor() as i32, y.floor() as i32);
            if c.kind != Kind::Liquid {
                continue;
            }
            if self.rows.len() == MAX_BUBBLES {
                self.refused += 1;
                continue;
            }
            let p = m.props(c.material).expect("liquid has a material row");
            let d = (diameter_m * DIAMETER_SHARE).clamp(DIAMETER_M.0, DIAMETER_M.1);
            self.rows.push(Bubble {
                x,
                y,
                diameter_m: d,
                rise_m_s: rise_speed(d, p.density_kg_m3, p.viscosity_pa_s, m.gravity_m_s2()),
                material: c.material,
                pop_s: -1.0,
            });
            self.emitted += 1;
        }
    }

    pub fn step(&mut self, m: &impl Matter, dt_s: f32) {
        for b in &mut self.rows {
            if b.pop_s >= 0.0 {
                b.pop_s += dt_s;
                continue;
            }
            // A bounded half-pixel march also stops at a ceiling. Gas bursts only
            // into empty air, never at an estimated entry height or inside a wall.
            let dy = b.rise_m_s * dt_s / m.pixel_m();
            let n = (dy * 2.0).ceil().max(1.0) as usize;
            for _ in 0..n.min(PATH_SAMPLES) {
                let ny = b.y + dy / n as f32;
                match cell(m, b.x.floor() as i32, ny.floor() as i32).kind {
                    Kind::Empty => {
                        b.y = ny;
                        b.pop_s = 0.0;
                        break;
                    }
                    Kind::Liquid => b.y = ny,
                    _ => break,
                }
            }
        }
        self.rows.retain(|b| b.pop_s < POP_S);
    }
}

#[cfg(test)]
#[path = "bubbles_tests.rs"]
mod tests;
