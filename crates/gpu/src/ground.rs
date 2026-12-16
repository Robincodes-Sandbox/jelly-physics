//! The terrain on the GPU, editable: solid pixels over the box (the particles' stops in `g2p.wgsl`) and the cells they
//! make (the grid's solid boundary in `grid.wgsl`). Each holds 1 for fixed ground and a body's slot plus 2 where a
//! body stands this tick (ADR 0041), so every kernel that asks only whether a pixel is solid reads both. An edit
//! changes the host copies and uploads what it touched. Particles caught inside new ground leave with the next
//! tick's leavers (`pour.wgsl`); inside a body they are pushed out (`bodies.wgsl`).

use crate::GpuMatter;

pub(crate) struct Ground {
    /// Over the box, rows from the bottom: 1 where the pixel is fixed ground.
    pub px: Vec<u32>,
    /// An immovable pinned mask is 1, other bodies use their slot plus 2, else 0.
    pub body: Vec<u32>,
    /// Owner of a half-depth section. The second plane of solid holds its cell map.
    pub close: Vec<u32>,
    /// The same pixels: the mass of the body standing there, kg, else 0 (`body_load`, ADR 0119).
    pub kg: Vec<f32>,
    pub w: usize,
    pub solid: wgpu::Buffer,
    pub solid_pxb: wgpu::Buffer,
    /// Where each body cell's mass per area goes, kg/m2 (friction.wgsl `load_at`): the friction rows, the byte offset
    /// and one over a cell's area in the slice, h s; none with `body_load` off.
    pub load: Option<(wgpu::Buffer, u64, f32)>,
}

/// A cell is solid when at least two of its four pixels are.
pub(crate) fn cell(px: &[u32], w: usize, i: usize, j: usize) -> u32 {
    let n = px[2 * j * w + 2 * i] + px[2 * j * w + 2 * i + 1] + px[(2 * j + 1) * w + 2 * i] + px[(2 * j + 1) * w + 2 * i + 1];
    u32::from(n >= 2)
}

impl Ground {
    pub fn rows(&self) -> usize {
        self.px.len() / self.w.max(1)
    }

    /// Ground, else the body there, else 0.
    pub(crate) fn at(&self, k: usize) -> u32 {
        if self.px[k] != 0 { 1 } else { self.body[k] }
    }

    /// Ground where the fixed pixels make a cell, else a body's where two of the four pixels are bodies', else 0.
    pub(crate) fn cell_at(&self, i: usize, j: usize) -> u32 {
        if cell(&self.px, self.w, i, j) != 0 {
            return 1;
        }
        let k = [2 * j * self.w + 2 * i, 2 * j * self.w + 2 * i + 1, (2 * j + 1) * self.w + 2 * i, (2 * j + 1) * self.w + 2 * i + 1];
        let b = k.map(|k| self.body[k]);
        if b.contains(&1) && k.into_iter().filter(|&i| self.at(i) == 1).count() >= 2 {
            return 1;
        }
        if b.iter().filter(|v| **v != 0).count() >= 2 { b.into_iter().max().unwrap_or(0) } else { 0 }
    }

    /// The mass of the body pixels in cell (i, j), kg: all of them, so that a body's whole mass reaches the columns
    /// whichever cells its edge pixels fall in.
    fn body_mass(&self, i: usize, j: usize) -> f32 {
        let k = [2 * j * self.w + 2 * i, 2 * j * self.w + 2 * i + 1, (2 * j + 1) * self.w + 2 * i, (2 * j + 1) * self.w + 2 * i + 1];
        k.iter().map(|&k| if self.px[k] == 0 { self.kg[k] } else { 0.0 }).sum()
    }

    /// Uploads box pixel rows r0..r1 by columns c0..c1, and the cells they fall in.
    pub fn upload(&self, q: &wgpu::Queue, r0: usize, r1: usize, c0: usize, c1: usize) {
        let (r1, c1) = (r1.min(self.rows()), c1.min(self.w));
        if r0 >= r1 || c0 >= c1 {
            return;
        }
        let (nx, ny) = (self.w / 2, self.rows() / 2);
        let (i0, i1) = (c0 / 2, c1.div_ceil(2).min(nx));
        let full = c0 == 0 && c1 == self.w;
        let stride = if full { 64 } else { 1 };
        for y in (r0..r1).step_by(stride) {
            let start = y * self.w + c0;
            let end = ((y + stride).min(r1) - 1) * self.w + c1;
            let words: Vec<u32> = (start..end).map(|i| self.at(i)).collect();
            q.write_buffer(&self.solid_pxb, 4 * start as u64, bytemuck::cast_slice(&words));
        }
        let end = r1.div_ceil(2).min(ny);
        for j in (r0 / 2..end).step_by(stride) {
            let rows = j..(j + stride).min(end);
            let offset = 4 * (j * nx + i0) as u64;
            let cells = rows.flat_map(|y| (i0..i1).map(move |x| (x, y)));
            let words: Vec<u32> = cells.clone().map(|(x, y)| self.cell_at(x, y)).collect();
            q.write_buffer(&self.solid, offset, bytemuck::cast_slice(&words));
            let close: Vec<u32> = cells.clone().zip(words).map(|((x, y), stop)| {
                if stop != 0 { return 0; }
                let i = 2 * (y * self.w + x);
                let owners = [i, i+1, i+self.w, i+self.w+1].map(|p| self.close[p]);
                if owners.iter().filter(|&&v| v != 0).count() >= 2 { owners.into_iter().max().unwrap_or(0) } else { 0 }
            }).collect();
            q.write_buffer(&self.solid, 4 * (nx * ny) as u64 + offset, bytemuck::cast_slice(&close));
            if let Some((buf, at, per_area)) = &self.load {
                let mass: Vec<f32> = cells.map(|(x, y)| self.body_mass(x, y) * per_area).collect();
                q.write_buffer(buf, at + offset, bytemuck::cast_slice(&mass));
            }
        }
    }
}

impl GpuMatter {
    /// Uploads one row of apparent root cohesion in Pa on the world's two-pixel matter grid.
    pub fn root_cohesion_row(&self, x_px: i32, y_px: i32, values: &[f32]) {
        let (nx, ny) = self.cells;
        let i = (i64::from(x_px) - i64::from(self.origin_px.0)).div_euclid(2);
        let j = (i64::from(y_px) - i64::from(self.origin_px.1)).div_euclid(2);
        if j < 0 || j >= i64::from(ny) {
            return;
        }
        let start = (-i).max(0) as usize;
        let end = values.len().min((i64::from(nx) - i).max(0) as usize);
        if start >= end {
            return;
        }
        let buffer = &self.friction_kept.fr;
        let base = buffer.size() / 4 - u64::from(nx) * u64::from(ny);
        let offset = base + (j * i64::from(nx) + i + start as i64) as u64;
        self.gpu.queue.write_buffer(buffer, 4 * offset, bytemuck::cast_slice(&values[start..end]));
    }

    /// Sets the world pixels `w` by `h` from (x0, y0), y up, solid where `solid` says, clipped to the box. Returns
    /// whether any pixel changed.
    pub fn set_ground(&mut self, x0: i32, y0: i32, w: usize, h: usize, solid: &[bool]) -> bool {
        let g = &mut self.ground;
        let (pw, ph) = (g.w as i32, g.rows() as i32);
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
        // Whole rows, rounded out to whole cells.
        let r0 = lo as usize / 2 * 2;
        g.upload(&self.gpu.queue, r0, (hi as usize + 2) / 2 * 2, 0, g.w);
        true
    }
}
