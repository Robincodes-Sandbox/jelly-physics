//! Matter weapons and the aimed shot in the viewer (pixel-game-4#265, #266): a host's stream held on and its blob,
//! the solver's own matter fired from its muzzle with the momentum taken back through its gun, and the preview of the
//! next shot at the power set. The rows are data/mounts.toml's; the matter is jp-gpu's (live/emit.rs), the arcs
//! jp-play's (preview.rs). The page's mounts (public/viewer/mount.js) hold the trigger and the power.

use crate::GpuView;
use jp_gpu::{BLOB_MAX, Emitted, Nozzle};
use jp_play::mounts::{self, BLOB, PALETTE, STREAM, Weapon, clamp_power};
use jp_play::preview::{Arc, Band, matter_arc};
use wasm_bindgen::prelude::*;

/// A stream held on: the weapon's slot on its host, the power and the palette's material when it was pulled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub(crate) slot: usize,
    pub(crate) power: f32,
    pub(crate) palette: u16,
}

/// The arc's lead for a stream, pixels: half a pixel ahead of its centre, the stream's front.
const STREAM_LEAD_PX: f32 = 0.5;

impl GpuView {
    /// Host `id`'s weapon in `slot`, if it is a matter row of `kind`.
    pub(crate) fn matter_row(&self, id: u32, slot: usize, kind: &str) -> Option<Weapon> {
        let v = self.sim.bodies.vehicles().iter().find(|v| v.id == id)?;
        let h = self.play.hosts.iter().find(|h| h.kind.eq_ignore_ascii_case(v.kind))?;
        h.weapon.get(slot).filter(|w| w.row == kind).cloned()
    }

    /// The material a matter row fires: its own by name, or the palette's.
    pub(crate) fn material_of(&self, w: &Weapon, palette: u16) -> Option<u16> {
        match w.material.as_deref() {
            Some(PALETTE) => Some(palette),
            Some(name) => self.sim.table.id(name).map(|m| m.0),
            None => None,
        }
    }

    /// Where host `id`'s matter of row `w` leaves, at `power`: the muzzle, metres, the bore and the speed, held to the
    /// hose's ceiling for `width_px`.
    fn nozzle(&self, id: u32, w: &Weapon, power: f32, material: u16, width_px: u32) -> Option<Nozzle> {
        let (at_m, dir, _) = self.sim.bodies.muzzle(id)?;
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let speed_m_s = (w.speed_at(k) * clamp_power(power)).min(self.live.emit_vmax(self.tick_s, width_px));
        Some(Nozzle { at_m, dir, speed_m_s, material })
    }

    /// The particles a blob of row `w` holds at this scale: its mass over a particle's, at least one, `BLOB_MAX` at most.
    fn blob_count(&self, w: &Weapon, material: u16) -> u32 {
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let Some((kg, _)) = self.live.particle_kg(material) else { return 0 };
        ((f64::from(w.blob_kg_at(k)) / kg).round() as u32).clamp(1, BLOB_MAX)
    }

    /// The matter's books, with the recoil taken by the host: count, kg, momentum x, y N s, refused.
    fn recoil(&mut self, id: u32, e: Emitted) -> Vec<f32> {
        if e.count > 0 {
            mounts::recoil_matter(&mut self.sim.bodies, id, e.momentum_ns);
        }
        vec![e.count as f32, e.mass_kg as f32, e.momentum_ns[0] as f32, e.momentum_ns[1] as f32, e.refused as f32]
    }

    /// One tick of every stream held on, before the solver's tick (`tick_once`): each host's gun takes back what its
    /// stream put out. A host gone, or a row no longer a stream, lets go.
    pub(crate) fn emit_held(&mut self) {
        let holds: Vec<(u32, Hold)> = self.holds.iter().map(|(&id, &h)| (id, h)).collect();
        for (id, h) in holds {
            let e = self.stream_tick(id, h);
            match e {
                Some(e) => {
                    self.book_stream(id, h, &e);
                    self.recoil(id, e);
                }
                None => {
                    self.holds.remove(&id);
                    self.live.stream_off(id);
                }
            }
        }
    }

    fn stream_tick(&mut self, id: u32, h: Hold) -> Option<Emitted> {
        let w = self.matter_row(id, h.slot, STREAM)?;
        let material = self.material_of(&w, h.palette)?;
        let width = self.sprays.width(id, h.slot, &w);
        let n = self.nozzle(id, &w, h.power, material, width)?;
        let s = self.sim.settings.pixel_size_m;
        let bodies = &self.sim.bodies;
        let blocked = |x: [f32; 2]| bodies.body_at(x[0], x[1], s).is_some();
        Some(self.live.stream(id, &n, width, self.tick_s, &blocked))
    }

