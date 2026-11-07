//! The substep timed on the GPU with timestamp queries, by phase and by kernel: what `jp bench --gpu` and `jp budget`
//! (ADR 0040) read.

use crate::GpuMatter;
use crate::kernels::Op;

/// Kernel passes timed in one submission, and times a phase pass left unstamped is timed again.
const TIMED_PASSES: usize = 64;
const PHASE_RETRIES: usize = 3;

impl GpuMatter {
    /// One substep at the last tick's size timed on the GPU, as `time` gives it: (name, ms, dispatches), phases
    /// first, then kernels. Runs the substep twice.
    pub fn profile(&mut self) -> Result<Vec<(String, f64, usize)>, String> {
        self.time(&self.plan())
    }

    /// The heat pass (ADR 0045, once a tick) timed as `time` gives it, under "heat"; empty while heat is off. Runs the
    /// pass twice, so the heat moves on by two ticks' worth: for budgets, not for judged runs.
    pub fn profile_heat(&self) -> Result<Vec<(String, f64, usize)>, String> {
        if !self.heat.on {
            return Ok(Vec::new());
        }
        self.time(&self.heat.plan())
    }

    /// The sleep's three kernels (ADR 0050 stage B, once a tick) timed under "sleep"; empty while it is off. Runs them
    /// twice, so regions may settle or wake a tick early: for budgets, not for judged runs.
    pub fn profile_sleep(&self) -> Result<Vec<(String, f64, usize)>, String> {
        if !self.sleep.on {
            return Ok(Vec::new());
        }
        self.time(&self.sleep.plan())
    }

    /// Regions asleep and cells held at rest; waits on the device.
    pub fn sleep_reading(&self) -> Result<crate::SleepReading, String> {
        self.sleep.read(&self.gpu)
    }

    /// Every sleep region's words (sleep.wgsl `RW` each: flags, run, pop, req, held, next, svx, svy, age, reqage, nage)
    /// and the regions across; waits on the device.
    pub fn sleep_regions(&self) -> Result<(Vec<u32>, u32), String> {
        self.sleep.read_regions(&self.gpu)
    }

    /// The phases `profile` names first, in order: the substep's own, then the extras now encoded.
    pub fn phase_names(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (name, _) in self.plan() {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// `plan` timed twice with GPU timestamps, which runs it twice: each phase as one pass, the phases' ms, then each
    /// op in its own pass, summed by kernel. (name, ms, dispatches), phases first, kernels after slowest first. A
    /// pass of one dispatch pays a barrier the phase pass shares, so the kernels sum to more than their phase. A pass
    /// left unstamped is retried as a phase, then an error; as a kernel it counts nothing. Empty without timestamp
    /// queries.
    pub(crate) fn time(&self, plan: &[(&'static str, &Op)]) -> Result<Vec<(String, f64, usize)>, String> {
        if !self.gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return Ok(vec![]);
        }
        let mut phases: Vec<(&'static str, Vec<&Op>)> = Vec::new();
        for (name, op) in plan {
            match phases.last_mut() {
                Some(p) if p.0 == *name => p.1.push(op),
                _ => phases.push((name, vec![op])),
            }
        }
        let passes: Vec<&[&Op]> = phases.iter().map(|p| p.1.as_slice()).collect();
        let mut stamped = self.stamps(&passes)?;
        for _ in 0..PHASE_RETRIES {
            if stamped.iter().all(Option::is_some) {
                break;
            }
            stamped = self.stamps(&passes)?;
        }
        let mut out: Vec<(String, f64, usize)> = Vec::new();
        for ((name, ops), ms) in phases.iter().zip(&stamped) {
            let ms = ms.ok_or(format!("the {name} phase went unstamped {} times", PHASE_RETRIES + 1))?;
            match out.iter_mut().find(|e| e.0 == *name) {
                Some(e) => (e.1, e.2) = (e.1 + ms, e.2 + ops.len()),
                None => out.push((name.to_string(), ms, ops.len())),
            }
        }
        let mut kernels: Vec<(String, f64, usize)> = Vec::new();
        for chunk in plan.chunks(TIMED_PASSES) {
            let passes: Vec<[&Op; 1]> = chunk.iter().map(|e| [e.1]).collect();
            let passes: Vec<&[&Op]> = passes.iter().map(|p| p.as_slice()).collect();
            for ((_, op), ms) in chunk.iter().zip(self.stamps(&passes)?) {
                let (name, ms) = (&self.gpu.pipe_names[op.pipe], ms.unwrap_or(0.0));
                match kernels.iter_mut().find(|e| &e.0 == name) {
                    Some(e) => (e.1, e.2) = (e.1 + ms, e.2 + 1),
                    None => kernels.push((name.clone(), ms, 1)),
                }
            }
        }
        kernels.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.extend(kernels);
        Ok(out)
    }

    /// Each pass's ops encoded in one compute pass between two stamps, all in one submission waited on: ms a pass,
    /// None where a stamp was not written. The stamps are resolved in a second submission once the first is done:
    /// resolved in the same one, Metal hands back the last few passes' unwritten.
    fn stamps(&self, passes: &[&[&Op]]) -> Result<Vec<Option<f64>>, String> {
        let n = passes.len() as u32;
        let set = self.gpu.device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("ops"), ty: wgpu::QueryType::Timestamp, count: 2 * n });
        let resolve = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("timestamps"),
            size: 16 * u64::from(n),
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("profile") });
        for (k, ops) in passes.iter().enumerate() {
            let k = k as u32;
            let tw = wgpu::ComputePassTimestampWrites { query_set: &set, beginning_of_pass_write_index: Some(2 * k), end_of_pass_write_index: Some(2 * k + 1) };
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: Some(tw) });
            for op in ops.iter() {
                self.gpu.encode(&mut pass, std::slice::from_ref(*op));
            }
        }
        self.gpu.queue.submit([enc.finish()]);
        self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("{e}"))?;
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stamps") });
        enc.resolve_query_set(&set, 0..2 * n, &resolve, 0);
        self.gpu.queue.submit([enc.finish()]);
        let ts: Vec<u64> = bytemuck::pod_collect_to_vec(&self.gpu.read(&resolve, 16 * u64::from(n))?);
        let period_ms = f64::from(self.gpu.queue.get_timestamp_period()) * 1e-6;
        Ok((0..passes.len()).map(|k| (ts[2 * k] != 0 && ts[2 * k + 1] != 0).then(|| ts[2 * k + 1].wrapping_sub(ts[2 * k]) as f64 * period_ms)).collect())
    }

    /// One substep's ops in the order `encode_substep` records them, each with its phase.
    fn plan(&self) -> Vec<(&'static str, &Op)> {
        let phase = |k: usize| self.phases.iter().find(|p| k < p.1).map_or("gather", |p| p.0);
        let mut out: Vec<(&'static str, &Op)> = Vec::new();
        let mut from = 0;
        for (at, ops, name) in self.extras() {
            out.extend((from..at).map(|k| (phase(k), &self.substep_ops[k])));
            out.extend(ops.iter().map(|op| (name, op)));
            from = at;
        }
        out.extend((from..self.substep_ops.len()).map(|k| (phase(k), &self.substep_ops[k])));
        out
    }
}
