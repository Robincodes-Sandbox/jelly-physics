//! A multigrid V-cycle as the preconditioner of the pressure solve (ADR 0008).
//!
//! Coarse levels aggregate 2 x 2 cells. A coarse operator is the Galerkin product R A P with piecewise-constant P and
//! R = P^T, read straight off the fine matrix: a coupling between two children of one aggregate moves into the
//! aggregate's diagonal, a coupling across aggregates adds to theirs. Variable density, air (Dirichlet) and solid
//! (Neumann) boundaries carry down with no special case. Smoothing is weighted Jacobi, the same number of sweeps
//! before and after, so the cycle is symmetric as conjugate gradients needs. Every sweep is independent per cell.
//!
//! Level arrays are padded by a row and a cell at each end, so the four neighbours of any cell exist; couplings to
//! cells outside the matter are zero.

use jp_materials::MatterSettings;

#[derive(Clone, Copy)]
enum Mode {
    Apply,
    Residual,
    Jacobi(f32),
}

struct Level {
    nx: usize,
    ny: usize,
    pad: usize,
    diag: Vec<f32>,
    ax: Vec<f32>,
    ay: Vec<f32>,
    inv_d: Vec<f32>,
    /// Active cells, padded indices, ascending.
    idx: Vec<u32>,
    /// The same cells as half-open runs of consecutive indices within a row: the sweeps run over these as slices.
    runs: Vec<(u32, u32)>,
    b: Vec<f32>,
    x: Vec<f32>,
    t: Vec<f32>,
}

impl Level {
    fn new(nx: usize, ny: usize) -> Level {
        let pad = nx + 1;
        let len = nx * ny + 2 * pad;
        let z = || vec![0.0f32; len];
        Level { nx, ny, pad, diag: z(), ax: z(), ay: z(), inv_d: z(), idx: vec![], runs: vec![], b: z(), x: z(), t: z() }
    }

    /// Over the active cells, out = A x, b - A x, or x + w D^-1 (b - A x).
    fn sweep(&self, x: &[f32], out: &mut [f32], mode: Mode) {
        let nx = self.nx;
        for &(a, e) in &self.runs {
            let (a, e) = (a as usize, e as usize);
            let (d, xc, xl, xr, xd, xu) = (&self.diag[a..e], &x[a..e], &x[a - 1..e - 1], &x[a + 1..e + 1], &x[a - nx..e - nx], &x[a + nx..e + nx]);
            let (axl, axc, ayd, ayc) = (&self.ax[a - 1..e - 1], &self.ax[a..e], &self.ay[a - nx..e - nx], &self.ay[a..e]);
            let (b, id, o) = (&self.b[a..e], &self.inv_d[a..e], &mut out[a..e]);
            let len = e - a;
            match mode {
                Mode::Jacobi(w) => {
                    for k in 0..len {
                        let r = b[k] - (d[k] * xc[k] + axl[k] * xl[k] + axc[k] * xr[k] + ayd[k] * xd[k] + ayc[k] * xu[k]);
                        o[k] = xc[k] + w * id[k] * r;
                    }
                }
                Mode::Residual => {
                    for k in 0..len {
                        o[k] = b[k] - (d[k] * xc[k] + axl[k] * xl[k] + axc[k] * xr[k] + ayd[k] * xd[k] + ayc[k] * xu[k]);
                    }
                }
                Mode::Apply => {
                    for k in 0..len {
                        o[k] = d[k] * xc[k] + axl[k] * xl[k] + axc[k] * xr[k] + ayd[k] * xd[k] + ayc[k] * xu[k];
                    }
                }
            }
        }
    }

    /// Weighted Jacobi sweeps on A x = b. The first sweep from x = 0 is x = w D^-1 b.
    fn smooth(&mut self, sweeps: u32, w: f32, from_zero: bool) {
        let mut start = 0;
        if from_zero {
            for &c in &self.idx {
                let c = c as usize;
                self.x[c] = w * self.inv_d[c] * self.b[c];
            }
            start = 1;
        }
        for _ in start..sweeps {
            let mut t = std::mem::take(&mut self.t);
            self.sweep(&self.x, &mut t, Mode::Jacobi(w));
            // Off the active cells both buffers stay zero, so swapping them is the copy.
            self.t = std::mem::replace(&mut self.x, t);
        }
    }

    /// The aggregated level below this one.
    fn coarsen(&mut self) -> Level {
        let (nxc, nyc) = (self.nx.div_ceil(2), self.ny.div_ceil(2));
        let mut co = Level::new(nxc, nyc);
        let mut active = vec![false; co.diag.len()];
        for &c in &self.idx {
            let c = c as usize;
            let (i, j) = ((c - self.pad) % self.nx, (c - self.pad) / self.nx);
            let p = co.pad + (j / 2) * nxc + i / 2;
            active[p] = true;
            co.diag[p] += self.diag[c];
            // A cell's right and upper couplings: inside the aggregate they fold into its diagonal, twice (both
            // off-diagonal entries); across, they couple the two aggregates. Left and lower ones are the
            // neighbour's right and upper, met there; to a non-matter neighbour they are zero.
            if i % 2 == 0 {
                co.diag[p] += 2.0 * self.ax[c];
            } else {
                co.ax[p] += self.ax[c];
            }
            if j % 2 == 0 {
                co.diag[p] += 2.0 * self.ay[c];
            } else {
                co.ay[p] += self.ay[c];
            }
        }
        co.idx = (0..active.len() as u32).filter(|&p| active[p as usize]).collect();
        co.finish();
        co
    }

