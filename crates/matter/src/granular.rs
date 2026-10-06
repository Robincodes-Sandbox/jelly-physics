//! Frictional yield for grains on the incompressible solver (brief 5.4 candidate A; Zhu and Bridson 2005, Narain,
//! Golas and Lin 2010), solved as bounded stresses rather than integrated as an elastic wave, so grains run at the
//! liquid's substep.
//!
//! After the projection, the deviatoric stress in the grains is whatever stops their shear this substep, up to the
//! Mohr-Coulomb limit: the radius of the Mohr circle, sqrt(s^2 + tau^2), at most sin(phi) p + c cos(phi). p is the
//! projection's pressure or the weight of the matter above, whichever is larger: grains do not pull, and at a heap's
//! surface the projection lets the pressure of a step with air on two sides leak away, which left the surface weaker
//! than the bulk and creeping. Under the limit a region sticks and
//! moves rigidly; at it, the region slides with the limit's stress opposing the shear. Terrain is a face held at zero
//! velocity, so friction against a floor or wall is the same row as friction inside the heap.
//!
//! The stress lives where the MAC grid puts it: the normal deviatoric part s = (sigma_xx - sigma_yy) / 2 at cell
//! centres, the shear tau at corners. Each is a row: a rate over its four faces, and an impulse bounded by the limit.
//! Projected Gauss-Seidel over the rows, a fixed number of sweeps from the last substep's impulses (ADR 0025), then the
//! faces keep the result. A band of rows whose sweeps have stopped changing anything, with quiet neighbours, sits out.
//!
//! Threads (ADR 0021): the rows are cut into bands of `BAND` corner rows. A band's rows touch faces of its own rows
//! and one row either side, so a band's sweep t needs only band b - 1's sweep t and band b + 1's sweep t - 1 done
//! before it. Bands run as a wavefront on those two waits, which is the serial index-order sweep exactly, bit for
//! bit, on any number of threads.

use crate::grid::{Mac, MATTER, SOLID};
use jp_base::dmath::sqrt;
use jp_base::par::{self, Shared};

/// Corner rows per band of stress rows; any value from 1 keeps bands two apart disjoint.
const BAND: usize = 4;

/// Stress rows below which the sweeps stay on one thread: less work than the waits cost.
const PARALLEL_ROWS: usize = 4096;

/// One stress row: four faces, `true` for u faces, with the sign each enters the rate with.
#[derive(Clone, Copy)]
struct Row {
    faces: [(bool, usize, f32); 4],
    /// Free faces, which the stress may change; faces on terrain or off the grid are held.
    free: [bool; 4],
    /// Sum over free faces of coefficient^2 / face density.
    k: f32,
    /// The impulse bound, limit * dt / h, and the impulse so far.
    bound: f32,
    acc: f32,
    /// Where the row's impulse is kept for the next substep: `Warm::tau` for a corner, `Warm::s` for a cell.
    tau: bool,
    at: u32,
}

/// The rows' impulses at the end of the last substep, on its grid (ADR 0025). The next substep's rows start from the
/// one at the same place in the world, scaled to their dt and clamped to their bound: a heap at rest needs the same
/// stress substep after substep, and Gauss-Seidel from zero spends most of its sweeps finding it again.
#[derive(Default)]
pub struct Warm {
    /// The grid's origin in cells, its corner rows' width and height, and the substep.
    ox: i32,
    oy: i32,
    w: usize,
    hgt: usize,
    dt: f32,
    s: Vec<f32>,
    tau: Vec<f32>,
}

impl Warm {
    /// The impulse kept at corner or cell (i, j) of a grid whose origin is (ox, oy) cells, 0 for none.
    fn get(&self, tau: bool, ox: i32, oy: i32, i: isize, j: isize) -> f32 {
        let (i, j) = (i + (ox - self.ox) as isize, j + (oy - self.oy) as isize);
        if i < 0 || j < 0 || i as usize >= self.w || j as usize >= self.hgt {
            return 0.0;
        }
        let at = j as usize * self.w + i as usize;
        if tau { self.tau[at] } else { self.s[at] }
    }
}

