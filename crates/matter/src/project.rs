//! Variable-density pressure projection with MIC(0)-preconditioned conjugate gradient (Bridson 2015, ch. 5).
//! Free surfaces take p = 0 one cell out (ghost-fluid theta = 1; the fractional theta is a liquid-spike item).
//! Over-full cells are relieved by a second solve on the same matrix whose result moves particles but never
//! enters their velocity, so the correction cannot add kinetic energy (after Kugelstadt et al. 2019).

use crate::grid::{AIR, MATTER, Mac, SOLID};
use crate::multigrid::{Multigrid, PARALLEL_CELLS};
use jp_base::par::{self, Shared};
use jp_materials::MatterSettings;

/// An enclosed cell this little under full is left alone by the density correction; only compaction makes one (ADR
/// 0102). 5 %, the layering scatter of a resting column's density in 10 px bands. As grid.wgsl's.
const DEADBAND: f32 = 0.05;

/// The connected components of matter cells, and which have no air beside them. Such a pocket (liquid shut in by
/// walls and settled tiles) has only Neumann boundaries: its pressure is fixed up to a constant, and its system has a
/// solution only when its right-hand side sums to zero, which a divergence summed over a closed region does only up
/// to rounding. Without this the solve ran to its iteration cap (ADR 0023).
struct Pockets {
    /// Per cell, its component; `u32::MAX` outside matter.
    comp: Vec<u32>,
    sealed: Vec<bool>,
}

impl Pockets {
    fn find(mac: &Mac, idx: &[u32]) -> Pockets {
        let nx = mac.nx;
        let mut comp = vec![u32::MAX; nx * mac.ny];
        let mut sealed = Vec::new();
        let mut stack = Vec::new();
        for &c0 in idx {
            if comp[c0 as usize] != u32::MAX {
                continue;
            }
            let id = sealed.len() as u32;
            comp[c0 as usize] = id;
            stack.push(c0 as usize);
            let mut air = false;
            while let Some(c) = stack.pop() {
                let (i, j) = ((c % nx) as isize, (c / nx) as isize);
                for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    match mac.kind(i + a, j + b) {
                        AIR => air = true,
                        MATTER => {
                            let d = (j + b) as usize * nx + (i + a) as usize;
                            if comp[d] == u32::MAX {
                                comp[d] = id;
                                stack.push(d);
                            }
                        }
                        _ => {}
                    }
                }
            }
            sealed.push(!air);
        }
        Pockets { comp, sealed }
    }

    /// Takes each sealed pocket's mean off its right-hand side, summed in cell order.
    fn zero_mean(&self, idx: &[u32], rhs: &mut [f32]) {
        if !self.sealed.contains(&true) {
            return;
        }
        let mut sum = vec![(0.0f64, 0u32); self.sealed.len()];
        for &c in idx {
            let k = self.comp[c as usize] as usize;
            if self.sealed[k] {
                sum[k].0 += f64::from(rhs[c as usize]);
                sum[k].1 += 1;
            }
        }
        for &c in idx {
            let k = self.comp[c as usize] as usize;
            if self.sealed[k] {
                rhs[c as usize] -= (sum[k].0 / f64::from(sum[k].1)) as f32;
            }
        }
    }
}

/// Density on a face: from particle weights where there are any, else from the matter cells beside it.
fn face_rho(mass: f32, vol: f32, ref_vol: f32, a: f32, b: f32) -> f32 {
    if vol > 0.05 * ref_vol {
        mass / vol
    } else if a > 0.0 && b > 0.0 {
        0.5 * (a + b)
    } else {
        a.max(b).max(1.0)
    }
}

