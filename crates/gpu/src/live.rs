//! The live view: the solver drawing straight from its particle buffer into a window surface, with a pointer that
//! pours liquid and pushes it about. Nothing here waits on the GPU, so the same code can run in a browser canvas:
//! the fastest speed, which sizes the substeps, comes back a frame or two late through a mapped buffer. A lost
//! device or a validation error is recorded rather than raised, for the caller to fall back on (ADR 0032).

mod picture;
mod pour;

use crate::kernels::{groups, Cfg, Op};
use crate::{device, parts_of, GpuMatter, Part};
use picture::{draw_pipeline, draw_to};
use bytemuck::{Pod, Zeroable};
use jp_materials::{Settings, Table};
use jp_world::World;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Mirrors `Ctl` in view.wgsl and draw.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Ctl {
    gw: u32,
    gh: u32,
    q: f32,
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
    _a: f32,
    _b: f32,
    _c: f32,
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
}

/// How much velocity the brush hands over per tick at its centre.
const BRUSH_WEIGHT: f32 = 0.35;
/// The field is at least this many pixels a cell: one pixel shows the particle lattice as moire.
const MIN_FIELD_CELL_PX: u32 = 2;
/// The bytes read back each tick: the solver's stat, then the tally's first four words.
const TALLY_BYTES: u64 = 16;
const STAT_BYTES: u64 = 16;

pub struct Live {
    pub matter: GpuMatter,
    /// None headless: the same ticks with nothing drawn, for measuring the live path natively.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    ctl: Ctl,
    ctl_buf: wgpu::Buffer,
    view_ops: Vec<Op>,
    brush_ops: Vec<Op>,
    draw: wgpu::RenderPipeline,
    draw_bind: wgpu::BindGroup,
    initial: Vec<Part>,
    initial_np: u32,
    /// The particle count, the pour's offers this tick and its limits, the leavers (`Count` in pour.wgsl); the
    /// candidates; the kernels that add particles before a tick and take out those that left after it.
    tally: wgpu::Buffer,
    cand: wgpu::Buffer,
    pour_ops: Vec<Op>,
    leave_ops: Vec<Op>,
    /// The particle count from the last readback.
    np: u32,
    staging: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    in_flight: bool,
    pointer: Option<(f32, f32)>,
    pointer_v: (f32, f32),
    /// Pixels the nozzle's outflow has travelled since its last row.
    outflow: f32,
    frame: u64,
    /// Why the device can no longer be used, once it can't: lost, or an error a kernel or upload raised.
    failed: Arc<Mutex<Option<String>>>,
    pub paused: bool,
    /// Substeps in the last frame's tick, and the fastest speed the substeps were sized by.
    pub substeps: u32,
    pub vmax: f32,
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
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        pollster::block_on(Live::assemble(&instance, None, width, height, world, table, settings, extra))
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
        if let Some(s) = &surface {
            s.configure(&gpu.device, &config);
        }
        let n = world.particles.len() as u32;
        let mut matter = GpuMatter::build(gpu, adapter_name, world, table, settings, n.saturating_add(extra))?;

        let (wpx, wpy) = (2 * matter.cells.0, 2 * matter.cells.1);
        let fit = (width as f32 / wpx as f32).min(height as f32 / wpy as f32);
        let q = ((1.0 / fit).ceil() as u32).max(MIN_FIELD_CELL_PX);
        let (gw, gh) = (wpx.div_ceil(q), wpy.div_ceil(q));
        // The speed of a fall through the box's height: the scale for foam, and the cap on what the pointer hands over.
        let vref = (2.0 * settings.gravity_m_s2 * wpy as f32 * settings.pixel_size_m).sqrt();
        let ctl = Ctl { gw, gh, q: q as f32, wpx: wpx as f32, wpy: wpy as f32, vref, ..Ctl::default() };
        let g = &mut matter.gpu;
        let ctl_buf = g.storage_init("view ctl", bytemuck::bytes_of(&ctl));
        let dens = g.storage("density", 4 * u64::from(gw * gh));
        let spd = g.storage("speed", 4 * u64::from(gw * gh));
        let m = g.module("view", include_str!("shaders/view.wgsl"), 4);
        let cfg = Cfg { n: matter.capacity, ..Cfg::default() };
        let b = g.bind(&m, cfg, &matter.params, &[&matter.parts, &dens, &spd, &ctl_buf]);
        let view_ops = vec![
            Op { pipe: g.pipe(&m, "clear"), bind: b, groups: groups(gw * gh) },
            Op { pipe: g.pipe(&m, "splat"), bind: b, groups: groups(matter.capacity) },
        ];
        let brush_ops = vec![Op { pipe: g.pipe(&m, "brush"), bind: b, groups: groups(matter.capacity) }];
        let (draw, draw_bind) = draw_pipeline(&g.device, config.format, [&ctl_buf, &dens, &spd, &matter.solid_pxb]);
        let (tally, cand, pour_ops, leave_ops) = pour::ops(&mut matter, n);

