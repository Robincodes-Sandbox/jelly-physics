//! The staggered grid over the awake particles and the quadratic B-spline kernel; the transfers are in `transfer`.
//!
//! Grid cell (i, j) covers pixels (ox + 2i .. ox + 2i + 1, oy + 2j .. oy + 2j + 1). u lives on vertical faces at
//! (i, j + 1/2), v on horizontal faces at (i + 1/2, j), in grid units.

use jp_base::dmath::{DEG, floor, floor_i32, sin, sqrt};
use jp_base::par::{self, Shared};
use jp_materials::{Family, MaterialId, Table};
use jp_world::{CHUNK_SIZE, Particles, World};

pub const AIR: u8 = 0;
pub const MATTER: u8 = 1;
pub const SOLID: u8 = 2;

/// Cells of empty margin around the particles' bounding box; covers the stencil plus one substep of travel.
const MARGIN: i32 = 4;

/// Cells around every particle's cell that the grid passes visit (ADR 0022). A particle reads and writes faces within
/// one cell of its own; outside the region a pass can differ from the whole box by one cell a local pass and three
/// for the extrapolation, so six keeps every face a particle touches exactly as the whole box computes it.
const REACH: usize = 6;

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
    /// The density a cell weighs at in the column's weight (ADR 0102): `rho`, but a cell with compacted grains in it
    /// counts its mass over the larger of its grains' volume and the lesser of their loose volume and the cell. A
    /// column that has compacted but not yet fallen weighs what it holds, not its grains' density over its old height.
    pub heft: Vec<f32>,
    pub granular: Vec<bool>,
    pub sin_phi: Vec<f32>,
    pub cohesion_pa: Vec<f32>,
    /// Mass-weighted dynamic viscosity of the cell's liquid, Pa s; grains and empty cells read 0.
    pub viscosity_pa_s: Vec<f32>,
    pub p: Vec<f32>,
    /// The cell holds particles of more than one density, a liquid among them; only then does anything slip (slip.rs).
    pub mixed: Vec<bool>,
    pub solid_px: Vec<bool>,
    /// Per cell row, the cells `[a, e)` the passes visit: the rows' particles widened by `REACH` cells each way. Every
    /// cell outside keeps its cleared value (air, no velocity, nothing valid).
    pub span: Vec<(usize, usize)>,
    /// The same for u faces (rows of cells) and v faces (`ny + 1` rows, between cell rows).
    pub uspan: Vec<(usize, usize)>,
    pub vspan: Vec<(usize, usize)>,
    cmass: Vec<f32>,
    cvol: Vec<f32>,
    /// The cell's particles' volume loose, before compaction.
    lvol: Vec<f32>,
    gmass: Vec<f32>,
    /// Density of the first particle seen in each cell this substep, 0 for none.
    first_rho: Vec<f32>,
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

