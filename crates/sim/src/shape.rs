//! Shapes drawn as one (pixel-game-4#245, ADR 0106): a mask of pixels, its distance to the edge, and the particles a
//! grain or liquid of it spawns, compacted and warmed along a centre-to-edge gradient. Pure: the CPU command, the
//! live GPU view and the harness all plan through here, so what each spawns is the same.
//!
//! Compacted means more particles to a pixel, not heavier ones. Each particle keeps its row's mass and claims
//! `s^3 exp(dilation)` (ADR 0102), with `dilation = ln(rho_row / rho)`: the state a grain the law had compacted to
//! `rho` would hold. So the law, the porosity and the occupancy read it as packed, where a heavier particle at
//! dilation 0 would read as loose and be squeezed again. Counts are diffused along the rows so the shape's mass is the
//! density integral to within half a particle.

use jp_materials::{Family, Material, MaterialId};
use jp_world::{FLAG_ANCHORED, FLAG_HELD, Pixel};
use std::collections::HashMap;

/// Pixels inside a shape, by pixel centre, over the box `x0, y0` (lower left) by `w` by `h`. Rows run up the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub inside: Vec<bool>,
}

impl Mask {
    /// The pixels whose centres lie within `r` pixels of `(cx, cy)`, in world pixels.
    pub fn circle(cx: f32, cy: f32, r: f32) -> Mask {
        let (x0, y0) = ((cx - r).floor() as i32, (cy - r).floor() as i32);
        let (x1, y1) = ((cx + r).ceil() as i32, (cy + r).ceil() as i32);
        Mask::from_fn(x0, y0, x1 - x0, y1 - y0, |x, y| {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            dx * dx + dy * dy <= r * r
        })
    }

    /// The pixels whose centres lie inside the closed polygon `points` (world pixels), by the even-odd rule.
    pub fn polygon(points: &[[f32; 2]]) -> Mask {
        if points.len() < 3 {
            return Mask { x0: 0, y0: 0, w: 0, h: 0, inside: Vec::new() };
        }
        let lo = |i: usize| points.iter().map(|p| p[i]).fold(f32::INFINITY, f32::min).floor() as i32;
        let hi = |i: usize| points.iter().map(|p| p[i]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
        let (x0, y0) = (lo(0), lo(1));
        Mask::from_fn(x0, y0, hi(0) - x0, hi(1) - y0, |x, y| {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let ([xi, yi], [xj, yj]) = (points[i], points[j]);
                if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            inside
        })
    }

    /// A mask from one byte a pixel, rows from `y0` up; non-zero is inside.
    pub fn from_bytes(x0: i32, y0: i32, w: i32, h: i32, bytes: &[u8]) -> Mask {
        let n = (w.max(0) * h.max(0)) as usize;
        let inside = (0..n).map(|i| bytes.get(i).is_some_and(|&b| b != 0)).collect();
        Mask { x0, y0, w: w.max(0), h: h.max(0), inside }
    }

    fn from_fn(x0: i32, y0: i32, w: i32, h: i32, f: impl Fn(i32, i32) -> bool) -> Mask {
        let (w, h) = (w.max(0), h.max(0));
        let inside = (0..h).flat_map(|j| (0..w).map(move |i| (i, j))).map(|(i, j)| f(x0 + i, y0 + j)).collect();
        Mask { x0, y0, w, h, inside }
    }

    pub fn count(&self) -> usize {
        self.inside.iter().filter(|&&b| b).count()
    }

    /// Whether world pixel `(x, y)` is inside.
    pub fn at(&self, x: i32, y: i32) -> bool {
        let (i, j) = (x - self.x0, y - self.y0);
        i >= 0 && j >= 0 && i < self.w && j < self.h && self.inside[(j * self.w + i) as usize]
    }

    /// The world pixels inside, row by row from the bottom.
    pub fn pixels(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..self.h)
            .flat_map(move |j| (0..self.w).map(move |i| (i, j)))
            .filter(|&(i, j)| self.inside[(j * self.w + i) as usize])
            .map(|(i, j)| (self.x0 + i, self.y0 + j))
    }
}