/// Viscous faces weigh in the projection (ADR 0047; its CPU backport, ADR 0081): a face the viscosity solves takes
/// 1 / (rho + 4 k mu), the diagonal of its own viscous row, for 1 / rho, in the matrix and in both gradients. Inside one
/// liquid the factor is uniform and only scales the pressure; where a stiff liquid meets a thin one, the pressure and
/// the overfill correction move the thin one. The face's viscosity as viscosity.wgsl's `stiff` takes it.
fn stiffen(mac: &Mac, dt: f32, min: f32, urho: &mut [f32], vrho: &mut [f32]) {
    let nx = mac.nx;
    if !(0..nx * mac.ny).any(|c| mac.cell[c] == MATTER && mac.viscosity_pa_s.get(c).is_some_and(|&mu| mu >= min)) {
        return;
    }
    let k4 = 4.0 * dt / (mac.h * mac.h);
    let cell_mu = |i: isize, j: isize| (mac.kind(i, j) == MATTER).then(|| mac.viscosity_pa_s[j as usize * nx + i as usize]);
    let face_mu = |a: (isize, isize), b: (isize, isize)| -> f32 {
        if mac.kind(a.0, a.1) == SOLID || mac.kind(b.0, b.1) == SOLID {
            return 0.0;
        }
        let mu = match (cell_mu(a.0, a.1), cell_mu(b.0, b.1)) {
            (Some(x), Some(y)) => 0.5 * (x + y),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => 0.0,
        };
        if mu >= min { mu } else { 0.0 }
    };
    for j in 0..mac.ny {
        for i in mac.uspan[j].0..mac.uspan[j].1 {
            let f = mac.ui(i, j);
            let (ii, jj) = (i as isize, j as isize);
            let mu = if mac.um[f] > 0.0 { face_mu((ii - 1, jj), (ii, jj)) } else { 0.0 };
            if mu > 0.0 {
                urho[f] += k4 * mu;
            }
        }
    }
    for j in 0..=mac.ny {
        for i in mac.vspan[j].0..mac.vspan[j].1 {
            let f = mac.vi(i, j);
            let (ii, jj) = (i as isize, j as isize);
            let mu = if mac.vm[f] > 0.0 { face_mu((ii, jj - 1), (ii, jj)) } else { 0.0 };
            if mu > 0.0 {
                vrho[f] += k4 * mu;
            }
        }
    }
}

