//! The staggered grid over the awake particles, the quadratic B-spline kernel and the APIC transfers.
//!
//! Grid cell (i, j) covers pixels (ox + 2i .. ox + 2i + 1, oy + 2j .. oy + 2j + 1). u lives on vertical faces at
//! (i, j + 1/2), v on horizontal faces at (i + 1/2, j), in grid units.

use jp_base::dmath::{floor, floor_i32, sin, sqrt, DEG};
use jp_materials::{Family, MaterialId, Table};
use jp_world::{Particles, World};

pub const AIR: u8 = 0;
pub const MATTER: u8 = 1;
pub const SOLID: u8 = 2;

/// Cells of empty margin around the particles' bounding box; covers the stencil plus one substep of travel.
const MARGIN: i32 = 4;

#[derive(Default)]
pub struct Mac {
    pub nx: usize,
    pub ny: usize,
    pub ox_px: i32,
    pub oy_px: i32,
    pub s: f32,
    pub h: f32,
    pub u: Vec<f32>,
    pub um: Vec<f32>,
    pub uvol: Vec<f32>,
    pub uvalid: Vec<bool>,
    pub v: Vec<f32>,
    /// Position correction on the faces, as a velocity applied to positions only.
    pub du: Vec<f32>,
    pub dv: Vec<f32>,
    pub vm: Vec<f32>,
    pub vvol: Vec<f32>,
    pub vvalid: Vec<bool>,
    pub cell: Vec<u8>,
    pub occupancy: Vec<f32>,
    pub rho: Vec<f32>,
    pub granular: Vec<bool>,
    pub sin_phi: Vec<f32>,
    pub cohesion_pa: Vec<f32>,
    pub p: Vec<f32>,
    pub solid_px: Vec<bool>,
    cmass: Vec<f32>,
    cvol: Vec<f32>,
    gmass: Vec<f32>,
}

#[inline]
pub fn weights(f: f32) -> (i32, [f32; 3]) {
    let base = floor(f - 0.5);
    let d = f - base;
    let a = 1.5 - d;
    let b = d - 1.0;
    let c = d - 0.5;
    (base as i32, [0.5 * a * a, 0.75 - b * b, 0.5 * c * c])
}

fn resize<T: Clone>(v: &mut Vec<T>, n: usize, x: T) {
    v.clear();
    v.resize(n, x);
}

impl Mac {
    #[inline]
    pub fn ui(&self, i: usize, j: usize) -> usize {
        j * (self.nx + 1) + i
    }
    #[inline]
    pub fn vi(&self, i: usize, j: usize) -> usize {
        j * self.nx + i
    }
    #[inline]
    pub fn ci(&self, i: usize, j: usize) -> usize {
        j * self.nx + i
    }
    /// Cell type with everything outside the grid counted as air.
    #[inline]
    pub fn kind(&self, i: isize, j: isize) -> u8 {
        if i < 0 || j < 0 || i >= self.nx as isize || j >= self.ny as isize {
            return AIR;
        }
        self.cell[j as usize * self.nx + i as usize]
    }

    pub fn fit(&mut self, p: &Particles, s: f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for k in 0..p.len() {
            let px = floor_i32(p.x_m[k] / s);
            let py = floor_i32(p.y_m[k] / s);
            x0 = x0.min(px);
            y0 = y0.min(py);
            x1 = x1.max(px);
            y1 = y1.max(py);
        }
        self.s = s;
        self.h = 2.0 * s;
        self.ox_px = x0.div_euclid(2) * 2 - 2 * MARGIN;
        self.oy_px = y0.div_euclid(2) * 2 - 2 * MARGIN;
        self.nx = ((x1 - self.ox_px) / 2 + 1 + MARGIN) as usize;
        self.ny = ((y1 - self.oy_px) / 2 + 1 + MARGIN) as usize;
        let (nu, nv, nc) = ((self.nx + 1) * self.ny, self.nx * (self.ny + 1), self.nx * self.ny);
        for v in [&mut self.u, &mut self.um, &mut self.uvol, &mut self.du] {
            resize(v, nu, 0.0);
        }
        for v in [&mut self.v, &mut self.vm, &mut self.vvol, &mut self.dv] {
            resize(v, nv, 0.0);
        }
        resize(&mut self.uvalid, nu, false);
        resize(&mut self.vvalid, nv, false);
        resize(&mut self.cell, nc, AIR);
        for v in [&mut self.occupancy, &mut self.rho, &mut self.sin_phi, &mut self.cohesion_pa, &mut self.p] {
            resize(v, nc, 0.0);
        }
        for v in [&mut self.cmass, &mut self.cvol, &mut self.gmass] {
            resize(v, nc, 0.0);
        }
        resize(&mut self.granular, nc, false);
        resize(&mut self.solid_px, nc * 4, false);
    }