/// Euclidean distance from each pixel centre inside to the nearest pixel centre outside, in pixels (an edge pixel 1);
/// 0 outside. Exact: Felzenszwalb and Huttenlocher's two passes of the lower envelope of parabolas.
pub fn distance(m: &Mask) -> Vec<f32> {
    // One pixel of outside round the box, so every inside pixel has an outside centre within it.
    let (w, h) = ((m.w + 2) as usize, (m.h + 2) as usize);
    let big = 1e20f32;
    let mut f = vec![big; w * h];
    for j in 0..h {
        for i in 0..w {
            let inside = i > 0 && j > 0 && i <= m.w as usize && j <= m.h as usize && m.inside[(j - 1) * m.w as usize + i - 1];
            if !inside {
                f[j * w + i] = 0.0;
            }
        }
    }
    // Down each column, the squared distance to the nearest outside centre in it: two scans. The padding puts one
    // in every column, so every value is finite before the rows' pass.
    for i in 0..w {
        let mut last = f32::NEG_INFINITY;
        for j in 0..h {
            if f[j * w + i] == 0.0 {
                last = j as f32;
            }
            f[j * w + i] = j as f32 - last;
        }
        let mut next = f32::INFINITY;
        for j in (0..h).rev() {
            if f[j * w + i] == 0.0 {
                next = j as f32;
            }
            let d = f[j * w + i].min(next - j as f32);
            f[j * w + i] = d * d;
        }
    }
    for j in 0..h {
        let d = envelope(&f[j * w..(j + 1) * w]);
        f[j * w..(j + 1) * w].copy_from_slice(&d);
    }
    let mut out = vec![0.0; m.inside.len()];
    for j in 0..m.h as usize {
        for i in 0..m.w as usize {
            if m.inside[j * m.w as usize + i] {
                out[j * m.w as usize + i] = f[(j + 1) * w + i + 1].sqrt();
            }
        }
    }
    out
}

/// The squared distance transform of one line of finite squared distances `f`: the lower envelope of the parabolas
/// `(q - p)^2 + f[p]`.
fn envelope(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k = 0usize;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    let at = |q: usize| f[q] + (q * q) as f32;
    for q in 1..n {
        let mut s = (at(q) - at(v[k])) / (2.0 * (q - v[k]) as f32);
        while s <= z[k] {
            k -= 1;
            s = (at(q) - at(v[k])) / (2.0 * (q - v[k]) as f32);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    k = 0;
    (0..n)
        .map(|q| {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let dq = q as f32 - v[k] as f32;
            dq * dq + f[v[k]]
        })
        .collect()
}

/// How far into a shape each pixel is: 0 on the edge, 1 at the distance transform's peak.
#[derive(Clone, Debug)]
pub struct Depth {
    pub u: Vec<f32>,
    /// The peak distance, px, and the pixel it is at (the first in row order): the shape's centre.
    pub max_px: f32,
    pub centre: (i32, i32),
}

pub fn depth(m: &Mask) -> Depth {
    let d = distance(m);
    let (mut best, mut at) = (0.0f32, 0usize);
    for (k, &v) in d.iter().enumerate() {
        if v > best {
            (best, at) = (v, k);
        }
    }
    let centre = (m.x0 + (at as i32 % m.w.max(1)), m.y0 + (at as i32 / m.w.max(1)));
    // The edge pixels are 1 from outside; a shape one pixel thick is all edge.
    let u = d.iter().map(|&v| if best > 1.0 && v > 0.0 { ((v - 1.0) / (best - 1.0)).clamp(0.0, 1.0) } else { 0.0 }).collect();
    Depth { u, max_px: best, centre }
}

/// How a value goes from edge to centre. Linear in the distance to the edge; room for a curve.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Falloff {
    #[default]
    Linear,
}

/// A value at the shape's centre and at its edge; either may be the larger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub centre: f32,
    pub edge: f32,
    pub falloff: Falloff,
}

impl Gradient {
    pub fn flat(v: f32) -> Gradient {
        Gradient { centre: v, edge: v, falloff: Falloff::Linear }
    }

