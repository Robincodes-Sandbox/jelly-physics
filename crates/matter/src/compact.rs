//! Compaction (ADR 0096): a grain gives up volume, never mass, along its row's compression line, and never takes it
//! back. `Particles::dilation` is ln(V/V_loose); the scatter and the cells count `s^3 exp(dilation)` of volume, and the
//! overfill correction packs the cells to it.

use crate::grid::{MATTER, Mac};
use jp_base::dmath::{exp, ln};
use jp_materials::{Line, Material, MaterialId, Table};
use jp_world::Particles;

/// Each material id's line, none where it does not compact.
pub(crate) fn lines(table: &Table) -> Vec<Option<Line>> {
    (0..=table.len()).map(|id| table.get(MaterialId(id as u16)).and_then(Material::compaction)).collect()
}

/// Each particle's volume over a loose pixel's: exp(dilation) for a row that compacts, 1 for the rest, so a grain
/// that melted or froze into a row without a line carries a stale dilation nothing reads. True if any particle is of
/// a row with a line.
pub(crate) fn ratios(p: &Particles, lines: &[Option<Line>], out: &mut Vec<f32>) -> bool {
    out.clear();
    let mut any = false;
    out.extend((0..p.len()).map(|k| match lines.get(p.material[k] as usize) {
        Some(Some(_)) => {
            any = true;
            if p.dilation[k] < 0.0 { exp(p.dilation[k]) } else { 1.0 }
        }
        _ => 1.0,
    }));
    any
}

/// The volume ratio a grain of this line comes to under vertical effective stress `sigma` Pa.
pub fn ratio_at(l: &Line, sigma: f32) -> f32 {
    (1.0 - l.b * ln(1.0 + sigma.max(0.0) / l.sigma_c)).max(l.j_min)
}

/// A grain's porosity, the pore volume over its own: 1 - 1/((1 + e0) exp(dilation)); none for a row without a line.
/// The hook for permeability and strength from density (ADR 0096, the `wetting` branch).
pub fn porosity(m: &Material, dilation: f32) -> Option<f32> {
    m.compaction().map(|l| 1.0 - 1.0 / (l.voids * exp(dilation.min(0.0))))
}

/// After the friction: each grain of a line in a grain cell takes the weight above it, the sustained vertical stress
/// the oedometer and Abele & Gow's pits load with, and its dilation falls to the line's if that is lower. Not the
/// projection's pressure: its peaks are transient, and a one-way line ratchets on every one (ADR 0096).
pub(crate) fn update(mac: &Mac, p: &mut Particles, lines: &[Option<Line>], load: &[f32]) {
    for k in 0..p.len() {
        let Some(Some(l)) = lines.get(p.material[k] as usize) else { continue };
        let Some(c) = mac.cell_of(p.x_m[k], p.y_m[k]) else { continue };
        if mac.cell[c] != MATTER || !mac.granular[c] {
            continue;
        }
        let d = ln(ratio_at(l, load[c]));
        if d < p.dilation[k] {
            p.dilation[k] = d;
        }
    }
}
