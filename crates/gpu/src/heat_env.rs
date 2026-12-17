//! Bounded object/environment exchange, acknowledged through one asynchronous batch (ADR 0096).
use super::*;
use crate::live::readback::MapCompletion;

pub const ENV_MAX: usize = 64;
const RECORD_BYTES: u64 = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct EnvironmentRequest {
    pub id: u32,
    pub x_m: f32,
    pub y_m: f32,
    pub cos: f32,
    pub sin: f32,
    pub half_length_m: f32,
    pub half_width_m: f32,
    pub casing_k: f32,
    pub capacity_j_k: f32,
    pub conductance_dt_j_k: f32,
    pub surface_area_dt_m2_s: f32,
    pub reply: [f32; 5],
}
const _: () = assert!(std::mem::size_of::<EnvironmentRequest>() as u64 == RECORD_BYTES);

pub struct Environment {
    op: Op,
    records: wgpu::Buffer,
    read: Option<wgpu::Buffer>,
    pending: Vec<EnvironmentRequest>,
    count: usize,
    encoded: bool,
    in_flight: bool,
    ready: MapCompletion,
}

impl Environment {
    pub fn new(g: &mut Gpu, params: &wgpu::Buffer, c: Cfg, cells: &wgpu::Buffer, mats: &wgpu::Buffer, dtemp: &wgpu::Buffer, air: &air::Air) -> Self {
        let records = g.storage("object environment", RECORD_BYTES * ENV_MAX as u64);
        let module = g.module("object environment", include_str!("shaders/object_env.wgsl"), 6);
        let bind = g.bind(&module, c, params, &[&records, cells, mats, &air.q, &air.vel, dtemp]);
        let op = Op { pipe: g.pipe(&module, "exchange"), bind, groups: groups(1) };
        Self { op, records, read: None, pending: Vec::new(), count: 0, encoded: false, in_flight: false, ready: MapCompletion::default() }
    }
    pub fn busy(&self) -> bool {
        self.count != 0
    }
    pub fn queue(&mut self, requests: &[EnvironmentRequest]) -> bool {
        if self.busy() || requests.is_empty() || requests.len() > ENV_MAX {
            return false;
        }
        if requests.iter().any(|r| {
            ![r.x_m, r.y_m, r.cos, r.sin, r.half_length_m, r.half_width_m, r.casing_k, r.capacity_j_k, r.conductance_dt_j_k, r.surface_area_dt_m2_s]
                .iter()
                .all(|v| v.is_finite())
                || r.half_length_m < 0.0
                || r.half_width_m < 0.0
                || r.capacity_j_k <= 0.0
                || r.conductance_dt_j_k < 0.0
                || r.surface_area_dt_m2_s < 0.0
        }) {
            return false;
        }
        self.pending.extend_from_slice(requests);
        self.count = requests.len();
        true
    }
    pub fn encode(&mut self, g: &Gpu, pass: &mut wgpu::ComputePass<'_>) {
        if self.pending.is_empty() {
            return;
        }
        let mut records = [EnvironmentRequest::default(); ENV_MAX];
        records[..self.count].copy_from_slice(&self.pending);
        g.queue.write_buffer(&self.records, 0, bytemuck::cast_slice(&records));
        g.encode(pass, std::slice::from_ref(&self.op));
        self.pending.clear();
        self.encoded = true;
    }
    pub fn take(&mut self, g: &Gpu) -> Option<Vec<EnvironmentRequest>> {
        let _ = g.device.poll(wgpu::PollType::Poll);
        let bytes = RECORD_BYTES * self.count as u64;
        if self.encoded && !self.in_flight {
            let buf = self.read.get_or_insert_with(|| {
                g.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("object environment readback"),
                    size: RECORD_BYTES * ENV_MAX as u64,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
            let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("object environment copy") });
            enc.copy_buffer_to_buffer(&self.records, 0, buf, 0, bytes);
            g.queue.submit([enc.finish()]);
            let ready = self.ready.clone();
            buf.slice(..bytes).map_async(wgpu::MapMode::Read, move |r| ready.finish(r.is_ok()));
            self.in_flight = true;
        }
        if !self.in_flight {
            return None;
        }
        if !self.ready.take()? {
            self.in_flight = false;
            self.encoded = false;
            self.count = 0;
            return None;
        }
        let buf = self.read.as_ref().expect("in-flight environment buffer");
        let out = buf.slice(..bytes).get_mapped_range().ok().map(|r| bytemuck::pod_collect_to_vec(&r));
        buf.unmap();
        self.in_flight = false;
        self.encoded = false;
        self.count = 0;
        out
    }
}

impl crate::Live {
    pub(crate) fn pending_environment(&self, pending: &mut Vec<MapCompletion>) {
        let env = &self.matter.heat.environment;
        if env.in_flight {
            pending.push(env.ready.clone());
        }
    }
    pub fn heat_active(&self) -> bool {
        self.matter.heat.on
    }

    pub fn environment_busy(&self) -> bool {
        self.matter.heat.environment.busy()
    }
    pub fn queue_environment(&mut self, requests: &[EnvironmentRequest]) -> bool {
        let accepted = self.matter.heat.environment.queue(requests);
        self.matter.heat.on |= accepted;
        accepted
    }
    pub fn take_environment(&mut self) -> Option<Vec<EnvironmentRequest>> {
        self.matter.heat.environment.take(&self.matter.gpu)
    }
}
