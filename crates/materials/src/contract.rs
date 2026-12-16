//! The material contract (ADR 0043): which keys a row of each family must have and may have, and the ranges they
//! must fall in. A row that breaks it is refused at load, naming the material and the key.

use crate::{Family, LoadError, Material};

/// Every row has these.
pub(crate) const COMMON: &[&str] =
    &["name", "family", "density_kg_m3", "colour_rgb", "colour_spread", "specific_heat_j_kg_k", "conductivity_w_m_k", "emissivity", "temperature_c", "source"];

/// Per family: the keys it must have, then the ones it may.
pub(crate) fn keys(family: Family) -> (&'static [&'static str], &'static [&'static str]) {
    match family {
        Family::Liquid => (
            &["viscosity_pa_s", "deep_rgb"],
            &[
                "absorption_per_m",
                "viscosity_cold_pa_s",
                "temperature_cold_c",
                "melt_c",
                "latent_j_kg",
                "frozen",
                "boil_c",
                "vapour_latent_j_kg",
                "vapour",
                "expansion_per_k",
                "viscosity_sheared_pa_s",
                "shear_rate_critical_per_s",
                "shear_exponent",
                "film_w_m2_k",
                "carries",
                "carries_share",
                "wetting",
            ],
        ),
        Family::Granular => (
            &["friction_angle_deg", "cohesion_pa", "youngs_modulus_pa", "poisson_ratio", "permeability_m2"],
            &[
                "dry_powder",
                "grain_diameter_m",
                "particle_density_kg_m3",
                "melted",
                "impact_pa",
                "crater_pa",
                "sparks_per_hit",
                "soluble_in",
                "solubility_kg_kg",
                "diffusivity_m2_s",
                "grain_m",
                "crystal_density_kg_m3",
                "solution_density_kg_m3",
                "pore",
                "void_ratio",
                "compression_index",
                "compression_stress_pa",
                "dense_density_kg_m3",
            ],
        ),
        Family::Solid => (
            &["friction_angle_deg", "restitution"],
            &["melted", "impact_pa", "crater_pa", "target_resistance_pa", "sparks_per_hit", "debris", "loosens", "protected"],
        ),
    }
}

