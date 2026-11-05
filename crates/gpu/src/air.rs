//! The air over the matter (ADR 0052, `shaders/air.wgsl`): a coarse grid carrying velocity, heat, fuel vapour,
//! oxygen, soot and steam. Built and run by the heat pass, which feeds it.

use crate::kernels::{Cfg, Gpu, Op, groups};
use jp_materials::{AMBIENT_C, Settings};

/// Quantities a cell of `q` holds per copy (air.wgsl `NQ`), and its copies: two to step between and the inbox.
pub(crate) const NQ: u32 = 9;
const COPIES: u32 = 3;
/// The tick's tallies after the copies (air.wgsl `TAIL`): the outflow of each carried quantity, the heat the guard
/// took, the fuel burned, the heat the tool (and the puffs) put in, the heat the soot radiated away, the soot the
/// puffs put in (#166).
const TAIL: u32 = 15;
/// The air's mass in units a cell: what the unit of mass is set by.
const UNITS_A_CELL: f32 = 1.0e5;
/// Stefan-Boltzmann, W/m2 K4.
const SIGMA: f32 = 5.670374e-8;
/// The advection substeps a tick at an air cell of two matter cells, and the share a face passes in one (air.wgsl):
/// the substeps scale with 1 / cell so the speed cap stays the same in metres (ADR 0052); the cap follows.
const QSTEPS_AT_2: u32 = 4;
const COURANT: f32 = 0.25;

/// The air's sizes and constants, as heat.wgsl and the view read them from the heat header.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    /// Whether there is air (`cell` 0 in the settings is none); matter cells a side of an air cell, the grid's size in
    /// cells.
    pub on: bool,
    pub cell: u32,
    pub nx: u32,
    pub ny: u32,
    /// A cell's heat capacity, J/K; kg a mass unit.
    pub cap_j_k: f32,
    pub unit_kg: f32,
    /// How many times deeper the air's column is than the slice (`air.depth_m` over a pixel), and so how many
    /// slice-masses a gas unit is: matter's gases arrive diluted by it, the oxygen is that many times larger.
    pub depth: f32,
    /// The share of it the gas units carry (`air.dilute_gas`): 1 when off.
    pub dilution: f32,
    /// A cell's side, m.
    pub side_m: f32,
}

impl Scale {
    pub fn of(settings: &Settings, nx: u32, ny: u32) -> Scale {
        let a = &settings.air;
        let cell = a.cell.clamp(1, 4);
        let side = cell as f32 * 2.0 * settings.pixel_size_m;
        let volume = side * side * settings.pixel_size_m;
        let mass = a.density_kg_m3 * volume;
        let height_m = ny as f32 * 2.0 * settings.pixel_size_m;
        let depth = (if a.depth_m > 0.0 { a.depth_m } else { height_m } / settings.pixel_size_m).max(1.0);
        let dilution = if a.dilute_gas { depth } else { 1.0 };
        Scale {
            on: a.cell > 0,
            cell,
            nx: nx.div_ceil(cell),
            ny: ny.div_ceil(cell),
            cap_j_k: mass * a.specific_heat_j_kg_k,
            unit_kg: mass / UNITS_A_CELL * dilution,
            depth,
            dilution,
            side_m: side,
        }
    }
}

/// What the air holds, summed: its hottest cell, its heat above the ambient, the fuel vapour, oxygen used, soot and steam,
/// the fuel burning, its fastest speed and any velocity not finite. Then the last tick's tallies: what left through the
/// open sides and top (heat, and the four masses), the heat the guard took, the heat the tool put in and the heat
/// the soot radiated out of the box.
#[derive(Clone, Copy, Debug, Default)]
pub struct AirReading {
    pub hottest_c: f32,
    pub heat_j: f64,
    pub kg: [f64; 4],
    pub burning_kg_s: f64,
    pub fastest_m_s: f32,
    pub non_finite: usize,
    pub out_j: f64,
    pub out_kg: [f64; 4],
    pub clamped_j: f64,
    pub tool_j: f64,
    pub radiated_j: f64,
    /// Soot the puffs put in over the tick, kg (#166: a crater's fines and a muzzle's smoke, as soot).
    pub puffed_kg: f64,
    pub dust_units: u64,
    pub dust_deposited_units: u64,
    pub dust_out_units: u64,
    pub dust_injected_units: u64,
    pub dust_refused: u32,
    pub dust_unit_kg: f64,
}

/// The air cell by cell, row 0 at the bottom, from the box's bottom-left corner: temperature C, soot and steam kg/m3.
#[derive(Clone, Debug, Default)]
pub struct AirField {
    pub nx: usize,
    pub ny: usize,
    pub side_m: f32,
    pub t_c: Vec<f32>,
    pub soot_kg_m3: Vec<f32>,
    pub steam_kg_m3: Vec<f32>,
    /// The oxygen used, as a share of the ambient's (0 fresh air, 1 none left).
    pub o2_deficit: Vec<f32>,
    /// The air's column depth in slices (`Scale::depth`).
    pub depth: f32,
}

