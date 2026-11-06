//! Pore water on the GPU (pixel-game-4#160 stages 1 and 2, `shaders/pore.wgsl`): water soaks into the grains of a
//! row with `pore` set by Green-Ampt under a pond, drains down through them at K(theta) to field capacity, and is held
//! in each grain's `State.w` as whole units. Encoded once a live tick, after the heat and before the sleep and the
//! leavers, which take the liquid particles it retires. `GpuMatter::step` has no leavers and does not run it.

use crate::kernels::{Cfg, Gpu, Op, groups};
use crate::taken::Taken;
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::World;

/// Words a cell keeps and words a material's row (pore.wgsl `NW`, `ROWW`).
const NW: u32 = 10;
const ROWW: usize = 12;
/// A pixel of liquid in units (pore.wgsl `U`): 2^23, so a grain's porosity of it fits the word's low 24 bits.
pub const UNITS_PER_PIXEL: f32 = 8_388_608.0;
/// The pore fluid's byte in `State.w` (pore.wgsl `WATER`).
pub const WATER_BYTE: u32 = 0x0100_0000;

pub(crate) struct Pore {
    /// Off where no row holds pore water or there is no water to hold.
    pub on: bool,
    tab: wgpu::Buffer,
    header: [f32; ROWW],
    ops: Vec<Op>,
    /// Per material id its porosity, dry density excess and water's rho_w / rho_ref, for reading S back from d.
    sat: Vec<[f32; 3]>,
    /// The pore fluid's material id, 0 for none.
    pub fluid: u16,
}

/// The rows pore.wgsl reads, row 0 the header: per material id its kind (1 a pore grain, 2 the pore fluid, 3 what a
/// pore grain changes form into), porosity, residual, van Genuchten alpha and n, suction m, Ks m/s for the fluid,
/// field capacity, dry density excess and the fluid's density over the reference. The grain's numbers are the pair
/// (grain, fluid)'s (jp_materials `pair`, docs/adr/draft-mixture.md); the fluid is the reference liquid (`[pore]
/// reference`, water), whose pair is the row's own numbers bit for bit.
pub(crate) fn rows(table: &Table, taken: &Taken, settings: &Settings) -> (Vec<[f32; ROWW]>, bool) {
    let mut rows = vec![[0.0f32; ROWW]; table.len() + 1];
    let Some(fluid_id) = table.id(&settings.pore.reference).filter(|w| taken.of(w.0).is_some()) else { return (rows, false) };
    let Some(fluid) = table.get(fluid_id) else { return (rows, false) };
    let mut any = false;
    for id in 1..=table.len() as u16 {
        let Some(m) = table.get(MaterialId(id)) else { continue };
        if !(m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) {
            continue;
        }
        let (Some(p), Some(pair)) = (m.pore, jp_materials::takes(m, fluid, fluid, settings)) else { continue };
        let Some((_, base)) = taken.of(id) else { continue };
        let (ks, psi) = (pair.k_sat_m_s, pair.suction_m);
        rows[id as usize] =
            [1.0, p.porosity, p.residual, p.vg_alpha_per_m, p.vg_n, psi, ks, pair.field_capacity, base, fluid.density_kg_m3 / taken.rho_ref, 0.0, 0.0];
        any = true;
        for to in [m.phase.lo_to, m.phase.hi_to].into_iter().flatten() {
            let t = table.get(to);
            if t.is_some_and(|t| t.pore.is_none() && t.boil_c.is_none() && t.soluble_in.is_none()) {
                rows[to.0 as usize][0] = 3.0;
            }
        }
    }
    rows[fluid_id.0 as usize][0] = 2.0;
    (rows, any)
}

