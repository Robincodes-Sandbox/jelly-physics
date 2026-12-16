//! The world store: sparse chunks of world pixels and the particle arrays (brief 4.3).
//!
//! Pixel coordinates are `i32`, y up. Particle positions are `f32` metres from the region origin, which for M0 is the
//! world origin; regions arrive with the large-world spike.

mod band;
mod chunk;
mod particles;
mod save;
pub mod zoom;

pub use band::Band;
pub use chunk::{CHUNK_SIZE, Chunk, ChunkKey, FLAG_ANCHORED, FLAG_HELD, FLAG_LAID, FLAG_SETTLED, FLAG_VESSEL};
pub use particles::{Particles, Spawn};

use jp_base::hash::StateHasher;
use jp_materials::MaterialId;
use std::collections::BTreeMap;

/// The state carried by one world pixel; moving a pixel moves all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pixel {
    pub material: MaterialId,
    pub seed: u8,
    pub enthalpy_j_kg: f32,
    pub moisture: f32,
    pub flags: u8,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    chunks: BTreeMap<ChunkKey, Chunk>,
    pub particles: Particles,
    /// Counts writes to world pixels, so a solver that builds from them knows when to rebuild. Bookkeeping, not
    /// state: it is not hashed.
    revision: u64,
}

impl World {
    pub fn pixel(&self, x: i32, y: i32) -> Pixel {
        let (key, i) = chunk::locate(x, y);
        self.chunks.get(&key).map(|c| c.get(i)).unwrap_or_default()
    }

    pub fn material_at(&self, x: i32, y: i32) -> MaterialId {
        let (key, i) = chunk::locate(x, y);
        self.chunks.get(&key).map(|c| MaterialId(c.material[i])).unwrap_or(MaterialId::EMPTY)
    }

    /// Writes a pixel; writing empty space into a chunk that becomes empty drops the chunk, so storage follows matter.
    pub fn set_pixel(&mut self, x: i32, y: i32, p: Pixel) {
        let (key, i) = chunk::locate(x, y);
        self.revision += 1;
        if p.material == MaterialId::EMPTY {
            if let Some(c) = self.chunks.get_mut(&key) {
                c.set(i, p);
                c.revision = self.revision;
                if c.count == 0 {
                    self.chunks.remove(&key);
                }
            }
            return;
        }
        let c = self.chunks.entry(key).or_default();
        c.set(i, p);
        c.revision = self.revision;
    }

    pub fn chunks(&self) -> impl Iterator<Item = (&ChunkKey, &Chunk)> {
        self.chunks.iter()
    }

    pub fn chunk(&self, key: ChunkKey) -> Option<&Chunk> {
        self.chunks.get(&key)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Every piece of state, in a fixed order.
    #[allow(clippy::should_implement_trait, reason = "feeds the project's StateHasher, not std::hash::Hasher; a std Hash impl would not fix the order")]
    pub fn hash(&self, h: &mut StateHasher) {
        for (k, c) in &self.chunks {
            h.u64(((k.x as u32 as u64) << 32) | k.y as u32 as u64);
            c.hash(h);
        }
        self.particles.hash(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_exist_only_where_there_is_matter() {
        let mut w = World::default();
        let rock = Pixel { material: MaterialId(1), seed: 7, ..Default::default() };
        w.set_pixel(-1, -1, rock);
        w.set_pixel(100_000, 5, rock);
        assert_eq!(w.chunk_count(), 2);
        assert_eq!(w.pixel(-1, -1).seed, 7);
        assert_eq!(w.material_at(-2, -1), MaterialId::EMPTY);
        w.set_pixel(-1, -1, Pixel::default());
        assert_eq!(w.chunk_count(), 1);
    }
}