pub(crate) struct Air {
    pub q: wgpu::Buffer,
    vel: wgpu::Buffer,
    pub scale: Scale,
    ops: Vec<Op>,
    hdr: wgpu::Buffer,
    words: [f32; 29],
}

/// The buffers the air reads besides its own.
pub(crate) struct Bufs<'a> {
    pub params: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub tool: &'a wgpu::Buffer,
    pub parts: &'a wgpu::Buffer,
    pub state: &'a wgpu::Buffer,
    pub capacity: u32,
    pub reference_density: f32,
}

impl Air {
    /// For a matter grid `cfg`, heat counted in `heat_unit` J, the coldest from 20 C `t_lo`, the tool's hottest from
    /// 20 C `tool_hi`.
    pub fn new(gpu: &mut Gpu, cfg: Cfg, b: Bufs, settings: &Settings, heat_unit: f32, t_lo: f32, tool_hi: f32) -> Air {
        let scale = Scale::of(settings, cfg.nx, cfg.ny);
        let a = &settings.air;
        let dt = 1.0 / settings.tick_hz as f32;
        let side = scale.cell as f32 * 2.0 * settings.pixel_size_m;
        let o2 = a.oxygen * UNITS_A_CELL * if a.entrain_alpha > 0.0 { 1.0 } else { scale.depth / scale.dilution };
        let qsteps = (2 * QSTEPS_AT_2).div_ceil(scale.cell).next_multiple_of(2);
        let words = [
            tool_hi,
            scale.cap_j_k,
            heat_unit,
            dt,
            settings.gravity_m_s2,
            a.confinement,
            a.ignite_c - AMBIENT_C,
            a.burn_s,
            scale.unit_kg * a.combustion_j_kg / heat_unit,
            a.oxygen_kg_kg,
            a.soot_kg_kg,
            a.water_kg_kg,
            a.max_c - AMBIENT_C,
            COURANT * qsteps as f32 * side / dt,
            o2,
            settings.heat.air_c - AMBIENT_C,
            scale.cell as f32,
            t_lo,
            // The soot's absorption (ADR 0054): 1/m a unit of soot a kelvin, then the heat units a tick a cell's two
            // faces of the box give off a K4 of a black body.
            a.soot_kappa_m_k * scale.unit_kg / (side * side * settings.pixel_size_m * a.soot_density_kg_m3),
            2.0 * side * side * SIGMA * dt / heat_unit,
            qsteps as f32,
            // The eddy mixing (ADR 0052), D / side2 a second: air.wgsl takes D dt / side2 of it across a face.
            a.mixing_m2_s / (side * side),
            // Entrainment through the box's faces, a share a second (#125).
            a.entrain_per_s,
            // Plume entrainment: alpha, the cell's side m, the deepest column m.
            a.entrain_alpha,
            side,
            scale.depth * settings.pixel_size_m,
            a.heat_capacity_slope_per_k,
            b.reference_density * settings.pixel_size_m.powi(3) / crate::granular::GRID_MASS_UNITS,
            crate::granular::dust_settle_m_s(settings.gravity_m_s2, a.density_kg_m3),
        ];
        let na = scale.nx * scale.ny;
        let hdr = gpu.storage_init("air header", bytemuck::cast_slice(&words));
        let vel = gpu.storage("air velocity", 8 * 2 * u64::from(na));
        let scal = gpu.storage("air pressure", 4 * 4 * u64::from(na));
        let init = vec![0i32; (COPIES * NQ * na + TAIL) as usize];
        let q = gpu.storage_init("air quantities", bytemuck::cast_slice(&init));
        let blk = gpu.storage("air blocked", 4 * u64::from(na));
        let m = gpu.module("air", &format!("{}{}", include_str!("shaders/air.wgsl"), include_str!("shaders/dust.wgsl")), 9);
        let bufs = [b.kind, &vel, &scal, &q, &blk, &hdr, b.tool, b.parts, b.state];
        let base = Cfg { nx: scale.nx, ny: scale.ny, n: na, ..Cfg::default() };
        let mut bind = |c: Cfg| gpu.bind(&m, c, b.params, &bufs);
        let (b0, b_jac) = (bind(base), [bind(Cfg { b: 0, ..base }), bind(Cfg { b: 1, ..base })]);
        let b_carry = [bind(Cfg { a: 0, b: 1, ..base }), bind(Cfg { a: 1, b: 0, ..base })];
        let g = groups(na);
        let mut op = |name: &str, bind: usize| Op { pipe: gpu.pipe(&m, name), bind, groups: g };
        let mut ops = vec![op("cover", b0), op("dust_release", b0), op("absorb", b0), op("curl", b0), op("force", b0), op("advect", b0), op("divergence", b0)];
        ops[1].groups = groups(b.capacity);
        // Even counts, so the pressure and the quantities end in copy 0.
        for k in 0..a.sweeps.max(2).next_multiple_of(2) {
            ops.push(op("jacobi", b_jac[(k % 2) as usize]));
        }
        ops.push(op("project", b0));
        // An even count, so the carried quantities end in copy 0.
        for k in 0..qsteps as usize {
            ops.push(op("carry", b_carry[k % 2]));
        }
        ops.push(op("combust", b0));
        ops.push(op("plume", b0));
        ops.push(op("radiate", b0));
        if !scale.on {
            ops.clear();
        }
        Air { q, vel, scale, ops, hdr, words }
    }

