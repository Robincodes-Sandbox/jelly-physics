//! The viewer's WebGPU path (ADR 0032): a scene's starting matter handed to the GPU solver, which steps and draws
//! into a canvas without waiting on the GPU. Liquid of one density in fixed terrain, as the solver takes it; any
//! other scene is refused with the reason, and the viewer runs the CPU wasm instead. No logic lives here. Built for
//! wasm32 only: natively the solver has `jp live`.
#![cfg(target_arch = "wasm32")]

use jp_gpu::{Input, Live, Rows};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use jp_render::{render, View};
use jp_sim::{Command, Sim};
use jp_world::{Particles, Spawn};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct GpuView {
    live: Live,
    adapter: String,
    tick_s: f32,
    ticks: u64,
    reset_at: u64,
    /// For the side-by-side page: the start's sim, whose terrain and table draw the particles read back with the
    /// CPU's renderer, and its view; and the last picture with the tick it shows.
    mirror: Option<(Sim, View)>,
    picture: Vec<u8>,
    picture_tick: u64,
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
        let mut live = Live::create(wgpu_target(canvas), w, h, &sim.world, &sim.table, &sim.settings, extra).await.map_err(|e| JsError::new(&e))?;
        live.show(&jp_harness::look::gpu_look(&sim, sc.view));
        Ok(GpuView::of(live, &sim, 0, None))
    }

    /// Start `i` of `jp_harness::twin::STARTS` after its first tick on the CPU, as the CPU pane starts it. On the
    /// canvas the solver draws by the CPU renderer's rules on the GPU; without one it draws nothing and `picture`
    /// gives the particles drawn by the CPU's renderer itself, a frame or two late, with the tick they show.
    pub async fn start(canvas: Option<HtmlCanvasElement>, i: u32, extra: u32) -> Result<GpuView, JsError> {
        let (sim, scene) = jp_harness::twin::start(i, false).map_err(|e| JsError::new(&e))?;
        let view = scene.view;
        let (w, h) = (view.w as u32, view.h as u32);
        let mut live = match canvas {
            Some(c) => {
                let (cw, ch) = (c.width(), c.height());
                Live::create(wgpu_target(c), cw, ch, &sim.world, &sim.table, &sim.settings, extra).await
            }
            None => Live::offscreen(w, h, &sim.world, &sim.table, &sim.settings, extra).await,
        }
        .map_err(|e| JsError::new(&e))?;
        live.show(&jp_harness::look::gpu_look(&sim, view));
        let mirrored = !live.has_surface();
        let mut v = GpuView::of(live, &sim, sim.tick, None);
        if mirrored {
            v.mirror = Some((sim, view));
        }
        Ok(v)
    }

    /// As `frame` with the CPU's pour, `width` world pixels from (x, y), y up, while `pour` is set; without a canvas,
    /// a copy of the particles is asked for after the ticks.
    #[allow(clippy::too_many_arguments)]
    pub fn frame_rows(&mut self, ticks: u32, x: i32, y: i32, width: i32, rows_per_s: f32, pour: bool) -> Result<(), JsError> {
        let rows = pour.then_some(Rows { x, y, width, rows_per_s });
        let input = Input { rows, ..Input::default() };
        for _ in 0..ticks {
            self.live.tick(self.tick_s, input).map_err(|e| JsError::new(&e))?;
            self.ticks += 1;
        }
        if self.mirror.is_some() {
            self.live.request_particles(self.ticks);
            return Ok(());
        }
        self.live.present().map_err(|e| JsError::new(&e))
    }

    /// Whether a new picture has landed since the last call; `picture` and `picture_tick` then give it.
    pub fn take_picture(&mut self) -> bool {
        let Some((tick, parts)) = self.live.take_particles() else { return false };
        let Some((sim, view)) = self.mirror.as_mut() else { return false };
        let water = sim.table.id("water").unwrap_or_default();
        let mass = sim.table.get(water).map_or(0.0, |m| m.pixel_mass_kg(sim.settings.pixel_size_m));
        sim.world.particles = Particles::default();
        for p in parts {
            sim.world.particles.push(Spawn {
                x_m: p[0],
                y_m: p[1],
                vx_m_s: p[2],
                vy_m_s: p[3],
                mass_kg: mass,
                material: water,
                seed: 0,
                enthalpy_j_kg: 0.0,
                moisture: 0.0,
            });
        }
        self.picture = render(&sim.snapshot(), &sim.table, *view).rgba;
        self.picture_tick = tick;
        true
    }

    /// The last picture, RGBA rows from the top, the view's width by height.
    pub fn picture(&self) -> Vec<u8> {
        self.picture.clone()
    }

    pub fn picture_tick(&self) -> f64 {
        self.picture_tick as f64
    }

    /// Ticks run, the start's first included, as `jp_tick` counts them on the CPU.
    pub fn ticks(&self) -> f64 {
        self.ticks as f64
    }

    /// Frames the last particle copy has been waited on: the GPU is that far behind the ticks asked of it.
    pub fn behind(&self) -> u32 {
        self.live.readback_waited()
    }

    /// `ticks` ticks with the pointer at (x, y) in canvas pixels from the top left, pouring `width_px` world pixels
    /// wide or pushing, then one picture.
    pub fn frame(&mut self, ticks: u32, x: f32, y: f32, pour: bool, push: bool, width_px: u32) -> Result<(), JsError> {
        let input = Input { x, y, pour, push, width_px, rows: None };
        for _ in 0..ticks {
            self.live.tick(self.tick_s, input).map_err(|e| JsError::new(&e))?;
            self.ticks += 1;
        }
        self.live.present().map_err(|e| JsError::new(&e))
    }

    fn of(live: Live, sim: &Sim, ticks: u64, mirror: Option<(Sim, View)>) -> GpuView {
        let adapter = live.matter.adapter.clone();
        let tick_s = 1.0 / sim.settings.tick_hz as f32;
        GpuView { live, adapter, tick_s, ticks, reset_at: 0, mirror, picture: Vec::new(), picture_tick: 0 }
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
