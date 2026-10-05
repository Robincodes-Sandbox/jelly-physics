//! Frictional yield for grains on the incompressible solver (Zhu and Bridson 2005, candidate A of brief 5.4).
//!
//! After the projection, each granular cell compares the stress that would stop its deformation this step,
//! sigma_rigid = -rho h^2 D / dt, with the Drucker-Prager limit sqrt(3) sin(phi) p + c. Under the limit the cell is
//! rigid; connected rigid cells move as one rigid group, and a group that rests on a solid stops. Over the limit the
//! cell slides, with a stress of the limit's size opposing its shear.
//!
//! Simplifications for the scale spike, to be settled in the granular spike: the sliding stress is applied
//! explicitly and capped at a fifth of the rigid stress for stability; a rigid group touching fixed terrain is
//! stopped rather than fitted; friction against terrain is Coulomb on the boundary cells, with the cell pressure as
//! the normal stress.

use crate::grid::{Mac, MATTER, SOLID};
use jp_base::dmath::sqrt;

const SQRT3: f32 = 1.732_050_8;
const SLIDE_CAP: f32 = 0.2;

pub fn friction(mac: &mut Mac, dt: f32) {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    let n = nx * ny;
    if !(0..n).any(|c| mac.granular[c] && mac.cell[c] == MATTER) {
        return;
    }
    let mut sxx = vec![0.0f32; n];
    let mut sxy = vec![0.0f32; n];
    let mut rigid = vec![false; n];
    let uc = |m: &Mac, i: usize, j: usize| 0.5 * (m.u[m.ui(i, j)] + m.u[m.ui(i + 1, j)]);
    let vc = |m: &Mac, i: usize, j: usize| 0.5 * (m.v[m.vi(i, j)] + m.v[m.vi(i, j + 1)]);
    for j in 0..ny {
        for i in 0..nx {
            let c = mac.ci(i, j);
            if !(mac.granular[c] && mac.cell[c] == MATTER) {
                continue;
            }
            let dudx = (mac.u[mac.ui(i + 1, j)] - mac.u[mac.ui(i, j)]) / h;
            let dvdy = (mac.v[mac.vi(i, j + 1)] - mac.v[mac.vi(i, j)]) / h;
            let (j0, j1) = (j.saturating_sub(1), (j + 1).min(ny - 1));
            let (i0, i1) = (i.saturating_sub(1), (i + 1).min(nx - 1));
            let dudy = (uc(mac, i, j1) - uc(mac, i, j0)) / (h * (j1 - j0).max(1) as f32);
            let dvdx = (vc(mac, i1, j) - vc(mac, i0, j)) / (h * (i1 - i0).max(1) as f32);
            // Deviatoric strain rate in 2D: dxx = -dyy.
            let dxx = 0.5 * (dudx - dvdy);
            let dxy = 0.5 * (dudy + dvdx);
            let norm = sqrt(2.0 * dxx * dxx + 2.0 * dxy * dxy);
            let rho = mac.rho[c];
            let rigid_stress = rho * h * h / dt * norm;
            let limit = SQRT3 * mac.sin_phi[c] * mac.p[c].max(0.0) + mac.cohesion_pa[c];
            // Without confining pressure or cohesion a grain has no strength, however little it deforms: a stream in
            // free fall must not lock to the heap below it.
            if limit > 0.0 && rigid_stress < limit {
                rigid[c] = true;
            } else if norm > 0.0 {
                let mag = limit.min(SLIDE_CAP * rigid_stress) / norm;
                sxx[c] = -mag * dxx;
                sxy[c] = -mag * dxy;
            }
        }
    }
    // Shear stress at a corner (i, j) is the mean of the four cells around it.
    let corner = |i: usize, j: usize| -> f32 {
        let mut s = 0.0f32;
        for (a, b) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)] {
            if i + a >= 1 && j + b >= 1 && i + a - 1 < nx && j + b - 1 < ny {
                s += sxy[(j + b - 1) * nx + i + a - 1];
            }
        }
        0.25 * s
    };
    for j in 0..ny {
        for i in 1..nx {
            let (l, r) = (mac.ci(i - 1, j), mac.ci(i, j));
            if !(mac.granular[l] || mac.granular[r]) || mac.cell[l] == SOLID || mac.cell[r] == SOLID {
                continue;
            }
            let rho = mac.rho[l].max(mac.rho[r]);
            let force = (sxx[r] - sxx[l]) / h + (corner(i, j + 1) - corner(i, j)) / h;
            let f = mac.ui(i, j);
            mac.u[f] += dt / rho * force;
        }
    }
    for j in 1..ny {
        for i in 0..nx {
            let (b, t) = (mac.ci(i, j - 1), mac.ci(i, j));
            if !(mac.granular[b] || mac.granular[t]) || mac.cell[b] == SOLID || mac.cell[t] == SOLID {
                continue;
            }
            let rho = mac.rho[b].max(mac.rho[t]);
            // syy = -sxx for a deviatoric stress.
            let force = (-sxx[t] + sxx[b]) / h + (corner(i + 1, j) - corner(i, j)) / h;
            let f = mac.vi(i, j);
            mac.v[f] += dt / rho * force;
        }
    }
    wall_friction(mac, dt);
    rigid_groups(mac, &rigid);
}

