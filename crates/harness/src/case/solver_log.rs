//! The pressure solve's diagnosis for a flats case run with `SOLVER` set (bug 28, ADR 0060): CG's breakdowns in each
//! solve and its largest steps since the last sample, and where it broke down, the pockets of matter no air reaches.
//! Appended to the file `SOLVER` names; the run is unchanged.

use jp_gpu::Live;
use std::fmt::Write as _;
use std::io::Write as _;

const AIR: u32 = 0;
const MATTER: u32 = 1;

/// One line for the sample at `t` s, and one per pocket after a breakdown, appended to `path`; the solver's counts
/// start again.
pub(super) fn log(live: &Live, path: &str, t: f64, sub: u32) -> Result<(), String> {
    let sc = live.matter.solver_scalars()?;
    live.matter.reset_solver_scalars();
    let mut out = format!("solver t {t:.3} vmax {:.1} sub {sub} breakdowns {} b2 {} alpha {:.3e} beta {:.3e}\n", live.vmax, sc[4], sc[7], sc[5], sc[6]);
    if sc[4] > 0.0 || sc[7] > 0.0 || sc[6] > 10.0 {
        let (nx, ny) = live.matter.grid();
        for (n, bx) in pockets(&live.matter.kinds()?, nx as usize, ny as usize) {
            let _ = writeln!(out, "  pocket {n} cells, cells x {}..{} y {}..{}", bx[0], bx[1], bx[2], bx[3]);
        }
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{path}: {e}"))?;
    file.write_all(out.as_bytes()).map_err(|e| format!("{path}: {e}"))
}

/// For diagnosis: the MATTER components with no AIR neighbour and none at the grid's edge (which the solve takes as
/// air), each with its size and bounds in cells. The pressure is fixed there only up to a constant.
pub fn pockets(kind: &[u32], nx: usize, ny: usize) -> Vec<(usize, [usize; 4])> {
    let mut seen = vec![false; kind.len()];
    let mut out = Vec::new();
    for c0 in 0..kind.len() {
        if kind[c0] != MATTER || seen[c0] {
            continue;
        }
        let (mut stack, mut n, mut open, mut bx) = (vec![c0], 0usize, false, [usize::MAX, 0, usize::MAX, 0]);
        seen[c0] = true;
        while let Some(c) = stack.pop() {
            n += 1;
            let (i, j) = (c % nx, c / nx);
            bx = [bx[0].min(i), bx[1].max(i), bx[2].min(j), bx[3].max(j)];
            open |= i == 0 || j == 0 || i + 1 == nx || j + 1 == ny;
            let near = [(i + 1 < nx).then(|| c + 1), (i > 0).then(|| c - 1), (j + 1 < ny).then(|| c + nx), (j > 0).then(|| c - nx)];
            for m in near.into_iter().flatten() {
                open |= kind[m] == AIR;
                if kind[m] == MATTER && !seen[m] {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
        if !open {
            out.push((n, bx));
        }
    }
    out
}