/// The smallest range holding both, either possibly empty.
pub fn hull(a: (usize, usize), b: (usize, usize)) -> (usize, usize) {
    match (a.0 < a.1, b.0 < b.1) {
        (true, true) => (a.0.min(b.0), a.1.max(b.1)),
        (true, false) => a,
        (false, _) => b,
    }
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
        for v in [&mut self.occupancy, &mut self.rho, &mut self.heft, &mut self.sin_phi, &mut self.cohesion_pa, &mut self.viscosity_pa_s, &mut self.p] {
            resize(v, nc, 0.0);
        }
        for v in [&mut self.cmass, &mut self.cvol, &mut self.lvol, &mut self.gmass, &mut self.first_rho] {
            resize(v, nc, 0.0);
        }
        resize(&mut self.granular, nc, false);
        resize(&mut self.mixed, nc, false);
        resize(&mut self.solid_px, nc * 4, false);
        self.fit_spans(p);
    }

    /// `span`, `uspan` and `vspan` from the particles' cells: per row the leftmost and rightmost, then the hull over
    /// `REACH` rows either way, widened by `REACH`.
    fn fit_spans(&mut self, p: &Particles) {
        let (nx, ny) = (self.nx, self.ny);
        let mut ends = vec![(usize::MAX, 0usize); ny];
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let (i, j) = (floor_i32(gx).max(0) as usize, (floor_i32(gy).max(0) as usize).min(ny - 1));
            ends[j] = (ends[j].0.min(i), ends[j].1.max(i + 1));
        }
        self.span.clear();
        for j in 0..ny {
            let (mut a, mut e) = (usize::MAX, 0usize);
            for &(ra, re) in &ends[j.saturating_sub(REACH)..(j + REACH + 1).min(ny)] {
                (a, e) = (a.min(ra), e.max(re));
            }
            self.span.push(if a < e { (a.saturating_sub(REACH), (e + REACH).min(nx)) } else { (0, 0) });
        }
        self.uspan.clear();
        self.uspan.extend(self.span.iter().map(|&(a, e)| if a < e { (a, e + 1) } else { (0, 0) }));
        self.vspan.clear();
        for j in 0..=ny {
            let below = if j > 0 { self.span[j - 1] } else { (0, 0) };
            let above = if j < ny { self.span[j] } else { (0, 0) };
            self.vspan.push(hull(below, above));
        }
    }

    /// The cell holding a point, if it is inside the box.
    pub fn cell_of(&self, x_m: f32, y_m: f32) -> Option<usize> {
        let (gx, gy) = self.grid_coords(x_m, y_m);
        let (i, j) = (floor_i32(gx), floor_i32(gy));
        (i >= 0 && j >= 0 && (i as usize) < self.nx && (j as usize) < self.ny).then(|| self.ci(i as usize, j as usize))
    }

    /// Particle coordinates in grid units.
    #[inline]
    pub fn grid_coords(&self, x_m: f32, y_m: f32) -> (f32, f32) {
        ((x_m - self.ox_px as f32 * self.s) / self.h, (y_m - self.oy_px as f32 * self.s) / self.h)
    }

    /// Solid pixels from the world: every world pixel is fixed, terrain and settled matter alike (ADR 0019); cells from
    /// solids and particle volume; per-cell density and grain constants.
    /// `ratio` is per particle its volume over a loose pixel's (ADR 0102).
    pub fn classify(&mut self, world: &World, table: &Table, params: &crate::MatterParams, ratio: &[f32]) {
        let w = 2 * self.nx;
        // Chunk by chunk over the overlap with the box, a row slice at a time; `solid_px` starts false.
        let fixed: Vec<bool> = (0..=table.len()).map(|m| m != 0).collect();
        let (x0, y0, x1, y1) = (self.ox_px, self.oy_px, self.ox_px + w as i32, self.oy_px + 2 * self.ny as i32);
        for (k, ch) in world.chunks() {
            let (cx, cy) = (k.x * CHUNK_SIZE, k.y * CHUNK_SIZE);
            let (ax, ex) = (cx.max(x0), (cx + CHUNK_SIZE).min(x1));
            let (ay, ey) = (cy.max(y0), (cy + CHUNK_SIZE).min(y1));
            if ax >= ex || ay >= ey {
                continue;
            }
            for y in ay..ey {
                let row = ((y - cy) * CHUNK_SIZE) as usize;
                let src = &ch.material[row + (ax - cx) as usize..row + (ex - cx) as usize];
                let at = (y - y0) as usize * w + (ax - x0) as usize;
                for (o, &m) in self.solid_px[at..at + src.len()].iter_mut().zip(src) {
                    *o = fixed.get(m as usize).copied().unwrap_or(false);
                }
            }
        }
        let p = &world.particles;
        let vol = self.s * self.s * self.s;
        let mut last: (u16, f32, f32, bool, f32) = (u16::MAX, 0.0, 0.0, false, 0.0);
        // A liquid whose viscosity follows the shear rate (ADR 0077), for the run of particles `last` is.
        let mut rated = None;
        for k in 0..p.len() {
            let (gx, gy) = self.grid_coords(p.x_m[k], p.y_m[k]);
            let c = self.ci(floor_i32(gx) as usize, floor_i32(gy) as usize);
            if p.material[k] != last.0 {
                let mat = table.get(MaterialId(p.material[k]));
                let gran = mat.map(|m| m.family == Family::Granular).unwrap_or(false);
                let phi = mat.map(|m| m.friction_angle_deg).unwrap_or(0.0);
                let coh = mat.map(|m| m.cohesion_pa).unwrap_or(0.0);
                let visc = mat.filter(|m| m.family == Family::Liquid).map(|m| m.viscosity_pa_s).unwrap_or(0.0);
                last = (p.material[k], sin(phi * DEG), coh, gran, visc);
                rated = mat.filter(|m| m.family == Family::Liquid && m.shear_exponent > 0);
            }
            let d = p.mass_kg[k] / vol;
            if self.first_rho[c] == 0.0 {
                self.first_rho[c] = d;
            } else if self.first_rho[c] != d {
                self.mixed[c] = true;
            }
            self.cmass[c] += p.mass_kg[k];
            self.cvol[c] += vol * ratio.get(k).copied().unwrap_or(1.0);
            self.lvol[c] += vol;
            if let Some(m) = rated {
                // The strain rate from this substep's scatter, as viscosity_mu.wgsl.
                let gd = self.scattered_rate(p.x_m[k], p.y_m[k]);
                self.viscosity_pa_s[c] += p.mass_kg[k] * last.4 * m.rate_factor(gd);
            } else {
                self.viscosity_pa_s[c] += p.mass_kg[k] * last.4;
            }
            if last.3 {
                self.gmass[c] += p.mass_kg[k];
                self.sin_phi[c] += p.mass_kg[k] * last.1;
                self.cohesion_pa[c] += p.mass_kg[k] * last.2;
            }
        }
        let cell_vol = self.h * self.h * self.s;
        let fill = params.settings.matter_cell_fill;
        for j in 0..self.ny {
            for i in self.span[j].0..self.span[j].1 {
                let c = self.ci(i, j);
                let solid = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|(a, b)| self.solid_px[(2 * j + b) * w + 2 * i + a]).count();
                self.occupancy[c] = self.cvol[c] / cell_vol;
                self.rho[c] = if self.cvol[c] > 0.0 { self.cmass[c] / self.cvol[c] } else { 0.0 };
                self.heft[c] = if self.cvol[c] < self.lvol[c] { self.cmass[c] / self.cvol[c].max(self.lvol[c].min(cell_vol)) } else { self.rho[c] };
                if self.cmass[c] > 0.0 {
                    self.viscosity_pa_s[c] /= self.cmass[c];
                }
                if self.gmass[c] > 0.0 {
                    self.sin_phi[c] /= self.gmass[c];
                    self.cohesion_pa[c] /= self.gmass[c];
                }
                self.granular[c] = self.gmass[c] * 2.0 > self.cmass[c];
                // Grains with only grains have no fluid to settle through: a packing does not sort by density at rest
                // (ADR 0075), so slip needs a liquid in the cell.
                self.mixed[c] &= self.gmass[c] < self.cmass[c];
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
            for i in self.uspan[j].0..self.uspan[j].1 {
                let (a, b) = (self.kind(i as isize - 1, j as isize) == SOLID, self.kind(i as isize, j as isize) == SOLID);
                if a || b {
                    let f = self.ui(i, j);
                    self.u[f] = 0.0;
                    self.uvalid[f] = a != b;
                }
            }
        }
        for j in 0..=self.ny {
            for i in self.vspan[j].0..self.vspan[j].1 {
                let (a, b) = (self.kind(i as isize, j as isize - 1) == SOLID, self.kind(i as isize, j as isize) == SOLID);
                if a || b {
                    let f = self.vi(i, j);
                    self.v[f] = 0.0;
                    self.vvalid[f] = a != b;
                }
            }
        }
    }

    /// Faces with matter on neither side and no terrain are not constrained by anything: the projection never sees
    /// them. They keep no velocity of their own (gravity, kernel spill), so extrapolation fills them from the matter.
    pub fn invalidate_free_faces(&mut self) {
        for j in 0..self.ny {
            for i in self.uspan[j].0..self.uspan[j].1 {
                let (a, b) = (self.kind(i as isize - 1, j as isize), self.kind(i as isize, j as isize));
                if a != SOLID && b != SOLID && a != MATTER && b != MATTER {
                    let f = self.ui(i, j);
                    self.uvalid[f] = false;
                }
            }
        }
        for j in 0..=self.ny {
            for i in self.vspan[j].0..self.vspan[j].1 {
                let (a, b) = (self.kind(i as isize, j as isize - 1), self.kind(i as isize, j as isize));
                if a != SOLID && b != SOLID && a != MATTER && b != MATTER {
                    let f = self.vi(i, j);
                    self.vvalid[f] = false;
                }
            }
        }
    }

    /// Fill faces with no particle weight from valid neighbours, so particles near a surface read sensible
    /// velocities.
    /// `u` and `v` as they stand, extended `layers` faces past the matter like `extrapolate`: the velocities before
    /// this substep's forces, which FLIP subtracts.
    pub fn extrapolated_copy(&self, layers: usize, u: &mut Vec<f32>, v: &mut Vec<f32>) {
        let (nx, ny) = (self.nx, self.ny);
        let (mut uv, mut vv, mut was) = (self.uvalid.clone(), self.vvalid.clone(), Vec::new());
        u.clone_from(&self.u);
        v.clone_from(&self.v);
        for _ in 0..layers {
            extrapolate_layer(u, &mut uv, &mut was, nx + 1, ny, &self.uspan);
            extrapolate_layer(v, &mut vv, &mut was, nx, ny + 1, &self.vspan);
        }
    }

    pub fn extrapolate(&mut self, layers: usize) {
        let (nx, ny) = (self.nx, self.ny);
        let mut was = Vec::new();
        for _ in 0..layers {
            extrapolate_layer(&mut self.u, &mut self.uvalid, &mut was, nx + 1, ny, &self.uspan);
            extrapolate_layer(&mut self.v, &mut self.vvalid, &mut was, nx, ny + 1, &self.vspan);
        }
    }
}

