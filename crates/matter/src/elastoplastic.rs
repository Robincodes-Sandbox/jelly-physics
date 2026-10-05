//! Candidate B of brief 5.4: elastoplastic grains (Klar et al. 2016) with the MLS-MPM transfer (Hu et al. 2018), on
//! the same staggered grid and APIC transfers as the liquid.
//!
//! Each grain particle carries an elastic deformation gradient F_E. Its Kirchhoff stress comes from a Hencky (log)
//! strain energy, tau = U (2 mu e + lambda tr(e) I) U^T with F_E = U exp(e) V^T. The stress enters the grid as a
//! shift of the particle's affine terms, c -= dt (4 / h^2) tau / rho_0, which is the MLS-MPM force with V_0 = m / rho_0.
//! After G2P, F_E = (I + dt C) F_E, and its log strain is returned to the Drucker-Prager cone: pulled apart, the grain
//! relaxes fully (it carries no tension); sheared past the cone, the deviatoric strain shrinks onto it. The volume a
//! grain gains by separating is stored and spent first when it is compressed again, so heaps pack instead of keeping
//! the gaps they fell with.
//!
//! Grain cells take no part in the pressure projection: their pressure is their elastic stress.

use jp_base::dmath::{exp, ln, sin, sqrt, DEG};
use jp_materials::{Family, MaterialId, Table};
use jp_world::Particles;

use crate::grid::{Mac, SOLID};

/// Singular values are kept in this range before the log: grains never invert, and a clamp keeps a bad step finite.
const SIGMA_MIN: f32 = 0.05;
const SIGMA_MAX: f32 = 20.0;

#[derive(Clone, Copy, Debug)]
pub struct Lame {
    mu: f32,
    lambda: f32,
    /// Drucker-Prager cone slope, sqrt(2/3) 2 sin(phi) / (3 - sin(phi)).
    alpha: f32,
    rho0: f32,
    /// Speed of the pressure wave, sqrt((lambda + 2 mu) / rho), which bounds the explicit step.
    wave_m_s: f32,
}

/// Lame constants per material id; `None` for anything that is not an elastoplastic grain.
pub fn lame(table: &Table) -> Vec<Option<Lame>> {
    (0..=table.len())
        .map(|id| {
            let m = table.get(MaterialId(id as u16))?;
            if m.family != Family::Granular || m.youngs_modulus_pa <= 0.0 {
                return None;
            }
            let (e, nu) = (m.youngs_modulus_pa, m.poisson_ratio);
            let mu = e / (2.0 * (1.0 + nu));
            let lambda = e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
            let sp = sin(m.friction_angle_deg * DEG);
            let alpha = sqrt(2.0 / 3.0) * 2.0 * sp / (3.0 - sp);
            let rho0 = m.density_kg_m3;
            Some(Lame { mu, lambda, alpha, rho0, wave_m_s: sqrt((lambda + 2.0 * mu) / rho0) })
        })
        .collect()
}

/// The fastest elastic wave among the materials present, if any are elastoplastic grains.
pub fn wave_speed(p: &Particles, lame: &[Option<Lame>]) -> Option<f32> {
    let mut seen = vec![false; lame.len()];
    for &m in &p.material {
        if let Some(s) = seen.get_mut(m as usize) {
            *s = true;
        }
    }
    let speeds = lame.iter().zip(&seen).filter(|(_, s)| **s).filter_map(|(l, _)| l.map(|l| l.wave_m_s));
    speeds.fold(None, |a: Option<f32>, w| Some(a.map_or(w, |a| a.max(w))))
}

/// 2 x 2 SVD with only sqrt: F = R S (polar), then S = W diag(s) W^T by one Jacobi rotation. Returns (U, s, V) with
/// F = U diag(s) V^T, U and V rotations, matrices row-major.
pub fn svd(f: [f32; 4]) -> ([f32; 4], [f32; 2], [f32; 4]) {
    let [a, b, c, d] = f;
    let (x, y) = (a + d, c - b);
    let r = sqrt(x * x + y * y);
    let (cr, sr) = if r > 0.0 { (x / r, y / r) } else { (1.0, 0.0) };
    // S = R^T F, symmetric.
    let s00 = cr * a + sr * c;
    let s01 = 0.5 * ((cr * b + sr * d) + (-sr * a + cr * c));
    let s11 = -sr * b + cr * d;
    let (cv, sv, e0, e1) = if s01 == 0.0 {
        (1.0, 0.0, s00, s11)
    } else {
        let tau = (s11 - s00) / (2.0 * s01);
        let t = if tau >= 0.0 { 1.0 / (tau + sqrt(1.0 + tau * tau)) } else { -1.0 / (-tau + sqrt(1.0 + tau * tau)) };
        let cv = 1.0 / sqrt(1.0 + t * t);
        (cv, t * cv, s00 - t * s01, s11 + t * s01)
    };
    // W = [[cv, sv], [-sv, cv]]; U = R W.
    let v = [cv, sv, -sv, cv];
    let u = [cr * cv + sr * sv, cr * sv - sr * cv, sr * cv - cr * sv, sr * sv + cr * cv];
    (u, [e0, e1], v)
}