    pub fn new(centre: f32, edge: f32) -> Gradient {
        Gradient { centre, edge, falloff: Falloff::Linear }
    }

    /// The value at depth `u` (0 edge, 1 centre).
    pub fn at(&self, u: f32) -> f32 {
        match self.falloff {
            Falloff::Linear => self.edge + (self.centre - self.edge) * u,
        }
    }
}

/// What to make of a shape: how packed, as a share 0 (loose) to 1 (the row's densest) of its range, and how warm, C
/// (None: the row's own, or the heat tool's spawn temperature).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub compact: Gradient,
    pub temp_c: Option<Gradient>,
}

impl Default for Spec {
    fn default() -> Spec {
        Spec { compact: Gradient::flat(0.0), temp_c: None }
    }
}

/// Whether the row compacts (ADR 0102): a grain with a compression index and a densest packing over its own.
pub fn compacts(m: &Material) -> bool {
    m.family == Family::Granular && m.compression_index > 0.0 && m.dense_density_kg_m3 > m.density_kg_m3
}

/// Why the compactness control is off for the row, or None where it works.
pub fn no_compaction_because(m: &Material) -> Option<String> {
    match m.family {
        _ if compacts(m) => None,
        Family::Solid => Some(format!("{} is a solid: it is laid at its own density", m.name)),
        Family::Liquid => Some(format!("{} is a liquid: it does not pack", m.name)),
        _ => Some(format!("{} has no compression index in materials.toml (ADR 0102): it does not pack", m.name)),
    }
}

/// The shape panel's facts about the row, as JSON for both bindings: its family, whether it packs and between which
/// densities kg/m3 (loose, dense), why not where it does not, whether it hangs and why not, and what dropping it makes.
/// A solid keeps its current behaviour (pixel-game-4#52 not reopened): held it is fixed ground, dropped one body.
pub fn panel(m: &Material) -> String {
    let text = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let (family, hang_why, drop) = match m.family {
        Family::Granular => ("granular", "null".to_string(), "grains at rest that fall"),
        Family::Solid => ("solid", "null".to_string(), "one rigid body, as the body tool draws it"),
        Family::Liquid => ("liquid", text(&format!("{} is a liquid: nothing holds it up", m.name)), "liquid at rest that falls"),
    };
    let packs = compacts(m);
    let why = no_compaction_because(m).map_or("null".to_string(), |s| text(&s));
    format!(
        "{{\"family\":\"{family}\",\"packs\":{packs},\"rho\":{:.2},\"dense\":{:.2},\"why\":{why},\"hangs\":{},\"hang_why\":{hang_why},\"drop\":{}}}",
        m.density_kg_m3,
        if packs { m.dense_density_kg_m3 } else { m.density_kg_m3 },
        m.family != Family::Liquid,
        text(drop),
    )
}

/// The row's density at share `f` of its range, kg/m3: loose `density_kg_m3` to `dense_density_kg_m3`.
pub fn density_at(m: &Material, f: f32) -> f32 {
    if !compacts(m) {
        return m.density_kg_m3;
    }
    m.density_kg_m3 + f.clamp(0.0, 1.0) * (m.dense_density_kg_m3 - m.density_kg_m3)
}

/// The enthalpy, J/kg from 20 C, a particle of `m` spawned at `t_c` takes: pour.wgsl's `spawn_h`, so the CPU's and
/// the GPU's spawns agree. Not clamped to the row's form: the heat tick changes the form of what lands past it.
pub fn enthalpy_at(m: &Material, t_c: f32) -> f32 {
    let p = &m.phase;
    if t_c == p.melt_c {
        return 0.5 * (p.h_lo + p.h_hi);
    }
    let mut u = t_c;
    if let Some(b) = m.boil_c
        && m.vapour_latent_j_kg > 0.0
        && t_c > b
    {
        u = t_c + m.vapour_latent_j_kg / m.specific_heat_j_kg_k;
    }
    (if u < p.melt_c { p.h_lo } else { p.h_hi }) + (u - p.melt_c) * m.specific_heat_j_kg_k
}

