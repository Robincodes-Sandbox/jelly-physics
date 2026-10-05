//! Counter-based random numbers: a value is a pure function of (seed, tick, entity, purpose), so it never depends on
//! the order in which things asked.

#[inline]
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn random_u64(seed: u64, tick: u64, entity: u64, purpose: u32) -> u64 {
    let a = mix(seed ^ 0x9e37_79b9_7f4a_7c15);
    let b = mix(a ^ tick);
    let c = mix(b ^ entity);
    mix(c ^ u64::from(purpose))
}

/// Uniform in [0, 1) with 24 bits.
pub fn random_unit(seed: u64, tick: u64, entity: u64, purpose: u32) -> f32 {
    (random_u64(seed, tick, entity, purpose) >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_counter_same_value_and_inputs_matter() {
        assert_eq!(random_u64(1, 2, 3, 4), random_u64(1, 2, 3, 4));
        assert_ne!(random_u64(1, 2, 3, 4), random_u64(1, 2, 3, 5));
        assert_ne!(random_u64(1, 2, 3, 4), random_u64(1, 3, 3, 4));
        let mean: f32 = (0..10_000).map(|i| random_unit(7, 0, i, 0)).sum::<f32>() / 10_000.0;
        assert!((mean - 0.5).abs() < 0.02);
    }
}
