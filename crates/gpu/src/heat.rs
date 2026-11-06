//! Heat on the GPU (ADR 0045, `shaders/heat.wgsl`): enthalpy on every particle in the state array ADR 0043 set
//! beside `parts`, conducted on the matter grid once a tick and lost to the air at open faces. Skipped whole until
//! something off the ambient is in the box.

use crate::air::{self, Air};
use crate::kernels::{Cfg, Gpu, Op, groups};
use bytemuck::{Pod, Zeroable};
use jp_materials::{AMBIENT_C, MaterialId, Settings, Table, Vapour};
use jp_world::World;

use crate::taken::Taken;

/// A particle's state (ADR 0043): enthalpy J/kg from 20 C; the mass units it has boiled away (ADR 0052) or, for a
/// grain that dissolves, the salt units it has given up (ADR 0053); the salt units dissolved in it; and heat units
/// handed to it by a grain used up beside it, taken in at its next hand-back.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct State {
    pub h: f32,
    pub w: u32,
    pub s: u32,
    pub q: i32,
}

pub(crate) const STATE_BYTES: u64 = std::mem::size_of::<State>() as u64;

/// The words in a row of `mats`, as heat.wgsl's `Mat`.
pub(crate) const ROW: usize = 28;
/// The words of a cell's sums: capacity, heat, conductivity, emissivity; then water and salt units, a carrier in it,
/// the vapour heat, the fire pixels, the effusivity (ADR 0082), the vapour heat condensed in it and the share it
/// exchanged (ADR 0087); then a fuel-pool flag for column heat exchange (#154).
const CELL_WORDS: u32 = 13;
/// Per cell, f32: the change of temperature, the share exchanged, the open word; then the contact's age s and the
/// effusivity plus one, twice, read one tick and written the next; the share of held vapour that rose (ADR 0082).
const DTEMP_WORDS: u64 = 8;
/// Conduct's place in `ops`: two zeroings, gather, gas_move, conduct.
const CONDUCT: usize = 4;
/// Fire and smoke pixels' slots (ADR 0074, gas.wgsl): a ring of 32-byte slots, 2 MB.
pub(crate) const GAS_SLOTS: u32 = 1 << 16;
/// The fire brush's pixels a tick per square metre of its disc: about one in three pixels a tick.
const LIGHT_PER_M2: f32 = 1500.0;
/// ADR 0015's play pixel, m, which `LIGHT_PER_M2` and `fire_px_kg` count in.
const PLAY_PIXEL_M: f32 = 0.015;
/// Puffs into the air a tick at most (#166: a crater's fines, a muzzle's smoke); more in one tick join the last. Each is
/// PUFF_WORDS in the tool block from word PUFF_AT, word 8 their count (air.wgsl `absorb`).
pub(crate) const PUFF_MAX: usize = 8;
const PUFF_WORDS: usize = 8;
const PUFF_AT: usize = 12;
/// The laser's spots a tick at most (pixel-game-4#111), one a ray; more join the last. Each is BEAM_WORDS from word
/// BEAM_AT + 4, word BEAM_AT their count (heat.wgsl `beam`).
const BEAM_MAX: usize = 16;
const BEAM_WORDS: usize = 8;
const BEAM_AT: usize = PUFF_AT + PUFF_MAX * PUFF_WORDS;
/// The igniter's pilot flame (#154), four words after the beams: centre x, y m, radius m, its gas K over the ambient
/// (air.wgsl `absorb`).
const PILOT_AT: usize = BEAM_AT + 4 + BEAM_MAX * BEAM_WORDS;
/// The most it lights a tick: 768, so a 64 px brush at 1.5 cm reads as a body of flame, not sparks (ADR 0083).
const LIGHT_MAX: f32 = 768.0;
/// The heaviest pixel of a solute or its solvent in salt units (ADR 0053): 2^24, so every count is exact in an f32.
const SALT_UNITS: f32 = (1u32 << 24) as f32;

/// The most particles a cell's fixed-point sums leave room for; a liquid packs at most about ten.
const CELL_PARTICLES: f32 = 32.0;
/// The fixed-point sums' full scale, below i32's.
const FULL_SCALE: f32 = (1u32 << 30) as f32;

