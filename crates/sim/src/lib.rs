//! The tick: applies commands, runs the solvers in a fixed order, publishes a snapshot. It owns no physics.
//!
//! The order is ADR 0007 with ADR 0019's stages: apply commands, wake, pours, rigid step, matter step, settle. The
//! other stages of brief 4.4 slot in as their solvers arrive.

mod command;
mod settle;
mod snapshot;

pub use command::{Command, PixelRect, Stamped};
pub use jp_bodies::Launch;
pub use snapshot::{SnapBody, SnapChunk, Snapshot};

use jp_base::{hash::StateHasher, time::FixedStep};
use jp_bodies::Bodies;
use jp_materials::{Settings, Table};
use jp_matter::{MatterParams, MatterSolver, StepStats};
use jp_world::World;

/// Bumped whenever simulated behaviour changes; stamped on reports and replays.
pub const PHYSICS_VERSION: u32 = 3;

#[derive(Clone, Copy, Debug, Default)]
pub struct TickStats {
    pub matter: StepStats,
    pub particles: u32,
    pub bodies: u32,
}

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
    /// Mass that has fallen out of the bottom of the world, kg. Mass is conserved as particles and bodies plus this.
    pub outflow_kg: f64,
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
        }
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
        let r: Result<TickStats, std::convert::Infallible> = self.tick_with(commands, settle, |world, table, settings, dt, matter| {
            let params = MatterParams {
                pixel_size_m: settings.pixel_size_m,
                gravity_m_s2: settings.gravity_m_s2,
                settings: settings.matter.clone(),
            };
            Ok(matter.step(world, table, &params, dt))
        });
        match r {
            Ok(t) => t,
            Err(e) => match e {},
        }
    }

    /// One tick in the same order, with the matter step done by `matter_step` (the GPU solver, ADR 0011). Nothing
    /// settles: the GPU solver builds its terrain once (ADR 0019).
    pub fn advance_with<E>(
        &mut self,
        commands: &[Command],
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        self.tick_with(commands, false, |world, table, settings, dt, _| matter_step(world, table, settings, dt))
    }

    fn tick_with<E>(
        &mut self,
        commands: &[Command],
        settle: bool,
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32, &mut MatterSolver) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        let dt = self.step().dt_s();
        let mut changed = Vec::new();
        for c in commands {
            changed.extend(command::apply(self, c));
        }
        if settle {
            settle::wake(self, &changed);
        }
        command::run_pours(self, dt);
        command::run_pushes(self);
        self.outflow_kg += self.bodies.step(&self.world, &self.table, &self.settings, dt);
        let matter = matter_step(&mut self.world, &self.table, &self.settings, dt, &mut self.matter)?;
        self.leave_world();
        if settle {
            settle::settle(self);
        }
        self.tick += 1;
        self.last = TickStats { matter, particles: self.world.particles.len() as u32, bodies: self.bodies.len() as u32 };
        Ok(self.last)
    }

    /// The world's bottom edge is y = 0: matter below it has left and is counted as outflow. Without an edge a hole
    /// in the floor sends particles falling forever and the matter grid stretches after them.
    fn leave_world(&mut self) {
        let p = &mut self.world.particles;
        let gone: f64 = (0..p.len()).filter(|&k| p.y_m[k] < 0.0).map(|k| f64::from(p.mass_kg[k])).sum();
        if gone > 0.0 {
            p.retain(|p, k| p.y_m[k] >= 0.0);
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

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(self)
    }
}
