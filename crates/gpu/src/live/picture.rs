//! The picture: the image the view kernels drew, fitted to a texture by one full-screen triangle.

use super::Live;

impl Live {
    /// Size splats and spray from the conservative live particle bound used by tick and readback.
    fn view_kernels(&self) -> impl Iterator<Item = crate::kernels::Op> + '_ {
        let len = self.view_ops.len() - usize::from(!self.matter.heat.on);
        let groups = crate::kernels::groups(self.rb.bound);
        let gas = self.matter.heat.on;
        let glow = self.ctl.mode == 0 && (gas || self.ctl.gelatin.iter().any(|q| q.deep[3] > 0.0));
        let overlay = glow || self.ctl.mode != 0;
        let [sum, fire, transport, tint] = super::look::GLOW_PASSES;
        self.view_ops[..len].iter().copied().enumerate().filter_map(move |(i, mut op)| {
            if ((i == sum || i == transport) && !glow) || (i == fire && (!glow || !gas || self.ctl.light == 0)) || (i == tint && !overlay) {
                return None;
            }
            if i == super::look::RUNNER_PASS && self.matter.flat.on && self.ctl.nflat <= 1 && self.ctl.runner_x == 0 {
                return None;
            }
            if i == super::look::BURIAL_PASS && self.matter.flat.on && self.ctl.nflat <= 1 && !self.matter.grains {
                return None;
            }
            if super::look::PARTICLE_PASSES.contains(&i) {
                op.groups = groups;
            }
            Some(op)
        })
    }

    pub(super) fn encode_pixels(&self, pass: &mut wgpu::ComputePass<'_>) {
        for op in self.view_kernels() {
            self.matter.gpu.encode(pass, std::slice::from_ref(&op));
        }
    }

    /// The picture's kernels timed on the GPU, as `GpuMatter::profile` times a substep: phase "view" first, then each
    /// kernel; with HDR on, phase "hdr", the meter. The draw to the screen is left out, one quad.
    pub fn profile_view(&self) -> Result<Vec<(String, f64, usize)>, String> {
        let view: Vec<_> = self.view_kernels().collect();
        let mut plan: Vec<_> = view.iter().map(|op| ("view", op)).collect();
        if self.ctl.hdr != 0 {
            plan.extend(self.hdr_ops.iter().map(|op| ("hdr", op)));
        }
        self.matter.time(&plan)
    }

    /// The particles as they stand drawn offscreen at the surface's size and read back: (width, height, RGBA rows
    /// from the top). Waits for the GPU, so it is for checks and stills, not for every frame.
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
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            self.encode_view(&mut pass);
        }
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
            for px in raw[y * row as usize..][..4 * w as usize].as_chunks::<4>().0 {
                out.extend_from_slice(&if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] });
            }
        }
        Ok((w, h, out))
    }
}

/// What view.wgsl drew on each pixel of its rectangle, from its own words rather than the colours: `w` by `h` world
/// pixels from the look's (x0, y0), rows from the bottom, y up, as the kernels index them.
pub struct ViewPixels {
    pub w: u32,
    pub h: u32,
    /// `flags`: DENSE 1, LIQUID 2, SPRAY 8, a drawn grain's material plus one in bits 8 to 13.
    pub flags: Vec<u32>,
    /// The last liquid particle to splat on the pixel, as (index + 1) << 6 | material; 0 for none.
    pub liquid: Vec<u32>,
    /// The last grain in the pixel, its index plus one; 0 for none.
    pub grain: Vec<u32>,
    pub img: Vec<u32>,
}

impl ViewPixels {
    /// Pixel c drawn in a liquid's colours: the liquid's body, a drop, or an empty pixel `drops` filled from the liquid
    /// (no grain drawn, not the background). `bg` is `view_origin`'s background word. Terrain counts too: check it apart.
    pub fn liquid_drawn(&self, c: usize, bg: u32) -> bool {
        let f = self.flags[c];
        if (f >> 8) & 63 != 0 {
            return false;
        }
        f & (2 | 8) != 0 || (self.img[c] & 0xff_ffff) != (bg & 0xff_ffff) && self.img[c] != 0
    }
}

