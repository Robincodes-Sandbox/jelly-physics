//! A blast's crater growing (pixel-game-4#89): an invisible solid swelling from the charge over a few ticks, out to
//! the reach its rays found ([`crate::blast::rays`]), breaking the ground it grows into and shoving what it takes
//! outward. Never in one tick (#52); never faster than the solver's calm, so a blast does not cost the whole world
//! more substeps. Mass is exact: every broken pixel is placed back as its debris, every loose pixel kicked, none made
//! or lost.

use std::collections::HashSet;

use crate::blast::{RAYS, inside, resistance};
use crate::{Kind, Matter, cell};

/// The fastest a heave moves what it takes, m/s, where the solver sets no calm speed (a game choice: about the speed
/// the solver's calm comes to at the finest pixel, so a world without one sees much the same crater). It also prices
/// a liquid's resistance: what it takes to set a cubic metre moving this fast.
pub const HEAVE_MAX_M_S: f32 = 15.0;
/// Fewest ticks a crater grows over (#52: a blast is never one tick's event).
pub const HEAVE_TICKS_MIN: u32 = 3;
/// Most ticks a crater grows over, so a heave always ends: a fifth of a second at 60 Hz.
pub const HEAVE_TICKS_MAX: u32 = 12;

/// Ground cells broken (their lowest leftmost pixel, and its ground pixels) and loose pixels taken.
pub type Taken = (Vec<((i32, i32), Vec<(i32, i32)>)>, Vec<(i32, i32)>);

/// One crater growing.
#[derive(Clone, Debug, PartialEq)]
pub struct Heave {
    /// The charge, world pixels.
    pub at: (f32, f32),
    /// How far it reaches along each ray, px.
    pub reach: Vec<f32>,
    /// The speed outward it moves what it takes, m/s.
    pub v_m_s: f32,
    /// Ticks it grows over, and those done.
    pub ticks: u32,
    pub done: u32,
}

impl Heave {
    pub fn new(at: (f32, f32), reach: Vec<f32>, v_m_s: f32, ticks: u32) -> Heave {
        Heave { at, reach, v_m_s, ticks: ticks.max(1), done: 0 }
    }

    /// The furthest it reaches, px.
    pub fn reach_px(&self) -> f32 {
        self.reach.iter().copied().fold(0.0, f32::max)
    }

    /// Everything it will take, as the world stands.
    pub fn crater(&self, m: &impl Matter) -> Taken {
        self.take(m, -1.0, 1.0)
    }

    /// One tick's growth: the next band out broken or kicked. True once it is done.
    pub fn step(&mut self, m: &mut impl Matter) -> bool {
        if self.done >= self.ticks {
            return true;
        }
        let lo = if self.done == 0 { -1.0 } else { self.done as f32 / self.ticks as f32 };
        let hi = (self.done + 1) as f32 / self.ticks as f32;
        let (cells, loose) = self.take(m, lo, hi);
        for (key, pixels) in cells {
            let debris: Vec<_> = pixels.iter().map(|&(px, py)| (px, py, m.props(cell(m, px, py).material).and_then(|p| p.debris))).collect();
            m.break_cell(key, &pixels);
            for (px, py, d) in debris {
                if let Some(d) = d {
                    m.place(px as f32 + 0.5, py as f32 + 0.5, self.outward(px, py), d);
                }
            }
        }
        for (px, py) in loose {
            if !m.room() {
                break;
            }
            if m.kick(px, py, self.outward(px, py)) {
                m.vacate(px, py);
            }
        }
        self.done += 1;
        self.done >= self.ticks
    }

    /// Every tick left at once (for tests and a world that stops).
    pub fn finish(&mut self, m: &mut impl Matter) {
        while !self.step(m) {}
    }

    /// The velocity outward from the charge at pixel (px, py).
    fn outward(&self, px: i32, py: i32) -> [f32; 2] {
        let (dx, dy) = (px as f32 + 0.5 - self.at.0, py as f32 + 0.5 - self.at.1);
        let d = dx.hypot(dy).max(0.5);
        [dx / d * self.v_m_s, dy / d * self.v_m_s]
    }

    /// How far out of its reach the point (x, y) lies, 0 at the charge and 1 at the rim, between the two rays either
    /// side of it; `None` past the rim. Where one of the two took nothing (it went out into the open, or met what
    /// nothing breaks at once) the other's reach holds, so a crater's rim at the surface is not pinched to the charge.
    fn frac(&self, x: f32, y: f32) -> Option<f32> {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        let r = dx.hypot(dy);
        let a = dy.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * RAYS as f32;
        let i0 = (a.floor() as usize) % RAYS;
        let t = a - a.floor();
        let (r0, r1) = (self.reach.get(i0).copied().unwrap_or(0.0), self.reach.get((i0 + 1) % RAYS).copied().unwrap_or(0.0));
        let lim = if r0 <= 0.0 || r1 <= 0.0 { r0.max(r1) } else { r0 * (1.0 - t) + r1 * t };
        (lim > 0.0 && r <= lim).then(|| r / lim)
    }

    /// What lies in the band lo < frac <= hi: ground by its cell's centre, a whole cell at a time, loose ground and
    /// liquid by the pixel's.
    fn take(&self, m: &impl Matter, lo: f32, hi: f32) -> Taken {
        let band = |f: Option<f32>| f.is_some_and(|f| f > lo && f <= hi);
        let r = self.reach_px().ceil() as i32 + 2;
        let (cx, cy) = (self.at.0.floor() as i32, self.at.1.floor() as i32);
        let mut cells = Vec::new();
        let mut loose = Vec::new();
        let mut seen = HashSet::new();
        for py in cy - r..=cy + r {
            for px in cx - r..=cx + r {
                if !inside(m, px, py) {
                    continue;
                }
                let c = cell(m, px, py);
                match c.kind {
                    Kind::Empty => {}
                    Kind::Grains | Kind::Liquid => {
                        if resistance(m, c).is_some() && band(self.frac(px as f32 + 0.5, py as f32 + 0.5)) {
                            loose.push((px, py));
                        }
                    }
                    Kind::Ground => {
                        let key = m.cell_of(px, py);
                        if !seen.insert(key) || !band(self.frac(key.0 as f32 + 1.0, key.1 as f32 + 1.0)) {
                            continue;
                        }
                        let pixels: Vec<(i32, i32)> = (0..4)
                            .map(|k| (key.0 + k % 2, key.1 + k / 2))
                            .filter(|&(qx, qy)| inside(m, qx, qy) && cell(m, qx, qy).kind == Kind::Ground && resistance(m, cell(m, qx, qy)).is_some())
                            .collect();
                        if !pixels.is_empty() {
                            cells.push((key, pixels));
                        }
                    }
                }
            }
        }
        (cells, loose)
    }
}