pub(crate) struct Heat {
    pub state: wgpu::Buffer,
    pub mats: wgpu::Buffer,
    out: wgpu::Buffer,
    ops: Vec<Op>,
    /// The heat tool's block: centre x, y m, radius m, flux W/m2 at the centre (ADR 0048); `conduct` applies it.
    tool: wgpu::Buffer,
    /// The tool's block for the next tick, if it is in use.
    pending: Option<[f32; 4]>,
    /// The tool's three fluxes, W/m2 (low, medium, high), and which is the default.
    tool_w_m2: [f32; 4],
    tool_default: usize,
    /// Whether anything in the box is off the ambient, or ever was: the pass runs only then.
    pub on: bool,
    /// Per material id: the enthalpy it spawns with, J/kg.
    h0: Vec<f32>,
    /// Slot 0 of `mats` as last written: air W/m2 K, air from 20 C, coldest and hottest from 20 C, tick s.
    header: [f32; ROW],
    pub heat_unit: f32,
    /// Heat the matter gave up in the last tick, J: to the air, to the surroundings, and as latent heat in vapour, less
    /// what the heat tool put in.
    pub to_air_j: f64,
    /// Vapour boiled off the matter in the last tick, kg: fuel, steam.
    pub boiled_kg: [f64; 2],
    /// Extra off-slice fuel kg, extra thermal J, and total thermal input J to the air this tick (#154).
    column_sources: [f64; 3],
    /// Heat the temperature guard took from the matter since the last read, J: at the hot end (positive, removed) and
    /// the cold end (negative, added) (ADR 0087).
    pub clamp_j: [f64; 2],
    /// Energy the mass bookkeeping of a change of form moved since the last read, J: before less after (pixel-game-4#149).
    pub mass_j: f64,
    /// Salt dissolved in the last tick, kg (ADR 0053).
    pub dissolved_kg: f64,
    /// kg a salt unit; per material id, a pixel's salt units, and whether it dissolves.
    pub salt_unit_kg: f32,
    pub units: Vec<u32>,
    pub solute: Vec<bool>,
    /// The air over the matter, fed by the pass (ADR 0052).
    pub air: Air,
    /// Whether the tool's block last written was in use: it is zeroed once after, for the air.
    tool_live: bool,
    /// Fire and smoke as pixels (ADR 0074): their slots, the fire brush's dispatch and its block for the next tick
    /// (centre x, y m, radius m, pixels), and the pixels of each alive at the last tick, fire then smoke.
    pub gas: wgpu::Buffer,
    light: Op,
    lighting: Option<[f32; 4]>,
    /// `LIGHT_PER_M2` at the world scale (pixel-game-4#218): a third of the pixels a tick at any pixel size.
    light_per_m2: f32,
    /// The igniter's pilot flame for the next tick (#154): centre x, y m, radius m, its gas K over the ambient, words 8 to
    /// 11 of the tool's block, which the air's `absorb` holds its brush at; zeroed once after.
    piloting: Option<[f32; 4]>,
    pilot_live: bool,
    pilot_k: f32,
    /// Puffs for the next tick: centre x, y m, radius m, soot and heat in the air's units; and whether the last tick's
    /// count was nonzero, so it is zeroed once after.
    puffs: Vec<[f32; 5]>,
    puffs_live: bool,
    /// The laser's dispatch and its spots for the next tick: stop x, y m, the ray's direction, heat J; and the heat it
    /// put in since the last read, J.
    beam: Op,
    beams: Vec<[f32; 5]>,
    pub beam_j: f64,
    pub gas_px: [u32; 2],
    /// Conduct's two binds, the contacts' ages read from one half and written to the other (ADR 0082), and the ticks
    /// encoded, whose parity picks.
    ages: [usize; 2],
    tick: u32,
}

/// The particles' states from the world's enthalpy.
pub(crate) fn states_of(world: &World) -> Vec<State> {
    world.particles.enthalpy_j_kg.iter().map(|&h| State { h, ..State::default() }).collect()
}

/// The state array for `capacity` particles, starting from `states`: built before the passes that read it.
pub(crate) fn state_buffer(gpu: &mut Gpu, states: &[State], capacity: u32) -> wgpu::Buffer {
    let mut init = states.to_vec();
    init.resize(capacity as usize, State::default());
    gpu.storage_init("heat state", bytemuck::cast_slice(&init))
}

/// The buffers the pass reads besides its own.
pub(crate) struct Bufs<'a> {
    pub parts: &'a wgpu::Buffer,
    pub solid: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
}

