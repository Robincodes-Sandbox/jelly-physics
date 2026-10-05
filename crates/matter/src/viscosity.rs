//! Implicit viscosity for thick liquids (brief 5.3): backward Euler on each velocity component,
//! rho u* - dt div(mu grad u*) = rho u, solved with Jacobi-preconditioned conjugate gradients over the faces of
//! liquid whose viscosity passes `viscosity_min_pa_s`. Below that (water, brine, light oil) the grid's own
//! dissipation stands in and nothing is solved. Implicit because cooling lava runs to 10^4 Pa s and beyond, where an
//! explicit step would need thousands of substeps.
//!
//! Boundaries: a neighbour face on fixed terrain holds zero (no slip); a neighbour face outside the viscous liquid, or
//! past the grid's edge (always air: the grid has a margin), is left out (stress free, the cheap form of a free
//! surface; Batty and Bridson 2008 is the full one).
//! Scaling each row by the face density keeps the matrix symmetric when density varies.

use crate::grid::{Mac, MATTER, SOLID};
use jp_materials::MatterSettings;

/// One velocity component's faces: `w` by `h`, each with its viscosity (0 where inactive), density and wall flag.
struct Faces {
    w: usize,
    h: usize,
    mu: Vec<f32>,
    rho: Vec<f32>,
    wall: Vec<bool>,
}

/// Returns the most CG iterations either component took; 0 when no viscous liquid is present.
pub fn diffuse(mac: &mut Mac, dt: f32, s: &MatterSettings) -> u32 {
    let min = s.viscosity_min_pa_s;
    if !(0..mac.nx * mac.ny).any(|c| mac.cell[c] == MATTER && mac.viscosity_pa_s[c] >= min) {
        return 0;
    }
    let k = dt / (mac.h * mac.h);
    let (nx, ny) = (mac.nx, mac.ny);
    let cell_mu = |i: isize, j: isize| -> Option<f32> {
        (mac.kind(i, j) == MATTER).then(|| mac.viscosity_pa_s[j as usize * nx + i as usize])
    };
    // A face's viscosity is the mean over the matter cells beside it; its density comes from the transfer weights.
    let face = |a: (isize, isize), b: (isize, isize), m: f32, vol: f32| -> (f32, f32, bool) {
        let wall = mac.kind(a.0, a.1) == SOLID || mac.kind(b.0, b.1) == SOLID;
        let mu = match (cell_mu(a.0, a.1), cell_mu(b.0, b.1)) {
            (Some(x), Some(y)) => 0.5 * (x + y),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => 0.0,
        };
        let active = !wall && vol > 0.0 && mu >= min;
        (if active { mu } else { 0.0 }, if vol > 0.0 { m / vol } else { 0.0 }, wall)
    };
    let mut fu = Faces { w: nx + 1, h: ny, mu: vec![], rho: vec![], wall: vec![] };
    for j in 0..ny {
        for i in 0..=nx {
            let f = mac.ui(i, j);
            let (ii, jj) = (i as isize, j as isize);
            let (mu, rho, wall) = face((ii - 1, jj), (ii, jj), mac.um[f], mac.uvol[f]);
            fu.mu.push(mu);
            fu.rho.push(rho);
            fu.wall.push(wall);
        }
    }
    let mut fv = Faces { w: nx, h: ny + 1, mu: vec![], rho: vec![], wall: vec![] };
    for j in 0..=ny {
        for i in 0..nx {
            let f = mac.vi(i, j);
            let (ii, jj) = (i as isize, j as isize);
            let (mu, rho, wall) = face((ii, jj - 1), (ii, jj), mac.vm[f], mac.vvol[f]);
            fv.mu.push(mu);
            fv.rho.push(rho);
            fv.wall.push(wall);
        }
    }
    let a = solve(&fu, &mut mac.u, k, s);
    let b = solve(&fv, &mut mac.v, k, s);
    a.max(b)
}

fn solve(f: &Faces, vel: &mut [f32], k: f32, s: &MatterSettings) -> u32 {
    let ids: Vec<usize> = (0..f.w * f.h).filter(|&i| f.mu[i] > 0.0).collect();
    if ids.is_empty() {
        return 0;
    }
    let mut at = vec![u32::MAX; f.w * f.h];
    for (n, &i) in ids.iter().enumerate() {
        at[i] = n as u32;
    }
    // Rows: rho u_f + sum over neighbours of k mu_fn (u_f - u_n); a wall neighbour holds 0.
    let n = ids.len();
    let mut diag = vec![0.0f32; n];
    let mut off = vec![[(u32::MAX, 0.0f32); 4]; n];
    let mut b = vec![0.0f32; n];
    let mut x = vec![0.0f32; n];
    for (r, &i) in ids.iter().enumerate() {
        let (fi, fj) = (i % f.w, i / f.w);
        let neighbours = [
            (fi > 0).then(|| i - 1),
            (fi + 1 < f.w).then(|| i + 1),
            (fj > 0).then(|| i - f.w),
            (fj + 1 < f.h).then(|| i + f.w),
        ];
        diag[r] = f.rho[i];
        for (slot, nb) in neighbours.into_iter().enumerate() {
            let Some(g) = nb else { continue };
            if f.mu[g] > 0.0 {
                let c = k * 0.5 * (f.mu[i] + f.mu[g]);
                diag[r] += c;
                off[r][slot] = (at[g], c);
            } else if f.wall[g] {
                diag[r] += k * f.mu[i];
            }
        }
        b[r] = f.rho[i] * vel[i];
        x[r] = vel[i];
    }
    let iterations = cg(&diag, &off, &b, &mut x, s);
    for (r, &i) in ids.iter().enumerate() {
        vel[i] = x[r];
    }
    iterations
}

