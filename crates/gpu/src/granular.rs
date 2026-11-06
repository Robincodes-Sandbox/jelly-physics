//! Granular pressure-hose closure (#179). The dense MPM law stays unchanged. These are model choices for a driven
//! hose, not a claim that hopper streams always fan (Royer2009 shows contraction). Data: docs/plans/spray.md.
use jp_base::{dmath, rng};

/// MODEL: angular RMS coefficient in sigma=K sqrt(d/D); dimensionless,0..1. No measured pressure-hose curve.
const AGITATION: f32 = 0.8;
/// MODEL: RMS ceiling, rad, bounds the coarse one-pixel nozzle. Largest individual angle is sqrt(3) times this.
const SIGMA_MAX_RAD: f32 = 0.35;
/// Independent counter-based stream for nozzle agitation; never consumes the colour stream.
const PURPOSE_JET: u32 = 179;
const UNIFORM_BITS: u32 = 16;
const UNIFORM_SCALE: f32 = (1u32 << UNIFORM_BITS) as f32;

pub fn angular_rms_rad(diameter_m: f32, nozzle_m: f32) -> f32 {
    if diameter_m <= 0.0 || nozzle_m <= 0.0 {
        return 0.0;
    }
    (AGITATION * dmath::sqrt(diameter_m / nozzle_m)).min(SIGMA_MAX_RAD)
}

/// Constant-speed rotations preserve each parcel's kinetic energy. Consecutive pairs have opposite lateral
/// fluctuations, so a complete pair adds no sideways nozzle momentum. Axial momentum belongs to the nozzle supply.
pub fn jet_velocity(diameter_m: f32, nozzle_m: f32, speed_m_s: f32, aim_rad: f32, serial: u64) -> [f32; 2] {
    let bits = rng::random_u64(0, serial / 2, 0, PURPOSE_JET) as u32 & ((1 << UNIFORM_BITS) - 1);
    let uniform = 2.0 * ((bits as f32 + 0.5) / UNIFORM_SCALE) - 1.0;
    let sign = if serial & 1 == 0 { 1.0 } else { -1.0 };
    let angle = aim_rad + sign * uniform * dmath::sqrt(3.0) * angular_rms_rad(diameter_m, nozzle_m);
    let (sin, cos) = dmath::sin_cos(angle);
    [speed_m_s * sin, -speed_m_s * cos]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nozzle_agitation_scales_with_grain_size_and_keeps_energy() {
        let sigma = angular_rms_rad(0.0004, 0.12);
        assert!((angular_rms_rad(0.0016, 0.12) / sigma - 2.0).abs() < 1e-6);
        assert!((angular_rms_rad(0.0004, 0.48) / sigma - 0.5).abs() < 1e-6);
        let mut square = 0.0;
        for pair in 0..5000 {
            let a = jet_velocity(0.0004, 0.12, 4.0, 0.0, 2 * pair);
            let b = jet_velocity(0.0004, 0.12, 4.0, 0.0, 2 * pair + 1);
            assert!((a[0] + b[0]).abs() < 1e-6);
            assert!((a[0] * a[0] + a[1] * a[1] - 16.0).abs() < 1e-4);
            square += (a[0] / 4.0).asin().powi(2);
        }
        assert!(((square / 5000.0).sqrt() / sigma - 1.0).abs() < 0.03);
        assert_eq!(jet_velocity(0.0, 0.12, 4.0, 0.0, 0), [0.0, -4.0]);
    }
}

/// Bounded contact neighbourhood:32 parcels/cell, plus its count; overflow uses unchanged MPM and is counted.
pub(crate) const BIN_WORDS: u32 = 33;
/// pressure vmax, contact counts, loose vmax, walk/finite guard counts, closure pending (common.wgsl).
pub(crate) const STAT_WORDS: u32 = 8;
pub(crate) const JET: u32 = 1;
pub(crate) fn impact_seed(serial: u64) -> u8 {
    rng::random_u64(0, serial, 0, PURPOSE_JET + 1) as u8
}

