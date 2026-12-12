//! The tick: applies commands, runs the solvers in a fixed order, publishes a snapshot. It owns no physics.
//!
//! The order is ADR 0007 with ADR 0019's stages: apply commands, wake, pours, rigid step, matter step, settle. The
//! other stages of brief 4.4 slot in as their solvers arrive.

mod command;
pub mod growth;
mod hold;
mod save;
mod settle;
pub mod shape;
mod snapshot;

pub use command::{Command, PixelRect, Stamped};
pub use hold::{Detached, Loose};
pub use jp_bodies::{Launch, MBT, Reaction, TURRET, TankSpec, TurretSpec, Vehicle};
pub use save::{SAVE_FORMAT, SaveHeader};
pub use snapshot::{SnapBody, SnapChunk, Snapshot};

use jp_base::{hash::StateHasher, time::FixedStep};
use jp_bodies::Bodies;
use jp_materials::{Settings, Table};
use jp_matter::{MatterParams, MatterSolver, StepStats};
use jp_world::World;

/// Bumped whenever simulated behaviour changes; stamped on reports and replays.
pub const PHYSICS_VERSION: u32 = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct TickStats {
    pub matter: StepStats,
    pub particles: u32,
    pub bodies: u32,
    /// Particles made this tick by commands and pours, by waking settled pixels, and gone by settling and by
    /// leaving the world.
    pub added: u32,
    pub woken: u32,
    pub settled: u32,
    pub left: u32,
    /// Ms per tick phase in `TICK_PHASES` order, then the matter step's in `jp_matter::PHASES` order; zero unless a
    /// profiler set `Sim::set_clock`.
    pub phase_ms: [f64; TICK_PHASES.len() + jp_matter::PHASES.len()],
}

/// The tick's phases outside the matter step, timed when a clock is set.
pub const TICK_PHASES: [&str; 6] = ["commands", "wake", "pours", "bodies", "matter", "settle"];

pub struct Sim {
    pub world: World,
    pub table: Table,
    pub settings: Settings,
    pub tick: u64,
    pub seed: u64,
    pub last: TickStats,
    matter: MatterSolver,
    pours: Vec<command::ActivePour>,
    pushes: Vec<command::ActivePush>,
    hold: Option<command::Hold>,
    pub bodies: Bodies,
    clock: Option<fn() -> f64>,
    /// Mass that has fallen out of the bottom of the world, kg. Mass is conserved as particles and bodies plus this.
    pub outflow_kg: f64,
    /// The overhead band over the terrain (ADR 0078), worked out again when a command changes pixels; None until
    /// then, Some(None) for a world with no terrain. Derived, so not hashed.
    band: Option<Option<jp_world::Band>>,
    /// Hung shapes' pixels (ADR 0106): what each releases when it falls.
    pub hung: shape::Hung,
}

impl Sim {
    pub fn new(table: Table, settings: Settings, seed: u64) -> Sim {
        Sim {
            world: World::default(),
            table,
            settings,
            tick: 0,
            seed,
            last: TickStats::default(),
            matter: MatterSolver::default(),
            pours: Vec::new(),
            pushes: Vec::new(),
            hold: None,
            bodies: Bodies::default(),
            outflow_kg: 0.0,
            clock: None,
            band: None,
            hung: Default::default(),
        }
    }

    /// The overhead band (ADR 0078): over the box the GPU solver lays on this world's terrain, so both solvers share
    /// the top edge and the ceiling. None for a world with no terrain.
    pub fn band(&mut self) -> Option<jp_world::Band> {
        if self.band.is_none() {
            let (s, screens) = (self.settings.pixel_size_m, self.settings.matter.band_screens);
            self.band = Some(terrain_rows(&self.world, &self.table).map(|(y0, y1)| jp_world::Band::of_rows(y0, y1, s, screens)));
        }
        self.band.flatten()
    }

