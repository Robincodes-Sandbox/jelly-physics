//! One tick of the live view: the pointer, the pour, the substeps and the leavers in one submission, and the
//! fastest speed and particle count picked up from an earlier one.

use super::{BRUSH_WEIGHT, Input, Live, STAT_BYTES, TALLY_BYTES};
use crate::GpuMatter;
use crate::kernels::{Op, groups};

impl Live {
    /// One tick of `dt_s` unless paused, submitted on its own: the pour and the parameters are written before it
    /// runs, so two ticks in one submission would share the second's. Draws nothing.
    pub fn tick(&mut self, dt_s: f32, input: Input) -> Result<(), String> {
        if let Some(e) = self.failed() {
            return Err(e);
        }
        self.frame += 1;
        self.collect_speed();
        self.hdr.owe(dt_s);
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
        let brush_radius = self.push_radius_m();
        let c = &mut self.ctl;
        let k = (self.pointer_v.0.hypot(self.pointer_v.1) / c.vref).max(1.0);
        (c.bx, c.by, c.bvx, c.bvy) = (here.0, here.1, self.pointer_v.0 / k, self.pointer_v.1 / k);
        c.br = brush_radius;
        c.bk = if input.push && !self.paused { BRUSH_WEIGHT } else { 0.0 };
        self.jet_speed = 0.0;
        let displace = self.prepare_displacement();
        let offered = match input.rows {
            _ if self.paused => 0,
            Some(r) if self.steam_id != 0 && input.material == self.steam_id => {
                self.pour_steam(((r.x as f32 + 0.5 * r.width as f32) * s, r.y as f32 * s), dt_s)
            }
            None if self.steam_id != 0 && input.material == self.steam_id && input.pour => self.pour_steam(here, dt_s),
            Some(r) => self.pour_rows(r, dt_s, input.material, false),
            None if input.pour => self.pour(here, dt_s, &input),
            None => {
                let placed = std::mem::take(&mut self.placed);
                self.offer(placed)
            }
        };
        let brush = self.upload_erases() && !self.hold_matter;
        // The crossing can add particles too: the bound on the count allows its most.
        let most = offered.saturating_add(self.cross.most());
        self.rb.offered += u64::from(most);
        self.rb.bound = self.rb.bound.saturating_add(most).min(self.matter.capacity);
        let particle_groups = groups(self.rb.bound);
        if self.matter.flat.on {
            // The final once-per-tick kernel applies the depth loss to live particles.
            if let Some(op) = self.matter.tick_ops.last_mut() {
                op.groups = particle_groups;
            }
        }
        let mut leave = self.leave_ops;
        for op in &mut leave[..3] {
            op.groups = particle_groups;
        }

        let m = &mut self.matter;
        // A weapon's matter (`emit.rs`) as the hose's: the substeps sized for the speed it was handed.
        let source = self.jet_speed.max(std::mem::take(&mut self.emit.speed));
        m.vmax = m.vmax.max(source);
        // Keep liquid travel in play units on a refined grid, at most twice the usual cell count.
        // Grains still need the full cadence for friction. Inlets and moving rims keep it for impact.
        let refinement = (self.world_scale * 0.015 / m.p.s).clamp(1.0, 2.0);
        let speed = (m.vmax / refinement).max(self.grain_peak).max(source).max(self.rim_speed);
        let n = if self.paused || self.hold_matter { 0 } else { m.size_substeps(dt_s, speed) };
        // A pocket under a moving mask or a pressed inlet can drive a single sample far past the available head.
        // Allow the full inlet or rim speed plus a fall through the box, including fast incoming spray.
        let drive = source.max(self.rim_speed);
        // Without gravitational head a slow stream can otherwise clip normal pressure exchange, even
        // in a faster stream elsewhere. Allow one cell per base substep, independent of adaptive speed.
        let head_v2 = drive * drive + 2.0 * m.p.g.abs() * m.p.h * m.p.ny as f32;
        // At large world scales keep this allowance below half the viewer limit.
        let cell_speed = (m.p.h / m.max_substep_s).min(0.5 * crate::MAX_FACE_SPEED_M_S);
        m.p.head_v2 = if self.rim_speed > 0.0 || offered > 0 { head_v2.max(cell_speed * cell_speed) } else { 0.0 };
        m.p.pour_sub = if offered > 0 && self.pour_source { n } else { 0 };
        (self.substeps, self.vmax) = (n, m.vmax);
        if m.has_bodies {
            self.body_state(n);
        }
        let m = &mut self.matter;
        let g = &m.gpu;
        g.queue.write_buffer(&m.params, 0, bytemuck::bytes_of(&m.p));
        super::flats::camera(&mut self.ctl, dt_s);
        if n > 0 || self.hold_matter {
            self.ctl.clock = (self.ctl.clock + dt_s) % 3600.0;
        }
        if n > 0 {
            self.cross.prepare(g, dt_s);
            m.sleep.prepare(g);
        }
        g.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
        g.queue.write_buffer(&self.tally, 4, bytemuck::bytes_of(&offered));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("live") });
        if self.ctl.history[0] > 0 {
            let count = self.rb.bound.min(self.ctl.history[0]);
            self.ctl.history[1] = count;
            if count > 0 {
                let at = 16 * u64::from(self.ctl.vw) * u64::from(self.ctl.vh);
                enc.copy_buffer_to_buffer(&m.parts, 0, &self.pixels[1], at, crate::PART_BYTES * u64::from(count));
            }
        }
        // The count is the GPU's: the pour claims slots, then it goes into Params.np over the CPU's stale copy.
        if offered > 0 {
            enc.clear_buffer(&m.src, 0, None);
        }
        if offered > 0 || brush {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("pour"), timestamp_writes: None });
            let [pour, commit, erase] = self.pour_ops.as_slice() else { unreachable!("pour pipeline order") };
            if offered > 0 {
                g.encode(&mut pass, &[*pour, *commit]);
            }
            // ADR 0175. Compact the edit-time selection before the opening can admit particles.
            if brush {
                let mut cut = leave;
                cut[0] = Op { groups: particle_groups, ..*erase };
                g.encode(&mut pass, &cut);
            }
        }
        enc.copy_buffer_to_buffer(&self.tally, 0, &m.params, 8, 4);
        let measured = n > 0 && ledger.is_some();
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("live"), timestamp_writes: None });
            if displace {
                g.encode(&mut pass, &[Op { groups: particle_groups, ..m.bodies.displace }]);
            }
            if n > 0 {
                g.encode(&mut pass, &m.tick_ops);
                g.encode(&mut pass, &self.brush_ops);
                if m.has_bodies {
                    g.encode(&mut pass, &[m.bodies.open]);
                }
                if !measured {
                    for _ in 0..n {
                        m.encode_substep(&mut pass, Some(particle_groups));
                    }
                    after_substeps(m, &self.cross, &leave, &mut pass, dt_s);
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
            after_substeps(m, &self.cross, &leave, &mut pass, dt_s);
        }
        let g = &m.gpu;
        // Again, so the picture drawn before the next tick does not show the leavers' old slots.
        enc.copy_buffer_to_buffer(&self.tally, 0, &m.params, 8, 4);
        if n > 0 && !self.in_flight {
            enc.copy_buffer_to_buffer(&m.stat, 0, &self.staging, 0, STAT_BYTES);
            enc.copy_buffer_to_buffer(&self.tally, 0, &self.staging, STAT_BYTES, TALLY_BYTES);
            enc.copy_buffer_to_buffer(&m.sleep.mode, crate::sleep::SUMMARY_AT, &self.staging, STAT_BYTES + TALLY_BYTES, crate::sleep::SUMMARY_BYTES);
        }
        g.queue.submit([enc.finish()]);
        if n > 0 && !self.in_flight {
            self.in_flight = true;
            self.offered_at_stats = self.rb.offered;
            let ready = self.ready.clone();
            self.staging.slice(..).map_async(wgpu::MapMode::Read, move |r| ready.finish(r.is_ok()));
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
        if !self.in_flight {
            return;
        }
        let Some(ready) = self.ready.take() else { return };
        self.in_flight = false;
        if !ready {
            return;
        }
        if let Ok(range) = self.staging.slice(..).get_mapped_range() {
            let v2 = f32::from_bits(u32::from_le_bytes([range[0], range[1], range[2], range[3]]));
            self.matter.vmax = v2.max(0.0).sqrt();
            self.grain_peak = f32::from_le_bytes([range[4], range[5], range[6], range[7]]).max(0.0).sqrt();
            let k = STAT_BYTES as usize;
            self.np = u32::from_le_bytes([range[k], range[k + 1], range[k + 2], range[k + 3]]);
            let at = (STAT_BYTES + TALLY_BYTES) as usize;
            self.depth_outflow.copy_from_slice(bytemuck::cast_slice(&range[k + 32..at]));
            self.matter.sleep.last = crate::sleep::SettleReading::from_bytes(&range[at..at + crate::sleep::SUMMARY_BYTES as usize]);
            self.rb.observe(self.np, self.offered_at_stats);
        }
        self.staging.unmap();
    }
}

/// After the substeps: the bodies' close, the heat, the sleep, the crossing and the leavers.
fn after_substeps(m: &mut GpuMatter, cross: &super::cross::Cross, leave: &[Op], pass: &mut wgpu::ComputePass<'_>, dt_s: f32) {
    if m.has_bodies {
        m.gpu.encode(pass, &[m.bodies.close]);
    }
    m.heat.encode(&m.gpu, pass, dt_s);
    m.pore.encode(&m.gpu, pass, dt_s);
    // Before the crossing and the leavers, so it sees the particles of P.np only: a departure is missing from
    // its region's count next tick, which wakes it.
    m.sleep.encode(&m.gpu, pass);
    cross.encode(&m.gpu, pass);
    m.gpu.encode(pass, leave);
}