impl Heat {
    /// For a box of `cfg.nx` by `cfg.ny` cells with room for `capacity` particles, its `state` from `state_buffer`
    /// holding `states`.
    pub fn new(
        gpu: &mut Gpu,
        params: &wgpu::Buffer,
        cfg: Cfg,
        b: Bufs,
        (table, settings, taken): (&Table, &Settings, &Taken),
        (state, states): (wgpu::Buffer, &[State]),
        capacity: u32,
    ) -> Heat {
        let s = settings.pixel_size_m;
        let air = settings.heat.air_c - AMBIENT_C;
        let rows: Vec<_> = (1..=table.len() as u16).filter_map(|id| table.get(MaterialId(id))).collect();
        // The tool's range is the clamp too, so the sums are sized for anything it can make.
        let (mut lo, mut hi) = (air.min(settings.heat.tool_min_c - AMBIENT_C), air.max(settings.heat.tool_max_c - AMBIENT_C));
        for m in &rows {
            (lo, hi) = (lo.min(m.temperature_c - AMBIENT_C), hi.max(m.temperature_c - AMBIENT_C));
        }
        let cap = |m: &jp_materials::Material| m.density_kg_m3 * s * s * s * m.specific_heat_j_kg_k;
        let cap_max = rows.iter().map(|m| cap(m)).fold(1e-12f32, f32::max);
        let k_max = rows.iter().map(|m| m.face_conductivity_w_m_k(s)).fold(1e-12f32, f32::max);
        // The contact law (ADR 0082): each row's effusivity, sqrt(k rho c), none for a film-boiling liquid, whose vapour
        // film is its side of every face; the largest, for the cell sums' fixed point.
        let eff = |m: &jp_materials::Material| if m.film_w_m2_k > 0.0 { 0.0 } else { m.effusivity() };
        let e_max = rows.iter().map(|m| eff(m)).fold(1e-12f32, f32::max);
        let span = lo.abs().max(hi.abs()).max(1.0);
        let cap_unit = CELL_PARTICLES * cap_max / FULL_SCALE;
        let heat_unit = cap_unit * span;
        let mut mats = vec![[0.0f32; ROW]; table.len() + 1];
        let mut h0 = vec![0.0; table.len() + 1];
        // Dissolving (ADR 0053): each solute's solvent, and so each solvent's solute; the salt unit from the heaviest pixel.
        let solvent = |m: &jp_materials::Material| m.soluble_in.as_deref().and_then(|n| table.id(n)).and_then(|t| taken.of(t.0)).map(|(id, _)| id as u16);
        let solute_of = |id: u16| rows.iter().position(|r| solvent(r) == Some(id)).map(|k| (k as u16 + 1, rows[k]));
        let pixel_kg = |m: &jp_materials::Material| m.density_kg_m3 * s * s * s;
        let salt_rows = rows.iter().enumerate().filter(|(k, r)| solvent(r).is_some() || solute_of(*k as u16 + 1).is_some());
        let salt_unit_kg = salt_rows.map(|(_, r)| pixel_kg(r)).fold(0.0, f32::max) / SALT_UNITS;
        let mut units = vec![0u32; table.len() + 1];
        let mut solute = vec![false; table.len() + 1];
        for (k, m) in rows.iter().enumerate() {
            let p = &m.phase;
            // A change of form only into a material the solver takes: the target's id and density excess.
            let to = |t: Option<MaterialId>| t.and_then(|t| taken.of(t.0)).filter(|&(id, _)| id != 0);
            let (lo_to, lo_d) = to(p.lo_to).unwrap_or((0, 0.0));
            let (hi_to, hi_d) = to(p.hi_to).unwrap_or((0, 0.0));
            let (ids, h) = ([lo_to, hi_to].map(f32::from_bits), m.spawn_enthalpy_j_kg());
            // Vaporising (ADR 0052): the boiling point from 20 C (none: past any clamp), J/kg, the species.
            let vapour = match m.vapour {
                Some(Vapour::Fuel) => 1.0,
                // Nitrogen rides in the steam slot (ADR 0077): the fog it shows is the air's moisture it chills.
                Some(Vapour::Steam | Vapour::Nitrogen) => 4.0,
                None => 0.0,
            };
            let boil = m.boil_c.map_or(f32::MAX, |b| b - AMBIENT_C);
            // Dissolving: the pixel's salt units; a solute's solvent, saturation kg/kg and rate a second a kg/kg short of
            // it, 12 D rho / (rho_crystal d^2) (shrinking grains, ADR 0053); a solvent's solute, its saturation, the
            // density excess a unit of dissolved mass fraction adds, and its own excess.
            let id = k as u16 + 1;
            let base = taken.of(id).map_or(0.0, |(_, d)| d);
            let mut salt = [0.0f32; 8];
            if let Some(into) = solvent(m) {
                let rho = table.get(MaterialId(into)).map_or(0.0, |w| w.density_kg_m3);
                let rate = 12.0 * m.diffusivity_m2_s * rho / (m.crystal_density_kg_m3 * m.grain_m * m.grain_m);
                salt = [0.0, f32::from_bits(u32::from(into)), 0.0, m.solubility_kg_kg, rate, 0.0, base, 0.0];
                solute[k + 1] = true;
            } else if let Some((sid, sm)) = solute_of(id) {
                salt = [0.0, 0.0, f32::from_bits(u32::from(sid)), sm.solubility_kg_kg, 0.0, sm.solution_density_kg_m3 / taken.rho_ref, base, 0.0];
            }
            // Every row's own density excess and its expansion a kelvin (ADR 0074), the last two words.
            (salt[6], salt[7]) = (base, m.expansion_per_k);
            if salt_unit_kg > 0.0 && (salt[1].to_bits() != 0 || salt[2].to_bits() != 0) {
                units[k + 1] = (pixel_kg(m) / salt_unit_kg).round() as u32;
                salt[0] = f32::from_bits(units[k + 1]);
            }
            let row = [
                cap(m),
                m.specific_heat_j_kg_k,
                // A film-boiling liquid's half cell is its vapour film's (ADR 0077).
                m.face_conductivity_w_m_k(s),
                m.emissivity,
                h,
                p.melt_c - AMBIENT_C,
                p.h_lo,
                p.h_hi,
                ids[0],
                ids[1],
                p.ratio,
                lo_d,
                hi_d,
                boil,
                m.vapour_latent_j_kg,
                vapour,
            ];
            mats[k + 1][..16].copy_from_slice(&row);
            mats[k + 1][16..24].copy_from_slice(&salt);
            mats[k + 1][24] = eff(m);
            h0[k + 1] = h;
        }
        let tool = gpu.storage("heat tool", (4 * (PILOT_AT + 4)) as u64);
        let air_bufs = air::Bufs { params, kind: b.kind, tool: &tool };
        let air_grid = Air::new(gpu, cfg, air_bufs, settings, heat_unit, lo, settings.heat.tool_max_c - AMBIENT_C);
        let sc = air_grid.scale;
        let mut header = [0.0; ROW];
        // Then the air (ADR 0052): matter cells a side of its cell, its cell's capacity J/K, kg a mass unit, its width.
        // Then its soot's absorption, 1/m a unit a kelvin (ADR 0054).
        let side = sc.cell as f32 * 2.0 * settings.pixel_size_m;
        let kappa = settings.air.soot_kappa_m_k * sc.unit_kg / (side * side * settings.pixel_size_m * settings.air.soot_density_kg_m3);
        header[..11].copy_from_slice(&[
            settings.heat.air_w_m2_k,
            air,
            lo,
            hi,
            1.0 / settings.tick_hz as f32,
            if sc.on { sc.cell as f32 } else { 0.0 },
            sc.cap_j_k,
            sc.unit_kg,
            sc.nx as f32,
            kappa,
            settings.heat.bubble_rise_m_s,
        ]);
        // Then fire as pixels (ADR 0074), heat.wgsl's `fire_px_kg`, `burn_rate` and `flame_flux`.
        // `fire_px_kg` counts 1.5 cm pixels of flame gas a kg: at a world scale k (pixel-game-4#218) a pixel is k^3 the
        // volume, so k^3 fewer.
        let fire_px_kg = settings.heat.fire_px_kg * (PLAY_PIXEL_M / settings.play_pixel_m).powi(3);
        header[11..14].copy_from_slice(&[fire_px_kg, settings.heat.burn_kg_m2_s, settings.heat.flame_w_m2]);
        // Then the largest effusivity (ADR 0082), heat.wgsl's `e_max`.
        header[14] = e_max;
        // And how many times deeper the air's column is than the slice (`air.depth_m`), airview.wgsl's dilution.
        header[15] = sc.dilution;
        // And Babrauskas's k beta, 1/m, for the burning pool's rate against its width (heat.wgsl `burn_kbeta`).
        header[25] = settings.heat.burn_kbeta_per_m;
        header[26] = sc.depth * s;
        header[27] = settings.air.heat_capacity_slope_per_k;
        mats[0] = header;
        let mats_b = gpu.storage_init("heat materials", bytemuck::cast_slice(&mats));
        let nc = cfg.nx * cfg.ny;
        let cells = gpu.storage("heat cells", 4 * u64::from(CELL_WORDS * nc));
        let dtemp = gpu.storage("heat change", 4 * DTEMP_WORDS * u64::from(nc));
        // Words 16 on are each row's running balance of retired particles (heat.wgsl), starting at a half so it rounds.
        let mut out_init = vec![0u32; 16 + table.len() + 1];
        out_init[16..].fill(0x8000);
        let out = gpu.storage_init("heat to air", bytemuck::cast_slice(&out_init));
        let gas = gpu.storage("fire and smoke", 32 * u64::from(GAS_SLOTS));
        let m =
            gpu.module("heat", &format!("{}{}{}", include_str!("shaders/heat.wgsl"), include_str!("shaders/pool.wgsl"), include_str!("shaders/gas.wgsl")), 10);
        let c = Cfg { a: cap_unit.to_bits(), b: heat_unit.to_bits(), c: k_max.to_bits(), ..cfg };
        let bufs = [b.parts, &state, &mats_b, &cells, &dtemp, b.solid, &out, &tool, &air_grid.q, &gas];
        let bind = gpu.bind(&m, Cfg { d: 0, ..c }, params, &bufs);
        // Conduct reads the contacts' ages one half of `dtemp` and writes the other, swapping each tick (ADR 0082).
        let ages = [bind, gpu.bind(&m, Cfg { d: 1, ..c }, params, &bufs)];
        let zero_m = gpu.module("zero", include_str!("shaders/zero.wgsl"), 1);
        let zero = gpu.pipe(&zero_m, "zero");
        let mut ops = vec![
            Op { pipe: zero, bind: gpu.bind(&zero_m, Cfg { n: CELL_WORDS * nc, ..cfg }, params, &[&cells]), groups: groups(CELL_WORDS * nc) },
            Op { pipe: zero, bind: gpu.bind(&zero_m, Cfg { n: 8, ..cfg }, params, &[&out]), groups: groups(8) },
        ];
        let light = Op { pipe: gpu.pipe(&m, "gas_light"), bind, groups: groups(LIGHT_MAX as u32) };
        let beam = Op { pipe: gpu.pipe(&m, "beam"), bind, groups: groups(BEAM_MAX as u32) };
        // The fire brush goes after the gather, which it reads, and the fire before conduct, which reads its marks.
        for (name, n) in [("gather", capacity), ("gas_move", GAS_SLOTS), ("conduct", nc), ("hand_back", capacity), ("dissolve", capacity)] {
            ops.push(Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) });
        }
        let on = states.iter().any(|q| q.h != 0.0);
        Heat {
            state,
            mats: mats_b,
            out,
            ops,
            tool,
            pending: None,
            tool_w_m2: [settings.heat.tool_low_w_m2, settings.heat.tool_medium_w_m2, settings.heat.tool_high_w_m2, settings.heat.tool_max_w_m2],
            tool_default: match settings.heat.tool_default.as_str() {
                "low" => 0,
                "high" => 2,
                "max" => 3,
                _ => 1,
            },
            on,
            h0,
            header,
            heat_unit,
            to_air_j: 0.0,
            boiled_kg: [0.0; 2],
            column_sources: [0.0; 3],
            clamp_j: [0.0; 2],
            mass_j: 0.0,
            dissolved_kg: 0.0,
            salt_unit_kg,
            units,
            solute,
            air: air_grid,
            tool_live: false,
            gas,
            light,
            lighting: None,
            light_per_m2: LIGHT_PER_M2 * (PLAY_PIXEL_M / settings.play_pixel_m).powi(2),
            piloting: None,
            pilot_live: false,
            pilot_k: (settings.heat.pilot_c - settings.heat.air_c).max(0.0),
            puffs: Vec::new(),
            puffs_live: false,
            beam,
            beams: Vec::new(),
            beam_j: 0.0,
            gas_px: [0; 2],
            ages,
            tick: 0,
        }
    }

    /// Whether `material` (a particle's word) needs the pass: it spawns off the ambient, or dissolves (ADR 0053).
    pub fn spawns_hot(&self, word: u32) -> bool {
        let m = (word & 0xffff) as usize;
        self.h0.get(m).is_some_and(|&h| h != 0.0) || self.solute.get(m).copied().unwrap_or(false)
    }

    /// The ambient air, C.
    pub fn air_c(&self) -> f32 {
        self.header[1] + AMBIENT_C
    }

    /// The states in place of the solver's, from slot 0.
    pub fn upload(&mut self, queue: &wgpu::Queue, states: &[State]) {
        if !states.is_empty() {
            queue.write_buffer(&self.state, 0, bytemuck::cast_slice(states));
        }
        self.on |= states.iter().any(|q| q.h != 0.0);
    }

    /// The heat tool over the next tick: within `radius_m` of (x, y) m, the matter surface open to the air takes a heat
    /// flux (#136), `sign` times the high flux, warming for a positive one and cooling for a negative, falling off
    /// smoothly to the edge and held inside the tool's range. Turns the pass on.
    pub fn warm(&mut self, x: f32, y: f32, radius_m: f32, sign: f32) {
        if !(x.is_finite() && y.is_finite() && radius_m > 0.0 && radius_m.is_finite()) {
            return;
        }
        self.pending = Some([x, y, radius_m, sign.clamp(-1.0, 1.0) * self.tool_w_m2[3]]);
        self.on = true;
    }

    /// The tool's four fluxes as shares of the top one (low, medium, high, max), for `warm`'s `sign`, then the default's
    /// index, 0 to 3.
    pub fn tool_levels(&self) -> [f32; 5] {
        let hi = self.tool_w_m2[3].max(1e-9);
        [self.tool_w_m2[0] / hi, self.tool_w_m2[1] / hi, self.tool_w_m2[2] / hi, 1.0, self.tool_default as f32]
    }

    /// An igniter's pilot flame over the next tick (#154): the air within `radius_m` of (x, y) m held at least at the
    /// pilot's temperature, `heat.pilot_c`. Turns the pass on.
    pub fn pilot(&mut self, x: f32, y: f32, radius_m: f32) {
        if !(x.is_finite() && y.is_finite() && radius_m > 0.0 && radius_m.is_finite()) {
            return;
        }
        self.piloting = Some([x, y, radius_m, self.pilot_k]);
        self.on = true;
    }

    /// Lights fire pixels over the next tick (ADR 0074) in the air within `radius_m` of (x, y) m, a few hundred a
    /// square metre: the fire brush. Turns the pass on.
    pub fn light(&mut self, x: f32, y: f32, radius_m: f32) {
        if !(x.is_finite() && y.is_finite() && radius_m > 0.0 && radius_m.is_finite()) {
            return;
        }
        let n = (self.light_per_m2 * std::f32::consts::PI * radius_m * radius_m).ceil().min(LIGHT_MAX);
        self.lighting = Some([x, y, radius_m, n]);
        self.on = true;
    }

    /// A puff into the air over the next tick (#166): `soot_kg` and `heat_j` spread over the open air within `radius_m`
    /// of (x, y) m, densest at the centre. A crater's fines and a muzzle's smoke go in as soot (a reuse, labelled in
    /// jp-play's `impact/puff.rs`). Nothing without air. Turns the pass on.
    pub fn puff(&mut self, x: f32, y: f32, radius_m: f32, soot_kg: f32, heat_j: f32) {
        let ok = [x, y, radius_m, soot_kg, heat_j].iter().all(|v| v.is_finite());
        if !(ok && self.air.scale.on && radius_m > 0.0 && soot_kg >= 0.0 && heat_j >= 0.0) {
            return;
        }
        let p = [x, y, radius_m, soot_kg / self.air.scale.unit_kg, heat_j / self.heat_unit];
        if self.puffs.len() < PUFF_MAX {
            self.puffs.push(p);
        } else if let Some(last) = self.puffs.last_mut() {
            last[3] += p[3];
            last[4] += p[4];
        }
        self.on = true;
    }

    /// A laser ray's stop for the next tick (pixel-game-4#111): `heat_j` into the first cell holding matter along
    /// (ux, uy) from about (x, y) m, by its absorptance. Turns the pass on.
    pub fn beam(&mut self, x: f32, y: f32, u: [f32; 2], heat_j: f32) {
        if !([x, y, u[0], u[1], heat_j].iter().all(|v| v.is_finite()) && heat_j > 0.0) {
            return;
        }
        let q = heat_j / self.heat_unit;
        if self.beams.len() < BEAM_MAX {
            self.beams.push([x, y, u[0], u[1], q]);
        } else if let Some(last) = self.beams.last_mut() {
            last[4] += q;
        }
        self.on = true;
    }

    /// The pass for a tick of `dt_s` into `pass`, once heat is on; the tick's length is written first, and the tool's
    /// block if it is in use, the tool's dispatch going first.
    pub fn encode(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
        if !self.on {
            return;
        }
        if self.header[4] != dt_s {
            self.header[4] = dt_s;
            gpu.queue.write_buffer(&self.mats, 0, bytemuck::cast_slice(&self.header));
        }
        // The zeroing first, then the tool's block, which `conduct` applies and tallies, then the rest.
        gpu.encode(pass, &self.ops[..2]);
        let lit = self.lighting.take();
        if let Some(t) = self.pending.take() {
            gpu.queue.write_buffer(&self.tool, 0, bytemuck::cast_slice(&t));
            self.tool_live = true;
        } else if self.tool_live {
            gpu.queue.write_buffer(&self.tool, 0, bytemuck::cast_slice(&[0.0f32; 4]));
            self.tool_live = false;
        }
        if let Some(p) = self.piloting.take() {
            gpu.queue.write_buffer(&self.tool, (4 * PILOT_AT) as u64, bytemuck::cast_slice(&p));
            self.pilot_live = true;
        } else if self.pilot_live {
            gpu.queue.write_buffer(&self.tool, (4 * PILOT_AT) as u64, bytemuck::cast_slice(&[0.0f32; 4]));
            self.pilot_live = false;
        }
        if !self.puffs.is_empty() || self.puffs_live {
            let mut w = vec![0.0f32; 4 + self.puffs.len() * PUFF_WORDS];
            w[0] = self.puffs.len() as f32;
            for (k, p) in self.puffs.iter().enumerate() {
                w[4 + k * PUFF_WORDS..4 + k * PUFF_WORDS + 5].copy_from_slice(p);
            }
            gpu.queue.write_buffer(&self.tool, 32, bytemuck::cast_slice(&w));
            self.puffs_live = !self.puffs.is_empty();
            self.puffs.clear();
        }
        self.tick = self.tick.wrapping_add(1);
        self.ops[CONDUCT].bind = self.ages[(self.tick & 1) as usize];
        let (_, rest) = self.ops.split_at(2);
        let (gather, rest) = rest.split_at(1);
        gpu.encode(pass, gather);
        if let Some(l) = lit {
            gpu.queue.write_buffer(&self.tool, 16, bytemuck::cast_slice(&l));
            gpu.encode(pass, std::slice::from_ref(&self.light));
        }
        // The laser's spots after the gather, whose capacities it reads, and before the hand-back, which shares them.
        if !self.beams.is_empty() {
            let mut w = vec![0.0f32; 4 + self.beams.len() * BEAM_WORDS];
            w[0] = self.beams.len() as f32;
            for (k, b) in self.beams.iter().enumerate() {
                w[4 + k * BEAM_WORDS..4 + k * BEAM_WORDS + 5].copy_from_slice(b);
            }
            gpu.queue.write_buffer(&self.tool, (4 * BEAM_AT) as u64, bytemuck::cast_slice(&w));
            gpu.encode(pass, std::slice::from_ref(&self.beam));
            self.beams.clear();
        }
        // Only the fire brush reads words 4 to 7, and only on the ticks it is dispatched, so they are never cleared.
        gpu.encode(pass, rest);
        self.air.encode(gpu, pass, dt_s);
    }

    /// The pass's kernels under one phase name, for profiling.
    pub fn plan(&self) -> Vec<(&'static str, &Op)> {
        self.ops.iter().map(|op| ("heat", op)).chain(self.air.plan().map(|op| ("air", op))).collect()
    }

    /// Reads the heat the last tick lost to the air, once it has run; waits on the device.
    pub fn collect(&mut self, gpu: &Gpu) -> Result<(), String> {
        if !self.on {
            return Ok(());
        }
        let b = gpu.read(&self.out, 64)?;
        let w: &[i32] = bytemuck::try_cast_slice(&b).map_err(|e| format!("{e}"))?;
        // Less what the tool and the flames put in (ADR 0074).
        self.to_air_j = (f64::from(w[0]) - f64::from(w[3]) - f64::from(w[5])) * f64::from(self.heat_unit);
        self.gas_px = [w[6].max(0) as u32, w[7].max(0) as u32];
        self.boiled_kg = [w[1], w[2]].map(|u| f64::from(u) * f64::from(self.air.scale.unit_kg));
        self.column_sources =
            [f64::from(w[11]) * f64::from(self.air.scale.unit_kg), f64::from(w[12]) * f64::from(self.heat_unit), f64::from(w[13]) * f64::from(self.heat_unit)];
        self.dissolved_kg = f64::from(w[4]) * f64::from(self.salt_unit_kg);
        // The guard's words are not zeroed with the tick's (word 8 is the gas clock): read, then cleared.
        self.clamp_j = [w[9], w[10]].map(|q| f64::from(q) * f64::from(self.heat_unit));
        // Word 14 is the phase change's bookkeeping (heat.wgsl); 11 to 13 are the column's, zeroed each tick by gas.wgsl.
        self.mass_j = f64::from(w[14]) * f64::from(self.heat_unit);
        // And the laser's, word 15, the same way.
        self.beam_j += f64::from(w[15]) * f64::from(self.heat_unit);
        gpu.queue.write_buffer(&self.out, 36, &[0u8; 8]);
        gpu.queue.write_buffer(&self.out, 56, &[0u8; 8]);
        Ok(())
    }
}