/// One particle to spawn: centre in metres, its dilation, and its temperature (None: the row's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub x_m: f32,
    pub y_m: f32,
    pub dilation: f32,
    pub temp_c: Option<f32>,
}

/// What a shape spawns.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub grains: Vec<Grain>,
    /// Per mask pixel (the mask's order), how many particles it spawns.
    pub per_px: Vec<u8>,
    /// The particles' mass, and the density integral it stands for, kg.
    pub mass_kg: f64,
    pub target_kg: f64,
    /// The densities and temperatures at the centre and edge, as clamped.
    pub rho_centre: f32,
    pub rho_edge: f32,
    pub temp_centre_c: Option<f32>,
    pub temp_edge_c: Option<f32>,
}

/// The particles a liquid or grain shape spawns at pixel size `s_m`, its temperatures held to `range_c`.
pub fn plan(m: &Material, mask: &Mask, spec: &Spec, s_m: f32, range_c: (f32, f32)) -> Plan {
    let dep = depth(mask);
    let rho_row = m.density_kg_m3;
    let unit_kg = f64::from(m.pixel_mass_kg(s_m));
    let s3 = f64::from(s_m).powi(3);
    let clamp_t = |t: f32| t.clamp(range_c.0, range_c.1);
    let mut out = Plan {
        per_px: vec![0; mask.inside.len()],
        rho_centre: density_at(m, spec.compact.centre),
        rho_edge: density_at(m, spec.compact.edge),
        temp_centre_c: spec.temp_c.map(|g| clamp_t(g.centre)),
        temp_edge_c: spec.temp_c.map(|g| clamp_t(g.edge)),
        ..Plan::default()
    };
    let (w, h) = (mask.w, mask.h);
    // Error diffusion along the rows, each row back the other way, so the count is the integral to half a particle.
    let mut owed = 0.5f64;
    for j in 0..h {
        let xs: Vec<i32> = if j % 2 == 0 { (0..w).collect() } else { (0..w).rev().collect() };
        for i in xs {
            let k = (j * w + i) as usize;
            if !mask.inside[k] {
                continue;
            }
            let u = dep.u[k];
            let rho = density_at(m, spec.compact.at(u));
            let dilation = if compacts(m) { (rho_row / rho).ln().max((rho_row / m.dense_density_kg_m3).ln()).min(0.0) } else { 0.0 };
            let temp_c = spec.temp_c.map(|g| clamp_t(g.at(u)));
            out.target_kg += f64::from(rho) * s3;
            owed += f64::from(rho / rho_row);
            let n = (owed.floor() as i64).clamp(0, 16) as u8;
            owed -= f64::from(n);
            out.per_px[k] = n;
            let (x, y) = (mask.x0 + i, mask.y0 + j);
            for (fx, fy) in spots(n, x, y) {
                out.grains.push(Grain { x_m: (x as f32 + fx) * s_m, y_m: (y as f32 + fy) * s_m, dilation, temp_c });
            }
        }
    }
    out.mass_kg = out.grains.len() as f64 * unit_kg;
    out
}

/// Where in pixel `(x, y)` its `n` particles sit, as shares of the pixel: one at the centre, as the pen places; more
/// spread over a grid as fine as needed, the cells taken in an order that turns from pixel to pixel.
pub fn spots(n: u8, x: i32, y: i32) -> Vec<(f32, f32)> {
    if n <= 1 {
        return if n == 1 { vec![(0.5, 0.5)] } else { Vec::new() };
    }
    let g = (f32::from(n).sqrt().ceil() as usize).max(2);
    let cells = g * g;
    let turn = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u32 as usize % cells;
    // A stride coprime to the cell count spreads the first n taken.
    let stride = (1..cells).rev().find(|s| gcd(*s, cells) == 1 && *s * 2 > cells).unwrap_or(1);
    (0..n as usize)
        .map(|k| {
            let c = (turn + k * stride) % cells;
            (((c % g) as f32 + 0.5) / g as f32, ((c / g) as f32 + 0.5) / g as f32)
        })
        .collect()
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Which pixels of a hung shape are its roots: the lowest pixel of each run up a column. A grain holds only on what is
/// under it (pixel-game-4#224), so a hung grain shape sits on its own underside, and what a cut leaves with nothing
/// under it falls.
pub fn roots(mask: &Mask) -> Vec<bool> {
    let w = mask.w as usize;
    (0..mask.inside.len()).map(|k| mask.inside[k] && (k < w || !mask.inside[k - w])).collect()
}

/// What a hung shape's pixel releases when it falls: its particles' count, dilation and temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Payload {
    pub n: u8,
    pub dilation: f32,
    pub temp_c: Option<f32>,
}