    /// b on this coarse level = the sum of the fine residual `t` over each aggregate, children in ascending index
    /// order. Off the active fine cells `t` is zero; a child past the right edge would wrap a row, so it is skipped.
    fn restrict(&mut self, fine: &Level, t: &[f32]) {
        let (nx, nxc) = (fine.nx, self.nx);
        for &(a, e) in &self.runs {
            let (a, e) = (a as usize, e as usize);
            let (jc, ic0) = ((a - self.pad) / nxc, (a - self.pad) % nxc);
            for (n, b) in self.b[a..e].iter_mut().enumerate() {
                let i = 2 * (ic0 + n);
                let f = fine.pad + 2 * jc * nx + i;
                *b = if i + 1 < nx { t[f] + t[f + 1] + t[f + nx] + t[f + nx + 1] } else { t[f] + t[f + nx] };
            }
        }
    }

    /// x on this fine level += k times the coarse x of each cell's aggregate.
    fn prolong(&mut self, co: &Level, k: f32) {
        let nx = self.nx;
        for &(a, e) in &self.runs {
            let (a, e) = (a as usize, e as usize);
            let (j, i0) = ((a - self.pad) / nx, (a - self.pad) % nx);
            let base = co.pad + (j / 2) * co.nx;
            for (n, x) in self.x[a..e].iter_mut().enumerate() {
                *x += k * co.x[base + (i0 + n) / 2];
            }
        }
    }

    fn finish(&mut self) {
        self.runs.clear();
        let (pad, nx) = (self.pad as u32, self.nx as u32);
        for &c in &self.idx {
            match self.runs.last_mut() {
                Some(r) if r.1 == c && (c - pad) % nx != 0 => r.1 = c + 1,
                _ => self.runs.push((c, c + 1)),
            }
        }
        for &c in &self.idx {
            let c = c as usize;
            self.inv_d[c] = if self.diag[c] > 0.0 { 1.0 / self.diag[c] } else { 0.0 };
        }
    }
}

pub struct Multigrid {
    levels: Vec<Level>,
    sweeps: u32,
    weight: f32,
    coarse_sweeps: u32,
    correction: f32,
}

impl Multigrid {
    /// Builds the hierarchy from the fine matrix (unpadded, row-major over `nx`) and its active cells.
    pub fn build(nx: usize, ny: usize, diag: &[f32], ax: &[f32], ay: &[f32], idx: &[u32], s: &MatterSettings) -> Self {
        let mut fine = Level::new(nx, ny);
        let pad = fine.pad;
        for &c in idx {
            let (c, q) = (c as usize, c as usize + pad);
            fine.diag[q] = diag[c];
            fine.ax[q] = ax[c];
            fine.ay[q] = ay[c];
            fine.idx.push(q as u32);
        }
        fine.finish();
        let mut levels = vec![fine];
        loop {
            let Some(last) = levels.last_mut() else { break };
            if last.idx.len() <= s.multigrid_coarse_cells as usize || (last.nx <= 2 && last.ny <= 2) {
                break;
            }
            let next = last.coarsen();
            levels.push(next);
        }
        Multigrid { levels, sweeps: s.multigrid_sweeps, weight: s.multigrid_weight, coarse_sweeps: s.multigrid_coarse_sweeps, correction: s.multigrid_correction }
    }

    /// The length of a vector on the fine level, padded.
    pub fn len(&self) -> usize {
        self.levels[0].diag.len()
    }

    /// The offset of fine cell 0 in a padded vector.
    pub fn pad(&self) -> usize {
        self.levels[0].pad
    }

    /// The fine level's active cells as half-open runs of padded indices, ascending.
    pub fn runs(&self) -> &[(u32, u32)] {
        &self.levels[0].runs
    }

    /// out = A x on the fine level, padded vectors.
    pub fn apply_a(&self, x: &[f32], out: &mut [f32]) {
        self.levels[0].sweep(x, out, Mode::Apply);
    }

    /// z = M^-1 r on the fine level, padded vectors.
    pub fn precondition(&mut self, r: &[f32], z: &mut [f32]) {
        let (sweeps, w, k) = (self.sweeps, self.weight, self.correction);
        let last = self.levels.len() - 1;
        {
            let f = &mut self.levels[0];
            for &(a, e) in &f.runs {
                let (a, e) = (a as usize, e as usize);
                f.b[a..e].copy_from_slice(&r[a..e]);
            }
        }
        for l in 0..last {
            let (head, tail) = self.levels.split_at_mut(l + 1);
            let (lv, co) = (&mut head[l], &mut tail[0]);
            lv.smooth(sweeps, w, true);
            let mut t = std::mem::take(&mut lv.t);
            lv.sweep(&lv.x, &mut t, Mode::Residual);
            co.restrict(lv, &t);
            lv.t = t;
        }
        self.levels[last].smooth(self.coarse_sweeps, w, true);
        for l in (0..last).rev() {
            let (head, tail) = self.levels.split_at_mut(l + 1);
            let (lv, co) = (&mut head[l], &tail[0]);
            lv.prolong(co, k);
            lv.smooth(sweeps, w, false);
        }
        let f = &self.levels[0];
        for &(a, e) in &f.runs {
            let (a, e) = (a as usize, e as usize);
            z[a..e].copy_from_slice(&f.x[a..e]);
        }
    }
}