    /// The air's step for a tick of `dt_s` into `pass`.
    pub fn encode(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
        if self.words[3] != dt_s && dt_s > 0.0 {
            let old = self.words[3];
            self.words[3] = dt_s;
            // The speed cap keeps the advection's Courant number whatever the tick.
            self.words[13] *= old / dt_s;
            gpu.queue.write_buffer(&self.hdr, 0, bytemuck::cast_slice(&self.words));
        }
        gpu.encode(pass, &self.ops);
    }

    /// The air's totals once the last tick has run; waits on the device.
    pub fn read(&self, gpu: &Gpu, heat_unit: f32, air_c: f32) -> Result<AirReading, String> {
        let na = (self.scale.nx * self.scale.ny) as usize;
        let b = gpu.read(&self.q, 4 * u64::from(COPIES * NQ * na as u32 + TAIL))?;
        let q: &[i32] = bytemuck::try_cast_slice(&b).map_err(|e| format!("{e}"))?;
        let tail = &q[(COPIES * NQ) as usize * na..];
        let (hu, kg) = (f64::from(heat_unit), f64::from(self.scale.unit_kg));
        let b = gpu.read(&self.vel, 8 * na as u64)?;
        let v: &[[f32; 2]] = bytemuck::try_cast_slice(&b).map_err(|e| format!("{e}"))?;
        let sum = |s: usize| q[s * na..(s + 1) * na].iter().map(|&x| f64::from(x)).sum::<f64>();
        let hottest = q[..na].iter().max().copied().unwrap_or(0);
        Ok(AirReading {
            hottest_c: air_c + jp_materials::air_thermo::temperature_rise(hottest as f32 * heat_unit / self.scale.cap_j_k, self.words[26]),
            heat_j: sum(0) * hu,
            kg: [1, 2, 3, 4].map(|s| sum(s) * kg),
            burning_kg_s: f64::from(tail[7]) * kg / f64::from(self.words[3]),
            fastest_m_s: v.iter().map(|w| w[0].hypot(w[1])).fold(0.0, f32::max),
            non_finite: v.iter().filter(|w| !(w[0].is_finite() && w[1].is_finite())).count(),
            out_j: f64::from(tail[0]) * hu,
            out_kg: [1, 2, 3, 4].map(|s| f64::from(tail[s]) * kg),
            clamped_j: f64::from(tail[6]) * hu,
            tool_j: f64::from(tail[8]) * hu,
            radiated_j: f64::from(tail[9]) * hu,
            puffed_kg: f64::from(tail[10]) * kg,
            dust_units: q[5 * na..6 * na].iter().map(|&x| x as u32 as u64).sum(),
            dust_deposited_units: (0..na).map(|i| q[7 * na + i] as u32 as u64 + ((q[8 * na + i] as u32 as u64) << 32)).sum(),
            dust_out_units: tail[5] as u32 as u64 + ((tail[14] as u32 as u64) << 32),
            dust_injected_units: tail[11] as u32 as u64 + ((tail[12] as u32 as u64) << 32),
            dust_refused: tail[13] as u32,
            dust_unit_kg: f64::from(self.words[27]),
        })
    }

    /// The air cell by cell once the last tick has run; waits on the device.
    pub fn field(&self, gpu: &Gpu, heat_unit: f32, air_c: f32, pixel_m: f32) -> Result<AirField, String> {
        let s = self.scale;
        let na = (s.nx * s.ny) as usize;
        let b = gpu.read(&self.q, 4 * u64::from(NQ * na as u32))?;
        let q: &[i32] = bytemuck::try_cast_slice(&b).map_err(|e| format!("{e}"))?;
        let per_m3 = s.unit_kg / (s.side_m * s.side_m * pixel_m * s.dilution);
        let at = |k: usize| q[k * na..(k + 1) * na].iter().map(|&x| x.max(0) as f32 * per_m3).collect();
        Ok(AirField {
            nx: s.nx as usize,
            ny: s.ny as usize,
            side_m: s.side_m,
            t_c: q[..na].iter().map(|&x| air_c + jp_materials::air_thermo::temperature_rise(x as f32 * heat_unit / s.cap_j_k, self.words[26])).collect(),
            soot_kg_m3: at(3),
            steam_kg_m3: at(4),
            depth: s.dilution,
            o2_deficit: q[2 * na..3 * na].iter().map(|&x| x as f32 / (self.words[14])).collect(),
        })
    }

    pub fn plan(&self) -> impl Iterator<Item = &Op> {
        self.ops.iter()
    }
}
