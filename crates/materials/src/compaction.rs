//! Compaction (ADR 0102): a grain row's normal compression line, e = e0 - Cc log10(1 + sigma/sigma_c), as the volume
//! ratio J = V/V_loose = (1 + e)/(1 + e0) = 1 - b ln(1 + sigma/sigma_c), held at or above rho/rho_dense.

use crate::Material;

/// One row's line, ready to evaluate: `b` = Cc / (ln 10 (1 + e0)), `sigma_c` in Pa, the least J, and 1 + e0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub b: f32,
    pub sigma_c: f32,
    pub j_min: f32,
    pub voids: f32,
}

impl Material {
    /// The row's compression line, none where it does not compact (zero index, or a row the contract let through
    /// without the rest).
    pub fn compaction(&self) -> Option<Line> {
        let ok = self.compression_index > 0.0 && self.void_ratio > 0.0 && self.compression_stress_pa > 0.0;
        if !ok || self.dense_density_kg_m3 <= self.density_kg_m3 {
            return None;
        }
        let voids = 1.0 + self.void_ratio;
        Some(Line {
            b: self.compression_index / (core::f32::consts::LN_10 * voids),
            sigma_c: self.compression_stress_pa,
            j_min: self.density_kg_m3 / self.dense_density_kg_m3,
            voids,
        })
    }
}
