//! Pore liquid on the GPU (pixel-game-4#160 stages 1 and 2, #193 M1, `shaders/pore.wgsl`): a wetting liquid soaks into
//! the grains of a row with `pore` set by Green-Ampt under a pond, drains down through them at K(theta) to field
//! capacity, and is held in each grain's `State.w` as whole units under its fluid slot's byte, one liquid a grain. One
//! pass of the four kernels per pore fluid, slot 1 the reference (water) first, each with its own block of the table
//! (the (grain, liquid) pair rows, docs/adr/draft-mixture.md) and its own column credit. Encoded once a live tick, after
//! the heat and before the sleep and the leavers, which take the liquid particles it retires. `GpuMatter::step` has no
//! leavers and does not run it.

use crate::kernels::{Cfg, Gpu, Op, groups};
use crate::taken::Taken;
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::World;

/// Words a cell keeps and words a material's row (pore.wgsl `NW`, `ROWW`).
const NW: u32 = 10;
const ROWW: usize = 12;
/// Words a particle's entry in its cell's list takes (pore.wgsl `LINKW`, ADR 0109).
const LINKW: u32 = 4;
/// A pixel of liquid in units (pore.wgsl `U`): 2^23, so a grain's porosity of it fits the word's low 24 bits.
pub const UNITS_PER_PIXEL: f32 = 8_388_608.0;
/// The reference fluid's (water's) byte in `State.w`: slot 1. Slot f is f << 24.
pub const WATER_BYTE: u32 = 0x0100_0000;
/// The most pore fluids a world takes: slot bytes 1..=MAX_FLUIDS.
pub const MAX_FLUIDS: usize = 8;
/// A presence code (pore.wgsl `HOLDS`): a grain that may hold a later slot's liquid, its slot byte says which.
const HOLDS: f32 = 255.0;
/// The presence buffer's words (pore_arm.wgsl): the marks, then from FULL the full workgroups of clear, gather and column.
const FULL: usize = 16;
const PRES_WORDS: usize = 24;

pub(crate) struct Pore {
    /// Off where no row holds pore liquid.
    pub on: bool,
    tab: wgpu::Buffer,
    /// Rows a fluid's block holds (the table's length plus its header).
    block: usize,
    dt: f32,
    ops: Vec<Op>,
    /// What a grain's state words and density say it holds.
    held: Held,
    /// The reference fluid's material id, 0 for none.
    pub fluid: u16,
    /// Per fluid slot (index + 1 is the byte in `State.w`) its material id.
    pub fluids: Vec<u16>,
    /// Per slot byte, 0 for dry, the stain view.wgsl `stain_of` reads (`stains`).
    pub stains: [u32; MAX_FLUIDS + 1],
    /// With JP_PORE_PARITY set (native only): 7d201c7's shader and slot 1's clear, gather and column run every tick into
    /// cells of their own, read back and compared word for word (docs/adr/draft-mixture.md, "Water gives today's results
    /// exactly").
    parity: Option<Parity>,
}

struct Parity {
    ops: Vec<Op>,
    old: wgpu::Buffer,
    new: wgpu::Buffer,
    bytes: u64,
    primed: bool,
    ticks: u64,
    words: u64,
    differ: u64,
}

/// The rows pore.wgsl reads for the reference fluid (`[pore] reference`, water), row 0 the header: per material id its
/// kind (1 a pore grain that takes the fluid, 2 the fluid, 3 what a pore grain changes form into), porosity, residual,
/// van Genuchten alpha and n, suction m, Ks m/s for the fluid, field capacity, dry density excess and the fluid's
/// density over the reference. The grain's numbers are the pair (grain, fluid)'s (jp_materials `pair`); the
/// reference's pair is the row's own numbers bit for bit.
pub(crate) fn rows(table: &Table, taken: &Taken, settings: &Settings) -> (Vec<[f32; ROWW]>, bool) {
    match table.id(&settings.pore.reference) {
        Some(f) => block(table, taken, settings, f),
        None => (vec![[0.0f32; ROWW]; table.len() + 1], false),
    }
}

