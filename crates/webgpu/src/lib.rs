//! WebGPU viewer bindings (ADR 0032). The live GPU solver draws the scene directly into the canvas.
#![cfg(target_arch = "wasm32")]

use jp_gpu::{Input, Live, Rows};
use jp_materials::{Family, MaterialId};
use jp_render::{View, render};
use jp_scene::scenes::SceneId;
use jp_scene::start::{commands_at, new_sandbox_with, new_sim_with};
use jp_sim::{Command, PixelRect, Sim};
use jp_world::{Particles, Spawn};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

mod artillery;
mod boundary;
mod carried;
mod character;
mod entities;
mod explosives;
mod figure_world;
mod game_loop;
mod game_probe;
mod gelatin;
mod growth;
mod laser;
mod machine;
mod materials;
mod objects;
mod platforms;
mod props;
mod robots;
mod runner;
mod settle;
mod shapes;
mod snapshot;
mod sprayer;
mod steps;
mod strike;
mod tank;
mod vessels;
mod workshop;

const _: () = assert!(jp_bodies::BODIES_MAX == jp_gpu::MAX_BODIES);

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
}

/// Panics reach the console with their message, not as a bare "unreachable" (a wasm trap carries nothing else).
fn panic_to_console() {
    std::panic::set_hook(Box::new(|info| console_error(&format!("rust panic: {info}"))));
}

#[wasm_bindgen]
pub struct GpuView {
    live: Live,
    adapter: String,
    tick_s: f32,
    ticks: u64,
    reset_at: u64,
    /// The start's sim: the record of the ground, edited as the GPU's is, with the table and seeds its colours come
    /// from. For the side-by-side page it also draws the particles read back with the CPU's renderer, in `mirror`,
    /// with the last picture and the tick it shows.
    sim: Sim,
    mirror: Option<View>,
    picture: Vec<u8>,
    picture_tick: u64,
    /// Drawn bodies (ADR 0041): their rigid step on `sim`, stamped into the GPU's terrain each tick.
    bodies: jp_scene::bodies::Coupling,
    /// The heat tool for the next frame's ticks: canvas x, y, width in world pixels, 1 to warm or -1 to cool.
    warming: Option<(f32, f32, u32, f32)>,
    lighting: Option<(f32, f32, u32)>,
    /// The game (ADR 0064, 0068): its view of the loose matter, and its rules with everything in flight.
    sensed: strike::Sensed,
    play: jp_play::Play,
    /// Held ground (pixel-game-4#224): what fell of it since the layout.
    hold: platforms::Ledger,
    /// The streams held on, by host (artillery.rs, pixel-game-4#265).
    holds: std::collections::BTreeMap<u32, artillery::Hold>,
    /// Who controls each host and whose turn it is (game_loop.rs, pixel-game-4#274).
    game: jp_play::game::Game,
    /// The figures (character.rs, pixel-game-4#271).
    cast: character::Cast,
    robots: Vec<robots::Enemy>,
    player: Option<runner::Player>,
    carried: carried::Carried,
    entities: entities::Cast,
    gelatin: gelatin::Gelatin,
    props: props::Props,
    /// The streams' set widths and books (sprayer.rs, pixel-game-4#191).
    sprays: sprayer::Sprays,
    /// Energetic/explosive materials (gunpowder, nitroglycerin, C4, thermite) and Spark tool.
    explosives: explosives::Explosives,
    /// Fixed-ground pressure vessels & hydraulic overpressure cracking.
    vessels: vessels::Vessels,
    /// The eraser cuts loose bodies (workshop.rs).
    cuts_loose: bool,
    growth: growth::Growth,
    /// True while waiting for a full GPU particle + state readback for `take_setup_snapshot`.
    snapshot_prefix: Option<Vec<u8>>,
    snapshot_extensions: Vec<u8>,
}

