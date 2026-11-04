//! Phase change (ADR 0048): a liquid and the row it freezes to share one enthalpy curve. Each row's enthalpy is J/kg
//! of itself from 20 C; temperature rises with it at the row's specific heat, except across a plateau at the melting
//! point `latent_j_kg` wide, where it holds. A particle changes row at the plateau's far end only: the liquid freezes
//! below the plateau, the solid melts above it, so a particle on the plateau keeps the form it came in.
//!
//! Mass is kept through a change (pixel-game-4#149), so the curves of a pair are one curve in J/kg: both rows' plateaus
//! have the same ends and a kg of solid takes the liquid's latent heat per kg. A pixel's mass is its row's density times
//! the pixel's volume, so a particle that changes form takes the other row's mass and the GPU retires the share of the
//! particles a denser form does not need (heat.wgsl `hand_back`, `ratio` below). Into a less dense form (water to ice)
//! nothing can be added, so the mass falls by the ratio.

use crate::{AMBIENT_C, Family, LoadError, Material, MaterialId};

/// A row's place on its curve. Without a pair: the plateau is a point at 20 C and enthalpy 0, so T = 20 + h / c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phase {
    pub melt_c: f32,
    /// The plateau's ends, J/kg of this row.
    pub h_lo: f32,
    pub h_hi: f32,
    /// The row a particle becomes below `h_lo` (a liquid's frozen form), and above `h_hi` (a solid's melted form).
    pub lo_to: Option<MaterialId>,
    pub hi_to: Option<MaterialId>,
    /// This row's density over the other's: the share of the particles that stay when it changes form, if under 1.
    pub ratio: f32,
}

impl Default for Phase {
    fn default() -> Phase {
        Phase { melt_c: AMBIENT_C, h_lo: 0.0, h_hi: 0.0, lo_to: None, hi_to: None, ratio: 1.0 }
    }
}

impl Material {
    /// Temperature C at enthalpy `h_j_kg` from 20 C.
    pub fn temperature_at(&self, h_j_kg: f32) -> f32 {
        let p = &self.phase;
        let t = p.melt_c + (h_j_kg - h_j_kg.clamp(p.h_lo, p.h_hi)) / self.specific_heat_j_kg_k;
        // Past the boiling point, a plateau as wide as the latent heat of vaporising (ADR 0057), as heat.wgsl's `temp`.
        match self.boil_c {
            Some(b) if self.vapour_latent_j_kg > 0.0 && t > b => b + (t - b - self.vapour_latent_j_kg / self.specific_heat_j_kg_k).max(0.0),
            _ => t,
        }
    }

    /// Enthalpy J/kg from 20 C at temperature `t_c`; at the melting point, the end of the plateau this form keeps.
    pub fn enthalpy_at(&self, t_c: f32) -> f32 {
        let p = &self.phase;
        let dt = t_c - p.melt_c;
        let end = if dt < 0.0 || (dt == 0.0 && p.hi_to.is_some()) { p.h_lo } else { p.h_hi };
        end + self.specific_heat_j_kg_k * dt
    }
}

/// Fills each row's `phase` from the pairs the rows name; `check` has passed.
pub(crate) fn derive(rows: &mut [Material]) {
    let id = |rows: &[Material], name: &str| rows.iter().position(|m| m.name == name);
    for k in 0..rows.len() {
        let Some(s) = rows[k].frozen.as_deref().and_then(|n| id(rows, n)) else { continue };
        let (l, sol) = (&rows[k], &rows[s]);
        let h_m = l.specific_heat_j_kg_k * (l.melt_c - AMBIENT_C);
        let r = l.density_kg_m3 / sol.density_kg_m3;
        let (lo, hi) = (h_m - l.latent_j_kg, h_m);
        let melt = l.melt_c;
        rows[k].phase = Phase { melt_c: melt, h_lo: lo, h_hi: hi, lo_to: Some(MaterialId(s as u16 + 1)), hi_to: None, ratio: r };
        rows[s].phase = Phase { melt_c: melt, h_lo: lo, h_hi: hi, lo_to: None, hi_to: Some(MaterialId(k as u16 + 1)), ratio: 1.0 / r };
        // Other solids that melt into this liquid (sand into molten glass, which freezes to glass): the same plateau in
        // their own units, but no way back to them, since the liquid freezes into `frozen` only.
        let name = rows[k].name.clone();
        for x in 0..rows.len() {
            if x == s || rows[x].melted.as_deref() != Some(name.as_str()) {
                continue;
            }
            let rx = rows[k].density_kg_m3 / rows[x].density_kg_m3;
            rows[x].phase = Phase { melt_c: melt, h_lo: lo, h_hi: hi, lo_to: None, hi_to: Some(MaterialId(k as u16 + 1)), ratio: 1.0 / rx };
        }
    }
}

