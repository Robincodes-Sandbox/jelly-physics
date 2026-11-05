//! The snapshot: a read-only copy of what the renderer and the harness may see, published once per tick.

use crate::Sim;
use jp_world::{CHUNK_SIZE, ChunkKey};

#[derive(Clone, Debug, Default)]
pub struct SnapChunk {
    pub key: ChunkKey,
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
}

/// A body as drawn: its mask, and the frame's origin in pixels and rotation.
#[derive(Clone, Debug, Default)]
pub struct SnapBody {
    pub x_px: f32,
    pub y_px: f32,
    pub cos: f32,
    pub sin: f32,
    pub w: i32,
    pub h: i32,
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub tick: u64,
    pub seconds: f64,
    pub pixel_size_m: f32,
    pub chunk_size: i32,
    pub chunks: Vec<SnapChunk>,
    /// Particle positions in pixels.
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub vx_m_s: Vec<f32>,
    pub vy_m_s: Vec<f32>,
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
    /// Water content theta held in each grain's pores (pixel-game-4#160), 0 for dry or not a pore grain.
    pub moisture: Vec<f32>,
    pub bodies: Vec<SnapBody>,
}

impl Snapshot {
    pub(crate) fn of(sim: &Sim) -> Snapshot {
        let s = sim.settings.pixel_size_m;
        let p = &sim.world.particles;
        Snapshot {
            tick: sim.tick,
            seconds: sim.seconds(),
            pixel_size_m: s,
            chunk_size: CHUNK_SIZE,
            chunks: sim.world.chunks().map(|(k, c)| SnapChunk { key: *k, material: c.material.clone(), seed: c.seed.clone() }).collect(),
            px: p.x_m.iter().map(|x| x / s).collect(),
            py: p.y_m.iter().map(|y| y / s).collect(),
            vx_m_s: p.vx_m_s.clone(),
            vy_m_s: p.vy_m_s.clone(),
            material: p.material.clone(),
            seed: p.seed.clone(),
            moisture: p.moisture.clone(),
            bodies: sim
                .bodies
                .iter()
                .map(|(b, q)| SnapBody {
                    x_px: q.x_m / s,
                    y_px: q.y_m / s,
                    cos: q.cos,
                    sin: q.sin,
                    w: b.mask.w,
                    h: b.mask.h,
                    material: b.mask.material.clone(),
                    seed: b.mask.seed.clone(),
                })
                .collect(),
        }
    }

    pub fn material_at(&self, x: i32, y: i32) -> u16 {
        let key = ChunkKey { x: x.div_euclid(self.chunk_size), y: y.div_euclid(self.chunk_size) };
        let i = (y.rem_euclid(self.chunk_size) * self.chunk_size + x.rem_euclid(self.chunk_size)) as usize;
        self.chunks.iter().find(|c| c.key == key).map(|c| c.material[i]).unwrap_or(0)
    }
}
