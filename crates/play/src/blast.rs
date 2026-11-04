//! A charge going off (pixel-game-4#113 and the first of #114): W kg of TNT equivalent releases W x 4.184 MJ, shared
//! out in a closed account. The world is a slab one pixel thick through a three-dimensional event, so each share is
//! reckoned in three dimensions and the slab takes its slice of it: for a hemisphere or sphere of radius r cut through
//! its centre, the slice s thick holds 3 s / (4 r) of the volume.
//!
//! - Bonds: `crater_share` of the energy breaks a hemisphere of ground whose volume times the ground's impact energy
//!   a cubic metre (ADR 0064) is that share, so the crater's radius is (3 eta E / (2 pi sigma))^(1/3): cube-root
//!   scaling in the charge, as Hopkinson-Cranz has it, and smaller in stronger ground. Each cell is reckoned on its own
//!   material, so a crater is smaller in rock than in soil; a ray from the charge to the cell crossing ground that
//!   holds (unbreakable, or out of its own reach) shadows it.
//!   Loose ground (grains) inside its own reach is thrown with the rest rather than broken.
//! - Throw: `throw_share` goes to the broken ground as speed outward, the same for every piece: v = (2 eta E / M)^(1/2)
//!   with M the three-dimensional crater's mass.
//! - Heat: `heat_share` goes into the air as the fireball, a puff of hot gas with the detonation's soot.
//! - Air: the rest is the air shock, which this round does not yet put into the matter (the scaled-distance impulse is
//!   #114's next step); it is booked so the account closes.

use serde::Deserialize;

use std::collections::HashSet;

use crate::{Kind, Matter, cell};

/// Pixels from the charge a crater is looked for in, at most: a fixed ceiling on the search, whatever the charge.
const CRATER_MAX_PX: i32 = 64;

/// The charge's row in `data/guns.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Energy of TNT, J/kg.
    pub tnt_j_kg: f32,
    pub crater_share: f32,
    pub throw_share: f32,
    pub heat_share: f32,
    /// Soot a kilogram of charge leaves, kg.
    pub soot_kg_kg: f32,
    /// The fireball's radius per cube root of the charge, m/kg^(1/3).
    pub fireball_m_kg3: f32,
    /// The charge-slider's ends, g TNT equivalent.
    pub charge_min_g: f32,
    pub charge_max_g: f32,
    pub source: String,
}

/// What a charge did, its shares in three dimensions (J) and what the slab saw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blast {
    pub energy_j: f64,
    pub bond_j: f64,
    pub throw_j: f64,
    pub heat_j: f64,
    pub air_j: f64,
    /// Ground cells broken in the slab, loose pixels thrown, and the mass of both, kg.
    pub cells: u32,
    pub loose: u32,
    pub broken_kg: f64,
    /// The broken ground's speed outward, m/s.
    pub throw_m_s: f32,
    /// The fireball: x, y world pixels, radius m, soot kg and heat J for the slab's air.
    pub puff: [f32; 5],
    /// The crater's radius in the first cell's material's terms, m (for the checks).
    pub reach_m: f32,
}

/// Radius of the hemisphere `share` of `energy_j` breaks in ground of impact energy `sigma` J/m³, m; zero for ground
/// nothing breaks.
pub fn crater_radius_m(energy_j: f64, share: f32, sigma: f32) -> f64 {
    if sigma <= 0.0 {
        return 0.0;
    }
    (3.0 * f64::from(share) * energy_j / (2.0 * std::f64::consts::PI * f64::from(sigma))).cbrt()
}