/// As `rows`, for any pore fluid: the block of the table the fluid's pass reads.
fn block(table: &Table, taken: &Taken, settings: &Settings, fluid_id: MaterialId) -> (Vec<[f32; ROWW]>, bool) {
    let mut rows = vec![[0.0f32; ROWW]; table.len() + 1];
    let reference = table.id(&settings.pore.reference).and_then(|r| table.get(r));
    let Some(fluid) = Some(fluid_id).filter(|w| taken.of(w.0).is_some()).and_then(|f| table.get(f)) else { return (rows, false) };
    let Some(reference) = reference else { return (rows, false) };
    let mut any = false;
    for id in 1..=table.len() as u16 {
        let Some(m) = table.get(MaterialId(id)) else { continue };
        if !(m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) {
            continue;
        }
        let Some(p) = m.pore else { continue };
        for to in [m.phase.lo_to, m.phase.hi_to].into_iter().flatten() {
            let t = table.get(to);
            if t.is_some_and(|t| t.pore.is_none() && t.boil_c.is_none() && t.soluble_in.is_none()) {
                rows[to.0 as usize][0] = 3.0;
            }
        }
        let Some(pair) = jp_materials::takes(m, fluid, reference, settings) else { continue };
        let Some((_, base)) = taken.of(id) else { continue };
        let (ks, psi) = (pair.k_sat_m_s, pair.suction_m);
        rows[id as usize] =
            [1.0, p.porosity, p.residual, p.vg_alpha_per_m, p.vg_n, psi, ks, pair.field_capacity, base, fluid.density_kg_m3 / taken.rho_ref, 0.0, 0.0];
        any = true;
    }
    rows[fluid_id.0 as usize][0] = 2.0;
    (rows, any)
}

/// Per slot byte (0 dry, then each fluid's slot) the stain a grain holding it is drawn toward (pixel-game-4#193 M2,
/// view.wgsl `wetted`): the liquid's `wetting.stain_rgb` in the low three bytes, its `stain` in 255ths in the top byte;
/// 0 for none, as water's.
pub(crate) fn stains(table: &Table, fluids: &[MaterialId]) -> [u32; MAX_FLUIDS + 1] {
    let mut out = [0u32; MAX_FLUIDS + 1];
    for (k, f) in fluids.iter().enumerate().take(MAX_FLUIDS) {
        if let Some(w) = table.get(*f).and_then(|m| m.wetting) {
            let [r, g, b] = w.stain_rgb.map(u32::from);
            out[k + 1] = r | g << 8 | b << 16 | ((w.stain.clamp(0.0, 1.0) * 255.0).round() as u32) << 24;
        }
    }
    out
}

