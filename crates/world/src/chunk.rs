//! A fixed-size square of world pixels, struct-of-arrays.

use crate::Pixel;
use jp_base::hash::StateHasher;
use jp_materials::MaterialId;

pub const CHUNK_SIZE: i32 = 64;
const AREA: usize = (CHUNK_SIZE * CHUNK_SIZE) as usize;

pub const FLAG_ANCHORED: u8 = 1;
/// Loose matter at rest, frozen out of the matter solver until motion comes near (ADR 0019).
pub const FLAG_SETTLED: u8 = 2;
/// Fixed ground held only through what joins it to a root, fixed ground without this flag (pixel-game-4#224): cut
/// off from every root, it falls.
pub const FLAG_HELD: u8 = 4;
/// Fixed ground a layout laid (pixel-game-4#224), drawn with its edges and anchors shown (`jp_scene::look`).
pub const FLAG_LAID: u8 = 8;
/// Painted vessel wall. The view can carry a pool across a hollow shell.
pub const FLAG_VESSEL: u8 = 16;

/// Chunk coordinates; ordered by row then column so iteration is stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ChunkKey {
    pub y: i32,
    pub x: i32,
}

pub(crate) fn locate(x: i32, y: i32) -> (ChunkKey, usize) {
    let key = ChunkKey { x: x.div_euclid(CHUNK_SIZE), y: y.div_euclid(CHUNK_SIZE) };
    let i = (y.rem_euclid(CHUNK_SIZE) * CHUNK_SIZE + x.rem_euclid(CHUNK_SIZE)) as usize;
    (key, i)
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
    pub enthalpy_j_kg: Vec<f32>,
    pub moisture: Vec<f32>,
    pub flags: Vec<u8>,
    /// Non-empty pixels.
    pub count: u32,
    /// The world's revision at this chunk's last write, so a solver that builds from pixels rebuilds only the chunks
    /// that changed. Bookkeeping, not state: it is not hashed.
    pub revision: u64,
}

impl Default for Chunk {
    fn default() -> Self {
        Self {
            material: vec![0; AREA],
            seed: vec![0; AREA],
            enthalpy_j_kg: vec![0.0; AREA],
            moisture: vec![0.0; AREA],
            flags: vec![0; AREA],
            count: 0,
            revision: 0,
        }
    }
}

impl Chunk {
    pub(crate) fn get(&self, i: usize) -> Pixel {
        Pixel {
            material: MaterialId(self.material[i]),
            seed: self.seed[i],
            enthalpy_j_kg: self.enthalpy_j_kg[i],
            moisture: self.moisture[i],
            flags: self.flags[i],
        }
    }

    pub(crate) fn set(&mut self, i: usize, p: Pixel) {
        let was = self.material[i] != 0;
        let is = p.material != MaterialId::EMPTY;
        self.count = self.count + u32::from(is) - u32::from(was);
        self.material[i] = p.material.0;
        self.seed[i] = p.seed;
        self.enthalpy_j_kg[i] = p.enthalpy_j_kg;
        self.moisture[i] = p.moisture;
        self.flags[i] = p.flags;
    }

    pub(crate) fn hash(&self, h: &mut StateHasher) {
        h.u16s(&self.material);
        h.u8s(&self.seed);
        h.f32s(&self.enthalpy_j_kg);
        h.f32s(&self.moisture);
        h.u8s(&self.flags);
    }
}
