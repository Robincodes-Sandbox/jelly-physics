//! The five setups: the world both paths start from, and the geometry the measures read it by. All water.

use jp_harness::run;
use jp_harness::scenes::{self, SceneId, WALL};
use jp_materials::{Settings, Table};
use jp_sim::{Command, PixelRect, Sim};
use jp_world::Spawn;

pub const SANDBOX_PIXEL_M: f32 = 0.015;
pub const DAM_PIXEL_M: f32 = 0.1;
pub const STILL_ROWS: i32 = 200;
pub const SLOSH_ROWS: i32 = 120;
pub const SLOSH_AMPLITUDE_PX: f32 = 10.0;
pub const DROP_POOL_ROWS: i32 = 80;
pub const DROP_BLOCK_PX: i32 = 40;
pub const DROP_GAP_PX: i32 = 40;
pub const PACKED_ROWS: i32 = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Still,
    Slosh,
    Drop,
    Dam,
    Packed,
}

pub const ALL: [Kind; 5] = [Kind::Still, Kind::Slosh, Kind::Drop, Kind::Dam, Kind::Packed];

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Still => "still",
            Kind::Slosh => "slosh",
            Kind::Drop => "drop",
            Kind::Dam => "dam",
            Kind::Packed => "packed",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        ALL.into_iter().find(|k| k.name() == s)
    }

    /// Seconds between samples unless `--every` says otherwise.
    pub fn default_every_s(self) -> f64 {
        if self == Kind::Drop { 0.05 } else { 0.1 }
    }
}

/// What the measures read the particles by: the column grid, the floor and the level each column starts at.
pub struct Geo {
    pub x0_px: i32,
    pub floor_px: i32,
    pub cols: usize,
    pub rows: usize,
    pub pixel_m: f32,
    /// The level a column is judged against, in px above the floor: eta is the surface minus this.
    pub ref_level_px: Vec<f32>,
}

pub struct Built {
    pub sim: Sim,
    pub commands: Vec<Command>,
    pub geo: Geo,
}

fn fill(material: jp_materials::MaterialId, x0: i32, y0: i32, x1: i32, y1: i32) -> Command {
    Command::Fill { material, rect: PixelRect { x0, y0, x1, y1 } }
}

pub fn build(kind: Kind, table: Table, mut settings: Settings) -> Result<Built, String> {
    let water = table.id("water").ok_or("no water")?;
    let (id, pixel_m) = if kind == Kind::Dam { (SceneId::DamBreak, DAM_PIXEL_M) } else { (SceneId::Sandbox, SANDBOX_PIXEL_M) };
    settings.pixel_size_m = pixel_m;
    settings.settle.enabled = false;
    let sc = scenes::build(id, &table, &settings);
    let mut commands = run::commands_at(&sc, 0);
    let (cols, rows) = if kind == Kind::Dam {
        (scenes::DAM.tank_w as usize, scenes::DAM.tank_h as usize)
    } else {
        (scenes::SANDBOX_W as usize, scenes::SANDBOX_H as usize)
    };
    let (w, x1) = (cols as i32, WALL + cols as i32);
    let mut ref_level = vec![0.0f32; cols];
    match kind {
        Kind::Still => {
            commands.push(fill(water, WALL, WALL, x1, WALL + STILL_ROWS));
            ref_level.fill(STILL_ROWS as f32);
        }
        Kind::Packed => {
            commands.push(fill(water, WALL, WALL, x1, WALL + PACKED_ROWS));
            ref_level.fill((2 * PACKED_ROWS) as f32);
        }
        Kind::Slosh => {
            for i in 0..w {
                let eta = SLOSH_AMPLITUDE_PX * (std::f32::consts::PI * (i as f32 + 0.5) / w as f32).cos();
                commands.push(fill(water, WALL + i, WALL, WALL + i + 1, WALL + (SLOSH_ROWS as f32 + eta).round() as i32));
            }
            ref_level.fill(SLOSH_ROWS as f32);
        }
        Kind::Drop => {
            let c = WALL + w / 2;
            let y = WALL + DROP_POOL_ROWS + DROP_GAP_PX;
            commands.push(fill(water, WALL, WALL, x1, WALL + DROP_POOL_ROWS));
            commands.push(fill(water, c - DROP_BLOCK_PX / 2, y, c + DROP_BLOCK_PX / 2, y + DROP_BLOCK_PX));
            ref_level.fill(DROP_POOL_ROWS as f32);
        }
        Kind::Dam => {
            for (i, r) in ref_level.iter_mut().enumerate() {
                *r = if (i as i32) < scenes::DAM.column_w { scenes::DAM.column_h as f32 } else { 0.0 };
            }
        }
    }
    let geo = Geo { x0_px: WALL, floor_px: WALL, cols, rows, pixel_m, ref_level_px: ref_level };
    Ok(Built { sim: Sim::new(table, settings, 0x5eed), commands, geo })
}

/// Packed doubles every particle after the first tick has placed them, at half a pixel offset, as the deep probe does.
pub fn after_first_tick(kind: Kind, sim: &mut Sim) -> Result<(), String> {
    if kind != Kind::Packed {
        return Ok(());
    }
    let water = sim.table.id("water").ok_or("no water")?;
    let s = sim.settings.pixel_size_m;
    let p = sim.world.particles.clone();
    for i in 0..p.len() {
        sim.world.particles.push(Spawn {
            x_m: p.x_m[i] + 0.5 * s,
            y_m: p.y_m[i] + 0.5 * s,
            vx_m_s: 0.0,
            vy_m_s: 0.0,
            mass_kg: p.mass_kg[i],
            material: water,
            seed: 0,
            enthalpy_j_kg: p.enthalpy_j_kg[i],
            moisture: 0.0,
        });
    }
    Ok(())
}
