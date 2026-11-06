//! Pore water (pixel-game-4#160 stages 1 and 2, docs/adr/draft-pore-water.md): a granular row's pore space and how
//! water moves in it. Volumetric water content theta runs from 0 (dry) to the porosity (saturated). The retention
//! curve is van Genuchten's and the conductivity Mualem's (van Genuchten 1980); the values per soil class are Carsel
//! and Parrish 1988, the wetting-front suction Rawls, Brakensiek and Miller 1983.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pores {
    /// Porosity, the saturated water content theta_s.
    pub porosity: f32,
    /// Residual water content theta_r.
    pub residual: f32,
    /// van Genuchten alpha, 1/m.
    pub vg_alpha_per_m: f32,
    /// van Genuchten n (m = 1 - 1/n).
    pub vg_n: f32,
    /// Green-Ampt wetting-front suction head psi_f, m.
    pub suction_m: f32,
}

impl Pores {
    /// The water content drained to field capacity: Twarakavi, Sakai and Simunek 2009 (Water Resources Research 45,
    /// W10410, eq. 7, checked against the paper 6 Nov 2026), theta_r + (theta_s - theta_r) n^(-0.60 (2 + log10 Ks)),
    /// Ks in cm/day, the negligible drainage flux 0.01 cm/d. `k_sat_m_s` is the saturated conductivity for the pore
    /// fluid.
    pub fn field_capacity(&self, k_sat_m_s: f32) -> f32 {
        let ks_cm_day = (k_sat_m_s * 100.0 * 86_400.0).max(1e-6);
        let e = -0.60 * (2.0 + ks_cm_day.log10());
        (self.residual + (self.porosity - self.residual) * self.vg_n.powf(e)).clamp(self.residual, self.porosity)
    }

    /// Mualem-van Genuchten conductivity at water content `theta`, m/s: Ks Se^0.5 (1 - (1 - Se^(1/m))^m)^2.
    pub fn conductivity(&self, theta: f32, k_sat_m_s: f32) -> f32 {
        let se = ((theta - self.residual) / (self.porosity - self.residual)).clamp(0.0, 1.0);
        let m = 1.0 - 1.0 / self.vg_n;
        let f = 1.0 - (1.0 - se.powf(1.0 / m)).powf(m);
        k_sat_m_s * se.sqrt() * f * f
    }

    /// The contract's ranges: the reason a row's pores are refused, or None.
    pub(crate) fn refused(&self) -> Option<String> {
        let ok = self.porosity > 0.0
            && self.porosity <= 0.9
            && self.residual >= 0.0
            && self.residual < self.porosity
            && self.vg_alpha_per_m > 0.0
            && self.vg_alpha_per_m <= 100.0
            && self.vg_n > 1.0
            && self.vg_n <= 10.0
            && self.suction_m > 0.0
            && self.suction_m <= 2.0;
        let finite = [self.porosity, self.residual, self.vg_alpha_per_m, self.vg_n, self.suction_m].iter().all(|v| v.is_finite());
        (!ok || !finite).then(|| format!("pore = {self:?} is out of range (porosity 0..0.9 above residual, alpha 0..100, n 1..10, suction 0..2 m)"))
    }
}

#[cfg(test)]
mod tests {
    use super::Pores;

    const SAND: Pores = Pores { porosity: 0.43, residual: 0.045, vg_alpha_per_m: 14.5, vg_n: 2.68, suction_m: 0.0495 };

    #[test]
    fn sand_field_capacity_and_conductivity() {
        // Carsel and Parrish's sand, Ks 8.25e-5 m/s: field capacity near 0.067, in the 0.05 to 0.15 a sand drains to.
        let fc = SAND.field_capacity(8.25e-5);
        assert!((0.06..0.075).contains(&fc), "{fc}");
        assert!((SAND.conductivity(0.43, 8.25e-5) - 8.25e-5).abs() < 1e-9);
        assert_eq!(SAND.conductivity(0.045, 8.25e-5), 0.0);
        let mid = SAND.conductivity(0.3, 8.25e-5);
        assert!(mid > 1e-6 && mid < 3e-5, "{mid}");
        assert!(SAND.refused().is_none());
        assert!(Pores { residual: 0.5, ..SAND }.refused().is_some());
    }
}
