//! The live view: the solver drawing straight from its particle buffer into a window surface, with a pointer that
//! pours liquid and pushes it about. Nothing here waits on the GPU, so the same code can run in a browser canvas:
//! the fastest speed, which sizes the substeps, comes back a frame or two late through a mapped buffer. A lost
//! device or a validation error is recorded rather than raised, for the caller to fall back on (ADR 0032).

mod beans;
mod bodies;
pub use bodies::MAX_FACE_SPEED_M_S;
mod census;
mod cross;
mod displace;
mod edit;
mod emit;
pub use edit::SpawnMarks;
mod flats;
mod hdr;
mod look;
mod overlap;
mod picture;
mod pour;
mod provenance;
mod readback;
mod settle;
mod shape;
mod tick;

pub use bodies::{BodyForces, BodyStamp};
pub use emit::{BLOB_MAX, Emitted, Nozzle, STREAM_WIDTH_MAX, clump};
pub use hdr::{Exposure, Tonemap};
pub use look::{Look, Overlay, Smoothing};
pub use overlap::EditOverlap;
pub use picture::ViewPixels;
pub use provenance::{Kind, Prov};
pub use readback::{Aside, AsideState};

use crate::kernels::Op;
use crate::{GpuMatter, Part, device};
use bytemuck::{Pod, Zeroable};
use jp_materials::{Settings, Table};
use jp_world::World;
use picture::{draw_pipeline, draw_to};
use std::sync::{Arc, Mutex};

pub const GELATIN_SLOTS: usize = 4;

/// Parameters of the internal flow and its optical path, indexed by the body stamp.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GelatinLook {
    /// Chamber centre x, top y and half-width in world pixels, followed by flow tilt.
    pub flow: [f32; 4],
    /// Bow in world pixels, optical path in metres, world pixels per play pixel, and the viscosity-driven stretch.
    pub wave: [f32; 4],
    pub near: [f32; 4],
    pub deep: [f32; 4],
}

/// Mirrors `Ctl` in view.wgsl and draw.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Ctl {
    vw: u32,
    vh: u32,
    vx0: i32,
    vy0: i32,
    bk: f32,
    bx: f32,
    by: f32,
    bvx: f32,
    bvy: f32,
    br: f32,
    sw: f32,
    sh: f32,
    scale: f32,
    offx: f32,
    offy: f32,
    wpx: f32,
    wpy: f32,
    vref: f32,
    thr: f32,
    nramp: u32,
    /// Material slots in the look (look.rs).
    nmat: u32,
    /// The grains, a bit per material id (`taken::Taken::grain_mask`).
    gmask: u32,
    /// What the picture shows: 0 the matter, 1 its temperature (ADR 0048).
    mode: u32,
    /// 1 draws every pixel of the flats, the picture's skip of what the screen hides off (ADR 0050): for comparing.
    full: u32,
    /// The frame's height in world pixels: one flat's (ADR 0050), or the look's when there is one flat.
    fh: f32,
    /// Flats in the look, 1 for the plain view; and world pixels from one flat's floor to the next.
    nflat: u32,
    fstride: f32,
    /// The flat the tools act on.
    pick: u32,
    /// Per flat: scale, offset x, offset y (frame pixels) and fog (`flats.rs`).
    fl: [[f32; 4]; flats::MAX_FLATS],
    /// The 3D look (`flats.rs`): the camera's drift in frame pixels a flat back (x, y), its clock in seconds, and 1
    /// when on; then a flat's rise on the screen, the back flats' level row, a flat's depth in frame pixels, and the
    /// scale from one flat to the next.
    cam: [[f32; 4]; 2],
    /// 1 while the 3D look writes its provenance beside the frame (ADR 0059, `provenance.rs`).
    prov: u32,
    /// 1 draws the air clear, alpha 0, into a premultiplied surface for a page's own backdrop (`look.rs`
    /// `set_clear_air`).
    clear: u32,
    /// 1 lights the plain view by the sun (ADR 0076, `sun.wgsl`, `look.rs` `set_lighting`); off by default, so the
    /// picture matches the CPU renderer's.
    light: u32,
    /// The water's shimmer clock in seconds, advanced only while the sim runs.
    clock: f32,
    /// The smoothing rule as the picture is fitted to the screen (`Smoothing`, ADR 0079 and 0091, `draw.wgsl`).
    aa: u32,
    /// The grains among material ids 32 to 63, a bit each (`taken::Taken::grain_mask`).
    gmask_hi: u32,
    /// The picture's high dynamic range (pixel-game-4#195, `live/hdr.rs`): 0 off, the picture the CPU renderer draws;
    /// 1 emission and exposure tonemapped by ACES fitted, 2 by AgX.
    hdr: u32,
    /// Approximate horizontal centre of the controlled stamp in view pixels, plus one.
    runner_x: u32,
    /// Water asleep laps (ADR 0116, `settle.wgsl`): height px, wavenumber rad/px, angular frequency rad/s, 1 when on.
    lap: [f32; 4],
    gelatin: [GelatinLook; GELATIN_SLOTS],
}