/// Velocity change per unit impulse on a face: its density, the heavier of the two cells it joins.
fn face_rho(mac: &Mac, u: bool, f: usize) -> f32 {
    let (nx, w) = (mac.nx, if u { mac.nx + 1 } else { mac.nx });
    let (i, j) = (f % w, f / w);
    let (a, b) = if u {
        ((i > 0 && i - 1 < nx).then(|| mac.ci(i - 1, j)), (i < nx).then(|| mac.ci(i, j)))
    } else {
        ((j > 0).then(|| mac.ci(i, j - 1)), (j < mac.ny).then(|| mac.ci(i, j)))
    };
    let r = |c: Option<usize>| c.map_or(0.0, |c| if mac.cell[c] == MATTER { mac.rho[c] } else { 0.0 });
    r(a).max(r(b))
}

/// The face is on terrain or touches no matter: the stress leaves it alone.
fn held(mac: &Mac, u: bool, i: isize, j: isize) -> bool {
    let (a, b) = if u { ((i - 1, j), (i, j)) } else { ((i, j - 1), (i, j)) };
    let (ka, kb) = (mac.kind(a.0, a.1), mac.kind(b.0, b.1));
    ka == SOLID || kb == SOLID || (ka != MATTER && kb != MATTER)
}

/// The Mohr-Coulomb limit of a cell, Pa: zero for anything but grains.
fn limit(mac: &Mac, load: &[f32], c: usize) -> f32 {
    if !(mac.granular[c] && mac.cell[c] == MATTER) {
        return 0.0;
    }
    let sp = mac.sin_phi[c];
    sp * mac.p[c].max(load[c]) + mac.cohesion_pa[c] * sqrt(1.0 - sp * sp)
}

/// The limit at the corner (i, j), Pa, and whether grains meet there. The normal stress is taken at the corner's own
/// height, where the shear acts: the projection's pressure over the matter cells around it, or the weight of the
/// matter above the corner averaged over its two columns, whichever is larger (a cell centre is half a cell higher,
/// and a step on a heap's surface has air on one side). Friction and cohesion are the grains' mean.
fn corner_limit(mac: &Mac, load: &[f32], g: f32, i: isize, j: isize) -> (f32, bool) {
    let (mut p, mut sp, mut co, mut nm, mut ng) = (0.0f32, 0.0f32, 0.0f32, 0u32, 0u32);
    for (a, b) in [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)] {
        if mac.kind(a, b) == MATTER {
            let c = mac.ci(a as usize, b as usize);
            p += mac.p[c].max(0.0);
            nm += 1;
            if mac.granular[c] {
                sp += mac.sin_phi[c];
                co += mac.cohesion_pa[c];
                ng += 1;
            }
        }
    }
    if ng == 0 {
        return (0.0, false);
    }
    let (mut w, mut nc) = (0.0f32, 0u32);
    for a in [i - 1, i] {
        match mac.kind(a, j) {
            SOLID => {}
            MATTER => {
                let c = mac.ci(a as usize, j as usize);
                w += load[c] + mac.rho[c] * g * mac.h * 0.5;
                nc += 1;
            }
            _ => nc += 1,
        }
    }
    let w = if nc > 0 { w / nc as f32 } else { 0.0 };
    let (sp, co) = (sp / ng as f32, co / ng as f32);
    (sp * (p / nm as f32).max(w) + co * sqrt(1.0 - sp * sp), true)
}

/// The weight of the matter above each cell's centre, Pa, down the run of matter cells from the top of its column.
fn overburden(mac: &Mac, g: f32) -> Vec<f32> {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    let mut load = vec![0.0f32; nx * ny];
    // Row by row from the top, a running weight per column; a column that leaves the visited span (air) restarts.
    let (mut above, mut seen) = (vec![0.0f32; nx], vec![usize::MAX; nx]);
    for j in (0..ny).rev() {
        for i in mac.span[j].0..mac.span[j].1 {
            if seen[i] != j + 1 {
                above[i] = 0.0;
            }
            seen[i] = j;
            let c = mac.ci(i, j);
            if mac.cell[c] == MATTER {
                load[c] = above[i] + mac.rho[c] * g * h * 0.5;
                above[i] += mac.rho[c] * g * h;
            } else {
                above[i] = 0.0;
            }
        }
    }
    load
}

