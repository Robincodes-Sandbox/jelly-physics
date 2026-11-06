//! Gels (ADR 0100): how a material leaves a nozzle, and the pieces it is held in. Jelly and slime come out of a hose in
//! clumps, each one connected piece, and a pen block of jelly is set in lumps that hold one another by cohesion and
//! part along their faces. Both are keys of their own on a row, absent on every row that predates them.

use serde::Deserialize;

/// How a nozzle lets the material out; absent, the plain stream of rows.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pour {
    pub kind: PourKind,
    /// A clump's width over the nozzle's, least and most: wider than the nozzle as an extruded gel swells on leaving
    /// it (die swell). Past 4 / pi the clumps at the stream's own mass a second leave gaps between them.
    pub width_share: [f32; 2],
    /// How far a clump's outline strays from a circle, as a share of its radius: 0 round.
    pub irregularity: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PourKind {
    Clumps,
}

/// Pieces held soft (ADR 0100, `beans.wgsl`): each clump or lump is shape matched towards its rest shape at the gel's
/// shear wave speed, and lets go of a particle pulled further than the tear strain from its place.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub shear_modulus_pa: f32,
    /// The strain at which a piece tears, a particle's distance from its place over the piece's radius.
    pub tear_strain: f32,
    /// The rest shape's relaxation time, s, a Maxwell gel's viscosity over its modulus: 0 never (a set gel).
    #[serde(default)]
    pub relax_s: f32,
}

/// The clump sizes the pour draws from, least and most, as widths over the nozzle's.
pub const WIDTH_SHARE: std::ops::RangeInclusive<f32> = 0.5..=3.0;

/// Checks a row's pour and piece; the message names the key.
pub(crate) fn check(pour: Option<&Pour>, piece: Option<&Piece>) -> Result<(), String> {
    if let Some(p) = pour {
        let [lo, hi] = p.width_share;
        if !(WIDTH_SHARE.contains(&lo) && WIDTH_SHARE.contains(&hi) && lo <= hi) {
            return Err(format!("pour.width_share = [{lo}, {hi}] is out of range (0.5 to 3, least first)"));
        }
        if !(0.0..=0.5).contains(&p.irregularity) {
            return Err(format!("pour.irregularity = {} is out of range (0 to 0.5)", p.irregularity));
        }
    }
    if let Some(p) = piece {
        // Soft gels near 10 Pa to rubbers near 1e6; past that the hold's wave speed outruns a substep.
        if !(p.shear_modulus_pa >= 10.0 && p.shear_modulus_pa <= 1e6) {
            return Err(format!("piece.shear_modulus_pa = {} is out of range (10 to 1e6)", p.shear_modulus_pa));
        }
        if !(0.05..=5.0).contains(&p.tear_strain) {
            return Err(format!("piece.tear_strain = {} is out of range (0.05 to 5)", p.tear_strain));
        }
        if !(p.relax_s >= 0.0 && p.relax_s <= 1e4) {
            return Err(format!("piece.relax_s = {} is out of range (0 to 1e4)", p.relax_s));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let pour = Pour { kind: PourKind::Clumps, width_share: [1.3, 1.8], irregularity: 0.3 };
        let piece = Piece { shear_modulus_pa: 1000.0, tear_strain: 1.0, relax_s: 0.0 };
        assert!(check(Some(&pour), Some(&piece)).is_ok());
        assert!(check(Some(&Pour { width_share: [1.8, 1.3], ..pour }), None).is_err());
        assert!(check(Some(&Pour { irregularity: 0.7, ..pour }), None).is_err());
        assert!(check(None, Some(&Piece { shear_modulus_pa: 1.0, ..piece })).is_err());
        assert!(check(None, Some(&Piece { tear_strain: f32::NAN, ..piece })).is_err());
    }
}
