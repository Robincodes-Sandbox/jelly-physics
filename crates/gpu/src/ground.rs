//! The fixed terrain on the GPU, editable: solid pixels over the box (the particles' stops in `g2p.wgsl`) and the
//! cells they make (the grid's solid boundary in `grid.wgsl`). An edit changes the host copy and uploads the rows it
//! touched. Particles caught inside new ground leave with the next tick's leavers (`pour.wgsl`).

use crate::GpuMatter;

pub(crate) struct Ground {
    /// Over the box, rows from the bottom: 1 where the pixel is solid.
    pub px: Vec<u32>,
    pub w: usize,
    pub solid: wgpu::Buffer,
    pub solid_pxb: wgpu::Buffer,
}

/// A cell is solid when at least two of its four pixels are.
pub(crate) fn cell(px: &[u32], w: usize, i: usize, j: usize) -> u32 {
    let n = px[2 * j * w + 2 * i] + px[2 * j * w + 2 * i + 1] + px[(2 * j + 1) * w + 2 * i] + px[(2 * j + 1) * w + 2 * i + 1];
    u32::from(n >= 2)
}

impl GpuMatter {
    /// Sets the world pixels `w` by `h` from (x0, y0), y up, solid where `solid` says, clipped to the box. Returns
    /// whether any pixel changed.
    pub fn set_ground(&mut self, x0: i32, y0: i32, w: usize, h: usize, solid: &[bool]) -> bool {
        let g = &mut self.ground;
        let (pw, ph) = (g.w as i32, (g.px.len() / g.w.max(1)) as i32);
        let (ox, oy) = self.origin_px;
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let (bx, by) = (x0 + x - ox, y0 + y - oy);
                if bx < 0 || by < 0 || bx >= pw || by >= ph {
                    continue;
                }
                let v = u32::from(solid.get((y * w as i32 + x) as usize).copied().unwrap_or(false));
                let k = (by * pw + bx) as usize;
                if g.px[k] != v {
                    g.px[k] = v;
                    (lo, hi) = (lo.min(by), hi.max(by));
                }
            }
        }
        if lo > hi {
            return false;
        }
        // Whole rows of pixels, and the rows of cells they fall in.
        let (r0, r1) = (lo as usize, hi as usize + 1);
        let q = &self.gpu.queue;
        q.write_buffer(&g.solid_pxb, 4 * (r0 * g.w) as u64, bytemuck::cast_slice(&g.px[r0 * g.w..r1 * g.w]));
        let nx = g.w / 2;
        let (j0, j1) = (r0 / 2, r1.div_ceil(2).min(ph as usize / 2));
        let cells: Vec<u32> = (j0..j1).flat_map(|j| (0..nx).map(move |i| (i, j))).map(|(i, j)| cell(&g.px, g.w, i, j)).collect();
        q.write_buffer(&g.solid, 4 * (j0 * nx) as u64, bytemuck::cast_slice(&cells));
        true
    }
}
