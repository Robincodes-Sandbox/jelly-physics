//! Scenes are command lists, built with the same commands the viewer's tools send. Geometry is in pixels, so the
//! scale spike runs the same picture at different pixel sizes.

use jp_materials::{MaterialId, Settings, Table};
use jp_render::View;
use jp_sim::{Command, Launch, PixelRect, Stamped};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneId {
    DamBreak,
    SandPour,
    Strata,
    /// An empty walled tank for the viewer's tools; not judged.
    Sandbox,
    /// Bodies in the sandbox tank: a tall block tipped, a stack pushed over, planks and stones down a step. The rigid
    /// spike's film (ADR 0017); judged by `tests/rigid.rs`.
    Topple,
}

impl SceneId {
    /// The judged scenes: the report runs these.
    pub const ALL: [SceneId; 3] = [SceneId::DamBreak, SceneId::SandPour, SceneId::Strata];
    /// Every scene, by the index the command line and the viewer use.
    pub const INDEXED: [SceneId; 5] = [SceneId::DamBreak, SceneId::SandPour, SceneId::Strata, SceneId::Sandbox, SceneId::Topple];
    pub fn name(self) -> &'static str {
        match self {
            SceneId::DamBreak => "dam-break",
            SceneId::SandPour => "sand-pour",
            SceneId::Strata => "strata",
            SceneId::Sandbox => "sandbox",
            SceneId::Topple => "topple",
        }
    }
    pub fn index(self) -> u32 {
        SceneId::INDEXED.iter().position(|&s| s == self).unwrap_or(0) as u32
    }
    pub fn from_index(i: u32) -> Option<SceneId> {
        SceneId::INDEXED.get(i as usize).copied()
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

pub const POUR: PourGeometry = PourGeometry { floor_w: 400, spout_x: 196, spout_y: 70, spout_w: 8, rows_per_s: 30.0, pour_s: 8.0 };

/// Strata: five liquid columns side by side in no order of density, released together; once they have had time to
/// sort, four blocks of grains drop in from above.
#[derive(Clone, Copy, Debug)]
pub struct StrataGeometry {
    pub tank_w: i32,
    pub tank_h: i32,
    pub column_h: i32,
    pub drop_s: f32,
}

pub const STRATA: StrataGeometry = StrataGeometry { tank_w: 300, tank_h: 150, column_h: 60, drop_s: 6.0 };
/// Left to right; each column is a fifth of the tank.
pub const STRATA_LIQUIDS: [&str; 5] = ["oil", "lava", "water", "crude", "brine"];
pub const STRATA_GRAINS: [&str; 4] = ["sand", "gravel", "soil", "snow"];

/// The sandbox tank, in pixels inside the walls, at the play pixel.
pub const SANDBOX_W: i32 = 400;
pub const SANDBOX_H: i32 = 220;
/// Safe play-pixel bounds for an aspect-matched sandbox (`sandbox_sized`).
pub const SANDBOX_MIN: i32 = 120;
pub const SANDBOX_MAX: i32 = 800;
/// The play pixel (ADR 0015). At a pixel size that divides it a whole number of times, the sandbox keeps its size in
/// metres: tank and walls take that many pixels for each of the play pixel's (the viewer's density toggle). At any
/// other size it keeps its size in pixels.
pub const PLAY_PIXEL_M: f32 = 0.015;
pub const MAX_DENSITY: i32 = 4;

/// The sandbox's pixels per play pixel at `pixel_size_m`: 1 unless the play pixel is 2 to `MAX_DENSITY` of them.
pub fn sandbox_density(pixel_size_m: f32) -> i32 {
    sandbox_density_at(pixel_size_m, PLAY_PIXEL_M)
}

/// The same for a play pixel of `play_pixel_m`: the world scale (pixel-game-4#218) multiplies the play pixel, and the
/// quality divides it.
pub fn sandbox_density_at(pixel_size_m: f32, play_pixel_m: f32) -> i32 {
    let k = play_pixel_m / pixel_size_m;
    (2..=MAX_DENSITY).find(|&d| (k - d as f32).abs() < 1e-3).unwrap_or(1)
}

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

pub fn build(id: SceneId, table: &Table, settings: &Settings) -> Scene {
    let tick_hz = settings.tick_hz;
    let rock = mat(table, "rock");
    let fill = |material, r| Stamped { tick: 0, command: Command::Fill { material, rect: r } };
    match id {
        SceneId::DamBreak => dam(table, DAM),
        SceneId::Strata => strata(table, STRATA, tick_hz),
        SceneId::Sandbox => sandbox_sized(table, settings, SANDBOX_W, SANDBOX_H),
        SceneId::Topple => {
            // Topple's bodies are placed in play pixels: it keeps the play pixel's box.
            let (w, h, wall) = (SANDBOX_W, SANDBOX_H, WALL);
            let mut commands = vec![
                fill(rock, rect(0, 0, w + 2 * wall, wall)),
                fill(rock, rect(0, wall, wall, wall + h)),
                fill(rock, rect(w + wall, wall, w + 2 * wall, wall + h)),
            ];
            let view = View { x0: 0, y0: 0, w: (w + 2 * wall) as usize, h: (h + wall) as usize };
            commands.extend(topple(table, settings).into_iter().map(|command| Stamped { tick: 0, command }));
            Scene { id, commands, duration_s: 6.0, view }
        }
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

/// An empty walled sandbox of `inner_w` by `inner_h` play pixels inside the walls (clamped to `SANDBOX_MIN..=SANDBOX_MAX`
/// and rounded even for 2-pixel cell alignment), scaled by `sandbox_density_at`.
pub fn sandbox_sized(table: &Table, settings: &Settings, inner_w: i32, inner_h: i32) -> Scene {
    let rock = mat(table, "rock");
    let fill = |material, r| Stamped { tick: 0, command: Command::Fill { material, rect: r } };
    let d = sandbox_density_at(settings.pixel_size_m, settings.play_pixel_m);
    let iw = (inner_w.clamp(SANDBOX_MIN, SANDBOX_MAX) / 2) * 2;
    let ih = (inner_h.clamp(SANDBOX_MIN, SANDBOX_MAX) / 2) * 2;
    let (w, h, wall) = (iw * d, ih * d, WALL * d);
    let commands = vec![
        fill(rock, rect(0, 0, w + 2 * wall, wall)),
        fill(rock, rect(0, wall, wall, wall + h)),
        fill(rock, rect(w + wall, wall, w + 2 * wall, wall + h)),
    ];
    let view = View { x0: 0, y0: 0, w: (w + 2 * wall) as usize, h: (h + wall) as usize };
    Scene { id: SceneId::Sandbox, commands, duration_s: f64::INFINITY, view }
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

pub fn strata(table: &Table, g: StrataGeometry, tick_hz: u32) -> Scene {
    let rock = mat(table, "rock");
    let at = |tick: u64, material, r| Stamped { tick, command: Command::Fill { material, rect: r } };
    let right = WALL + g.tank_w;
    let mut commands = vec![
        at(0, rock, rect(0, 0, right + WALL, WALL)),
        at(0, rock, rect(0, WALL, WALL, WALL + g.tank_h)),
        at(0, rock, rect(right, WALL, right + WALL, WALL + g.tank_h)),
    ];
    let cw = g.tank_w / STRATA_LIQUIDS.len() as i32;
    for (i, name) in STRATA_LIQUIDS.iter().enumerate() {
        let x = WALL + i as i32 * cw;
        commands.push(at(0, mat(table, name), rect(x, WALL, x + cw, WALL + g.column_h)));
    }
    let drop = (f64::from(g.drop_s) * f64::from(tick_hz)) as u64;
    let gw = g.tank_w / STRATA_GRAINS.len() as i32;
    for (i, name) in STRATA_GRAINS.iter().enumerate() {
        let x = WALL + i as i32 * gw + gw / 4;
        commands.push(at(drop, mat(table, name), rect(x, WALL + g.tank_h - 40, x + gw / 2, WALL + g.tank_h - 16)));
    }
    let view = View { x0: 0, y0: 0, w: (right + WALL) as usize, h: (WALL + g.tank_h) as usize };
    Scene { id: SceneId::Strata, commands, duration_s: 20.0, view }
}

/// The rigid spike's picture, in pixels inside the sandbox tank. Forces are in newtons for a 1.5 cm pixel, where the
/// film is made; at other sizes the same pushes are relatively stronger or weaker.
fn topple(table: &Table, settings: &Settings) -> Vec<Command> {
    let (rock, wood, brick) = (mat(table, "rock"), mat(table, "wood"), mat(table, "brick"));
    let (s, g) = (settings.pixel_size_m, settings.gravity_m_s2);
    let kg = |m: MaterialId, w: i32, h: i32| table.get(m).map_or(0.0, |t| t.density_kg_m3) * (w * h) as f32 * s * s * s;
    let body = |material, x0, y0, w, h, launch| Command::Body { material, rect: rect(x0, y0, x0 + w, y0 + h), launch };
    let still = Launch::default();
    let push = |x: f32, y: f32, fx_n: f32| Command::Push { x_m: x * s, y_m: y * s, fx_n, fy_n: 0.0, duration_ticks: 90 };
    let mut c = Vec::new();
    // A tall rock block, 8 by 64 px, pushed at its top at 1.5 times the tipping force m g w / 2h.
    c.push(body(rock, 40, WALL, 8, 64, still));
    c.push(push(44.0, (WALL + 63) as f32, 1.5 * kg(rock, 8, 64) * g * 8.0 / 128.0));
    // Eight brick blocks, 8 by 16 px, pushed evenly along the stack at twice the force that tips it at the base,
    // m g w / (n h) a block.
    for i in 0..8 {
        c.push(body(brick, 110, WALL + 16 * i, 8, 16, still));
    }
    for i in 0..8 {
        c.push(push(114.0, (WALL + 16 * i + 8) as f32, 2.0 * kg(brick, 8, 16) * g * 8.0 / 128.0));
    }
    // A rock step, and wood planks and stones thrown at it.
    c.push(Command::Fill { material: rock, rect: rect(260, WALL, WALL + SANDBOX_W, WALL + 30) });
    c.push(Command::Fill { material: rock, rect: rect(330, WALL + 30, WALL + SANDBOX_W, WALL + 60) });
    c.push(body(wood, 180, WALL + 150, 48, 4, Launch { vx_m_s: 1.5, vy_m_s: 0.0, spin_rad_s: 2.0 }));
    c.push(body(wood, 220, WALL + 190, 32, 3, Launch { vx_m_s: 1.0, vy_m_s: 1.0, spin_rad_s: -3.0 }));
    c.push(body(rock, 300, WALL + 160, 10, 10, Launch { vx_m_s: -0.5, vy_m_s: 0.0, spin_rad_s: 4.0 }));
    c.push(body(rock, 360, WALL + 170, 14, 9, Launch { vx_m_s: -2.0, vy_m_s: 0.5, spin_rad_s: 0.0 }));
    c.push(body(brick, 250, WALL + 120, 16, 8, Launch { vx_m_s: 0.0, vy_m_s: 0.0, spin_rad_s: 1.0 }));
    c
}

#[cfg(test)]
mod density {
    use super::*;

    #[test]
    fn the_sandbox_keeps_its_metres_at_a_whole_division_of_the_play_pixel() {
        let t = Table::builtin().unwrap();
        let mut s = Settings::builtin().unwrap();
        for (px, d) in [(0.015, 1), (0.0075, 2), (0.005, 3), (0.00375, 4), (0.01, 1), (0.05, 1), (0.1, 1)] {
            assert_eq!(sandbox_density(px), d, "{px}");
            s.pixel_size_m = px;
            let v = build(SceneId::Sandbox, &t, &s).view;
            assert_eq!((v.w, v.h), (((SANDBOX_W + 2 * WALL) * d) as usize, ((SANDBOX_H + WALL) * d) as usize));
        }
    }

    /// pixel-game-4#218: at a world scale the play pixel is that many 1.5 cm, and the quality divides it the same way.
    #[test]
    fn a_world_scale_multiplies_the_play_pixel() {
        let t = Table::builtin().unwrap();
        let mut s = Settings::builtin().unwrap();
        for scale in [10.0f32, 100.0, 1000.0] {
            for d in 1..=3 {
                let play = PLAY_PIXEL_M * scale;
                assert_eq!(sandbox_density_at(play / d as f32, play), d, "x{scale} density {d}");
                (s.pixel_size_m, s.play_pixel_m) = (play / d as f32, play);
                let v = build(SceneId::Sandbox, &t, &s).view;
                assert_eq!((v.w, v.h), (((SANDBOX_W + 2 * WALL) * d) as usize, ((SANDBOX_H + WALL) * d) as usize));
            }
        }
    }
}
