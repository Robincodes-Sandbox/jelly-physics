//! Liquid crossing between the flats (ADR 0050 stage C): `cross.wgsl` trades whole particles between neighbouring
//! flats column by column, one pair a tick, after the substeps and before the leavers go. Without flats it is off and
//! encodes nothing.

use super::look::Look;
use super::{Ctl, flats};
use crate::GpuMatter;
use crate::kernels::{Cfg, Dispatch, Gpu, Op, groups};
use bytemuck::{Pod, Zeroable};

/// How long a unit's discharge takes to die away with no drive, seconds: the friction of the flow between flats.
const TAU_S: f32 = 2.0;
/// Words a side's column keeps (`cross.wgsl` WORDS).
pub(super) const WORDS: u64 = 28;
/// Words a unit keeps (`cross.wgsl` Unit).
const UNIT_WORDS: u32 = 16;
/// Donors a unit may claim a tick (`cross.wgsl` SEL).
const SEL: u64 = 64;

/// `Xp` in cross.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Xp {
    w: u32,
    nflat: u32,
    fh: u32,
    fstride: u32,
    x0: i32,
    y0: i32,
    pair: u32,
    lmask: u32,
    ka: u32,
    ra: u32,
    la: f32,
    lb: f32,
    sa: f32,
    sb: f32,
    dz: f32,
    dt: f32,
    tau: f32,
    used: u32,
    wrote: u32,
    /// `lmask` for ids 32 to 63.
    lmask_hi: u32,
    /// Per material id: kinematic viscosity at the hot point, m^2/s; enthalpy at the hot point and the cold, J/kg; d ln
    /// viscosity per J/kg of cooling, zero where it is fixed.
    visc: [[f32; 4]; crate::taken::MATERIALS],
    /// Per material id, four to an entry: tan of a grain's angle of repose, zero for anything that is no grain.
    tanphi: [[f32; 4]; crate::taken::MATERIALS / 4],
}

impl Default for Xp {
    fn default() -> Xp {
        Xp::zeroed()
    }
}

/// The crossing's state and kernels for one look.
pub(super) struct Cross {
    xp: Xp,
    buf: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::Buffer)>,
    ops: Vec<Op>,
    /// The pair's levels and pixel sizes, front first: the sea's row above each flat's floor, and its pixel in front
    /// pixels.
    level: [f32; 2],
    scale: f32,
    ticks: u64,
    pub(super) on: bool,
}

impl Cross {
    pub(super) fn off() -> Cross {
        Cross { xp: Xp::default(), buf: None, ops: Vec::new(), level: [0.0; 2], scale: 1.0, ticks: 0, on: true }
    }

    /// The crossing for `look`'s flats, with `tally` the particle count `pour.wgsl` keeps; off with one flat.
    pub(super) fn build(matter: &mut GpuMatter, ctl: &Ctl, look: &Look, tally: &wgpu::Buffer, on: bool) -> Cross {
        let mut c = Cross { on, ..Cross::off() };
        if ctl.nflat <= 1 {
            return c;
        }
        let w = ctl.vw;
        c.scale = ctl.fl[1][0] / flats::DEPTH_SCALE;
        c.level = look.flat_level.map(|l| if l.is_finite() { l.clamp(0.0, ctl.fh) } else { 0.0 });
        let nu = matter.taken.kinematic();
        let curve = |m: usize| matter.taken.viscosity_curve.get(m).copied().flatten();
        let visc = std::array::from_fn(|m| curve(m).filter(|_| nu[m] > 0.0).map_or([nu[m], 0.0, 0.0, 0.0], |(_, hot, cold, slope)| [nu[m], hot, cold, slope]));
        // The look's slope for a grain is its repose, tan phi from the material's friction angle.
        let grain = matter.taken.grain_mask();
        let tan = |m: usize| {
            if grain[m / 32] >> (m % 32) & 1 == 1 { look.slopes.get(m).copied().filter(|s| s.is_finite()).map_or(0.0, |s| s.clamp(0.0, 4.0)) } else { 0.0 }
        };
        let tanphi = std::array::from_fn(|k| std::array::from_fn(|j| tan(4 * k + j)));
        c.xp = Xp {
            w,
            nflat: ctl.nflat.min(flats::MAX_FLATS as u32),
            fh: ctl.fh as u32,
            fstride: (ctl.fstride as u32).max(1),
            x0: ctl.vx0,
            y0: ctl.vy0,
            lmask: !grain[0],
            lmask_hi: !grain[1],
            dz: ctl.cam[1][2] * matter.p.s,
            tau: TAU_S,
            visc,
            tanphi,
            ..Xp::default()
        };
        let g = &mut matter.gpu;
        let xb = g.storage_init("crossing", bytemuck::bytes_of(&c.xp));
        let col = g.storage("crossing columns", 4 * 2 * WORDS * u64::from(w));
        let units = g.storage("crossing units", 4 * u64::from(UNIT_WORDS * w) * (flats::MAX_FLATS as u64 - 1));
        let sel = g.storage("crossing donors", 4 * SEL * u64::from(w));
        let args = g.indirect_args("crossing args");
        let argb = g.indirect[args].clone();
        let src =
            format!("{}{}{}", include_str!("../shaders/cross.wgsl"), include_str!("../shaders/cross_grains.wgsl"), include_str!("../shaders/cross_film.wgsl"));
        let m = g.module("cross", &src, 9);
        // Only xclear writes the arguments: a dispatch may not read its own bind group's buffer as them.
        let spare = g.storage("crossing args spare", 16);
        let bufs = |a| [&matter.parts, &matter.heat.state, tally, &matter.ground.solid_pxb, &xb, &col, &units, &sel, a];
        let (b0, b) = (g.bind(&m, Cfg::default(), &matter.params, &bufs(&argb)), g.bind(&m, Cfg::default(), &matter.params, &bufs(&spare)));
        let op = |g: &mut Gpu, name: &str, groups| Op { pipe: g.pipe(&m, name), bind: b, groups };
        let each = Dispatch::Indirect(args);
        c.ops = vec![
            Op { bind: b0, ..op(g, "xclear", groups(2 * w)) },
            op(g, "xcount", each),
            op(g, "xsurf", groups(2 * w)),
            op(g, "xflow", groups(w)),
            op(g, "xclaim", each),
            op(g, "xmove", groups(w)),
            op(g, "xcommit", groups(1)),
        ];
        c.buf = Some((xb, units, col));
        c
    }

