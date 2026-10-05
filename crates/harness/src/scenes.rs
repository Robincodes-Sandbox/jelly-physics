//! Scenes are command lists, built with the same commands the viewer's tools send. Geometry is in pixels, so the
//! scale spike runs the same picture at different pixel sizes.

use jp_materials::{MaterialId, Table};
use jp_render::View;
use jp_sim::{Command, PixelRect, Stamped};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneId {
    DamBreak,
    SandPour,
}

impl SceneId {
    pub const ALL: [SceneId; 2] = [SceneId::DamBreak, SceneId::SandPour];
    pub fn name(self) -> &'static str {
        match self {
            SceneId::DamBreak => "dam-break",
            SceneId::SandPour => "sand-pour",
        }
    }
    pub fn from_index(i: u32) -> Option<SceneId> {
        SceneId::ALL.get(i as usize).copied()
    }
}

/// Wall thickness in pixels.
pub const WALL: i32 = 4;

/// Dam break: a square column of water against the left wall of a long tank, released at t = 0 (Ritter).
#[derive(Clone, Copy, Debug)]
pub struct DamGeometry {
    pub column_w: i32,
    pub column_h: i32,
    pub tank_w: i32,
    pub tank_h: i32,
}

pub const DAM: DamGeometry = DamGeometry { column_w: 96, column_h: 96, tank_w: 480, tank_h: 120 };

/// Sand pour: a spout above a walled floor.
#[derive(Clone, Copy, Debug)]
pub struct PourGeometry {
    pub floor_w: i32,
    pub spout_x: i32,
    pub spout_y: i32,
    pub spout_w: i32,
    pub rows_per_s: f32,
    pub pour_s: f32,
}

pub const POUR: PourGeometry =
    PourGeometry { floor_w: 400, spout_x: 196, spout_y: 70, spout_w: 8, rows_per_s: 30.0, pour_s: 8.0 };

pub struct Scene {
    pub id: SceneId,
    pub commands: Vec<Stamped>,
    pub duration_s: f64,
    pub view: View,
}

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0, y0, x1, y1 }
}

fn mat(table: &Table, name: &str) -> MaterialId {
    table.id(name).unwrap_or(MaterialId::EMPTY)
}

pub fn build(id: SceneId, table: &Table, tick_hz: u32) -> Scene {
    let rock = mat(table, "rock");
    let fill = |material, r| Stamped { tick: 0, command: Command::Fill { material, rect: r } };
    match id {
        SceneId::DamBreak => dam(table, DAM),
        SceneId::SandPour => {
            let g = POUR;
            let commands = vec![
                fill(rock, rect(0, 0, g.floor_w, WALL)),
                fill(rock, rect(0, WALL, WALL, WALL + 40)),
                fill(rock, rect(g.floor_w - WALL, WALL, g.floor_w, WALL + 40)),
                Stamped {
                    tick: 0,
                    command: Command::Pour {
                        material: mat(table, "sand"),
                        x: g.spout_x,
                        y: g.spout_y,
                        width: g.spout_w,
                        rows_per_s: g.rows_per_s,
                        duration_ticks: (g.pour_s * f64::from(tick_hz) as f32) as u32,
                    },
                },
            ];
            let view = View { x0: 0, y0: 0, w: g.floor_w as usize, h: (g.spout_y + 8) as usize };
            Scene { id, commands, duration_s: 12.0, view }
        }
    }
}

/// The dam break for any geometry; `jp bench` scales it.
pub fn dam(table: &Table, g: DamGeometry) -> Scene {
    let rock = mat(table, "rock");
    let fill = |material, r| Stamped { tick: 0, command: Command::Fill { material, rect: r } };
    let right = WALL + g.tank_w;
    let commands = vec![
        fill(rock, rect(0, 0, right + WALL, WALL)),
        fill(rock, rect(0, WALL, WALL, WALL + g.tank_h)),
        fill(rock, rect(right, WALL, right + WALL, WALL + g.tank_h)),
        // A lid: the run-up at the far wall reaches past any wall a 10 m column can be given.
        fill(rock, rect(0, WALL + g.tank_h, right + WALL, 2 * WALL + g.tank_h)),
        fill(mat(table, "water"), rect(WALL, WALL, WALL + g.column_w, WALL + g.column_h)),
    ];
    let view = View { x0: 0, y0: 0, w: (right + WALL) as usize, h: (2 * WALL + g.tank_h) as usize };
    Scene { id: SceneId::DamBreak, commands, duration_s: 10.0, view }
}