impl Pore {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gpu: &mut Gpu,
        params: &wgpu::Buffer,
        cells: (u32, u32),
        parts: &wgpu::Buffer,
        state: &wgpu::Buffer,
        capacity: u32,
        (table, taken, settings): (&Table, &Taken, &Settings),
    ) -> Pore {
        let (nx, ny) = cells;
        let (mut rows, on) = rows(table, taken, settings);
        let header = [1.0 / settings.tick_hz.max(1) as f32, settings.pixel_size_m, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        rows[0] = header;
        let tab = gpu.storage_init("pore table", bytemuck::cast_slice(&rows));
        let cellw = gpu.storage("pore cells", 4 * u64::from(NW * nx * ny));
        let cols = gpu.storage("pore columns", 4 * u64::from(nx));
        let m = gpu.module("pore", include_str!("shaders/pore.wgsl"), 5);
        let cfg = Cfg { nx, ny, n: 0, a: 0, b: 0, c: 0, d: 0, e: 0 };
        let b = gpu.bind(&m, cfg, params, &[parts, state, &cellw, &cols, &tab]);
        let ops = vec![
            Op { pipe: gpu.pipe(&m, "clear"), bind: b, groups: groups(NW * nx * ny) },
            Op { pipe: gpu.pipe(&m, "gather"), bind: b, groups: groups(capacity) },
            Op { pipe: gpu.pipe(&m, "column"), bind: b, groups: groups(nx) },
            Op { pipe: gpu.pipe(&m, "apply"), bind: b, groups: groups(capacity) },
        ];
        let sat = rows.iter().map(|r| if r[0] == 1.0 { [r[1], r[8], r[9]] } else { [0.0; 3] }).collect();
        let fluid = rows.iter().position(|r| r[0] == 2.0).unwrap_or(0) as u16;
        Pore { on, tab, header, ops, sat, fluid }
    }

    /// A grain's saturation S from its density excess `d` (`apply` writes dry base + theta rho_w / rho_ref), None for a
    /// material that holds no pore water.
    pub fn saturation(&self, material: u16, d: f32) -> Option<f32> {
        let &[n, base, ratio] = self.sat.get(material as usize)?;
        (n > 0.0 && ratio > 0.0).then(|| ((d - base) / ratio / n).clamp(0.0, 1.0))
    }

    /// The pass for a tick of `dt_s`.
    pub fn encode(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
        if !self.on {
            return;
        }
        if self.header[0] != dt_s {
            self.header[0] = dt_s;
            gpu.queue.write_buffer(&self.tab, 0, bytemuck::cast_slice(&self.header));
        }
        gpu.encode(pass, &self.ops);
    }
}

/// The pore water a world starts with, into `states` (one per particle): a pore grain takes its particle's
/// `moisture` (theta, the stage 6 slider's spawn point), and one with liquid water anywhere above it in its pixel
/// column starts saturated, as a sea bed is (a game choice: a world made with a sea over dry soil would otherwise
/// soak the sea away in its first seconds). The held water is part of the world's starting mass.
pub(crate) fn wet_spawn(world: &World, table: &Table, pixel_m: f32, states: &mut [crate::heat::State]) {
    let p = &world.particles;
    let Some(water) = table.id("water") else { return };
    let col = |k: usize| (p.x_m[k] / pixel_m.max(1e-6)).floor() as i64;
    let mut top: std::collections::HashMap<i64, f32> = std::collections::HashMap::new();
    for k in (0..p.material.len()).filter(|&k| p.material[k] == water.0) {
        let y = top.entry(col(k)).or_insert(f32::MIN);
        *y = y.max(p.y_m[k]);
    }
    for (k, s) in states.iter_mut().enumerate().take(p.material.len()) {
        let Some(m) = table.get(MaterialId(p.material[k])) else { continue };
        let Some(pores) = m.pore.filter(|_| m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) else { continue };
        let under = top.get(&col(k)).is_some_and(|&y| y > p.y_m[k]);
        let theta = if under { pores.porosity } else { p.moisture.get(k).copied().unwrap_or(0.0).clamp(0.0, pores.porosity) };
        let units = (theta * UNITS_PER_PIXEL) as u32 & 0x00ff_ffff;
        if units > 0 {
            s.w = WATER_BYTE | units;
        }
    }
}