pub fn project(mac: &mut Mac, dt: f32, s: &MatterSettings) -> (u32, f32) {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    let mut solve = (0u32, 0.0f32);
    let n = nx * ny;
    let ref_vol = mac.s * mac.s * mac.s;
    let mut diag = vec![0.0f32; n];
    let mut ax = vec![0.0f32; n];
    let mut ay = vec![0.0f32; n];
    let mut rhs = vec![0.0f32; n];
    let mut urho = vec![0.0f32; mac.u.len()];
    let mut vrho = vec![0.0f32; mac.v.len()];
    for j in 0..ny {
        for i in mac.uspan[j].0..mac.uspan[j].1 {
            let f = mac.ui(i, j);
            let a = if i > 0 { mac.rho[mac.ci(i - 1, j)] } else { 0.0 };
            let b = if i < nx { mac.rho[mac.ci(i, j)] } else { 0.0 };
            urho[f] = face_rho(mac.um[f], mac.uvol[f], ref_vol, a, b);
        }
    }
    for j in 0..=ny {
        for i in mac.vspan[j].0..mac.vspan[j].1 {
            let f = mac.vi(i, j);
            let a = if j > 0 { mac.rho[mac.ci(i, j - 1)] } else { 0.0 };
            let b = if j < ny { mac.rho[mac.ci(i, j)] } else { 0.0 };
            vrho[f] = face_rho(mac.vm[f], mac.vvol[f], ref_vol, a, b);
        }
    }
    stiffen(mac, dt, s.viscosity_min_pa_s, &mut urho, &mut vrho);
    let scale = dt / (h * h);
    for j in 0..ny {
        for i in mac.span[j].0..mac.span[j].1 {
            let c = mac.ci(i, j);
            if mac.cell[c] != MATTER {
                continue;
            }
            let (ii, jj) = (i as isize, j as isize);
            let faces = [
                (mac.kind(ii + 1, jj), urho[mac.ui(i + 1, j)], 0u8),
                (mac.kind(ii - 1, jj), urho[mac.ui(i, j)], 1),
                (mac.kind(ii, jj + 1), vrho[mac.vi(i, j + 1)], 2),
                (mac.kind(ii, jj - 1), vrho[mac.vi(i, j)], 3),
            ];
            for (kind, rho, side) in faces {
                let k = scale / rho;
                match kind {
                    SOLID => {}
                    AIR => diag[c] += k,
                    _ => {
                        diag[c] += k;
                        if side == 0 {
                            ax[c] = -k;
                        } else if side == 2 {
                            ay[c] = -k;
                        }
                    }
                }
            }
            rhs[c] = -(mac.u[mac.ui(i + 1, j)] - mac.u[mac.ui(i, j)] + mac.v[mac.vi(i, j + 1)] - mac.v[mac.vi(i, j)]) / h;
        }
    }
    // One hierarchy for both solves: the pressure and the correction share the matrix.
    let idx: Vec<u32> = (0..n as u32).filter(|&c| mac.cell[c as usize] == MATTER).collect();
    let mut mg = Multigrid::build(nx, ny, &diag, &ax, &ay, &idx, s);
    let pockets = Pockets::find(mac, &idx);
    pockets.zero_mean(&idx, &mut rhs);
    let r = pcg(mac, &mut mg, &rhs, s, s.pcg_max_iterations);
    solve = (solve.0.max(r.0), solve.1.max(r.1));
    let (mut du, mut dv) = (std::mem::take(&mut mac.u), std::mem::take(&mut mac.v));
    gradient(mac, dt, &urho, &vrho, &mut du, &mut dv, true);
    (mac.u, mac.v) = (du, dv);

    // Position correction: a displacement field whose divergence removes the given fraction of each cell's overfill.
    let (mut du, mut dv) = (std::mem::take(&mut mac.du), std::mem::take(&mut mac.dv));
    du.iter_mut().for_each(|x| *x = 0.0);
    dv.iter_mut().for_each(|x| *x = 0.0);
    if s.density_correction > 0.0 {
        let mut any = false;
        rhs.iter_mut().for_each(|x| *x = 0.0);
        for c in (0..ny).flat_map(|j| (mac.span[j].0..mac.span[j].1).map(move |i| j * nx + i)) {
            let (i, j) = ((c % nx) as isize, (c / nx) as isize);
            let enclosed = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|&(a, b)| mac.kind(i + a, j + b) != AIR);
            if mac.cell[c] == MATTER && (mac.occupancy[c] > 1.0 || (enclosed && mac.occupancy[c] <= 1.0 - DEADBAND)) {
                rhs[c] = s.density_correction * (mac.occupancy[c] - 1.0) / dt;
                any = true;
            }
        }
        if any {
            pockets.zero_mean(&idx, &mut rhs);
            // The pressure stays in `mac.p` for the friction step; the correction's potential is scratch.
            let pressure = mac.p.clone();
            // A positional nudge, not a constraint: a few iterations move it most of the way, and the next substep
            // sees what is left. The reported solve stays the pressure solve's.
            pcg(mac, &mut mg, &rhs, s, s.correction_max_iterations);
            gradient(mac, dt, &urho, &vrho, &mut du, &mut dv, false);
            mac.p = pressure;
        }
    }
    (mac.du, mac.dv) = (du, dv);
    solve
}

