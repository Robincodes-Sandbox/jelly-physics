//! One tick of the live view: the pointer, the pour, the substeps and the leavers in one submission, and the
//! fastest speed and particle count picked up from an earlier one.

use super::{BRUSH_WEIGHT, Input, Live, STAT_BYTES, TALLY_BYTES};
use crate::GpuMatter;
use crate::kernels::Op;
use std::sync::atomic::Ordering;

impl Live {
    /// One tick of `dt_s` unless paused, submitted on its own: the pour and the parameters are written before it
    /// runs, so two ticks in one submission would share the second's. Draws nothing.
    pub fn tick(&mut self, dt_s: f32, input: Input) -> Result<(), String> {
        if let Some(e) = self.failed() {
            return Err(e);
        }
        self.frame += 1;
        self.collect_speed();
        if let Some(e) = self.failed() {
            return Err(e);
        }
        let mut ledger = self.matter.ledger.take();
        if let Some(l) = ledger.as_mut() {
            l.np = self.gpu_np()?;
            self.matter.ledger_open(l)?;
        }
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
        self.jet_speed = 0.0;
        self.matter.spray.jet = false;
        let offered = match input.rows {
            _ if self.paused => 0,
            Some(r) => self.pour_rows(r, dt_s, input.material),
            None if input.pour => self.pour(here, dt_s, &input),
            None => {
                let placed = std::mem::take(&mut self.placed);
                self.offer(placed)
            }
        };
        let erase = if self.paused { Vec::new() } else { std::mem::take(&mut self.erase) };
        self.matter.gpu.queue.write_buffer(&self.erase_buf, 0, bytemuck::cast_slice(&Self::eraser(&erase)));
        // The crossing can add particles too: the bound on the count allows its most.
        let most = offered.saturating_add(self.cross.most());
        self.rb.offered += u64::from(most);
        self.rb.bound = self.rb.bound.saturating_add(most);

        if self.matter.has_bodies {
            self.body_state();
        }
        let m = &mut self.matter;
        m.vmax = m.vmax.max(self.jet_speed);
        let n = if self.paused { 0 } else { m.size_substeps(dt_s) };
        m.p.pour_sub = if offered > 0 && self.pour_source { n } else { 0 };
        (self.substeps, self.vmax) = (n, m.vmax.max(m.spray.vmax));
        let g = &m.gpu;
        g.queue.write_buffer(&m.params, 0, bytemuck::bytes_of(&m.p));
        super::flats::camera(&mut self.ctl, dt_s);
        if n > 0 {
            self.ctl.clock = (self.ctl.clock + dt_s) % 3600.0;
        }
        if n > 0 {
            self.cross.prepare(g, dt_s);
            m.sleep.prepare(g);
        }
        g.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        g.queue.write_buffer(&self.tally, 4, bytemuck::bytes_of(&offered));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
        // The count is the GPU's: the pour claims slots, then it goes into Params.np over the CPU's stale copy.
        if offered > 0 {
            enc.clear_buffer(&m.src, 0, None);
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("pour"), timestamp_writes: None });
            g.encode(&mut pass, &self.pour_ops);
        }
        enc.copy_buffer_to_buffer(&self.tally, 0, &m.params, 8, 4);
        let measured = n > 0 && ledger.is_some();
        let traced = n > 0 && !measured && m.trace.is_some();
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            if n > 0 {
                g.encode(&mut pass, &m.tick_ops);
                g.encode(&mut pass, &self.brush_ops);
                if m.has_bodies {
                    g.encode(&mut pass, &[m.bodies.open]);
                }
                if !measured && !traced {
                    for _ in 0..n {
                        m.encode_substep(&mut pass);
                    }
                    after_substeps(m, &self.cross, &self.leave_ops, &mut pass, dt_s);
                }
            }
        }
        // The ledger's tick: the same dispatches, submitted phase by phase with the energy read between.
        if let (true, Some(l)) = (measured, ledger.as_mut()) {
            m.gpu.queue.submit([enc.finish()]);
            l.np = u32::from_le_bytes(m.gpu.read(&self.tally, 4)?[..4].try_into().map_err(|_| "tally")?);
            m.ledger_substeps(l, n)?;
            enc = m.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            after_substeps(m, &self.cross, &self.leave_ops, &mut pass, dt_s);
        }
        if traced {
            m.gpu.queue.submit([enc.finish()]);
            let np = u32::from_le_bytes(m.gpu.read(&self.tally, 4)?[..4].try_into().map_err(|_| "tally")?);
            m.trace_substeps(np, n)?;
            enc = m.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            after_substeps(m, &self.cross, &self.leave_ops, &mut pass, dt_s);
        }
        let g = &m.gpu;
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
        self.copy_forces(n);
        self.matter.ledger = ledger;
        Ok(())
    }

    /// The particle count on the GPU, from the tally.
    fn gpu_np(&self) -> Result<u32, String> {
        let b = self.matter.gpu.read(&self.tally, 4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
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
            let counters: &[u32] = bytemuck::cast_slice(&range[..STAT_BYTES as usize]);
            self.matter.spray.vmax = f32::from_bits(counters[4]).max(0.0).sqrt();
            self.matter.spray.pending = counters[7] != 0;
            if counters[5] != 0 || counters[6] != 0 {
                super::record(&self.failed, format!("loose-flight guard: walk{}, finite/speed{}", counters[5], counters[6]));
            }
            let k = STAT_BYTES as usize;
            self.np = u32::from_le_bytes([range[k], range[k + 1], range[k + 2], range[k + 3]]);
        }
        self.staging.unmap();
        self.in_flight = false;
    }
}

/// After the substeps: the bodies' close, the heat, the sleep, the crossing and the leavers.
fn after_substeps(m: &mut GpuMatter, cross: &super::cross::Cross, leave: &[Op], pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
    if m.has_bodies {
        m.gpu.encode(pass, &[m.bodies.close]);
    }
    m.heat.encode(&m.gpu, pass, dt_s);
    // Before the crossing and the leavers, so it sees the particles of P.np only: one taken or erased is missing from
    // its region's count next tick, which wakes it.
    m.sleep.encode(&m.gpu, pass);
    cross.encode(&m.gpu, pass);
    m.gpu.encode(pass, leave);
}