pub(crate) struct Spray {
    pub ops: Vec<crate::kernels::Op>,
    pub at: usize,
    /// A jet parcel has been poured: the closure exists in this box.
    pub on: bool,
    /// A granular jet poured this tick.
    pub jet: bool,
    /// The last tick read back had a jet parcel near its incident speed or a loose parcel (stat word 7).
    pub pending: bool,
    pub vmax: f32,
    fines: Vec<u32>,
    credit: Vec<u32>,
}
impl Spray {
    /// Deterministic material quota: at most one parcel of error against the quantized fines share. Selection
    /// assigns existing mass, never creates it; only an energetic impact releases a selected parcel.
    pub fn fine_flag(&mut self, material: u16) -> u32 {
        let Some(credit) = self.credit.get_mut(material as usize) else {
            return 0;
        };
        *credit += self.fines[material as usize];
        if *credit < FINES_QUOTA {
            return 0;
        }
        *credit -= FINES_QUOTA;
        2
    }
    pub fn new(
        gpu: &mut crate::kernels::Gpu,
        module: &crate::kernels::Module,
        binds: [usize; 2],
        (nx, ny, capacity): (u32, u32, u32),
        at: usize,
        profiles: &[[f32; 8]],
    ) -> Self {
        use crate::kernels::{Op, groups};
        let [clear, bins, resolve] = ["spray_clear", "spray_bins", "spray_resolve"].map(|entry| gpu.pipe(module, entry));
        // Two fixed shifted partitions cover contacts crossing a grid-cell boundary, without overlapping writers.
        // The first clears the per-cell occupancy both share; each resolve runs over its own 2x2 contact cells
        // (granular_contact.wgsl `spray_cells`) and clears the bins it read.
        let mut ops = vec![Op { pipe: clear, bind: binds[0], groups: groups(nx * ny) }];
        for (a, bind) in binds.into_iter().enumerate() {
            let a = a as u32;
            ops.push(Op { pipe: bins, bind, groups: groups(capacity) });
            ops.push(Op { pipe: resolve, bind, groups: groups((nx + a).div_ceil(2) * (ny + a).div_ceil(2)) });
        }
        let fines = profiles.iter().map(|p| (p[7] * FINES_QUOTA as f32).round() as u32).collect();
        Self { ops, at, on: false, jet: false, pending: false, vmax: 0.0, fines, credit: vec![0; profiles.len()] }
    }

    /// The closure's dispatches run this tick: a jet poured now, or a parcel last tick could still need them. A
    /// substep with neither has no incident to resolve and no loose parcel to read the occupancy.
    pub fn active(&self) -> bool {
        self.on && (self.jet || self.pending)
    }
}