/// The pointer this frame, in surface pixels from the top left.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub pour: bool,
    pub push: bool,
    /// The nozzle's width in world pixels; zero for the default, a fraction of the box.
    pub width_px: u32,
    /// The CPU's pour instead of the nozzle, wherever the pointer is.
    pub rows: Option<Rows>,
    /// What is poured: a liquid's material id, zero for the reference liquid (water).
    pub material: u16,
    /// The hose's aim (ADR 0051): radians from straight down, positive toward +x.
    pub aim_rad: f32,
    /// The hose's pressure over the air, Pa; zero for the tap (`pour.rs`).
    pub pressure_pa: f32,
}

/// A hose that sprays by itself: its nozzle in surface pixels from the top left, its aim and pressure as `Input`'s, and
/// its own part of a row owed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hose {
    pub x: f32,
    pub y: f32,
    pub width_px: u32,
    pub material: u16,
    pub aim_rad: f32,
    pub pressure_pa: f32,
    pub owed: f32,
}

/// One tick of the CPU's pour (`Command::Pour`): `width` world pixels from `x`, the top row at `y` (y up), at
/// `rows_per_s`, spawned as `run_pours` spawns them, in every cell it reaches.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rows {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub rows_per_s: f32,
}

/// How much velocity the brush hands over per tick at its centre.
const BRUSH_WEIGHT: f32 = 0.35;
/// Count's fixed header (including per-material depth outflow), excluding particle tags.
const TALLY_BYTES: u64 = 32 + 4 * crate::taken::MATERIALS as u64;
const STAT_BYTES: u64 = 16;

