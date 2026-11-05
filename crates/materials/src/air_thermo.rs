//! Air cp(T), #154: a caloric law shared by GPU readback and checks. GPU equivalents live in common.wgsl.
//! The slope in settings.toml fits NIST/JANAF N2/O2/Ar sensible enthalpy within 1% over 300..2273 K.

/// Enthalpy divided by ambient cp, kelvin-equivalent, for temperature rise `dt_k`.
pub fn heat_ratio(dt_k: f32, slope_per_k: f32) -> f32 {
    dt_k * (1.0 + 0.5 * slope_per_k * dt_k)
}

/// The stable quadratic inverse (no subtracting nearly equal numbers at ambient).
pub fn temperature_rise(heat_ratio_k: f32, slope_per_k: f32) -> f32 {
    2.0 * heat_ratio_k / (1.0 + (1.0 + 2.0 * slope_per_k * heat_ratio_k).max(0.0).sqrt())
}

pub(crate) fn validate(slope: f32) -> Result<(), crate::LoadError> {
    if !slope.is_finite() || !(0.0..=1e-3).contains(&slope) {
        return Err(crate::LoadError("settings: air.heat_capacity_slope_per_k must be finite in 0..0.001 /K".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensible_energy_matches_nist_air_and_inverts() {
        // NIST WebBook Chase1998 Shomate N2/O2, mass fractions .755/.232; .013 monatomic Ar, cp=5R/(2M).
        // Integrated from293.15K; cp0=1005, beta=1.6e-4. Reference J/kg, not model-generated expectations.
        for (tk, joules) in [(500.0, 209801.0), (1000.0, 752831.0), (1500.0, 1342576.0), (2000.0, 1958526.0), (2273.15, 2302056.0)] {
            let dt = tk - 293.15;
            let h = heat_ratio(dt, 1.6e-4);
            assert!((1005.0 * h / joules - 1.0).abs() < 0.011);
            assert!((temperature_rise(h, 1.6e-4) - dt).abs() < 0.001);
        }
        for dt in [-70.0, 0.0, 0.001, 80.0] {
            assert!((temperature_rise(heat_ratio(dt, 1.6e-4), 1.6e-4) - dt).abs() < 1e-4);
            assert_eq!(heat_ratio(dt, 0.0), dt);
            assert_eq!(temperature_rise(dt, 0.0), dt);
        }
    }
}
