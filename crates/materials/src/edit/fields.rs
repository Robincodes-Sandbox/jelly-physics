//! The editable keys of a material row (pixel-game-4#229): each key's kind, the group the struct's doc comments put it
//! in, its unit as the key's name spells it, and the slider a viewer may show where the range is clear. The ranges a
//! value must fall in are the contract's (`contract.rs`) and the editor's sanity checks (`edit.rs`), not these.

/// What a key holds, as the TOML row writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Float,
    Int,
    /// Three bytes, `[r, g, b]`.
    Rgb,
    /// A string: another row's name, or the source.
    Text,
    /// One of a fixed set of words.
    Choice(&'static [&'static str]),
    /// `true` or `false`.
    Bool,
    /// An inline table, `{ part = value, ... }`, of these parts (pore water and wetting, pixel-game-4#160, #193).
    Table(&'static [Field]),
}

/// A slider over a clear range: linear from `lo` to `hi` in `steps`, or logarithmic between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slider {
    None,
    Lin { lo: f64, hi: f64, steps: u32 },
    Log { lo: f64, hi: f64, steps: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub key: &'static str,
    pub kind: Kind,
    pub group: &'static str,
    pub unit: &'static str,
    /// The range a value must fall in, as the panel says it; empty where any value of the kind will do.
    pub range: &'static str,
    pub slider: Slider,
}

const fn f(key: &'static str, group: &'static str, unit: &'static str, range: &'static str, slider: Slider) -> Field {
    Field { key, kind: Kind::Float, group, unit, range, slider }
}
const fn t(key: &'static str, group: &'static str, range: &'static str) -> Field {
    Field { key, kind: Kind::Text, group, unit: "", range, slider: Slider::None }
}
const N: Slider = Slider::None;
const fn lin(lo: f64, hi: f64, steps: u32) -> Slider {
    Slider::Lin { lo, hi, steps }
}

/// The groups in the order a panel shows them.
pub const GROUPS: [&str; 9] = ["mechanics", "grains", "compaction", "pores", "viscosity", "heat", "phase", "look", "record"];

pub const VAPOURS: &[&str] = &["steam", "fuel", "nitrogen"];

/// The parts of `pore` (pore.rs `Pores`), each required.
const PORE: &[Field] = &[
    f("porosity", "pores", "", "over 0 to 0.9, above residual", N),
    f("residual", "pores", "", "0 to under porosity", N),
    f("vg_alpha_per_m", "pores", "1/m", "over 0 to 100", N),
    f("vg_n", "pores", "", "over 1 to 10", N),
    f("suction_m", "pores", "m", "over 0 to 2", N),
];
/// The parts of `wetting` (pore.rs `Wetting`); the stain's two are optional.
const WETTING: &[Field] = &[
    f("surface_tension_n_m", "pores", "N/m", "over 0 to 1", N),
    f("contact_angle_deg", "pores", "deg", "0 to 180; over 90 never enters", N),
    Field { key: "stain_rgb", kind: Kind::Rgb, group: "pores", unit: "rgb", range: "optional", slider: N },
    f("stain", "pores", "", "0 to 1, optional", N),
];

