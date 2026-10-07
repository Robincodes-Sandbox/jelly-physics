//! One sampled tick read off the probe and the particles: per cell the forces per unit mass, pressure, velocity,
//! vorticity and the hydrostatic pressure from the water above; over the body the wall forces, momentum, energies and
//! the strain and vorticity integrals that set the dissipation.

use jp_matter::Probe;
use jp_sim::Sim;

pub struct Frame {
    pub t_s: f64,
    pub w: usize,
    pub h: usize,
    /// Cell size, m.
    pub cell_m: f64,
    /// -1 terrain, 0 air, otherwise the cell's fill (1 is rest density).
    pub fill: Vec<f32>,
    pub p_pa: Vec<f32>,
    /// Hydrostatic pressure from the column of matter over the cell's centre; NaN where there is none.
    pub p_hydro_pa: Vec<f32>,
    pub vel: Vec<[f32; 2]>,
    /// Forces per unit mass, m/s^2: the pressure gradient, the walls, viscosity, and the particles' own change of
    /// velocity over the tick (Du/Dt as the particles see it; NaN where no particle started in the cell).
    pub a_press: Vec<[f32; 2]>,
    pub a_walls: Vec<[f32; 2]>,
    pub a_visc: Vec<[f32; 2]>,
    pub a_part: Vec<[f32; 2]>,
    pub div: Vec<f32>,
    pub omega: Vec<f32>,
    /// Over the body: force on the terrain, N, total and split by the side it acts on.
    pub wall_n: [f64; 2],
    pub floor_n: f64,
    pub left_n: f64,
    pub right_n: f64,
    /// The particles' momentum change over the tick's matter step over its length, N.
    pub dp_dt_n: [f64; 2],
    pub mass_kg: f64,
    pub ke_j: f64,
    pub pe_j: f64,
    pub n: usize,
    /// The integrals of 2 S:S and of omega^2 over the matter, times the slab's thickness: m^3/s^2.
    pub strain2: f64,
    pub enstrophy: f64,
    /// The fastest cell, m/s.
    pub vmax: f64,
}

impl Frame {
    pub fn is_matter(&self, c: usize) -> bool {
        self.fill[c] > 0.0
    }

    pub fn idx(&self, i: usize, j: usize) -> usize {
        j * self.w + i
    }
}

fn nan2() -> [f32; 2] {
    [f32::NAN, f32::NAN]
}

pub fn read(pr: &Probe, sim: &Sim, t_s: f64, rho: f32) -> Frame {
    let (w, h) = (pr.w, pr.h);
    let s = sim.settings.pixel_size_m;
    let g = sim.settings.gravity_m_s2;
    let hc = 2.0 * s;
    let n = w * h;
    let mut f = Frame {
        t_s,
        w,
        h,
        cell_m: f64::from(hc),
        fill: vec![0.0; n],
        p_pa: vec![f32::NAN; n],
        p_hydro_pa: vec![f32::NAN; n],
        vel: vec![nan2(); n],
        a_press: vec![nan2(); n],
        a_walls: vec![nan2(); n],
        a_visc: vec![nan2(); n],
        a_part: vec![nan2(); n],
        div: vec![f32::NAN; n],
        omega: vec![f32::NAN; n],
        wall_n: [0.0; 2],
        floor_n: 0.0,
        left_n: 0.0,
        right_n: 0.0,
        dp_dt_n: [0.0; 2],
        mass_kg: 0.0,
        ke_j: 0.0,
        pe_j: 0.0,
        n: 0,
        strain2: 0.0,
        enstrophy: 0.0,
        vmax: 0.0,
    };
    let per = |v: [f32; 2], t: f32| [v[0] / t, v[1] / t];
    for c in 0..n {
        let (i, j) = ((c % w) as i32, (c / w) as i32);
        let (px, py) = (2 * (pr.x0 + i), 2 * (pr.y0 + j));
        let solid = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|&&(a, b)| sim.world.material_at(px + a, py + b).0 != 0).count() >= 2;
        let t = pr.t_s[c];
        if t > 0.0 {
            f.fill[c] = (pr.fill[c] / t).max(1e-3);
            f.p_pa[c] = pr.p_pa[c] / t;
            f.vel[c] = per(pr.vel[c], t);
            f.a_press[c] = per(pr.dv[jp_matter::probe::PRESSURE][c], t);
            f.a_walls[c] = per(pr.dv[jp_matter::probe::WALLS][c], t);
            f.a_visc[c] = per(pr.dv[jp_matter::probe::VISCOSITY][c], t);
            f.div[c] = pr.div[c] / t;
            f.vmax = f.vmax.max(f64::from(f.vel[c][0].hypot(f.vel[c][1])));
        } else if solid || pr.kind[c] == 2 {
            f.fill[c] = -1.0;
        }
        if pr.np[c] > 0 {
            let k = pr.np[c] as f32 * pr.dt_s;
            f.a_part[c] = [pr.dvp[c][0] / k, pr.dvp[c][1] / k];
        }
        let fw = [f64::from(pr.wall[c][0]) / f64::from(pr.dt_s), f64::from(pr.wall[c][1]) / f64::from(pr.dt_s)];
        f.wall_n[0] += fw[0];
        f.wall_n[1] += fw[1];
        if fw[1] < 0.0 {
            f.floor_n -= fw[1];
        }
        if fw[0] < 0.0 {
            f.left_n -= fw[0];
        } else {
            f.right_n += fw[0];
        }
    }
    hydrostatic(&mut f, rho, g);
    derivatives(&mut f, s);
    let p = &sim.world.particles;
    let (mut m, mut dvx, mut dvy) = (0f64, 0f64, 0f64);
    for k in 0..p.len() {
        let mk = f64::from(p.mass_kg[k]);
        m += mk;
        f.ke_j += 0.5 * mk * f64::from(p.vx_m_s[k] * p.vx_m_s[k] + p.vy_m_s[k] * p.vy_m_s[k]);
        f.pe_j += mk * f64::from(g) * f64::from(p.y_m[k]);
    }
    for c in 0..n {
        dvx += f64::from(pr.dvp[c][0]);
        dvy += f64::from(pr.dvp[c][1]);
    }
    let mean = if p.is_empty() { 0.0 } else { m / p.len() as f64 };
    f.dp_dt_n = [mean * dvx / f64::from(pr.dt_s), mean * dvy / f64::from(pr.dt_s)];
    (f.mass_kg, f.n) = (m, p.len());
    f
}