pub struct Live {
    pub matter: GpuMatter,
    /// None headless: the same ticks with nothing drawn, for measuring the live path natively.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// The surface's blends with the page, for `set_clear_air` (`look.rs`); none headless.
    alpha_modes: Vec<wgpu::CompositeAlphaMode>,
    ctl: Ctl,
    ctl_buf: wgpu::Buffer,
    view_ops: Vec<Op>,
    brush_ops: Vec<Op>,
    draw: wgpu::RenderPipeline,
    draw_bind: wgpu::BindGroup,
    /// The provenance fitted to the screen as the draw fits the colours (ADR 0059, `provenance.rs`).
    prov_draw: wgpu::RenderPipeline,
    prov_bind: wgpu::BindGroup,
    initial: Vec<Part>,
    initial_state: Vec<crate::heat::State>,
    initial_np: u32,
    /// The particle count, the pour's offers this tick and its limits, the leavers (`Count` in pour.wgsl); the
    /// candidates; the kernels that add particles before a tick and take out those that left after it.
    tally: wgpu::Buffer,
    depth_outflow: [u32; crate::taken::MATERIALS],
    pour_depth: bool,
    /// What `set_spawn_temperature` takes, C, and each table row's phase limits (pixel-game-4#198).
    spawn_range_c: (f32, f32),
    spawn_marks: Vec<edit::SpawnMarks>,
    cand: wgpu::Buffer,
    pour_ops: Vec<Op>,
    leave_ops: [Op; 4],
    /// Liquid crossing between the flats (ADR 0050 stage C), off without flats.
    cross: cross::Cross,
    /// The particle count from the last readback.
    np: u32,
    staging: wgpu::Buffer,
    ready: readback::MapCompletion,
    offered_at_stats: u64,
    /// Readings in a row without grains or viscous liquids (census.rs).
    present: census::Census,
    in_flight: bool,
    pointer: Option<(f32, f32)>,
    pointer_v: (f32, f32),
    frame: u64,
    /// Why the device can no longer be used, once it can't: lost, or an error a kernel or upload raised.
    failed: Arc<Mutex<Option<String>>>,
    pub paused: bool,
    /// When true, placed shapes still spawn and the visual shimmer clock advances, while particles & bodies hold in place.
    pub hold_matter: bool,
    /// Substeps in the last frame's tick, and the fastest speed the substeps were sized by.
    pub substeps: u32,
    pub vmax: f32,
    grain_peak: f32,
    rim_speed: f32,
    rb: readback::Readback,
    /// The look shown and its packed colours, which ground edits write into.
    look: Look,
    colours: wgpu::Buffer,
    /// The flats' surfaces for the 3D look, a row and a colour per flat and column (`surface.wgsl`).
    surf: wgpu::Buffer,
    /// view.wgsl's flags, tags and image (`picture.rs` `read_view`).
    pixels: [wgpu::Buffer; 3],
    /// Formerly open pixels covered by sandbox stamps this tick.
    covered: Vec<usize>,
    /// The eraser for the next tick, in metres (pour.wgsl), and particles placed at rest waiting for a tick.
    erase_buf: wgpu::Buffer,
    erase: Vec<([f32; 4], [f32; 4])>,
    erase_words: Vec<[f32; 4]>,
    placed: Vec<Part>,
    /// Particles spawned so far, which draws each one's colour seed.
    spawned: u64,
    /// The hose's part of a row owed into the next tick, so a slow jet still runs.
    jet_owed: f32,
    /// The speed the hose hands its particles this tick, zero without it: the substeps are sized for at least this,
    /// since the fastest speed read back comes from a tick before the particles were in.
    jet_speed: f32,
    /// A hose left running where it was set (pixel-game-4#513), beside the pointer's own pour.
    pub hose: Option<Hose>,
    /// The id of the `steam` row, zero without one: poured, it is a source into the air, not particles (#252).
    steam_id: u16,
    /// The tap's part of a row carried into the next tick, when it runs under a row a tick (a coarse pixel).
    tap_owed: f32,
    /// The weapons' streams and blobs (`emit.rs`, pixel-game-4#265).
    emit: emit::Emitter,
    /// The world scale (pixel-game-4#218): the play pixel over ADR 0015's 1.5 cm, 1 at the game's own scale.
    world_scale: f32,
    /// Matter placed into full cells is a volume source in the pressure solve (ADR 0061, settings `gpu.pour_source`).
    pour_source: bool,
    /// The bodies stamped into the terrain and the picture, and their forces on the way back (ADR 0041).
    stamps: bodies::Stamps,
    /// The exposure and its meter (pixel-game-4#195), and the view's density buffer, where the emission is kept.
    hdr: hdr::Hdr,
    hdr_ops: Vec<Op>,
    view_dens: wgpu::Buffer,
}