    /// The most particles a tick's trades can add.
    pub(super) fn most(&self) -> u32 {
        if self.buf.is_some() && self.on { self.xp.w * 4 * 16 } else { 0 }
    }

    /// Sets the next pair and writes the step, before a tick of `dt_s`; each pair steps every `nflat - 1` ticks.
    pub(super) fn prepare(&mut self, g: &Gpu, dt_s: f32) {
        let Some((xb, _, _)) = &self.buf else { return };
        let pairs = self.xp.nflat.saturating_sub(1).max(1);
        let pair = (self.ticks % u64::from(pairs)) as u32;
        self.ticks += 1;
        let sa = if pair == 0 { 1.0 } else { self.scale };
        let ka = (self.scale / sa).round().clamp(1.0, 4.0) as u32;
        let x = &mut self.xp;
        (x.pair, x.ka, x.ra, x.sa, x.sb) = (pair, ka, ka * ka, sa, self.scale);
        (x.la, x.lb) = (self.level[usize::from(pair > 0)], self.level[1]);
        x.dt = dt_s * pairs as f32;
        g.queue.write_buffer(xb, 0, bytemuck::bytes_of(&self.xp));
    }

    /// The kernels a tick encodes, none while off.
    pub(super) fn ops(&self) -> &[Op] {
        if self.on { &self.ops } else { &[] }
    }

    pub(super) fn encode(&self, g: &Gpu, pass: &mut wgpu::ComputePass<'_>) {
        if self.on {
            g.encode(pass, &self.ops);
        }
    }

    /// The last tick's pair, its columns (per side, a then b, and column: matter count, liquid count, top word, surface,
    /// occupancy, head, viscous words, top grain word, ground, bed) and its units (q, accumulator, trade, material,
    /// claim, levels, film, front, its material, viscosity, whether grains trade, their accumulator, discharge and
    /// excess over repose, as words).
    pub(super) fn read(&self, g: &Gpu) -> Result<(u32, Vec<u32>, Vec<u32>), String> {
        let Some((_, units, col)) = &self.buf else { return Ok((0, Vec::new(), Vec::new())) };
        let c = bytemuck::pod_collect_to_vec(&g.read(col, col.size())?);
        let u: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(units, units.size())?);
        let o = (self.xp.pair * self.xp.w * UNIT_WORDS) as usize;
        Ok((self.xp.pair, c, u[o..o + (UNIT_WORDS * self.xp.w) as usize].to_vec()))
    }

    /// Every unit's discharge and accumulator back to rest.
    pub(super) fn reset(&mut self, g: &Gpu) {
        if let Some((_, units, _)) = &self.buf {
            g.queue.write_buffer(units, 0, &vec![0u8; units.size() as usize]);
        }
        self.ticks = 0;
    }
}