fn log_strain(s: [f32; 2]) -> [f32; 2] {
    [ln(s[0].clamp(SIGMA_MIN, SIGMA_MAX)), ln(s[1].clamp(SIGMA_MIN, SIGMA_MAX))]
}

/// Per particle, the shift of (cux, cuy, cvx, cvy) that carries its stress into P2G this substep; zero for
/// everything that is not an elastoplastic grain.
pub fn stress_shift(p: &Particles, lame: &[Option<Lame>], dt: f32, h: f32, out: &mut Vec<[f32; 4]>) {
    out.clear();
    out.resize(p.len(), [0.0; 4]);
    for (k, o) in out.iter_mut().enumerate() {
        let Some(Some(l)) = lame.get(p.material[k] as usize) else { continue };
        let (u, s, _) = svd([p.fe_xx[k], p.fe_xy[k], p.fe_yx[k], p.fe_yy[k]]);
        let e = log_strain(s);
        let tr = e[0] + e[1];
        let (t0, t1) = (2.0 * l.mu * e[0] + l.lambda * tr, 2.0 * l.mu * e[1] + l.lambda * tr);
        // tau = U diag(t) U^T
        let txx = u[0] * u[0] * t0 + u[1] * u[1] * t1;
        let txy = u[0] * u[2] * t0 + u[1] * u[3] * t1;
        let tyy = u[2] * u[2] * t0 + u[3] * u[3] * t1;
        let kappa = dt * 4.0 / (h * h * l.rho0);
        *o = [-kappa * txx, -kappa * txy, -kappa * txy, -kappa * tyy];
    }
}

/// F_E = (I + dt C) F_E, then the return mapping to the Drucker-Prager cone.
pub fn deform(p: &mut Particles, lame: &[Option<Lame>], dt: f32) {
    for k in 0..p.len() {
        let Some(Some(l)) = lame.get(p.material[k] as usize) else { continue };
        let (gxx, gxy, gyx, gyy) = (1.0 + dt * p.cux[k], dt * p.cuy[k], dt * p.cvx[k], 1.0 + dt * p.cvy[k]);
        let (a, b, c, d) = (p.fe_xx[k], p.fe_xy[k], p.fe_yx[k], p.fe_yy[k]);
        let f = [gxx * a + gxy * c, gxx * b + gxy * d, gyx * a + gyy * c, gyx * b + gyy * d];
        let (u, s, v) = svd(f);
        // Volume correction (Tampubolon et al. 2017): the stored dilation counts as stretch, so a grain compresses
        // freely back to its packed volume; whatever the return mapping removes from the trace is stored again.
        let raw = log_strain(s);
        let half = 0.5 * p.dilation[k];
        let e = project([raw[0] + half, raw[1] + half], l);
        p.dilation[k] += (raw[0] + raw[1]) - (e[0] + e[1]);
        let (s0, s1) = (exp(e[0]), exp(e[1]));
        // F = U diag(s) V^T
        p.fe_xx[k] = u[0] * s0 * v[0] + u[1] * s1 * v[1];
        p.fe_xy[k] = u[0] * s0 * v[2] + u[1] * s1 * v[3];
        p.fe_yx[k] = u[2] * s0 * v[0] + u[3] * s1 * v[1];
        p.fe_yy[k] = u[2] * s0 * v[2] + u[3] * s1 * v[3];
    }
}