/// Every hung shape's pixels, by world pixel. A pixel with none falls as one particle of its row at rest.
#[derive(Clone, Debug, Default)]
pub struct Hung {
    px: HashMap<(i32, i32), Payload>,
}

impl Hung {
    pub fn get(&self, x: i32, y: i32) -> Option<Payload> {
        self.px.get(&(x, y)).copied()
    }

    pub fn take(&mut self, x: i32, y: i32) -> Option<Payload> {
        self.px.remove(&(x, y))
    }

    /// Forgets the pixels in the box: erased, they release nothing.
    pub fn clear(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if !self.px.is_empty() {
            self.px.retain(|&(x, y), _| x < x0 || x >= x1 || y < y0 || y >= y1);
        }
    }

    pub fn len(&self) -> usize {
        self.px.len()
    }

    pub fn is_empty(&self) -> bool {
        self.px.is_empty()
    }

    /// The particles and mass, kg at `unit_kg` a particle, still hung.
    pub fn held(&self, unit_kg: f64) -> (u64, f64) {
        let n: u64 = self.px.values().map(|p| u64::from(p.n)).sum();
        (n, n as f64 * unit_kg)
    }
}

/// The mask less the pixels the world already fills: a shape fills only open pixels.
pub fn open(world: &jp_world::World, mask: &Mask) -> Mask {
    let mut m = mask.clone();
    for j in 0..m.h {
        for i in 0..m.w {
            let k = (j * m.w + i) as usize;
            m.inside[k] &= world.pixel(m.x0 + i, m.y0 + j).material.0 == 0;
        }
    }
    m
}

impl crate::Sim {
    /// Hangs a grain shape (ADR 0106): its open pixels laid as held ground of its own row, each column's
    /// lowest pixel a root, and what each pixel will release when it falls recorded in `hung`. The plan it holds.
    pub fn hang(&mut self, material: MaterialId, mask: &Mask, spec: &Spec) -> Option<Plan> {
        let row = self.table.get(material)?.clone();
        // Only a grain holds: a liquid has no strength to hang by, and a solid is fixed ground already.
        if row.family != Family::Granular {
            return None;
        }
        let mask = open(&self.world, mask);
        let range = (self.settings.heat.tool_min_c, self.settings.heat.tool_max_c);
        let plan = plan(&row, &mask, spec, self.settings.pixel_size_m, range);
        let root = roots(&mask);
        let mut g = 0usize;
        // The plan's grains run in its serpentine order; walk the same order to give each pixel its first grain.
        for j in 0..mask.h {
            let xs: Vec<i32> = if j % 2 == 0 { (0..mask.w).collect() } else { (0..mask.w).rev().collect() };
            for i in xs {
                let k = (j * mask.w + i) as usize;
                if !mask.inside[k] {
                    continue;
                }
                let n = plan.per_px[k];
                let first = plan.grains.get(g).copied();
                g += usize::from(n);
                let (x, y) = (mask.x0 + i, mask.y0 + j);
                let temp_c = first.and_then(|q| q.temp_c);
                let enthalpy_j_kg = temp_c.map_or(row.spawn_enthalpy_j_kg(), |t| enthalpy_at(&row, t));
                let seed = jp_base::rng::random_u64(self.seed, self.tick, ((x as u32 as u64) << 32) | y as u32 as u64, 2) as u8;
                let flags = if root[k] { FLAG_ANCHORED } else { FLAG_ANCHORED | FLAG_HELD };
                self.world.set_pixel(x, y, Pixel { material, seed, enthalpy_j_kg, flags, ..Default::default() });
                let dilation = first.map_or(0.0, |q| q.dilation);
                self.hung.px.insert((x, y), Payload { n, dilation, temp_c });
            }
        }
        self.band = None;
        Some(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_of_a_square_is_to_its_nearest_side() {
        let m = Mask::from_fn(0, 0, 7, 7, |_, _| true);
        let d = distance(&m);
        assert_eq!(d[0], 1.0);
        assert_eq!(d[3 * 7 + 3], 4.0);
        assert_eq!(d[7 + 3], 2.0);
        let dep = depth(&m);
        assert_eq!(dep.centre, (3, 3));
        assert_eq!(dep.u[3 * 7 + 3], 1.0);
        assert_eq!(dep.u[0], 0.0);
    }

    #[test]
    fn the_centre_is_the_distance_peak_not_the_box_centre() {
        // An L: the box centre is outside it.
        let m = Mask::from_fn(0, 0, 30, 30, |x, y| x < 12 || y < 12);
        let dep = depth(&m);
        assert!(m.at(dep.centre.0, dep.centre.1));
        assert!(!m.at(15, 15));
    }

    #[test]
    fn a_circle_is_round() {
        let m = Mask::circle(10.0, 10.0, 5.0);
        let a = m.count() as f32;
        assert!((a - core::f32::consts::PI * 25.0).abs() < 6.0, "{a}");
        let p = Mask::polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [0.0, 4.0]]);
        assert_eq!(p.count(), 40);
    }