/// The heat and the air read from the solver, and its tools.
impl crate::GpuMatter {
    /// The air's totals (ADR 0052); waits on the device.
    pub fn air(&self) -> Result<air::AirReading, String> {
        self.heat.air.read(&self.gpu, self.heat.heat_unit, self.heat.air_c())
    }

    /// The air cell by cell (ADR 0052), for measuring and drawing its look; waits on the device.
    pub fn air_field(&self) -> Result<air::AirField, String> {
        self.heat.air.field(&self.gpu, self.heat.heat_unit, self.heat.air_c(), self.p.s)
    }

    /// The heat tool for the next tick (ADR 0048): centre x, y and radius m, `sign` 1 heating and -1 cooling.
    pub fn warm(&mut self, x_m: f32, y_m: f32, radius_m: f32, sign: f32) {
        self.heat.warm(x_m, y_m, radius_m, sign);
    }

    /// The tool's fluxes as shares of the high one, then the default's index (heat.rs `tool_levels`).
    pub fn tool_levels(&self) -> [f32; 5] {
        self.heat.tool_levels()
    }

    /// An igniter's pilot flame for the next tick (#154): the air within `radius_m` of (x, y) m held at its temperature.
    pub fn pilot(&mut self, x_m: f32, y_m: f32, radius_m: f32) {
        self.heat.pilot(x_m, y_m, radius_m);
    }