/// A grain's water content theta from its state word: units over a pixel's, none without the pore fluid's byte.
pub fn theta(w: u32) -> f32 {
    if w & 0xff00_0000 == WATER_BYTE { (w & 0x00ff_ffff) as f32 / UNITS_PER_PIXEL } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use crate::taken::Taken;
    use jp_materials::{Family, MaterialId, Settings, Table};

    /// 7d201c7's `rows`, water's numbers baked in, kept to hold the derived pair table to it.
    fn rows_7d201c7(table: &Table, taken: &Taken, settings: &Settings) -> Vec<[f32; super::ROWW]> {
        let mut rows = vec![[0.0f32; super::ROWW]; table.len() + 1];
        let water_id = table.id("water").unwrap();
        let water = table.get(water_id).unwrap();
        for id in 1..=table.len() as u16 {
            let Some(m) = table.get(MaterialId(id)) else { continue };
            let Some(p) = m.pore.filter(|_| m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) else { continue };
            let Some((_, base)) = taken.of(id) else { continue };
            let ks = m.permeability_m2 * water.density_kg_m3 * settings.gravity_m_s2 / water.viscosity_pa_s.max(1e-6);
            rows[id as usize] =
                [1.0, p.porosity, p.residual, p.vg_alpha_per_m, p.vg_n, p.suction_m, ks, p.field_capacity(ks), base, water.density_kg_m3 / taken.rho_ref, 0.0, 0.0];
            for to in [m.phase.lo_to, m.phase.hi_to].into_iter().flatten() {
                let t = table.get(to);
                if t.is_some_and(|t| t.pore.is_none() && t.boil_c.is_none() && t.soluble_in.is_none()) {
                    rows[to.0 as usize][0] = 3.0;
                }
            }
        }
        rows[water_id.0 as usize][0] = 2.0;
        rows
    }

    #[test]
    fn water_pairs_are_the_rows_bit_for_bit() {
        // docs/adr/draft-mixture.md M0: water's scale factor is exactly 1.0, so its pair rows are 7d201c7's to the bit,
        // at the sandbox's 1.5 cm pixel and the settings file's 10 cm.
        let table = Table::builtin().unwrap();
        for px in [0.015, 0.1] {
            let mut settings = Settings::builtin().unwrap();
            settings.pixel_size_m = px;
            let taken = Taken::new(&table, &settings);
            let (new, on) = super::rows(&table, &taken, &settings);
            let old = rows_7d201c7(&table, &taken, &settings);
            assert!(on);
            let bits = |r: &[[f32; super::ROWW]]| r.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&new), bits(&old), "pixel {px}");
            for name in ["sand", "soil", "loam"] {
                let id = table.id(name).unwrap().0 as usize;
                assert_eq!(new[id][0], 1.0, "{name} holds water");
            }
            let water = table.get(table.id("water").unwrap()).unwrap();
            let sand = table.get(table.id("sand").unwrap()).unwrap();
            let pair = jp_materials::pair(sand, water, water, &settings).unwrap();
            assert_eq!(pair.suction_m.to_bits(), sand.pore.unwrap().suction_m.to_bits());
            assert_eq!(pair.vg_alpha_per_m.to_bits(), sand.pore.unwrap().vg_alpha_per_m.to_bits());
        }
    }
    #[test]
    fn units_match_the_shader() {
        let src = include_str!("shaders/pore.wgsl");
        assert!(src.contains("const U: f32 = 8388608.0;"));
        assert!(src.contains("const WATER: u32 = 0x01000000u;"));
        assert!(src.contains(&format!("const NW: u32 = {}u;", super::NW)));
        assert!(src.contains(&format!("const ROWW: u32 = {}u;", super::ROWW)));
        assert_eq!(super::theta(super::WATER_BYTE | (1 << 22)), 0.5);
        assert_eq!(super::theta(1 << 22), 0.0);
    }
}