/// Checks the rows against the contract; `raw` is the same file as a TOML value, for which keys each row names.
pub(crate) fn check(materials: &[Material], raw: &toml::Table) -> Result<(), LoadError> {
    let rows = raw.get("material").and_then(|v| v.as_array()).map_or(&[][..], |a| a.as_slice());
    if materials.len() >= usize::from(u16::MAX) {
        return Err(LoadError(format!("materials: {} rows, ids are 16 bits", materials.len())));
    }
    for (k, m) in materials.iter().enumerate() {
        let fail = |what: String| Err(LoadError(format!("materials: {}: {what}", m.name)));
        if materials[..k].iter().any(|o| o.name == m.name) {
            return fail("the name is taken by an earlier row".into());
        }
        let (must, may) = keys(m.family);
        let named = rows.get(k).and_then(|r| r.as_table());
        for key in COMMON.iter().chain(must) {
            if !named.is_some_and(|r| r.contains_key(*key)) {
                return fail(format!("a {:?} material needs {key}", m.family).to_lowercase());
            }
        }
        if m.boil_c.is_some() != (m.vapour.is_some() && m.vapour_latent_j_kg > 0.0) {
            return fail("boil_c, vapour and a positive vapour_latent_j_kg come together".into());
        }
        if !((m.grain_diameter_m == 0.0 && m.particle_density_kg_m3 == 0.0)
            || (m.grain_diameter_m > 0.0 && m.grain_diameter_m <= 0.1 && m.particle_density_kg_m3 > 0.0 && m.particle_density_kg_m3 <= 1e5))
            || !m.grain_diameter_m.is_finite()
            || !m.particle_density_kg_m3.is_finite()
        {
            return fail("grain_diameter_m (0..0.1 m) and particle_density_kg_m3 (0..1e5) must be positive together".into());
        }
        // Compaction (ADR 0102): all four keys or none, a void ratio and stress positive, denser than spawned.
        let line = [m.void_ratio, m.compression_index, m.compression_stress_pa, m.dense_density_kg_m3];
        if line.iter().any(|v| *v != 0.0) && (!line.iter().all(|v| *v > 0.0 && v.is_finite()) || m.dense_density_kg_m3 <= m.density_kg_m3) {
            return fail("void_ratio, compression_index, compression_stress_pa and dense_density_kg_m3 come together, positive, denser than the row".into());
        }
        // Dissolving (ADR 0053): all its keys or none, positive, into a liquid in the table.
        let solute = [m.solubility_kg_kg, m.diffusivity_m2_s, m.grain_m, m.crystal_density_kg_m3, m.solution_density_kg_m3];
        if let Some(into) = &m.soluble_in {
            if !solute.iter().all(|v| *v > 0.0 && v.is_finite()) {
                return fail(
                    "soluble_in needs a positive solubility_kg_kg, diffusivity_m2_s, grain_m, crystal_density_kg_m3 and solution_density_kg_m3".into(),
                );
            }
            if !materials.iter().any(|o| &o.name == into && o.family == Family::Liquid) {
                return fail(format!("soluble_in names {into}, which is not a liquid in the table"));
            }
        } else if solute.iter().any(|v| *v != 0.0) {
            return fail("the dissolving keys need soluble_in".into());
        }
        for key in named.into_iter().flat_map(|r| r.keys()) {
            if !COMMON.contains(&key.as_str()) && !must.contains(&key.as_str()) && !may.contains(&key.as_str()) {
                return fail(format!("{key} has no reader in the {:?} family", m.family).to_lowercase());
            }
        }
        let ranges: [(&str, f32, bool); 14] = [
            ("density_kg_m3", m.density_kg_m3, m.density_kg_m3 > 0.0),
            ("colour_spread", m.colour_spread, (0.0..1.0).contains(&m.colour_spread)),
            ("viscosity_pa_s", m.viscosity_pa_s, m.family != Family::Liquid || m.viscosity_pa_s > 0.0),
            ("friction_angle_deg", m.friction_angle_deg, m.family == Family::Liquid || (m.friction_angle_deg > 0.0 && m.friction_angle_deg < 90.0)),
            ("cohesion_pa", m.cohesion_pa, m.cohesion_pa >= 0.0),
            ("youngs_modulus_pa", m.youngs_modulus_pa, m.family != Family::Granular || m.youngs_modulus_pa > 0.0),
            ("poisson_ratio", m.poisson_ratio, (0.0..0.5).contains(&m.poisson_ratio)),
            // Clays near 1e-18 to clean gravel near 1e-7 (Freeze and Cherry 1979, Table 2.2, from memory); past 1e-5 is a typo.
            ("permeability_m2", m.permeability_m2, m.family != Family::Granular || (m.permeability_m2 > 0.0 && m.permeability_m2 < 1e-5)),
            ("restitution", m.restitution, (0.0..=1.0).contains(&m.restitution)),
            ("specific_heat_j_kg_k", m.specific_heat_j_kg_k, m.specific_heat_j_kg_k > 0.0),
            ("conductivity_w_m_k", m.conductivity_w_m_k, m.conductivity_w_m_k > 0.0),
            ("emissivity", m.emissivity, (0.0..=1.0).contains(&m.emissivity)),
            // Liquids expand by 1e-4 (melts) to 1e-3 (light oils) a kelvin; past 2e-3 is a typo.
            ("expansion_per_k", m.expansion_per_k, (0.0..2e-3).contains(&m.expansion_per_k)),
            // Above absolute zero; below where any of these is not vapour.
            ("temperature_c", m.temperature_c, m.temperature_c > -273.0 && m.temperature_c < 3000.0),
        ];
        if let Some((key, v, _)) = ranges.iter().find(|r| !r.2 || !r.1.is_finite()) {
            return fail(format!("{key} = {v} is out of range"));
        }
        if let Some(why) = m.wetting.as_ref().and_then(|w| w.refused()) {
            return fail(why);
        }
        if let Some(why) = m.pore.as_ref().and_then(|p| p.refused()) {
            return fail(why);
        }
        if m.protected && (m.impact_pa != 0.0 || m.crater_pa != 0.0 || m.melted.is_some() || m.debris.is_some()) {
            return fail("protected ground cannot have impact, cratering, melt or debris rules".into());
        }
        // Impact (ADR 0064): a non-negative strength; debris names a grain in the table.
        if !(m.impact_pa >= 0.0 && m.impact_pa.is_finite()) {
            return fail(format!("impact_pa = {} is out of range", m.impact_pa));
        }
        if !(m.crater_pa >= 0.0 && m.crater_pa.is_finite()) {
            return fail(format!("crater_pa = {} is out of range", m.crater_pa));
        }
        if !(m.target_resistance_pa >= 0.0 && m.target_resistance_pa.is_finite()) {
            return fail(format!("target_resistance_pa = {} is out of range", m.target_resistance_pa));
        }
        if !(0.0..=20.0).contains(&m.sparks_per_hit) {
            return fail(format!("sparks_per_hit = {} is out of range (0 to 20)", m.sparks_per_hit));
        }
        if let Some(d) = &m.debris
            && !materials.iter().any(|o| &o.name == d && o.family == Family::Granular)
        {
            return fail(format!("debris names {d}, which is not a grain in the table"));
        }
        // Losing its hold (pixel-game-4#224): what loosens falls apart into its debris, so it needs one.
        if m.loosens && m.debris.is_none() {
            return fail("loosens needs a debris".into());
        }
        // Carried pieces (ADR 0086): a grain in the table, a share of the pour under 0.8, or neither.
        if let Some(c) = &m.carries {
            if !materials.iter().any(|o| &o.name == c && o.family == Family::Granular) {
                return fail(format!("carries names {c}, which is not a grain in the table"));
            }
            if !(m.carries_share > 0.0 && m.carries_share <= 0.8) {
                return fail(format!("carries_share = {} is out of range", m.carries_share));
            }
        } else if m.carries_share != 0.0 {
            return fail("carries_share needs carries".into());
        }
        let curve = ["viscosity_cold_pa_s", "temperature_cold_c"].map(|key| named.is_some_and(|r| r.contains_key(key)));
        if curve[0] != curve[1] {
            return fail("needs temperature_cold_c with viscosity_cold_pa_s, and the other way round".into());
        }
        // Thicker when colder, and below the 1e7 Pa s the GPU's fixed-point sums are sized for (ADR 0045).
        if curve[0] && !(m.viscosity_cold_pa_s >= m.viscosity_pa_s && m.viscosity_cold_pa_s <= 1e7) {
            return fail(format!("viscosity_cold_pa_s = {} is out of range", m.viscosity_cold_pa_s));
        }
        if curve[0] && !(m.temperature_cold_c < m.temperature_c && m.temperature_cold_c > -273.0) {
            return fail(format!("temperature_cold_c = {} is out of range", m.temperature_cold_c));
        }
        // Rate-dependent viscosity (ADR 0077): all three keys or none; the sheared viscosity inside the GPU's sums, the
        // exponent small enough to multiply out.
        let rate = ["viscosity_sheared_pa_s", "shear_rate_critical_per_s", "shear_exponent"].map(|key| named.is_some_and(|r| r.contains_key(key)));
        if rate.iter().any(|&h| h) && !rate.iter().all(|&h| h) {
            return fail("viscosity_sheared_pa_s, shear_rate_critical_per_s and shear_exponent go together".into());
        }
        if rate[0] && !(m.viscosity_sheared_pa_s > 0.0 && m.viscosity_sheared_pa_s <= 1e7) {
            return fail(format!("viscosity_sheared_pa_s = {} is out of range", m.viscosity_sheared_pa_s));
        }
        if rate[0] && !(m.shear_rate_critical_per_s > 0.0 && m.shear_rate_critical_per_s.is_finite()) {
            return fail(format!("shear_rate_critical_per_s = {} is out of range", m.shear_rate_critical_per_s));
        }
        if rate[0] && !(1..=8).contains(&m.shear_exponent) {
            return fail(format!("shear_exponent = {} is out of range", m.shear_exponent));
        }
        // Film boiling (ADR 0077): a liquid with a boiling point, a coefficient no faster than nucleate boiling.
        if !(m.film_w_m2_k >= 0.0 && m.film_w_m2_k <= 1e5) {
            return fail(format!("film_w_m2_k = {} is out of range", m.film_w_m2_k));
        }
        if m.film_w_m2_k > 0.0 && m.boil_c.is_none() {
            return fail("film_w_m2_k needs a boiling point".into());
        }
        if m.absorption_per_m < 0.0 || !m.absorption_per_m.is_finite() {
            return fail(format!("absorption_per_m = {} is out of range", m.absorption_per_m));
        }
        if m.source.trim().is_empty() {
            return fail("source is empty: every measured constant has one".into());
        }
    }
    let named = |k: usize, key: &str| rows.get(k).and_then(|r| r.as_table()).is_some_and(|r| r.contains_key(key));
    crate::phase::check(materials, named)
}