/// The pair's rules: a liquid with `frozen` names a granular or solid row with `melted` naming it back, and has a
/// melting point and a latent heat; the solid takes both from it.
pub(crate) fn check(rows: &[Material], named: impl Fn(usize, &str) -> bool) -> Result<(), LoadError> {
    for (k, m) in rows.iter().enumerate() {
        let fail = |what: String| Err(LoadError(format!("materials: {}: {what}", m.name)));
        let has = ["melt_c", "latent_j_kg", "frozen"].map(|key| named(k, key));
        if has.iter().any(|&h| h) && !has.iter().all(|&h| h) {
            return fail("melt_c, latent_j_kg and frozen go together".into());
        }
        if let Some(n) = &m.frozen {
            let Some(s) = rows.iter().find(|o| &o.name == n) else { return fail(format!("frozen = {n} names no row")) };
            if s.family == Family::Liquid || s.melted.as_deref() != Some(m.name.as_str()) {
                return fail(format!("frozen = {n} needs a granular or solid row with melted = \"{}\"", m.name));
            }
            if !(m.latent_j_kg > 0.0 && m.latent_j_kg.is_finite()) {
                return fail(format!("latent_j_kg = {} is out of range", m.latent_j_kg));
            }
            if !(m.melt_c > -273.0 && m.melt_c < 3000.0) {
                return fail(format!("melt_c = {} is out of range", m.melt_c));
            }
            if s.temperature_c > m.melt_c || m.temperature_c < m.melt_c {
                return fail(format!(
                    "spawns as a liquid at {} C and its frozen form at {} C across a melting point of {} C",
                    m.temperature_c, s.temperature_c, m.melt_c
                ));
            }
        }
        if let Some(n) = &m.melted
            && !rows.iter().any(|o| &o.name == n && o.frozen.is_some() && (o.frozen.as_deref() == Some(m.name.as_str()) || m.frozen.is_none()))
        {
            return fail(format!("melted = {n} needs a liquid row with frozen, naming this row unless this row only melts"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::Table;

    #[test]
    fn water_and_ice_share_a_curve() {
        let t = Table::builtin().unwrap();
        let (w, i) = (t.get(t.id("water").unwrap()).unwrap(), t.get(t.id("ice").unwrap()).unwrap());
        assert_eq!(w.phase.lo_to, t.id("ice"));
        assert_eq!(i.phase.hi_to, t.id("water"));
        // 20 C water is enthalpy 0; 0 C water sits at the top of the plateau, 0 C ice at the bottom.
        assert_eq!(w.enthalpy_at(20.0), 0.0);
        assert_eq!(w.temperature_at(0.0), 20.0);
        assert!((w.enthalpy_at(0.0) - w.specific_heat_j_kg_k * -20.0).abs() < 1e-3);
        assert!((w.enthalpy_at(0.0) - w.phase.h_lo - w.latent_j_kg).abs() < 1.0);
        assert_eq!(i.enthalpy_at(0.0), i.phase.h_lo);
        // Across the plateau the temperature holds.
        for f in [0.0, 0.3, 1.0] {
            assert_eq!(w.temperature_at(w.phase.h_lo + f * (w.phase.h_hi - w.phase.h_lo)), 0.0);
        }
        // Mass is kept through the change, so the same J/kg on both sides of either end, and a share of the particles stays.
        assert_eq!(w.phase.h_lo, i.phase.h_lo);
        assert_eq!(w.phase.h_hi, i.phase.h_hi);
        assert!((i.phase.ratio - 917.0 / 1000.0).abs() < 1e-6);
        assert!((w.phase.ratio - 1000.0 / 917.0).abs() < 1e-6);
        // Ice below the plateau warms at its own specific heat.
        assert!((i.temperature_at(i.phase.h_lo - 2100.0) + 1.0).abs() < 1e-4);
        assert!((i.temperature_at(i.spawn_enthalpy_j_kg()) - i.temperature_c).abs() < 1e-3);
        // A row without a pair: T = 20 + h / c.
        let sand = t.get(t.id("gravel").unwrap()).unwrap();
        assert_eq!(sand.temperature_at(sand.specific_heat_j_kg_k * 5.0), 25.0);
        assert_eq!(sand.enthalpy_at(25.0), sand.specific_heat_j_kg_k * 5.0);
    }

    /// Sand melts into molten glass, which freezes to glass, not back to sand (pixel-game-4#135).
    #[test]
    fn sand_melts_to_glass() {
        let t = Table::builtin().unwrap();
        let get = |n: &str| t.get(t.id(n).unwrap()).unwrap();
        let (sand, melt, glass) = (get("sand"), get("molten glass"), get("glass"));
        assert_eq!(sand.phase.hi_to, t.id("molten glass"));
        assert_eq!(sand.phase.lo_to, None);
        assert_eq!(melt.phase.lo_to, t.id("glass"));
        assert_eq!(glass.phase.hi_to, t.id("molten glass"));
        assert_eq!(melt.phase.melt_c, 1700.0);
        assert_eq!(sand.phase.melt_c, 1700.0);
        // Sand stays solid up to the melting point, then holds there for the latent heat, per kg of itself.
        assert!((sand.temperature_at(sand.phase.h_lo - 830.0) - 1699.0).abs() < 1e-2);
        assert_eq!(sand.temperature_at(sand.phase.h_lo + 0.4 * (sand.phase.h_hi - sand.phase.h_lo)), 1700.0);
        let l = sand.phase.h_hi - sand.phase.h_lo;
        assert!((l - melt.latent_j_kg).abs() < 1e-4 * l, "{l}");
        // The same J/kg either side of the change, both ways in, and the share of the particles that stay is the mass kept.
        assert_eq!(sand.phase.h_hi, melt.phase.h_hi);
        assert_eq!(melt.phase.h_lo, glass.phase.h_lo);
        assert!((sand.phase.ratio - 1600.0 / 2350.0).abs() < 1e-6);
        assert!((melt.phase.ratio - 2350.0 / 2500.0).abs() < 1e-6);
        // Spawn: sand at 20 C below the plateau, molten glass above it, glass at 20 C.
        assert!((sand.temperature_at(sand.spawn_enthalpy_j_kg()) - 20.0).abs() < 1e-2);
        assert!((melt.temperature_at(melt.spawn_enthalpy_j_kg()) - 1800.0).abs() < 1e-2);
        assert!((glass.temperature_at(glass.spawn_enthalpy_j_kg()) - 20.0).abs() < 1e-2);
        // Density: glass 2500, the liquid between the sand's bulk and glass.
        assert_eq!(glass.density_kg_m3, 2500.0);
        // The heat tool reaches the melting point with room above.
        assert!(crate::Settings::builtin().unwrap().heat.tool_max_c >= 2000.0);
    }

    /// Snow melts to water at the same point and latent heat as ice, mass kept (pixel-game-4#150).
    #[test]
    fn snow_melts_to_water() {
        let t = Table::builtin().unwrap();
        let get = |n: &str| t.get(t.id(n).unwrap()).unwrap();
        let (snow, water, ice) = (get("snow"), get("water"), get("ice"));
        assert_eq!(snow.phase.hi_to, t.id("water"));
        assert_eq!(snow.phase.lo_to, None);
        assert_eq!(water.phase.lo_to, t.id("ice"));
        assert_eq!(snow.phase.melt_c, 0.0);
        assert!((snow.temperature_at(snow.spawn_enthalpy_j_kg()) + 5.0).abs() < 1e-2);
        let l = snow.phase.h_hi - snow.phase.h_lo;
        assert!((l - 334_000.0).abs() < 1e-3 * l, "{l}");
        assert!((snow.phase.ratio - snow.density_kg_m3 / water.density_kg_m3).abs() < 1e-6);
        assert!(snow.phase.ratio < 0.5 && ice.phase.ratio > 0.9);
    }

    #[test]
    fn a_pair_must_name_each_other() {
        let src = crate::MATERIALS_TOML.replace("melted = \"water\"", "");
        let e = Table::parse(&src).unwrap_err();
        assert!(e.0.contains("frozen = ice"), "{e}");
    }
}
