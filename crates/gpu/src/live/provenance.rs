//! Provenance (ADR 0059): beside each pixel of the picture, what the look drew there, so an image measure is defined
//! on what made a pixel rather than guessed from its colour. The 3D look writes a word a frame pixel while it is asked
//! to (`prov.wgsl`, from `relief.wgsl`'s module); the cards and the plain view are decided as the draw decides them.
//! Read back at the screen's size, in `capture`'s order, by a draw of its own (`provdraw.wgsl`); nothing of it runs
//! in a frame the viewer shows, and with it off the look only checks the flag.

use super::Live;
use super::picture::{draw_to, fitted};

/// What drew a pixel. The values are `prov.wgsl`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Nothing wrote the pixel: a defect in the look's coverage.
    None,
    /// Above the horizon.
    Sky,
    /// The background: a hole under a nearer surface, or outside the frame.
    Background,
    /// The front's matter as its picture draws it: grains, solids, the box's terrain and bodies.
    Front,
    /// The front's liquid as its picture draws it: its surface rows, or all of it where it is not seen through.
    FrontWater,
    /// Ground at depth: a surface behind the glass, between or at the flats.
    Ground,
    /// A heap at depth: a cone round what a flat holds over its ground's shape.
    Heap,
    /// A liquid's surface at depth.
    Sea,
    /// The ground under the water, seen through the front's liquid.
    Seabed,
    /// Drops: the front's own, or a back flat's in the cloud where they make most of the colour.
    Spray,
    /// The front's water at the glass: its lightened top row and the darkened band under it.
    Meniscus,
    /// A back flat's picture as a card: the cards look, or what a back flat shows over its surface in the 3D look.
    Card,
    /// The front's liquid seen through to the back of the tank, no bed in the way.
    Through,
    /// A hole in the front's matter below its ground: the matter under it in shade.
    Crack,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::None,
        Kind::Sky,
        Kind::Background,
        Kind::Front,
        Kind::FrontWater,
        Kind::Ground,
        Kind::Heap,
        Kind::Sea,
        Kind::Seabed,
        Kind::Spray,
        Kind::Meniscus,
        Kind::Card,
        Kind::Through,
        Kind::Crack,
        Kind::Other,
    ];

    fn of(v: u32) -> Kind {
        Kind::ALL.get(v as usize).copied().unwrap_or(Kind::Other)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::None => "none",
            Kind::Sky => "sky",
            Kind::Background => "background",
            Kind::Front => "front",
            Kind::FrontWater => "front water",
            Kind::Ground => "ground",
            Kind::Heap => "heap",
            Kind::Sea => "sea",
            Kind::Seabed => "seabed",
            Kind::Spray => "spray",
            Kind::Meniscus => "meniscus",
            Kind::Card => "card",
            Kind::Through => "through",
            Kind::Crack => "crack",
            Kind::Other => "other",
        }
    }
}

/// One pixel's provenance: its kind, its depth in flats (the front flat 0, the glass -0.5; `None` beyond the last flat,
/// the sky and the background), the flat its colour came from and that flat's column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prov {
    pub kind: Kind,
    pub depth: Option<f32>,
    pub flat: u32,
    pub col: u32,
}

/// The glass's depth, half a flat before the front, and steps a flat: `prov.wgsl`'s PROV_ZERO and PROV_STEPS.
const ZERO: f32 = 0.5;
const STEPS: f32 = 50.0;
const FAR: u32 = 255;

impl Prov {
    /// A word as `prov.wgsl` packs it.
    pub fn decode(w: u32) -> Prov {
        let q = (w >> 4) & 255;
        let depth = (q != FAR).then(|| q as f32 / STEPS - ZERO);
        Prov { kind: Kind::of(w & 15), depth, flat: (w >> 12) & 7, col: w >> 15 }
    }
}

/// The provenance draw: `draw.wgsl`'s fit into a word a pixel.
pub(super) fn pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let src = format!("{}{}{}", include_str!("../shaders/ctl.wgsl"), include_str!("../shaders/prov.wgsl"), include_str!("../shaders/provdraw.wgsl"));
    fitted(device, wgpu::TextureFormat::R32Uint, "provenance", &src, 5)
}

impl Live {
    /// Whether the 3D look writes its provenance from now on. Off by default: the viewer never asks.
    pub fn set_provenance(&mut self, on: bool) {
        self.ctl.prov = u32::from(on);
        self.matter.gpu.queue.write_buffer(&self.ctl_buf, 0, bytemuck::bytes_of(&self.ctl));
    }

    /// The picture's provenance as it stands, drawn again as `capture` draws it: (width, height, a word a pixel in rows
    /// from the top), each word for `Prov::decode`. Waits for the GPU. An error while provenance is off.
    pub fn provenance(&self) -> Result<(u32, u32, Vec<u32>), String> {
        if self.ctl.prov == 0 {
            return Err("provenance is off: set_provenance(true) first".into());
        }
        let (w, h) = (self.config.width, self.config.height);
        let g = &self.matter.gpu;
        let tex = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("provenance"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (4 * w).div_ceil(256) * 256;
        let buf = g.storage("provenance", u64::from(row * h));
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("provenance") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("view"), timestamp_writes: None });
            g.encode(&mut pass, self.view_kernels());
        }
        draw_to(&self.prov_draw, &self.prov_bind, &mut enc, &tex);
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        g.queue.submit([enc.finish()]);
        let raw = g.read(&buf, u64::from(row * h))?;
        let mut out = Vec::with_capacity((w * h) as usize);
        for y in 0..h as usize {
            out.extend(raw[y * row as usize..][..4 * w as usize].as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        }
        Ok((w, h, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_what_prov_wgsl_packs() {
        // prov_word(P_HEAP, 1.3, 2, 517): kind 6, round((1.3 + 0.5) * 50) = 90, flat 2, column 517.
        let w = 6 | 90 << 4 | 2 << 12 | 517 << 15;
        let p = Prov::decode(w);
        assert_eq!((p.kind, p.flat, p.col), (Kind::Heap, 2, 517));
        assert!((p.depth.unwrap() - 1.3).abs() < 1e-6);
        let sky = Prov::decode(1 | 255 << 4);
        assert_eq!((sky.kind, sky.depth), (Kind::Sky, None));
        assert_eq!(Prov::decode(15).kind, Kind::Other);
        assert!(Kind::ALL.iter().enumerate().all(|(i, k)| Kind::of(i as u32) == *k));
    }
}