    /// The fire brush for the next tick (ADR 0074): fire pixels lit within `radius_m` of (x, y) m.
    pub fn light(&mut self, x_m: f32, y_m: f32, radius_m: f32) {
        self.heat.light(x_m, y_m, radius_m);
    }

    /// A laser ray's stop on loose matter for the next tick (heat.rs `Heat::beam`).
    pub fn beam(&mut self, x_m: f32, y_m: f32, u: [f32; 2], heat_j: f32) {
        self.heat.beam(x_m, y_m, u, heat_j);
    }

    /// The laser's heat the matter took since the last call, J; the tally restarts.
    pub fn take_beam_j(&mut self) -> f64 {
        std::mem::take(&mut self.heat.beam_j)
    }

    /// Fire and smoke pixels alive at the last tick (ADR 0074).
    pub fn gas_px(&self) -> [u32; 2] {
        self.heat.gas_px
    }

    /// Whether there is air over the matter (ADR 0052).
    pub fn air_on(&self) -> bool {
        self.heat.on && self.heat.air.scale.on
    }

    /// Heat the matter gave up in the last tick, J (ADR 0045): to the air, to the surroundings, and as latent heat, less
    /// what the heat tool put in.
    pub fn heat_to_air_j(&self) -> f64 {
        self.heat.to_air_j
    }

