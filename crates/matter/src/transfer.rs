//! The APIC transfers between particles and the faces of the grid (Jiang et al. 2015), quadratic B-spline weights.
//! Each stencil row is a slice of three faces, so a row costs one bounds check.

use crate::grid::{Mac, weights};
use jp_base::dmath::sqrt;
use jp_base::par::{self, Shared};
use jp_world::Particles;

/// Particles per parallel job (ADR 0021).
pub const PARTICLES: usize = 2048;

/// Cell rows per scatter band; at least 3 keeps bands two apart disjoint.
const SCATTER_ROWS: usize = 8;

/// Adds one particle's mass, volume and affine momentum to the 3 x 3 faces around (fx, fy) on a face array `w` wide.
#[allow(clippy::too_many_arguments)]
fn scatter(mass: &Shared<f32>, vol: &Shared<f32>, mom: &Shared<f32>, w: usize, fx: f32, fy: f32, h: f32, m: f32, v: f32, c: (f32, f32), pvol: f32) {
    let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
    for b in 0..3 {
        let f = (by + b) as usize * w + bx as usize;
        let dy = ((by + b) as f32 - fy) * h;
        // SAFETY: the caller's bands write disjoint face rows.
        let (rm, rv, rp) = unsafe { (mass.slice(f, f + 3), vol.slice(f, f + 3), mom.slice(f, f + 3)) };
        for a in 0..3 {
            let wt = wx[a] * wy[b as usize];
            let dx = ((bx + a as i32) as f32 - fx) * h;
            rm[a] += wt * m;
            rv[a] += wt * pvol;
            rp[a] += wt * m * (v + c.0 * dx + c.1 * dy);
        }
    }
}

/// The velocity at (fx, fy) and its affine terms, weighted sums of the 3 x 3 faces around it; with `old`, also the
/// velocity of `old` there, on the same weights (FLIP's grid change).
fn gather(field: &[f32], old: Option<&[f32]>, w: usize, fx: f32, fy: f32, h: f32) -> (f32, f32, f32, f32) {
    let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
    let (mut vel, mut cx, mut cy, mut was) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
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
        if let Some(old) = old {
            for (a, &o) in old[f..f + 3].iter().enumerate() {
                was += wx[a] * wy[b as usize] * o;
            }
        }
    }
    (vel, cx, cy, was)
}

