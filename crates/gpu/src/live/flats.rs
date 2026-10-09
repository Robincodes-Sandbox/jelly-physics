//! The flats of ADR 0050 in the picture: the stacked world drawn one flat behind another, each further one smaller,
//! raised and fogged, and the pointer taken onto the flat the tools act on. With one flat the frame is the look and
//! every transform is the identity.
//!
//! The 3D look (ADR 0050, "Looking 3D") reads the same placements as samples of one volume: `draw.wgsl` marches each
//! screen pixel back through the flats over their surfaces mixed in depth, and the camera drifts so the depth shows.

use super::look::Look;
use super::{Ctl, Live};
use crate::GpuMatter;

/// The most flats a look holds: the draw shader's loop ceiling.
pub(super) const MAX_FLATS: usize = 5;
/// Each flat back is drawn this much smaller than the one in front of it, about the frame's middle.
pub(super) const DEPTH_SCALE: f32 = 0.8;
/// The eye's height in the frame, as a share of a flat's height: a fish tank seen from halfway up its side (Robin,
/// 2026-10-09), so a flat back draws its rows that much nearer this one, the sea's surface rising toward it.
const EYE: f32 = 0.5;
/// Each flat back is mixed this much further toward the fog colour.
const DEPTH_FOG: f32 = 0.3;
/// The camera's drift: frame pixels a flat back at its widest, across and (half as far) up and down, and the seconds
/// of one sweep across. Slow and small: the depth shows without the stage swinging.
const DRIFT_PX: f32 = 7.0;
const DRIFT_PERIOD_S: f32 = 14.0;
/// A flat's depth in the 3D look and in the crossing, as a share of a flat's height. Was 0.22 of rise at 1.6 depth per
/// rise; kept so the crossing's spacing in metres does not move with the eye.
const SPACING: f32 = 0.352;

/// Sets the control block's flats from `look`.
pub(super) fn layout(ctl: &mut Ctl, look: &Look) {
    let n = (look.flats as usize).clamp(1, MAX_FLATS);
    ctl.nflat = n as u32;
    ctl.fh = if n > 1 { look.flat_h.clamp(1, look.h.max(1)) as f32 } else { look.h.max(1) as f32 };
    ctl.fstride = if n > 1 { look.flat_stride.max(1) as f32 } else { 0.0 };
    ctl.pick = ctl.pick.min(n as u32 - 1);
    let world = world_scale(look);
    let eye = EYE * ctl.fh;
    let [front, back] = look.flat_level.map(|l| if l.is_finite() { l.clamp(0.0, ctl.fh) } else { 0.0 });
    for (f, q) in ctl.fl.iter_mut().enumerate() {
        let k = f as i32;
        let (scale, level) = if f == 0 { (1.0, front) } else { (world * DEPTH_SCALE.powi(k), back) };
        // The level's row in this flat lands in perspective toward the eye: DEPTH_SCALE as far from it as the front's.
        let rise = eye + (front - eye) * DEPTH_SCALE.powi(k) - scale * level;
        *q = [scale, 0.0, rise, 1.0 - (1.0 - DEPTH_FOG).powi(k)];
    }
    ctl.cam[0][3] = if n > 1 { 1.0 } else { 0.0 };
    // The sea's rise a flat back at the front, frame rows; at least one, so a step in depth always reads.
    let r = ((eye - front) * (1.0 - DEPTH_SCALE)).max(1.0);
    ctl.cam[1] = [r, back, SPACING * ctl.fh, DEPTH_SCALE];
}

/// The camera's drift `dt_s` on, while the 3D look is on: a slow Lissajous sweep, so no two passes look alike.
pub(super) fn camera(ctl: &mut Ctl, dt_s: f32) {
    if ctl.cam[0][3] == 0.0 || !dt_s.is_finite() {
        return;
    }
    let t = (ctl.cam[0][2] + dt_s.clamp(0.0, 0.25)) % (1000.0 * DRIFT_PERIOD_S);
    let w = std::f32::consts::TAU / DRIFT_PERIOD_S;
    ctl.cam[0] = [DRIFT_PX * (w * t).sin(), 0.5 * DRIFT_PX * (0.618 * w * t).sin(), t, 1.0];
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
    // The 3D look samples flat f at the screen point moved by the drift f times.
    let (fx, fy) = if c.cam[0][3] != 0.0 { (fx + c.cam[0][0] * f as f32, fy + c.cam[0][1] * f as f32) } else { (fx, fy) };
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

    /// Whether flats are drawn as one 3D volume (the default) or as flat cards one behind another.
    pub fn set_depth_look(&mut self, on: bool) {
        if self.ctl.nflat > 1 {
            self.ctl.cam[0] = if on { [0.0, 0.0, self.ctl.cam[0][2], 1.0] } else { [0.0; 4] };
            self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        }
    }

    /// Whether the picture skips the pixels of the flats that the screen hides (the default), or draws every one: the
    /// two must show the same frame but where something uncovers faster than a frame.
    pub fn set_hiding(&mut self, on: bool) {
        self.ctl.full = u32::from(!on);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// The 3D look's surfaces as the last picture found them: per flat and column, the row above the flat's floor (0
    /// for none), the colour, with bit 24 set for a liquid's, and the row smoothed across columns as an f32's bits; then
    /// the same three for the bed under a liquid (the surface itself where there is none).
    pub fn surfaces(&self) -> Result<Vec<[u32; 6]>, String> {
        let bytes = self.matter.gpu.read(&self.surf, self.surf.size())?;
        Ok(bytemuck::cast_slice::<u8, u32>(&bytes).as_chunks::<6>().0.to_vec())
    }

    /// Whether liquid crosses between the flats (ADR 0050 stage C; the default), or each flat keeps its own.
    pub fn set_crossing(&mut self, on: bool) {
        self.cross.on = on;
    }

    /// The crossing as the last tick left it (`cross.wgsl`): the pair, per side and column the matter count, liquid
    /// count and top word, and per unit its discharge, accumulator, trade and material as words.
    pub fn crossing(&self) -> Result<(u32, Vec<u32>, Vec<u32>), String> {
        self.cross.read(&self.matter.gpu)
    }

    /// The crossing's kernels timed on the GPU, as `profile_view` times the picture: phase "cross", then each kernel.
    /// Runs them twice, so particles may cross twice: for timing, not for judged runs. Empty while it is off.
    pub fn profile_cross(&self) -> Result<Vec<(String, f64, usize)>, String> {
        let plan: Vec<(&'static str, &crate::kernels::Op)> = self.cross.ops().iter().map(|op| ("cross", op)).collect();
        if plan.is_empty() {
            return Ok(Vec::new());
        }
        self.matter.time(&plan)
    }

    /// The flats' spacing in depth, metres: what the 3D look draws between them and what liquid crosses.
    pub fn flat_spacing_m(&self) -> f32 {
        self.ctl.cam[1][2] * self.matter.p.s
    }

    /// Flats in the look, and the one the tools act on.
    pub fn flats(&self) -> (u32, u32) {
        (self.ctl.nflat.max(1), self.ctl.pick)
    }
}