/// One layer of invalid faces takes the mean of its valid neighbours, in the order left, right, below, above; only
/// the faces in `spans`, one range a row.
fn extrapolate_layer(val: &mut [f32], valid: &mut [bool], was: &mut Vec<bool>, w: usize, h: usize, spans: &[(usize, usize)]) {
    was.clear();
    was.extend_from_slice(valid);
    for (j, &(i0, i1)) in spans.iter().enumerate().take(h) {
        for i in i0..i1 {
            let f = j * w + i;
            if was[f] {
                continue;
            }
            let (mut sum, mut n) = (0.0f32, 0u32);
            if i > 0 && j > 0 && i + 1 < w && j + 1 < h {
                for g in [f - 1, f + 1, f - w, f + w] {
                    if was[g] {
                        sum += val[g];
                        n += 1;
                    }
                }
            } else {
                for (di, dj) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i as isize + di, j as isize + dj);
                    if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h && was[b as usize * w + a as usize] {
                        sum += val[b as usize * w + a as usize];
                        n += 1;
                    }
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
    /// The last projection's pressure, Pa, in the cell holding world pixel (x, y), where that cell holds moving matter
    /// and the pixel is not fixed; None elsewhere. For the pressure overlay (ADR 0074).
    pub fn pressure_at_px(&self, x: i32, y: i32) -> Option<f32> {
        let (px, py) = (x - self.ox_px, y - self.oy_px);
        let w = 2 * self.nx as i32;
        if px < 0 || py < 0 || px >= w || py >= 2 * self.ny as i32 || self.solid_px.get((py * w + px) as usize) != Some(&false) {
            return None;
        }
        let c = self.ci((px / 2) as usize, (py / 2) as usize);
        (self.cell.get(c) == Some(&MATTER)).then(|| self.p.get(c).copied().unwrap_or(0.0))
    }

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
    pub fn advect(&self, p: &mut Particles, mu: &[f32], slip: &[f32], dt: f32) {
        let material = &p.material;
        let (xs, ys) = (Shared::new(&mut p.x_m), Shared::new(&mut p.y_m));
        let (vxs, vys) = (Shared::new(&mut p.vx_m_s), Shared::new(&mut p.vy_m_s));
        let n = material.len();
        par::for_each(par::jobs(n, crate::transfer::PARTICLES), |job| {
            #[allow(clippy::needless_range_loop, reason = "k indexes the shared position and velocity columns too, through Shared::at")]
            for k in job * crate::transfer::PARTICLES..((job + 1) * crate::transfer::PARTICLES).min(n) {
                // SAFETY: particle k belongs to this job alone.
                let (x, y, vx, vy) = unsafe { (xs.at(k), ys.at(k), vxs.at(k), vys.at(k)) };
                let (gx, gy) = self.grid_coords(*x, *y);
                let cx = self.sample(&self.du, self.nx + 1, gx, gy - 0.5);
                let cy = self.sample(&self.dv, self.nx, gx - 0.5, gy) + slip.get(k).copied().unwrap_or(0.0);
                // The correction and the slip are relaxations: capped at a quarter cell per substep so it never outruns the CFL.
                let cap = 0.25 * self.h / dt;
                let c2 = cx * cx + cy * cy;
                let k_cap = if c2 > cap * cap { cap / sqrt(c2) } else { 1.0 };
                let (dx, dy) = (dt * (*vx + k_cap * cx), dt * (*vy + k_cap * cy));
                // Swept in steps of at most half a pixel, so nothing passes through a wall however fast it moves.
                let steps = (2.0 * dx.abs().max(dy.abs()) / self.s) as u32 + 1;
                let (sx, sy) = (dx / steps as f32, dy / steps as f32);
                let m = mu.get(material[k] as usize).copied().unwrap_or(0.0);
                let rub = |t: f32, n: f32| {
                    let by = m * n.abs();
                    if t > by {
                        t - by
                    } else if t < -by {
                        t + by
                    } else {
                        0.0
                    }
                };
                for _ in 0..steps {
                    let (x0, y0) = (*x, *y);
                    let (x1, y1) = (x0 + sx, y0 + sy);
                    if !self.solid_at(x1, y1) {
                        (*x, *y) = (x1, y1);
                    } else if !self.solid_at(x0, y1) {
                        *y = y1;
                        *vy = rub(*vy, *vx);
                        *vx = 0.0;
                        break;
                    } else if !self.solid_at(x1, y0) {
                        *x = x1;
                        *vx = rub(*vx, *vy);
                        *vy = 0.0;
                        break;
                    } else {
                        *vx = 0.0;
                        *vy = 0.0;
                        break;
                    }
                }
            }
        });
    }
}
