//! The crater a round leaves in ground, as the plane's slice through the 3D cavity it makes (#166). The world is a
//! one-pixel slab of an extruded 3D world: a round's crater is a cone about the surface normal with a tunnel of its
//! calibre behind it, and the slab holds only the part of it with |z| < half a pixel. The cavity's volume is the energy
//! the round spent over the material's `impact_pa` (ADR 0064, an energy per volume); a cell breaks once the cavities cut
//! into it fill half of it, and anything less is carried as damage for the next round. What the cavity takes outside
//! the slab is matter of the slices the plane does not simulate: it is the mass budget of the drawn fragment spray.

use super::*;

/// Crater base radius over its depth: a front-face spall crater is about five times as wide as it is deep. Taste value
/// checked against Forrestal et al. 1994 (Int. J. Impact Eng. 15(4), the crater region of depth k d with k about 2):
/// the 5.56 round into concrete then gives a crater 1.5 cm deep, 2.6 calibres, and 7.4 cm across.
const CRATER_ASPECT: f32 = 2.5;
/// Widest crater radius drawn, px (18 cm): bounds the sampling box against a weak material taking a rifle's energy.
const CRATER_MAX_PX: f32 = 12.0;
/// Samples per pixel along each axis of the slab cube (x, y and z): 64 a pixel, a crater's overlap to 1/64.
const SAMPLES: i32 = 4;
/// A cell breaks once the craters cut into it fill this much of it, their damage summed: the cavity's slice rounded to
/// the nearest cell, so a cell more than half crater is shown as crater.
const BREAK_FILL: f32 = 0.5;

/// A run of ground the march went through without a break: where it entered, the normal and direction there, the
/// energy spent, the material struck first, and the tunnel's volume per pixel, m³.
pub(super) struct Bore {
    pub(super) entry: (f32, f32),
    pub(super) n: (f32, f32),
    pub(super) d: (f32, f32),
    pub(super) energy_j: f32,
    pub(super) pa: f32,
    pub(super) density: f32,
    pub(super) material: u16,
    pub(super) tunnel: Vec<((i32, i32), f32)>,
}

impl Bore {
    /// One half-pixel step of `dl` m of a round of `diameter_m` through pixel (x, y), spending `lost` J.
    pub(super) fn step(&mut self, (x, y): (i32, i32), lost: f32, dl: f32, diameter_m: f32) {
        self.energy_j += lost;
        let v = std::f32::consts::PI * 0.25 * diameter_m * diameter_m * dl;
        match self.tunnel.last_mut() {
            Some((at, m3)) if *at == (x, y) => *m3 += v,
            _ => self.tunnel.push(((x, y), v)),
        }
    }
}

/// The crater's sums, kg: the 3D cavity, the matter broken out of the plane, and the cavity's matter outside the slab.
#[derive(Clone, Copy, Debug, Default)]
pub struct Carved {
    pub cavity_kg: f32,
    pub slice_kg: f32,
    pub spray_kg: f32,
    pub depth_px: f32,
    pub radius_px: f32,
    /// Of the budgets for drawn fragments (this crater's `spray_kg`, a grain strike's matter outside the slab): what was
    /// drawn and what [`super::spray::FRAGS_MAX`] left undrawn, kg.
    pub drawn_kg: f32,
    pub undrawn_kg: f32,
}

