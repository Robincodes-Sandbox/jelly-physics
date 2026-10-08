//! The flats of ADR 0050 in the picture: the stacked world drawn one flat behind another, each further one smaller,
//! raised and fogged, and the pointer taken onto the flat the tools act on. With one flat the frame is the look and
//! every transform is the identity.

use super::look::Look;
use super::{Ctl, Live};

/// The most flats a look holds: the draw shader's loop ceiling.
pub(super) const MAX_FLATS: usize = 5;
/// Each flat back is drawn this much smaller than the one in front of it, about the frame's middle.
const DEPTH_SCALE: f32 = 0.8;
/// Each flat back has its floor this many frame pixels higher on the screen: the stage seen from slightly above.
const DEPTH_RISE_PX: f32 = 22.0;
/// Each flat back is mixed this much further toward the fog colour.
const DEPTH_FOG: f32 = 0.3;

/// Sets the control block's flats from `look`.
pub(super) fn layout(ctl: &mut Ctl, look: &Look) {
    let n = (look.flats as usize).clamp(1, MAX_FLATS);
    ctl.nflat = n as u32;
    ctl.fh = if n > 1 { look.flat_h.clamp(1, look.h.max(1)) as f32 } else { look.h.max(1) as f32 };
    ctl.fstride = if n > 1 { look.flat_stride.max(1) as f32 } else { 0.0 };
    ctl.pick = ctl.pick.min(n as u32 - 1);
    for (f, q) in ctl.fl.iter_mut().enumerate() {
        let k = f as i32;
        *q = [DEPTH_SCALE.powi(k), 0.0, DEPTH_RISE_PX * f as f32, 1.0 - (1.0 - DEPTH_FOG).powi(k)];
    }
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

impl Live {
    /// The flat the pointer's tools act on from now on, 0 the front; held within the look's flats.
    pub fn set_flat(&mut self, flat: u32) {
        self.ctl.pick = flat.min(self.ctl.nflat.max(1) - 1);
    }

    /// Flats in the look, and the one the tools act on.
    pub fn flats(&self) -> (u32, u32) {
        (self.ctl.nflat.max(1), self.ctl.pick)
    }
}