impl Live {
    /// The view's own words after drawing the picture as it stands (`ViewPixels`). Waits for the GPU; for checks.
    pub fn read_view(&self) -> Result<ViewPixels, String> {
        let g = &self.matter.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("read view") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            self.encode_pixels(&mut pass);
        }
        g.queue.submit([enc.finish()]);
        let (w, h) = (self.ctl.vw, self.ctl.vh);
        let np = u64::from(w * h);
        let words = |b: &wgpu::Buffer, n: u64| -> Result<Vec<u32>, String> { Ok(bytemuck::cast_slice::<u8, u32>(&g.read(b, 4 * n)?).to_vec()) };
        let [flags, tag, img] = &self.pixels;
        let flags = words(flags, np)?;
        let tags = words(tag, 3 * np)?;
        let img = words(img, np)?;
        let n = np as usize;
        Ok(ViewPixels { w, h, flags, liquid: tags[..n].to_vec(), grain: tags[2 * n..].to_vec(), img })
    }

    /// The look's rectangle origin in world pixels and its background colour, for `ViewPixels`.
    pub fn view_origin(&self) -> (i32, i32, u32) {
        (self.ctl.vx0, self.ctl.vy0, super::look::rgba(self.look.background))
    }

    /// The surface pixel the pointer must be at to act on world pixel (x, y), y up: `to_world`'s inverse in the plain
    /// view (one flat).
    pub fn screen_at(&self, x: f32, y: f32) -> (f32, f32) {
        let c = &self.ctl;
        let (fx, fy) = (x - c.vx0 as f32, y - c.vy0 as f32);
        (c.offx + fx * c.scale, c.offy + (c.fh - fy) * c.scale)
    }
}

impl Live {
    /// Milliseconds a draw of the picture to the screen takes at the surface's size: `n` draws in one submission,
    /// waited for, the wall time over `n`. For comparing draws (ADR 0079), not an exact GPU time.
    pub fn time_draw(&self, n: u32) -> Result<f64, String> {
        let (w, h) = (self.config.width, self.config.height);
        let g = &self.matter.gpu;
        let tex = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("draw timing"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let mut best = f64::MAX;
        for _ in 0..5 {
            let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("draw timing") });
            for _ in 0..n {
                draw_to(&self.draw, &self.draw_bind, &mut enc, &tex);
            }
            let t = std::time::Instant::now();
            g.queue.submit([enc.finish()]);
            g.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("{e}"))?;
            best = best.min(t.elapsed().as_secs_f64() * 1e3 / f64::from(n));
        }
        Ok(best)
    }
}

pub(super) fn draw_to(draw: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, enc: &mut wgpu::CommandEncoder, target: &wgpu::Texture) {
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

/// The pipeline that fits the view's image to the target; its bindings are the view's control block, the image, the
/// colour tables (for the background around it), the flats' surfaces (the 3D look), the view's density buffer (the
/// edge field and the emission) and the exposure (`hdr.rs`).
pub(super) fn draw_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let src = format!("{}{}{}", include_str!("../shaders/ctl.wgsl"), include_str!("../shaders/draw.wgsl"), super::look::EMIT);
    fitted(device, format, "draw", &src, 6)
}

/// A full-screen triangle into `format` by `source`'s `vs` and `fs`, over `n` read-only storage buffers.
pub(super) fn fitted(device: &wgpu::Device, format: wgpu::TextureFormat, label: &str, source: &str, n: u32) -> wgpu::RenderPipeline {
    let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..n)
        .map(|b| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        })
        .collect();
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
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
    })
}

pub(super) fn draw_bind(device: &wgpu::Device, pipe: &wgpu::RenderPipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("draw"), layout: &pipe.get_bind_group_layout(0), entries: &entries })
}
