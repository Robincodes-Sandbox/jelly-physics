//! The matter solver on the GPU (ADR 0011): the same staggered grid, APIC transfers and pressure projection as
//! `jp-matter`, as wgpu compute kernels. The CPU solver stays the reference; this one is judged by the same bands.
//!
//! Scope: thin liquids of several densities (ADR 0037) and grains without friction yet (ADR 0038) in a box whose
//! ground can be edited; no viscosity. Deterministic per device: the
//! scatter sums fixed-point integers with atomics, every reduction is a fixed tree, iteration counts are fixed.

mod air;
mod beans;
mod bodies;
mod bodyvisc;
mod friction;
pub use air::{AirField, AirReading};
mod ground;
mod heat;
pub use heat::{ENV_MAX, EnvironmentRequest};
mod kernels;
mod ledger;
pub use ledger::{Ledger, Line};
mod live;
mod probe;
mod salt;
mod sleep;
mod taken;
mod viscosity;
pub use salt::SaltReading;
pub use sleep::SleepReading;
mod profile;
mod solve;

pub use bodies::MAX_BODIES;
use bytemuck::{Pod, Zeroable};
use jp_materials::{Family, MaterialId, Settings, Table};
use jp_world::{CHUNK_SIZE, Particles, World};
use kernels::{Cfg, Gpu, Op, device, groups};
pub use live::{BodyForces, BodyStamp, Input, Kind, Live, Look, Overlay, Prov, Rows, Smoothing};
use solve::{Shared, Solver};
/// For a caller that makes its own surface target, such as a browser canvas.
pub use wgpu;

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
    /// From this cell row up, gravity times `gk`: the flats behind, worlds at a larger scale (ADR 0050). MAX for none.
    grow: u32,
    gk: f32,
    /// The pressure solve's diagonal per face to a solid cell, as a share of an open face's weight (`tiles.wgsl`).
    anchor: f32,
    /// The tick's substeps when the pour placed matter this tick, else 0: `src` is read over that many (ADR 0061).
    pour_sub: u32,
    /// The overhead band (ADR 0078, jp-world's `Band`): above `top` no grid, matter flying on with drag `kd / (1 + d)`
    /// times its speed squared; above `ceil` it is removed.
    top: f32,
    ceil: f32,
    kd: f32,
    pad: u32,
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
    /// The bean it belongs to (ADR 0086, `beans.wgsl`): its slot plus one, 0 for none; and its place in the bean at
    /// rest, in pixels, as two halves (`pack2x16float`). Not in a bean, `r` is the grain's dilation's f32 bits
    /// (ADR 0102), 0 loose.
    b: u32,
    r: u32,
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
    /// The pour's volume source (ADR 0061): per cell, the particles placed this tick, then those placed into a full
    /// cell.
    src: wgpu::Buffer,
    stat: wgpu::Buffer,
    tick_ops: Vec<Op>,
    substep_ops: Vec<Op>,
    /// The grains' friction (friction.rs), encoded into the substep at `friction_at` once `grains` is set.
    friction_ops: Vec<Op>,
    /// The friction with `bearing_rounds` later rounds of projection and friction before its tail (ADR 0105 fix 3):
    /// without bodies, then with bodies by `shared_cells`. Empty with the kept impulses after the projection.
    friction_rounds: [Vec<Op>; 3],
    /// With the kept impulses early (`bearing_early` or rounds), the friction's leading ops ([`friction::EARLY`]),
    /// encoded before the right-hand side; with `bearing_early_under`, `faces`, `share` and the early `apply`, after
    /// `foot`, `edges` and `widen` with `bearing_under_reach`.
    friction_early: Vec<Op>,
    friction_kept: friction::Kept,
    friction_at: usize,
    /// The bearing lock (lock.wgsl, `bearing_lock`), with bodies and grains: the footings, their gate and the held
    /// faces out of the projection at `body_faces_at`, their weights back before the viscosity and friction at
    /// `friction_at`, and their velocity held again after the friction. Empty when off.
    lock: [Vec<Op>; 3],
    lock_buf: Option<wgpu::Buffer>,
    pub(crate) grains: bool,
    /// Whether any particle could freeze into a grain (ADR 0048): the friction is encoded once heat is on too.
    pub(crate) freezable: bool,
    /// Per material id: a pixel's mass, kg, for a particle read back in another form than it went in.
    pixel_mass_kg: Vec<f32>,
    /// The viscosity (viscosity.rs), encoded once `viscous` is set: the gather and stiff faces at `viscous_pre_at`,
    /// before the projection, the sweeps at `viscous_at` after it (ADR 0047).
    viscous_pre: Vec<Op>,
    viscous_pre_at: usize,
    viscous_ops: Vec<Op>,
    viscous_at: usize,
    pub(crate) viscous: bool,
    /// Bodies as moving terrain (bodies.rs): the faces' velocity encoded at `body_faces_at`, the bodies' term in the
    /// pressure solve at `body_hooks`, the force sums and kick at `body_solved_at` and the push-out after the gather,
    /// once `has_bodies` is set; the shared entries once `shared_cells` is.
    bodies: bodies::GpuBodies,
    body_faces_at: usize,
    body_hooks: solve::Hooks,
    body_solved_at: usize,
    pub(crate) has_bodies: bool,
    pub(crate) shared_cells: bool,
    /// Beans held as one after the gather (ADR 0086), once one is poured.
    pub(crate) beans: beans::Beans,
    /// The reference density, kg/m^3, the pressure's scale.
    pub(crate) rho_ref: f32,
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
    /// Enthalpy beside the particles and its pass once a tick (ADR 0045).
    pub(crate) heat: heat::Heat,
    /// Sleep (sleep.rs, ADR 0050 stage B): encoded at the end of a live tick when `[settle] enabled`.
    pub(crate) sleep: sleep::Sleep,
    /// The energy ledger (ledger.rs): set, the live tick runs its substeps phase by phase and records each one's energy.
    pub ledger: Option<Ledger>,
    led: ledger::Bufs,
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
    /// Diagnosis only (pixel-game-4#162 knock-outs): the heat pass off until hot matter spawns again.
    pub fn knock_heat(&mut self) {
        self.heat.on = false;
    }

    /// The overhead band's top edge, metres (ADR 0078): over it no grid.
    pub fn band_top_m(&self) -> f32 {
        self.p.top
    }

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
        self.heat.upload(&self.gpu.queue, &heat::states_of(world));
        self.heat.on |= parts.iter().any(|q| self.heat.spawns_hot(q.m));
        self.p.np = parts.len() as u32;
        self.grains = parts.iter().any(|q| self.taken.is_grain(q.m));
        self.freezable = parts.iter().any(|q| self.taken.freezes(q.m));
        self.viscous = parts.iter().any(|q| self.taken.is_viscous(q.m));
        Ok(())
    }

    /// As `new`, on a given device, with room for `capacity` particles.
    fn build(mut gpu: Gpu, adapter: String, world: &World, table: &Table, settings: &Settings, capacity: u32) -> Result<GpuMatter, String> {
        let s = settings.pixel_size_m;
        let pa = &world.particles;
        if capacity == 0 {
            return Err("no particles".into());
        }
        if capacity > taken::MAX_PARTICLES {
            return Err(format!("{capacity} particles of room, the view's tags index at most {}", taken::MAX_PARTICLES));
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
        let rho_ref = table.get(MaterialId(taken.reference)).map_or(1000.0, |m| m.density_kg_m3);
        let band = jp_world::Band::of_grid(oy_px, ny, s, m.band_screens);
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
            grow: u32::MAX,
            gk: 1.0,
            anchor: settings.gpu.pressure_anchor,
            pour_sub: 0,
            top: band.top_m,
            ceil: band.ceiling_m,
            // Newton drag on a sphere a pixel across: 3 cd rho_air / (4 rho s) |v| v.
            kd: 0.75 * m.slip_drag_coefficient * settings.air.density_kg_m3 / (rho_ref * s),
            pad: 0,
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
        // After the face sums, each cell's volume deficit (ADR 0102, `p2g.wgsl`); the cells' copy of it is their fourth plane.
        let acc = gpu.storage("scatter", w4(3 * nf + nc));
        let cellacc = gpu.storage("cell scatter", w4(4 * nc));
        let (wf, slipc) = (gpu.storage("face weights", w4(nf)), gpu.storage("slip cells", w4(2 * nc)));
        let count = gpu.storage("count", w4(nc));
        let src = gpu.storage("pour source", w4(2 * nc));
        let solid = gpu.storage_init("solid cells", bytemuck::cast_slice(&solid_cell));
        let solid_pxb = gpu.storage_init("solid pixels", bytemuck::cast_slice(&solid_px));
        let kind = gpu.storage("kind", w4(nc));
        let rest = sleep::Sleep::rest_buffer(&gpu, (nx, ny));
        let (vel, valid, vel2, valid2, dvel) =
            (gpu.storage("vel", w4(nf)), gpu.storage("valid", w4(nf)), gpu.storage("vel2", w4(nf)), gpu.storage("valid2", w4(nf)), gpu.storage("dvel", w4(nf)));
        let (b1, b2) = (gpu.storage("b1", w4(nc)), gpu.storage("b2", w4(nc)));
        let stat = gpu.storage("stat", 16);
        let (old, oldv) = (gpu.storage("old", w4(nf)), gpu.storage("old valid", w4(nf)));

        let solver = Solver::new(
            &mut gpu,
            &Shared {
                params: &params,
                kind: &kind,
                wf: &wf,
                nx,
                ny,
                coarsest_cells: settings.gpu.coarsest_cells,
                coarse_sweep_pairs: settings.gpu.coarse_sweep_pairs,
            },
            // A third, cold, for the later rounds' increments (ADR 0105 fix 3), only when they run.
            &[(&b1, true), (&b2, false), (&b1, false)][..if m.bearing_rounds > 0 { 3 } else { 2 }],
        );
        let zero_m = gpu.module("zero", include_str!("shaders/zero.wgsl"), 1);
        let p2g_m = gpu.module("p2g", include_str!("shaders/p2g.wgsl"), 5);
        let grid_m = gpu.module("grid", include_str!("shaders/grid.wgsl"), 10);
        let mix_m = gpu.module("mix", include_str!("shaders/mix.wgsl"), 6);
        let upd_m = gpu.module("update", include_str!("shaders/update.wgsl"), 7);
        let g2p_m = gpu.module("g2p", include_str!("shaders/g2p.wgsl"), 10);
        let zero = gpu.pipe(&zero_m, "zero");
        let cfg = Cfg { nx, ny, n: nc, ..Cfg::default() };
        let zero_op = |gpu: &mut Gpu, b: &wgpu::Buffer, n: u32| Op { pipe: zero, bind: gpu.bind(&zero_m, Cfg { n, ..cfg }, &params, &[b]), groups: groups(n) };
        let mut tick_ops = vec![zero_op(&mut gpu, &stat, 4)];
        let mut ops = vec![zero_op(&mut gpu, &acc, 3 * nf + nc), zero_op(&mut gpu, &count, nc), zero_op(&mut gpu, &cellacc, 4 * nc)];
        let gp = |n: u32| groups(n);
        let cm = taken.compact_mask();
        let b = gpu.bind(&p2g_m, Cfg { e: cm[0], d: cm[1], ..cfg }, &params, &[&parts, &acc, &count, &cellacc, &rest]);
        ops.push(Op { pipe: gpu.pipe(&p2g_m, "p2g"), bind: b, groups: gp(capacity) });
        let mut phases = vec![("scatter", ops.len())];
        let gb = gpu.bind(&grid_m, cfg, &params, &[&count, &solid, &kind, &acc, &vel, &valid, &b1, &b2, &rest, &src]);
        ops.push(Op { pipe: gpu.pipe(&grid_m, "classify"), bind: gb, groups: gp(nc) });
        ops.push(Op { pipe: gpu.pipe(&grid_m, "faces"), bind: gb, groups: gp(nf) });
        let mb = gpu.bind(&mix_m, Cfg { e: taken.grain_mask()[0], d: taken.grain_mask()[1], ..cfg }, &params, &[&count, &kind, &acc, &cellacc, &wf, &slipc]);
        ops.push(Op { pipe: gpu.pipe(&mix_m, "weights"), bind: mb, groups: gp(nf) });
        ops.push(Op { pipe: gpu.pipe(&mix_m, "mixed"), bind: mb, groups: gp(nc) });
        let viscous_pre_at = ops.len();
        let ext = gpu.pipe(&upd_m, "extrapolate");
        if m.flip_relax_s > 0.0 {
            // The scatter before any force, extrapolated three layers into `old` for the FLIP increment; vel2 and
            // valid2 are free until the solve's own extrapolation.
            for (from, to) in [((&vel, &valid), (&old, &oldv)), ((&old, &oldv), (&vel2, &valid2)), ((&vel2, &valid2), (&old, &oldv))] {
                let b = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[0], from.0, from.1, to.0, to.1, &wf]);
                ops.push(Op { pipe: ext, bind: b, groups: gp(nf) });
            }
        }
        let rho_ref = table.get(MaterialId(taken.reference)).map_or(1000.0, |m| m.density_kg_m3);
        let states = heat::states_of(world);
        let state = heat::state_buffer(&mut gpu, &states, capacity);
        let vb = viscosity::Bufs {
            parts: &parts,
            solid: &solid,
            count: &count,
            kind: &kind,
            cell: &cellacc,
            acc: &acc,
            wf: &wf,
            vel: &vel,
            valid: &valid,
            state: &state,
            slip: &slipc,
        };
        let mut zero_v = zero_op;
        let (viscous_pre, viscous_ops, probe) =
            viscosity::ops(&mut gpu, &params, cfg, vb, (&taken, rho_ref), (capacity, settings.gpu.viscosity_sweeps), &mut zero_v);
        let viscous = parts_host.iter().any(|q| taken.is_viscous(q.m));
        ops.push(Op { pipe: gpu.pipe(&grid_m, "forces"), bind: gb, groups: gp(nf) });
        let body_faces_at = ops.len();
        ops.push(Op { pipe: gpu.pipe(&grid_m, "rhs"), bind: gb, groups: gp(nc) });
        solver.record_levels(&mut ops);
        phases.push(("grid", ops.len()));
        let grad = gpu.pipe(&upd_m, "gradient");
        let on_vel = gpu.bind(&upd_m, Cfg { a: 1, ..cfg }, &params, &[&kind, &solver.x[0], &vel, &valid, &vel2, &valid2, &wf]);
        let on_dvel = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[1], &dvel, &valid2, &vel2, &valid, &wf]);
        let body_hooks = solver.record(&mut ops, 0, settings.gpu.pcg_iterations);
        let body_solved_at = ops.len();
        phases.push(("pressure solve", ops.len()));
        ops.push(Op { pipe: grad, bind: on_vel, groups: gp(nf) });
        ops.push(zero_op(&mut gpu, &dvel, nf));
        solver.record(&mut ops, 1, settings.gpu.correction_iterations);
        ops.push(Op { pipe: grad, bind: on_dvel, groups: gp(nf) });
        phases.push(("overfill solve", ops.len()));
        let back = gpu.bind(&upd_m, cfg, &params, &[&kind, &solver.x[0], &vel2, &valid2, &vel, &valid, &wf]);
        // A later round (ADR 0105 fix 3): the divergence the friction left solved cold into x[2] with the bodies' term
        // at `round_hooks`, and its gradient onto the faces. x[0] keeps the first projection's pressure: added to it,
        // the increment flattened a sand heap from 30 to 25 degrees (`docs/plans/bearing.md`).
        let rounds = m.bearing_rounds;
        let mut round_pre = Vec::new();
        let mut round_hooks = Vec::new();
        let mut round_post = Vec::new();
        if rounds > 0 {
            let rb = gpu.bind(&grid_m, cfg, &params, &[&count, &solid, &kind, &acc, &vel, &valid, &b1, &b2, &rest, &src]);
            round_pre.push(Op { pipe: gpu.pipe(&grid_m, "rhs"), bind: rb, groups: gp(nc) });
            round_hooks = solver.record(&mut round_pre, 2, settings.gpu.pcg_iterations).apply;
            let on_inc = gpu.bind(&upd_m, Cfg { a: 1, ..cfg }, &params, &[&kind, &solver.x[2], &vel, &valid, &vel2, &valid2, &wf]);
            round_post.push(Op { pipe: grad, bind: on_inc, groups: gp(nf) });
        }
        let friction_at = ops.len();
        // After the projection (ADR 0046): before it, each substep's pressure kick dt g slope reached the particles
        // unresisted, a slip of a few px/s at any viscosity. A pool at rest projects to zero, which diffuses to zero.
        let viscous_at = friction_at;
        let fb = friction::Bufs { parts: &parts, count: &count, kind: &kind, cell: &cellacc, vel: &vel, phi: &solver.x[0] };
        let mut zero_f = zero_op;
        // Early only where a body bears (ADR 0105 ninth pass): the substep's friction as with the kept impulses after
        // the projection, and before it `faces`, `share` and `apply` putting on E (`friction.wgsl` `share`).
        // With `bearing_under_reach`, `foot`, `edges` and `widen` first add the failure zones beside a footing (tenth
        // pass).
        let under = m.bearing_early && m.bearing_early_under && rounds == 0;
        let reach = if under { m.bearing_under_reach.max(0.0) } else { 0.0 };
        let (friction_ops, mut friction_kept, friction_round, friction_tail, [apply_early, apply_rest, share, foot, edges, widen]) = friction::ops(
            &mut gpu,
            &params,
            Cfg { c: u32::from(under), d: reach.to_bits(), ..cfg },
            fb,
            (table, rho_ref),
            (capacity, m.friction_iterations, [m.jam_rate_hz, m.jam_stress_pa, m.jam_speed_m_s]),
            &mut zero_f,
        );
        friction_kept.corr = Some(dvel.clone());
        // The bearing lock (docs/plans/bearing-rethink.md): from the last substep's body columns (`column`).
        let mut lock_buf = None;
        let lock: [Vec<Op>; 3] = if m.bearing_lock && m.body_load {
            let lm = gpu.module("lock", include_str!("shaders/lock.wgsl"), 5);
            let lk = gpu.storage("bearing lock", w4(4 * nx + nc));
            let bufs = [&kind, &friction_kept.fr, &vel, &wf, &lk];
            let held = |gpu: &mut Gpu, a: u32| Op { pipe: gpu.pipe(&lm, "hold"), bind: gpu.bind(&lm, Cfg { a, ..cfg }, &params, &bufs), groups: gp(nf) };
            let b0 = gpu.bind(&lm, Cfg { a: 0, ..cfg }, &params, &bufs);
            let pre = vec![
                Op { pipe: gpu.pipe(&lm, "foot"), bind: b0, groups: gp(nx) },
                Op { pipe: gpu.pipe(&lm, "gate"), bind: b0, groups: gp(nx) },
                Op { pipe: gpu.pipe(&lm, "cells"), bind: b0, groups: gp(nc) },
                held(&mut gpu, 0),
            ];
            let out = [pre, vec![held(&mut gpu, 1)], vec![held(&mut gpu, 2)]];
            lock_buf = Some(lk);
            out
        } else {
            Default::default()
        };
        // The bodies' mass per area for the grains' weight above (ADR 0105): kg over a cell's area in the slice, h s.
        let load = m.body_load.then(|| (friction_kept.fr.clone(), 4 * u64::from(friction::load_at(nx, ny)), 1.0 / (2.0 * s * s)));
        let grains = parts_host.iter().any(|q| taken.is_grain(q.m));
        let freezable = parts_host.iter().any(|q| taken.freezes(q.m));
        if m.granular_model == jp_materials::GranularModel::Frictional {
            ops.push(Op { pipe: gpu.pipe(&upd_m, "free"), bind: on_vel, groups: gp(nf) });
        }
        ops.push(Op { pipe: ext, bind: on_vel, groups: gp(nf) });
        ops.push(Op { pipe: ext, bind: back, groups: gp(nf) });
        ops.push(Op { pipe: ext, bind: on_vel, groups: gp(nf) });
        phases.push(("extrapolate", ops.len()));
        // ADR 0038: optional measured grains; existing rows retain their pixel-blob law. The fourth word is a
        // liquid's pore fluidity (friction.rs `fluidity`, pixel-game-4#160), packed here to keep g2p at ten buffers.
        let reference_nu = table.get(jp_materials::MaterialId(taken.reference)).map_or(0.0, |m| m.viscosity_pa_s / rho_ref);
        let fluidity = friction::fluidity(table);
        let settling: Vec<[f32; 4]> = (0..taken::MATERIALS)
            .map(|id| {
                let fl = fluidity.get(id).copied().unwrap_or(0.0);
                table
                    .get(jp_materials::MaterialId(id as u16))
                    .map_or([0.0, 0.0, 0.0, fl], |m| [m.grain_diameter_m, m.particle_density_kg_m3 / rho_ref, reference_nu, fl])
            })
            .collect();
        let settling = gpu.storage_init("grain settling materials", bytemuck::cast_slice(&settling));
        let gs = [&parts, &vel2, &dvel, &solid_pxb, &stat, &old, &slipc, &rest, &friction_kept.gsum, &settling];
        let gb = gpu.bind(&g2p_m, Cfg { e: taken.grain_mask()[0], d: taken.grain_mask()[1], ..cfg }, &params, &gs);
        ops.push(Op { pipe: gpu.pipe(&g2p_m, "g2p"), bind: gb, groups: gp(capacity) });
        let beans = beans::Beans::new(&mut gpu, &params, cfg, [&parts, &solid_pxb, &rest], capacity, ops.len());
        phases.push(("gather", ops.len()));
        let (x, r, d, q) = (&solver.x[0], &solver.r, &solver.d, &solver.q);
        let x_round = solver.x.get(2).unwrap_or(x);
        let bb = bodies::Bufs {
            solid: &solid,
            solid_px: &solid_pxb,
            vel: &vel,
            x,
            r,
            d,
            q,
            parts: &parts,
            kind: &kind,
            acc: m.body_friction.then_some(&friction_kept.acc),
            x_round,
        };
        let mut zero_b = zero_op;
        let mut bodies = bodies::ops(&mut gpu, &params, cfg, bb, (rho_ref, capacity), &mut zero_b);
        // K d goes into q after `apply` has summed d.q's parts: they are summed again with it.
        bodies.on_d.iter_mut().for_each(|v| v.push(body_hooks.redot));
        let bv = bodyvisc::Bufs { solid: &solid, fv: &probe.fv, vel: &vel, count: &count, cell: &cellacc, slip: &slipc };
        bodyvisc::attach(&mut gpu, &params, cfg, bv, &mut bodies, &viscous_ops);
        tick_ops.push(bodies.zero);
        let early = (rounds > 0 || m.bearing_early) && !under;
        let friction_early = if under && reach > 0.0 {
            vec![foot, edges, widen, friction_ops[friction::FACES], share, apply_early]
        } else if under {
            vec![friction_ops[friction::FACES], share, apply_early]
        } else if early {
            [&friction_ops[..friction::EARLY - 1], &[apply_early]].concat()
        } else {
            Vec::new()
        };
        // The friction with its later rounds, one list per way the bodies may stand: none, then by `shared_cells`.
        let friction_rounds: [Vec<Op>; 3] = std::array::from_fn(|w| {
            if !early {
                return Vec::new();
            }
            let head = friction_ops.len() - friction_tail;
            // The kept impulses went on before the projection (`friction_early`): the bounds again from its pressure
            // (`column`, `compact`, `corners`, as with no rounds), then the sweeps. Only their frictional share went
            // before it; the cohesion's goes on first.
            let mut out = vec![apply_rest];
            out.extend_from_slice(&friction_ops[friction::BOUNDS]);
            out.extend_from_slice(&friction_round);
            for _ in 0..rounds {
                let mut from = 0;
                for &at in &round_hooks {
                    out.extend_from_slice(&round_pre[from..at]);
                    if w > 0 {
                        out.extend_from_slice(&bodies.on_d[w - 1]);
                    }
                    from = at;
                }
                out.extend_from_slice(&round_pre[from..]);
                if w > 0 {
                    out.extend_from_slice(&bodies.round);
                }
                out.extend_from_slice(&round_post);
                out.extend_from_slice(&friction_round);
            }
            out.extend_from_slice(&friction_ops[head..]);
            out
        });
        let hb = heat::Bufs { parts: &parts, solid: &solid, kind: &kind };
        let mut heat = heat::Heat::new(&mut gpu, &params, cfg, hb, (table, settings, &taken), (state, &states), capacity);
        heat.on |= world.particles.material.iter().any(|&m| heat.spawns_hot(u32::from(m)));
        let sleep = sleep::Sleep::new(&mut gpu, &params, (nx, ny), rest, &parts, &count, capacity, settings);

        Ok(GpuMatter {
            levels: solver.levels(),
            gpu,
            params,
            p,
            parts,
            count,
            src,
            stat,
            tick_ops,
            substep_ops: ops,
            friction_ops,
            friction_early,
            friction_rounds,
            friction_kept,
            friction_at,
            lock,
            lock_buf,
            grains,
            freezable,
            pixel_mass_kg: (0..=table.len() as u16).map(|id| table.get(jp_materials::MaterialId(id)).map_or(0.0, |m| m.pixel_mass_kg(s))).collect(),
            viscous_pre,
            viscous_pre_at,
            viscous_ops,
            viscous_at,
            viscous,
            bodies,
            beans,
            body_faces_at,
            body_hooks,
            body_solved_at,
            has_bodies: false,
            shared_cells: false,
            rho_ref,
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
            ground: ground::Ground { body: vec![0; solid_px.len()], kg: vec![0.0; solid_px.len()], px: solid_px, w: pw, solid, solid_pxb, load },
            taken,
            heat,
            sleep,
            ledger: None,
            led: ledger::Bufs { vel: vel.clone(), vel2: vel2.clone(), acc: acc.clone(), dvel: dvel.clone(), wf: wf.clone(), probe },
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

    /// The fastest a particle may move, m/s, without raising a tick of `dt_s` over its floor of substeps: what a tool
    /// may hand the solver for free (pixel-game-4#89).
    pub fn calm_m_s(&self, dt_s: f32) -> f32 {
        let lo = ((dt_s / self.max_substep_s).ceil() as u32).max(1);
        lo as f32 * self.cfl * self.p.h / dt_s
    }

    /// The bearing lock's last substep (lock.wgsl), for a probe: the footing columns, those whose footing holds,
    /// and the locked cells. None with the lock off.
    pub fn lock_reading(&self) -> Option<(u32, u32, u32)> {
        let (nx, nc) = (self.p.nx as usize, (self.p.nx * self.p.ny) as usize);
        let b = self.lock_buf.as_ref()?;
        let raw = self.gpu.read(b, 4 * (4 * nx + nc) as u64).ok()?;
        let f: &[f32] = bytemuck::cast_slice(&raw);
        let n = |s: &[f32], gt: f32| s.iter().filter(|&&v| v > gt).count() as u32;
        Some((n(&f[..nx], -0.5), n(&f[3 * nx..4 * nx], 0.5), n(&f[4 * nx..], 0.5)))
    }

    pub fn particles(&self) -> u32 {
        self.p.np
    }

    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// The grid's cells across and up.
    pub fn grid(&self) -> (u32, u32) {
        (self.p.nx, self.p.ny)
    }

    pub fn dispatches_per_substep(&self) -> usize {
        self.substep_ops.len() + self.extras().iter().map(|e| e.1.len()).sum::<usize>()
    }

    /// The ops recorded apart that this box needs, each with where it goes in the substep and its phase, in order.
    fn extras(&self) -> Vec<(usize, &[Op], &'static str)> {
        let b = &self.bodies;
        let mut out: Vec<(usize, &[Op], &'static str)> = Vec::new();
        let lock = self.has_bodies && self.grains && !self.lock[0].is_empty();
        if lock {
            out.push((self.friction_at, &self.lock[1], "bearing lock"));
        }
        if self.viscous {
            out.push((self.viscous_pre_at, &self.viscous_pre, "viscosity"));
            out.push((self.viscous_at, if self.has_bodies { &b.visc } else { &self.viscous_ops }, "viscosity"));
        }
        if self.grains && !self.friction_early.is_empty() {
            out.push((self.body_faces_at, &self.friction_early, "friction"));
        }
        if self.has_bodies {
            let k = usize::from(self.shared_cells);
            if self.viscous {
                out.push((self.body_faces_at, &b.stiffen, "bodies"));
            }
            out.push((self.body_faces_at, &b.faces, "bodies"));
            if lock {
                out.push((self.body_faces_at, &self.lock[0], "bearing lock"));
            }
            if let Some(at) = self.body_hooks.start {
                out.push((at, &b.on_x[k], "bodies"));
            }
            out.extend(self.body_hooks.apply.iter().map(|&at| (at, b.on_d[k].as_slice(), "bodies")));
            out.push((self.body_solved_at, &b.solved, "bodies"));
        }
        if self.beans.on {
            out.push((self.beans.at, &self.beans.ops, "gather"));
        }
        if self.grains {
            let w = if self.has_bodies { 1 + usize::from(self.shared_cells) } else { 0 };
            let ops = if self.friction_rounds[w].is_empty() { &self.friction_ops } else { &self.friction_rounds[w] };
            out.push((self.friction_at, ops, "friction"));
            if lock {
                out.push((self.friction_at, &self.lock[2], "bearing lock"));
            }
        }
        if self.has_bodies {
            out.push((self.substep_ops.len(), &b.end, "bodies"));
        }
        out.sort_by_key(|e| e.0);
        out
    }

    /// One substep's dispatches into `pass`, the viscosity among them once there is a viscous liquid, the friction
    /// once there are grains and the bodies' once there are bodies.
    pub(crate) fn encode_substep(&self, pass: &mut wgpu::ComputePass<'_>) {
        let mut from = 0;
        for (at, ops, _) in self.extras() {
            self.gpu.encode(pass, &self.substep_ops[from..at]);
            self.gpu.encode(pass, ops);
            from = at;
        }
        self.gpu.encode(pass, &self.substep_ops[from..]);
    }

    /// One tick of `dt_s`, in equal substeps sized by the CFL on the previous tick's fastest particle.
    pub fn step(&mut self, dt_s: f32) -> Result<GpuStats, String> {
        let n = self.size_substeps(dt_s);
        // A change of form is not read back: once it can happen, the friction runs as if it had.
        self.grains |= self.freezable && self.heat.on;
        self.gpu.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&self.p));
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tick") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("tick"), timestamp_writes: None });
            self.gpu.encode(&mut pass, &self.tick_ops);
            for _ in 0..n {
                self.encode_substep(&mut pass);
            }
            self.heat.encode(&self.gpu, &mut pass, dt_s);
        }
        self.gpu.queue.submit([enc.finish()]);
        self.heat.collect(&self.gpu)?;
        let stat = self.gpu.read(&self.stat, 4)?;
        let v2 = f32::from_bits(u32::from_le_bytes([stat[0], stat[1], stat[2], stat[3]]));
        self.vmax = v2.max(0.0).sqrt();
        Ok(GpuStats { substeps: n, max_speed_m_s: self.vmax })
    }

    /// Writes positions, velocities, affine terms and material back into `p`, which must be the particles the solver
    /// was built from; a particle that changed form (ADR 0048) takes the other material's pixel mass.
    pub fn read_particles(&self, p: &mut Particles) -> Result<(), String> {
        if self.p.np == 0 {
            return Ok(());
        }
        let bytes = self.gpu.read(&self.parts, PART_BYTES * u64::from(self.p.np))?;
        let parts: &[Part] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
        for (k, q) in parts.iter().enumerate().take(p.len()) {
            (p.x_m[k], p.y_m[k], p.vx_m_s[k], p.vy_m_s[k]) = (q.x[0], q.x[1], q.v[0], q.v[1]);
            (p.cux[k], p.cuy[k], p.cvx[k], p.cvy[k]) = (q.cu[0], q.cu[1], q.cv[0], q.cv[1]);
            if q.b == 0 {
                p.dilation[k] = f32::from_bits(q.r);
            }
            let m = (q.m & 0xffff) as u16;
            if m != p.material[k] && m != 0 {
                p.material[k] = m;
                p.mass_kg[k] = self.pixel_mass_kg.get(usize::from(m)).copied().unwrap_or(p.mass_kg[k]);
            }
        }
        if self.heat.on {
            let bytes = self.gpu.read(&self.heat.state, heat::STATE_BYTES * u64::from(self.p.np))?;
            let states: &[heat::State] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
            for (h, q) in p.enthalpy_j_kg.iter_mut().zip(states) {
                *h = q.h;
            }
        }
        Ok(())
    }
}
