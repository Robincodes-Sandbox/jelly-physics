//! Particles the page throws into the world, held a tick and placed where there is room.

use crate::impact::{Impacts, clamp_speed};
use crate::{Kind, Matter, cell};
use std::collections::HashSet;

/// Furthest above its landing a sprayed particle looks for a free pixel, px.
const PLACE_CLIMB_PX: i32 = 24;
/// Most sprayed particles joining the solver in one tick; the rest wait, so a burst cannot pack a pile faster than
/// the pressure solve makes room.
const PLACE_PER_TICK: usize = 16;

impl Impacts {
    /// A particle of `material` thrown from world pixel (x, y) at `v` m/s, bounded, joining with the next tick's place.
    pub fn spray(&mut self, material: u16, (x, y): (f32, f32), v: [f32; 2]) {
        let [vx, vy] = clamp_speed(v);
        self.held.push(([x, y, vx, vy], material));
    }

    /// Hands the particles held since the last tick to the solver. Each takes the nearest free pixel at or above where
    /// it was thrown: they are thrown blind to one another, and dozens placed in one pixel make a pressure the solve
    /// answers with hundreds of m/s.
    pub fn place_held(&mut self, m: &mut impl Matter) {
        let mut claimed = HashSet::new();
        let n = self.held.len().min(PLACE_PER_TICK);
        let now: Vec<_> = self.held.drain(..n).collect();
        for ([x, y, vx, vy], material) in now {
            let (px, py) = (x.floor() as i32, y.floor() as i32);
            let free = (0..PLACE_CLIMB_PX).map(|up| py + up).find(|&yy| cell(m, px, yy).kind == Kind::Empty && !claimed.contains(&(px, yy)));
            let placed = free.is_some_and(|yy| {
                claimed.insert((px, yy));
                m.place(x, yy as f32 + (y - y.floor()), [vx, vy], material)
            });
            if !placed {
                self.refused += 1;
            }
        }
    }
}
