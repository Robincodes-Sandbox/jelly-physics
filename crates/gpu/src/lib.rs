//! The matter solver on the GPU (ADR 0011): the same staggered grid, APIC transfers and pressure projection as
//! `jp-matter`, as wgpu compute kernels. The CPU solver stays the reference; this one is judged by the same bands.
//!
//! Scope: thin liquids of several densities (ADR 0037) and grains without friction yet (ADR 0038) in a box whose
//! ground can be edited; no viscosity. Deterministic per device: the
//! scatter sums fixed-point integers with atomics, every reduction is a fixed tree, iteration counts are fixed.

mod friction;
mod ground;
mod kernels;
mod taken;
mod live;
mod probe;
mod solve;

use bytemuck::{Pod, Zeroable};
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::{Particles, World, CHUNK_SIZE};
use kernels::{groups, Cfg, Gpu, Op};
pub use live::{Input, Live, Look, Rows};
/// For a caller that makes its own surface target, such as a browser canvas.
pub use wgpu;
use solve::{Shared, Solver};

/// Cells of empty margin around the box (as in `jp-matter`).
const MARGIN: i32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Params {
    nx: u32,
    ny: u32,
    np: u32,
    ncell: u32,
    ox: f32,
    oy: f32,
    h: f32,
    s: f32,
    dt: f32,
    g: f32,
    fill: f32,
    corr: f32,
    omega: f32,
    mgk: f32,
    /// The FLIP fraction this substep keeps, flip_relax_s / (flip_relax_s + dt) (ADR 0014).
    flip: f32,
    /// The slip's drag coefficient (jp-matter's slip.rs).
    cd: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Part {
    x: [f32; 2],
    v: [f32; 2],
    cu: [f32; 2],
    cv: [f32; 2],
    /// The material with its colour seed above (`taken::word`), and its density relative to the reference liquid's
    /// less one (`taken.rs`).
    m: u32,
    d: f32,
}

/// One particle's bytes on the GPU.
pub(crate) const PART_BYTES: u64 = std::mem::size_of::<Part>() as u64;

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuStats {
    pub substeps: u32,
    pub max_speed_m_s: f32,
}

pub struct GpuMatter {
    gpu: Gpu,
    params: wgpu::Buffer,
    p: Params,
    parts: wgpu::Buffer,
    /// Particles per cell, from the last substep's scatter.
    count: wgpu::Buffer,
    stat: wgpu::Buffer,
    tick_ops: Vec<Op>,
    substep_ops: Vec<Op>,
    /// The grains' friction (friction.rs), encoded into the substep at `friction_at` once `grains` is set.
    friction_ops: Vec<Op>,
    friction_at: usize,
    pub(crate) grains: bool,
    /// Named phases of `substep_ops`, by end index.
    phases: Vec<(&'static str, usize)>,
    cfl: f32,
    flip_relax_s: f32,
    max_substeps: u32,
    max_substep_s: f32,
    vmax: f32,
    pub adapter: String,
    pub levels: usize,
    pub cells: (u32, u32),
    /// The box's bottom-left world pixel.
    pub origin_px: (i32, i32),
    /// Particle slots: `p.np` are live, the rest wait for `live` to pour into them.
    capacity: u32,
    /// Kept for `probe`: the solver's recordings, the cell kinds and the pressure right-hand side.
    solver: Solver,
    kind: wgpu::Buffer,
    b1: wgpu::Buffer,
    /// The fixed terrain, edited in place by `set_ground`.
    ground: ground::Ground,
    taken: taken::Taken,
}

fn box_of(world: &World, table: &Table) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (k, ch) in world.chunks() {
        for (i, &m) in ch.material.iter().enumerate() {
            if table.family(MaterialId(m)) == Some(Family::Solid) {
                let (x, y) = (k.x * CHUNK_SIZE + i as i32 % CHUNK_SIZE, k.y * CHUNK_SIZE + i as i32 / CHUNK_SIZE);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x0, y0, x1, y1)
}

impl GpuMatter {
    /// Takes the world's particles and fixed terrain at this moment; the terrain is fixed for the run.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(world: &World, table: &Table, settings: &Settings) -> Result<GpuMatter, String> {
        GpuMatter::with_room(world, table, settings, world.particles.len() as u32)
    }

    /// As `new`, with room for `capacity` particles, so a world that gains matter can be `upload`ed again.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_room(world: &World, table: &Table, settings: &Settings, capacity: u32) -> Result<GpuMatter, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (gpu, adapter, _) = pollster::block_on(device(&instance, None))?;
        GpuMatter::build(gpu, adapter, world, table, settings, capacity)
    }

    /// The world's particles in place of the solver's, the box and terrain kept: for a world whose commands added or
    /// removed matter since the last step. Errs past the capacity.
    pub fn upload(&mut self, world: &World) -> Result<(), String> {
        let parts = self.taken.parts_of(world)?;
        if parts.len() > self.capacity as usize {
            return Err(format!("{} particles, room for {}", parts.len(), self.capacity));
        }
        self.gpu.queue.write_buffer(&self.parts, 0, bytemuck::cast_slice(&parts));
        self.p.np = parts.len() as u32;
        self.grains = parts.iter().any(|q| self.taken.is_grain(q.m));
        Ok(())
    }

    /// As `new`, on a given device, with room for `capacity` particles.
    fn build(mut gpu: Gpu, adapter: String, world: &World, table: &Table, settings: &Settings, capacity: u32) -> Result<GpuMatter, String> {
        let s = settings.pixel_size_m;
        let pa = &world.particles;
        if capacity == 0 {
            return Err("no particles".into());
        }
        let taken = taken::Taken::new(table, settings);
        let mut parts_host = taken.parts_of(world)?;
        let (mut x0, mut y0, mut x1, mut y1) = box_of(world, table);
        if x0 > x1 && pa.is_empty() {
            return Err("nothing to hold the liquid: no terrain and no particles".into());
        }
        for k in 0..pa.len() {
            let (px, py) = (jp_base::dmath::floor_i32(pa.x_m[k] / s), jp_base::dmath::floor_i32(pa.y_m[k] / s));
            (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px), y1.max(py));
        }
        let ox_px = x0.div_euclid(2) * 2 - 2 * MARGIN;
        let oy_px = y0.div_euclid(2) * 2 - 2 * MARGIN;
        let nx = ((x1 - ox_px) / 2 + 1 + MARGIN) as u32;
        let ny = ((y1 - oy_px) / 2 + 1 + MARGIN) as u32;
        let nc = nx * ny;

        let capacity = capacity.max(pa.len() as u32);
        let m = &settings.matter;
        let p = Params {
            nx,
            ny,
            np: pa.len() as u32,
            ncell: nc,
            ox: ox_px as f32 * s,
            oy: oy_px as f32 * s,
            h: 2.0 * s,
            s,
            dt: 1.0 / settings.tick_hz as f32,
            g: settings.gravity_m_s2,
            fill: m.matter_cell_fill,
            corr: m.density_correction,
            omega: m.multigrid_weight,
            mgk: m.multigrid_correction,
            flip: 0.0,
            cd: m.slip_drag_coefficient,
        };
        let params = gpu.storage_uniform(&p);

        // Fixed terrain: solid pixels, and the cells they make (`ground::cell`).
        let (pw, ph) = (2 * nx as usize, 2 * ny as usize);
        let mut solid_px = vec![0u32; pw * ph];
        for (y, row) in solid_px.chunks_mut(pw).enumerate() {
            for (x, v) in row.iter_mut().enumerate() {
                let m = world.material_at(ox_px + x as i32, oy_px + y as i32);
                *v = u32::from(table.family(m) == Some(Family::Solid));
            }
        }
        let solid_cell: Vec<u32> = (0..nc as usize).map(|c| ground::cell(&solid_px, pw, c % nx as usize, c / nx as usize)).collect();
        parts_host.resize(capacity as usize, Part::default());

        let nf = (nx + 1) * ny + nx * (ny + 1);
        let w4 = |n: u32| 4 * u64::from(n);
        let parts = gpu.storage_init("particles", bytemuck::cast_slice(&parts_host));
        let acc = gpu.storage("scatter", w4(3 * nf));
        let cellacc = gpu.storage("cell scatter", w4(2 * nc));
        let (wf, slipc) = (gpu.storage("face weights", w4(nf)), gpu.storage("slip cells", w4(nc)));
        let count = gpu.storage("count", w4(nc));
        let solid = gpu.storage_init("solid cells", bytemuck::cast_slice(&solid_cell));
        let solid_pxb = gpu.storage_init("solid pixels", bytemuck::cast_slice(&solid_px));
        let kind = gpu.storage("kind", w4(nc));
        let (vel, valid, vel2, valid2, dvel) =
            (gpu.storage("vel", w4(nf)), gpu.storage("valid", w4(nf)), gpu.storage("vel2", w4(nf)), gpu.storage("valid2", w4(nf)), gpu.storage("dvel", w4(nf)));
        let (b1, b2) = (gpu.storage("b1", w4(nc)), gpu.storage("b2", w4(nc)));
        let stat = gpu.storage("stat", 16);
        let (old, oldv) = (gpu.storage("old", w4(nf)), gpu.storage("old valid", w4(nf)));

        let solver = Solver::new(
            &mut gpu,
            &Shared { params: &params, kind: &kind, wf: &wf, nx, ny, coarsest_cells: settings.gpu.coarsest_cells, coarse_sweep_pairs: settings.gpu.coarse_sweep_pairs },
            &[(&b1, true), (&b2, false)],
        );
        let zero_m = gpu.module("zero", include_str!("shaders/zero.wgsl"), 1);
        let p2g_m = gpu.module("p2g", include_str!("shaders/p2g.wgsl"), 4);
        let grid_m = gpu.module("grid", include_str!("shaders/grid.wgsl"), 8);
        let mix_m = gpu.module("mix", include_str!("shaders/mix.wgsl"), 6);
        let upd_m = gpu.module("update", include_str!("shaders/update.wgsl"), 7);
        let g2p_m = gpu.module("g2p", include_str!("shaders/g2p.wgsl"), 7);
        let zero = gpu.pipe(&zero_m, "zero");
        let cfg = Cfg { nx, ny, n: nc, ..Cfg::default() };
        let zero_op = |gpu: &mut Gpu, b: &wgpu::Buffer, n: u32| Op { pipe: zero, bind: gpu.bind(&zero_m, Cfg { n, ..cfg }, &params, &[b]), groups: groups(n) };
        let tick_ops = vec![zero_op(&mut gpu, &stat, 4)];
        let mut ops = vec![zero_op(&mut gpu, &acc, 3 * nf), zero_op(&mut gpu, &count, nc), zero_op(&mut gpu, &cellacc, 2 * nc)];
        let gp = |n: u32| groups(n);
        let b = gpu.bind(&p2g_m, cfg, &params, &[&parts, &acc, &count, &cellacc]);
        ops.push(Op { pipe: gpu.pipe(&p2g_m, "p2g"), bind: b, groups: gp(capacity) });
        let mut phases = vec![("scatter", ops.len())];
        let gb = gpu.bind(&grid_m, cfg, &params, &[&count, &solid, &kind, &acc, &vel, &valid, &b1, &b2]);
        ops.push(Op { pipe: gpu.pipe(&grid_m, "classify"), bind: gb, groups: gp(nc) });
        ops.push(Op { pipe: gpu.pipe(&grid_m, "faces"), bind: gb, groups: gp(nf) });
        let mb = gpu.bind(&mix_m, cfg, &params, &[&count, &kind, &acc, &cellacc, &wf, &slipc]);
        ops.push(Op { pipe: gpu.pipe(&mix_m, "weights"), bind: mb, groups: gp(nf) });
        ops.push(Op { pipe: gpu.pipe(&mix_m, "mixed"), bind: mb, groups: gp(nc) });
        let ext = gpu.pipe(&upd_m, "extrapolate");
        if m.flip_relax_s > 0.0 {
            // The scatter before any force, extrapolated three layers into `old` for the FLIP increment; vel2 and
            // valid2 are free until the solve's own extrapolation.
            for (from, to) in [((&vel, &valid), (&old, &oldv)), ((&old, &oldv), (&vel2, &valid2)), ((&vel2, &valid2), (&old, &oldv))] {
                let b = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[0], from.0, from.1, to.0, to.1, &wf]);
                ops.push(Op { pipe: ext, bind: b, groups: gp(nf) });
            }
        }
        ops.push(Op { pipe: gpu.pipe(&grid_m, "forces"), bind: gb, groups: gp(nf) });
        ops.push(Op { pipe: gpu.pipe(&grid_m, "rhs"), bind: gb, groups: gp(nc) });
        solver.record_levels(&mut ops);
        phases.push(("grid", ops.len()));
        let grad = gpu.pipe(&upd_m, "gradient");
        let on_vel = gpu.bind(&upd_m, Cfg { a: 1, ..cfg }, &params, &[&kind, &solver.x[0], &vel, &valid, &vel2, &valid2, &wf]);
        let on_dvel = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[1], &dvel, &valid2, &vel2, &valid, &wf]);
        solver.record(&mut ops, 0, settings.gpu.pcg_iterations);
        phases.push(("pressure solve", ops.len()));
        ops.push(Op { pipe: grad, bind: on_vel, groups: gp(nf) });
        ops.push(zero_op(&mut gpu, &dvel, nf));
        solver.record(&mut ops, 1, settings.gpu.correction_iterations);
        ops.push(Op { pipe: grad, bind: on_dvel, groups: gp(nf) });
        phases.push(("overfill solve", ops.len()));
        let back = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[0], &vel2, &valid2, &vel, &valid, &wf]);
        let friction_at = ops.len();
        let rho_ref = table.get(MaterialId(taken.reference)).map_or(1000.0, |m| m.density_kg_m3);
        let fb = friction::Bufs { parts: &parts, count: &count, kind: &kind, cell: &cellacc, vel: &vel, phi: &solver.x[0] };
        let mut zero_f = zero_op;
        let friction_ops = friction::ops(&mut gpu, &params, cfg, fb, (table, rho_ref), (capacity, m.friction_iterations), &mut zero_f);
        let grains = parts_host.iter().any(|q| taken.is_grain(q.m));
        if m.granular_model == jp_materials::GranularModel::Frictional {
            ops.push(Op { pipe: gpu.pipe(&upd_m, "free"), bind: on_vel, groups: gp(nf) });
        }
        ops.push(Op { pipe: ext, bind: on_vel, groups: gp(nf) });
        ops.push(Op { pipe: ext, bind: back, groups: gp(nf) });
        ops.push(Op { pipe: ext, bind: on_vel, groups: gp(nf) });
        phases.push(("extrapolate", ops.len()));
        let gb = gpu.bind(&g2p_m, Cfg { e: taken.grain_mask(), ..cfg }, &params, &[&parts, &vel2, &dvel, &solid_pxb, &stat, &old, &slipc]);
        ops.push(Op { pipe: gpu.pipe(&g2p_m, "g2p"), bind: gb, groups: gp(capacity) });
        phases.push(("gather", ops.len()));

        Ok(GpuMatter {
            levels: solver.levels(),
            gpu,
            params,
            p,
            parts,
            count,
            stat,
            tick_ops,
            substep_ops: ops,
            friction_ops,
            friction_at,
            grains,
            phases,
            cfl: m.cfl,
            flip_relax_s: m.flip_relax_s,
            max_substeps: m.max_substeps,
            max_substep_s: m.max_substep_s,
            vmax: 0.0,
            adapter,
            cells: (nx, ny),
            origin_px: (ox_px, oy_px),
            capacity,
            solver,
            kind,
            b1,
            ground: ground::Ground { px: solid_px, w: pw, solid, solid_pxb },
            taken,
        })
    }

    /// Substeps for a tick of `dt_s` by the CFL on the last fastest speed and at most `max_substep_s` each, with the
    /// substep and its FLIP fraction written into the parameters.
    fn size_substeps(&mut self, dt_s: f32) -> u32 {
        let lo = ((dt_s / self.max_substep_s).ceil() as u32).max(1);
        let n = ((dt_s * self.vmax / (self.cfl * self.p.h)).ceil() as u32).max(lo).min(self.max_substeps);
        self.p.dt = dt_s / n as f32;
        self.p.flip = if self.flip_relax_s > 0.0 { self.flip_relax_s / (self.flip_relax_s + self.p.dt) } else { 0.0 };
        n
    }

    pub fn particles(&self) -> u32 {
        self.p.np
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    pub fn dispatches_per_substep(&self) -> usize {
        self.substep_ops.len() + if self.grains { self.friction_ops.len() } else { 0 }
    }

    /// One substep's dispatches into `pass`, the friction among them once there are grains.
    pub(crate) fn encode_substep(&self, pass: &mut wgpu::ComputePass<'_>) {
        if self.grains {
            self.gpu.encode(pass, &self.substep_ops[..self.friction_at]);
            self.gpu.encode(pass, &self.friction_ops);
            self.gpu.encode(pass, &self.substep_ops[self.friction_at..]);
        } else {
            self.gpu.encode(pass, &self.substep_ops);
        }
    }

    /// One tick of `dt_s`, in equal substeps sized by the CFL on the previous tick's fastest particle.
    pub fn step(&mut self, dt_s: f32) -> Result<GpuStats, String> {
        let n = self.size_substeps(dt_s);
        self.gpu.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&self.p));
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tick") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("tick"), timestamp_writes: None });
            self.gpu.encode(&mut pass, &self.tick_ops);
            for _ in 0..n {
                self.encode_substep(&mut pass);
            }
        }
        self.gpu.queue.submit([enc.finish()]);
        let stat = self.gpu.read(&self.stat, 4)?;
        let v2 = f32::from_bits(u32::from_le_bytes([stat[0], stat[1], stat[2], stat[3]]));
        self.vmax = v2.max(0.0).sqrt();
        Ok(GpuStats { substeps: n, max_speed_m_s: self.vmax })
    }

    /// One substep at the last tick's size, each dispatch its own pass with GPU timestamps, summed by phase and by
    /// kernel: (name, ms, dispatches), phases first. Empty when the adapter has no timestamp queries. Passes cost a
    /// little more than the dispatches inside one pass do.
    pub fn profile(&mut self) -> Result<Vec<(String, f64, usize)>, String> {
        if !self.gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return Ok(vec![]);
        }
        let n = self.substep_ops.len() as u32;
        let set = self.gpu.device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("ops"), ty: wgpu::QueryType::Timestamp, count: 2 * n });
        let resolve = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("timestamps"),
            size: 16 * u64::from(n),
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("profile") });
        for (k, op) in self.substep_ops.iter().enumerate() {
            let k = k as u32;
            let tw = wgpu::ComputePassTimestampWrites { query_set: &set, beginning_of_pass_write_index: Some(2 * k), end_of_pass_write_index: Some(2 * k + 1) };
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: Some(tw) });
            self.gpu.encode(&mut pass, std::slice::from_ref(op));
        }
        enc.resolve_query_set(&set, 0..2 * n, &resolve, 0);
        self.gpu.queue.submit([enc.finish()]);
        let bytes = self.gpu.read(&resolve, 16 * u64::from(n))?;
        let ts: &[u64] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
        let period_ms = f64::from(self.gpu.queue.get_timestamp_period()) * 1e-6;
        let ms = |k: usize| ts[2 * k + 1].wrapping_sub(ts[2 * k]) as f64 * period_ms;
        let mut out: Vec<(String, f64, usize)> = Vec::new();
        let mut start = 0;
        for &(name, end) in &self.phases {
            out.push((name.to_string(), (start..end).map(ms).sum(), end - start));
            start = end;
        }
        let mut kernels: Vec<(String, f64, usize)> = Vec::new();
        for (k, op) in self.substep_ops.iter().enumerate() {
            let name = &self.gpu.pipe_names[op.pipe];
            match kernels.iter_mut().find(|e| &e.0 == name) {
                Some(e) => (e.1, e.2) = (e.1 + ms(k), e.2 + 1),
                None => kernels.push((name.clone(), ms(k), 1)),
            }
        }
        kernels.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.extend(kernels);
        Ok(out)
    }

    /// Writes positions, velocities and affine terms back into `p`, which must be the particles the solver was
    /// built from.
    pub fn read_particles(&self, p: &mut Particles) -> Result<(), String> {
        if self.p.np == 0 {
            return Ok(());
        }
        let bytes = self.gpu.read(&self.parts, PART_BYTES * u64::from(self.p.np))?;
        let parts: &[Part] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
        for (k, q) in parts.iter().enumerate().take(p.len()) {
            (p.x_m[k], p.y_m[k], p.vx_m_s[k], p.vy_m_s[k]) = (q.x[0], q.x[1], q.v[0], q.v[1]);
            (p.cux[k], p.cuy[k], p.cvx[k], p.cvy[k]) = (q.cu[0], q.cu[1], q.cv[0], q.cv[1]);
        }
        Ok(())
    }
}

async fn device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<(Gpu, String, wgpu::Adapter), String> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no GPU adapter: {e}"))?;
    let info = adapter.get_info();
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { label: Some("jp"), required_limits: adapter.limits(),
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default() })
        .await
        .map_err(|e| format!("{e}"))?;
    Ok((Gpu::new(device, queue), format!("{} ({:?})", info.name, info.backend), adapter))
}
