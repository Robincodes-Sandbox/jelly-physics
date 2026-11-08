//! The picture's high dynamic range (pixel-game-4#195): light past white kept beside the picture as emission
//! (`emit.wgsl`), a meter that adapts the exposure to it (`hdr.wgsl`), and the draw's tonemap (`draw.wgsl` `fs`).
//! The picture itself, `img`, is untouched, so with HDR off the screen is the CPU renderer's picture.

use super::Live;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Bytes of `Expo` in hdr.wgsl.
pub(super) const EXPO_BYTES: u64 = 32;

/// The curve the picture is tonemapped by, as `ctl.hdr`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Tonemap {
    /// No HDR: the picture as its bytes are.
    #[default]
    Off = 0,
    /// ACES fitted (Narkowicz 2015).
    Aces = 1,
    /// AgX (Sobotka), Wrensch's fit.
    Agx = 2,
}

impl Tonemap {
    /// 1 ACES, 2 AgX, anything else off.
    pub fn from_u32(v: u32) -> Tonemap {
        match v {
            1 => Tonemap::Aces,
            2 => Tonemap::Agx,
            _ => Tonemap::Off,
        }
    }
}

/// The meter's state as the GPU left it (`Expo` in hdr.wgsl).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exposure {
    /// The adapted level, log2 luminance.
    pub lum: f32,
    /// The exposure as a factor and in stops.
    pub mul: f32,
    pub ev: f32,
    /// The last meter's own level, log2 luminance, before adaptation.
    pub level: f32,
    /// The brightest emission sampled, and the mean over the samples, luminance in the picture's units.
    pub emit_max: f32,
    pub emit_mean: f32,
}

impl Exposure {
    fn from_bytes(b: &[u8]) -> Exposure {
        let f = |k: usize| b.get(4 * k..4 * k + 4).and_then(|w| w.try_into().ok()).map_or(0.0, f32::from_le_bytes);
        Exposure { lum: f(0), mul: f(1), ev: f(2), level: f(5), emit_max: f(6), emit_mean: f(7) }
    }
}

/// The exposure buffer, the time owed to its adaptation and the last exposure read back without waiting.
pub(super) struct Hdr {
    pub expo: wgpu::Buffer,
    staging: wgpu::Buffer,
    /// Seconds ticked since the last meter, as f32 bits: added by `tick`, taken by the meter.
    owed: AtomicU32,
    ready: Arc<AtomicBool>,
    in_flight: bool,
    last: Exposure,
}

impl Hdr {
    pub fn new(g: &crate::kernels::Gpu) -> Hdr {
        let staging = g.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure readback"),
            size: EXPO_BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Hdr {
            expo: g.storage("hdr exposure", EXPO_BYTES),
            staging,
            owed: AtomicU32::new(0),
            ready: Arc::new(AtomicBool::new(false)),
            in_flight: false,
            last: Exposure::default(),
        }
    }

    /// Time for the adaptation, from a tick of `dt_s`.
    pub fn owe(&self, dt_s: f32) {
        if dt_s.is_finite() && dt_s > 0.0 {
            let t = f32::from_bits(self.owed.load(Ordering::Relaxed)) + dt_s;
            self.owed.store(t.min(10.0).to_bits(), Ordering::Relaxed);
        }
    }

    /// Hands the time owed to the meter about to run.
    fn pay(&self, q: &wgpu::Queue) {
        let t = f32::from_bits(self.owed.swap(0, Ordering::Relaxed));
        q.write_buffer(&self.expo, 12, bytemuck::bytes_of(&t));
    }
}