impl Live {
    /// The world's particles and terrain on a surface of `width` by `height` pixels, with room for `extra`
    /// poured particles. Waits for the device natively; in a browser, `create`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
        world: &World,
        table: &Table,
        settings: &Settings,
        extra: u32,
    ) -> Result<Live, String> {
        pollster::block_on(Live::create(target, width, height, world, table, settings, extra))
    }

    pub async fn create(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
        world: &World,
        table: &Table,
        settings: &Settings,
        extra: u32,
    ) -> Result<Live, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(target).map_err(|e| format!("{e}"))?;
        Live::assemble(&instance, Some(surface), width, height, world, table, settings, extra).await
    }

    /// As `new` with no window: ticks as the live view does, the pour and the leavers included, and draws nothing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless(width: u32, height: u32, world: &World, table: &Table, settings: &Settings, extra: u32) -> Result<Live, String> {
        pollster::block_on(Live::offscreen(width, height, world, table, settings, extra))
    }

    /// As `create` with nothing to draw on; the particles are read back instead.
    pub async fn offscreen(width: u32, height: u32, world: &World, table: &Table, settings: &Settings, extra: u32) -> Result<Live, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        Live::assemble(&instance, None, width, height, world, table, settings, extra).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn assemble(
        instance: &wgpu::Instance,
        surface: Option<wgpu::Surface<'static>>,
        width: u32,
        height: u32,
        world: &World,
        table: &Table,
        settings: &Settings,
        extra: u32,
    ) -> Result<Live, String> {
        let (gpu, adapter_name, adapter) = device(instance, surface.as_ref()).await?;
        let failed = Arc::new(Mutex::new(None));
        let f = failed.clone();
        gpu.device.set_device_lost_callback(move |reason, msg| record(&f, format!("device lost ({reason:?}): {msg}")));
        let f = failed.clone();
        gpu.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| record(&f, format!("{e}"))));
        let mut config = match &surface {
            Some(s) => s.get_default_config(&adapter, width.max(1), height.max(1)).ok_or("the surface does not suit this adapter")?,
            None => wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: wgpu::TextureFormat::Bgra8Unorm,
                width: width.max(1),
                height: height.max(1),
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                color_space: wgpu::SurfaceColorSpace::default(),
            },
        };
        config.present_mode = wgpu::PresentMode::AutoVsync;
        // The colours are the CPU renderer's sRGB bytes: written as they are, not encoded a second time.
        if let Some(s) = &surface {
            let plain = config.format.remove_srgb_suffix();
            if s.get_capabilities(&adapter).formats.contains(&plain) {
                config.format = plain;
            }
        }
        if let Some(s) = &surface {
            s.configure(&gpu.device, &config);
        }
        let alpha_modes = surface.as_ref().map_or(vec![], |s| s.get_capabilities(&adapter).alpha_modes);
        let n = world.particles.len() as u32;
        let mut matter = GpuMatter::build(gpu, adapter_name, world, table, settings, n.saturating_add(extra))?;

        let (wpx, wpy) = (2 * matter.cells.0, 2 * matter.cells.1);
        // The speed of a fall through the box's height: the cap on what the pointer hands over.
        let vref = (2.0 * settings.gravity_m_s2 * wpy as f32 * settings.pixel_size_m).sqrt();
        let ctl = Ctl {
            wpx: wpx as f32,
            wpy: wpy as f32,
            vref,
            gmask: matter.taken.grain_mask()[0],
            gmask_hi: matter.taken.grain_mask()[1],
            lap: settle::lap(settings, true),
            ..Ctl::default()
        };
        let ctl_buf = matter.gpu.storage_init("view ctl", bytemuck::bytes_of(&ctl));
        let draw = draw_pipeline(&matter.gpu.device, config.format);
        let prov_draw = provenance::pipeline(&matter.gpu.device);
        let blank = look::Look::blank(matter.origin_px.0, matter.origin_px.1, wpx as usize, wpy as usize);
        let mut ctl = ctl;
        let hdr = hdr::Hdr::new(&matter.gpu);
        let look::Built { view_ops, brush_ops, draw_bind, prov_bind, colours, surf, pixels, hdr_ops, dens: view_dens } =
            look::build(&mut matter, &mut ctl, &ctl_buf, &hdr.expo, [&draw, &prov_draw], &blank);
        let erase_buf = matter.gpu.storage("eraser", 16 * (2 + 2 * edit::ERASE_RECTS as u64));
        let (tally, cand, pour_ops, leave_ops) = pour::ops(&mut matter, n, &erase_buf, settings.play_pixel_m, settings.tick_hz);

        let initial = matter.taken.parts_of(world)?;
        let mut initial_state = crate::heat::states_of(world);
        crate::pore::wet_spawn(world, table, &matter.taken, settings, &mut initial_state);
        let staging = matter.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stat readback"),
            size: STAT_BYTES + TALLY_BYTES + crate::sleep::SUMMARY_BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut live = Live {
            matter,
            surface,
            config,
            alpha_modes,
            ctl,
            ctl_buf,
            view_ops,
            brush_ops,
            draw,
            draw_bind,
            prov_draw,
            prov_bind,
            initial,
            initial_state,
            initial_np: n,
            tally,
            depth_outflow: [0; crate::taken::MATERIALS],
            pour_depth: true,
            spawn_range_c: (settings.heat.tool_min_c, settings.heat.tool_max_c),
            spawn_marks: spawn_marks(table),
            cand,
            pour_ops,
            leave_ops,
            cross: cross::Cross::off(),
            np: n,
            staging,
            ready: readback::MapCompletion::default(),
            offered_at_stats: 0,
            present: census::Census::default(),
            in_flight: false,
            pointer: None,
            pointer_v: (0.0, 0.0),
            frame: 0,
            failed,
            paused: false,
            hold_matter: false,
            substeps: 0,
            vmax: 0.0,
            grain_peak: 0.0,
            rim_speed: 0.0,
            rb: readback::Readback::new(n),
            look: blank,
            colours,
            surf,
            pixels,
            covered: Vec::new(),
            erase_buf,
            erase: Vec::new(),
            erase_words: Vec::new(),
            placed: Vec::new(),
            spawned: 0,
            jet_owed: 0.0,
            jet_speed: 0.0,
            hose: None,
            steam_id: table.id("steam").map_or(0, |m| m.0),
            tap_owed: 0.0,
            emit: emit::Emitter::default(),
            world_scale: settings.play_pixel_m / 0.015,
            pour_source: settings.gpu.pour_source,
            stamps: bodies::Stamps::new(),
            hdr,
            hdr_ops,
            view_dens,
        };
        live.resize(width, height);
        Ok(live)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        (self.config.width, self.config.height) = (w, h);
        if let Some(s) = &self.surface {
            s.configure(&self.matter.gpu.device, &self.config);
        }
        let c = &mut self.ctl;
        (c.sw, c.sh) = (w as f32, h as f32);
        let (vw, vh) = (c.vw as f32, c.fh);
        c.scale = (c.sw / vw).min(c.sh / vh);
        c.offx = 0.5 * (c.sw - vw * c.scale);
        c.offy = 0.5 * (c.sh - vh * c.scale);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// Starts every grain dry of every pore liquid, undoing `pore::wet_spawn`'s saturated sea beds, for a measure of water soaking into a
    /// bed placed under it (the darcy example); before the first tick, and kept by `reset`.
    pub fn dry_start(&mut self) {
        for s in &mut self.initial_state {
            if (1..=self.matter.pore.fluids.len() as u32).contains(&(s.w >> 24)) {
                s.w = 0;
            }
        }
        self.matter.heat.upload(&self.matter.gpu.queue, &self.initial_state);
    }

    /// Back to the particles the view was built with.
    pub fn reset(&mut self) {
        let g = &self.matter.gpu;
        g.queue.write_buffer(&self.matter.parts, 0, bytemuck::cast_slice(&self.initial));
        self.matter.heat.upload(&g.queue, &self.initial_state);
        g.queue.write_buffer(&self.tally, 0, bytemuck::bytes_of(&self.initial_np));
        self.matter.p.np = self.initial_np;
        self.np = self.initial_np;
        self.reset_count_readbacks(self.initial_np);
        self.hose = None;
        self.placed.clear();
        self.covered.clear();
        self.erase.clear();
        self.matter.vmax = 0.0;
        self.grain_peak = 0.0;
        self.locate_under_liquid(None);
        self.matter.flat.reset();
        self.cross.reset(&self.matter.gpu);
        self.matter.sleep.clear(&self.matter.gpu);
    }

    /// Replaces the live GPU particle and heat-state buffers from raw snapshot bytes, remapping material ids by
    /// `mat_remap` and dropping any particle outside the grid or inside solid ground. Returns `(loaded_count, mats_used)`.
    pub fn load_snapshot_raw(&mut self, parts_bytes: &[u8], states_bytes: &[u8], mat_remap: &[u16]) -> Result<(u32, Vec<u16>), String> {
        let ps = crate::PART_BYTES as usize;
        let ss = crate::heat::STATE_BYTES as usize;
        if !parts_bytes.len().is_multiple_of(ps) || !states_bytes.len().is_multiple_of(ss) {
            return Err("snapshot particle buffer alignment mismatch".into());
        }
        let n_parts = parts_bytes.len() / ps;
        let n_states = states_bytes.len() / ss;
        if n_parts != n_states {
            return Err("snapshot particle/state count mismatch".into());
        }
        let raw_parts: Vec<Part> = bytemuck::pod_collect_to_vec(parts_bytes);
        let raw_states: Vec<crate::heat::State> = bytemuck::pod_collect_to_vec(states_bytes);

        let s = self.matter.p.s;
        let (ox, oy) = self.matter.origin_px;
        let gw = self.matter.ground.w as i32;
        let gh = (self.matter.ground.px.len() / self.matter.ground.w.max(1)) as i32;
        let cap = self.matter.capacity as usize;

        let mut parts = Vec::with_capacity(n_parts.min(cap));
        let mut states = Vec::with_capacity(n_parts.min(cap));
        let mut used = [false; 256];
        let mut grains = false;
        let mut freezable = false;
        let mut viscous = false;
        let mut heat_on = false;
        let (mut top, mut top_grain) = (0.0f32, 0.0f32);

        for (mut p, st) in raw_parts.into_iter().zip(raw_states) {
            if parts.len() >= cap {
                break;
            }
            if !(p.x[0].is_finite() && p.x[1].is_finite() && p.v[0].is_finite() && p.v[1].is_finite() && st.h.is_finite()) {
                continue;
            }
            let old_id = (p.m & 0xffff) as usize;
            let new_id = mat_remap.get(old_id).copied().unwrap_or(0);
            let Some((m_base, d_base)) = self.matter.taken.of(new_id) else { continue };
            let px = (p.x[0] / s).floor() as i32 - ox;
            let py = (p.x[1] / s).floor() as i32 - oy;
            if px < 0 || py < 0 || px >= gw || py >= gh {
                continue;
            }
            if self.matter.ground.px[(py * gw + px) as usize] != 0 {
                continue;
            }
            // Keep colour seed (bits 16..23) and scorch level (bits 24..27), clear sleep bit (31).
            let flags = (p.m & 0x0fff_0000) & !0x8000_0000;
            p.m = m_base | flags;
            if !p.d.is_finite() {
                p.d = d_base;
            }
            if !p.cu[0].is_finite() || !p.cu[1].is_finite() {
                p.cu = [0.0; 2];
            }
            if !p.cv[0].is_finite() || !p.cv[1].is_finite() {
                p.cv = [0.0; 2];
            }
            let speed = p.v[0].hypot(p.v[1]);
            top = top.max(speed);
            if self.matter.taken.is_grain(p.m) {
                grains = true;
                top_grain = top_grain.max(speed);
            }
            freezable |= self.matter.taken.freezes(p.m);
            viscous |= self.matter.taken.is_viscous(p.m);
            heat_on |= self.matter.heat.spawns_hot(p.m) || st.w != 0;
            if (new_id as usize) < used.len() {
                used[new_id as usize] = true;
            }
            parts.push(p);
            states.push(st);
        }

        let np = parts.len() as u32;
        let g = &self.matter.gpu;
        if np > 0 {
            g.queue.write_buffer(&self.matter.parts, 0, bytemuck::cast_slice(&parts));
            self.matter.heat.upload(&g.queue, &states);
        }
        g.queue.write_buffer(&self.tally, 0, bytemuck::bytes_of(&np));
        self.matter.p.np = np;
        self.np = np;
        self.reset_count_readbacks(np);
        self.matter.grains = grains;
        self.matter.freezable = freezable;
        self.matter.viscous = viscous;
        self.matter.heat.on = heat_on || np > 0;
        self.placed.clear();
        self.covered.clear();
        self.erase.clear();
        // The next tick is sized for this matter's speed: a world set aside in mid flight carries on as it was.
        (self.matter.vmax, self.grain_peak) = (top, top_grain);
        self.locate_under_liquid(None);
        self.matter.flat.reset();
        self.cross.reset(&self.matter.gpu);
        self.matter.sleep.clear(&self.matter.gpu);
        // The picture draws `params.np` particles, which only a tick refreshes: while paused the last count would stay
        // and draw what the buffer still holds past the new one.
        let g = &self.matter.gpu;
        g.queue.write_buffer(&self.matter.params, 8, bytemuck::bytes_of(&np));
        // Fire, smoke and warm air belong to the world being replaced (pixel-game-4#510).
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("clear air") });
        self.matter.heat.air.clear(&mut enc);
        enc.clear_buffer(&self.matter.heat.gas, 0, None);
        g.queue.submit([enc.finish()]);

        let mats_used = used.iter().enumerate().filter_map(|(id, &on)| on.then_some(id as u16)).collect();
        Ok((np, mats_used))
    }

    /// Surface pixel to metres, on the flat the tools act on (`flats.rs`).
    pub fn to_world(&self, x: f32, y: f32) -> (f32, f32) {
        let c = &self.ctl;
        let s = self.matter.p.s;
        let (fx, fy) = ((x - c.offx) / c.scale, c.fh - (y - c.offy) / c.scale);
        let (lx, ly) = flats::onto(c, fx, fy);
        (lx * s, ly * s)
    }

    /// Radius of the live push brush, metres.
    pub fn push_radius_m(&self) -> f32 {
        (0.03 * self.ctl.wpx).max(12.0) * self.matter.p.s
    }

    /// One tick of `dt_s` (unless paused) and one picture.
    pub fn frame(&mut self, dt_s: f32, input: Input) -> Result<(), String> {
        self.tick(dt_s, input)?;
        self.present()
    }

    /// Whether the view draws itself; without a surface it is read back instead.
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// The reason the device failed, if it has: from then on nothing it computes or draws is to be trusted.
    pub fn failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|f| f.clone())
    }

    /// Destroys the device as a driver reset would, so the fallback can be exercised: the lost callback fires.
    pub fn lose_device(&self) {
        self.matter.gpu.device.destroy();
    }

    /// Particles in the solver, poured ones included, as of a frame or two ago.
    pub fn particles(&self) -> u32 {
        self.np
    }

    /// Particles made by pours, the hose and placing since the start, some perhaps still waiting their turn.
    pub fn spawned(&self) -> u64 {
        self.spawned
    }

    /// Updates the chambers’ draw parameters without restamping their collision masks.
    pub fn set_gelatin_look(&mut self, look: [GelatinLook; GELATIN_SLOTS]) {
        if self.ctl.gelatin != look {
            self.ctl.gelatin = look;
            self.matter.gpu.queue.write_buffer(&self.ctl_buf, std::mem::offset_of!(Ctl, gelatin) as u64, bytemuck::cast_slice(&look));
        }
    }

    /// The particles as they stand, splatted and drawn to the surface.
    pub fn present(&mut self) -> Result<(), String> {
        if let Some(e) = self.failed() {
            return Err(e);
        }
        if self.surface.is_none() {
            return Ok(());
        }
        let g = &self.matter.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("present") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            self.encode_view(&mut pass);
        }
        let frame = match self.surface.as_ref().map(|s| s.get_current_texture()) {
            Some(wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t)) => Some(t),
            _ => None,
        };
        if let Some(t) = &frame {
            draw_to(&self.draw, &self.draw_bind, &mut enc, &t.texture);
        }
        g.queue.submit([enc.finish()]);
        if let Some(t) = frame {
            g.queue.present(t);
        }
        self.after_present();
        Ok(())
    }

    /// Multiplies the heat pass's thermal dt (conduction, melting, burning) while keeping air advection at real time.
    pub fn set_heat_rate(&mut self, rate: f32) {
        self.matter.heat.rate = if rate.is_finite() { rate.clamp(0.1, 30.0) } else { 1.0 };
    }
}

/// Keeps the first failure: later errors are usually its consequences.
fn record(failed: &Mutex<Option<String>>, why: String) {
    if let Ok(mut f) = failed.lock() {
        f.get_or_insert(why);
    }
}

/// Each row's phase limits by table id (slot 0 is no material).
fn spawn_marks(table: &Table) -> Vec<edit::SpawnMarks> {
    let mut v = vec![edit::SpawnMarks::default()];
    for id in 1..=table.len() as u16 {
        let m = table.get(jp_materials::MaterialId(id));
        v.push(m.map_or_else(Default::default, |m| edit::SpawnMarks {
            default_c: m.temperature_c,
            freezes: m.phase.lo_to.is_some(),
            melt_c: (m.phase.lo_to.is_some() || m.phase.hi_to.is_some()).then_some(m.phase.melt_c),
            boil_c: m.boil_c.filter(|_| m.vapour_latent_j_kg > 0.0),
        }));
    }
    v
}