        let initial = parts_of(world);
        let staging = matter.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stat readback"),
            size: STAT_BYTES + TALLY_BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut live = Live {
            matter,
            surface,
            config,
            ctl,
            ctl_buf,
            view_ops,
            brush_ops,
            draw,
            draw_bind,
            initial,
            initial_np: n,
            tally,
            cand,
            pour_ops,
            leave_ops,
            np: n,
            staging,
            ready: Arc::new(AtomicBool::new(false)),
            in_flight: false,
            pointer: None,
            pointer_v: (0.0, 0.0),
            outflow: 0.0,
            frame: 0,
            failed,
            paused: false,
            substeps: 0,
            vmax: 0.0,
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
        c.scale = (c.sw / c.wpx).min(c.sh / c.wpy);
        c.offx = 0.5 * (c.sw - c.wpx * c.scale);
        c.offy = 0.5 * (c.sh - c.wpy * c.scale);
    }

    /// Back to the particles the view was built with.
    pub fn reset(&mut self) {
        let g = &self.matter.gpu;
        g.queue.write_buffer(&self.matter.parts, 0, bytemuck::cast_slice(&self.initial));
        g.queue.write_buffer(&self.tally, 0, bytemuck::bytes_of(&self.initial_np));
        self.matter.p.np = self.initial_np;
        self.np = self.initial_np;
        self.matter.vmax = 0.0;
    }

    /// Surface pixel to metres.
    fn to_world(&self, x: f32, y: f32) -> (f32, f32) {
        let c = &self.ctl;
        let s = self.matter.p.s;
        let px = (x - c.offx) / c.scale;
        let py = c.wpy - (y - c.offy) / c.scale;
        (self.matter.p.ox + px * s, self.matter.p.oy + py * s)
    }

    /// One tick of `dt_s` (unless paused) and one picture.
    pub fn frame(&mut self, dt_s: f32, input: Input) -> Result<(), String> {
        self.tick(dt_s, input)?;
        self.present()
    }