/// Subtracts dt / (rho h) times the pressure gradient from the faces beside matter, air at p = 0. `mark` records
/// the faces as valid velocity.
fn gradient(mac: &mut Mac, dt: f32, urho: &[f32], vrho: &[f32], u: &mut [f32], v: &mut [f32], mark: bool) {
    let (ny, h) = (mac.ny, mac.h);

    for j in 0..ny {
        for i in mac.uspan[j].0..mac.uspan[j].1 {
            let (l, r) = (mac.kind(i as isize - 1, j as isize), mac.kind(i as isize, j as isize));
            if l == SOLID || r == SOLID || (l != MATTER && r != MATTER) {
                continue;
            }
            let pl = if l == MATTER { mac.p[mac.ci(i - 1, j)] } else { 0.0 };
            let pr = if r == MATTER { mac.p[mac.ci(i, j)] } else { 0.0 };
            let f = mac.ui(i, j);
            u[f] -= dt / (urho[f] * h) * (pr - pl);
            mac.uvalid[f] |= mark;
        }
    }
    for j in 0..=ny {
        for i in mac.vspan[j].0..mac.vspan[j].1 {
            let (b, t) = (mac.kind(i as isize, j as isize - 1), mac.kind(i as isize, j as isize));
            if b == SOLID || t == SOLID || (b != MATTER && t != MATTER) {
                continue;
            }
            let pb = if b == MATTER { mac.p[mac.ci(i, j - 1)] } else { 0.0 };
            let pt = if t == MATTER { mac.p[mac.ci(i, j)] } else { 0.0 };
            let f = mac.vi(i, j);
            v[f] -= dt / (vrho[f] * h) * (pt - pb);
            mac.vvalid[f] |= mark;
        }
    }
}

/// Summed a band of runs at a time, the bands folded in order (ADR 0021).
fn dot(runs: &[(usize, usize)], bands: &[(usize, usize)], a: &[f32], b: &[f32]) -> f64 {
    let items = runs.last().map_or(0, |r| r.1) - runs.first().map_or(0, |r| r.0);
    par::sum_f64(bands.len(), items, PARALLEL_CELLS, |k| {
        let mut s = 0.0f64;
        for &(i, e) in &runs[bands[k].0..bands[k].1] {
            for (x, y) in a[i..e].iter().zip(&b[i..e]) {
                s += f64::from(*x) * f64::from(*y);
            }
        }
        s
    })
}

/// A band's maxima in parallel, then the greatest: max is exact in any order.
fn max_abs(runs: &[(usize, usize)], bands: &[(usize, usize)], cells: usize, a: &[f32]) -> f32 {
    let mut part = vec![0.0f32; bands.len()];
    let out = Shared::new(&mut part);
    par::for_each_over(bands.len(), cells, PARALLEL_CELLS, |k| {
        let m = runs[bands[k].0..bands[k].1].iter().fold(0.0f32, |m, &(i, e)| a[i..e].iter().fold(m, |m, x| m.max(x.abs())));
        // SAFETY: one entry a job.
        unsafe { *out.at(k) = m };
    });
    part.iter().fold(0.0f32, |m, &x| m.max(x))
}

