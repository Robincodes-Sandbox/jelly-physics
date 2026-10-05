//! Variable-density pressure projection with MIC(0)-preconditioned conjugate gradient (Bridson 2015, ch. 5).
//! Free surfaces take p = 0 one cell out (ghost-fluid theta = 1; the fractional theta is a liquid-spike item).
//! Over-full cells are relieved by a second solve on the same matrix whose result moves particles but never
//! enters their velocity, so the correction cannot add kinetic energy (after Kugelstadt et al. 2019).

use crate::grid::{Mac, AIR, MATTER, SOLID};
use jp_base::dmath::sqrt;
use jp_materials::MatterSettings;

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
        for i in 0..=nx {
            let f = mac.ui(i, j);
            let a = if i > 0 { mac.rho[mac.ci(i - 1, j)] } else { 0.0 };
            let b = if i < nx { mac.rho[mac.ci(i, j)] } else { 0.0 };
            urho[f] = face_rho(mac.um[f], mac.uvol[f], ref_vol, a, b);
        }
    }
    for j in 0..=ny {
        for i in 0..nx {
            let f = mac.vi(i, j);
            let a = if j > 0 { mac.rho[mac.ci(i, j - 1)] } else { 0.0 };
            let b = if j < ny { mac.rho[mac.ci(i, j)] } else { 0.0 };
            vrho[f] = face_rho(mac.vm[f], mac.vvol[f], ref_vol, a, b);
        }
    }
    let scale = dt / (h * h);
    for j in 0..ny {
        for i in 0..nx {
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
    let r = pcg(mac, &diag, &ax, &ay, &rhs, s);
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
        for c in 0..nx * ny {
            rhs[c] = 0.0;
            if mac.cell[c] == MATTER && mac.occupancy[c] > 1.0 {
                rhs[c] = s.density_correction * (mac.occupancy[c] - 1.0) / dt;
                any = true;
            }
        }
        if any {
            // The pressure stays in `mac.p` for the friction step; the correction's potential is scratch.
            let pressure = mac.p.clone();
            let r = pcg(mac, &diag, &ax, &ay, &rhs, s);
            solve = (solve.0.max(r.0), solve.1.max(r.1));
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
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);

    for j in 0..ny {
        for i in 0..=nx {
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
        for i in 0..nx {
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

fn dot(idx: &[u32], a: &[f32], b: &[f32]) -> f64 {
    let mut s = 0.0f64;
    for &c in idx {
        s += f64::from(a[c as usize]) * f64::from(b[c as usize]);
    }
    s
}

fn max_abs(idx: &[u32], a: &[f32]) -> f32 {
    idx.iter().fold(0.0f32, |m, &c| m.max(a[c as usize].abs()))
}

/// Solves A p = rhs over MATTER cells; p is left in `mac.p`. Only matter cells are visited, in index order; every
/// other cell of every vector stays zero, which is what the neighbour terms rely on.
fn pcg(mac: &mut Mac, diag: &[f32], ax: &[f32], ay: &[f32], rhs: &[f32], s: &MatterSettings) -> (u32, f32) {
    let (nx, n) = (mac.nx, mac.nx * mac.ny);
    let idx: Vec<u32> = (0..n as u32).filter(|&c| mac.cell[c as usize] == MATTER).collect();
    // MIC(0) with tau 0.97 and safety 0.25.
    let mut precon = vec![0.0f32; n];
    for &c in &idx {
        let c = c as usize;
        let (mut e, d) = (diag[c], diag[c]);
        if c % nx > 0 {
            let l = c - 1;
            e -= (ax[l] * precon[l]) * (ax[l] * precon[l]) + 0.97 * (ax[l] * ay[l] * precon[l] * precon[l]);
        }
        if c >= nx {
            let b = c - nx;
            e -= (ay[b] * precon[b]) * (ay[b] * precon[b]) + 0.97 * (ay[b] * ax[b] * precon[b] * precon[b]);
        }
        if e < 0.25 * d {
            e = d;
        }
        precon[c] = if e > 0.0 { 1.0 / sqrt(e) } else { 0.0 };
    }
    let apply_precon = |r: &[f32], z: &mut [f32], q: &mut [f32]| {
        for &c in &idx {
            let c = c as usize;
            let mut t = r[c];
            if c % nx > 0 {
                t -= ax[c - 1] * precon[c - 1] * q[c - 1];
            }
            if c >= nx {
                t -= ay[c - nx] * precon[c - nx] * q[c - nx];
            }
            q[c] = t * precon[c];
        }
        for &c in idx.iter().rev() {
            let c = c as usize;
            let mut t = q[c];
            if c % nx + 1 < nx {
                t -= ax[c] * precon[c] * z[c + 1];
            }
            if c + nx < n {
                t -= ay[c] * precon[c] * z[c + nx];
            }
            z[c] = t * precon[c];
        }
    };
    let apply_a = |x: &[f32], out: &mut [f32]| {
        for &c in &idx {
            let c = c as usize;
            let mut t = diag[c] * x[c];
            if c % nx > 0 {
                t += ax[c - 1] * x[c - 1];
            }
            if c % nx + 1 < nx {
                t += ax[c] * x[c + 1];
            }
            if c >= nx {
                t += ay[c - nx] * x[c - nx];
            }
            if c + nx < n {
                t += ay[c] * x[c + nx];
            }
            out[c] = t;
        }
    };
    let p = &mut mac.p;
    p.iter_mut().for_each(|x| *x = 0.0);
    let mut r = vec![0.0f32; n];
    for &c in &idx {
        r[c as usize] = rhs[c as usize];
    }
    let r0 = max_abs(&idx, &r);
    if r0 == 0.0 {
        return (0, 0.0);
    }
    let (mut z, mut q, mut sv) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
    apply_precon(&r, &mut z, &mut q);
    let mut search = z.clone();
    let mut sigma = dot(&idx, &z, &r);
    let mut resid = 1.0f32;
    for it in 0..s.pcg_max_iterations {
        apply_a(&search, &mut sv);
        let denom = dot(&idx, &sv, &search);
        if denom == 0.0 {
            return (it, resid);
        }
        let alpha = (sigma / denom) as f32;
        for &c in &idx {
            let c = c as usize;
            p[c] += alpha * search[c];
            r[c] -= alpha * sv[c];
        }
        resid = max_abs(&idx, &r) / r0;
        if resid <= s.pcg_tolerance {
            return (it + 1, resid);
        }
        apply_precon(&r, &mut z, &mut q);
        let sigma_new = dot(&idx, &z, &r);
        let beta = (sigma_new / sigma) as f32;
        for &c in &idx {
            let c = c as usize;
            search[c] = z[c] + beta * search[c];
        }
        sigma = sigma_new;
    }
    (s.pcg_max_iterations, resid)
}