impl Live {
    /// The tonemap the picture is drawn with; `Tonemap::Off`, the default, draws the CPU renderer's picture. Turned
    /// on, the exposure snaps to the scene at the next picture rather than adapting from the last time it was on.
    pub fn set_tonemap(&mut self, t: Tonemap) {
        if self.ctl.hdr == 0 && t != Tonemap::Off {
            self.matter.gpu.queue.write_buffer(&self.hdr.expo, 16, bytemuck::bytes_of(&0u32));
        }
        self.ctl.hdr = t as u32;
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// The tonemap in use.
    pub fn tonemap(&self) -> Tonemap {
        Tonemap::from_u32(self.ctl.hdr)
    }

    /// The picture's kernels, then the meter while HDR is on, into `pass`; the meter is handed the time since the
    /// last.
    pub(super) fn encode_view(&self, pass: &mut wgpu::ComputePass<'_>) {
        let g = &self.matter.gpu;
        g.encode(pass, self.view_kernels());
        if self.ctl.hdr != 0 {
            self.hdr.pay(&g.queue);
            g.encode(pass, &self.hdr_ops);
        }
    }

    /// After a picture is submitted: starts the exposure's readback unless one is under way.
    pub(super) fn after_present(&mut self) {
        if self.ctl.hdr == 0 || self.hdr.in_flight {
            return;
        }
        let g = &self.matter.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("exposure") });
        enc.copy_buffer_to_buffer(&self.hdr.expo, 0, &self.hdr.staging, 0, EXPO_BYTES);
        g.queue.submit([enc.finish()]);
        self.hdr.in_flight = true;
        let ready = self.hdr.ready.clone();
        self.hdr.staging.slice(..).map_async(wgpu::MapMode::Read, move |r| ready.store(r.is_ok(), Ordering::Release));
    }

    /// The exposure as of a frame or two ago, without waiting: for a page to match its backdrop to the picture.
    pub fn exposure(&mut self) -> Exposure {
        let _ = self.matter.gpu.device.poll(wgpu::PollType::Poll);
        if self.hdr.in_flight && self.hdr.ready.swap(false, Ordering::Acquire) {
            if let Ok(range) = self.hdr.staging.slice(..).get_mapped_range() {
                self.hdr.last = Exposure::from_bytes(&range);
            }
            self.hdr.staging.unmap();
            self.hdr.in_flight = false;
        }
        self.hdr.last
    }

    /// Runs the picture's kernels and the meter now and waits for the exposure: for checks, not every frame.
    pub fn meter(&self) -> Result<Exposure, String> {
        let g = &self.matter.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("meter") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            self.encode_view(&mut pass);
        }
        g.queue.submit([enc.finish()]);
        Ok(Exposure::from_bytes(&g.read(&self.hdr.expo, EXPO_BYTES)?))
    }

    /// The emission beside the picture as the last picture left it, linear RGB a pixel, rows from the bottom as the
    /// picture's: for checks. Zero while HDR is off.
    pub fn emission(&self) -> Result<Vec<[f32; 3]>, String> {
        let (w, h) = (self.ctl.vw, self.ctl.vh);
        let n = w * h;
        let at = n.max(6 * h.div_ceil(32) * w) + n;
        let raw = self.matter.gpu.read(&self.view_dens, 4 * u64::from(at + n))?;
        Ok(raw[4 * at as usize..].as_chunks::<4>().0.iter().map(|b| unpack9e5(u32::from_le_bytes(*b))).collect())
    }
}

/// emit.wgsl's `unpack9e5`.
pub fn unpack9e5(w: u32) -> [f32; 3] {
    let s = 2f32.powi((w >> 27) as i32 - 24);
    [(w & 511) as f32 * s, ((w >> 9) & 511) as f32 * s, ((w >> 18) & 511) as f32 * s]
}

#[cfg(test)]
mod tests {
    use super::unpack9e5;

    #[test]
    fn unpacks_the_shared_exponent() {
        // Exponent 15 is 2^0: mantissa 256 is 256 / 512 = 0.5.
        assert_eq!(unpack9e5(256 | (15 << 27)), [0.5, 0.0, 0.0]);
        assert_eq!(unpack9e5(511 << 18 | (31 << 27)), [0.0, 0.0, 65408.0]);
        assert_eq!(unpack9e5(0), [0.0, 0.0, 0.0]);
    }
}
