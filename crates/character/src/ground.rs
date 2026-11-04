//! The figure's view of the ground (ADR 0069), through jp-play's `Matter`: one occupancy predicate, [`fits`], and what
//! the support under a box is: its traction and the slope fitted to the surface.

use crate::data::SoleRow;
use jp_base::dmath::{DEG, atan, tan};
use jp_materials::{Family, MaterialId, Table};
use jp_play::{Matter, cell};

/// A box of whole pixels: columns x..x + w, rows y..y + h (y up).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxBox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PxBox {
    pub fn moved(self, dx: i32, dy: i32) -> PxBox {
        PxBox { x: self.x + dx, y: self.y + dy, ..self }
    }

    /// The row of pixels just under it.
    pub fn under(self) -> PxBox {
        PxBox { x: self.x, y: self.y - 1, w: self.w, h: 1 }
    }
}

/// The one occupancy test: no pixel of the box holds ground or grains. Liquid and empty are clear; past the world's
/// edge is ground.
pub fn fits(m: &impl Matter, b: PxBox) -> bool {
    (b.y..b.y + b.h).all(|y| (b.x..b.x + b.w).all(|x| !cell(m, x, y).kind.solid()))
}

/// Whether something solid is under the box: the box one pixel lower would not fit.
pub fn supported(m: &impl Matter, b: PxBox) -> bool {
    !fits(m, b.under())
}

/// The friction coefficient between the sole and each material, by id.
#[derive(Clone, Debug)]
pub struct Traction {
    mu: Vec<f32>,
    defaulted: Vec<String>,
}

impl Traction {
    /// From the file's `[[sole]]` rows. A material that can be stood on with no row takes tan(friction_angle_deg) and
    /// is listed in [`defaulted`](Traction::defaulted); liquids take 0. A row naming no material is an error.
    pub fn new(table: &Table, rows: &[SoleRow]) -> Result<Traction, String> {
        let mut mu = Vec::with_capacity(table.len() + 1);
        let mut defaulted = Vec::new();
        for id in 0..=table.len() {
            let id = MaterialId(id as u16);
            let Some(mat) = table.get(id) else {
                mu.push(0.0);
                continue;
            };
            let v = match rows.iter().find(|r| r.material == mat.name) {
                Some(r) => r.mu,
                None if table.family(id) == Some(Family::Liquid) => 0.0,
                None => {
                    defaulted.push(mat.name.clone());
                    tan(mat.friction_angle_deg * DEG)
                }
            };
            mu.push(v);
        }
        if let Some(r) = rows.iter().find(|r| table.id(&r.material).is_none()) {
            return Err(format!("character.toml: sole `{}`: material names no material", r.material));
        }
        Ok(Traction { mu, defaulted })
    }

    pub fn mu(&self, material: u16) -> f32 {
        self.mu.get(material as usize).copied().unwrap_or(0.0)
    }

    /// The standing materials with no row of their own.
    pub fn defaulted(&self) -> &[String] {
        &self.defaulted
    }
}

/// What the box stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Support {
    /// The surface's angle from horizontal, rising to +x positive.
    pub slope_rad: f32,
    /// The mean friction coefficient over the solid pixels under the box.
    pub mu: f32,
    /// How many of those there are.
    pub pixels: u32,
}

/// The support under `b`, None when nothing solid is under it. The slope is the least-squares line through the surface
/// heights of the columns within `window_px` of the box's middle, each found by a scan down from `reach_px` above the
/// box's floor to `reach_px` below it; a column solid at the top of the scan is a wall and is left out.
pub fn support(m: &impl Matter, b: PxBox, traction: &Traction, window_px: i32, reach_px: i32) -> Option<Support> {
    let (mut sum, mut pixels) = (0.0f32, 0u32);
    for x in b.x..b.x + b.w {
        let c = cell(m, x, b.y - 1);
        if c.kind.solid() {
            sum += traction.mu(c.material);
            pixels += 1;
        }
    }
    if pixels == 0 {
        return None;
    }
    let mid = b.x + b.w / 2;
    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for x in mid - window_px..=mid + window_px {
        if cell(m, x, b.y + reach_px).kind.solid() {
            continue;
        }
        if let Some(top) = (b.y - reach_px..b.y + reach_px).rev().find(|&y| cell(m, x, y).kind.solid()) {
            let (fx, fy) = ((x - mid) as f32, (top + 1 - b.y) as f32);
            n += 1.0;
            sx += fx;
            sy += fy;
            sxx += fx * fx;
            sxy += fx * fy;
        }
    }
    let den = n * sxx - sx * sx;
    let slope_rad = if n >= 2.0 && den > 0.0 { atan((n * sxy - sx * sy) / den) } else { 0.0 };
    Some(Support { slope_rad, mu: sum / pixels as f32, pixels })
}