#[cfg(test)]
mod contact_tests {
    use crate::kernels::{Cfg, Dispatch, Op, device};
    use crate::{Params, Part};
    #[test]
    fn production_splash_conserves_momentum_and_spends_only_incoming_energy() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for parcel splash");
        let params = gpu.storage_uniform(&Params { nx: 8, ny: 8, ncell: 64, np: 16, h: 1.0, s: 0.5, top: 8.0, g: 9.81, ..Params::default() });
        let source = format!("{}{}", include_str!("shaders/g2p.wgsl"), include_str!("shaders/granular_contact.wgsl"));
        let module = gpu.module("splash law", &source, 10);
        let buffers: Vec<_> = (0..10).map(|_| gpu.storage("splash input", 16384)).collect();
        let refs: Vec<_> = buffers.iter().collect();
        let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
        let ops: Vec<_> = ["spray_clear", "spray_bins", "spray_resolve"]
            .into_iter()
            .map(|s| Op { pipe: gpu.pipe(&module, s), bind, groups: Dispatch::Direct([1, 1]) })
            .collect();
        for diameter in [0.0004f32, 0.008] {
            for speed in [5.0f32, 10.0, 20.0] {
                let mut particles = vec![Part { x: [3.25, 3.25], m: 1, ..Part::default() }; 16];
                particles[0].v = [0.0, -speed];
                particles[0].r = super::JET;
                let profile = [0.0f32, 0.0, 0.0, 0.0, diameter, 0.4, 6.0, 0.0];
                let mut table = [0.0f32; 16];
                table[8..].copy_from_slice(&profile);
                gpu.queue.write_buffer(&buffers[0], 0, bytemuck::cast_slice(&particles));
                gpu.queue.write_buffer(&buffers[4], 0, bytemuck::cast_slice(&[0u32; 4]));
                gpu.queue.write_buffer(&buffers[9], 0, bytemuck::cast_slice(&table));
                let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                {
                    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                    gpu.encode(&mut pass, &ops);
                }
                gpu.queue.submit([enc.finish()]);
                let result: Vec<Part> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[0], 16 * std::mem::size_of::<Part>() as u64).unwrap());
                let stats: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[4], 16).unwrap());
                let bin: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[4], 4 * u64::from(super::STAT_WORDS + 1)).unwrap());
                assert_eq!(bin[super::STAT_WORDS as usize], 0, "resolve leaves its bin empty for the next substep");
                let triggered = speed * speed > 400.0 * 9.81 * diameter;
                assert_eq!(stats[2], u32::from(triggered));
                if !triggered {
                    continue;
                }
                let mut momentum = [0.0f32; 2];
                let mut energy = 0.0;
                for (before, after) in particles.iter().zip(&result) {
                    assert_eq!(before.m, after.m);
                    assert_eq!(before.d, after.d);
                    assert_eq!(before.x, after.x);
                    assert_ne!(after.r & 8, 0);
                    let v = after.cu;
                    momentum[0] += v[0];
                    momentum[1] += v[1];
                    energy += v[0] * v[0] + v[1] * v[1];
                    assert!(v[0].hypot(v[1]) <= 6.00001);
                }
                assert!(momentum[0].abs() < 1e-4 && (momentum[1] + speed).abs() < 1e-4, "{momentum:?}");
                assert!(energy <= speed * speed + 1e-3, "{energy} > {}", speed * speed);
                let expected_ejecta = ((0.03 * speed / (9.81 * diameter).sqrt() + 0.5 / 256.0).floor() as u32).min(14);
                assert_eq!(stats[3], expected_ejecta);
                if speed <= 10.0 {
                    assert!((result[0].cu[1] - 0.4 * speed).abs() < 1e-4);
                    if expected_ejecta > 0 {
                        assert!((result[1].cu[0].hypot(result[1].cu[1]) - 0.2 * speed).abs() < 1e-4);
                    }
                }
            }
        }
    }
}

/// Diagnostics of the last tick's explicit collision closure (not a count of microscopic grains).
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub fallback_cells: u32,
    pub collisions: u32,
    pub ejected_parcels: u32,
}

/// Whole-parcel material quotas, in1/65536ths of a parcel; not a per-pixel probability.
const FINES_QUOTA: u32 = 65536;
/// MODEL representative aerosol diameter5um. LLNL-TR-654366 section3.2.2 gives Stokes and mu at293K;
/// quartz2650kg/m3: USGS SIR2008-5219. The generic mineral tint is a look choice.
pub(crate) const DUST_DIAMETER_M: f32 = 5e-6;
pub(crate) const DUST_DENSITY_KG_M3: f32 = 2650.0;
const AIR_VISCOSITY_PA_S: f32 = 1.81e-5;
pub(crate) const GRID_MASS_UNITS: f32 = (1u32 << 20) as f32;
pub(crate) fn dust_settle_m_s(gravity: f32, air_density: f32) -> f32 {
    gravity * (DUST_DENSITY_KG_M3 - air_density) * DUST_DIAMETER_M * DUST_DIAMETER_M / (18.0 * AIR_VISCOSITY_PA_S)
}

