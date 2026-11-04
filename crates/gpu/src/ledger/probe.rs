//! The pressure probe (pixel-game-4#102): with `Ledger::probe` set, each substep's projection is set beside an exact
//! solve of the same system on the CPU, from the same kinds and right-hand side, with unit face weights (one liquid).
//! It tells a pressure field the eight warm iterations left from one the system itself asks for, and the pour's
//! volume source from the divergence of the faces. A diagnostic: slow, off unless asked for.

use super::super::GpuMatter;

const AIR: u32 = 0;
const MATTER: u32 = 1;
const SOLID: u32 = 2;

/// What the probe reads before the solve: the warm start and the faces going in.
pub(crate) struct Before {
    pub x0: Vec<f32>,
}

struct Grid<'a> {
    nx: usize,
    ny: usize,
    kind: &'a [u32],
    anchor: f64,
}

impl Grid<'_> {
    fn k(&self, i: i64, j: i64) -> u32 {
        if i < 0 || j < 0 || i >= self.nx as i64 || j >= self.ny as i64 {
            return AIR;
        }
        self.kind[j as usize * self.nx + i as usize]
    }

    /// (A x)_c over MATTER cells, as `tiles.wgsl` `coefs` and `cg.wgsl` `lap` build it with unit weights.
    fn apply(&self, x: &[f64], out: &mut [f64]) {
        for c in 0..self.nx * self.ny {
            out[c] = 0.0;
            if self.kind[c] != MATTER {
                continue;
            }
            let (i, j) = ((c % self.nx) as i64, (c / self.nx) as i64);
            let mut v = 0.0;
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                match self.k(i + di, j + dj) {
                    SOLID => v += self.anchor * x[c],
                    MATTER => v += x[c] - x[((j + dj) as usize) * self.nx + (i + di) as usize],
                    _ => v += x[c],
                }
            }
            out[c] = v;
        }
    }

    /// Jacobi-preconditioned CG to a relative residual of 1e-9, at most 20 000 iterations.
    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = b.len();
        let diag: Vec<f64> = (0..n)
            .map(|c| {
                if self.kind[c] != MATTER {
                    return 1.0;
                }
                let (i, j) = ((c % self.nx) as i64, (c / self.nx) as i64);
                [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|&(di, dj)| if self.k(i + di, j + dj) == SOLID { self.anchor } else { 1.0 }).sum()
            })
            .collect();
        let mut x = vec![0.0; n];
        let mut r = b.to_vec();
        let mut z: Vec<f64> = r.iter().zip(&diag).map(|(r, d)| r / d).collect();
        let mut d = z.clone();
        let mut q = vec![0.0; n];
        let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
        let b2: f64 = b.iter().map(|v| v * v).sum::<f64>().max(1e-30);
        for _ in 0..20_000 {
            if r.iter().map(|v| v * v).sum::<f64>() < 1e-18 * b2 {
                break;
            }
            self.apply(&d, &mut q);
            let dq: f64 = d.iter().zip(&q).map(|(a, b)| a * b).sum();
            if dq <= 0.0 {
                break;
            }
            let a = rz / dq;
            for c in 0..n {
                x[c] += a * d[c];
                r[c] -= a * q[c];
                z[c] = r[c] / diag[c];
            }
            let rz1: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
            let beta = rz1 / rz;
            rz = rz1;
            for c in 0..n {
                d[c] = z[c] + beta * d[c];
            }
        }
        x
    }

    /// The two cells of face f, as `update.wgsl` `gradient` finds them.
    fn cells(&self, f: usize) -> ((i64, i64), (i64, i64)) {
        let nu = (self.nx + 1) * self.ny;
        if f < nu {
            let (i, j) = ((f % (self.nx + 1)) as i64, (f / (self.nx + 1)) as i64);
            ((i - 1, j), (i, j))
        } else {
            let e = f - nu;
            let (i, j) = ((e % self.nx) as i64, (e / self.nx) as i64);
            ((i, j - 1), (i, j))
        }
    }

    /// Faces after the potential x is applied to v, as `gradient` applies it.
    fn project(&self, v: &[f32], x: &[f64]) -> Vec<f64> {
        let at = |k: u32, (i, j): (i64, i64)| if k == MATTER { x[j as usize * self.nx + i as usize] } else { 0.0 };
        (0..v.len())
            .map(|f| {
                let (a, b) = self.cells(f);
                let (ka, kb) = (self.k(a.0, a.1), self.k(b.0, b.1));
                let mut u = f64::from(v[f]);
                if !(ka == SOLID || kb == SOLID || (ka != MATTER && kb != MATTER)) {
                    u -= at(kb, b) - at(ka, a);
                }
                u
            })
            .collect()
    }

    /// Minus the divergence of v per MATTER cell, `grid.wgsl` `rhs` without the source.
    fn div(&self, v: &[f32]) -> Vec<f64> {
        let nu = (self.nx + 1) * self.ny;
        (0..self.nx * self.ny)
            .map(|c| {
                if self.kind[c] != MATTER {
                    return 0.0;
                }
                let (i, j) = (c % self.nx, c / self.nx);
                let fu = j * (self.nx + 1) + i;
                let fv = nu + j * self.nx + i;
                -(f64::from(v[fu + 1]) - f64::from(v[fu]) + f64::from(v[fv + self.nx]) - f64::from(v[fv]))
            })
            .collect()
    }
}

