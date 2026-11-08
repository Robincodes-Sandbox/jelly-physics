//! The sprayer in the viewer (pixel-game-4#191, ADR 0115): a stream row's width set per host and slot, the rate it
//! delivers at a setting for the page's readout, and the books of what each host's stream has put out against what
//! its setting owed. The matter is the solver's (`Live::stream`, artillery.rs `stream_tick`), the arithmetic jp-play's
//! (sprayer.rs); lava's heat is the material's own (heat.spawns_hot), no rule here.

use crate::GpuView;
use crate::artillery::Hold;
use jp_gpu::{Emitted, STREAM_WIDTH_MAX};
use jp_play::mounts::{STREAM, Weapon};
use jp_play::sprayer::{self, Spray};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// What one host's stream has delivered since its books were last read clear: ticks held, particles and kg put out,
/// particles refused, the kg its setting owed (flow times the tick, each tick), and the momentum, N s.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Books {
    ticks: u64,
    count: u64,
    kg: f64,
    refused: u64,
    owed_kg: f64,
    p_ns: [f64; 2],
}

/// The widths set, by host and slot, and each host's books.
#[derive(Debug, Default)]
pub(crate) struct Sprays {
    widths: BTreeMap<(u32, usize), u32>,
    books: BTreeMap<u32, Books>,
}

impl Sprays {
    /// The width host `id`'s stream row `w` in `slot` runs at: the one set, or the row's own; within the row's range
    /// and the solver's widest.
    pub(crate) fn width(&self, id: u32, slot: usize, w: &Weapon) -> u32 {
        sprayer::width(w, self.widths.get(&(id, slot)).copied()).min(STREAM_WIDTH_MAX)
    }
}

impl GpuView {
    /// Host `id`'s stream row `w` at `power` and its set width, of `material`: what it delivers (jp-play
    /// `sprayer::spray`, held to the solver's ceiling), and one particle's mass, kg.
    fn spray_of(&self, id: u32, slot: usize, w: &Weapon, power: f32, material: u16) -> Option<(Spray, f64)> {
        let (kg, _) = self.live.particle_kg(material)?;
        let width = self.sprays.width(id, slot, w);
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let vmax = self.live.emit_vmax(self.tick_s, width);
        Some((sprayer::spray(w, k, power, width, self.sim.settings.pixel_size_m, kg, vmax), kg))
    }

    /// Books one tick of host `id`'s stream held as `h`: what it put out, `e`, and what its setting owed. Nothing
    /// owed while the solver is paused, since it then puts out nothing.
    pub(crate) fn book_stream(&mut self, id: u32, h: Hold, e: &Emitted) {
        let owed = match self.matter_row(id, h.slot, STREAM) {
            Some(w) if !self.live.paused => self
                .material_of(&w, h.palette)
                .and_then(|m| self.spray_of(id, h.slot, &w, h.power, m))
                .map_or(0.0, |(sp, _)| sp.flow_kg_s * f64::from(self.tick_s)),
            _ => 0.0,
        };
        let b = self.sprays.books.entry(id).or_default();
        b.ticks += 1;
        b.count += u64::from(e.count);
        b.kg += e.mass_kg;
        b.refused += u64::from(e.refused);
        b.owed_kg += owed;
        b.p_ns = [b.p_ns[0] + e.momentum_ns[0], b.p_ns[1] + e.momentum_ns[1]];
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Sets host `id`'s stream in `slot` to `px` wide (0, the row's own), held within the row's range (data/mounts.toml
    /// `width_px`, `width_max_px`). Returns the width it runs at; 0 with no such stream row.
    pub fn vehicle_stream_width(&mut self, id: u32, slot: u32, px: u32) -> u32 {
        let slot = slot as usize;
        let Some(w) = self.matter_row(id, slot, STREAM) else { return 0 };
        if px == 0 {
            self.sprays.widths.remove(&(id, slot));
        } else {
            self.sprays.widths.insert((id, slot), sprayer::width(&w, Some(px)));
        }
        self.sprays.width(id, slot, &w)
    }

    /// What host `id`'s stream in `slot` delivers at `power` (of `palette` if the row takes the page's material) and
    /// its set width: width px, width m, speed m/s, mass flow kg/s, force N, one particle's kg, and the narrowest and
    /// widest it may be set to, px. Empty with no such row or material.
    pub fn vehicle_stream_rate(&self, id: u32, slot: u32, power: f32, palette: u16) -> Vec<f32> {
        let slot = slot as usize;
        let Some(w) = self.matter_row(id, slot, STREAM) else { return Vec::new() };
        let Some(m) = self.material_of(&w, palette) else { return Vec::new() };
        let Some((sp, kg)) = self.spray_of(id, slot, &w, power, m) else { return Vec::new() };
        let (lo, hi) = sprayer::widths(&w);
        let out = [sp.width_px as f32, sp.width_m, sp.speed_m_s, sp.flow_kg_s as f32, sp.force_n as f32, kg as f32];
        let mut out = out.to_vec();
        out.extend([lo as f32, hi.min(STREAM_WIDTH_MAX) as f32]);
        out
    }

    /// Host `id`'s stream books since they were last cleared: ticks held, particles put out, kg, particles refused,
    /// the kg its setting owed, momentum x, y N s. Zeros for a host that has not streamed.
    pub fn vehicle_streamed(&self, id: u32) -> Vec<f64> {
        let b = self.sprays.books.get(&id).copied().unwrap_or_default();
        vec![b.ticks as f64, b.count as f64, b.kg, b.refused as f64, b.owed_kg, b.p_ns[0], b.p_ns[1]]
    }

    /// Clears host `id`'s stream books.
    pub fn vehicle_streamed_reset(&mut self, id: u32) {
        self.sprays.books.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_play::guns;
    use jp_play::mounts::builtin;

    fn sprayer_row() -> Weapon {
        let hosts = builtin(&guns::builtin().unwrap()).unwrap();
        let turret = hosts.iter().find(|h| h.kind == "turret").unwrap();
        turret.weapon.iter().find(|w| w.name == "lava sprayer").cloned().unwrap()
    }

    /// A host's set width holds for its slot alone and within the row's range; none set, the row's own.
    #[test]
    fn a_set_width_holds_for_its_host_and_slot() {
        let w = sprayer_row();
        let mut s = Sprays::default();
        assert_eq!(s.width(1, 9, &w), w.width_px.unwrap());
        s.widths.insert((1, 9), sprayer::width(&w, Some(99)));
        assert_eq!(s.width(1, 9, &w), w.width_max_px.unwrap());
        assert_eq!(s.width(2, 9, &w), w.width_px.unwrap());
        assert_eq!(s.width(1, 8, &w), w.width_px.unwrap());
    }
}
