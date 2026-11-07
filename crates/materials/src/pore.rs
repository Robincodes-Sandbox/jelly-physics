//! Pore water (pixel-game-4#160 stages 1 and 2, docs/adr/draft-pore-water.md): a granular row's pore space and how
//! water moves in it. Volumetric water content theta runs from 0 (dry) to the porosity (saturated). The retention
//! curve is van Genuchten's and the conductivity Mualem's (van Genuchten 1980); the values per soil class are Carsel
//! and Parrish 1988, the wetting-front suction Rawls, Brakensiek and Miller 1983.

use serde::Deserialize;

use crate::{Material, Settings};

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

/// A liquid's wetting (docs/adr/draft-mixture.md, pixel-game-4#193): its surface tension against air and its contact
/// angle on silicate grains in air. A liquid with an angle under 90 degrees is a pore fluid of every grain row that
/// takes it in time (`pair`); one without `wetting` never enters pores. `stain_rgb` and `stain` are the tint a grain
/// holding it takes and the tint's weight at saturation (Robin, 6 Nov 2026: one tint and strength a liquid, so a clear
/// liquid can still show), game choices.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Wetting {
    pub surface_tension_n_m: f32,
    pub contact_angle_deg: f32,
    #[serde(default)]
    pub stain_rgb: [u8; 3],
    #[serde(default)]
    pub stain: f32,
}

impl Wetting {
    /// Adhesion tension sigma cos theta, N/m (Young: gamma_SA - gamma_SL); the larger wets in preference (the ADR's rank).
    pub fn adhesion(&self) -> f32 {
        self.surface_tension_n_m * self.contact_angle_deg.to_radians().cos()
    }

    /// The contract's ranges: the reason a row's wetting is refused, or None.
    pub(crate) fn refused(&self) -> Option<String> {
        let ok = self.surface_tension_n_m > 0.0
            && self.surface_tension_n_m <= 1.0
            && (0.0..=180.0).contains(&self.contact_angle_deg)
            && (0.0..=1.0).contains(&self.stain);
        let finite = [self.surface_tension_n_m, self.contact_angle_deg, self.stain].iter().all(|v| v.is_finite());
        (!ok || !finite).then(|| format!("wetting = {self:?} is out of range (surface tension 0..1 N/m, angle 0..180 deg, stain 0..1)"))
    }
}

/// Pore settings (`[pore]` in settings.toml).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PoreSettings {
    /// The liquid the grain rows' numbers were measured with, water by the data's units (Carsel and Parrish 1988,
    /// Rawls et al. 1983); every other liquid's numbers are scaled from it.
    pub reference: String,
    /// A pair whose Green-Ampt fill of a pixel takes longer than this (and longer than the reference liquid's own in
    /// the same grains) never enters: Robin, 6 Nov 2026, 120 s, a game choice ("no soaking that takes an hour").
    pub fill_once_s: f32,
}

impl Default for PoreSettings {
    fn default() -> Self {
        PoreSettings { reference: "water".into(), fill_once_s: 120.0 }
    }
}

/// One (grain, liquid) pair's working numbers, derived at load from the two rows (docs/adr/draft-mixture.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// Saturated conductivity for this liquid, k rho_L g / mu_L, m/s.
    pub k_sat_m_s: f32,
    /// Green-Ampt suction scaled by Leverett: psi_f,row x r, m.
    pub suction_m: f32,
    /// van Genuchten alpha scaled the other way, alpha_row / r, 1/m (for cohesion and an entry head later).
    pub vg_alpha_per_m: f32,
    /// Field capacity, Twarakavi et al. 2009 eq. 7 with this liquid's Ks.
    pub field_capacity: f32,
    /// Green-Ampt sorption time from a parcel's faces to its middle, (n s / 2)^2 / (2 Ks psi_f n), s.
    pub fill_s: f32,
    /// The liquid's adhesion tension sigma cos theta, N/m.
    pub rank: f32,
}

/// The pair (`grain`, `liquid`) relative to the `reference` liquid, or None where the grain has no pores or the liquid
/// no wetting. r = A_L / A_ref x rho_ref / rho_L (Leverett: same pore geometry, so suction scales with sigma cos theta
/// over rho g); it is exactly 1.0 for the reference (x / x is 1 in IEEE), so the reference's pair is today's numbers.
pub fn pair(grain: &Material, liquid: &Material, reference: &Material, settings: &Settings) -> Option<Pair> {
    let p = grain.pore?;
    let (wl, wr) = (liquid.wetting?, reference.wetting?);
    let ks = grain.permeability_m2 * liquid.density_kg_m3 * settings.gravity_m_s2 / liquid.viscosity_pa_s.max(1e-6);
    let r = wl.adhesion() / wr.adhesion() * (reference.density_kg_m3 / liquid.density_kg_m3);
    let suction = p.suction_m * r;
    let half = p.porosity * settings.pixel_size_m / 2.0;
    let fill = half * half / (2.0 * ks * suction * p.porosity).max(1e-30);
    Some(Pair {
        k_sat_m_s: ks,
        suction_m: suction,
        vg_alpha_per_m: p.vg_alpha_per_m / r,
        field_capacity: p.field_capacity(ks),
        fill_s: if fill.is_finite() { fill } else { f32::MAX },
        rank: wl.adhesion(),
    })
}

/// Whether `grain` takes `liquid` in: the liquid wets (angle under 90 degrees, so a positive r) and fills a pixel within
/// `fill_once_s` or no slower than the reference does in the same grains (so the reference is in wherever it is today,
/// at any pixel size). Mercury (140 degrees) meets a wall (Robin, 6 Nov 2026).
pub fn takes(grain: &Material, liquid: &Material, reference: &Material, settings: &Settings) -> Option<Pair> {
    let pl = pair(grain, liquid, reference, settings)?;
    let pr = pair(grain, reference, reference, settings)?;
    (pl.rank > 0.0 && pl.suction_m > 0.0 && pl.fill_s <= settings.pore.fill_once_s.max(pr.fill_s)).then_some(pl)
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

    #[test]
    fn pairs_at_the_sandbox_pixel() {
        // docs/adr/draft-mixture.md's table at 1.5 cm a pixel and fill_once_s 120: water and brine in every pore row,
        // diesel in sand and soil and not loam, crude and mercury nowhere.
        let table = crate::Table::builtin().unwrap();
        let mut settings = crate::Settings::builtin().unwrap();
        settings.pixel_size_m = 0.015;
        let row = |n: &str| table.get(table.id(n).unwrap()).unwrap();
        let water = row("water");
        let fill = |g: &str, l: &str| super::pair(row(g), row(l), water, &settings).unwrap().fill_s;
        let takes = |g: &str, l: &str| super::takes(row(g), row(l), water, &settings).is_some();
        let diesel = super::pair(row("sand"), row("oil"), water, &settings).unwrap();
        assert!((diesel.suction_m - 0.0213).abs() < 2e-4, "{diesel:?}");
        assert!((fill("sand", "water") - 3.0).abs() < 0.2 && (fill("sand", "oil") - 24.9).abs() < 1.5, "{} {}", fill("sand", "water"), fill("sand", "oil"));
        for g in ["sand", "soil", "loam"] {
            assert!(takes(g, "water") && takes(g, "brine"), "{g}");
            assert!(!takes(g, "crude") && !takes(g, "mercury") && !takes(g, "honey"), "{g}");
        }
        assert!(takes("sand", "oil") && takes("soil", "oil") && !takes("loam", "oil"));
    }
}
