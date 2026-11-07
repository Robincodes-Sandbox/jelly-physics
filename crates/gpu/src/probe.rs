//! Measures of the pressure solve on the state the solver holds, for diagnosis: the true residual after a given
//! number of iterations, computed on the CPU from what the GPU solved. Changes nothing the next step sees.

use crate::GpuMatter;

const MATTER: u32 = 1;
const SOLID: u32 = 2;
/// The scatter's integer scale (shaders/common.wgsl); only decoding, no simulation arithmetic.
#[cfg(not(target_arch = "wasm32"))]
const SCATTER_FX: f32 = 1_048_576.0;

/// The last friction assembly's phase classification and normal-stress inputs, for native diagnostics only.
pub struct PoreCell {
    pub mass_ref: f32,
    pub grain_mass_ref: f32,
    pub inverse_permeability_m2: f32,
    pub effective_pressure_pa: f32,
    pub grain_weight_pa: f32,
}

impl GpuMatter {
    /// Reads the actual pore mask and effective-stress inputs; never called by a simulation tick.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pore_cells(&self) -> Result<Vec<PoreCell>, String> {
        let (nx, ny) = self.cells;
        let nc = nx * ny;
        let nn = (nx + 1) * (ny + 1);
        let nf = (nx + 1) * ny + nx * (ny + 1);
        let read = |b, n| self.gpu.read(b, 4 * u64::from(n));
        let count: Vec<u32> = bytemuck::pod_collect_to_vec(&read(&self.count, nc)?);
        let cell: Vec<i32> = bytemuck::pod_collect_to_vec(&read(&self.friction_kept.cell, nc)?);
        let sums: Vec<i32> = bytemuck::pod_collect_to_vec(&read(&self.friction_kept.gsum, 4 * nc)?);
        let fr: Vec<f32> = bytemuck::pod_collect_to_vec(&read(&self.friction_kept.fr, 7 * nc + 6 * nn + nf)?);
        let law_at = (3 * nc + nn + nf) as usize;
        let nc = nc as usize;
        Ok((0..nc)
            .map(|c| PoreCell {
                mass_ref: count[c] as f32 + cell[c] as f32 / SCATTER_FX,
                grain_mass_ref: sums[c] as f32 / SCATTER_FX,
                inverse_permeability_m2: f32::from_bits(sums[3 * nc + c] as u32),
                effective_pressure_pa: fr[law_at + 4 * c + 2],
                grain_weight_pa: fr[law_at + 4 * c + 3],
            })
            .collect())
    }
    /// The solver's eight scalars, waiting for the GPU.
    pub fn solver_scalars(&self) -> Result<Vec<f32>, String> {
        Ok(bytemuck::pod_collect_to_vec(&self.gpu.read(&self.solver.scal, 32)?))
    }

    /// The grid's cell kinds (AIR 0, MATTER 1, SOLID 2) as the last substep left them, waiting for the GPU.
    pub fn kinds(&self) -> Result<Vec<u32>, String> {
        Ok(bytemuck::pod_collect_to_vec(&self.gpu.read(&self.kind, 4 * u64::from(self.p.nx * self.p.ny))?))
    }

    /// The pressure potential the first solve left (`phi`, the warm start the next substep takes), per cell, waiting
    /// for the GPU.
    pub fn potential(&self) -> Result<Vec<f32>, String> {
        Ok(bytemuck::pod_collect_to_vec(&self.gpu.read(&self.solver.x[0], 4 * u64::from(self.p.nx * self.p.ny))?))
    }

    /// The friction rows as the last substep left them (friction.wgsl): `gsum` (grain mass, mass sin phi, mass
    /// cohesion per cell, fixed point), `fr` (weight above, pore pressure, cell bounds, corner bounds, face weights),
    /// `acc` (cell impulses, corner impulses, the substep), and the face velocities after the sweeps. Waits on the GPU.
    pub fn friction_rows(&self) -> Result<[Vec<f32>; 4], String> {
        let (nx, ny) = self.cells;
        let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
        let k = &self.friction_kept;
        let w = |b: &wgpu::Buffer, n: u32| -> Result<Vec<f32>, String> { Ok(bytemuck::pod_collect_to_vec(&self.gpu.read(b, 4 * u64::from(n))?)) };
        let gsum: Vec<i32> = bytemuck::pod_collect_to_vec(&self.gpu.read(&k.gsum, 4 * u64::from(3 * nc))?);
        Ok([gsum.iter().map(|&v| v as f32).collect(), w(&k.fr, 7 * nc + 6 * nn + nf)?, w(&k.acc, nc + nn + 1)?, w(&k.vel, nf)?])
    }

    /// The position correction's face velocities, m/s (update.wgsl `gradient` on the overfill solve, g2p's `cx`, `cy`),
    /// as the last substep left them. Waits on the GPU.
    pub fn correction_faces(&self) -> Result<Vec<f32>, String> {
        let (nx, ny) = self.cells;
        let nf = (nx + 1) * ny + nx * (ny + 1);
        match &self.friction_kept.corr {
            Some(b) => Ok(bytemuck::pod_collect_to_vec(&self.gpu.read(b, 4 * u64::from(nf))?)),
            None => Err("no correction buffer".into()),
        }
    }

    /// Zeroes the solver's diagnosis scalars (4 to 7), so the next read covers the ticks since.
    pub fn reset_solver_scalars(&self) {
        self.gpu.queue.write_buffer(&self.solver.scal, 16, bytemuck::cast_slice(&[0.0f32; 4]));
    }

    /// For each count in `iterations`, the scatter and grid of a substep from the particles as they stand, then the
    /// pressure solve from its warm start for that many iterations: ‖b − A x‖ / ‖b‖ over MATTER cells, in f64.
    /// The warm start is restored after each.
    pub fn pressure_residuals(&mut self, iterations: &[u32]) -> Result<Vec<f64>, String> {
        let (nx, ny) = self.cells;
        let bytes = 4 * u64::from(nx * ny);
        let saved = self.gpu.storage("probe x", bytes);
        let g = &self.gpu;
        let copy = |from: &wgpu::Buffer, to: &wgpu::Buffer| {
            let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            enc.copy_buffer_to_buffer(from, 0, to, 0, bytes);
            g.queue.submit([enc.finish()]);
        };
        copy(&self.solver.x[0], &saved);
        let grid_end = self.phases.iter().find(|p| p.0 == "grid").map_or(0, |p| p.1);
        let mut out = Vec::new();
        for &k in iterations {
            let mut ops = self.substep_ops[..grid_end].to_vec();
            self.solver.record(&mut ops, 0, k);
            let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("probe") });
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
                g.encode(&mut pass, &ops);
            }
            g.queue.submit([enc.finish()]);
            let kind: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.kind, bytes)?);
            let b: Vec<f32> = bytemuck::pod_collect_to_vec(&g.read(&self.b1, bytes)?);
            let x: Vec<f32> = bytemuck::pod_collect_to_vec(&g.read(&self.solver.x[0], bytes)?);
            out.push(residual(&kind, &b, &x, nx as usize, ny as usize));
            copy(&saved, &self.solver.x[0]);
        }
        Ok(out)
    }
}

/// The relative residual of the potential-form Laplacian: diag = non-solid neighbours, −1 per MATTER neighbour.
fn residual(kind: &[u32], b: &[f32], x: &[f32], nx: usize, ny: usize) -> f64 {
    let (mut rr, mut bb) = (0.0f64, 0.0f64);
    for j in 0..ny {
        for i in 0..nx {
            let c = j * nx + i;
            if kind[c] != MATTER {
                continue;
            }
            let (mut d, mut off) = (0.0f64, 0.0f64);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (a, bj) = (i as i64 + di, j as i64 + dj);
                if a < 0 || bj < 0 || a >= nx as i64 || bj >= ny as i64 {
                    d += 1.0;
                    continue;
                }
                let n = bj as usize * nx + a as usize;
                if kind[n] == SOLID {
                    continue;
                }
                d += 1.0;
                if kind[n] == MATTER {
                    off += f64::from(x[n]);
                }
            }
            let r = f64::from(b[c]) - (d * f64::from(x[c]) - off);
            rr += r * r;
            bb += f64::from(b[c]) * f64::from(b[c]);
        }
    }
    (rr / bb.max(1e-300)).sqrt()
}