/// Every key of `Material` but `name`, `family` and the derived `phase`, grouped as its doc comments group them.
pub const FIELDS: &[Field] = &[
    f("density_kg_m3", "mechanics", "kg/m3", "0.5 to 23000 (steam is 0.598, osmium 22590)", N),
    f("friction_angle_deg", "mechanics", "deg", "over 0, under 90", lin(0.0, 88.0, 44)),
    f("cohesion_pa", "mechanics", "Pa", "0 or more", N),
    Field { key: "dry_powder", kind: Kind::Bool, group: "grains", unit: "", range: "loose when moving rapidly and dry", slider: N },
    f("youngs_modulus_pa", "mechanics", "Pa", "over 0, at most 1.2e12 (diamond)", N),
    f("poisson_ratio", "mechanics", "", "0 to under 0.5", lin(0.0, 0.48, 24)),
    f("restitution", "mechanics", "", "0 to 1", lin(0.0, 1.0, 20)),
    f("impact_pa", "mechanics", "J/m3", "0 or more; 0 an impact passes through", N),
    f("crater_pa", "mechanics", "J/m3", "0 or more; 0 for impact_pa", N),
    f("sparks_per_hit", "mechanics", "", "0 to 20", lin(0.0, 20.0, 20)),
    f("target_resistance_pa", "mechanics", "Pa", "0 or more; 0 a round does not bore it", N),
    t("debris", "mechanics", "a grain in the table"),
    Field { key: "protected", kind: Kind::Bool, group: "mechanics", unit: "", range: "solid removable only by an explicit edit", slider: N },
    Field { key: "loosens", kind: Kind::Bool, group: "mechanics", unit: "", range: "with a debris", slider: N },
    f("grain_diameter_m", "grains", "m", "0 with particle_density, or over 0 to 0.1", N),
    f("particle_density_kg_m3", "grains", "kg/m3", "0 with grain_diameter, or at least the bulk density", N),
    f("permeability_m2", "grains", "m2", "over 0, under 1e-5", Slider::Log { lo: 1e-18, hi: 1e-6, steps: 24 }),
    t("carries", "grains", "a grain in the table"),
    f("carries_share", "grains", "", "over 0 to 0.8, with carries", lin(0.0, 0.8, 16)),
    t("soluble_in", "grains", "a liquid in the table"),
    f("solubility_kg_kg", "grains", "kg/kg", "over 0, with soluble_in", N),
    f("diffusivity_m2_s", "grains", "m2/s", "over 0, with soluble_in", N),
    f("grain_m", "grains", "m", "over 0, with soluble_in", N),
    f("crystal_density_kg_m3", "grains", "kg/m3", "over 0, with soluble_in", N),
    f("solution_density_kg_m3", "grains", "kg/m3", "over 0, with soluble_in", N),
    f("void_ratio", "compaction", "", "the four together, each over 0", N),
    f("compression_index", "compaction", "", "the four together; 0 all four, it does not compact", N),
    f("compression_stress_pa", "compaction", "Pa", "the four together, each over 0", N),
    f("dense_density_kg_m3", "compaction", "kg/m3", "the four together, denser than density_kg_m3", N),
    Field { key: "pore", kind: Kind::Table(PORE), group: "pores", unit: "", range: "a grain's pore water; unset holds none", slider: N },
    Field { key: "wetting", kind: Kind::Table(WETTING), group: "pores", unit: "", range: "a liquid's; unset never enters pores", slider: N },
    f("viscosity_pa_s", "viscosity", "Pa s", "over 0, at most 1e7 (the GPU's sums)", Slider::Log { lo: 1e-4, hi: 1e7, steps: 22 }),
    f("viscosity_cold_pa_s", "viscosity", "Pa s", "at least viscosity_pa_s, at most 1e7", N),
    f("temperature_cold_c", "viscosity", "C", "below temperature_c, above -273", N),
    f("viscosity_sheared_pa_s", "viscosity", "Pa s", "over 0, at most 1e7", N),
    f("shear_rate_critical_per_s", "viscosity", "1/s", "over 0", N),
    Field { key: "shear_exponent", kind: Kind::Int, group: "viscosity", unit: "", range: "1 to 8", slider: lin(1.0, 8.0, 7) },
    f("specific_heat_j_kg_k", "heat", "J/kg K", "over 0, at most 15000 (hydrogen's 14300 is the most)", N),
    f("conductivity_w_m_k", "heat", "W/m K", "over 0, at most 2500 (diamond)", N),
    f("emissivity", "heat", "", "0 to 1", lin(0.0, 1.0, 20)),
    f("temperature_c", "heat", "C", "above -273, under 3000", N),
    f("expansion_per_k", "heat", "1/K", "0 to under 0.002", lin(0.0, 0.0019, 19)),
    f("film_w_m2_k", "heat", "W/m2 K", "0 to 1e5, with a boiling point", N),
    f("melt_c", "phase", "C", "above -273, under 3000", N),
    f("latent_j_kg", "phase", "J/kg", "over 0", N),
    t("frozen", "phase", "a grain or solid row with melted naming this one"),
    t("melted", "phase", "a liquid row with frozen"),
    f("boil_c", "phase", "C", "above the melting point", N),
    f("vapour_latent_j_kg", "phase", "J/kg", "over 0, with boil_c and vapour", N),
    Field { key: "vapour", kind: Kind::Choice(VAPOURS), group: "phase", unit: "", range: "steam, fuel or nitrogen", slider: N },
    Field { key: "colour_rgb", kind: Kind::Rgb, group: "look", unit: "rgb", range: "", slider: N },
    Field { key: "deep_rgb", kind: Kind::Rgb, group: "look", unit: "rgb", range: "", slider: N },
    f("absorption_per_m", "look", "1/m", "0 or more", N),
    f("colour_spread", "look", "", "0 to under 1", lin(0.0, 0.95, 19)),
    t("source", "record", "not empty"),
];

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key the contract lets a row name is a field here, and nothing else is.
    #[test]
    fn fields_are_the_contract_keys() {
        use crate::Family;
        let mut keys: Vec<&str> = Vec::new();
        for fam in [Family::Solid, Family::Liquid, Family::Granular] {
            let (must, may) = crate::contract::keys(fam);
            keys.extend(crate::contract::COMMON.iter().chain(must).chain(may).copied());
        }
        keys.retain(|k| *k != "name" && *k != "family");
        keys.sort();
        keys.dedup();
        let mut ours: Vec<&str> = FIELDS.iter().map(|f| f.key).collect();
        ours.sort();
        assert_eq!(keys, ours);
        assert!(FIELDS.iter().all(|f| GROUPS.contains(&f.group)));
    }
}