    /// A wall clock in ms for a profiler: phases are timed into `TickStats::phase_ms`. Results never read it.
    pub fn set_clock(&mut self, clock: Option<fn() -> f64>) {
        self.clock = clock;
        self.matter.clock = clock;
    }

    /// Records the next ticks' matter momentum budget into `probe` (ADR 0033), or stops; the results never read it.
    pub fn set_probe(&mut self, probe: Option<jp_matter::Probe>) {
        self.matter.probe = probe;
    }

    pub fn take_probe(&mut self) -> Option<jp_matter::Probe> {
        self.matter.probe.take()
    }

    pub fn step(&self) -> FixedStep {
        FixedStep { tick_hz: self.settings.tick_hz }
    }

    pub fn seconds(&self) -> f64 {
        self.step().seconds(self.tick)
    }

    /// One tick. Commands are applied in the order given, before any solver runs.
    pub fn advance(&mut self, commands: &[Command]) -> TickStats {
        let settle = self.settings.settle.enabled;
        let r: Result<TickStats, std::convert::Infallible> = self.tick_with(commands, settle, |world, table, settings, dt, matter, band| {
            let params = MatterParams {
                pixel_size_m: settings.pixel_size_m,
                gravity_m_s2: settings.gravity_m_s2,
                settings: settings.matter.clone(),
                band,
                air_kg_m3: settings.air.density_kg_m3,
            };
            Ok(matter.step(world, table, &params, dt))
        });
        match r {
            Ok(t) => t,
            Err(e) => match e {},
        }
    }

    /// A command applied between ticks, without stepping: what the GPU view does to the world it keeps as the
    /// record of its ground. Returns the pixels it changed.
    pub fn edit(&mut self, c: &Command) -> Option<PixelRect> {
        let r = command::apply(self, c);
        if r.is_some() {
            self.band = None;
        }
        r
    }

    /// Erases the region, with body ids to preserve for callers that manage their own erasing.
    pub fn erase(&mut self, rect: PixelRect, keep_bodies: &[u32]) {
        self.erase_ground(rect);
        let s = self.settings.pixel_size_m;
        let [x0, y0, x1, y1] = [rect.x0, rect.y0, rect.x1, rect.y1].map(|v| v as f32 * s);
        self.world.particles.retain(|p, k| !(p.x_m[k] >= x0 && p.x_m[k] < x1 && p.y_m[k] >= y0 && p.y_m[k] < y1));
        self.bodies.remove_in_except(x0, y0, x1, y1, keep_bodies);
    }

