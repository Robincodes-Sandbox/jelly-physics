//! Fixed-step time. The simulation counts ticks; seconds are derived, never read from a clock.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedStep {
    pub tick_hz: u32,
}

impl FixedStep {
    pub fn dt_s(&self) -> f32 {
        1.0 / self.tick_hz as f32
    }
    pub fn seconds(&self, tick: u64) -> f64 {
        tick as f64 / f64::from(self.tick_hz)
    }
    pub fn ticks(&self, seconds: f64) -> u64 {
        (seconds * f64::from(self.tick_hz)).round() as u64
    }
}