/// The scattered field's gradient at (fx, fy), unscaled as `gather`'s affine sums, over the faces a particle reached
/// (ADR 0077, viscosity_mu.wgsl's `rate_sums`): a face no particle reached stands at the weighted mean of those that
/// were, so the free surface adds no shear. The weights times their offsets sum to zero, so that is the reached faces'
/// sums less the mean times their weights' offsets.
fn rate_sums(field: &[f32], valid: &[bool], w: usize, fx: f32, fy: f32, h: f32) -> (f32, f32) {
    let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
    let (mut sw, mut sv, mut ox, mut oy, mut dx, mut dy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for b in 0..3 {
        let f = (by + b) as usize * w + bx as usize;
        let ry = ((by + b) as f32 - fy) * h;
        for a in 0..3 {
            if !valid[f + a] {
                continue;
            }
            let wt = wx[a] * wy[b as usize];
            let val = field[f + a];
            let rx = ((bx + a as i32) as f32 - fx) * h;
            sw += wt;
            sv += wt * val;
            ox += wt * val * rx;
            oy += wt * val * ry;
            dx += wt * rx;
            dy += wt * ry;
        }
    }
    if sw > 0.0 {
        let mean = sv / sw;
        (ox - mean * dx, oy - mean * dy)
    } else {
        (0.0, 0.0)
    }
}

impl Mac {
    /// `shift` is empty, or per particle an addition to (cux, cuy, cvx, cvy) that carries a stress (elastoplastic).
    ///
    /// ADR 0021: particles are binned by cell row into bands of `SCATTER_ROWS`. A particle in cell row r writes u
    /// rows r - 1 to r + 1 and v rows r - 1 to r + 2, so bands two apart write disjoint faces: the even bands scatter
    /// in parallel, then the odd ones, each band's particles in index order. A face's sum has that order whatever
    /// the thread count.
    /// `ratio` is per particle its volume over a loose pixel's (ADR 0096, `compact::ratios`).
    pub fn particle_to_grid(&mut self, p: &Particles, shift: &[[f32; 4]], ratio: &[f32]) {
        let vol = self.s * self.s * self.s;
        let h = self.h;
        let (uw, vw) = (self.nx + 1, self.nx);
        let nb = self.ny.div_ceil(SCATTER_ROWS).max(1);
        let band_of = |k: usize| {
            let (_, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            ((gy.max(0.0) as usize) / SCATTER_ROWS).min(nb - 1)
        };
        // A stable counting sort of particle indices by band.
        let mut start = vec![0usize; nb + 1];
        let bands: Vec<u32> = (0..p.len()).map(|k| band_of(k) as u32).collect();
        for &b in &bands {
            start[b as usize + 1] += 1;
        }
        for b in 0..nb {
            start[b + 1] += start[b];
        }
        let mut order = vec![0u32; p.len()];
        let mut fill = start.clone();
        for (k, &b) in bands.iter().enumerate() {
            order[fill[b as usize]] = k as u32;
            fill[b as usize] += 1;
        }
        let (um, uvol, u) = (Shared::new(&mut self.um), Shared::new(&mut self.uvol), Shared::new(&mut self.u));
        let (vm, vvol, v) = (Shared::new(&mut self.vm), Shared::new(&mut self.vvol), Shared::new(&mut self.v));
        // `grid_coords`, without borrowing the grid.
        let (ox, oy, s) = (self.ox_px as f32, self.oy_px as f32, self.s);
        let coords = |x_m: f32, y_m: f32| ((x_m - ox * s) / h, (y_m - oy * s) / h);
        // A job is one band of one component: u and v are separate arrays, so they scatter side by side.
        for parity in 0..2 {
            par::for_each(2 * nb.div_ceil(2), |job| {
                let b = 2 * (job / 2) + parity;
                if b >= nb {
                    return;
                }
                for &k in &order[start[b]..start[b + 1]] {
                    let k = k as usize;
                    let (gx, gy) = coords(p.x_m[k], p.y_m[k]);
                    let m = p.mass_kg[k];
                    let vol = vol * ratio.get(k).copied().unwrap_or(1.0);
                    let d = shift.get(k).copied().unwrap_or([0.0; 4]);
                    // u: offset (0, 1/2); v: offset (1/2, 0)
                    if job % 2 == 0 {
                        let cu = if shift.is_empty() { (p.cux[k], p.cuy[k]) } else { (p.cux[k] + d[0], p.cuy[k] + d[1]) };
                        scatter(&um, &uvol, &u, uw, gx, gy - 0.5, h, m, p.vx_m_s[k], cu, vol);
                    } else {
                        let cv = if shift.is_empty() { (p.cvx[k], p.cvy[k]) } else { (p.cvx[k] + d[2], p.cvy[k] + d[3]) };
                        scatter(&vm, &vvol, &v, vw, gx - 0.5, gy, h, m, p.vy_m_s[k], cv, vol);
                    }
                }
            });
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
    /// The strain rate's second invariant at (x, y) m, 1/s, sqrt(2 ux^2 + 2 vy^2 + (uy + vx)^2), from the faces as
    /// scattered this substep (ADR 0077): what a shear-thickening liquid's viscosity follows. Call between the scatter
    /// and any force.
    pub fn scattered_rate(&self, x_m: f32, y_m: f32) -> f32 {
        let (gx, gy) = self.grid_coords(x_m, y_m);
        let (h, k4) = (self.h, 4.0 / (self.h * self.h));
        let (ux, uy) = rate_sums(&self.u, &self.uvalid, self.nx + 1, gx, gy - 0.5, h);
        let (vx, vy) = rate_sums(&self.v, &self.vvalid, self.nx, gx - 0.5, gy, h);
        let (ux, uy, vx, vy) = (k4 * ux, k4 * uy, k4 * vx, k4 * vy);
        let sh = uy + vx;
        sqrt(2.0 * ux * ux + 2.0 * vy * vy + sh * sh)
    }

    pub fn grid_to_particle(&self, p: &mut Particles, old: (&[f32], &[f32]), flip: &[f32]) {
        let h = self.h;
        let k4 = 4.0 / (h * h);
        let (x, y, material) = (&p.x_m, &p.y_m, &p.material);
        let (vx, vy) = (Shared::new(&mut p.vx_m_s), Shared::new(&mut p.vy_m_s));
        let (cux, cuy, cvx, cvy) = (Shared::new(&mut p.cux), Shared::new(&mut p.cuy), Shared::new(&mut p.cvx), Shared::new(&mut p.cvy));
        let n = x.len();
        par::for_each(par::jobs(n, PARTICLES), |job| {
            for k in job * PARTICLES..((job + 1) * PARTICLES).min(n) {
                let (gx, gy) = self.grid_coords(x[k], y[k]);
                let a = flip.get(material[k] as usize).copied().unwrap_or(0.0);
                let blend = |new: f32, was: f32, mine: f32| if a > 0.0 { a * (mine + new - was) + (1.0 - a) * new } else { new };
                // SAFETY: particle k belongs to this job alone.
                let (vx, vy, cux, cuy, cvx, cvy) = unsafe { (vx.at(k), vy.at(k), cux.at(k), cuy.at(k), cvx.at(k), cvy.at(k)) };
                let (vel, cx, cy, was) = gather(&self.u, (a > 0.0).then_some(old.0), self.nx + 1, gx, gy - 0.5, h);
                *vx = blend(vel, was, *vx);
                *cux = k4 * cx;
                *cuy = k4 * cy;
                let (vel, cx, cy, was) = gather(&self.v, (a > 0.0).then_some(old.1), self.nx, gx - 0.5, gy, h);
                *vy = blend(vel, was, *vy);
                *cvx = k4 * cx;
                *cvy = k4 * cy;
            }
        });
    }
}