#[cfg(test)]
mod flight_tests {
    use crate::kernels::{Cfg, Dispatch, Op, device};
    use crate::{Params, Part};
    #[test]
    fn loose_ejecta_keep_ballistic_motion_and_leave_the_pressure_grid() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for loose grain flight");
        let params = gpu.storage_uniform(&Params {
            nx: 8,
            ny: 8,
            ncell: 64,
            np: 1,
            h: 1.0,
            s: 0.5,
            top: 8.0,
            ceil: 16.0,
            g: 9.81,
            grow: u32::MAX,
            dt: 0.01,
            ..Params::default()
        });
        let source = format!("{}{}", include_str!("shaders/g2p.wgsl"), include_str!("shaders/granular_contact.wgsl"));
        let module = gpu.module("loose grain flight", &source, 10);
        let buffers: Vec<_> = (0..10).map(|_| gpu.storage("loose input", 16384)).collect();
        let refs: Vec<_> = buffers.iter().collect();
        let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
        let op = Op { pipe: gpu.pipe(&module, "g2p"), bind, groups: Dispatch::Direct([1, 1]) };
        let initial = Part { x: [3.25, 3.25], v: [2.0, 3.0], m: 1, r: 16 | 32, ..Part::default() };
        gpu.queue.write_buffer(&buffers[0], 0, bytemuck::bytes_of(&initial));
        let mut table = [0.0f32; 16];
        table[8..].copy_from_slice(&[0.0, 0.0, 0.0, 0.0, 0.008, 0.4, 6.0, 0.0]);
        gpu.queue.write_buffer(&buffers[9], 0, bytemuck::cast_slice(&table));
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            gpu.encode(&mut pass, &[op]);
        }
        gpu.queue.submit([enc.finish()]);
        let bytes = gpu.read(&buffers[0], 48).unwrap();
        let flying: Part = bytemuck::pod_read_unaligned(&bytes);
        assert!((flying.v[0] - 2.0).abs() < 1e-6);
        assert!((flying.v[1] - (3.0 - 9.81 * 0.01)).abs() < 1e-5);
        assert!((flying.x[0] - (3.25 + 2.0 * 0.01)).abs() < 1e-5);
        assert!((flying.x[1] - (3.25 + flying.v[1] * 0.01)).abs() < 1e-5);
        let bytes = gpu.read(&buffers[4], 32).unwrap();
        let stat: &[u32] = bytemuck::cast_slice(&bytes);
        assert_eq!(stat[0], 0, "loose velocity must not size the pressure CFL");
        assert!(f32::from_bits(stat[4]) > 0.0);
        assert_eq!(&stat[5..7], &[0, 0]);
        assert_eq!(stat[7], 1, "a loose parcel keeps the closure's dispatches on");
        // Only a jet parcel near its incident speed keeps them on: a quarter of sqrt(400 g d), 1.4 m/s at 8 mm.
        for (y, v, r, pending) in [(10.0, -10.0, super::JET, 1u32), (10.0, -10.0, 0, 0), (3.25, 0.0, super::JET, 0)] {
            let p = Part { x: [3.25, y], v: [0.0, v], m: 1, r, ..Part::default() };
            gpu.queue.write_buffer(&buffers[0], 0, bytemuck::bytes_of(&p));
            gpu.queue.write_buffer(&buffers[4], 0, bytemuck::cast_slice(&[0u32; 8]));
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                gpu.encode(&mut pass, &[op]);
            }
            gpu.queue.submit([enc.finish()]);
            let bytes = gpu.read(&buffers[4], 32).unwrap();
            let stat: &[u32] = bytemuck::cast_slice(&bytes);
            assert_eq!(stat[7], pending, "y{y} v{v} r{r}");
        }
        let scatter = gpu.module("loose exclusion", include_str!("shaders/p2g.wgsl"), 5);
        let bind = gpu.bind(&scatter, Cfg::default(), &params, &[&buffers[0], &buffers[5], &buffers[6], &buffers[7], &buffers[8]]);
        let scatter = Op { pipe: gpu.pipe(&scatter, "p2g"), bind, groups: Dispatch::Direct([1, 1]) };
        for loose in [true, false] {
            let p = Part { r: if loose { 16 | 32 } else { 0 }, ..flying };
            gpu.queue.write_buffer(&buffers[0], 0, bytemuck::bytes_of(&p));
            gpu.queue.write_buffer(&buffers[6], 0, bytemuck::cast_slice(&[0u32; 64]));
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                gpu.encode(&mut pass, &[scatter]);
            }
            gpu.queue.submit([enc.finish()]);
            let bytes = gpu.read(&buffers[6], 256).unwrap();
            let counts: &[u32] = bytemuck::cast_slice(&bytes);
            assert_eq!(counts.iter().sum::<u32>(), u32::from(!loose));
        }
    }
}