    /// Particle coordinates in grid units.
    #[inline]
    pub fn grid_coords(&self, x_m: f32, y_m: f32) -> (f32, f32) {
        ((x_m - self.ox_px as f32 * self.s) / self.h, (y_m - self.oy_px as f32 * self.s) / self.h)
    }

    pub fn particle_to_grid(&mut self, p: &Particles) {
        let vol = self.s * self.s * self.s;
        let h = self.h;
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let m = p.mass_kg[k];
            // u: offset (0, 1/2)
            let (fx, fy) = (gx, gy - 0.5);
            let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
            for b in 0..3 {
                for a in 0..3 {
                    let (i, j) = ((bx + a) as usize, (by + b) as usize);
                    let w = wx[a as usize] * wy[b as usize];
                    let dx = ((bx + a) as f32 - fx) * h;
                    let dy = ((by + b) as f32 - fy) * h;
                    let f = self.ui(i, j);
                    self.um[f] += w * m;
                    self.uvol[f] += w * vol;
                    self.u[f] += w * m * (p.vx_m_s[k] + p.cux[k] * dx + p.cuy[k] * dy);
                }
            }
            // v: offset (1/2, 0)
            let (fx, fy) = (gx - 0.5, gy);
            let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
            for b in 0..3 {
                for a in 0..3 {
                    let (i, j) = ((bx + a) as usize, (by + b) as usize);
                    let w = wx[a as usize] * wy[b as usize];
                    let dx = ((bx + a) as f32 - fx) * h;
                    let dy = ((by + b) as f32 - fy) * h;
                    let f = self.vi(i, j);
                    self.vm[f] += w * m;
                    self.vvol[f] += w * vol;
                    self.v[f] += w * m * (p.vy_m_s[k] + p.cvx[k] * dx + p.cvy[k] * dy);
                }
            }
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

    /// Solid pixels from fixed terrain; cells from solids and particle volume; per-cell density and grain constants.
    pub fn classify(&mut self, world: &World, table: &Table, params: &crate::MatterParams) {
        let w = 2 * self.nx;
        for py in 0..2 * self.ny {
            for px in 0..w {
                let m = world.material_at(self.ox_px + px as i32, self.oy_px + py as i32);
                self.solid_px[py * w + px] = m != MaterialId::EMPTY && table.family(m) == Some(Family::Fixed);
            }
        }
        let p = &world.particles;
        let vol = self.s * self.s * self.s;
        let mut last: (u16, f32, f32, bool) = (u16::MAX, 0.0, 0.0, false);
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let c = self.ci(floor_i32(gx) as usize, floor_i32(gy) as usize);
            if p.material[k] != last.0 {
                let mat = table.get(MaterialId(p.material[k]));
                let gran = mat.map(|m| m.family == Family::Granular).unwrap_or(false);
                let phi = mat.map(|m| m.friction_angle_deg).unwrap_or(0.0);
                let coh = mat.map(|m| m.cohesion_pa).unwrap_or(0.0);
                last = (p.material[k], sin(phi * DEG), coh, gran);
            }
            self.cmass[c] += p.mass_kg[k];
            self.cvol[c] += vol;
            if last.3 {
                self.gmass[c] += p.mass_kg[k];
                self.sin_phi[c] += p.mass_kg[k] * last.1;
                self.cohesion_pa[c] += p.mass_kg[k] * last.2;
            }
        }
        let cell_vol = self.h * self.h * self.s;
        let fill = params.settings.matter_cell_fill;
        for j in 0..self.ny {
            for i in 0..self.nx {
                let c = self.ci(i, j);
                let solid = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .filter(|(a, b)| self.solid_px[(2 * j + b) * w + 2 * i + a])
                    .count();
                self.occupancy[c] = self.cvol[c] / cell_vol;
                self.rho[c] = if self.cvol[c] > 0.0 { self.cmass[c] / self.cvol[c] } else { 0.0 };
                if self.gmass[c] > 0.0 {
                    self.sin_phi[c] /= self.gmass[c];
                    self.cohesion_pa[c] /= self.gmass[c];
                }
                self.granular[c] = self.gmass[c] * 2.0 > self.cmass[c];
                self.cell[c] = if solid >= 2 {
                    SOLID
                } else if self.occupancy[c] >= fill {
                    MATTER
                } else {
                    AIR
                };
            }
        }
    }