    #[test]
    fn spots_are_distinct_and_inside() {
        for n in 1..=9u8 {
            let s = spots(n, 3, -7);
            assert_eq!(s.len(), n as usize);
            for (i, a) in s.iter().enumerate() {
                assert!(a.0 > 0.0 && a.0 < 1.0 && a.1 > 0.0 && a.1 < 1.0);
                assert!(s[..i].iter().all(|b| b != a));
            }
        }
    }

    #[test]
    fn roots_are_the_undersides() {
        let m = Mask::from_fn(0, 0, 3, 4, |x, y| !(x == 1 && y == 1));
        let r = roots(&m);
        assert!(r[0] && r[1] && r[2]);
        assert!(r[2 * 3 + 1] && !r[2 * 3] && !r[3 + 1]);
    }

    /// The gradient slab of shapes/gradient-snow straight from the plan, before any tick: each band's density is the
    /// linear profile's mean over its rows to within one particle a row of the band.
    #[test]
    fn a_gradient_plan_lays_the_profile() {
        let table = jp_materials::Table::builtin().unwrap();
        let snow = table.get(table.id("snow").unwrap()).unwrap();
        let s = 0.015_f32;
        let mask = Mask::from_fn(0, 0, 160, 40, |_, _| true);
        let spec = Spec { compact: Gradient::new(1.0, 0.0), temp_c: None };
        let p = plan(snow, &mask, &spec, s, (-50.0, 3000.0));
        let unit = f64::from(snow.pixel_mass_kg(s));
        let (lo, hi) = (f64::from(snow.density_kg_m3), f64::from(snow.dense_density_kg_m3));
        for (y0, y1) in [(0, 4), (8, 12), (16, 24), (28, 32), (36, 40)] {
            let n = p.grains.iter().filter(|g| (40.0..120.0).contains(&(g.x_m / s)) && (y0 as f32..y1 as f32).contains(&(g.y_m / s))).count();
            let px = f64::from(80 * (y1 - y0));
            let got = n as f64 * unit / (px * f64::from(s).powi(3));
            let want = (y0..y1)
                .map(|y| {
                    let d = f64::from((y + 1).min(40 - y));
                    lo + (hi - lo) * (d - 1.0) / 19.0
                })
                .sum::<f64>()
                / f64::from(y1 - y0);
            let tol = f64::from(y1 - y0) * unit / (px * f64::from(s).powi(3));
            eprintln!("band {y0}..{y1}: {got:.3} want {want:.3} tol {tol:.3}");
            assert!((got - want).abs() <= tol, "band {y0}..{y1}: {got} against {want}");
        }
    }
}