/// The fastest face carrying mass: speed and index.
fn top(v: &[f64], mass: &[f64]) -> (f64, usize) {
    v.iter().zip(mass).enumerate().filter(|(_, (_, m))| **m > 0.0).fold((0.0, 0), |a, (f, (v, _))| if v.abs() > a.0 { (v.abs(), f) } else { a })
}

fn ke(v: &[f64], mass: &[f64]) -> f64 {
    v.iter().zip(mass).map(|(v, m)| 0.5 * m * v * v).sum()
}

impl GpuMatter {
    pub(crate) fn probe_before(&self) -> Result<Before, String> {
        Ok(Before { x0: self.words::<f32>(&self.solver.x[0], self.p.ncell)? })
    }

    /// The probe's words after the pressure phase: v_f the faces going in, v_p the GPU's coming out.
    pub(crate) fn probe_after(&self, before: &Before, mass: &[f64], v_f: &[f32], v_p: &[f32]) -> Result<String, String> {
        let kind = self.words::<u32>(&self.kind, self.p.ncell)?;
        let b1: Vec<f64> = self.words::<f32>(&self.b1, self.p.ncell)?.iter().map(|v| f64::from(*v)).collect();
        let x1: Vec<f64> = self.words::<f32>(&self.solver.x[0], self.p.ncell)?.iter().map(|v| f64::from(*v)).collect();
        let x0: Vec<f64> = before.x0.iter().map(|v| f64::from(*v)).collect();
        let count = self.words::<u32>(&self.count, self.p.ncell)?;
        let src = self.words::<u32>(&self.src, 2 * self.p.ncell)?;
        let g = Grid { nx: self.p.nx as usize, ny: self.p.ny as usize, kind: &kind, anchor: f64::from(self.p.anchor) };
        let n = b1.len();
        let bd = g.div(v_f);
        let xs = g.solve(&b1);
        let xd = g.solve(&bd);
        let vf: Vec<f64> = v_f.iter().map(|v| f64::from(*v)).collect();
        let vp: Vec<f64> = v_p.iter().map(|v| f64::from(*v)).collect();
        let (ve, vd) = (g.project(v_f, &xs), g.project(v_f, &xd));
        // Warm start and result against the exact solve, in the operator's energy norm (relative to the exact's).
        let mut tmp = vec![0.0; n];
        let enorm = |e: &[f64], tmp: &mut Vec<f64>| -> f64 {
            g.apply(e, tmp);
            e.iter().zip(tmp.iter()).map(|(a, b)| a * b).sum::<f64>()
        };
        let xs_n = enorm(&xs, &mut tmp).max(1e-30);
        let e0: Vec<f64> = x0.iter().zip(&xs).enumerate().map(|(c, (a, b))| if kind[c] == MATTER { a - b } else { 0.0 }).collect();
        let e1: Vec<f64> = x1.iter().zip(&xs).enumerate().map(|(c, (a, b))| if kind[c] == MATTER { a - b } else { 0.0 }).collect();
        let (w0, w1) = (enorm(&e0, &mut tmp) / xs_n, enorm(&e1, &mut tmp) / xs_n);
        let src_rate: f64 = b1.iter().zip(&bd).map(|(a, b)| a - b).sum();
        let (tf, tp, te, td) = (top(&vf, mass), top(&vp, mass), top(&ve, mass), top(&vd, mass));
        let at = |f: usize| {
            let ((ai, aj), (bi, bj)) = g.cells(f);
            let h = f64::from(self.p.h);
            let (x, y) = (0.5 * (ai + bi + 1) as f64 * h + f64::from(self.p.ox), 0.5 * (aj + bj + 1) as f64 * h + f64::from(self.p.oy));
            format!("({x:.3} {y:.3})")
        };
        let mut s = format!(
            "fastest face in {:.2} {}; gpu {:.2} {}; exact {:.2} {}; exact without the source {:.2} {}; ke in {:.4e} gpu {:.4e} exact {:.4e} no-source {:.4e}; warm start error {w0:.3e} result error {w1:.3e} (of the exact's energy norm); source sum {src_rate:.3e} m/s",
            tf.0,
            at(tf.1),
            tp.0,
            at(tp.1),
            te.0,
            at(te.1),
            td.0,
            at(td.1),
            ke(&vf, mass),
            ke(&vp, mass),
            ke(&ve, mass),
            ke(&vd, mass)
        );
        // The window of cells around the GPU's fastest face: kind/count/placed-into-full, b1 and its source, x0, x1,
        // exact x; a row a line, top row first.
        if std::env::var("LEDGER_PROBE").is_ok_and(|v| v == "window") {
            let ((ai, aj), _) = g.cells(tp.1);
            for j in (aj - 2..=aj + 3).rev() {
                s.push_str(&format!(" | j{j}:"));
                for i in ai - 2..=ai + 3 {
                    if i < 0 || j < 0 || i >= g.nx as i64 || j >= g.ny as i64 {
                        continue;
                    }
                    let c = j as usize * g.nx + i as usize;
                    let kd = ["a", "m", "s"].get(kind[c] as usize).copied().unwrap_or("?");
                    s.push_str(&format!(
                        " [{kd}{} f{} b{:.2} src{:.2} x0 {:.3} x {:.3} x* {:.3}]",
                        count[c],
                        src[n + c],
                        b1[c],
                        b1[c] - bd[c],
                        x0[c],
                        x1[c],
                        xs[c]
                    ));
                }
            }
            s.push_str(&format!(" | face in {:.2} gpu {:.2} exact {:.2}", vf[tp.1], vp[tp.1], ve[tp.1]));
        }
        Ok(s)
    }
}