/// `w_kg` of TNT equivalent going off at (x, y) world pixels.
pub fn detonate(m: &mut impl Matter, row: &Row, (x, y): (f32, f32), w_kg: f32) -> Blast {
    let w_kg = w_kg.max(0.0);
    let e = f64::from(w_kg) * f64::from(row.tnt_j_kg);
    let s = f64::from(m.pixel_m());
    let mut b = Blast { energy_j: e, ..Blast::default() };
    // The ground cells within their own material's reach, nearest first, so a cell's shadow is settled before what
    // lies behind it.
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let mut cand: Vec<((i32, i32), f64)> = Vec::new();
    let mut loose: Vec<(i32, i32, f64, f32)> = Vec::new();
    let mut seen = HashSet::new();
    for dy in -CRATER_MAX_PX..=CRATER_MAX_PX {
        for dx in -CRATER_MAX_PX..=CRATER_MAX_PX {
            let (px, py) = (cx + dx, cy + dy);
            let c = cell(m, px, py);
            if c.kind == Kind::Grains && inside(m, px, py) {
                // Loose ground is thrown, not broken: the same reach, by its own strength.
                let r = f64::from((px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y)) * s;
                if let Some(p) = m.props(c.material)
                    && r <= crater_radius_m(e, row.crater_share, p.impact_pa)
                {
                    loose.push((px, py, r, p.density_kg_m3));
                }
                continue;
            }
            if c.kind != Kind::Ground || !inside(m, px, py) {
                continue;
            }
            let key = m.cell_of(px, py);
            let r = f64::from((key.0 as f32 + 1.0 - x).hypot(key.1 as f32 + 1.0 - y)) * s;
            let reach = m.props(c.material).map_or(0.0, |p| crater_radius_m(e, row.crater_share, p.impact_pa));
            if r <= reach && seen.insert(key) {
                cand.push((key, r));
            }
        }
    }
    cand.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut gone: HashSet<(i32, i32)> = HashSet::new();
    let mut thrown: Vec<(i32, i32, u16)> = Vec::new();
    let mut reach_m = None;
    let mut pixels_n = 0usize;
    for &(key, _) in &cand {
        if shadowed(m, (x, y), key, &gone) {
            continue;
        }
        let pixels: Vec<(i32, i32)> =
            (0..4).map(|k| (key.0 + k % 2, key.1 + k / 2)).filter(|&(px, py)| inside(m, px, py) && cell(m, px, py).kind == Kind::Ground).collect();
        let Some(&(p0x, p0y)) = pixels.first() else { continue };
        let Some(p) = m.props(cell(m, p0x, p0y).material) else { continue };
        reach_m.get_or_insert(crater_radius_m(e, row.crater_share, p.impact_pa));
        b.broken_kg += pixels.len() as f64 * f64::from(p.density_kg_m3) * s * s * s;
        b.cells += 1;
        pixels_n += pixels.len();
        if let Some(d) = p.debris {
            thrown.extend(pixels.iter().map(|&(px, py)| (px, py, d)));
        }
        m.break_cell(key, &pixels);
        gone.insert(key);
    }
    loose.sort_by(|a, b| a.2.total_cmp(&b.2));
    loose.retain(|&(px, py, _, _)| !shadowed(m, (x, y), m.cell_of(px, py), &gone));
    if let Some(&(px, py, _, _)) = loose.first()
        && reach_m.is_none()
    {
        reach_m = m.props(cell(m, px, py).material).map(|p| crater_radius_m(e, row.crater_share, p.impact_pa));
    }
    for &(_, _, _, rho) in &loose {
        b.broken_kg += f64::from(rho) * s * s * s;
    }
    b.loose = loose.len() as u32;
    pixels_n += loose.len();
    let rc = reach_m.unwrap_or(0.0);
    b.reach_m = rc as f32;
    // The three-dimensional shares; bonds and throw only where there was a crater. The crater's mass in three
    // dimensions is its hemisphere at the mean density of what broke.
    if pixels_n > 0 && rc > 0.0 {
        let rho = b.broken_kg / (pixels_n.max(1) as f64 * s * s * s);
        b.bond_j = f64::from(row.crater_share) * e;
        b.throw_j = f64::from(row.throw_share) * e;
        let mass_3d = rho * 2.0 / 3.0 * std::f64::consts::PI * rc.powi(3);
        b.throw_m_s = (2.0 * b.throw_j / mass_3d).sqrt() as f32;
    }
    b.heat_j = f64::from(row.heat_share) * e;
    b.air_j = e - b.bond_j - b.throw_j - b.heat_j;
    for (px, py, mat) in thrown {
        let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
        let d = dx.hypot(dy).max(0.5);
        m.place(px as f32 + 0.5, py as f32 + 0.5, [dx / d * b.throw_m_s, dy / d * b.throw_m_s], mat);
    }
    for &(px, py, _, _) in &loose {
        let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
        let d = dx.hypot(dy).max(0.5);
        if !m.room() {
            break;
        }
        if m.kick(px, py, [dx / d * b.throw_m_s, dy / d * b.throw_m_s]) {
            m.vacate(px, py);
        }
    }
    // The fireball's slice of the heat, and of the soot.
    let rf = f64::from(row.fireball_m_kg3) * f64::from(w_kg).cbrt();
    let slice = if rf > 0.0 { (3.0 * s / (4.0 * rf)).min(1.0) } else { 0.0 };
    b.puff = [x, y, rf as f32, (f64::from(w_kg * row.soot_kg_kg) * slice) as f32, (b.heat_j * slice) as f32];
    b
}

/// Whether the line from the charge to cell `key` crosses ground of another cell still standing.
fn shadowed(m: &impl Matter, (x, y): (f32, f32), key: (i32, i32), gone: &HashSet<(i32, i32)>) -> bool {
    let (tx, ty) = (key.0 as f32 + 1.0, key.1 as f32 + 1.0);
    let n = ((tx - x).hypot(ty - y) * 2.0).ceil().min(4.0 * CRATER_MAX_PX as f32) as i32;
    for i in 0..n {
        let f = i as f32 / n.max(1) as f32;
        let (px, py) = ((x + (tx - x) * f).floor() as i32, (y + (ty - y) * f).floor() as i32);
        if cell(m, px, py).kind != Kind::Ground {
            continue;
        }
        let k = m.cell_of(px, py);
        if k != key && !gone.contains(&k) {
            return true;
        }
    }
    false
}

fn inside(m: &impl Matter, x: i32, y: i32) -> bool {
    let (w, h) = m.size();
    x >= 0 && y >= 0 && x < w && y < h
}
