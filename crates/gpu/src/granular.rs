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
