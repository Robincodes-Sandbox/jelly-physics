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
pub(crate) const JET: u32 = 1;
pub(crate) fn impact_seed(serial: u64) -> u8 {
    rng::random_u64(0, serial, 0, PURPOSE_JET + 1) as u8
}

pub(crate) struct Spray {
    pub ops: Vec<crate::kernels::Op>,
    pub at: usize,
    pub on: bool,
}
impl Spray {
    pub fn new(gpu: &mut crate::kernels::Gpu, module: &crate::kernels::Module, bind: usize, cells: u32, capacity: u32, at: usize) -> Self {
        use crate::kernels::{Op, groups};
        let ops = [("spray_clear", cells), ("spray_bins", capacity), ("spray_resolve", cells)]
            .into_iter()
            .map(|(entry, n)| Op { pipe: gpu.pipe(module, entry), bind, groups: groups(n) })
            .collect();
        Self { ops, at, on: false }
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
