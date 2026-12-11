//! Reuse terrain and readback lookups across collision samples within the same fixed tick.

use super::{Surface, World, surface};

// Shared by at most eight actors. A cache collision replaces an entry; it never skips a sample.
const CELLS: usize = 4096;

#[derive(Clone, Copy)]
struct Sample {
    tick: u32,
    x: i32,
    y: i32,
    value: Option<Surface>,
}

const EMPTY: Sample = Sample { tick: 0, x: 0, y: 0, value: None };

pub(super) struct TerrainCache {
    tick: u32,
    cells: Box<[Sample]>,
}

impl TerrainCache {
    pub(super) fn new() -> Self {
        Self { tick: 0, cells: vec![EMPTY; CELLS].into_boxed_slice() }
    }

    pub(super) fn begin_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.tick == 0 {
            self.cells.fill(EMPTY);
            self.tick = 1;
        }
    }

    pub(super) fn at(&mut self, x: i32, y: i32, world: &World<'_>) -> Option<Surface> {
        let key = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
        let sample = &mut self.cells[key as usize & (CELLS - 1)];
        if sample.tick != self.tick || sample.x != x || sample.y != y {
            *sample = Sample { tick: self.tick, x, y, value: surface(world, x, y) };
        }
        sample.value
    }
}