/// The pore fluids, by slot: the reference first, then every other liquid some grain takes, the more wetting first
/// (adhesion tension sigma cos theta, ties by id). At most MAX_FLUIDS.
pub(crate) fn fluids(table: &Table, taken: &Taken, settings: &Settings) -> Vec<MaterialId> {
    let Some(reference) = table.id(&settings.pore.reference) else { return Vec::new() };
    let mut out: Vec<(MaterialId, f32)> = (1..=table.len() as u16)
        .map(MaterialId)
        .filter(|&f| f != reference && table.family(f) == Some(Family::Liquid))
        .filter(|&f| block(table, taken, settings, f).1)
        .filter_map(|f| Some((f, table.get(f)?.wetting?.adhesion())))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let first = block(table, taken, settings, reference).1.then_some(reference);
    first.into_iter().chain(out.into_iter().map(|f| f.0)).take(MAX_FLUIDS).collect()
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
        let fluids = fluids(table, taken, settings);
        let block_rows = table.len() + 1;
        let mut rows = Vec::with_capacity(block_rows * fluids.len().max(1));
        for (k, &f) in fluids.iter().enumerate() {
            let (mut b, _) = block(table, taken, settings, f);
            b[0] = [1.0 / settings.tick_hz.max(1) as f32, settings.pixel_size_m, (k + 1) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            rows.extend(b);
        }
        if rows.is_empty() {
            rows = vec![[0.0f32; ROWW]; block_rows];
        }
        // Presence codes in slot 1's rows, word 10 (pore.wgsl `mark`): a later slot's liquid its slot, a grain one of
        // them enters (or what such a grain changes form into) HOLDS.
        for (k, b) in fluids.iter().enumerate().skip(1).map(|(k, &f)| (k, block(table, taken, settings, f).0)) {
            for (id, r) in b.iter().enumerate().skip(1) {
                if r[0] == 1.0 || r[0] == 3.0 {
                    rows[id][10] = HOLDS;
                }
            }
            rows[fluids[k].0 as usize][10] = (k + 1) as f32;
        }
        let on = !fluids.is_empty();
        let nf = fluids.len().max(1) as u32;
        let tab = gpu.storage_init("pore table", bytemuck::cast_slice(&rows));
        let cellw = gpu.storage("pore cells", 4 * u64::from(NW * nx * ny));
        let cols = gpu.storage("pore columns", 4 * u64::from(nx * nf));
        let links = gpu.storage("pore lists", 4 * (2 * u64::from(nx * ny) + u64::from(LINKW) * u64::from(capacity)));
        let full = |d: crate::kernels::Dispatch| if let crate::kernels::Dispatch::Direct(g) = d { g } else { [0, 0] };
        let (gc, gg, gl) = (groups(NW * nx * ny), groups(capacity), groups(nx));
        let mut marks = [0u32; PRES_WORDS];
        for (j, g) in [gc, gg, gl].into_iter().enumerate() {
            marks[FULL + 2 * j..FULL + 2 * j + 2].copy_from_slice(&full(g));
        }
        let pres = gpu.storage_init("pore presence", bytemuck::cast_slice(&marks));
        let m = gpu.module("pore", include_str!("shaders/pore.wgsl"), 7);
        let (clear, gather, column, apply) = (gpu.pipe(&m, "clear"), gpu.pipe(&m, "gather"), gpu.pipe(&m, "column"), gpu.pipe(&m, "apply"));
        let mut ops = Vec::new();
        // Per fluid: a: its block's first row, b: rows a block, c: its slot (the byte in State.w), d: its credit's first column.
        let cfg_of = |k: u32| Cfg { nx, ny, n: 0, a: k * block_rows as u32, b: block_rows as u32, c: k + 1, d: k * nx, e: 0 };
        let later = fluids.len().saturating_sub(1) as u32;
        let args = (later > 0).then(|| gpu.indirect_args_n("pore args", 4 * later));
        for k in 0..fluids.len() as u32 {
            let b = gpu.bind(&m, cfg_of(k), params, &[parts, state, &cellw, &cols, &tab, &pres, &links]);
            let each = |j: u32, g| match args {
                Some(a) if k > 0 => crate::kernels::Dispatch::IndirectAt(a, u64::from(((k - 1) * 4 + j) * 16)),
                _ => g,
            };
            if k == 1
                && let Some(a) = args
            {
                let am = gpu.module("pore arm", include_str!("shaders/pore_arm.wgsl"), 2);
                let argb = gpu.indirect[a].clone();
                let ab = gpu.bind(&am, Cfg { n: fluids.len() as u32, ..Cfg::default() }, params, &[&pres, &argb]);
                ops.push(Op { pipe: gpu.pipe(&am, "arm"), bind: ab, groups: groups(MAX_FLUIDS as u32) });
            }
            ops.push(Op { pipe: clear, bind: b, groups: each(0, gc) });
            ops.push(Op { pipe: gather, bind: b, groups: each(1, gg) });
            ops.push(Op { pipe: column, bind: b, groups: each(2, gl) });
            ops.push(Op { pipe: apply, bind: b, groups: each(3, gg) });
        }
        let parity = parity(gpu, (params, parts, state, &tab, &pres, &links), cells, capacity, (&m, cfg_of(0))).filter(|_| on);
        let held = Held::new(&rows, block_rows, &fluids);
        let fluid = fluids.first().map_or(0, |f| f.0);
        let stains = stains(table, &fluids);
        let fluids = fluids.iter().map(|f| f.0).collect();
        Pore { on, tab, block: block_rows, dt: 0.0, ops, held, fluid, fluids, stains, parity }
    }

    /// A grain's saturation S from its density excess `d` if it holds the reference liquid (slot 1), None for a
    /// material that holds none.
    pub fn saturation(&self, material: u16, d: f32) -> Option<f32> {
        self.held.by_density(material, 1, d)
    }

    /// A grain's saturation S and the material id of the liquid it holds (0 dry) from its `State.w`; None for a
    /// material that holds no pore liquid.
    pub fn held(&self, material: u16, w: u32) -> Option<(f32, u16)> {
        self.held.of(material, w)
    }

    /// The pass for a tick of `dt_s`.
    pub fn encode(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
        if !self.on {
            return;
        }
        if self.dt != dt_s {
            self.dt = dt_s;
            for k in 0..self.fluids.len() {
                gpu.queue.write_buffer(&self.tab, (k * self.block * ROWW * 4) as u64, bytemuck::bytes_of(&dt_s));
            }
        }
        if let Some(p) = &mut self.parity {
            p.compare(gpu);
            gpu.encode(pass, &p.ops);
        }
        gpu.encode(pass, &self.ops);
    }

    /// The parity check's tally: ticks compared, cell words compared, words that differed.
    pub fn parity(&self) -> Option<(u64, u64, u64)> {
        self.parity.as_ref().map(|p| (p.ticks, p.words, p.differ))
    }
}

