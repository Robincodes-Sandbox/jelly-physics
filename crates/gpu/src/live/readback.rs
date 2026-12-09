//! The particles read back off the GPU: at once natively, for the measures, or without waiting, for a page that
//! draws them with the CPU's renderer beside the CPU path.

use super::Live;
use crate::{PART_BYTES, Part};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const TALLY_BYTES: u64 = 16;

/// A copy on its way back: the tally and the particles below a bound on the count, labelled by the caller.
pub(super) struct Readback {
    /// Sized for the whole capacity on the first copy.
    buf: Option<wgpu::Buffer>,
    ready: Arc<AtomicBool>,
    in_flight: bool,
    label: u64,
    copied: u32,
    /// Whether the copy carries each particle's heat state after the particles (`request_pore`).
    states: bool,
    /// No more particles than this are live: the last count read back plus every offer since that copy was made.
    pub(super) bound: u32,
    pub(super) offered: u64,
    offered_at_copy: u64,
    /// Frames asked for the copy since it was made.
    pub(super) waited: u32,
}

impl Readback {
    pub(super) fn new(np: u32) -> Readback {
        Readback {
            buf: None,
            ready: Arc::new(AtomicBool::new(false)),
            in_flight: false,
            label: 0,
            copied: 0,
            states: false,
            bound: np,
            offered: 0,
            offered_at_copy: 0,
            waited: 0,
        }
    }
}

impl Live {
    /// Copies the particles as they will stand once the work submitted so far has run, labelled `label`, unless an
    /// earlier copy is still on its way. Returns whether a copy was made.
    pub fn request_particles(&mut self, label: u64) -> bool {
        self.request_copy(label, false)
    }

    /// As `request_particles`, with each particle's heat state, whose `w` names the liquid a grain holds and its units
    /// (pixel-game-4#193), for `take_saturations`.
    pub fn request_pore(&mut self, label: u64) -> bool {
        self.request_copy(label, true)
    }

