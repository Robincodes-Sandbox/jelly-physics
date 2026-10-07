//! The materials the GPU solver takes (ADR 0037, ADR 0038): the liquids thin enough that the CPU solves no viscosity
//! for them, and the grains. Each by its density relative to a reference liquid's, which the projection weighs its
//! faces by. The viscous liquids wait for an implicit viscosity solve on the GPU.

use crate::Part;
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::World;

/// The draw of a spawned particle's colour seed, as the CPU's commands draw it.
const PURPOSE_COLOUR: u32 = 1;

/// A particle's material word: the material below, its colour seed in bits 16 to 23 (ADR 0038).
pub(crate) fn word(material: u32, seed: u8) -> u32 {
    material | u32::from(seed) << 16
}

/// The colour seed of the `n`th particle spawned on the GPU path.
pub(crate) fn seed(n: u64) -> u8 {
    jp_base::rng::random_u64(0, n, 0, PURPOSE_COLOUR) as u8
}

pub(crate) struct Taken {
    /// Per material id: the density relative to the reference less one, for the materials taken; None otherwise.
    excess: Vec<Option<f32>>,
    /// Per material id: whether it is a grain.
    granular: Vec<bool>,
    /// The reference liquid, whose density the potential is scaled to: water, else the first liquid taken.
    pub reference: u16,
}

impl Taken {
    pub fn new(table: &Table, settings: &Settings) -> Taken {
        let thin = |id: u16| {
            table.get(MaterialId(id)).filter(|m| m.family == Family::Liquid && m.viscosity_pa_s < settings.matter.viscosity_min_pa_s)
        };
        let grain = |id: u16| table.get(MaterialId(id)).filter(|m| m.family == Family::Granular);
        let ids = 1..=table.len() as u16;
        let reference = table.id("water").map(|m| m.0).filter(|&w| thin(w).is_some()).or_else(|| ids.clone().find(|&m| thin(m).is_some())).unwrap_or(0);
        let rho_ref = thin(reference).map_or(1.0, |m| m.density_kg_m3);
        let all = 0..=table.len() as u16;
        let excess = all.clone().map(|id| thin(id).or_else(|| grain(id)).map(|m| m.density_kg_m3 / rho_ref - 1.0)).collect();
        let granular = all.map(|id| grain(id).is_some()).collect();
        Taken { excess, granular, reference }
    }

    /// The particle's material and density excess for `material`, zero meaning the reference; None where the GPU
    /// does not take it.
    pub fn of(&self, material: u16) -> Option<(u32, f32)> {
        let m = if material == 0 { self.reference } else { material };
        self.excess.get(m as usize).copied().flatten().map(|d| (u32::from(m), d))
    }

    /// Whether a particle's material word is a grain's.
    pub fn is_grain(&self, word: u32) -> bool {
        self.granular.get((word & 0xffff) as usize).copied().unwrap_or(false)
    }

    /// The grains as a bitmask of material ids, as the view tells them from liquids; ids over 31 are left out.
    pub fn grain_mask(&self) -> u32 {
        self.granular.iter().enumerate().filter(|&(id, &g)| g && id < 32).fold(0, |a, (id, _)| a | 1 << id)
    }

    /// The world's particles as the solver holds them; any the GPU does not take is refused.
    pub fn parts_of(&self, world: &World) -> Result<Vec<Part>, String> {
        let pa = &world.particles;
        (0..pa.len())
            .map(|k| {
                let (m, d) = self.of(pa.material[k]).ok_or("the GPU solver takes water, brine, oil and grains; viscous liquids run on the CPU")?;
                let m = word(m, pa.seed[k]);
                Ok(Part { x: [pa.x_m[k], pa.y_m[k]], v: [pa.vx_m_s[k], pa.vy_m_s[k]], cu: [pa.cux[k], pa.cuy[k]], cv: [pa.cvx[k], pa.cvy[k]], m, d })
            })
            .collect()
    }
}