/// Solves A p = rhs over MATTER cells with conjugate gradients, preconditioned by a multigrid cycle (ADR 0008); p is
/// left in `mac.p`. Vectors are the multigrid's padded fine level and only matter cells are visited, in index
/// order; every other entry stays zero, which is what the neighbour terms rely on.
fn pcg(mac: &mut Mac, mg: &mut Multigrid, rhs: &[f32], s: &MatterSettings, max_iterations: u32) -> (u32, f32) {
    mac.p.iter_mut().for_each(|x| *x = 0.0);
    let cells = mg.cells();
    let (len, pad) = (mg.len(), mg.pad());
    let runs: Vec<(usize, usize)> = mg.runs().iter().map(|&(a, e)| (a as usize, e as usize)).collect();
    let bands = mg.bands().to_vec();
    // Every run on one job: the vector updates are per cell, so any partition gives the same bits.
    let each = |f: &(dyn Fn(usize, usize) + Sync)| {
        par::for_each_over(bands.len(), cells, PARALLEL_CELLS, |b| {
            let (r0, r1) = bands[b];
            for &(a, e) in &runs[r0..r1] {
                f(a, e);
            }
        })
    };
    let mut r = vec![0.0f32; len];
    for &(a, e) in &runs {
        r[a..e].copy_from_slice(&rhs[a - pad..e - pad]);
    }
    let r0 = max_abs(&runs, &bands, cells, &r);
    if r0 == 0.0 {
        return (0, 0.0);
    }
    let (mut p, mut z, mut sv) = (vec![0.0f32; len], vec![0.0f32; len], vec![0.0f32; len]);
    mg.precondition(&r, &mut z);
    let mut search = z.clone();
    let mut sigma = dot(&runs, &bands, &z, &r);
    let mut out = (max_iterations, 1.0f32);
    for it in 0..max_iterations {
        mg.apply_a(&search, &mut sv);
        let denom = dot(&runs, &bands, &sv, &search);
        if denom == 0.0 {
            out.0 = it;
            break;
        }
        let alpha = (sigma / denom) as f32;
        {
            let (ps, rs) = (Shared::new(&mut p), Shared::new(&mut r));
            each(&|a, e| {
                // SAFETY: runs are disjoint, one job each.
                let (pk, rk) = unsafe { (ps.slice(a, e), rs.slice(a, e)) };
                for (pk, sk) in pk.iter_mut().zip(&search[a..e]) {
                    *pk += alpha * sk;
                }
                for (rk, vk) in rk.iter_mut().zip(&sv[a..e]) {
                    *rk -= alpha * vk;
                }
            });
        }
        out.1 = max_abs(&runs, &bands, cells, &r) / r0;
        if out.1 <= s.pcg_tolerance {
            out.0 = it + 1;
            break;
        }
        mg.precondition(&r, &mut z);
        let sigma_new = dot(&runs, &bands, &z, &r);
        let beta = (sigma_new / sigma) as f32;
        {
            let ss = Shared::new(&mut search);
            each(&|a, e| {
                // SAFETY: runs are disjoint, one job each.
                for (sk, zk) in unsafe { ss.slice(a, e) }.iter_mut().zip(&z[a..e]) {
                    *sk = zk + beta * *sk;
                }
            });
        }
        sigma = sigma_new;
    }
    for &(a, e) in &runs {
        mac.p[a - pad..e - pad].copy_from_slice(&p[a..e]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Water filling a rock box, no air anywhere, nearly still: the solve is singular, and one wall face carries a small
    /// inflow the pocket cannot take, as liquid shut in by settled tiles did in strata at 0.1 m. Without the mean
    /// removed it ran 400 iterations to a residual of 0.88 (ADR 0023).
    #[test]
    fn a_sealed_pocket_converges() {
        let s = jp_materials::Settings::builtin().map(|s| s.matter).expect("builtin settings");
        let (nx, ny) = (10, 10);
        let mut mac = Mac::default();
        (mac.nx, mac.ny, mac.s, mac.h) = (nx, ny, 0.01, 0.01);
        mac.cell = (0..nx * ny).map(|c| if c % nx == 0 || c % nx == nx - 1 || c / nx == 0 || c / nx == ny - 1 { SOLID } else { MATTER }).collect();
        mac.rho = vec![1000.0; nx * ny];
        mac.occupancy = vec![1.0; nx * ny];
        mac.p = vec![0.0; nx * ny];
        let (nu, nv) = ((nx + 1) * ny, nx * (ny + 1));
        mac.u = (0..nu).map(|f| if f % (nx + 1) > 1 && f % (nx + 1) < nx - 1 { 1e-3 * ((f * 7 % 11) as f32 - 5.0) } else { 0.0 }).collect();
        mac.v = vec![0.0; nv];
        let f = mac.ui(1, 4);
        mac.u[f] = 1e-5;
        (mac.um, mac.uvol, mac.du, mac.uvalid) = (vec![0.0; nu], vec![0.0; nu], vec![0.0; nu], vec![false; nu]);
        (mac.vm, mac.vvol, mac.dv, mac.vvalid) = (vec![0.0; nv], vec![0.0; nv], vec![0.0; nv], vec![false; nv]);
        mac.span = vec![(0, nx); ny];
        mac.uspan = vec![(0, nx + 1); ny];
        mac.vspan = vec![(0, nx); ny + 1];
        let (iterations, residual) = project(&mut mac, 1.0 / 240.0, &s);
        assert!(iterations < 40 && residual <= s.pcg_tolerance, "{iterations} iterations, residual {residual}");
    }
}