    /// Removes fixed terrain and its held-pixel metadata, leaving bodies and loose particles in place.
    pub fn erase_ground(&mut self, rect: PixelRect) {
        self.hung.clear(rect.x0, rect.y0, rect.x1, rect.y1);
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                self.world.set_pixel(x, y, jp_world::Pixel::default());
            }
        }
        self.band = None;
    }

    /// One tick in the same order, with the matter step done by `matter_step` (the GPU solver, ADR 0011). Nothing
    /// settles: the GPU solver builds its terrain once (ADR 0019).
    pub fn advance_with<E>(
        &mut self,
        commands: &[Command],
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        self.tick_with(commands, false, |world, table, settings, dt, _, _| matter_step(world, table, settings, dt))
    }

    fn tick_with<E>(
        &mut self,
        commands: &[Command],
        settle: bool,
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32, &mut MatterSolver, Option<jp_world::Band>) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        let dt = self.step().dt_s();
        let mut ms = [0.0f64; TICK_PHASES.len() + jp_matter::PHASES.len()];
        let clock = self.clock;
        let mut t = clock.map_or(0.0, |c| c());
        let mut lap = |ms: &mut [f64], i: usize| {
            if let Some(c) = clock {
                let now = c();
                ms[i] += now - t;
                t = now;
            }
        };
        let count = |sim: &Sim| sim.world.particles.len() as u32;
        let n0 = count(self);
        let mut changed = Vec::new();
        for c in commands {
            changed.extend(command::apply(self, c));
        }
        if !changed.is_empty() {
            self.band = None;
        }
        lap(&mut ms, 0);
        let n1 = count(self);
        if settle {
            settle::wake(self, &changed);
        }
        lap(&mut ms, 1);
        let n2 = count(self);
        command::run_pours(self, dt);
        command::run_pushes(self);
        lap(&mut ms, 2);
        let n3 = count(self);
        self.outflow_kg += self.bodies.step(&self.world, &self.table, &self.settings, dt);
        lap(&mut ms, 3);
        let band = self.band();
        let matter = matter_step(&mut self.world, &self.table, &self.settings, dt, &mut self.matter, band)?;
        self.leave_world(band);
        lap(&mut ms, 4);
        let n4 = count(self);
        if settle {
            settle::settle(self);
        }
        lap(&mut ms, 5);
        let n5 = count(self);
        ms[TICK_PHASES.len()..].copy_from_slice(&self.matter.phase_ms);
        self.tick += 1;
        self.last = TickStats {
            matter,
            particles: n5,
            bodies: self.bodies.len() as u32,
            added: (n1 - n0.min(n1)) + (n3 - n2.min(n3)),
            woken: n2 - n1.min(n2),
            settled: n4 - n5.min(n4),
            left: n3 - n4.min(n3),
            phase_ms: ms,
        };
        Ok(self.last)
    }

    /// The world's bottom edge is y = 0, and its ceiling the overhead band's (ADR 0078): matter past either has left
    /// and is counted as outflow. Without an edge a hole in the floor sends particles falling forever and the matter
    /// grid stretches after them.
    fn leave_world(&mut self, band: Option<jp_world::Band>) {
        let ceiling = band.map_or(f32::INFINITY, |b| b.ceiling_m);
        let p = &mut self.world.particles;
        let stays = |y: f32| y >= 0.0 && y <= ceiling;
        let gone: f64 = (0..p.len()).filter(|&k| !stays(p.y_m[k])).map(|k| f64::from(p.mass_kg[k])).sum();
        if gone > 0.0 {
            p.retain(|p, k| stays(p.y_m[k]));
            self.outflow_kg += gone;
        }
    }

    /// Hash of every piece of simulation state.
    pub fn hash(&self) -> u64 {
        let mut h = StateHasher::default();
        h.u64(self.tick);
        self.world.hash(&mut h);
        for p in &self.pours {
            p.hash(&mut h);
        }
        for p in &self.pushes {
            p.hash(&mut h);
        }
        if let Some(hold) = &self.hold {
            hold.hash(&mut h);
        }
        self.bodies.hash(&mut h);
        h.u64(self.outflow_kg.to_bits());
        h.finish()
    }

    /// The last step's pressure, Pa, at world pixel (x, y) where moving matter is; None elsewhere (ADR 0074).
    pub fn pressure_at_px(&self, x: i32, y: i32) -> Option<f32> {
        self.matter.pressure_at_px(x, y)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(self)
    }
}

/// The pixel rows the world's fixed terrain spans, lowest and highest, as jp-gpu's box takes them; None for none.
fn terrain_rows(world: &World, table: &Table) -> Option<(i32, i32)> {
    let size = jp_world::CHUNK_SIZE;
    let mut rows: Option<(i32, i32)> = None;
    for (k, ch) in world.chunks() {
        let solid = |i: usize| table.family(jp_materials::MaterialId(ch.material[i])) == Some(jp_materials::Family::Solid);
        let lo = (0..ch.material.len()).find(|&i| solid(i));
        let hi = (0..ch.material.len()).rev().find(|&i| solid(i));
        if let (Some(lo), Some(hi)) = (lo, hi) {
            let (y0, y1) = (k.y * size + lo as i32 / size, k.y * size + hi as i32 / size);
            rows = Some(rows.map_or((y0, y1), |(a, b)| (a.min(y0), b.max(y1))));
        }
    }
    rows
}
