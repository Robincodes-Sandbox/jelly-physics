//! The live view: the solver drawing straight from its particle buffer into a window surface, with a pointer that
//! pours liquid and pushes it about. Nothing here waits on the GPU, so the same code can run in a browser canvas:
//! the fastest speed, which sizes the substeps, comes back a frame or two late through a mapped buffer.

use crate::kernels::{groups, Cfg, Op};
use crate::{device, GpuMatter, Part};
use bytemuck::{Pod, Zeroable};
use jp_materials::{Settings, Table};
use jp_world::World;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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
}

/// How much velocity the brush hands over per tick at its centre.
const BRUSH_WEIGHT: f32 = 0.35;
/// The field is at least this many pixels a cell: one pixel shows the particle lattice as moire.
const MIN_FIELD_CELL_PX: u32 = 2;
/// The pour is a nozzle this fraction of the box wide, emitting downward at this fraction of `vref`.
const NOZZLE_WIDTH: f32 = 0.008;
const NOZZLE_SPEED: f32 = 0.25;

pub struct Live {
    pub matter: GpuMatter,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    ctl: Ctl,
    ctl_buf: wgpu::Buffer,
    view_ops: Vec<Op>,
    brush_ops: Vec<Op>,
    draw: wgpu::RenderPipeline,
    draw_bind: wgpu::BindGroup,
    initial: Vec<Part>,
    initial_np: u32,
    staging: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    in_flight: bool,
    pointer: Option<(f32, f32)>,
    pointer_v: (f32, f32),
    /// Pixels the nozzle's outflow has travelled since its last row.
    outflow: f32,
    frame: u64,
    pub paused: bool,
    /// Substeps in the last frame's tick, and the fastest speed the substeps were sized by.
    pub substeps: u32,
    pub vmax: f32,
}

impl Live {
    /// The world's particles and terrain on a surface of `width` by `height` pixels, with room for `extra`
    /// poured particles.
    pub fn new(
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
        let (gpu, adapter_name, adapter) = pollster::block_on(device(&instance, Some(&surface)))?;
        let mut config = surface.get_default_config(&adapter, width.max(1), height.max(1)).ok_or("the surface does not suit this adapter")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);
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

        let initial = g.read(&matter.parts, 32 * u64::from(n))?;
        let initial: Vec<Part> = bytemuck::try_cast_slice(&initial).map_err(|e| format!("{e}"))?.to_vec();
        let staging = g.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stat readback"),
            size: 16,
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
            staging,
            ready: Arc::new(AtomicBool::new(false)),
            in_flight: false,
            pointer: None,
            pointer_v: (0.0, 0.0),
            outflow: 0.0,
            frame: 0,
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
        self.surface.configure(&self.matter.gpu.device, &self.config);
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
        self.matter.p.np = self.initial_np;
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
        if input.pour && !self.paused {
            self.pour(here, dt_s);
        } else {
            self.outflow = 0.0;
        }