    pub fn apply_gravity(&mut self, dt: f32, g: f32) {
        for f in 0..self.v.len() {
            if self.vvalid[f] {
                self.v[f] -= g * dt;
            }
        }
    }

    /// Faces on a solid boundary take the solid's normal velocity (fixed terrain: zero). Faces inside a solid are
    /// left for extrapolation, so particles beside a wall read their own tangential velocity there: free slip.
    pub fn enforce_solids(&mut self) {
        for j in 0..self.ny {
            for i in 0..=self.nx {
                let (a, b) = (self.kind(i as isize - 1, j as isize) == SOLID, self.kind(i as isize, j as isize) == SOLID);
                if a || b {
                    let f = self.ui(i, j);
                    self.u[f] = 0.0;
                    self.uvalid[f] = a != b;
                }
            }
        }
        for j in 0..=self.ny {
            for i in 0..self.nx {
                let (a, b) = (self.kind(i as isize, j as isize - 1) == SOLID, self.kind(i as isize, j as isize) == SOLID);
                if a || b {
                    let f = self.vi(i, j);
                    self.v[f] = 0.0;
                    self.vvalid[f] = a != b;
                }
            }
        }
    }

    /// Fill faces with no particle weight from valid neighbours, so particles near a surface read sensible
    /// velocities.
    pub fn extrapolate(&mut self, layers: usize) {
        let (nx, ny) = (self.nx, self.ny);
        for _ in 0..layers {
            extrapolate_layer(&mut self.u, &mut self.uvalid, nx + 1, ny);
            extrapolate_layer(&mut self.v, &mut self.vvalid, nx, ny + 1);
        }
    }

    pub fn grid_to_particle(&self, p: &mut Particles) {
        let h = self.h;
        let k4 = 4.0 / (h * h);
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let (fx, fy) = (gx, gy - 0.5);
            let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
            let (mut vel, mut cx, mut cy) = (0.0f32, 0.0f32, 0.0f32);
            for b in 0..3 {
                for a in 0..3 {
                    let w = wx[a as usize] * wy[b as usize];
                    let val = self.u[self.ui((bx + a) as usize, (by + b) as usize)];
                    vel += w * val;
                    cx += w * val * ((bx + a) as f32 - fx) * h;
                    cy += w * val * ((by + b) as f32 - fy) * h;
                }
            }
            p.vx_m_s[k] = vel;
            p.cux[k] = k4 * cx;
            p.cuy[k] = k4 * cy;
            let (fx, fy) = (gx - 0.5, gy);
            let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
            let (mut vel, mut cx, mut cy) = (0.0f32, 0.0f32, 0.0f32);
            for b in 0..3 {
                for a in 0..3 {
                    let w = wx[a as usize] * wy[b as usize];
                    let val = self.v[self.vi((bx + a) as usize, (by + b) as usize)];
                    vel += w * val;
                    cx += w * val * ((bx + a) as f32 - fx) * h;
                    cy += w * val * ((by + b) as f32 - fy) * h;
                }
            }
            p.vy_m_s[k] = vel;
            p.cvx[k] = k4 * cx;
            p.cvy[k] = k4 * cy;
        }
    }
}

