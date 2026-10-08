//! The flats of ADR 0050 as a world: `k` sandboxes stacked one above the other, `STRIDE` play pixels apart, so one
//! GPU grid holds them all and the air between keeps them apart. The island start lays a mound of soil in a sea in
//! every flat, widest in the middle one, so the three read as slices through one island.

use crate::scenes::{self, SceneId, SANDBOX_W, WALL};
use jp_materials::Table;
use jp_render::View;
use jp_sim::{Command, PixelRect, Stamped};

/// Play pixels from one flat's floor to the next: the sandbox's 224 rows and air, 128 cells of two pixels, so no
/// multigrid aggregate straddles two flats.
pub const STRIDE: i32 = 256;
/// The most flats: the draw shader's loop ceiling.
pub const MAX: u32 = 5;
/// The sea's depth and the island's base width in each flat, front first, and its height, in play pixels.
const SEA: i32 = 60;
const ISLAND_W: [i32; MAX as usize] = [170, 250, 190, 130, 90];
const ISLAND_H: i32 = 100;
/// The mound is laid in steps this many play pixels tall; the soil slumps them to its repose.
const STEP: i32 = 10;

/// The sandbox stacked `k` times at density `d`, with an island in each, and the view over all of them.
pub fn island(k: u32, d: i32, table: &Table, sc: &scenes::Scene) -> (Vec<Command>, View) {
    let k = k.clamp(1, MAX) as i32;
    let (water, soil) = (table.id("water"), table.id("soil"));
    let mut c = Vec::new();
    for f in 0..k {
        let up = f * STRIDE * d;
        let at = |x0: i32, y0: i32, x1: i32, y1: i32| PixelRect { x0: x0 * d, y0: y0 * d + up, x1: x1 * d, y1: y1 * d + up };
        for s in &sc.commands {
            if let Stamped { tick: 0, command: Command::Fill { material, rect }, .. } = s {
                c.push(Command::Fill { material: *material, rect: PixelRect { y0: rect.y0 + up, y1: rect.y1 + up, ..*rect } });
            }
        }
        let mid = WALL + SANDBOX_W / 2;
        if let Some(soil) = soil {
            let w = ISLAND_W[f as usize];
            for y in (0..ISLAND_H).step_by(STEP as usize) {
                let half = w * (ISLAND_H - y) / ISLAND_H / 2;
                c.push(Command::Fill { material: soil, rect: at(mid - half, WALL + y, mid + half, WALL + y + STEP) });
            }
        }
        if let Some(water) = water {
            let half = ISLAND_W[f as usize] * (ISLAND_H - SEA) / ISLAND_H / 2;
            c.push(Command::Fill { material: water, rect: at(WALL, WALL, mid - half, WALL + SEA) });
            c.push(Command::Fill { material: water, rect: at(mid + half, WALL, WALL + SANDBOX_W, WALL + SEA) });
        }
    }
    let one = sc.view;
    let view = View { h: one.h + ((k - 1) * STRIDE * d) as usize, ..one };
    (c, view)
}

/// Whether `id` can be stacked: only the sandbox, whose scripted matter is all at the start.
pub fn stacks(id: SceneId) -> bool {
    id == SceneId::Sandbox
}
