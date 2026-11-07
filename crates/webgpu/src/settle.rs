//! Settle mode and steady state for the page (ADR 0111, pixel-game-4#269, #270): the world's "settled" signal for a
//! turn-based loop, the status line, and settle mode switched on or off. Glue only; the law is jp-gpu's sleep.

use crate::GpuView;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    /// Whether nothing holding matter is awake: at rest until something disturbs it. From the last readback.
    pub fn settled(&self) -> bool {
        self.live.settled()
    }

    /// Seconds since anything holding matter was last disturbed (the youngest 8 px region's age).
    pub fn settle_since_s(&self) -> f32 {
        self.live.settle_since_s()
    }

    /// The regions holding matter as numbers: on the full sim, settling, asleep, then the youngest awake region's age
    /// in seconds (-1 with none awake), and 1 when settled.
    pub fn settle_counts(&self) -> Vec<f32> {
        let r = self.live.settle_reading();
        let hz = self.sim.settings.tick_hz.max(1) as f32;
        vec![
            r.full as f32,
            r.settling as f32,
            r.asleep as f32,
            r.awake_age.map_or(-1.0, |a| a as f32 / hz),
            if self.live.settled() { 1.0 } else { 0.0 },
            r.quiet as f32,
        ]
    }

    /// Settle mode on or off from the next tick (settings.toml `[settle_mode]`), the water's lapping with it.
    pub fn set_settle_mode(&mut self, on: bool) {
        let settings = self.sim.settings.clone();
        self.live.set_settle_mode(on && settings.settle_mode.enabled, &settings);
    }
}
