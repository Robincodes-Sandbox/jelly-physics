//! The material contract (ADR 0043): which keys a row of each family must have and may have, and the ranges they
//! must fall in. A row that breaks it is refused at load, naming the material and the key.

use crate::{Family, LoadError, Material};

/// Every row has these.
const COMMON: &[&str] =
    &["name", "family", "density_kg_m3", "colour_rgb", "colour_spread", "specific_heat_j_kg_k", "conductivity_w_m_k", "emissivity", "temperature_c", "source"];

/// Every row may have these: the impact columns (ADR 0066).
const IMPACT: &[&str] = &["resist_pa", "resist_linear_pa_s_m", "resist_drag", "compressive_strength_pa", "toughness_j_m3", "jam_speed_m_s"];

/// Per family: the keys it must have, then the ones it may.
fn keys(family: Family) -> (&'static [&'static str], &'static [&'static str]) {
    match family {
        Family::Liquid => (
            &["viscosity_pa_s", "deep_rgb"],
            &["absorption_per_m", "viscosity_cold_pa_s", "temperature_cold_c", "melt_c", "latent_j_kg", "frozen", "boil_c", "vapour_latent_j_kg", "vapour"],
        ),
        Family::Granular => (
            &["friction_angle_deg", "cohesion_pa", "youngs_modulus_pa", "poisson_ratio"],
            &["melted", "impact_pa", "soluble_in", "solubility_kg_kg", "diffusivity_m2_s", "grain_m", "crystal_density_kg_m3", "solution_density_kg_m3"],
        ),
        Family::Solid => (&["friction_angle_deg", "restitution"], &["melted", "impact_pa", "debris"]),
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
            if !COMMON.contains(&key.as_str()) && !IMPACT.contains(&key.as_str()) && !must.contains(&key.as_str()) && !may.contains(&key.as_str()) {
                return fail(format!("{key} has no reader in the {:?} family", m.family).to_lowercase());
            }
        }
        let ranges: [(&str, f32, bool); 12] = [
            ("density_kg_m3", m.density_kg_m3, m.density_kg_m3 > 0.0),
            ("colour_spread", m.colour_spread, (0.0..1.0).contains(&m.colour_spread)),
            ("viscosity_pa_s", m.viscosity_pa_s, m.family != Family::Liquid || m.viscosity_pa_s > 0.0),
            ("friction_angle_deg", m.friction_angle_deg, m.family == Family::Liquid || (m.friction_angle_deg > 0.0 && m.friction_angle_deg < 90.0)),
            ("cohesion_pa", m.cohesion_pa, m.cohesion_pa >= 0.0),
            ("youngs_modulus_pa", m.youngs_modulus_pa, m.family != Family::Granular || m.youngs_modulus_pa > 0.0),
            ("poisson_ratio", m.poisson_ratio, (0.0..0.5).contains(&m.poisson_ratio)),
            ("restitution", m.restitution, (0.0..=1.0).contains(&m.restitution)),
            ("specific_heat_j_kg_k", m.specific_heat_j_kg_k, m.specific_heat_j_kg_k > 0.0),
            ("conductivity_w_m_k", m.conductivity_w_m_k, m.conductivity_w_m_k > 0.0),
            ("emissivity", m.emissivity, (0.0..=1.0).contains(&m.emissivity)),
            // Above absolute zero; below where any of these is not vapour.
            ("temperature_c", m.temperature_c, m.temperature_c > -273.0 && m.temperature_c < 3000.0),
        ];
        if let Some((key, v, _)) = ranges.iter().find(|r| !r.2 || !r.1.is_finite()) {
            return fail(format!("{key} = {v} is out of range"));
        }
        // Impact (ADR 0064): a non-negative strength; debris names a grain in the table.
        if !(m.impact_pa >= 0.0 && m.impact_pa.is_finite()) {
            return fail(format!("impact_pa = {} is out of range", m.impact_pa));
        }
        // Impacts by force (ADR 0066): every column finite and non-negative; only what flows resists nothing.
        let impact = [
            ("resist_pa", m.resist_pa),
            ("resist_linear_pa_s_m", m.resist_linear_pa_s_m),
            ("resist_drag", m.resist_drag),
            ("compressive_strength_pa", m.compressive_strength_pa),
            ("toughness_j_m3", m.toughness_j_m3),
            ("jam_speed_m_s", m.jam_speed_m_s),
        ];
        if let Some((key, v)) = impact.iter().find(|(_, v)| !(v.is_finite() && *v >= 0.0)) {
            return fail(format!("{key} = {v} is out of range"));
        }
        if let Some(d) = &m.debris
            && !materials.iter().any(|o| &o.name == d && o.family == Family::Granular)
        {
            return fail(format!("debris names {d}, which is not a grain in the table"));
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
