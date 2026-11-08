//! Settle mode and steady state (ADR 0116, pixel-game-4#269 and #270): game choices on how fast disturbed matter comes
//! to rest and how water at rest looks, not measurements. Read only by the GPU's sleep (`[settle]` on) and the view.

use serde::Deserialize;

/// A disturbed 8 px region runs the full sim for `full_s`, then its awake particles' velocities are damped at a rate
/// that ramps from zero to `damping_per_s` over `ramp_s`, so it reaches `[settle]`'s still speed and falls asleep
/// through the sleep it already has. Disturbed: a ground edit, a body that moved, matter spawned, or a particle faster
/// than `disturb_px_s` within reach. Water asleep laps on the draw only, a travelling wave of `lap_px` on its splat.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SettleModeSettings {
    /// Off, a region keeps the full sim until the sleep's own law finds it still (the reference).
    pub enabled: bool,
    /// The full sim a region runs after it was last disturbed, seconds.
    pub full_s: f32,
    /// The damping's ramp from zero to `damping_per_s` once `full_s` is past, seconds.
    pub ramp_s: f32,
    /// The damping's full rate, 1/s: velocity falls by e each 1/rate seconds. At 10, free fall under it tops out near
    /// g/10, 65 px/s at 1.5 cm a pixel, under `disturb_px_s`, so damped matter never disturbs itself.
    pub damping_per_s: f32,
    /// A particle faster than this, px/s, disturbs every region in its reach: a blast's spray, a fall, a pour's stream.
    pub disturb_px_s: f32,
    /// Past the ramp and this long again, seconds, a region is quiet: its residual motion (the solver's jitter in water
    /// at rest, a few px/s that never falls under `[settle] still_px_s`) no longer keeps it awake, only a particle in
    /// reach faster than `quiet_px_s` or one from a region not yet quiet does.
    pub quiet_s: f32,
    pub quiet_px_s: f32,
    /// Water asleep, its surface's travelling wave: the height, px, the wavelength, px, and the period, s.
    pub lap_px: f32,
    pub lap_wavelength_px: f32,
    pub lap_period_s: f32,
}

impl Default for SettleModeSettings {
    fn default() -> SettleModeSettings {
        SettleModeSettings {
            enabled: true,
            full_s: 3.0,
            ramp_s: 1.0,
            damping_per_s: 10.0,
            disturb_px_s: 100.0,
            quiet_s: 0.5,
            quiet_px_s: 30.0,
            lap_px: 0.9,
            lap_wavelength_px: 48.0,
            lap_period_s: 3.2,
        }
    }
}

impl SettleModeSettings {
    /// The full window, the ramp and the quiet time in ticks at `tick_hz`, each at least one and held under a day.
    pub fn ticks(&self, tick_hz: u32) -> (u32, u32, u32) {
        let hz = tick_hz.clamp(1, 1000) as f32;
        let t = |s: f32| if s.is_finite() { (s.max(0.0) * hz).round().clamp(1.0, 5.0e6) as u32 } else { 1 };
        (t(self.full_s), t(self.ramp_s), t(self.quiet_s))
    }

    /// The damping's factor per tick at full rate, in (0, 1].
    pub fn damping_per_tick(&self, tick_hz: u32) -> f32 {
        let k = if self.damping_per_s.is_finite() { self.damping_per_s.clamp(0.0, 1000.0) } else { 0.0 };
        (-k / tick_hz.clamp(1, 1000) as f32).exp()
    }

    /// The lap's wave for the view: height px, wavenumber rad/px, angular frequency rad/s; zeros when off.
    pub fn lap(&self) -> [f32; 3] {
        let ok = self.enabled && [self.lap_px, self.lap_wavelength_px, self.lap_period_s].iter().all(|v| v.is_finite());
        if !ok || self.lap_wavelength_px < 1.0 || self.lap_period_s < 0.05 {
            return [0.0; 3];
        }
        let tau = std::f32::consts::TAU;
        [self.lap_px.clamp(0.0, 3.0), tau / self.lap_wavelength_px, tau / self.lap_period_s]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_and_damping_come_out_bounded() {
        let s = SettleModeSettings::default();
        assert_eq!(s.ticks(60), (180, 60, 30));
        let f = s.damping_per_tick(60);
        assert!((f - (-10.0f32 / 60.0).exp()).abs() < 1e-6, "{f}");
        let bad = SettleModeSettings { full_s: f32::NAN, damping_per_s: f32::INFINITY, lap_px: f32::NAN, ..s };
        assert_eq!(bad.ticks(60).0, 1);
        assert!(bad.damping_per_tick(60).is_finite());
        assert_eq!(bad.lap(), [0.0; 3]);
    }
}
