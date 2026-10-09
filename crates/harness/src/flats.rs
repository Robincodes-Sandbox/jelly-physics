//! The flats of ADR 0050 as a world: `k` sandboxes stacked one above the other, `STRIDE` play pixels apart, so one
//! GPU grid holds them all and the air between keeps them apart. The island start lays a mound of soil in a sea in
//! every flat, widest in the middle one, so the three read as slices through one island.
//!
//! The flats behind the front are worlds at `WORLD` times the scale: the same cells hold a box that much wider, drawn
//! that much larger (and smaller again by depth), so their ends sit off the frame at no more cost. Their gravity is
//! scaled to match (`jp_gpu`'s live flats). Sizes below are in the front's play pixels and divided down for them.

use crate::scenes::{self, SceneId, SANDBOX_W, WALL};
use jp_materials::Table;
use jp_render::View;
use jp_sim::{Command, PixelRect, Stamped};

/// Play pixels from one flat's floor to the next: the sandbox's 224 rows and air, 128 cells of two pixels, so no
/// multigrid aggregate straddles two flats.
pub const STRIDE: i32 = 256;
/// The most flats: the draw shader's loop ceiling.
pub const MAX: u32 = 5;
/// The flats behind the front, in front play pixels to one of theirs.
pub const WORLD: i32 = 2;
/// The sea's depth, and the island's base width in each flat, front first, and its height, in front play pixels.
const SEA: i32 = 40;
/// The back flats' sea depth in their own play pixels: their flats are drawn a fifth of the frame higher each (the
/// gpu's `DEPTH_RISE`), so the sea runs that deep and more on the screen, and its bed stays behind the water in front.
const BACK_SEA: i32 = 46;
const ISLAND_W: [i32; MAX as usize] = [300, 420, 320, 220, 140];
const ISLAND_H: i32 = 80;
/// The mound is laid in steps this many of the flat's own play pixels tall; the soil slumps them to its repose.
const STEP: i32 = 5;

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
        // Behind the front the island stands as far out of a deeper sea, its base widened to keep the slope.
        let (sea, w, h) = if f == 0 {
            (SEA, ISLAND_W[0], ISLAND_H)
        } else {
            let h = BACK_SEA + (ISLAND_H - SEA) / WORLD;
            (BACK_SEA, ISLAND_W[f as usize] * h / ISLAND_H, h)
        };
        let mid = WALL + SANDBOX_W / 2;
        if let Some(soil) = soil {
            for y in (0..h).step_by(STEP as usize) {
                let half = w * (h - y) / h / 2;
                c.push(Command::Fill { material: soil, rect: at(mid - half, WALL + y, mid + half, WALL + (y + STEP).min(h)) });
            }
        }
        // The sea fills round the mound step by step, never over its soil: a pixel of both would push the water up
        // past the level the flats are lined up on, and the crossing between flats would drain toward the lower.
        if let Some(water) = water {
            for y in (0..sea).step_by(STEP as usize) {
                let half = if soil.is_some() { w * (h - y) / h / 2 } else { 0 };
                let top = WALL + (y + STEP).min(sea);
                c.push(Command::Fill { material: water, rect: at(WALL, WALL + y, mid - half, top) });
                c.push(Command::Fill { material: water, rect: at(mid + half, WALL + y, WALL + SANDBOX_W, top) });
            }
        }
    }
    let one = sc.view;
    let view = View { h: one.h + ((k - 1) * STRIDE * d) as usize, ..one };
    (c, view)
}

/// The sandbox stacked `k` times at density `d`, bare: a sea `sea` rows deep in each flat's own play pixels, between
/// rock shoulders that leave a basin `basin[0]` wide in the middle and stand `basin[1]` tall (none at the full width).
/// The small world of a flats case (ADR 0059): what is poured is all that is there.
pub fn floor(k: u32, d: i32, sea: i32, basin: [i32; 2], table: &Table, sc: &scenes::Scene) -> Result<(Vec<Command>, View), String> {
    let k = k.clamp(1, MAX) as i32;
    let water = table.id("water").ok_or("no water")?;
    let rock = table.id("rock").ok_or("no rock")?;
    let (bw, bh) = (basin[0].clamp(8, SANDBOX_W), basin[1].max(0));
    let (x0, x1) = (WALL + (SANDBOX_W - bw) / 2, WALL + (SANDBOX_W + bw) / 2);
    let mut c = Vec::new();
    for f in 0..k {
        let up = f * STRIDE * d;
        let at = |x0: i32, y0: i32, x1: i32, y1: i32| PixelRect { x0: x0 * d, y0: y0 * d + up, x1: x1 * d, y1: y1 * d + up };
        for s in &sc.commands {
            if let Stamped { tick: 0, command: Command::Fill { material, rect }, .. } = s {
                c.push(Command::Fill { material: *material, rect: PixelRect { y0: rect.y0 + up, y1: rect.y1 + up, ..*rect } });
            }
        }
        if bw < SANDBOX_W && bh > 0 {
            c.push(Command::Fill { material: rock, rect: at(WALL, WALL, x0, WALL + bh) });
            c.push(Command::Fill { material: rock, rect: at(x1, WALL, WALL + SANDBOX_W, WALL + bh) });
        }
        if sea > 0 {
            c.push(Command::Fill { material: water, rect: at(x0, WALL, x1, WALL + sea) });
        }
    }
    let view = View { h: sc.view.h + ((k - 1) * STRIDE * d) as usize, ..sc.view };
    Ok((c, view))
}

/// `look` drawn as `k` flats of the island at density `d`, `one` the view of a single flat.
#[cfg(feature = "gpu-view")]
pub fn look(look: &mut jp_gpu::Look, k: u32, d: i32, one: View) {
    look.flats = k.clamp(1, MAX);
    look.flat_h = one.h;
    look.flat_stride = STRIDE * d;
    look.flat_scale = WORLD as f32;
    look.flat_level = [((WALL + SEA) * d) as f32, ((WALL + BACK_SEA) * d) as f32];
}

/// The nozzle at shares `at` of the frame (x from the left, y from the bottom), in canvas pixels from the top left as
/// the viewer's pointer gives it: the frame is fitted to the canvas and centred (`Live::resize`).
#[cfg(feature = "gpu-view")]
pub fn nozzle(canvas: (u32, u32), at: [f32; 2], width_px: u32, material: u16, look: &jp_gpu::Look) -> jp_gpu::Input {
    let (cw, ch) = (canvas.0 as f32, canvas.1 as f32);
    let (vw, fh) = (look.w.max(1) as f32, look.flat_h.max(1) as f32);
    let scale = (cw / vw).min(ch / fh);
    let (offx, offy) = (0.5 * (cw - vw * scale), 0.5 * (ch - fh * scale));
    let (x, y) = (offx + at[0] * vw * scale, offy + (1.0 - at[1]) * fh * scale);
    jp_gpu::Input { x, y, pour: true, width_px, material, ..jp_gpu::Input::default() }
}

/// Whether `id` can be stacked: only the sandbox, whose scripted matter is all at the start.
pub fn stacks(id: SceneId) -> bool {
    id == SceneId::Sandbox
}
