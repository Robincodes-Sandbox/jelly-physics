//! Settle mode and steady state on the live view (ADR 0116, pixel-game-4#269, #270): matter spawned disturbs the
//! regions it lands in, the world's "settled" signal for a turn-based loop, and settle mode switched at run time. The
//! law is in `shaders/sleep.wgsl`; the water's lapping is `shaders/settle.wgsl` on the view.

use super::Live;
use crate::Part;
use crate::sleep::SettleReading;
use jp_materials::Settings;
use std::collections::BTreeMap;

/// A sleep region's side in pixels (sleep.wgsl `RP`).
const REGION_PX: f32 = 8.0;

impl Live {
    /// World-pixel region dimensions, columns, and activity strides. Empty restores the reference.
    pub fn activity_grid(&self, width: u32, height: u32, cols: u32, strides: &[u32]) {
        let mut w = [0u32; crate::sleep::MODE_WORDS - 16];
        if !strides.is_empty() && strides.len() <= 64 && width > 0 && height > 0 && cols > 0 {
            w[..4].copy_from_slice(&[width, height, cols, strides.len() as u32]);
            w[8..8 + strides.len()].copy_from_slice(strides);
        }
        let q = &self.matter.gpu.queue;
        let mode = &self.matter.sleep.mode;
        q.write_buffer(mode, 64, bytemuck::cast_slice(&w[..4]));
        if strides.is_empty() {
            q.write_buffer(mode, 80, bytemuck::cast_slice(&w[4..8]));
        }
        q.write_buffer(mode, 96, bytemuck::cast_slice(&w[8..]));
    }

    /// Extra drag on one material per second. Zero full-window ticks uses the normal settle window.
    pub fn motion_response(&self, material: u16, drag: f32, full_ticks: u32) {
        let factor = (-drag.clamp(0., 30.) / self.matter.sleep.tick_hz as f32).exp();
        let w = [u32::from(material), factor.to_bits(), full_ticks];
        self.matter.gpu.queue.write_buffer(&self.matter.sleep.mode, 80, bytemuck::cast_slice(&w));
    }

    /// Settle mode's summary as the last readback left it: regions on the full sim, settling, asleep, and ages.
    pub fn settle_reading(&self) -> SettleReading {
        self.matter.sleep.last
    }

    /// Whether nothing holding matter is awake: the world is at rest until something disturbs it. False with sleep off.
    pub fn settled(&self) -> bool {
        self.matter.sleep.on && self.matter.sleep.last.settled()
    }

    /// Seconds since anything holding matter was last disturbed, by the youngest region's age; zero with none read.
    pub fn settle_since_s(&self) -> f32 {
        self.matter.sleep.last.age.map_or(0.0, |a| a as f32 / self.matter.sleep.tick_hz as f32)
    }

    /// Settle mode on or off from the next tick, and the water's lapping with it.
    pub fn set_settle_mode(&mut self, on: bool, settings: &Settings) {
        self.matter.sleep.set_mode(&self.matter.gpu, on);
        self.ctl.lap = lap(settings, on);
    }

    /// Wakes, and disturbs, the regions that `new`'s particles are spawned in: a rectangle per run of neighbouring
    /// regions along a row, so a pour wakes its nozzle's few and a burst's debris its own spread, not a bounding box.
    pub(super) fn wake_spawns(&mut self, new: &[Part]) {
        if !self.matter.sleep.on || new.is_empty() {
            return;
        }
        let side = REGION_PX * self.matter.p.s;
        for r in spawn_rects(new, side) {
            self.matter.sleep.wake(r);
        }
    }
}

/// The view's lap wave (`Ctl::lap`): height px, wavenumber rad/px, angular frequency rad/s, and 1 when on.
pub(super) fn lap(settings: &Settings, on: bool) -> [f32; 4] {
    let [a, k, w] = settings.settle_mode.lap();
    if on && a > 0.0 { [a, k, w, 1.0] } else { [0.0; 4] }
}

/// Rectangles in metres over the particles' regions of `side` metres, a run of adjacent regions on a row merged.
fn spawn_rects(parts: &[Part], side: f32) -> Vec<[f32; 4]> {
    if side.is_nan() || side <= 0.0 {
        return Vec::new();
    }
    let mut cells: BTreeMap<(i32, i32), [f32; 4]> = BTreeMap::new();
    for p in parts.iter().filter(|p| p.x.iter().all(|v| v.is_finite())) {
        let key = ((p.x[1] / side).floor().clamp(-1e6, 1e6) as i32, (p.x[0] / side).floor().clamp(-1e6, 1e6) as i32);
        let e = cells.entry(key).or_insert([p.x[0], p.x[1], p.x[0], p.x[1]]);
        *e = [e[0].min(p.x[0]), e[1].min(p.x[1]), e[2].max(p.x[0]), e[3].max(p.x[1])];
    }
    let mut out: Vec<[f32; 4]> = Vec::new();
    let mut last: Option<(i32, i32)> = None;
    for (&(row, col), b) in &cells {
        match (last, out.last_mut()) {
            (Some((r, c)), Some(e)) if r == row && c + 1 == col => *e = [e[0].min(b[0]), e[1].min(b[1]), e[2].max(b[2]), e[3].max(b[3])],
            _ => out.push(*b),
        }
        last = Some((row, col));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Part {
        Part { x: [x, y], ..Part::default() }
    }

    #[test]
    fn spawns_make_a_rectangle_a_run_of_regions() {
        // Two neighbouring regions on a row, one far along it, one a row up, and a particle not finite.
        let parts = [at(0.1, 0.1), at(1.2, 0.2), at(5.5, 0.3), at(0.5, 1.5), at(f32::NAN, 0.0)];
        let r = spawn_rects(&parts, 1.0);
        assert_eq!(r, vec![[0.1, 0.1, 1.2, 0.2], [5.5, 0.3, 5.5, 0.3], [0.5, 1.5, 0.5, 1.5]]);
        assert!(spawn_rects(&parts, 0.0).is_empty());
    }
}