    /// Off-slice pool fuel kg, extra thermal J, and total thermal input J to air this tick (#154).
    pub fn column_sources(&self) -> [f64; 3] {
        self.heat.column_sources
    }

    /// Vapour boiled off the matter in the last tick, kg: fuel, steam (ADR 0052).
    pub fn boiled_kg(&self) -> [f64; 2] {
        self.heat.boiled_kg
    }

    /// Heat the temperature guard took since the last read, J: hot end removed (positive), cold end added (negative)
    /// (ADR 0087).
    pub fn heat_clamp_j(&self) -> [f64; 2] {
        self.heat.clamp_j
    }

    /// Energy the change of form's mass bookkeeping moved since the last read, J (pixel-game-4#149).
    pub fn heat_mass_j(&self) -> f64 {
        self.heat.mass_j
    }

    /// Reads the heat pass's tallies of the last tick (`heat_to_air_j`, `boiled_kg`, `heat_clamp_j`); waits on the
    /// device. The stepping path does this each tick; the live path only when asked.
    pub fn collect_heat(&mut self) -> Result<(), String> {
        self.heat.collect(&self.gpu)
    }

    /// Drops the particles that boiled away (heat.wgsl puts them below the box, ADR 0052) from the solver and from
    /// `world`, whose particles were just read back; the rest keep the units they have already boiled. The live view
    /// does this on the GPU (`live/pour.rs`); this is the harness's, a readback a tick.
    pub fn drop_gone(&mut self, world: &mut World) -> Result<(), String> {
        let np = (self.p.np as usize).min(world.particles.len());
        // Below the world, or past the overhead band's ceiling (ADR 0078), where g2p leaves it at rest.
        let ceil = self.p.ceil;
        let stays = |y: f32| (0.0..=ceil).contains(&y);
        if world.particles.y_m.iter().take(np).all(|&y| stays(y)) {
            return Ok(());
        }
        let bytes = self.gpu.read(&self.heat.state, STATE_BYTES * np as u64)?;
        let states: &[State] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
        let kept: Vec<State> = states.iter().zip(&world.particles.y_m).filter(|(_, y)| stays(**y)).map(|(q, _)| *q).collect();
        world.particles.retain(|p, k| stays(p.y_m[k]));
        self.upload(world)?;
        self.heat.upload(&self.gpu.queue, &kept);
        Ok(())
    }
}
