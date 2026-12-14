//! Compute pipelines, bind groups and the recorded list of dispatches. Every shader file has one layout: binding 0
//! is its per-dispatch `Cfg`, binding 1 the shared `Params`, bindings 2 and up read-write storage. A substep is a
//! fixed list of `Op`s recorded once and encoded into one compute pass each tick.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

const COMMON: &str = include_str!("shaders/common.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Cfg {
    pub nx: u32,
    pub ny: u32,
    pub n: u32,
    pub a: u32,
    pub b: u32,
    pub c: u32,
    pub d: u32,
    pub e: u32,
}

/// Workgroup counts, given or read from an indirect-arguments buffer (an index into `Gpu::indirect`) that an
/// earlier dispatch in the same pass wrote.
#[derive(Clone, Copy, Debug)]
pub enum Dispatch {
    Direct([u32; 2]),
    Indirect(usize),
    /// As `Indirect`, the arguments at a byte offset into a buffer of several (`indirect_args_n`).
    IndirectAt(usize, u64),
}

/// Indices into `Gpu::pipes` and `Gpu::binds`.
#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub pipe: usize,
    pub bind: usize,
    pub groups: Dispatch,
}

pub struct Module {
    label: String,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub pipes: Vec<wgpu::ComputePipeline>,
    /// Each pipeline's module and entry point, for profiles.
    pub pipe_names: Vec<String>,
    pub binds: Vec<wgpu::BindGroup>,
    pub indirect: Vec<wgpu::Buffer>,
    cfgs: Vec<(Cfg, wgpu::Buffer)>,
}

/// Workgroups of 256 for `n` items, folded into a second dimension past the 65535 limit (the shaders' `idx`).
pub fn groups(n: u32) -> Dispatch {
    let g = n.div_ceil(256).max(1);
    Dispatch::Direct(if g <= 65535 { [g, 1] } else { [65535, g.div_ceil(65535)] })
}

impl Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Gpu {
        Gpu { device, queue, pipes: Vec::new(), pipe_names: Vec::new(), binds: Vec::new(), indirect: Vec::new(), cfgs: Vec::new() }
    }

    pub fn module(&self, label: &str, source: &str, storage: u32) -> Module {
        // Natively the adapter allows more, so only a browser would catch an eleventh, and there by falling back to
        // the CPU (ADR 0035).
        assert!(storage <= 10, "{label}: {storage} storage buffers, WebGPU allows ten in a stage (ADR 0035)");
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let mut entries = vec![uniform(0), uniform(1)];
        for b in 0..storage {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 2 + b,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            });
        }
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries });
        let pipeline_layout =
            self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let code = format!("{COMMON}\n{source}");
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(code.into()) });
        Module { label: label.to_string(), layout, pipeline_layout, shader }
    }

    pub fn pipe(&mut self, m: &Module, entry: &str) -> usize {
        self.pipe_names.push(format!("{}.{entry}", m.label));
        let p = self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&m.pipeline_layout),
            module: &m.shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        self.pipes.push(p);
        self.pipes.len() - 1
    }

    fn cfg_buffer(&mut self, c: Cfg) -> usize {
        if let Some(i) = self.cfgs.iter().position(|(k, _)| *k == c) {
            return i;
        }
        let b = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cfg"),
            contents: bytemuck::bytes_of(&c),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.cfgs.push((c, b));
        self.cfgs.len() - 1
    }

    pub fn bind(&mut self, m: &Module, cfg: Cfg, params: &wgpu::Buffer, storage: &[&wgpu::Buffer]) -> usize {
        let ci = self.cfg_buffer(cfg);
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: self.cfgs[ci].1.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: params.as_entire_binding() },
        ];
        for (k, b) in storage.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry { binding: 2 + k as u32, resource: b.as_entire_binding() });
        }
        let g = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &m.layout, entries: &entries });
        self.binds.push(g);
        self.binds.len() - 1
    }

    pub fn storage(&self, label: &str, bytes: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes.max(16),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    }

    /// Indirect dispatch arguments that kernels also write: (x, y, z) workgroups, padded to 16 bytes.
    pub fn indirect_args(&mut self, label: &str) -> usize {
        self.indirect_args_n(label, 1)
    }

    /// `n` sets of indirect arguments in one buffer, set k at byte 16 k (`Dispatch::IndirectAt`).
    pub fn indirect_args_n(&mut self, label: &str, n: u32) -> usize {
        self.indirect.push(self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: 16 * u64::from(n.max(1)),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        self.indirect.len() - 1
    }

    /// A uniform buffer the queue rewrites (the shared `Params`).
    pub fn storage_uniform<T: Pod>(&self, v: &T) -> wgpu::Buffer {
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("params"),
            contents: bytemuck::bytes_of(v),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }

    pub fn storage_init(&self, label: &str, contents: &[u8]) -> wgpu::Buffer {
        let mut padded = contents.to_vec();
        padded.resize(contents.len().max(16), 0);
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: &padded,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        })
    }

    pub fn encode(&self, pass: &mut wgpu::ComputePass<'_>, ops: &[Op]) {
        let (mut pipe, mut bind) = (usize::MAX, usize::MAX);
        for op in ops {
            if pipe != op.pipe {
                pass.set_pipeline(&self.pipes[op.pipe]);
                pipe = op.pipe;
            }
            if bind != op.bind {
                pass.set_bind_group(0, &self.binds[op.bind], &[]);
                bind = op.bind;
            }
            match op.groups {
                Dispatch::Direct([x, y]) => pass.dispatch_workgroups(x, y, 1),
                Dispatch::Indirect(i) => pass.dispatch_workgroups_indirect(&self.indirect[i], 0),
                Dispatch::IndirectAt(i, at) => pass.dispatch_workgroups_indirect(&self.indirect[i], at),
            }
        }
    }

    /// Copies a buffer back to the CPU, waiting for the GPU.
    pub fn read(&self, src: &wgpu::Buffer, bytes: u64) -> Result<Vec<u8>, String> {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        enc.copy_buffer_to_buffer(src, 0, &staging, 0, bytes);
        self.queue.submit([enc.finish()]);
        let slice = staging.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("{e}"))?;
        let out = slice.get_mapped_range().map_err(|e| format!("{e}"))?.to_vec();
        staging.unmap();
        Ok(out)
    }
}

/// The high-performance adapter, its device with every limit it has and timestamps where it has them, and its name.
pub(crate) async fn device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<(Gpu, String, wgpu::Adapter), String> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no GPU adapter: {e}"))?;
    let info = adapter.get_info();
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("jp"),
            required_limits: adapter.limits(),
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("{e}"))?;
    Ok((Gpu::new(device, queue), format!("{} ({:?})", info.name, info.backend), adapter))
}
