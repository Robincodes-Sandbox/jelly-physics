//! The viewer's WebGPU path (ADR 0032): a scene's starting matter handed to the GPU solver, which steps and draws
//! into a canvas without waiting on the GPU. Liquid of one density in fixed terrain, as the solver takes it; any
//! other scene is refused with the reason, and the viewer runs the CPU wasm instead. No logic lives here. Built for
//! wasm32 only: natively the solver has `jp live`.
#![cfg(target_arch = "wasm32")]

use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use jp_sim::Command;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct GpuView {
    live: Live,
    adapter: String,
    tick_s: f32,
    ticks: u64,
    reset_at: u64,
}

#[wasm_bindgen]
impl GpuView {
    /// A view of `scene` at `pixel_size_m` on the canvas, with room for `extra` poured particles.
    pub async fn create(canvas: HtmlCanvasElement, scene: u32, pixel_size_m: f32, extra: u32) -> Result<GpuView, JsError> {
        let id = SceneId::from_index(scene).ok_or_else(|| JsError::new(&format!("no scene {scene}")))?;
        let (mut sim, sc) = new_sim(id, pixel_size_m).map_err(|e| JsError::new(&e))?;
        // Matter scripted after the start, or poured and pushed over time, would need the CPU's commands each tick.
        let over_time = |c: &Command| matches!(c, Command::Pour { .. } | Command::Push { .. });
        if sc.commands.iter().any(|c| c.tick > 0 || over_time(&c.command)) {
            return Err(JsError::new("the scene scripts matter over time; the GPU solver takes it once"));
        }
        let start = commands_at(&sc, 0);
        sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).map_err(|e| JsError::new(&e))?;
        if !sim.bodies.is_empty() {
            return Err(JsError::new("bodies run on the CPU solver"));
        }
        let (w, h) = (canvas.width(), canvas.height());
        let live = Live::create(wgpu_target(canvas), w, h, &sim.world, &sim.table, &sim.settings, extra).await.map_err(|e| JsError::new(&e))?;
        let adapter = live.matter.adapter.clone();
        Ok(GpuView { live, adapter, tick_s: 1.0 / sim.settings.tick_hz as f32, ticks: 0, reset_at: 0 })
    }

    /// `ticks` ticks with the pointer at (x, y) in canvas pixels from the top left, pouring `width_px` world pixels
    /// wide or pushing, then one picture.
    pub fn frame(&mut self, ticks: u32, x: f32, y: f32, pour: bool, push: bool, width_px: u32) -> Result<(), JsError> {
        let input = Input { x, y, pour, push, width_px };
        for _ in 0..ticks {
            self.live.tick(self.tick_s, input).map_err(|e| JsError::new(&e))?;
            self.ticks += 1;
        }
        self.live.present().map_err(|e| JsError::new(&e))
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.live.resize(width, height);
    }

    pub fn reset(&mut self) {
        self.live.reset();
        self.reset_at = self.ticks;
    }

    /// Simulated seconds since the start or the last reset.
    pub fn seconds(&self) -> f64 {
        (self.ticks - self.reset_at) as f64 * f64::from(self.tick_s)
    }

    pub fn particles(&self) -> u32 {
        self.live.particles()
    }

    pub fn substeps(&self) -> u32 {
        self.live.substeps
    }

    pub fn vmax(&self) -> f32 {
        self.live.vmax
    }

    pub fn adapter(&self) -> String {
        self.adapter.clone()
    }

    /// Destroys the device, to try the viewer's fallback.
    pub fn lose(&self) {
        self.live.lose_device();
    }

    /// Why the device can no longer be used, once it can't.
    pub fn failed(&self) -> Option<String> {
        self.live.failed()
    }
}

fn wgpu_target(canvas: HtmlCanvasElement) -> jp_gpu::wgpu::SurfaceTarget<'static> {
    jp_gpu::wgpu::SurfaceTarget::Canvas(canvas)
}