pub fn friction(mac: &mut Mac, warm: &mut Warm, dt: f32, g: f32, iterations: u32, tolerance_m_s: f32) {
    let (nx, ny, h) = (mac.nx, mac.ny, mac.h);
    if !(0..nx * ny).any(|c| mac.granular[c] && mac.cell[c] == MATTER) {
        warm.w = 0;
        return;
    }
    // Cells are two pixels and the origin is even (grid.rs `fit`).
    let (ox, oy) = (mac.ox_px.div_euclid(2), mac.oy_px.div_euclid(2));
    let scale = if warm.dt > 0.0 { dt / warm.dt } else { 0.0 };
    let warm_ro: &Warm = warm;
    let load = overburden(mac, g);
    let mut bands: Vec<Vec<Row>> = (0..(ny + 1).div_ceil(BAND)).map(|_| Vec::new()).collect();
    let add = |out: &mut Vec<Row>, mac: &Mac, faces: [(bool, isize, isize, f32); 4], lim: f32, (tau, i, j): (bool, isize, isize)| {
        if lim <= 0.0 {
            return;
        }
        let bound = lim * dt / h;
        let acc = (warm_ro.get(tau, ox, oy, i, j) * scale).clamp(-bound, bound);
        let at = (j as usize * (nx + 1) + i as usize) as u32;
        let mut row = Row { faces: [(true, 0, 0.0); 4], free: [false; 4], k: 0.0, bound, acc, tau, at };
        for (n, &(u, i, j, c)) in faces.iter().enumerate() {
            let (w, hgt) = if u { (nx + 1, ny) } else { (nx, ny + 1) };
            if i < 0 || j < 0 || i as usize >= w || j as usize >= hgt {
                row.faces[n] = (u, usize::MAX, 0.0);
                continue;
            }
            let f = if u { mac.ui(i as usize, j as usize) } else { mac.vi(i as usize, j as usize) };
            row.faces[n] = (u, f, c);
            let rho = face_rho(mac, u, f);
            if !held(mac, u, i, j) && rho > 0.0 {
                row.free[n] = true;
                row.k += c * c / rho;
            }
        }
        if row.k > 0.0 {
            out.push(row);
        }
    };
    // Each band's rows, built in parallel: a band reads the grid and writes only its own list.
    let mac_ro: &Mac = mac;
    let lists = Shared::new(&mut bands);
    par::for_each_over(lists.len(), nx * ny, PARALLEL_ROWS, |band| {
        // SAFETY: band `band` is this job's alone.
        let out = unsafe { lists.at(band) };
        let mac = mac_ro;
        for j in band * BAND..((band + 1) * BAND).min(ny + 1) {
            // Corners touching a visited cell; every other cell is air, so nothing else holds a row.
            let (a, e) = mac.vspan[j];
            for i in a..if a < e { e + 1 } else { a } {
                let (ii, jj) = (i as isize, j as isize);
                if i < nx && j < ny {
                    let c = mac.ci(i, j);
                    if mac.cell[c] == MATTER {
                        // s: u right +, u left -, v top -, v bottom +.
                        add(out, mac, [(true, ii + 1, jj, 1.0), (true, ii, jj, -1.0), (false, ii, jj + 1, -1.0), (false, ii, jj, 1.0)], limit(mac, &load, c), (false, ii, jj));
                    }
                }
                // tau at the corner (i, j): u above +, u below -, v right +, v left -.
                let (lim, grain) = corner_limit(mac, &load, g, ii, jj);
                if grain {
                    add(out, mac, [(true, ii, jj, 1.0), (true, ii, jj - 1, -1.0), (false, ii, jj, 1.0), (false, ii - 1, jj, -1.0)], lim, (true, ii, jj));
                }
            }
        }
    });
    let rows_total: usize = bands.iter().map(Vec::len).sum();
    if rows_total == 0 {
        return;
    }
    let rho_of: Vec<Vec<[f32; 4]>> = bands
        .iter()
        .map(|band| {
            band.iter()
                .map(|r| {
                    let mut out = [0.0f32; 4];
                    for n in 0..4 {
                        if r.free[n] {
                            out[n] = face_rho(mac, r.faces[n].0, r.faces[n].1);
                        }
                    }
                    out
                })
                .collect()
        })
        .collect();
    let (u, v) = (Shared::new(&mut mac.u), Shared::new(&mut mac.v));
    let rows = Shared::new(&mut bands);
    // The kept impulses onto the faces, as one wavefront sweep so each face's sum has the serial order.
    let start = |b: usize| {
        // SAFETY: as `sweep` below.
        for (r, rho) in unsafe { rows.at(b) }.iter().zip(&rho_of[b]) {
            if r.acc == 0.0 {
                continue;
            }
            for n in 0..4 {
                if r.free[n] {
                    let (isu, f, c) = r.faces[n];
                    // SAFETY: as `sweep` below.
                    unsafe {
                        if isu {
                            *u.at(f) -= c * r.acc / rho[n];
                        } else {
                            *v.at(f) -= c * r.acc / rho[n];
                        }
                    }
                }
            }
        }
    };
    par::wavefront(rows.len(), 1, rows_total >= PARALLEL_ROWS, start);
    // Per band, the largest face velocity change of its latest visit, m/s.
    let mut moved = vec![f32::MAX; rows.len()];
    let moved = Shared::new(&mut moved);
    let last = rows.len() - 1;
    let sweep = |b: usize| {
        // A band whose own last visit and both neighbours' moved no face by more than the tolerance sits this sweep
        // out: its faces have not changed. Band b - 1 has done this sweep and b + 1 the last one, as in the serial
        // order, so the choice is the same on any thread count.
        // SAFETY: neither neighbour is running while band b is (the wavefront's waits).
        let quiet = |x: usize| unsafe { *moved.at(x) } <= tolerance_m_s;
        if quiet(b) && (b == 0 || quiet(b - 1)) && (b == last || quiet(b + 1)) {
            return;
        }
        let mut most = 0.0f32;
        // SAFETY: the wavefront (module doc) gives band b to one task at a time, and no running task touches a
        // face of band b's rows.
        let band = unsafe { rows.at(b) };
        for (r, rho) in band.iter_mut().zip(&rho_of[b]) {
            let mut rate = 0.0f32;
            for &(isu, f, c) in &r.faces {
                if f != usize::MAX {
                    // SAFETY: as above.
                    rate += c * unsafe { if isu { *u.at(f) } else { *v.at(f) } };
                }
            }
            // The impulse that would stop this row's shear, clamped so the total stays within the limit.
            let want = (r.acc + rate / r.k).clamp(-r.bound, r.bound);
            let d = want - r.acc;
            r.acc = want;
            if d == 0.0 {
                continue;
            }
            for n in 0..4 {
                if r.free[n] {
                    let (isu, f, c) = r.faces[n];
                    let dv = c * d / rho[n];
                    most = most.max(dv.abs());
                    // SAFETY: as above.
                    unsafe {
                        if isu {
                            *u.at(f) -= dv;
                        } else {
                            *v.at(f) -= dv;
                        }
                    }
                }
            }
        }
        // SAFETY: band b is this task's.
        unsafe { *moved.at(b) = most };
    };
    par::wavefront(rows.len(), iterations as usize, rows_total >= PARALLEL_ROWS, sweep);
    let n = (nx + 1) * (ny + 1);
    (warm.ox, warm.oy, warm.w, warm.hgt, warm.dt) = (ox, oy, nx + 1, ny + 1, dt);
    warm.s.clear();
    warm.s.resize(n, 0.0);
    warm.tau.clear();
    warm.tau.resize(n, 0.0);
    for r in bands.iter().flatten() {
        if r.tau { warm.tau[r.at as usize] = r.acc } else { warm.s[r.at as usize] = r.acc }
    }
}