/// The parity check's kernels, with JP_PORE_PARITY set on a native build: 7d201c7's shader and the new one's slot 1,
/// clear, gather and column each, into cells and column credits of their own.
/// The new shader's gather writes the live lists, which the live clear empties after it.
#[allow(clippy::type_complexity, reason = "the buffers both shaders bind, in their order")]
fn parity(
    gpu: &mut Gpu,
    bufs: (&wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer),
    cells: (u32, u32),
    capacity: u32,
    new: (&crate::kernels::Module, Cfg),
) -> Option<Parity> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (gpu, bufs, cells, capacity, new);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var_os("JP_PORE_PARITY")?;
        let (params, parts, state, tab, pres, links) = bufs;
        let (nx, ny) = cells;
        let bytes = 4 * u64::from(NW * nx * ny);
        let (old, newc) = (gpu.storage("pore parity old", bytes), gpu.storage("pore parity new", bytes));
        let (oc, nc) = (gpu.storage("pore parity old cols", 4 * u64::from(nx)), gpu.storage("pore parity new cols", 4 * u64::from(nx)));
        let om = gpu.module("pore 7d201c7", include_str!("shaders/pore_7d201c7.wgsl"), 5);
        let ob = gpu.bind(&om, Cfg { nx, ny, n: 0, a: 0, b: 0, c: 0, d: 0, e: 0 }, params, &[parts, state, &old, &oc, tab]);
        let nb = gpu.bind(new.0, new.1, params, &[parts, state, &newc, &nc, tab, pres, links]);
        let mut ops = Vec::new();
        for (m, b) in [(&om, ob), (new.0, nb)] {
            ops.push(Op { pipe: gpu.pipe(m, "clear"), bind: b, groups: groups(NW * nx * ny) });
            ops.push(Op { pipe: gpu.pipe(m, "gather"), bind: b, groups: groups(capacity) });
            ops.push(Op { pipe: gpu.pipe(m, "column"), bind: b, groups: groups(nx) });
        }
        Some(Parity { ops, old, new: newc, bytes, primed: false, ticks: 0, words: 0, differ: 0 })
    }
}

impl Parity {
    /// Compares last tick's cells, old against new; the first call has nothing to compare.
    fn compare(&mut self, gpu: &Gpu) {
        let (Ok(a), Ok(b)) = (gpu.read(&self.old, self.bytes), gpu.read(&self.new, self.bytes)) else { return };
        if !self.primed {
            self.primed = true;
            return;
        }
        self.ticks += 1;
        self.words += self.bytes / 4;
        self.differ += a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count() as u64;
        if self.ticks.is_multiple_of(60) {
            eprintln!("pore parity: {} ticks, {} cell words compared, {} differ", self.ticks, self.words, self.differ);
        }
    }
}

/// What a grain holds, read back (pixel-game-4#193): per fluid slot and material id the porosity, dry density excess and
/// the slot liquid's rho / rho_ref (block words 1, 8 and 9), and per slot the liquid's material id.
pub(crate) struct Held {
    sat: Vec<Vec<[f32; 3]>>,
    fluids: Vec<u16>,
}

impl Held {
    fn new(rows: &[[f32; ROWW]], block_rows: usize, fluids: &[MaterialId]) -> Held {
        let sat = rows
            .chunks(block_rows.max(1))
            .take(fluids.len())
            .map(|b| b.iter().map(|r| if r[0] == 1.0 { [r[1], r[8], r[9]] } else { [0.0; 3] }).collect())
            .collect();
        Held { sat, fluids: fluids.iter().map(|f| f.0).collect() }
    }

    /// The porosity of `material` if some slot's liquid enters it.
    fn porosity(&self, material: u16) -> Option<f32> {
        self.sat.iter().filter_map(|b| b.get(material as usize)).map(|r| r[0]).find(|&n| n > 0.0)
    }

