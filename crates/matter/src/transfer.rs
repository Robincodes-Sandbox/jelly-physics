//! The APIC transfers between particles and the faces of the grid (Jiang et al. 2015), quadratic B-spline weights.
//! Each stencil row is a slice of three faces, so a row costs one bounds check.

use crate::grid::{weights, Mac};
use jp_world::Particles;

/// Adds one particle's mass, volume and affine momentum to the 3 x 3 faces around (fx, fy) on a face array `w` wide.
#[allow(clippy::too_many_arguments)]
fn scatter(mass: &mut [f32], vol: &mut [f32], mom: &mut [f32], w: usize, fx: f32, fy: f32, h: f32, m: f32, v: f32, c: (f32, f32), pvol: f32) {
    let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
    for b in 0..3 {
        let f = (by + b) as usize * w + bx as usize;
        let dy = ((by + b) as f32 - fy) * h;
        let (rm, rv, rp) = (&mut mass[f..f + 3], &mut vol[f..f + 3], &mut mom[f..f + 3]);
        for a in 0..3 {
            let wt = wx[a] * wy[b as usize];
            let dx = ((bx + a as i32) as f32 - fx) * h;
            rm[a] += wt * m;
            rv[a] += wt * pvol;
            rp[a] += wt * m * (v + c.0 * dx + c.1 * dy);
        }
    }
}

/// The velocity at (fx, fy) and its affine terms, weighted sums of the 3 x 3 faces around it.
fn gather(field: &[f32], w: usize, fx: f32, fy: f32, h: f32) -> (f32, f32, f32) {
    let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
    let (mut vel, mut cx, mut cy) = (0.0f32, 0.0f32, 0.0f32);
    for b in 0..3 {
        let f = (by + b) as usize * w + bx as usize;
        let dy = (by + b) as f32 - fy;
        let row = &field[f..f + 3];
        for a in 0..3 {
            let wt = wx[a] * wy[b as usize];
            let val = row[a];
            vel += wt * val;
            cx += wt * val * ((bx + a as i32) as f32 - fx) * h;
            cy += wt * val * dy * h;
        }
    }
    (vel, cx, cy)
}

impl Mac {
    /// `shift` is empty, or per particle an addition to (cux, cuy, cvx, cvy) that carries a stress (elastoplastic).
    pub fn particle_to_grid(&mut self, p: &Particles, shift: &[[f32; 4]]) {
        let vol = self.s * self.s * self.s;
        let h = self.h;
        let (uw, vw) = (self.nx + 1, self.nx);
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let m = p.mass_kg[k];
            let (mut cu, mut cv) = ((p.cux[k], p.cuy[k]), (p.cvx[k], p.cvy[k]));
            if let Some(d) = shift.get(k) {
                (cu, cv) = ((cu.0 + d[0], cu.1 + d[1]), (cv.0 + d[2], cv.1 + d[3]));
            }
            // u: offset (0, 1/2); v: offset (1/2, 0)
            scatter(&mut self.um, &mut self.uvol, &mut self.u, uw, gx, gy - 0.5, h, m, p.vx_m_s[k], cu, vol);
            scatter(&mut self.vm, &mut self.vvol, &mut self.v, vw, gx - 0.5, gy, h, m, p.vy_m_s[k], cv, vol);
        }
        for f in 0..self.u.len() {
            self.uvalid[f] = self.um[f] > 0.0;
            self.u[f] = if self.uvalid[f] { self.u[f] / self.um[f] } else { 0.0 };
        }
        for f in 0..self.v.len() {
            self.vvalid[f] = self.vm[f] > 0.0;
            self.v[f] = if self.vvalid[f] { self.v[f] / self.vm[f] } else { 0.0 };
        }
    }

    /// APIC, blended per material with FLIP: `flip[id]` of the particle's own velocity is kept and moved by the
    /// grid's change since `old` (the faces before this substep's forces), the rest taken from the grid. The affine
    /// terms stay APIC's.
    pub fn grid_to_particle(&self, p: &mut Particles, old: (&[f32], &[f32]), flip: &[f32]) {
        let h = self.h;
        let k4 = 4.0 / (h * h);
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let a = flip.get(p.material[k] as usize).copied().unwrap_or(0.0);
            let blend = |new: f32, field: &[f32], w: usize, fx: f32, fy: f32, mine: f32| {
                if a > 0.0 { a * (mine + new - gather(field, w, fx, fy, h).0) + (1.0 - a) * new } else { new }
            };
            let (vel, cx, cy) = gather(&self.u, self.nx + 1, gx, gy - 0.5, h);
            p.vx_m_s[k] = blend(vel, old.0, self.nx + 1, gx, gy - 0.5, p.vx_m_s[k]);
            p.cux[k] = k4 * cx;
            p.cuy[k] = k4 * cy;
            let (vel, cx, cy) = gather(&self.v, self.nx, gx - 0.5, gy, h);
            p.vy_m_s[k] = blend(vel, old.1, self.nx, gx - 0.5, gy, p.vy_m_s[k]);
            p.cvx[k] = k4 * cx;
            p.cvy[k] = k4 * cy;
        }
    }
}