        let m = &mut self.matter;
        let n = if self.paused { 0 } else { ((dt_s * m.vmax / (m.cfl * m.p.h)).ceil() as u32).clamp(1, m.max_substeps) };
        m.p.dt = dt_s / n.max(1) as f32;
        (self.substeps, self.vmax) = (n, m.vmax);
        let g = &m.gpu;
        g.queue.write_buffer(&m.params, 0, bytemuck::bytes_of(&m.p));
        g.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            if n > 0 {
                g.encode(&mut pass, &m.tick_ops);
                g.encode(&mut pass, &self.brush_ops);
                for _ in 0..n {
                    g.encode(&mut pass, &m.substep_ops);
                }
            }
            g.encode(&mut pass, &self.view_ops);
        }
        if n > 0 && !self.in_flight {
            enc.copy_buffer_to_buffer(&m.stat, 0, &self.staging, 0, 16);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            _ => None,
        };
        if let Some(t) = &frame {
            draw_to(&self.draw, &self.draw_bind, &mut enc, &t.texture);
        }
        g.queue.submit([enc.finish()]);
        if n > 0 && !self.in_flight {
            self.in_flight = true;
            let ready = self.ready.clone();
            self.staging.slice(..).map_async(wgpu::MapMode::Read, move |r| ready.store(r.is_ok(), Ordering::Release));
        }
        if let Some(t) = frame {
            self.matter.gpu.queue.present(t);
        }
        Ok(())
    }

    /// The last frame's picture drawn again offscreen and read back: (width, height, RGBA rows from the top). Waits
    /// for the GPU, so it is for checks and stills, not for every frame.
    pub fn capture(&self) -> Result<(u32, u32, Vec<u8>), String> {
        let (w, h) = (self.config.width, self.config.height);
        let g = &self.matter.gpu;
        let tex = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (4 * w).div_ceil(256) * 256;
        let buf = g.storage("capture", u64::from(row * h));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture") });
        draw_to(&self.draw, &self.draw_bind, &mut enc, &tex);
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        g.queue.submit([enc.finish()]);
        let raw = g.read(&buf, u64::from(row * h))?;
        let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut out = Vec::with_capacity((4 * w * h) as usize);
        for y in 0..h as usize {
            for px in raw[y * row as usize..][..4 * w as usize].chunks_exact(4) {
                out.extend_from_slice(&if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] });
            }
        }
        Ok((w, h, out))
    }

    /// Picks up the fastest speed from an earlier tick once its readback has landed.
    fn collect_speed(&mut self) {
        let _ = self.matter.gpu.device.poll(wgpu::PollType::Poll);
        if !self.in_flight || !self.ready.swap(false, Ordering::Acquire) {
            return;
        }
        if let Ok(range) = self.staging.slice(..).get_mapped_range() {
            let v2 = f32::from_bits(u32::from_le_bytes([range[0], range[1], range[2], range[3]]));
            self.matter.vmax = v2.max(0.0).sqrt();
        }
        self.staging.unmap();
        self.in_flight = false;
    }

    /// The nozzle at `at`: rows of one particle a pixel, a pixel apart along the outflow, so the stream leaves at the
    /// rest spacing whatever the frame rate. The pointer's velocity rides on top.
    fn pour(&mut self, at: (f32, f32), dt_s: f32) {
        let m = &mut self.matter;
        let s = m.p.s;
        let r = (0.5 * NOZZLE_WIDTH * self.ctl.wpx).max(3.0) as i32;
        let speed = NOZZLE_SPEED * self.ctl.vref;
        self.outflow += speed * dt_s / s;
        let (cx, cy) = (((at.0 - m.p.ox) / s) as i32, ((at.1 - m.p.oy) / s) as i32);
        let (w, h) = (2 * m.cells.0 as i32, 2 * m.cells.1 as i32);
        let edge = 2 * crate::MARGIN + 2;
        let v = [self.ctl.bvx, self.ctl.bvy - speed];
        let mut new = Vec::new();
        while self.outflow >= 1.0 {
            self.outflow -= 1.0;
            // Earlier rows of this frame have already travelled further down.
            let y = cy - self.outflow as i32;
            for x in cx - r..=cx + r {
                let inside = x >= edge && y >= edge && x < w - edge && y < h - edge;
                if !inside || m.solid_px[(y * w + x) as usize] != 0 {
                    continue;
                }
                let py = m.p.oy + (y as f32 + 0.5 - self.outflow.fract()) * s;
                new.push(Part { x: [m.p.ox + (x as f32 + 0.5) * s, py], v, ..Part::default() });
            }
        }
        new.truncate((m.capacity - m.p.np) as usize);
        if new.is_empty() {
            return;
        }
        m.gpu.queue.write_buffer(&m.parts, 32 * u64::from(m.p.np), bytemuck::cast_slice(&new));
        m.p.np += new.len() as u32;
    }
}

fn draw_to(draw: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, enc: &mut wgpu::CommandEncoder, target: &wgpu::Texture) {
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("draw"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
    rp.set_pipeline(draw);
    rp.set_bind_group(0, bind, &[]);
    rp.draw(0..3, 0..1);
}

fn draw_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, bufs: [&wgpu::Buffer; 4]) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
    let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..4)
        .map(|b| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        })
        .collect();
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("draw"), entries: &entries });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("draw"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("draw"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/draw.wgsl").into()) });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("draw"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let entries: Vec<wgpu::BindGroupEntry> = bufs.iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect();
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("draw"), layout: &layout, entries: &entries });
    (pipe, bind)
}