    /// S and the liquid's material id from a grain's `State.w`: its units over porosity x U, under its slot byte.
    fn of(&self, material: u16, w: u32) -> Option<(f32, u16)> {
        let n = self.porosity(material)?;
        let Some(&fluid) = ((w >> 24) as usize).checked_sub(1).and_then(|k| self.fluids.get(k)) else { return Some((0.0, 0)) };
        Some((((w & 0x00ff_ffff) as f32 / UNITS_PER_PIXEL / n).clamp(0.0, 1.0), fluid))
    }

    /// S from a grain's density excess `d` holding slot `slot`'s liquid: `apply` writes dry base + theta rho_L / rho_ref
    /// with the slot liquid's own density.
    fn by_density(&self, material: u16, slot: usize, d: f32) -> Option<f32> {
        let &[n, base, ratio] = self.sat.get(slot.checked_sub(1)?)?.get(material as usize)?;
        (n > 0.0 && ratio > 0.0).then(|| ((d - base) / ratio / n).clamp(0.0, 1.0))
    }
}

/// The pore water a world starts with, into `states` (one per particle): a pore grain takes its particle's
/// `moisture` (theta, the stage 6 slider's spawn point), and one with liquid water anywhere above it in its pixel
/// column starts saturated, as a sea bed is (a game choice: a world made with a sea over dry soil would otherwise
/// soak the sea away in its first seconds). The held water is part of the world's starting mass. Any pore liquid
/// does the same (pixel-game-4#193 M1): a grain under a liquid it takes starts full of the first such, by slot.
pub(crate) fn wet_spawn(world: &World, table: &Table, taken: &Taken, settings: &Settings, states: &mut [crate::heat::State]) {
    let p = &world.particles;
    let fluids = fluids(table, taken, settings);
    let blocks: Vec<Vec<[f32; ROWW]>> = fluids.iter().map(|&f| block(table, taken, settings, f).0).collect();
    let pixel_m = settings.pixel_size_m;
    let col = |k: usize| (p.x_m[k] / pixel_m.max(1e-6)).floor() as i64;
    let mut top: std::collections::HashMap<(usize, i64), f32> = std::collections::HashMap::new();
    for k in 0..p.material.len() {
        let Some(slot) = fluids.iter().position(|f| f.0 == p.material[k]) else { continue };
        let y = top.entry((slot, col(k))).or_insert(f32::MIN);
        *y = y.max(p.y_m[k]);
    }
    for (k, s) in states.iter_mut().enumerate().take(p.material.len()) {
        let Some(m) = table.get(MaterialId(p.material[k])) else { continue };
        let Some(pores) = m.pore.filter(|_| m.family == Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0) else { continue };
        let takes = |slot: usize| blocks[slot].get(p.material[k] as usize).is_some_and(|r| r[0] == 1.0);
        let under = (0..fluids.len()).find(|&f| takes(f) && top.get(&(f, col(k))).is_some_and(|&y| y > p.y_m[k]));
        let (slot, theta) = match under {
            Some(f) => (f, pores.porosity),
            None if takes(0) && table.id(&settings.pore.reference) == fluids.first().copied() => {
                (0, p.moisture.get(k).copied().unwrap_or(0.0).clamp(0.0, pores.porosity))
            }
            None => continue,
        };
        let units = (theta * UNITS_PER_PIXEL) as u32 & 0x00ff_ffff;
        if units > 0 {
            s.w = ((slot as u32 + 1) << 24) | units;
        }
    }
}

