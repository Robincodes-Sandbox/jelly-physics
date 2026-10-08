//! The flats of ADR 0050 in the picture: the stacked world drawn one flat behind another, each further one smaller,
//! raised and fogged, and the pointer taken onto the flat the tools act on. With one flat the frame is the look and
//! every transform is the identity.

use super::look::Look;
use super::{Ctl, Live};
use crate::GpuMatter;

/// The most flats a look holds: the draw shader's loop ceiling.
pub(super) const MAX_FLATS: usize = 5;
/// Each flat back is drawn this much smaller than the one in front of it, about the frame's middle.
const DEPTH_SCALE: f32 = 0.8;
/// Each flat back has its sea this fraction of a flat's height higher on the screen than the one in front: the stage
/// seen from above, high enough that the back flats show over a tall front (Robin, 2026-10-08 night).
const DEPTH_RISE: f32 = 0.22;
/// Each flat back is mixed this much further toward the fog colour.
const DEPTH_FOG: f32 = 0.3;

/// Sets the control block's flats from `look`.
pub(super) fn layout(ctl: &mut Ctl, look: &Look) {
    let n = (look.flats as usize).clamp(1, MAX_FLATS);
    ctl.nflat = n as u32;
    ctl.fh = if n > 1 { look.flat_h.clamp(1, look.h.max(1)) as f32 } else { look.h.max(1) as f32 };
    ctl.fstride = if n > 1 { look.flat_stride.max(1) as f32 } else { 0.0 };
    ctl.pick = ctl.pick.min(n as u32 - 1);
    let world = world_scale(look);
    let [front, back] = look.flat_level.map(|l| if l.is_finite() { l.clamp(0.0, ctl.fh) } else { 0.0 });
    for (f, q) in ctl.fl.iter_mut().enumerate() {
        let k = f as i32;
        let (scale, level) = if f == 0 { (1.0, front) } else { (world * DEPTH_SCALE.powi(k), back) };
        // The level's row in this flat lands DEPTH_RISE of a flat's height a flat above the front's.
        let rise = front + DEPTH_RISE * ctl.fh * f as f32 - scale * level;
        *q = [scale, 0.0, rise, 1.0 - (1.0 - DEPTH_FOG).powi(k)];
    }
}

/// Gravity in the flats behind the front, scaled by one over their world scale (Froude: a world twice the size, drawn
/// twice as large, falls as it should at half the gravity), from midway through the air below the first of them.
pub(super) fn gravity(m: &mut GpuMatter, look: &Look) {
    let world = world_scale(look);
    if look.flats <= 1 || world == 1.0 {
        (m.p.grow, m.p.gk) = (u32::MAX, 1.0);
        return;
    }
    let y_px = look.y0 as f32 + 0.5 * (look.flat_h as f32 + look.flat_stride as f32);
    let row = ((y_px * m.p.s - m.p.oy) / m.p.h).floor().max(0.0);
    (m.p.grow, m.p.gk) = (row as u32, 1.0 / world);
}

/// A point in the frame (world pixels from its bottom left) to world pixels on the picked flat: the inverse of the
/// draw shader's map for that flat.
pub(super) fn onto(c: &Ctl, fx: f32, fy: f32) -> (f32, f32) {
    let f = (c.pick as usize).min(MAX_FLATS - 1);
    let [scale, dx, dy, _] = c.fl[f];
    let cx = 0.5 * c.vw as f32;
    let lx = cx + (fx - cx - dx) / scale;
    let ly = (fy - dy) / scale + f as f32 * c.fstride;
    (c.vx0 as f32 + lx, c.vy0 as f32 + ly)
}

/// The back flats' world scale, 1 where the look leaves it unset or out of reason.
fn world_scale(look: &Look) -> f32 {
    if look.flat_scale.is_finite() && look.flat_scale > 0.0 { look.flat_scale.clamp(0.25, 4.0) } else { 1.0 }
}

impl Live {
    /// The flat the pointer's tools act on from now on, 0 the front; held within the look's flats.
    pub fn set_flat(&mut self, flat: u32) {
        self.ctl.pick = flat.min(self.ctl.nflat.max(1) - 1);
    }

    /// Whether the picture skips the pixels of the flats that the screen hides (the default), or draws every one: the
    /// two must show the same frame but where something uncovers faster than a frame.
    pub fn set_hiding(&mut self, on: bool) {
        self.ctl.full = u32::from(!on);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// Flats in the look, and the one the tools act on.
    pub fn flats(&self) -> (u32, u32) {
        (self.ctl.nflat.max(1), self.ctl.pick)
    }
}
