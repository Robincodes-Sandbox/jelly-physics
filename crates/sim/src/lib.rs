//! The tick: applies commands, runs the solvers in a fixed order, publishes a snapshot. It owns no physics.
//!
//! The order is ADR 0007: apply commands, pours, matter step. The other stages of brief 4.4 slot in as their solvers
//! arrive.

mod command;
mod snapshot;

pub use command::{Command, PixelRect, Stamped};
pub use snapshot::{SnapChunk, Snapshot};

use jp_base::{hash::StateHasher, time::FixedStep};
use jp_materials::{Settings, Table};
use jp_matter::{MatterParams, MatterSolver, StepStats};
use jp_world::World;

/// Bumped whenever simulated behaviour changes; stamped on reports and replays.
pub const PHYSICS_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default)]
pub struct TickStats {
    pub matter: StepStats,
    pub particles: u32,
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
        let r: Result<TickStats, std::convert::Infallible> = self.tick_with(commands, |world, table, settings, dt, matter| {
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

    /// One tick in the same order, with the matter step done by `matter_step` (the GPU solver, ADR 0011).
    pub fn advance_with<E>(
        &mut self,
        commands: &[Command],
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        self.tick_with(commands, |world, table, settings, dt, _| matter_step(world, table, settings, dt))
    }

    fn tick_with<E>(
        &mut self,
        commands: &[Command],
        matter_step: impl FnOnce(&mut World, &Table, &Settings, f32, &mut MatterSolver) -> Result<StepStats, E>,
    ) -> Result<TickStats, E> {
        let dt = self.step().dt_s();
        for c in commands {
            command::apply(self, c);
        }
        command::run_pours(self, dt);
        let matter = matter_step(&mut self.world, &self.table, &self.settings, dt, &mut self.matter)?;
        self.tick += 1;
        self.last = TickStats { matter, particles: self.world.particles.len() as u32 };
        Ok(self.last)
    }

    /// Hash of every piece of simulation state.
    pub fn hash(&self) -> u64 {
        let mut h = StateHasher::default();
        h.u64(self.tick);
        self.world.hash(&mut h);
        for p in &self.pours {
            p.hash(&mut h);
        }
        h.finish()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(self)
    }
}