/// The liquid a pore grain's `State.w` holds, in pixels of it: its units under any fluid byte.
pub fn theta(w: u32) -> f32 {
    if w & 0xff00_0000 != 0 { (w & 0x00ff_ffff) as f32 / UNITS_PER_PIXEL } else { 0.0 }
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
    fn fluids_by_slot() {
        // pixel-game-4#193 M1: water first, then the other liquids some grain takes, the more wetting first; honey and
        // mercury fill no grain at the sandbox's pixel, so they get no slot and never enter. Crude enters snow only
        // (M2: snow's k is 50 times sand's), and orange juice ranks with water.
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        settings.pixel_size_m = 0.015;
        let taken = Taken::new(&table, &settings);
        let names: Vec<String> = super::fluids(&table, &taken, &settings).iter().map(|&f| table.get(f).unwrap().name.clone()).collect();
        assert_eq!(names, ["water", "brine", "orange juice", "crude", "oil"]);
        let crude = super::block(&table, &taken, &settings, table.id("crude").unwrap()).0;
        for (name, holds) in [("snow", 1.0), ("sand", 0.0), ("soil", 0.0), ("loam", 0.0)] {
            assert_eq!(crude[table.id(name).unwrap().0 as usize][0], holds, "crude into {name}");
        }
        let oil = table.id("oil").unwrap();
        let (b, on) = super::block(&table, &taken, &settings, oil);
        assert!(on);
        let row = |n: &str| b[table.id(n).unwrap().0 as usize];
        assert_eq!(row("oil")[0], 2.0);
        assert_eq!(row("sand")[0], 1.0);
        assert_eq!(row("loam")[0], 0.0, "oil fills loam too slowly at 1.5 cm");
        let (sand, o) = (table.get(table.id("sand").unwrap()).unwrap(), table.get(oil).unwrap());
        assert!((row("sand")[9] - o.density_kg_m3 / taken.rho_ref).abs() < 1e-6, "a grain's density follows its liquid");
        assert!(row("sand")[5] < sand.pore.unwrap().suction_m, "oil's suction is under water's");
        for name in ["mercury", "honey"] {
            let Some(id) = table.id(name) else { continue };
            assert!(!super::block(&table, &taken, &settings, id).1, "{name} enters no grain");
        }
        assert_eq!(super::theta((3 << 24) | (1 << 22)), 0.5);
    }

    #[test]
    fn oil_reads_with_its_own_density() {
        // pixel-game-4#193: a grain holding oil reads S from its units under oil's slot, and from its density with
        // oil's rho / rho_ref, not water's (which read sand full of diesel as S 0.83).
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        settings.pixel_size_m = 0.015;
        let taken = Taken::new(&table, &settings);
        let fluids = super::fluids(&table, &taken, &settings);
        let block_rows = table.len() + 1;
        let rows: Vec<_> = fluids.iter().flat_map(|&f| super::block(&table, &taken, &settings, f).0).collect();
        let held = super::Held::new(&rows, block_rows, &fluids);
        let (oil, sand) = (table.id("oil").unwrap(), table.id("sand").unwrap().0);
        let slot = fluids.iter().position(|&f| f == oil).unwrap() + 1;
        let n = table.get(MaterialId(sand)).unwrap().pore.unwrap().porosity;
        let units = (0.6 * n * super::UNITS_PER_PIXEL) as u32;
        let w = ((slot as u32) << 24) | units;
        let (s, liquid) = held.of(sand, w).unwrap();
        assert_eq!(liquid, oil.0);
        assert!((s - 0.6).abs() < 1e-5, "S {s}");
        let r = &rows[(slot - 1) * block_rows + sand as usize];
        let d = r[8] + units as f32 / super::UNITS_PER_PIXEL * r[9];
        let by_d = held.by_density(sand, slot, d).unwrap();
        assert!((by_d - 0.6).abs() < 1e-5, "S from d {by_d}");
        let as_water = held.by_density(sand, 1, d).unwrap();
        assert!((as_water - 0.6).abs() > 0.05, "water's density reads it wrong: {as_water}");
        assert_eq!(held.of(sand, 0), Some((0.0, 0)));
        assert_eq!(held.of(oil.0, w), None, "a liquid holds nothing");
    }

    #[test]
    fn units_match_the_shader() {
        let src = include_str!("shaders/pore.wgsl");
        assert!(src.contains("const U: f32 = 8388608.0;"));
        assert!(src.contains("const WATER: u32 = 0x01000000u;"));
        let arm = include_str!("shaders/pore_arm.wgsl");
        for s in [src, arm] {
            assert!(s.contains(&format!("const MAX_SLOT: u32 = {}u;", super::MAX_FLUIDS)));
        }
        assert!(src.contains(&format!("const HOLDS: u32 = {}u;", super::HOLDS)));
        assert!(arm.contains(&format!("const FULL: u32 = {}u;", super::FULL)));
        assert!(src.contains(&format!("const NW: u32 = {}u;", super::NW)));
        assert!(src.contains(&format!("const LINKW: u32 = {}u;", super::LINKW)));
        let view = include_str!("shaders/view.wgsl");
        assert!(view.contains(&format!("const STAINS: u32 = {}u;", super::MAX_FLUIDS + 1)));
        assert!(src.contains(&format!("const ROWW: u32 = {}u;", super::ROWW)));
        assert_eq!(super::theta(super::WATER_BYTE | (1 << 22)), 0.5);
        assert_eq!(super::theta(1 << 22), 0.0);
    }
}