    /// The aim's arc for host `id`'s weapon in `slot` at `power` (`palette` the page's material, for a matter row),
    /// and the muzzle speed it leaves at, m/s: a gun row's next shot flown ahead by the game (`Play::preview`), a
    /// matter row's clump by the matter's law in the air (`matter_arc`, the overhead band's drag above the grid).
    /// Bodies are not in a clump's arc.
    fn arc(&mut self, id: u32, slot: usize, power: f32, palette: u16) -> Option<(Arc, f32)> {
        let s = self.sim.settings.pixel_size_m;
        let v = self.sim.bodies.vehicles().iter().find(|v| v.id == id)?;
        let h = self.play.hosts.iter().find(|h| h.kind.eq_ignore_ascii_case(v.kind))?;
        let w = h.weapon.get(slot)?.clone();
        let (at_m, dir, _) = self.sim.bodies.muzzle(id)?;
        let dt = self.tick_s;
        if !w.is_matter() {
            let row = jp_play::guns::index(&self.play.guns, &w.row)?;
            let speed = mounts::powered(&self.play.guns[row], power).speed_m_s;
            let (world, play) = self.world();
            let arc = play.preview(&world, row, (at_m[0] / s, at_m[1] / s), dir[1].atan2(dir[0]), power, Some(id), dt);
            return Some((arc, speed));
        }
        let material = self.material_of(&w, palette)?;
        let (width, ahead_px, lead_px) = if w.row == BLOB {
            let r = (self.blob_count(&w, material) as f32 / std::f32::consts::PI).sqrt();
            (1, r + 1.0, r)
        } else {
            let width = self.sprays.width(id, slot, &w);
            (width, 1.0 + self.live.stream_clear_m() / s, STREAM_LEAD_PX)
        };
        let n = self.nozzle(id, &w, power, material, width)?;
        let from = [at_m[0] / s + ahead_px * dir[0], at_m[1] / s + ahead_px * dir[1]];
        let [top, ceil, kd] = self.live.matter.band_m();
        let d = self.live.particle_kg(material).map_or(0.0, |(_, d)| d);
        let band = Band { top_px: top / s, ceil_px: ceil / s, kd_per_m: kd / (1.0 + d).max(0.01) };
        let substeps = self.live.substeps.max(1);
        let (world, _) = self.world();
        let arc = matter_arc(&world, from, [n.speed_m_s * n.dir[0], n.speed_m_s * n.dir[1]], dt, substeps, lead_px, Some(band));
        Some((arc, n.speed_m_s))
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Fires host `id`'s blob in `slot` (data/mounts.toml `row = "blob"`) at `power`, of `palette` if the row takes
    /// the page's material: the clump queued for the next tick and the host's gun recoiling with its momentum.
    /// Returns count, kg, momentum x, y N s, refused (the whole blob, if any of it was in ground, a body or off the
    /// grid); empty with no such row or muzzle.
    pub fn vehicle_blob(&mut self, id: u32, slot: u32, power: f32, palette: u16) -> Vec<f32> {
        let Some(w) = self.matter_row(id, slot as usize, BLOB) else { return Vec::new() };
        let Some(material) = self.material_of(&w, palette) else { return Vec::new() };
        let count = self.blob_count(&w, material);
        let Some(n) = self.nozzle(id, &w, power, material, 1) else { return Vec::new() };
        let s = self.sim.settings.pixel_size_m;
        let bodies = &self.sim.bodies;
        let blocked = |x: [f32; 2]| bodies.body_at(x[0], x[1], s).is_some();
        let e = self.live.blob(&n, count, self.tick_s, &blocked);
        self.game.fired(id, &self.play.flight);
        self.recoil(id, e)
    }

    /// Holds host `id`'s stream in `slot` on at `power` (of `palette` if the row takes the page's material), or lets
    /// it go: while held it runs every tick (`emit_held`). False with no such row.
    pub fn vehicle_hold(&mut self, id: u32, slot: u32, on: bool, power: f32, palette: u16) -> bool {
        if !on || self.matter_row(id, slot as usize, STREAM).is_none() {
            self.holds.remove(&id);
            self.live.stream_off(id);
            return !on;
        }
        if self.holds.insert(id, Hold { slot: slot as usize, power: clamp_power(power), palette }).is_none() {
            self.game.fired(id, &self.play.flight);
        }
        true
    }

    /// The arc of host `id`'s next shot from `slot` at `power` (`palette` for a matter row taking the page's
    /// material): hit (1 or 0), its time s, the end x, y, the world's pixel m and the muzzle speed m/s, then the
    /// points a tick apart, x, y in world pixels. Empty for the beam, or with no such row or muzzle.
    pub fn aim_preview(&mut self, id: u32, slot: u32, power: f32, palette: u16) -> Vec<f32> {
        let Some((a, speed)) = self.arc(id, slot as usize, power, palette) else { return Vec::new() };
        let s = self.sim.settings.pixel_size_m;
        let mut out = vec![f32::from(u8::from(a.hit)), a.t_s, a.end[0], a.end[1], s, speed];
        out.extend(a.points.iter().flatten());
        out
    }
}
