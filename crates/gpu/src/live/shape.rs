//! A drawn shape's grains placed at rest (ADR 0106): each at its own dilation (ADR 0102, the volume it claims over a
//! loose pixel's, in `Part.r` as `taken.parts_of` writes it) and its own temperature, as the CPU's `Command::Shape`
//! spawns them. pour.wgsl knows them by `SHAPE_MARK` in `cu.y`: it zeroes `cu`, sets the enthalpy from `cu.x`, and
//! leaves them out of the pour's volume source, since a packed shape is not a pour into full cells.

use super::Live;
use crate::Part;

/// `cu.y` of a shape's candidate (pour.wgsl `SHAPE_MARK`): no particle carries an affine term this size.
pub(crate) const SHAPE_MARK: f32 = 3.0e38;

impl Live {
    /// Queues `grains` of `material` for the next tick: per grain x and y in metres, its dilation (zero or below) and
    /// its temperature C, NaN for the spawn temperature the pour takes. Grains on ground or off the grid are left out.
    /// Returns how many were queued; none for a material the GPU does not take.
    pub fn place_shape(&mut self, grains: &[[f32; 4]], material: u16) -> u32 {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return 0 };
        let (ox, oy) = self.matter.origin_px;
        let start = self.placed.len();
        for &[x, y, dilation, temp_c] in grains {
            let g = &self.matter.ground;
            let ph = (g.px.len() / g.w.max(1)) as i32;
            let (bx, by) = ((x / s).floor() as i32 - ox, (y / s).floor() as i32 - oy);
            if !(x.is_finite() && y.is_finite()) || bx < 0 || by < 0 || bx >= g.w as i32 || by >= ph || g.px[(by * g.w as i32 + bx) as usize] != 0 {
                continue;
            }
            let m = crate::taken::word(m, crate::taken::seed(self.spawned));
            self.spawned += 1;
            self.matter.grains |= self.matter.taken.is_grain(m);
            self.matter.freezable |= self.matter.taken.freezes(m);
            self.matter.viscous |= self.matter.taken.is_viscous(m);
            self.matter.heat.on |= self.matter.heat.spawns_hot(m) || !temp_c.is_nan();
            let r = dilation.min(0.0).to_bits();
            self.placed.push(Part { x: [x, y], cu: [temp_c, SHAPE_MARK], m, d, r, ..Part::default() });
        }
        let n = self.placed.len() - start;
        // A liquid that carries beans has them, as its pour does; a packed grain's `r` is its dilation, and no row
        // that compacts carries beans.
        if grains.iter().all(|g| g[2] == 0.0) {
            let mut row = self.placed.split_off(start);
            self.beans_in(&mut row, material);
            self.placed.append(&mut row);
        }
        n as u32
    }
}