    /// The reason the device failed, if it has: from then on nothing it computes or draws is to be trusted.
    pub fn failed(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|f| f.clone())
    }

    /// Destroys the device as a driver reset would, so the fallback can be exercised: the lost callback fires.
    pub fn lose_device(&self) {
        self.matter.gpu.device.destroy();
    }

    /// The live particles' positions and velocities as they stand, waiting for the GPU: (x, y, vx, vy) in SI.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_particles(&self) -> Result<Vec<[f32; 4]>, String> {
        let g = &self.matter.gpu;
        let np: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.tally, 16)?);
        let n = np.first().copied().unwrap_or(0);
        if n == 0 {
            return Ok(vec![]);
        }
        let parts: Vec<Part> = bytemuck::pod_collect_to_vec(&g.read(&self.matter.parts, 32 * u64::from(n))?);
        Ok(parts.iter().map(|p| [p.x[0], p.x[1], p.v[0], p.v[1]]).collect())
    }

    /// Particles in the solver, poured ones included, as of a frame or two ago.
    pub fn particles(&self) -> u32 {
        self.np
    }

    /// One tick of `dt_s` unless paused, submitted on its own: the pour and the parameters are written before it
    /// runs, so two ticks in one submission would share the second's. Draws nothing.
    pub fn tick(&mut self, dt_s: f32, input: Input) -> Result<(), String> {
        if let Some(e) = self.failed() {
            return Err(e);
        }
        self.frame += 1;
        self.collect_speed();
        let here = self.to_world(input.x, input.y);
        // A press starts from rest: the pointer's travel before it is not handed to the water.
        let held = input.pour || input.push;
        if !held {
            self.pointer = None;
            self.pointer_v = (0.0, 0.0);
        }
        if let Some(prev) = self.pointer {
            let v = ((here.0 - prev.0) / dt_s, (here.1 - prev.1) / dt_s);
            self.pointer_v = (0.5 * (self.pointer_v.0 + v.0), 0.5 * (self.pointer_v.1 + v.1));
        }
        self.pointer = Some(here);
        let s = self.matter.p.s;
        let c = &mut self.ctl;
        let k = (self.pointer_v.0.hypot(self.pointer_v.1) / c.vref).max(1.0);
        (c.bx, c.by, c.bvx, c.bvy) = (here.0, here.1, self.pointer_v.0 / k, self.pointer_v.1 / k);
        c.br = (0.03 * c.wpx).max(12.0) * s;
        c.bk = if input.push && !self.paused { BRUSH_WEIGHT } else { 0.0 };
        let offered = if input.pour && !self.paused {
            self.pour(here, dt_s, input.width_px)
        } else {
            self.outflow = 0.0;
            0
        };

        let m = &mut self.matter;
        let n = if self.paused { 0 } else { m.size_substeps(dt_s) };
        (self.substeps, self.vmax) = (n, m.vmax);
        let g = &m.gpu;
        g.queue.write_buffer(&m.params, 0, bytemuck::bytes_of(&m.p));
        g.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        g.queue.write_buffer(&self.tally, 4, bytemuck::bytes_of(&offered));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
        // The count is the GPU's: the pour claims slots, then it goes into Params.np over the CPU's stale copy.
        if offered > 0 {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("pour"), timestamp_writes: None });
            g.encode(&mut pass, &self.pour_ops);
        }
        enc.copy_buffer_to_buffer(&self.tally, 0, &m.params, 8, 4);
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            if n > 0 {
                g.encode(&mut pass, &m.tick_ops);
                g.encode(&mut pass, &self.brush_ops);
                for _ in 0..n {
                    g.encode(&mut pass, &m.substep_ops);
                }
                g.encode(&mut pass, &self.leave_ops);
            }
        }
        // Again, so the picture drawn before the next tick does not show the leavers' old slots.
        enc.copy_buffer_to_buffer(&self.tally, 0, &m.params, 8, 4);
        if n > 0 && !self.in_flight {
            enc.copy_buffer_to_buffer(&m.stat, 0, &self.staging, 0, STAT_BYTES);
            enc.copy_buffer_to_buffer(&self.tally, 0, &self.staging, STAT_BYTES, TALLY_BYTES);
        }
        g.queue.submit([enc.finish()]);
        if n > 0 && !self.in_flight {
            self.in_flight = true;
            let ready = self.ready.clone();
            self.staging.slice(..).map_async(wgpu::MapMode::Read, move |r| ready.store(r.is_ok(), Ordering::Release));
        }
        Ok(())
    }

    /// The particles as they stand, splatted and drawn to the surface.
    pub fn present(&mut self) -> Result<(), String> {
        if let Some(e) = self.failed() {
            return Err(e);
        }
        let g = &self.matter.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("present") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            g.encode(&mut pass, &self.view_ops);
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
        Ok(())
    }

    /// Picks up the fastest speed and the particle count from an earlier tick once its readback has landed.
    fn collect_speed(&mut self) {
        let _ = self.matter.gpu.device.poll(wgpu::PollType::Poll);
        if !self.in_flight || !self.ready.swap(false, Ordering::Acquire) {
            return;
        }
        if let Ok(range) = self.staging.slice(..).get_mapped_range() {
            let v2 = f32::from_bits(u32::from_le_bytes([range[0], range[1], range[2], range[3]]));
            self.matter.vmax = v2.max(0.0).sqrt();
            let k = STAT_BYTES as usize;
            self.np = u32::from_le_bytes([range[k], range[k + 1], range[k + 2], range[k + 3]]);
        }
        self.staging.unmap();
        self.in_flight = false;
    }

}

/// Keeps the first failure: later errors are usually its consequences.
fn record(failed: &Mutex<Option<String>>, why: String) {
    if let Ok(mut f) = failed.lock() {
        f.get_or_insert(why);
    }
}