/// Cuts `bore`'s crater into the plane: breaks the cells its slice fills half of, carries the rest as damage, and
/// returns the sums. Bounded: the box is at most `2 CRATER_MAX_PX + 3` px a side, `SAMPLES³` points a pixel.
pub(super) fn carve(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, events: &mut Vec<f32>, bore: &Bore) -> Carved {
    let s = m.pixel_m();
    let px3 = s * s * s;
    if bore.pa <= 0.0 || bore.energy_j <= 0.0 {
        return Carved::default();
    }
    let cavity_m3 = bore.energy_j / bore.pa;
    let tunnel_m3: f32 = bore.tunnel.iter().map(|t| t.1).sum();
    let cone_m3 = (cavity_m3 - tunnel_m3).max(0.0);
    // V = pi a² h / 3 with a = A h.
    let h = (3.0 * cone_m3 / (std::f32::consts::PI * CRATER_ASPECT * CRATER_ASPECT)).cbrt() / s;
    let a = (CRATER_ASPECT * h).min(CRATER_MAX_PX);
    let h = a / CRATER_ASPECT;
    // Each pixel's share of the cavity inside the slab, m³: the cone sampled, the tunnel's own volume where it passed.
    // Ordered, so that sums and the cells' order are the same every run (a seed fixes every event).
    let mut fill: std::collections::BTreeMap<(i32, i32), f32> = std::collections::BTreeMap::new();
    for &(at, v) in &bore.tunnel {
        *fill.entry(at).or_insert(0.0) += v;
    }
    let (ex, ey) = bore.entry;
    let (nx, ny) = bore.n;
    let r = a.ceil() as i32 + 1;
    let (cx, cy) = (ex.floor() as i32, ey.floor() as i32);
    let step = 1.0 / SAMPLES as f32;
    for j in -r..=r {
        for i in -r..=r {
            let (x, y) = (cx + i, cy + j);
            if cell(m, x, y).kind != Kind::Ground {
                continue;
            }
            let mut inside = 0;
            for sj in 0..SAMPLES {
                for si in 0..SAMPLES {
                    let (px, py) = (x as f32 + (si as f32 + 0.5) * step - ex, y as f32 + (sj as f32 + 0.5) * step - ey);
                    let t = -(px * nx + py * ny);
                    if t < 0.0 || t > h {
                        continue;
                    }
                    let edge = a * (1.0 - t / h);
                    let rho2 = px * px + py * py - t * t;
                    for sk in 0..SAMPLES {
                        let z = (sk as f32 + 0.5) * step - 0.5;
                        if rho2 + z * z <= edge * edge {
                            inside += 1;
                        }
                    }
                }
            }
            if inside > 0 {
                *fill.entry((x, y)).or_insert(0.0) += px3 * inside as f32 / (SAMPLES * SAMPLES * SAMPLES) as f32;
            }
        }
    }
    // The pixels the cavity cuts, the fragments' seeds, taken before any cell breaks.
    let seeds: Vec<(f32, f32)> = fill.keys().map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5)).collect();
    // By solver cell: this crater's energy in it against the cell's cost.
    let mut cells: Vec<((i32, i32), f32, f32)> = Vec::new();
    let mut in_slab_kg = 0.0f32;
    for (&(x, y), &v) in &fill {
        let c = cell(m, x, y);
        let Some(p) = m.props(c.material) else { continue };
        if c.kind != Kind::Ground || p.impact_pa <= 0.0 {
            continue;
        }
        let v = v.min(px3);
        in_slab_kg += v * p.density_kg_m3;
        let q = m.cell_of(x, y);
        match cells.iter_mut().find(|c| c.0 == q) {
            Some(c) => c.1 += v * p.impact_pa,
            None => cells.push((q, v * p.impact_pa, 0.0)),
        }
    }
    cells.sort_by_key(|c| c.0);
    let mut out = Carved { cavity_kg: cavity_m3 * bore.density, radius_px: a, depth_px: h, ..Carved::default() };
    for (q, energy, _) in cells {
        let (pixels, cost) = quad(m, q);
        let taken = im.damage.get(&q).copied().unwrap_or(0.0);
        if take(m, im, draws, events, q, &pixels, cost, energy, taken + energy >= BREAK_FILL * cost, bore.n, bore.d) {
            out.slice_kg += pixels.iter().filter_map(|p| m.props(p.2)).map(|p| p.density_kg_m3 * px3).sum::<f32>();
        }
    }
    out.spray_kg = (out.cavity_kg - in_slab_kg).max(0.0);
    let debris = spray::debris(Kind::Ground, bore.density, 0.0);
    let budget = spray::Budget {
        at: bore.entry,
        n: bore.n,
        d: bore.d,
        mass_kg: out.spray_kg,
        ke_j: debris.share * out.spray_kg / bore.density.max(1e-6) * bore.pa,
        density: bore.density,
        material: bore.material,
        debris,
        // Ground's debris is the strength regime's: no sqrt(g R) applies.
        froude_m_s: 0.0,
        seeds,
    };
    super::puff::fines(events, bore.entry, bore.n, out.cavity_kg, bore.density, debris.fines, (s, out.cavity_kg / bore.density * bore.pa));
    out.drawn_kg = spray::spray(events, draws, &budget);
    out.undrawn_kg = out.spray_kg - out.drawn_kg;
    out
}
