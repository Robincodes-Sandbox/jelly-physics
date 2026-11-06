//! The materials the GPU solver takes (ADR 0037, ADR 0038, ADR 0039): the liquids, thin and viscous, and the grains.
//! Each by its density relative to a reference liquid's, which the projection weighs its faces by; the viscous ones
//! by their viscosity too.

use crate::Part;
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::World;

/// Bits of a material id on the GPU: the view's tags (`view.wgsl` `tagged`), the liquid bits of its flags (`LMAT_AT`),
/// the solvers' bitmasks and the crossing's tables (`cross.wgsl` `visc`, `tanphi`) all hold ids in this many bits.
/// Widening it means changing every one of those; the test at the foot of this file lists what a new id needs.
pub const MATERIAL_BITS: u32 = 6;
/// Material ids the GPU can tell apart.
pub const MATERIALS: usize = 1 << MATERIAL_BITS;

/// The most particles the view can tell apart: its tags (`view.wgsl` `tagged`) hold a particle's index plus one over the
/// material's `MATERIAL_BITS` bits in 32, so 26 bits of index. The largest world, ultra (density 3) at the biggest
/// scene, holds a few million particles, so this is a wide margin; `GpuMatter::build` refuses more.
pub const MAX_PARTICLES: u32 = (1 << (32 - MATERIAL_BITS)) - 2;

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
    /// Per material id: whether it changes form into a grain (ADR 0048), as a liquid freezes.
    freezes: Vec<bool>,
    /// Per material id: the grain it carries as beans (ADR 0086) and their share of its pixels.
    carries: Vec<Option<(u16, f32)>>,
    /// Per material id: how a nozzle lets it out, None for the plain stream; and whether its pieces are held soft
    /// (ADR 0100).
    pours: Vec<Option<jp_materials::gel::Pour>>,
    soft: Vec<bool>,
    /// The reference liquid, whose density the potential is scaled to: water, else the first thin liquid taken.
    pub reference: u16,
    /// The reference liquid's density, kg/m3.
    pub rho_ref: f32,
    /// Per material id: the viscosity the GPU solves for, Pa s; zero for thin liquids and grains.
    pub viscosity: Vec<f32>,
    /// Liquids from this viscosity up are solved for (`viscosity_min_pa_s`).
    pub viscosity_min: f32,
    /// Per material id: how the viscosity follows enthalpy (ADR 0045), as `Material::viscosity_curve` gives it, for
    /// the viscous liquids that have one.
    pub viscosity_curve: Vec<Option<(f32, f32, f32, f32)>>,
    /// Per material id: how the viscosity follows the shear rate (ADR 0077), [sheared over rest viscosity less one,
    /// one over the critical rate 1/s, the exponent, 0]; all zero where it does not.
    pub viscosity_rate: Vec<[f32; 4]>,
    /// The largest density relative to the reference among the viscous liquids.
    pub viscous_ratio_max: f32,
}

impl Taken {
    pub fn new(table: &Table, settings: &Settings) -> Taken {
        let min = settings.matter.viscosity_min_pa_s;
        let liquid = |id: u16| table.get(MaterialId(id)).filter(|m| m.family == Family::Liquid);
        let thin = |id: u16| liquid(id).filter(|m| m.viscosity_pa_s < min);
        let grain = |id: u16| table.get(MaterialId(id)).filter(|m| m.family == Family::Granular);
        let ids = 1..=table.len() as u16;
        let reference = table.id("water").map(|m| m.0).filter(|&w| thin(w).is_some()).or_else(|| ids.clone().find(|&m| thin(m).is_some())).unwrap_or(0);
        let rho_ref = thin(reference).map_or(1.0, |m| m.density_kg_m3);
        let all = 0..=table.len() as u16;
        let excess = all.clone().map(|id| liquid(id).or_else(|| grain(id)).map(|m| m.density_kg_m3 / rho_ref - 1.0)).collect();
        let granular = all.clone().map(|id| grain(id).is_some()).collect();
        let freezes =
            all.clone().map(|id| table.get(MaterialId(id)).and_then(|m| m.phase.lo_to.or(m.phase.hi_to)).is_some_and(|t| grain(t.0).is_some())).collect();
        let viscous = |id: u16| liquid(id).filter(|m| m.viscosity_pa_s >= min);
        let viscosity = all.clone().map(|id| viscous(id).map_or(0.0, |m| m.viscosity_pa_s)).collect();
        let viscosity_curve = all.clone().map(|id| viscous(id).and_then(|m| m.viscosity_curve())).collect();
        let viscosity_rate = all
            .clone()
            .map(|id| {
                viscous(id).filter(|m| m.shear_exponent > 0).map_or([0.0; 4], |m| {
                    [m.viscosity_sheared_pa_s / m.viscosity_pa_s - 1.0, 1.0 / m.shear_rate_critical_per_s, m.shear_exponent.min(8) as f32, 0.0]
                })
            })
            .collect();
        let carries = all.clone().map(|id| liquid(id).and_then(|m| Some((table.id(m.carries.as_deref()?)?.0, m.carries_share)))).collect();
        let pours = all.clone().map(|id| liquid(id).or_else(|| grain(id)).and_then(|m| m.pour)).collect();
        let soft = all.clone().map(|id| liquid(id).or_else(|| grain(id)).is_some_and(|m| m.piece.is_some())).collect();
        let viscous_ratio_max = all.filter_map(viscous).map(|m| m.density_kg_m3 / rho_ref).fold(1.0, f32::max);
        Taken { excess, granular, freezes, carries, pours, soft, reference, rho_ref, viscosity, viscosity_min: min, viscosity_curve, viscosity_rate, viscous_ratio_max }
    }

