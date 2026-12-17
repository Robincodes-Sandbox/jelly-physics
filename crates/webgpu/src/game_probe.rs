//! What the game harness (`tools/game-check.mjs`, pixel-game-4#9) reads of the matter: the particle copy the impacts
//! already take each frame, and the solver's substep cap. Reading only; nothing here changes the world.

use crate::GpuView;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    /// Presentation only. Set at scene creation before populating the world.
    pub fn view_history(&mut self, limit: u32, separate_sprite: bool) {
        self.live.retain_positions(limit);
        self.live.separate_locator(separate_sprite);
    }

    pub fn view_phase(&mut self, alpha: f32) {
        self.live.view_phase(alpha);
    }

    /// Resolve after feedback submitted by the preceding fixed step.
    pub fn completed(&self) -> web_sys::js_sys::Promise {
        let done = self.live.completion();
        wasm_bindgen_futures::future_to_promise(async move {
            done.await.map_err(JsValue::from_str)?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// The last particle copy `sense` took, five numbers a particle: x, y in world pixels, vx, vy in m/s, material.
    pub fn copy(&self) -> Vec<f32> {
        self.sensed.copy.clone()
    }

    /// The tick the last copy was asked for at, as `ticks` counts; -1 before the first lands.
    pub fn copy_tick(&self) -> f64 {
        if self.sensed.copy.is_empty() && self.sensed.copy_tick == 0.0 { -1.0 } else { self.sensed.copy_tick }
    }

    /// Most substeps the solver takes in a tick; a tick at the cap is a blow-up, reported, not a throttle.
    pub fn substep_cap(&self) -> u32 {
        self.sim.settings.matter.max_substeps
    }
}
