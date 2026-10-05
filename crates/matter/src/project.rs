//! Variable-density pressure projection with MIC(0)-preconditioned conjugate gradient (Bridson 2015, ch. 5).
//! Free surfaces take p = 0 one cell out (ghost-fluid theta = 1; the fractional theta is a liquid-spike item).
//! Over-full cells are relieved by a second solve on the same matrix whose result moves particles but never
//! enters their velocity, so the correction cannot add kinetic energy (after Kugelstadt et al. 2019).

use crate::grid::{Mac, AIR, MATTER, SOLID};
use crate::multigrid::Multigrid;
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
    let r = pcg(mac, &diag, &ax, &ay, &rhs, s, s.pcg_max_iterations);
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
            let (i, j) = ((c % nx) as isize, (c / nx) as isize);
            let enclosed = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|&(a, b)| mac.kind(i + a, j + b) != AIR);
            if mac.cell[c] == MATTER && (mac.occupancy[c] > 1.0 || enclosed) {
                rhs[c] = s.density_correction * (mac.occupancy[c] - 1.0) / dt;
                any = true;
            }
        }
        if any {
            // The pressure stays in `mac.p` for the friction step; the correction's potential is scratch.
            let pressure = mac.p.clone();
            // A positional nudge, not a constraint: a few iterations move it most of the way, and the next substep
            // sees what is left. The reported solve stays the pressure solve's.
            pcg(mac, &diag, &ax, &ay, &rhs, s, s.correction_max_iterations);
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

fn dot(runs: &[(usize, usize)], a: &[f32], b: &[f32]) -> f64 {
    let mut s = 0.0f64;
    for &(i, e) in runs {
        for (x, y) in a[i..e].iter().zip(&b[i..e]) {
            s += f64::from(*x) * f64::from(*y);
        }
    }
    s
}

fn max_abs(runs: &[(usize, usize)], a: &[f32]) -> f32 {
    runs.iter().fold(0.0f32, |m, &(i, e)| a[i..e].iter().fold(m, |m, x| m.max(x.abs())))
}

/// Solves A p = rhs over MATTER cells with conjugate gradients, preconditioned by a multigrid cycle (ADR 0008); p is
/// left in `mac.p`. Vectors are the multigrid's padded fine level and only matter cells are visited, in index
/// order; every other entry stays zero, which is what the neighbour terms rely on.
fn pcg(mac: &mut Mac, diag: &[f32], ax: &[f32], ay: &[f32], rhs: &[f32], s: &MatterSettings, max_iterations: u32) -> (u32, f32) {
    let (nx, n) = (mac.nx, mac.nx * mac.ny);
    let idx: Vec<u32> = (0..n as u32).filter(|&c| mac.cell[c as usize] == MATTER).collect();
    mac.p.iter_mut().for_each(|x| *x = 0.0);
    let mut mg = Multigrid::build(nx, mac.ny, diag, ax, ay, &idx, s);
    let (len, pad) = (mg.len(), mg.pad());
    let runs: Vec<(usize, usize)> = mg.runs().iter().map(|&(a, e)| (a as usize, e as usize)).collect();
    let mut r = vec![0.0f32; len];
    for &(a, e) in &runs {
        r[a..e].copy_from_slice(&rhs[a - pad..e - pad]);
    }
    let r0 = max_abs(&runs, &r);
    if r0 == 0.0 {
        return (0, 0.0);
    }
    let (mut p, mut z, mut sv) = (vec![0.0f32; len], vec![0.0f32; len], vec![0.0f32; len]);
    mg.precondition(&r, &mut z);
    let mut search = z.clone();
    let mut sigma = dot(&runs, &z, &r);
    let mut out = (max_iterations, 1.0f32);
    for it in 0..max_iterations {
        mg.apply_a(&search, &mut sv);
        let denom = dot(&runs, &sv, &search);
        if denom == 0.0 {
            out.0 = it;
            break;
        }
        let alpha = (sigma / denom) as f32;
        for &(a, e) in &runs {
            for (pk, sk) in p[a..e].iter_mut().zip(&search[a..e]) {
                *pk += alpha * sk;
            }
            for (rk, vk) in r[a..e].iter_mut().zip(&sv[a..e]) {
                *rk -= alpha * vk;
            }
        }
        out.1 = max_abs(&runs, &r) / r0;
        if out.1 <= s.pcg_tolerance {
            out.0 = it + 1;
            break;
        }
        mg.precondition(&r, &mut z);
        let sigma_new = dot(&runs, &z, &r);
        let beta = (sigma_new / sigma) as f32;
        for &(a, e) in &runs {
            for (sk, zk) in search[a..e].iter_mut().zip(&z[a..e]) {
                *sk = zk + beta * *sk;
            }
        }
        sigma = sigma_new;
    }
    for &(a, e) in &runs {
        mac.p[a - pad..e - pad].copy_from_slice(&p[a..e]);
    }
    out
}