    /// Kinematic viscosity per material id below `MATERIALS`, m^2/s, as solved for: the viscous liquids' at their hot point,
    /// zero for thin liquids, grains and anything not taken.
    pub fn kinematic(&self) -> [f32; MATERIALS] {
        std::array::from_fn(|m| {
            let mu = self.viscosity.get(m).copied().unwrap_or(0.0);
            let rho = self.excess.get(m).copied().flatten().map_or(0.0, |d| (d + 1.0) * self.rho_ref);
            if mu > 0.0 && rho > 0.0 { mu / rho } else { 0.0 }
        })
    }

    /// The particle's material and density excess for `material`, zero meaning the reference; None where the GPU
    /// does not take it.
    pub fn of(&self, material: u16) -> Option<(u32, f32)> {
        let m = if material == 0 { self.reference } else { material };
        self.excess.get(m as usize).copied().flatten().map(|d| (u32::from(m), d))
    }

    /// The beans `material` carries (ADR 0086): their particle's material and density excess, and their share of the
    /// pour's pixels; None for a plain material.
    pub fn carried(&self, material: u16) -> Option<(u32, f32, f32)> {
        let (bean, share) = self.carries.get(self.of(material)?.0 as usize).copied().flatten()?;
        self.of(bean).map(|(m, d)| (m, d, share))
    }

    /// How a nozzle lets `material` out (ADR 0100), and whether its pieces are held soft; None for the plain stream.
    pub fn pour(&self, material: u16) -> Option<(jp_materials::gel::Pour, bool)> {
        let m = self.of(material)?.0 as usize;
        Some((self.pours.get(m).copied().flatten()?, self.is_soft(m as u32)))
    }

    /// Whether a particle's material word is a material whose pieces are held soft (ADR 0100).
    pub fn is_soft(&self, word: u32) -> bool {
        self.soft.get((word & 0xffff) as usize).copied().unwrap_or(false)
    }

    /// Whether a particle's material word is a viscous liquid's.
    pub fn is_viscous(&self, word: u32) -> bool {
        self.viscosity.get((word & 0xffff) as usize).is_some_and(|&mu| mu > 0.0)
    }

    /// Whether a particle's material word is a grain's.
    pub fn is_grain(&self, word: u32) -> bool {
        self.granular.get((word & 0xffff) as usize).copied().unwrap_or(false)
    }

    /// Whether a particle's material word changes form into a grain's when heat takes it past its plateau.
    pub fn freezes(&self, word: u32) -> bool {
        self.freezes.get((word & 0xffff) as usize).copied().unwrap_or(false)
    }

    /// The grains as a bitmask of material ids, as the view tells them from liquids: ids 0 to 31 in the first word,
    /// 32 to 63 in the second. Ids from `MATERIALS` up are left out (the test below fails first).
    pub fn grain_mask(&self) -> [u32; 2] {
        let mut mask = [0u32; 2];
        for (id, _) in self.granular.iter().enumerate().filter(|&(id, &g)| g && id < MATERIALS) {
            mask[id / 32] |= 1 << (id % 32);
        }
        mask
    }

    /// The world's particles as the solver holds them; any the GPU does not take is refused.
    pub fn parts_of(&self, world: &World) -> Result<Vec<Part>, String> {
        let pa = &world.particles;
        (0..pa.len())
            .map(|k| {
                let (m, d) = self.of(pa.material[k]).ok_or("the GPU solver takes liquids and grains")?;
                let m = word(m, pa.seed[k]);
                Ok(Part {
                    x: [pa.x_m[k], pa.y_m[k]],
                    v: [pa.vx_m_s[k], pa.vy_m_s[k]],
                    cu: [pa.cux[k], pa.cuy[k]],
                    cv: [pa.cvx[k], pa.cvy[k]],
                    m,
                    d,
                    ..Part::default()
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every material the GPU takes has an id its 6-bit paths (`MATERIAL_BITS`) can hold: view tags, liquid flag bits,
    /// the grain and liquid masks, `cross.wgsl`'s tables and the cell mask in `p2g.wgsl`. Past 5 bits, ids 31 and up
    /// silently drew as the wrong material or not at all.
    #[test]
    fn every_taken_material_fits_the_gpu_id_width() {
        let (table, settings) = (Table::builtin().unwrap(), Settings::builtin().unwrap());
        let taken = Taken::new(&table, &settings);
        let top = (1..=table.len() as u16).filter(|&id| taken.of(id).is_some()).max().unwrap();
        // The view's grain flags hold id plus one in the same bits, so the top id is one short of the width.
        assert!(
            (top as usize) < MATERIALS - 1,
            "material id {top} is taken by the GPU but ids stop at {}: widen MATERIAL_BITS and every shader path it names",
            MATERIALS - 2
        );
        assert!(taken.kinematic().len() == MATERIALS);
    }
}