/// Coulomb friction where grain cells meet fixed terrain, as an impulse: before the walls take the normal velocity
/// away, each tangential face beside the wall loses at most tan(phi) times the normal speed into it. A face shared by
/// two cells takes the larger bound once. Gravity alone gives the weight's friction, mu g dt per substep; stress
/// pressed into the floor through P2G gives a heap's.
pub fn boundary_friction(mac: &mut Mac) {
    let (nx, ny) = (mac.nx, mac.ny);
    let mut ub = vec![0.0f32; mac.u.len()];
    let mut vb = vec![0.0f32; mac.v.len()];
    for j in 0..ny {
        for i in 0..nx {
            let c = mac.ci(i, j);
            if !mac.granular[c] || mac.cell[c] == SOLID {
                continue;
            }
            let sp = mac.sin_phi[c];
            let mu = sp / sqrt(1.0 - sp * sp);
            let (ii, jj) = (i as isize, j as isize);
            let mut into_y = 0.0f32;
            if mac.kind(ii, jj - 1) == SOLID {
                into_y = into_y.max(-mac.v[mac.vi(i, j)]);
            }
            if mac.kind(ii, jj + 1) == SOLID {
                into_y = into_y.max(mac.v[mac.vi(i, j + 1)]);
            }
            let mut into_x = 0.0f32;
            if mac.kind(ii - 1, jj) == SOLID {
                into_x = into_x.max(-mac.u[mac.ui(i, j)]);
            }
            if mac.kind(ii + 1, jj) == SOLID {
                into_x = into_x.max(mac.u[mac.ui(i + 1, j)]);
            }
            for f in [mac.ui(i, j), mac.ui(i + 1, j)] {
                ub[f] = ub[f].max(mu * into_y);
            }
            for f in [mac.vi(i, j), mac.vi(i, j + 1)] {
                vb[f] = vb[f].max(mu * into_x);
            }
        }
    }
    let slow = |x: f32, by: f32| if x > by { x - by } else if x < -by { x + by } else { 0.0 };
    for (x, &b) in mac.u.iter_mut().zip(&ub) {
        if b > 0.0 {
            *x = slow(*x, b);
        }
    }
    for (x, &b) in mac.v.iter_mut().zip(&vb) {
        if b > 0.0 {
            *x = slow(*x, b);
        }
    }
}

/// Klar et al. 2016, section 7.3, in two dimensions.
fn project(e: [f32; 2], l: &Lame) -> [f32; 2] {
    let tr = e[0] + e[1];
    if tr >= 0.0 {
        return [0.0, 0.0];
    }
    let (d0, d1) = (e[0] - 0.5 * tr, e[1] - 0.5 * tr);
    let n = sqrt(d0 * d0 + d1 * d1);
    if n == 0.0 {
        return e;
    }
    let dgamma = n + (2.0 * l.lambda + 2.0 * l.mu) / (2.0 * l.mu) * tr * l.alpha;
    if dgamma <= 0.0 {
        return e;
    }
    [e[0] - dgamma * d0 / n, e[1] - dgamma * d1 / n]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
        [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]]
    }

    #[test]
    fn svd_reconstructs_and_is_orthonormal() {
        let cases = [[1.0, 0.0, 0.0, 1.0], [1.1, 0.2, -0.3, 0.9], [0.8, 0.0, 0.0, 1.3], [2.0, 1.0, 1.0, 2.0], [0.5, -0.7, 0.4, 1.2]];
        for f in cases {
            let (u, s, v) = svd(f);
            let us = [u[0] * s[0], u[1] * s[1], u[2] * s[0], u[3] * s[1]];
            let back = mul(us, [v[0], v[2], v[1], v[3]]);
            for i in 0..4 {
                assert!((back[i] - f[i]).abs() < 1e-5, "{f:?} -> {back:?}");
            }
            for m in [u, v] {
                let mtm = mul([m[0], m[2], m[1], m[3]], m);
                assert!((mtm[0] - 1.0).abs() < 1e-5 && mtm[1].abs() < 1e-5 && (mtm[3] - 1.0).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_cone_frees_tension_and_caps_shear() {
        let l = Lame { mu: 1.0e6, lambda: 1.0e6, alpha: 0.5, rho0: 1600.0, wave_m_s: 0.0 };
        assert_eq!(project([0.01, 0.0], &l), [0.0, 0.0]);
        // Under compression with little shear: elastic, unchanged.
        let e = [-0.01, -0.012];
        assert_eq!(project(e, &l), e);
        // Pure shear at light compression: pulled back onto the cone, trace kept.
        let p = project([0.05, -0.06], &l);
        assert!((p[0] + p[1] - (-0.01)).abs() < 1e-6);
        let dev = 0.5 * (p[0] - p[1]).abs() * sqrt(2.0);
        assert!(dev < 0.05 * sqrt(2.0));
    }
}
