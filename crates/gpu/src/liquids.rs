//! The liquids the GPU solver takes (ADR 0037): each by its density relative to a reference liquid's, which the
//! projection weighs its faces by. Those thin enough that the CPU solves no viscosity for them; the viscous ones wait
//! for an implicit viscosity solve on the GPU.

use crate::Part;
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::World;

pub(crate) struct Liquids {
    /// Per material id: the density relative to the reference less one, for the liquids taken; None otherwise.
    excess: Vec<Option<f32>>,
    /// The reference liquid, whose density the potential is scaled to: water, else the first liquid taken.
    pub reference: u16,
}

impl Liquids {
    pub fn new(table: &Table, settings: &Settings) -> Liquids {
        let thin = |id: u16| {
            table.get(MaterialId(id)).filter(|m| m.family == Family::Liquid && m.viscosity_pa_s < settings.matter.viscosity_min_pa_s)
        };
        let ids = 1..=table.len() as u16;
        let reference = table.id("water").map(|m| m.0).filter(|&w| thin(w).is_some()).or_else(|| ids.clone().find(|&m| thin(m).is_some())).unwrap_or(0);
        let rho_ref = thin(reference).map_or(1.0, |m| m.density_kg_m3);
        let excess = (0..=table.len() as u16).map(|id| thin(id).map(|m| m.density_kg_m3 / rho_ref - 1.0)).collect();
        Liquids { excess, reference }
    }

    /// The particle's material word and density excess for `material`, zero meaning the reference; None where the GPU
    /// does not take it.
    pub fn of(&self, material: u16) -> Option<(u32, f32)> {
        let m = if material == 0 { self.reference } else { material };
        self.excess.get(m as usize).copied().flatten().map(|d| (u32::from(m), d))
    }

    /// The world's particles as the solver holds them; any the GPU does not take is refused.
    pub fn parts_of(&self, world: &World) -> Result<Vec<Part>, String> {
        let pa = &world.particles;
        (0..pa.len())
            .map(|k| {
                let (m, d) = self.of(pa.material[k]).ok_or("the GPU solver takes water, brine and oil; viscous liquids and grains run on the CPU")?;
                Ok(Part { x: [pa.x_m[k], pa.y_m[k]], v: [pa.vx_m_s[k], pa.vy_m_s[k]], cu: [pa.cux[k], pa.cuy[k]], cv: [pa.cvx[k], pa.cvy[k]], m, d })
            })
            .collect()
    }
}