#[wasm_bindgen]
impl GpuView {
    /// A view of `scene` at `pixel_size_m` on the canvas, with room for `extra` poured particles. `play_pixel_m` is
    /// the play pixel the quality divides: 1.5 cm times the world scale (pixel-game-4#218).
    pub async fn create(canvas: HtmlCanvasElement, scene: u32, pixel_size_m: f32, play_pixel_m: f32, extra: u32) -> Result<GpuView, JsError> {
        panic_to_console();
        let id = SceneId::from_index(scene).ok_or_else(|| JsError::new(&format!("no scene {scene}")))?;
        let (mut sim, sc) = materials::table().and_then(|t| new_sim_with(id, pixel_size_m, play_pixel_m, t)).map_err(|e| JsError::new(&e))?;
        // Matter scripted after the start, or poured and pushed over time, would need the CPU's commands each tick.
        let over_time = |c: &Command| matches!(c, Command::Pour { .. } | Command::Push { .. });
        if sc.commands.iter().any(|c| c.tick > 0 || over_time(&c.command)) {
            return Err(JsError::new("the scene scripts matter over time; the GPU solver takes it once"));
        }
        let start = commands_at(&sc, 0);
        sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).map_err(|e| JsError::new(&e))?;
        if !sim.bodies.is_empty() {
            return Err(JsError::new("a scene's own bodies run on the CPU solver"));
        }
        if id == SceneId::Sandbox {
            boundary::protect(&mut sim, sc.view.w as i32, sc.view.h as i32);
        }
        let (w, h) = (canvas.width(), canvas.height());
        let mut live = Live::create(wgpu_target(canvas), w, h, &sim.world, &sim.table, &sim.settings, extra).await.map_err(|e| JsError::new(&e))?;
        live.show(&jp_scene::look::gpu_look(&sim, sc.view));
        GpuView::of(live, sim, 0, None)
    }

    /// An empty sandbox sized to `inner_w` by `inner_h` play pixels inside the walls, matching the viewport's aspect.
    pub async fn create_sandbox(
        canvas: HtmlCanvasElement,
        inner_w: i32,
        inner_h: i32,
        pixel_size_m: f32,
        play_pixel_m: f32,
        extra: u32,
    ) -> Result<GpuView, JsError> {
        panic_to_console();
        let (mut sim, sc) = materials::table().and_then(|t| new_sandbox_with(inner_w, inner_h, pixel_size_m, play_pixel_m, t)).map_err(|e| JsError::new(&e))?;
        steps::apply(&mut sim.settings);
        let start = commands_at(&sc, 0);
        sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).map_err(|e| JsError::new(&e))?;
        boundary::protect(&mut sim, sc.view.w as i32, sc.view.h as i32);
        let (w, h) = (canvas.width(), canvas.height());
        let mut live = Live::create(wgpu_target(canvas), w, h, &sim.world, &sim.table, &sim.settings, extra).await.map_err(|e| JsError::new(&e))?;
        // Compensate coarse-pixel thermal inertia relative to desktop high-res 0.75 cm pixels (conduction ~ 1/s^2)
        // so mobile low quality (3.75 cm) melts ice on lava and burns tar at the same brisk pace.
        let heat_rate = (pixel_size_m / 0.0075).powi(2).clamp(1.0, 25.0);
        live.set_heat_rate(heat_rate);
        live.show(&jp_scene::look::gpu_look(&sim, sc.view));
        GpuView::of(live, sim, 0, None)
    }

    /// The sandbox stacked `flats` times with an island in each (ADR 0050), drawn one flat behind another.
    pub async fn create_flats(canvas: HtmlCanvasElement, flats: u32, pixel_size_m: f32, play_pixel_m: f32, extra: u32) -> Result<GpuView, JsError> {
        let (mut sim, sc) = materials::table().and_then(|t| new_sim_with(SceneId::Sandbox, pixel_size_m, play_pixel_m, t)).map_err(|e| JsError::new(&e))?;
        let d = jp_scene::scenes::sandbox_density_at(pixel_size_m, play_pixel_m);
        let (start, view) = jp_scene::flats::island(flats, d, &sim.table, &sc);
        sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).map_err(|e| JsError::new(&e))?;
        let (w, h) = (canvas.width(), canvas.height());
        let mut live = Live::create(wgpu_target(canvas), w, h, &sim.world, &sim.table, &sim.settings, extra).await.map_err(|e| JsError::new(&e))?;
        let mut look = jp_scene::look::gpu_look(&sim, view);
        jp_scene::flats::look(&mut look, flats, d, sc.view);
        live.show(&look);
        GpuView::of(live, sim, 0, None)
    }

    /// The flat the pointer's tools act on, 0 the front.
    pub fn set_flat(&mut self, flat: u32) {
        self.live.set_flat(flat);
    }

    /// The flats as one landscape in depth (ADR 0050, the default), or with `on` false as cards one behind another.
    pub fn depth_look(&mut self, on: bool) {
        self.live.set_depth_look(on);
    }

    /// Liquid crossing between the flats (ADR 0050 stage C, the default), or with `on` false each flat on its own.
    pub fn crossing(&mut self, on: bool) {
        self.live.set_crossing(on);
    }

    /// Flats in the view.
    pub fn flats(&self) -> u32 {
        self.live.flats().0
    }

    /// Start `i` of `jp_scene::twin::STARTS` after its first tick on the CPU, as the CPU pane starts it. On the
    /// canvas the solver draws by the CPU renderer's rules on the GPU; without one it draws nothing and `picture`
    /// gives the particles drawn by the CPU's renderer itself, a frame or two late, with the tick they show.
    pub async fn start(canvas: Option<HtmlCanvasElement>, i: u32, extra: u32) -> Result<GpuView, JsError> {
        let (sim, scene) = jp_scene::twin::start(i, false).map_err(|e| JsError::new(&e))?;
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
        live.show(&jp_scene::look::gpu_look(&sim, view));
        let mirror = (!live.has_surface()).then_some(view);
        let tick = sim.tick;
        GpuView::of(live, sim, tick, mirror)
    }

    /// As `frame` with the CPU's pour of `material`, `width` world pixels from (x, y), y up, while `pour` is set;
    /// without a canvas,
    /// a copy of the particles is asked for after the ticks.
    #[allow(clippy::too_many_arguments)]
    pub fn frame_rows(&mut self, ticks: u32, x: i32, y: i32, width: i32, rows_per_s: f32, pour: bool, material: u16) -> Result<(), JsError> {
        let rows = pour.then_some(Rows { x, y, width, rows_per_s });
        let input = Input { rows, material, ..Input::default() };
        for _ in 0..ticks {
            self.bodies.tick(&mut self.sim, &mut self.live, self.tick_s);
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
        let Some(view) = self.mirror else { return false };
        let Some((tick, parts, materials)) = self.live.take_particles() else { return false };
        let sim = &mut self.sim;
        let s = sim.settings.pixel_size_m;
        sim.world.particles = Particles::default();
        for (p, (m, seed)) in parts.into_iter().zip(materials) {
            let material = MaterialId(m);
            let mass = sim.table.get(material).map_or(0.0, |m| m.pixel_mass_kg(s));
            sim.world.particles.push(Spawn {
                x_m: p[0],
                y_m: p[1],
                vx_m_s: p[2],
                vy_m_s: p[3],
                mass_kg: mass,
                material,
                seed,
                enthalpy_j_kg: 0.0,
                moisture: 0.0,
            });
        }
        self.picture = render(&sim.snapshot(), &sim.table, view).rgba;
        self.picture_tick = tick;
        true
    }

    /// Asks for the particles as they stand after the ticks run so far, for `take_print` (ADR 0049); false while an
    /// earlier copy is on its way. Not on the side-by-side page, whose pictures use the same copy.
    pub fn request_print(&mut self) -> bool {
        self.mirror.is_none() && self.snapshot_prefix.is_none() && self.live.request_pore(self.ticks)
    }

    /// The copy `request_print` asked for once it has landed, as "tick count hash", empty before. The hash is a
    /// wrapping sum of FNV-1a over each particle's x, y, vx, vy bits, material and seed, so the slots' order, which
    /// the GPU's appends do not fix, does not count.
    pub fn take_print(&mut self) -> String {
        if self.mirror.is_some() || self.snapshot_prefix.is_some() {
            return String::new();
        }
        let Some((tick, parts, materials)) = self.live.take_particles() else { return String::new() };
        let sum = parts.iter().zip(&materials).fold(0u64, |acc, (p, (m, seed))| {
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            let bytes = p.iter().flat_map(|v| v.to_bits().to_le_bytes()).chain(m.to_le_bytes()).chain([*seed]);
            for b in bytes {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
            acc.wrapping_add(h)
        });
        format!("{tick} {} {sum:016x}", parts.len())
    }

    /// For probes (pixel-game-4#140): the copy `request_print` asked for, once it has landed, as a line of numbers,
    /// "tick count asleep moving fast mean p50 p99 max" -- the particles, how many are asleep, how many move faster
    /// than 0.05 m/s and than 0.5 m/s, and the speeds' mean, median, 99th percentile and maximum in m/s. Empty before.
    pub fn take_motion(&mut self) -> String {
        if self.mirror.is_some() || self.snapshot_prefix.is_some() {
            return String::new();
        }
        let Some((tick, parts, _, asleep)) = self.live.take_particles_asleep() else { return String::new() };
        let mut v: Vec<f32> = parts.iter().zip(&asleep).map(|(p, asleep)| if *asleep { 0.0 } else { p[2].hypot(p[3]) }).collect();
        let n = v.len();
        let slept = asleep.iter().filter(|a| **a).count();
        let (slow, fast) = (v.iter().filter(|s| **s > 0.05).count(), v.iter().filter(|s| **s > 0.5).count());
        let mean = if n == 0 { 0.0 } else { v.iter().sum::<f32>() / n as f32 };
        v.sort_by(|a, b| a.total_cmp(b));
        let at = |q: f32| if n == 0 { 0.0 } else { v[((n - 1) as f32 * q) as usize] };
        format!("{tick} {n} {slept} {slow} {fast} {mean:.4} {:.4} {:.4} {:.3}", at(0.5), at(0.99), at(1.0))
    }

    /// The saturation S, 0 dry to 1 full, that sand, soil and every row holding pore water spawn at from now on
    /// (pixel-game-4#153, the page's water-content bar). The water is new, held in the grains' pores.
    pub fn set_wetness(&mut self, s: f32) {
        self.live.set_spawn_saturation(s);
    }

    /// Whether `material`'s grains hold pore water, so the water-content bar applies to them.
    pub fn holds_water(&self, material: u16) -> bool {
        self.live.holds_pore_water(material)
    }

    /// For probes (pixel-game-4#153): asks for a copy of the particles for `take_pore`; false while one is in flight.
    pub fn request_pore(&mut self) -> bool {
        self.mirror.is_none() && self.snapshot_prefix.is_none() && self.live.request_pore(self.ticks)
    }

    /// The copy `request_pore` asked for once it has landed, as JSON `{"tick":t,"grains":[[x_px,y_px,S,liquid],...],
    /// "water":[[x_px,y_px],...]}`, every grain of a row that holds pore liquid with its saturation and the material id of
    /// the liquid it holds (0 dry, pixel-game-4#193), and every particle of the reference pore fluid, y up; empty before.
    pub fn take_pore(&mut self) -> String {
        if self.mirror.is_some() || self.snapshot_prefix.is_some() {
            return String::new();
        }
        let Some((tick, grains, water)) = self.live.take_saturations() else { return String::new() };
        let list: Vec<String> = grains.iter().map(|[x, y, s, f]| format!("[{x:.1},{y:.1},{s:.3},{f}]")).collect();
        let water: Vec<String> = water.iter().map(|[x, y]| format!("[{x:.1},{y:.1}]")).collect();
        format!("{{\"tick\":{tick},\"grains\":[{}],\"water\":[{}]}}", list.join(","), water.join(","))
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
    /// wide of `material` or pushing, then one picture. The pour is the hose (ADR 0051) aimed `aim_rad` from straight
    /// down at `pressure_pa`; zero for both is the tap.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        ticks: u32,
        x: f32,
        y: f32,
        pour: bool,
        push: bool,
        width_px: u32,
        material: u16,
        aim_rad: f32,
        pressure_pa: f32,
    ) -> Result<(), JsError> {
        for _ in 0..ticks {
            self.tick_once(x, y, pour, push, width_px, material, aim_rad, pressure_pa)?;
        }
        self.present()
    }

    /// One tick as `frame` takes them, without the picture: the game's loop steps the engine a tick at a time, as
    /// many as the time owed, then draws once (pixel-game-4#17).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, x: f32, y: f32, pour: bool, push: bool, width_px: u32, material: u16, aim_rad: f32, pressure_pa: f32) -> Result<(), JsError> {
        self.tick_once(x, y, pour, push, width_px, material, aim_rad, pressure_pa)
    }

    /// The picture of the ticks run so far; the heat tool's and the fire brush's holds end with it.
    pub fn present(&mut self) -> Result<(), JsError> {
        self.warming = None;
        self.lighting = None;
        let s = self.sim.settings.pixel_size_m;
        self.gelatin.update_look(&mut self.live, &self.sim.table, s, self.sim.settings.play_pixel_m / s);
        self.live.present().map_err(|e| JsError::new(&e))
    }

    /// The hose's pressures, Pa, for a nozzle `width_px` wide: water's at its slowest and fastest jet (ADR 0051).
    pub fn hose_range(&self, width_px: u32) -> Vec<f32> {
        self.live.hose_range(self.tick_s, width_px).to_vec()
    }

    /// Leaves a hose running at canvas (x, y), `width_px` world pixels wide, beside whatever the pointer does
    /// (pixel-game-4#513), or moves and re-aims the one there. False for a material it cannot spray.
    pub fn set_hose(&mut self, x: f32, y: f32, width_px: u32, material: u16, aim_rad: f32, pressure_pa: f32) -> bool {
        let loose = self.sim.table.family(MaterialId(material)).is_some_and(|f| f != jp_materials::Family::Solid);
        if !loose || width_px == 0 || ![x, y, aim_rad, pressure_pa].iter().all(|v| v.is_finite()) {
            return false;
        }
        let owed = self.live.hose.map_or(0.0, |h| h.owed);
        self.explosives.arm_if_energetic(material);
        self.live.hose = Some(jp_gpu::Hose { x, y, width_px, material, aim_rad, pressure_pa, owed });
        true
    }

    /// How full the particle store is, 0 to 1, counted a few frames behind and never under.
    pub fn fullness(&self) -> f32 {
        self.live.fullness()
    }

    pub fn stop_hose(&mut self) {
        self.live.hose = None;
    }

    /// The exit speed, m/s, of `material` from the hose at `pressure_pa` through a nozzle `width_px` wide.
    pub fn hose_speed(&self, pressure_pa: f32, material: u16, width_px: u32) -> f32 {
        self.live.hose_speed(pressure_pa, material, self.tick_s, width_px)
    }

    fn of(mut live: Live, sim: Sim, ticks: u64, mirror: Option<View>) -> Result<GpuView, JsError> {
        // The sun on the screen (ADR 0076); the side-by-side page's mirror compares the unlit pictures.
        live.set_lighting(mirror.is_none());
        live.set_smoothing(mirror.is_none());
        let adapter = live.matter.adapter.clone();
        let tick_s = 1.0 / sim.settings.tick_hz as f32;
        let mut play = jp_play::Play::new(0).map_err(|e| JsError::new(&e))?;
        // The weapons of the world's scale (pixel-game-4#218); the game's own at x1.
        let k = jp_play::world_scale_of(sim.settings.play_pixel_m);
        if k != 1.0 {
            play.at_scale(k).map_err(|e| JsError::new(&e))?;
        }
        let explosives = explosives::Explosives::new(&sim.table);
        let vessels = vessels::Vessels::new(&sim.table);
        Ok(GpuView {
            live,
            adapter,
            tick_s,
            ticks,
            reset_at: 0,
            sim,
            mirror,
            picture: Vec::new(),
            picture_tick: 0,
            bodies: Default::default(),
            warming: None,
            lighting: None,
            sensed: Default::default(),
            play,
            hold: Default::default(),
            holds: Default::default(),
            game: jp_play::game::Game::new().map_err(|e| JsError::new(&e))?,
            cast: Default::default(),
            robots: Vec::new(),
            player: None,
            carried: Default::default(),
            entities: entities::Cast::new()?,
            gelatin: Default::default(),
            props: props::Props::new()?,
            sprays: Default::default(),
            explosives,
            vessels,
            cuts_loose: false,
            growth: Default::default(),
            snapshot_prefix: None,
            snapshot_extensions: Vec::new(),
        })
    }

    /// `material` over world pixels x0..x1, y0..y1, y up, ends exclusive, as the CPU's `Fill`: a solid becomes fixed
    /// ground, a liquid or a grain the solver takes is placed at rest.
    pub fn paint(&mut self, material: u16, x0: i32, y0: i32, x1: i32, y1: i32) {
        let m = MaterialId(material);
        match self.sim.table.family(m) {
            Some(Family::Solid) => {
                self.sim.edit(&Command::Fill { material: m, rect: PixelRect { x0, y0, x1, y1 } });
                strike::paint_ground(&self.sim, &mut self.live, x0, y0, x1, y1);
                self.vessels.clear_rect(x0, y0, x1, y1);
            }
            Some(Family::Liquid | Family::Granular) => {
                self.explosives.arm_if_energetic(material);
                self.live.place(x0, y0, x1, y1, material);
            }
            _ => {}
        }
    }

    /// Stamps a hollow fixed-ground pressure vessel (`0` Ring, `1` Box, `2` Cup) at canvas `(x, y)`
    /// with outer radius `radius_px` and wall thickness `wall_px`.
    pub fn paint_vessel(&mut self, shape: u32, material: u16, x: f32, y: f32, radius_px: f32, wall_px: u32) -> u32 {
        let (wx, wy) = self.live.to_world_px(x, y);
        self.paint_vessel_world(shape, material, wx.round() as i32, wy.round() as i32, radius_px.round() as i32, wall_px as i32)
    }

    /// Stamps a hollow fixed-ground vessel in world pixels (y up), for scripted tests and presets.
    pub fn paint_vessel_world(&mut self, shape: u32, material: u16, wx: i32, wy: i32, radius_px: i32, wall_px: i32) -> u32 {
        let mut world = strike::World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        self.vessels.paint_vessel(&mut world, shape, material, (wx, wy), radius_px, wall_px)
    }

    /// True when loose particles and at least one sealed cavity can build pressure.
    pub fn vessels_busy(&mut self) -> bool {
        self.vessels.needs_particles(&self.sim, self.live.particles())
    }

    /// Changes when the cached wall overlay needs uploading to the viewer.
    pub fn vessel_stress_revision(&self) -> u32 {
        self.vessels.overlay_revision()
    }

    /// Live strained & cracked wall pixels for the viewer overlay: `[x_px, y_px, stress, cracked]` * N.
    pub fn vessel_stress(&self) -> Vec<f32> {
        self.vessels.stress_overlay().to_vec()
    }

    /// JSON telemetry for vessel pressure, ruptures & detached rigid-body shards.
    pub fn vessels_info(&self) -> String {
        format!(
            r#"{{"peak_stress":{:.3},"ruptured_cells":{},"detached_shards":{},"bodies":{}}}"#,
            self.vessels.peak_stress,
            self.vessels.ruptured_cells,
            self.vessels.detached_shards,
            self.sim.bodies.iter().count()
        )
    }

    /// A solid `material` drawn as one object that falls and floats: the `w` by `h` world pixels from (x0, y0), y
    /// up, rows from the bottom, where `mask` is non-zero. False for anything but a solid, or nothing drawn.
    pub fn body(&mut self, material: u16, x0: i32, y0: i32, w: i32, h: i32, mask: &[u8]) -> bool {
        let inside: Vec<bool> = mask.iter().map(|&b| b != 0).collect();
        self.sim.add_shape(MaterialId(material), x0, y0, w, h, &inside).is_some()
    }

    /// The wave maker (pixel-game-4#252): a solid `material` as a driven body, the `w` by `h` world pixels from (x0, y0),
    /// sliding along x by `stroke_px` either way of there on a sine of `period_s`. Nothing moves it; to the matter it is
    /// infinitely heavy. False for anything but a solid or a period that is not above zero.
    #[allow(clippy::too_many_arguments)]
    pub fn paddle(&mut self, material: u16, x0: i32, y0: i32, w: i32, h: i32, stroke_px: f32, period_s: f32) -> bool {
        self.sim.add_paddle(MaterialId(material), [x0, y0, w, h], [stroke_px, 0.0], period_s).is_some()
    }

    /// The heat tool over the next frame's ticks (ADR 0048): at (x, y) in canvas pixels from the top left,
    /// `width_px` world pixels across, warming (a positive `sign`) or cooling (a negative) with that share of the high flux, 1 at most.
    pub fn warm(&mut self, x: f32, y: f32, width_px: u32, sign: f32) {
        self.warming = Some((x, y, width_px, sign));
    }

    /// The temperature C every particle spawned from now on takes (the page's temperature bar, pixel-game-4#198); NaN
    /// for each row's own. Held to the heat tool's range; not to the row's form, which changes phase on arrival.
    pub fn set_spawn_temperature(&mut self, c: f32) {
        self.live.set_spawn_temperature(Some(c).filter(|c| !c.is_nan()));
    }

    /// What the temperature bar needs for `material`, as JSON `{"lo":C,"hi":C,"def":C,"melt":C|null,"freezes":bool,
    /// "boil":C|null}`: the range it can set, what the row spawns at, and where it changes phase.
    pub fn spawn_marks(&self, material: u16) -> String {
        let (lo, hi) = self.live.spawn_range_c();
        let m = self.live.spawn_marks(material);
        let n = |v: Option<f32>| v.map_or("null".to_string(), |v| format!("{v:.1}"));
        format!("{{\"lo\":{lo:.1},\"hi\":{hi:.1},\"def\":{:.1},\"melt\":{},\"freezes\":{},\"boil\":{}}}", m.default_c, n(m.melt_c), m.freezes, n(m.boil_c))
    }

    /// The heat tool's three fluxes (low, medium, high) as shares of the high one, which `warm`'s `sign` takes, then the
    /// default's index, 0 to 2 (settings.toml `heat.tool_*_w_m2`).
    pub fn tool_levels(&self) -> Vec<f32> {
        self.live.tool_levels().to_vec()
    }

    /// The fire brush over the next frame's ticks (ADR 0074): fire pixels lit in the air at (x, y) in canvas pixels
    /// from the top left, `width_px` world pixels across. Fuel they touch burns and spreads them; held like `warm`.
    pub fn light(&mut self, x: f32, y: f32, width_px: u32) {
        self.ignite_entities_at(x, y, width_px);
        self.ignite_growth(x, y, width_px);
        self.lighting = Some((x, y, width_px));
    }

    /// What the picture shows over the matter (ADR 0074): 0 nothing, 1 its temperature, 2 its pressure. The same call
    /// as the CPU viewer's `jp_overlay`.
    pub fn set_overlay(&mut self, kind: u32) {
        self.live.set_overlay(jp_gpu::Overlay::from_u32(kind));
    }

    /// The sun on the picture (ADR 0076, `Live::set_lighting`), on by default; the CPU viewer's `jp_light`.
    pub fn set_lighting(&mut self, on: bool) {
        self.live.set_lighting(on);
    }

    /// HDR and auto exposure (pixel-game-4#195, `Live::set_tonemap`): 0 off, the default, 1 ACES fitted, 2 AgX.
    pub fn set_tonemap(&mut self, curve: u32) {
        self.live.set_tonemap(jp_gpu::Tonemap::from_u32(curve));
    }

    /// The exposure the picture is drawn at, in stops, as of a frame or two ago; 0 with HDR off.
    pub fn exposure_ev(&mut self) -> f32 {
        if self.live.tonemap() == jp_gpu::Tonemap::Off { 0.0 } else { self.live.exposure().ev }
    }

    /// Smoothing of the stepped edges on screen (ADR 0079, `Live::set_smoothing`), on by default.
    pub fn set_smoothing(&mut self, on: bool) {
        self.live.set_smoothing(on);
    }

    /// One smoothing rule by number (`Smoothing`: 0 off, 1 corners, 2 slopes, 3 contours), the viewer's `?aa=`.
    pub fn set_smoothing_rule(&mut self, rule: u32) {
        let r = match rule {
            1 => jp_gpu::Smoothing::Corners,
            2 => jp_gpu::Smoothing::Slopes,
            3 => jp_gpu::Smoothing::Contours,
            _ => jp_gpu::Smoothing::Off,
        };
        self.live.set_smoothing_rule(r);
    }

    /// `set_overlay(1)` with `on`, `set_overlay(0)` without.
    pub fn temperature_view(&mut self, on: bool) {
        self.live.set_temperature_view(on);
    }

    /// With `on`, the air is drawn see-through for a backdrop behind the canvas (`Live::set_clear_air`); false when
    /// the canvas cannot blend with the page.
    pub fn clear_air(&mut self, on: bool) -> bool {
        self.live.set_clear_air(on)
    }

    /// Takes out ground and matter over world pixels x0..x1, y0..y1, as the CPU's `Erase`.
    pub fn erase(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.erase_growth(PixelRect { x0, y0, x1, y1 });
        let rect = PixelRect { x0, y0, x1, y1 };
        let mut keep_bodies = self.erase_gelatin(rect);
        self.cut_mounts(rect, &mut keep_bodies);
        self.sim.erase(rect, &keep_bodies);
        self.ground(x0, y0, x1, y1);
        self.live.erase(x0, y0, x1, y1);
        self.vessels.clear_rect(x0, y0, x1, y1);
        self.sensed.cut.push(PixelRect { x0, y0, x1, y1 });
    }

    fn ground(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        strike::ground(&self.sim, &mut self.live, x0, y0, x1, y1);
    }

    /// Hold particles and rigid bodies frozen in place while keeping placement and shimmer clock live.
    pub fn set_hold_matter(&mut self, on: bool) {
        self.live.hold_matter = on;
    }

    /// Fills the empty pixels of a round brush, `width_px` across, along canvas (x0, y0) to (x1, y1) with `material` at
    /// rest: how a paused world is poured into. Shown by the next `tick_held`. Returns how many pixels were filled.
    #[allow(clippy::too_many_arguments)]
    pub fn place_paused(&mut self, material: u16, x0: f32, y0: f32, x1: f32, y1: f32, width_px: u32) -> u32 {
        if !matches!(self.sim.table.family(MaterialId(material)), Some(Family::Liquid | Family::Granular)) {
            return 0;
        }
        self.explosives.arm_if_energetic(material);
        let (a, b) = (self.live.to_world_px(x0, y0), self.live.to_world_px(x1, y1));
        let r = 0.5 * width_px.max(1) as f32;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx * dx + dy * dy;
        let mut n = 0;
        for y in (a.1.min(b.1) - r).floor() as i32..=(a.1.max(b.1) + r).ceil() as i32 {
            for x in (a.0.min(b.0) - r).floor() as i32..=(a.0.max(b.0) + r).ceil() as i32 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = if long > 0.0 { ((px * dx + py * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                if (px - t * dx).hypot(py - t * dy) > r {
                    continue;
                }
                let Some(p) = self.sensed.pixel(x, y).filter(|&p| self.sensed.loose[p] == 0) else { continue };
                if !self.live.can_place_particles(1) {
                    return n;
                }
                self.live.place(x, y, x + 1, y + 1, material);
                self.sensed.loose[p] = material;
                n += 1;
            }
        }
        self.sensed.placed_at = self.ticks + 1;
        n
    }

    /// A tick in which nothing moves: takes in what was placed while paused.
    pub fn tick_held(&mut self) -> Result<(), JsError> {
        let was = std::mem::replace(&mut self.live.hold_matter, true);
        let done = self.tick_once(0.0, 0.0, false, false, 1, 0, 0.0, 0.0);
        self.live.hold_matter = was;
        done
    }

    /// Matched pour controls for the depth regression check.
    pub fn set_pour_depth(&mut self, on: bool) {
        self.live.set_pour_depth(on);
    }

    pub fn depth_outflow(&self, material: u16) -> u32 {
        self.live.depth_outflow(material)
    }

    #[allow(clippy::too_many_arguments)]
    fn tick_once(&mut self, x: f32, y: f32, pour: bool, push: bool, width_px: u32, material: u16, aim_rad: f32, pressure_pa: f32) -> Result<(), JsError> {
        let mut input = Input { x, y, pour, push, width_px, rows: None, material, aim_rad, pressure_pa };
        if pour {
            self.explosives.arm_if_energetic(material);
        }
        if !self.live.hold_matter && self.explosives.busy() {
            let cut_before = self.sensed.cut.len();
            let mut world = strike::World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            self.explosives.step(&mut world, &mut self.vessels, self.ticks, self.tick_s);
            if !self.hold.on && world.sensed.cut.len() > cut_before {
                let mut cuts = std::mem::take(&mut world.sensed.cut);
                self.vessels.detach_after_blast(&mut world, &cuts[cut_before..]);
                cuts.truncate(cut_before);
                world.sensed.cut = cuts;
            }
        }
        if !self.live.hold_matter {
            let mut world = strike::World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            self.vessels.step(&mut world, self.tick_s);
        }
        self.detach_cut();
        if !self.live.hold_matter {
            self.step_growth();
        }
        self.step_characters();
        let forces = self.live.body_forces();
        self.props.take_pressure(&forces);
        if !self.live.hold_matter {
            self.step_player(&forces);
            if !pour
                && !push
                && let Some(stream) = self.player_stream()
            {
                input = stream;
                self.explosives.arm_if_energetic(input.material);
            }
            self.step_carried();
            self.step_robots(&forces);
            self.step_entities(&input, &forces);
            self.step_gelatin(&input, &forces);
        }
        let body_dt = if self.live.hold_matter { 0.0 } else { self.tick_s };
        self.bodies.tick_with_forces(&mut self.sim, &mut self.live, body_dt, forces);
        if body_dt > 0.0 {
            self.step_props();
            self.fatigue();
        }
        if let Some((x, y, w, sign)) = self.warming {
            self.live.warm(x, y, w, sign);
        }
        if let Some((x, y, w)) = self.lighting {
            self.live.light(x, y, w);
        }
        self.emit_held();
        self.live.tick(self.tick_s, input).map_err(|e| JsError::new(&e))?;
        self.ticks += 1;
        self.place_held();
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.live.resize(width, height);
    }

    pub fn reset(&mut self) {
        self.clear_growth();
        self.clear_gelatin();
        self.sim.bodies.remove_in(f32::MIN, f32::MIN, f32::MAX, f32::MAX);
        self.live.reset();
        self.player = None;
        self.robots.clear();
        self.carried = Default::default();
        self.clear_entities();
        self.props.clear();
        self.snapshot_prefix = None;
        self.explosives.clear_runtime();
        self.vessels.clear_runtime();
        self.sensed.clear_particles();
        self.sensed.cut.clear();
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

    /// The fastest body, m/s; a point on its rim counts its spin. For the viewer's runaway guard.
    pub fn body_speed(&self) -> f32 {
        let s = self.sim.settings.pixel_size_m;
        let mut most = 0.0f32;
        for (b, p) in self.sim.bodies.iter() {
            most = most.max(p.vx_m_s.hypot(p.vy_m_s) + p.spin_rad_s.abs() * b.mask.w.max(b.mask.h) as f32 * s);
        }
        most
    }

    /// For probes: a line per body (id, x and y in pixels, vx, vy m/s, spin rad/s, its edit count and pixels, mass kg and
    /// inertia kg m^2), then a line per push the last tick applied (frame, id, the push as measured: x, y, torque, wet
    /// faces; the change of velocity and spin it gave: x, y, spin).
    pub fn body_trace(&self) -> String {
        let s = self.sim.settings.pixel_size_m;
        let mut out = String::new();
        for (b, p) in self.sim.bodies.iter() {
            out += &format!(
                "body {} {:.1} {:.1} {:.2} {:.2} {:.2} {} {} {:.3e} {:.3e}\n",
                b.id,
                p.x_m / s,
                p.y_m / s,
                p.vx_m_s,
                p.vy_m_s,
                p.spin_rad_s,
                b.edits,
                b.mask.pixels(),
                b.mass.mass_kg,
                b.mass.inertia_kg_m2
            );
        }
        for (frame, id, f, back) in &self.bodies.applied {
            out += &format!("push {frame} {id} {:.1} {:.1} {:.2} {:.0} {:.1} {:.1} {:.2}\n", f[0], f[1], f[2], f[3], back[0], back[1], back[2]);
        }
        out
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