/// Coulomb friction where grains touch fixed terrain: the tangential velocity loses at most tan(phi) times the
/// normal stress, taken as the cell's pressure, per unit mass and area over the step.
fn wall_friction(mac: &mut Mac, dt: f32) {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    let slow = |x: f32, by: f32| if x > by { x - by } else if x < -by { x + by } else { 0.0 };
    for j in 0..ny {
        for i in 0..nx {
            let c = mac.ci(i, j);
            if !(mac.granular[c] && mac.cell[c] == MATTER) || mac.rho[c] <= 0.0 {
                continue;
            }
            let sp = mac.sin_phi[c];
            let mu = sp / sqrt(1.0 - sp * sp);
            let dv = dt * mu * mac.p[c].max(0.0) / (mac.rho[c] * h);
            let (ii, jj) = (i as isize, j as isize);
            if mac.kind(ii, jj - 1) == SOLID || mac.kind(ii, jj + 1) == SOLID {
                for f in [mac.ui(i, j), mac.ui(i + 1, j)] {
                    mac.u[f] = slow(mac.u[f], dv);
                }
            }
            if mac.kind(ii - 1, jj) == SOLID || mac.kind(ii + 1, jj) == SOLID {
                for f in [mac.vi(i, j), mac.vi(i, j + 1)] {
                    mac.v[f] = slow(mac.v[f], dv);
                }
            }
        }
    }
}

/// Connected rigid cells move as one: stopped if any touches a solid, else given their best-fit rigid motion.
fn rigid_groups(mac: &mut Mac, rigid: &[bool]) {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    let mut seen = vec![false; nx * ny];
    let mut stack = Vec::new();
    let mut group = Vec::new();
    for start in 0..nx * ny {
        if !rigid[start] || seen[start] {
            continue;
        }
        group.clear();
        stack.push(start);
        seen[start] = true;
        let mut grounded = false;
        while let Some(c) = stack.pop() {
            group.push(c);
            let (i, j) = ((c % nx) as isize, (c / nx) as isize);
            for (di, dj) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i + di, j + dj);
                if mac.kind(a, b) == SOLID {
                    grounded = true;
                }
                if a >= 0 && b >= 0 && (a as usize) < nx && (b as usize) < ny {
                    let nb = b as usize * nx + a as usize;
                    if rigid[nb] && !seen[nb] {
                        seen[nb] = true;
                        stack.push(nb);
                    }
                }
            }
        }
        group.sort_unstable();
        let (mut vx, mut vy, mut wsum, mut cx, mut cy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        if !grounded {
            for &c in &group {
                let (i, j) = (c % nx, c / nx);
                vx += 0.5 * (mac.u[mac.ui(i, j)] + mac.u[mac.ui(i + 1, j)]);
                vy += 0.5 * (mac.v[mac.vi(i, j)] + mac.v[mac.vi(i, j + 1)]);
                cx += i as f32 + 0.5;
                cy += j as f32 + 0.5;
            }
            let k = group.len() as f32;
            (vx, vy, cx, cy) = (vx / k, vy / k, cx / k, cy / k);
            let (mut num, mut den) = (0.0f32, 0.0f32);
            for &c in &group {
                let (i, j) = (c % nx, c / nx);
                let (rx, ry) = ((i as f32 + 0.5 - cx) * h, (j as f32 + 0.5 - cy) * h);
                let u = 0.5 * (mac.u[mac.ui(i, j)] + mac.u[mac.ui(i + 1, j)]);
                let v = 0.5 * (mac.v[mac.vi(i, j)] + mac.v[mac.vi(i, j + 1)]);
                num += rx * v - ry * u;
                den += rx * rx + ry * ry;
            }
            wsum = if den > 0.0 { num / den } else { 0.0 };
        }
        for &c in &group {
            let (i, j) = (c % nx, c / nx);
            for (fi, fj) in [(i, j), (i + 1, j)] {
                let y = (fj as f32 + 0.5 - cy) * h;
                let f = mac.ui(fi, fj);
                mac.u[f] = if grounded { 0.0 } else { vx - wsum * y };
            }
            for (fi, fj) in [(i, j), (i, j + 1)] {
                let x = (fi as f32 + 0.5 - cx) * h;
                let f = mac.vi(fi, fj);
                mac.v[f] = if grounded { 0.0 } else { vy + wsum * x };
            }
        }
    }
}
