//! Physical sanity for an edited table (pixel-game-4#229): bounds the contract leaves open because every built-in row
//! is well inside them, which a hand-typed value need not be. Each is a property of real matter, sourced, and the
//! built-in table passes them all (`edit::tests::builtin_is_sane`).

use crate::{Family, LoadError, Table};

/// Lightest row, kg/m3: water vapour at 100 C and 1 atm, 0.598 (the steam row, a palette entry whose pour writes
/// vapour into the air grid, pixel-game-4#252), rounded down. Lighter than that is no gas the box names.
const DENSITY_LO_KG_M3: f32 = 0.5;
/// Densest: osmium, 22590 kg/m3 (CRC Handbook), rounded up.
const DENSITY_HI_KG_M3: f32 = 23000.0;
/// Stiffest: diamond, Young's modulus about 1.05e12 to 1.2e12 Pa (Klein and Cardinale 1993).
const YOUNGS_HI_PA: f32 = 1.2e12;
/// Largest specific heat of any substance: hydrogen gas, 14300 J/kg K (CRC Handbook), rounded up.
const SPECIFIC_HEAT_HI_J_KG_K: f32 = 15000.0;
/// Most conductive: diamond, about 2200 W/m K at room temperature (CRC Handbook), rounded up.
const CONDUCTIVITY_HI_W_M_K: f32 = 2500.0;
/// The thickest liquid the GPU's fixed-point viscous sums are sized for, Pa s (ADR 0045; the contract holds the cold
/// and sheared ends to it, and this holds the hot end).
const VISCOSITY_HI_PA_S: f32 = 1e7;

pub(crate) fn check(table: &Table) -> Result<(), LoadError> {
    for m in &table.materials {
        let fail = |what: String| Err(LoadError(format!("materials: {}: {what}", m.name)));
        if !(DENSITY_LO_KG_M3..=DENSITY_HI_KG_M3).contains(&m.density_kg_m3) {
            return fail(format!("density_kg_m3 = {} is outside {DENSITY_LO_KG_M3} to {DENSITY_HI_KG_M3} (steam to osmium)", m.density_kg_m3));
        }
        if m.family == Family::Liquid && m.viscosity_pa_s > VISCOSITY_HI_PA_S {
            return fail(format!("viscosity_pa_s = {} is over {VISCOSITY_HI_PA_S:e}, the most the GPU's sums hold", m.viscosity_pa_s));
        }
        if m.youngs_modulus_pa > YOUNGS_HI_PA {
            return fail(format!("youngs_modulus_pa = {:e} is stiffer than diamond ({YOUNGS_HI_PA:e})", m.youngs_modulus_pa));
        }
        if m.specific_heat_j_kg_k > SPECIFIC_HEAT_HI_J_KG_K {
            return fail(format!("specific_heat_j_kg_k = {} is over {SPECIFIC_HEAT_HI_J_KG_K} (hydrogen's is 14300)", m.specific_heat_j_kg_k));
        }
        if m.conductivity_w_m_k > CONDUCTIVITY_HI_W_M_K {
            return fail(format!("conductivity_w_m_k = {} is over {CONDUCTIVITY_HI_W_M_K} (diamond's is about 2200)", m.conductivity_w_m_k));
        }
        if m.particle_density_kg_m3 > 0.0 && m.particle_density_kg_m3 < m.density_kg_m3 {
            return fail(format!(
                "particle_density_kg_m3 = {} is under the bulk density_kg_m3 = {}; a grain is denser than its packed heap",
                m.particle_density_kg_m3, m.density_kg_m3
            ));
        }
        if let Some(boil) = m.boil_c.filter(|b| m.frozen.is_some() && *b <= m.melt_c) {
            return fail(format!("boil_c = {boil} is not above melt_c; a liquid boils hotter than it freezes"));
        }
    }
    Ok(())
}