    fn request_copy(&mut self, label: u64, states: bool) -> bool {
        let rb = &mut self.rb;
        if rb.in_flight {
            return false;
        }
        let g = &self.matter.gpu;
        let n = rb.bound.min(self.matter.capacity);
        let cap = u64::from(self.matter.capacity);
        let size = TALLY_BYTES + (PART_BYTES + crate::heat::STATE_BYTES) * cap;
        let buf = rb.buf.get_or_insert_with(|| {
            g.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("particles readback"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
        enc.copy_buffer_to_buffer(&self.tally, 0, buf, 0, TALLY_BYTES);
        if n > 0 {
            enc.copy_buffer_to_buffer(&self.matter.parts, 0, buf, TALLY_BYTES, PART_BYTES * u64::from(n));
            if states {
                let at = TALLY_BYTES + PART_BYTES * cap;
                enc.copy_buffer_to_buffer(&self.matter.heat.state, 0, buf, at, crate::heat::STATE_BYTES * u64::from(n));
            }
        }
        g.queue.submit([enc.finish()]);
        let ready = rb.ready.clone();
        let end = if states {
            TALLY_BYTES + PART_BYTES * cap + crate::heat::STATE_BYTES * u64::from(n)
        } else {
            TALLY_BYTES + PART_BYTES * u64::from(n)
        };
        buf.slice(..end).map_async(wgpu::MapMode::Read, move |r| ready.store(r.is_ok(), Ordering::Release));
        (rb.in_flight, rb.label, rb.copied, rb.offered_at_copy, rb.waited, rb.states) = (true, label, n, rb.offered, 0, states);
        true
    }

    /// The copy once it has landed: its label, each particle's (x, y, vx, vy) in SI, and each one's material and
    /// colour seed.
    #[allow(clippy::type_complexity, reason = "the copy's label, states and tags, unpacked at each caller")]
    pub fn take_particles(&mut self) -> Option<(u64, Vec<[f32; 4]>, Vec<(u16, u8)>)> {
        self.take_particles_asleep().map(|(l, p, m, _)| (l, p, m))
    }

    /// As `take_particles`, with each particle's sleep bit (sleep.wgsl's ASLEEP), for the page's motion read-out.
    #[allow(clippy::type_complexity, reason = "the copy's label, states, tags and sleep bits, unpacked at each caller")]
    pub fn take_particles_asleep(&mut self) -> Option<(u64, Vec<[f32; 4]>, Vec<(u16, u8)>, Vec<bool>)> {
        let (label, parts, _) = self.take_parts()?;
        let at = parts.iter().map(|p| [p.x[0], p.x[1], p.v[0], p.v[1]]).collect::<Vec<_>>();
        let materials = parts.iter().map(|p| (p.m as u16, (p.m >> 16) as u8)).collect::<Vec<_>>();
        Some((label, at, materials, parts.iter().map(|p| p.m & 0x8000_0000 != 0).collect()))
    }

    /// As `take_particles`, plus each particle's `(enthalpy_h, wet_w)` when the copy was requested via `request_pore`.
    #[allow(clippy::type_complexity, reason = "label, positions/velocities, material tags, and optional heat states")]
    pub fn take_particles_with_state(&mut self) -> Option<(u64, Vec<[f32; 4]>, Vec<(u16, u8)>, Option<Vec<(f32, u32)>>)> {
        let (label, parts, states) = self.take_parts()?;
        let at = parts.iter().map(|p| [p.x[0], p.x[1], p.v[0], p.v[1]]).collect::<Vec<_>>();
        let materials = parts.iter().map(|p| (p.m as u16, (p.m >> 16) as u8)).collect::<Vec<_>>();
        let st = states.map(|v| v.into_iter().map(|s| (s.h, s.w)).collect());
        Some((label, at, materials, st))
    }

    /// Raw GPU particle and heat-state bytes from a completed `request_pore` readback, for bit-exact setup snapshots.
    pub fn take_snapshot_raw(&mut self) -> Option<(u64, Vec<u8>, Vec<u8>, u32)> {
        let (label, parts, states) = self.take_parts()?;
        let states = states?;
        let n = parts.len().min(states.len());
        let pbytes = bytemuck::cast_slice(&parts[..n]).to_vec();
        let sbytes = bytemuck::cast_slice(&states[..n]).to_vec();
        Some((label, pbytes, sbytes, n as u32))
    }

    /// True while a GPU particle readback is currently mapped or in flight.
    pub fn readback_in_flight(&self) -> bool {
        self.rb.in_flight
    }

    /// The copy `request_pore` made, for the page's wetness read-out (pixel-game-4#153, #193): each pore grain's
    /// position in pixels, its saturation S and the material id of the liquid it holds (0 dry), read from its heat
    /// state's slot byte and units; and each particle of the reference pore fluid's position in pixels. None for a copy
    /// made without the states.
    #[allow(clippy::type_complexity, reason = "the copy's label, grains and fluid, unpacked at the one caller")]
    pub fn take_saturations(&mut self) -> Option<(u64, Vec<[f32; 4]>, Vec<[f32; 2]>)> {
        let (label, parts, states) = self.take_parts()?;
        let states = states?;
        let s = self.matter.p.s;
        let pore = &self.matter.pore;
        let grains =
            parts.iter().zip(&states).filter_map(|(p, st)| pore.held(p.m as u16, st.w).map(|(v, f)| [p.x[0] / s, p.x[1] / s, v, f32::from(f)])).collect();
        let fluid = parts.iter().filter(|p| pore.fluid != 0 && p.m as u16 == pore.fluid).map(|p| [p.x[0] / s, p.x[1] / s]).collect();
        Some((label, grains, fluid))
    }

    #[allow(clippy::type_complexity, reason = "label, particles and, when asked for, their states")]
    fn take_parts(&mut self) -> Option<(u64, Vec<Part>, Option<Vec<crate::heat::State>>)> {
        let _ = self.matter.gpu.device.poll(wgpu::PollType::Poll);
        let cap = u64::from(self.matter.capacity);
        let rb = &mut self.rb;
        let buf = rb.buf.as_ref().filter(|_| rb.in_flight)?;
        if !rb.ready.swap(false, Ordering::Acquire) {
            rb.waited += 1;
            return None;
        }
        let end = if rb.states {
            TALLY_BYTES + PART_BYTES * cap + crate::heat::STATE_BYTES * u64::from(rb.copied)
        } else {
            TALLY_BYTES + PART_BYTES * u64::from(rb.copied)
        };
        let out = buf.slice(..end).get_mapped_range().ok().map(|range| {
            let np = u32::from_le_bytes([range[0], range[1], range[2], range[3]]).min(rb.copied) as usize;
            let parts: &[Part] = bytemuck::cast_slice(&range[TALLY_BYTES as usize..TALLY_BYTES as usize + np * PART_BYTES as usize]);
            let states = rb.states.then(|| {
                let at = (TALLY_BYTES + PART_BYTES * cap) as usize;
                bytemuck::pod_collect_to_vec::<u8, crate::heat::State>(&range[at..at + np * crate::heat::STATE_BYTES as usize])
            });
            (parts.to_vec(), states)
        });
        buf.unmap();
        rb.in_flight = false;
        let (parts, states) = out?;
        rb.bound = (parts.len() as u64 + rb.offered - rb.offered_at_copy).min(u64::from(u32::MAX)) as u32;
        Some((rb.label, parts, states))
    }

    /// The pore fluids by slot (pixel-game-4#193 M1): index + 1 is the byte a grain holding that liquid carries in the
    /// top of its `State.w` (`read_heat`'s second word), the value its material id.
    pub fn pore_fluids(&self) -> &[u16] {
        &self.matter.pore.fluids
    }

    /// Frames a copy has been waited on, for a caller that holds back its ticks when the GPU falls behind.
    pub fn readback_waited(&self) -> u32 {
        if self.rb.in_flight { self.rb.waited } else { 0 }
    }

    /// Waits until the GPU has finished all that was submitted, for timing a tick from the CPU's side.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(&self) -> Result<(), String> {
        self.matter.gpu.device.poll(wgpu::PollType::wait_indefinitely()).map(|_| ()).map_err(|e| format!("{e}"))
    }

    /// The live particles' positions and velocities as they stand, waiting for the GPU: (x, y, vx, vy) in SI.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_particles(&self) -> Result<Vec<[f32; 4]>, String> {
        Ok(self.read_particles_of()?.into_iter().map(|(q, _)| q).collect())
    }

    /// As `read_particles`, with each particle's material id.
    pub fn read_particles_of(&self) -> Result<Vec<([f32; 4], u16)>, String> {
        let g = &self.matter.gpu;
        let np: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.tally, 16)?);
        let n = np.first().copied().unwrap_or(0);
        if n == 0 {
            return Ok(vec![]);
        }
        let parts: Vec<Part> = bytemuck::pod_collect_to_vec(&g.read(&self.matter.parts, PART_BYTES * u64::from(n))?);
        Ok(parts.iter().map(|p| ([p.x[0], p.x[1], p.v[0], p.v[1]], (p.m & 0xffff) as u16)).collect())
    }

    /// Per particle in `read_particles_of`'s order, its heat state (ADR 0043): enthalpy J/kg from 20 C and the mass
    /// units it has boiled away (ADR 0052).
    pub fn read_heat(&self) -> Result<Vec<(f32, u32)>, String> {
        let g = &self.matter.gpu;
        let np: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.tally, 16)?);
        let n = np.first().copied().unwrap_or(0);
        if n == 0 {
            return Ok(vec![]);
        }
        let st: Vec<crate::heat::State> = bytemuck::pod_collect_to_vec(&g.read(&self.matter.heat.state, crate::heat::STATE_BYTES * u64::from(n))?);
        Ok(st.iter().map(|s| (s.h, s.w)).collect())
    }

    /// Per particle in `read_particles_of`'s order, the bean it belongs to (ADR 0086): its slot plus one, 0 for none.
    pub fn read_beans(&self) -> Result<Vec<u32>, String> {
        let g = &self.matter.gpu;
        let np: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.tally, 16)?);
        let n = np.first().copied().unwrap_or(0);
        if n == 0 {
            return Ok(vec![]);
        }
        let parts: Vec<Part> = bytemuck::pod_collect_to_vec(&g.read(&self.matter.parts, PART_BYTES * u64::from(n))?);
        Ok(parts.iter().map(|p| p.b).collect())
    }

    /// Per particle in `read_particles_of`'s order, whether it is asleep (sleep.wgsl's ASLEEP bit, ADR 0050 stage B).
    pub fn read_asleep(&self) -> Result<Vec<bool>, String> {
        let g = &self.matter.gpu;
        let np: Vec<u32> = bytemuck::pod_collect_to_vec(&g.read(&self.tally, 16)?);
        let n = np.first().copied().unwrap_or(0);
        if n == 0 {
            return Ok(vec![]);
        }
        let parts: Vec<Part> = bytemuck::pod_collect_to_vec(&g.read(&self.matter.parts, PART_BYTES * u64::from(n))?);
        Ok(parts.iter().map(|p| p.m & 0x8000_0000 != 0).collect())
    }
}
