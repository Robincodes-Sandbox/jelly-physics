//! Pore water on the GPU (pixel-game-4#160 stages 1 and 2, `shaders/pore.wgsl`): water soaks into the grains of a
//! row with `pore` set by Green-Ampt under a pond, drains down through them at K(theta) to field capacity, and is held
//! in each grain's `State.w` as whole units. Encoded once a live tick, after the heat and before the sleep and the
//! leavers, which take the liquid particles it retires. `GpuMatter::step` has no leavers and does not run it.

use crate::kernels::{Cfg, Gpu, Op, groups};
use crate::taken::Taken;
use jp_materials::{Family, MaterialId, Settings, Table};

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
}

/// The rows pore.wgsl reads, row 0 the header: per material id its kind (1 a pore grain, 2 the pore fluid, 3 what a
/// pore grain changes form into), porosity, residual, van Genuchten alpha and n, suction m, Ks m/s for the fluid,
/// field capacity, dry density excess and the fluid's density over the reference.
fn rows(table: &Table, taken: &Taken, settings: &Settings) -> (Vec<[f32; ROWW]>, bool) {
    let mut rows = vec![[0.0f32; ROWW]; table.len() + 1];
    // Stage 1 holds one fluid, water (stage 5 brings the rest, docs/adr/draft-pore-water.md).
    let Some(water_id) = table.id("water").filter(|w| taken.of(w.0).is_some()) else { return (rows, false) };
    let Some(water) = table.get(water_id) else { return (rows, false) };
    let mut any = false;
    for id in 1..=table.len() as u16 {
        let Some(m) = table.get(MaterialId(id)) else { continue };
        let Some(p) = m.pore.filter(|_| m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) else { continue };
        let Some((_, base)) = taken.of(id) else { continue };
        // Darcy: K = k rho g / mu for the fluid in this grain's pores, as stage 0's slip.
        let ks = m.permeability_m2 * water.density_kg_m3 * settings.gravity_m_s2 / water.viscosity_pa_s.max(1e-6);
        rows[id as usize] = [
            1.0,
            p.porosity,
            p.residual,
            p.vg_alpha_per_m,
            p.vg_n,
            p.suction_m,
            ks,
            p.field_capacity(ks),
            base,
            water.density_kg_m3 / taken.rho_ref,
            0.0,
            0.0,
        ];
        any = true;
        for to in [m.phase.lo_to, m.phase.hi_to].into_iter().flatten() {
            let t = table.get(to);
            if t.is_some_and(|t| t.pore.is_none() && t.boil_c.is_none() && t.soluble_in.is_none()) {
                rows[to.0 as usize][0] = 3.0;
            }
        }
    }
    rows[water_id.0 as usize][0] = 2.0;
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
        Pore { on, tab, header, ops }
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

/// A grain's water content theta from its state word: units over a pixel's, none without the pore fluid's byte.
pub fn theta(w: u32) -> f32 {
    if w & 0xff00_0000 == WATER_BYTE { (w & 0x00ff_ffff) as f32 / UNITS_PER_PIXEL } else { 0.0 }
}

#[cfg(test)]
mod tests {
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