/// Each matter cell's depth under the top of its column's run of matter, as rho g d. The top is the run's highest
/// cell's bottom plus its fill (capped at a cell).
fn hydrostatic(f: &mut Frame, rho: f32, g: f32) {
    let hc = f.cell_m as f32;
    for i in 0..f.w {
        let mut top = f32::NAN;
        for j in (0..f.h).rev() {
            let c = f.idx(i, j);
            if !f.is_matter(c) {
                top = f32::NAN;
                continue;
            }
            if top.is_nan() {
                top = (j as f32 + f.fill[c].min(1.0)) * hc;
            }
            f.p_hydro_pa[c] = rho * g * (top - (j as f32 + 0.5) * hc).max(0.0);
        }
    }
}

/// Vorticity and strain at cell centres by central differences where both neighbours are matter, one-sided where
/// one is; the integrals over the slab, which is a pixel thick.
fn derivatives(f: &mut Frame, s: f32) {
    let hc = f.cell_m as f32;
    let (w, h) = (f.w, f.h);
    let d = |f: &Frame, c: usize, a: Option<usize>, b: Option<usize>, k: usize| -> f32 {
        let ok = |x: Option<usize>| x.filter(|&x| f.is_matter(x));
        match (ok(a), ok(b)) {
            (Some(a), Some(b)) => (f.vel[b][k] - f.vel[a][k]) / (2.0 * hc),
            (Some(a), None) => (f.vel[c][k] - f.vel[a][k]) / hc,
            (None, Some(b)) => (f.vel[b][k] - f.vel[c][k]) / hc,
            (None, None) => 0.0,
        }
    };
    let area = f64::from(hc * hc * s);
    for j in 0..h {
        for i in 0..w {
            let c = j * w + i;
            if !f.is_matter(c) {
                continue;
            }
            let l = (i > 0).then(|| c - 1);
            let r = (i + 1 < w).then(|| c + 1);
            let b = (j > 0).then(|| c - w);
            let t = (j + 1 < h).then(|| c + w);
            let (ux, uy, vx, vy) = (d(f, c, l, r, 0), d(f, c, b, t, 0), d(f, c, l, r, 1), d(f, c, b, t, 1));
            f.omega[c] = vx - uy;
            let ss = ux * ux + vy * vy + 0.5 * (uy + vx) * (uy + vx);
            f.strain2 += area * f64::from(2.0 * ss);
            f.enstrophy += area * f64::from(f.omega[c] * f.omega[c]);
        }
    }
}