fn extrapolate_layer(val: &mut [f32], valid: &mut [bool], w: usize, h: usize) {
    let was: Vec<bool> = valid.to_vec();
    for j in 0..h {
        for i in 0..w {
            let f = j * w + i;
            if was[f] {
                continue;
            }
            let (mut sum, mut n) = (0.0f32, 0u32);
            for (di, dj) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (i as isize + di, j as isize + dj);
                if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h && was[b as usize * w + a as usize] {
                    sum += val[b as usize * w + a as usize];
                    n += 1;
                }
            }
            if n > 0 {
                val[f] = sum / n as f32;
                valid[f] = true;
            }
        }
    }
}

impl Mac {
    fn solid_at(&self, x_m: f32, y_m: f32) -> bool {
        let px = floor_i32(x_m / self.s) - self.ox_px;
        let py = floor_i32(y_m / self.s) - self.oy_px;
        let w = 2 * self.nx as i32;
        px >= 0 && py >= 0 && px < w && py < 2 * self.ny as i32 && self.solid_px[(py * w + px) as usize]
    }

    /// A face field at a particle, with the transfer kernel.
    fn sample(&self, field: &[f32], w: usize, fx: f32, fy: f32) -> f32 {
        let ((bx, wx), (by, wy)) = (weights(fx), weights(fy));
        let mut out = 0.0f32;
        for b in 0..3 {
            for a in 0..3 {
                out += wx[a as usize] * wy[b as usize] * field[(by + b) as usize * w + (bx + a) as usize];
            }
        }
        out
    }

    /// Moves particles by their velocity plus the position correction, and keeps them out of solid pixels by
    /// cancelling the blocked component. The cancelled normal speed buys Coulomb friction on the other component,
    /// with `mu` per material id.
    pub fn advect(&self, p: &mut Particles, mu: &[f32], dt: f32) {
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let cx = self.sample(&self.du, self.nx + 1, gx, gy - 0.5);
            let cy = self.sample(&self.dv, self.nx, gx - 0.5, gy);
            // The correction is a relaxation: capped at a quarter cell per substep so it never outruns the CFL.
            let cap = 0.25 * self.h / dt;
            let c2 = cx * cx + cy * cy;
            let k_cap = if c2 > cap * cap { cap / sqrt(c2) } else { 1.0 };
            let (dx, dy) = (dt * (p.vx_m_s[k] + k_cap * cx), dt * (p.vy_m_s[k] + k_cap * cy));
            // Swept in steps of at most half a pixel, so nothing passes through a wall however fast it moves.
            let steps = (2.0 * dx.abs().max(dy.abs()) / self.s) as u32 + 1;
            let (sx, sy) = (dx / steps as f32, dy / steps as f32);
            let m = mu.get(p.material[k] as usize).copied().unwrap_or(0.0);
            let rub = |t: f32, n: f32| {
                let by = m * n.abs();
                if t > by { t - by } else if t < -by { t + by } else { 0.0 }
            };
            for _ in 0..steps {
                let (x0, y0) = (p.x_m[k], p.y_m[k]);
                let (x1, y1) = (x0 + sx, y0 + sy);
                if !self.solid_at(x1, y1) {
                    (p.x_m[k], p.y_m[k]) = (x1, y1);
                } else if !self.solid_at(x0, y1) {
                    p.y_m[k] = y1;
                    p.vy_m_s[k] = rub(p.vy_m_s[k], p.vx_m_s[k]);
                    p.vx_m_s[k] = 0.0;
                    break;
                } else if !self.solid_at(x1, y0) {
                    p.x_m[k] = x1;
                    p.vx_m_s[k] = rub(p.vx_m_s[k], p.vy_m_s[k]);
                    p.vy_m_s[k] = 0.0;
                    break;
                } else {
                    p.vx_m_s[k] = 0.0;
                    p.vy_m_s[k] = 0.0;
                    break;
                }
            }
        }
    }
}
