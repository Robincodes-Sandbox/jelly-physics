//! The worlds `jp flow` reads forces in: the five twin setups, a jet poured onto the floor and a tank draining
//! through a slot in its wall.

use jp_harness::run;
use jp_harness::scenes::{self, SceneId, View, WALL};
use jp_harness::twin;
use jp_materials::{Settings, Table};
use jp_sim::{Command, PixelRect, Sim};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    Twin(twin::Kind),
    Jet,
    Drain,
}

pub const ALL: [Setup; 7] = [
    Setup::Twin(twin::Kind::Still),
    Setup::Twin(twin::Kind::Packed),
    Setup::Twin(twin::Kind::Slosh),
    Setup::Twin(twin::Kind::Drop),
    Setup::Twin(twin::Kind::Dam),
    Setup::Jet,
    Setup::Drain,
];

/// The jet: a tap `JET_WIDTH_PX` wide at `JET_TAP_PX` above the floor, poured at the viewer's 60 rows a second.
pub const JET_WIDTH_PX: i32 = 40;
pub const JET_TAP_PX: i32 = 120;
pub const JET_ROWS_PER_S: f32 = 60.0;
/// The drain: a tank `DRAIN_TANK_PX` wide filled `DRAIN_FILL_PX` deep, its right wall `DRAIN_WALL_PX` thick with a
/// slot `DRAIN_SLOT_PX` tall whose bottom is `DRAIN_SILL_PX` above the floor.
pub const DRAIN_TANK_PX: i32 = 120;
pub const DRAIN_FILL_PX: i32 = 160;
pub const DRAIN_WALL_PX: i32 = 8;
pub const DRAIN_SLOT_PX: i32 = 12;
pub const DRAIN_SILL_PX: i32 = 20;

impl Setup {
    pub fn name(self) -> &'static str {
        match self {
            Setup::Twin(k) => k.name(),
            Setup::Jet => "jet",
            Setup::Drain => "drain",
        }
    }

    pub fn parse(s: &str) -> Option<Setup> {
        ALL.into_iter().find(|k| k.name() == s)
    }

    pub fn default_seconds(self) -> f64 {
        match self {
            Setup::Twin(twin::Kind::Still | twin::Kind::Packed) => 4.0,
            Setup::Twin(twin::Kind::Slosh) => 10.0,
            Setup::Twin(twin::Kind::Drop) => 4.0,
            Setup::Twin(twin::Kind::Dam) => 6.0,
            Setup::Jet => 6.0,
            Setup::Drain => 8.0,
        }
    }
}

pub struct Built {
    pub sim: Sim,
    /// Commands for the first tick.
    pub commands: Vec<Command>,
    pub view: View,
}

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0, y0, x1, y1 }
}

pub fn build(setup: Setup, table: Table, mut settings: Settings, seconds: f64) -> Result<Built, String> {
    if let Setup::Twin(k) = setup {
        let b = twin::build(k, table, settings)?;
        return Ok(Built { sim: b.sim, commands: b.commands, view: b.scene.view });
    }
    let water = table.id("water").ok_or("no water")?;
    let rock = table.id("rock").ok_or("no rock")?;
    settings.pixel_size_m = twin::SANDBOX_PIXEL_M;
    settings.settle.enabled = false;
    let sc = scenes::build(SceneId::Sandbox, &table, &settings);
    let mut commands = run::commands_at(&sc, 0);
    let ticks = (seconds * f64::from(settings.tick_hz)).ceil() as u32 + 1;
    match setup {
        Setup::Jet => {
            let x = WALL + scenes::SANDBOX_W / 2 - JET_WIDTH_PX / 2;
            commands.push(Command::Pour { material: water, x, y: WALL + JET_TAP_PX, width: JET_WIDTH_PX, rows_per_s: JET_ROWS_PER_S, duration_ticks: ticks });
        }
        Setup::Drain => {
            let (wx, top) = (WALL + DRAIN_TANK_PX, WALL + DRAIN_FILL_PX + 20);
            let (s0, s1) = (WALL + DRAIN_SILL_PX, WALL + DRAIN_SILL_PX + DRAIN_SLOT_PX);
            commands.push(Command::Fill { material: rock, rect: rect(wx, WALL, wx + DRAIN_WALL_PX, s0) });
            commands.push(Command::Fill { material: rock, rect: rect(wx, s1, wx + DRAIN_WALL_PX, top) });
            commands.push(Command::Fill { material: water, rect: rect(WALL, WALL, wx, WALL + DRAIN_FILL_PX) });
        }
        Setup::Twin(_) => {}
    }
    Ok(Built { sim: Sim::new(table, settings, 0x5eed), commands, view: sc.view })
}

/// Packed doubles its particles after the first tick, as `jp twin` does.
pub fn after_first_tick(setup: Setup, sim: &mut Sim) -> Result<(), String> {
    match setup {
        Setup::Twin(k) => twin::after_first_tick(k, sim),
        _ => Ok(()),
    }
}