fn apply(diag: &[f32], off: &[[(u32, f32); 4]], x: &[f32], out: &mut [f32]) {
    for r in 0..diag.len() {
        let mut y = diag[r] * x[r];
        for &(g, c) in &off[r] {
            if g != u32::MAX {
                y -= c * x[g as usize];
            }
        }
        out[r] = y;
    }
}

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter().zip(b).fold(0.0f64, |s, (x, y)| s + f64::from(*x) * f64::from(*y))
}

/// Jacobi-preconditioned CG from the starting guess in `x`, to `viscosity_tolerance` of the max residual relative to
/// the right-hand side.
fn cg(diag: &[f32], off: &[[(u32, f32); 4]], b: &[f32], x: &mut [f32], s: &MatterSettings) -> u32 {
    let n = diag.len();
    let mut r = vec![0.0f32; n];
    apply(diag, off, x, &mut r);
    for i in 0..n {
        r[i] = b[i] - r[i];
    }
    let scale = b.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(f32::MIN_POSITIVE);
    let z: Vec<f32> = (0..n).map(|i| r[i] / diag[i]).collect();
    let mut d = z.clone();
    let mut sigma = dot(&z, &r);
    let mut ad = vec![0.0f32; n];
    for it in 0..s.viscosity_max_iterations {
        if r.iter().fold(0.0f32, |m, v| m.max(v.abs())) / scale <= s.viscosity_tolerance {
            return it;
        }
        apply(diag, off, &d, &mut ad);
        let den = dot(&d, &ad);
        if den == 0.0 {
            return it;
        }
        let alpha = (sigma / den) as f32;
        for i in 0..n {
            x[i] += alpha * d[i];
            r[i] -= alpha * ad[i];
        }
        let sigma_new = (0..n).fold(0.0f64, |acc, i| acc + f64::from(r[i] / diag[i]) * f64::from(r[i]));
        let beta = (sigma_new / sigma) as f32;
        for i in 0..n {
            d[i] = r[i] / diag[i] + beta * d[i];
        }
        sigma = sigma_new;
    }
    s.viscosity_max_iterations
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> MatterSettings {
        let mut s = jp_materials::Settings::builtin().map(|s| s.matter).expect("builtin settings");
        s.viscosity_tolerance = 1e-7;
        s
    }

    #[test]
    fn a_shear_layer_matches_the_discrete_wall_solution() {
        // A column of 30 faces over a wall face, all moving at 1: one step slows the face beside the wall most, the
        // profile rises monotonically away from it, and the far end barely moves.
        let n = 31;
        let mut mu = vec![100.0; n];
        mu[0] = 0.0;
        let mut wall = vec![false; n];
        wall[0] = true;
        let f = Faces { w: 1, h: n, mu, rho: vec![1000.0; n], wall };
        let mut u = vec![1.0f32; n];
        u[0] = 0.0;
        solve(&f, &mut u, 1.0, &settings());
        // The discrete semi-infinite answer: u_j = 1 - r^j, r the smaller root of a r^2 - (1 + 2a) r + a = 0, a = 0.1.
        let a = 0.1f32;
        let r = ((1.0 + 2.0 * a) - ((1.0 + 2.0 * a) * (1.0 + 2.0 * a) - 4.0 * a * a).sqrt()) / (2.0 * a);
        assert!((u[1] - (1.0 - r)).abs() < 1e-5 && (u[2] - (1.0 - r * r)).abs() < 1e-5, "{u:?} r {r}");
        assert!(u[1..].windows(2).all(|w| w[0] <= w[1] + 1e-6), "{u:?}");
        assert!((u[n - 1] - 1.0).abs() < 1e-3, "{u:?}");
    }

    #[test]
    fn a_uniform_flow_away_from_walls_is_unchanged() {
        let n = 30;
        let f = Faces { w: 6, h: 5, mu: vec![300.0; n], rho: vec![2700.0; n], wall: vec![false; n] };
        let mut u = vec![0.7f32; n];
        solve(&f, &mut u, 1.0, &settings());
        assert!(u.iter().all(|x| (x - 0.7).abs() < 1e-5), "{u:?}");
    }
}
