//! Edits from the pointer between ticks: ground drawn or erased in place, liquid placed at rest, and matter erased.
//! Each goes to the GPU with the next tick, as the CPU's commands do.

use super::Live;
use super::look::terrain_at;
use crate::Part;

/// Only a reserved ground transfer can overlap a newly stamped body at admission (ADR 0169).
const TRANSFER_MARK: f32 = 1.0e38;

/// Eraser rectangles a tick carries (pour.wgsl `ERASE_RECTS`): a 128 px round brush is 128 rows a stamp.
pub(crate) const ERASE_RECTS: usize = 1024;

/// The Twin Peaks steam pour's rate, kg a second: a kettle's few grams a second, tuned so the air's cells (F1: steam is
/// 100 times too dense in them) neither fog at once nor show nothing. Unmeasured, tunable.
const STEAM_KG_S: f32 = 0.006;
/// The disc it spreads over, m: two air cells at 1.5 cm pixels.
const STEAM_RADIUS_M: f32 = 0.06;
/// Water vapour's specific heat near 100 C, J/kg K (steam tables, 2.01 kJ/kg K, from memory, unchecked).
const STEAM_CP: f32 = 2010.0;

/// The tally word (`spawn_t` in pour.wgsl) when each row spawns at its own temperature: the bits of a quiet NaN.
pub(crate) const NO_SPAWN_TEMP: u32 = 0x7fc0_0000;

/// A row's phase limits for the spawn-temperature bar, C: where it changes form (melting or freezing), and where it
/// boils off; `None` for a row with no such point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnMarks {
    /// What the row spawns at without `set_spawn_temperature`.
    pub default_c: f32,
    pub melt_c: Option<f32>,
    /// The row is the liquid of its pair, so it freezes below `melt_c`; false, the solid, which melts above it.
    pub freezes: bool,
    pub boil_c: Option<f32>,
}

impl Live {
    /// The temperature C that every particle spawned from now on takes, whatever its row, or `None` for each row's own
    /// (pixel-game-4#198). Held to the heat tool's range, which the heat sums are sized for. It is not held to the
    /// row's form: past the limit the matter changes phase through the heat tick, water over 100 C to steam, lava
    /// under its solidus to rock.
    pub fn set_spawn_temperature(&mut self, c: Option<f32>) {
        let (lo, hi) = self.spawn_range_c;
        let bits = match c {
            Some(c) if c.is_finite() => c.clamp(lo, hi).to_bits(),
            _ => NO_SPAWN_TEMP,
        };
        self.matter.heat.on |= bits != NO_SPAWN_TEMP;
        self.matter.gpu.queue.write_buffer(&self.tally, 28, bytemuck::bytes_of(&bits));
    }

    /// The temperatures `set_spawn_temperature` takes, C: the heat tool's range.
    pub fn spawn_range_c(&self) -> (f32, f32) {
        self.spawn_range_c
    }

    /// Where `material` (a table id) changes phase, for the bar to mark.
    pub fn spawn_marks(&self, material: u16) -> SpawnMarks {
        self.spawn_marks.get(usize::from(material)).copied().unwrap_or_default()
    }

    /// Refresh the view classification before uploading an edited ground rectangle.
    pub fn mark_silhouettes(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, placed: impl Fn(i32, i32) -> bool) {
        let lk = &mut self.look;
        lk.silhouettes.resize(lk.w * lk.h, false);
        for y in y0.max(lk.y0)..y1.min(lk.y0 + lk.h as i32) {
            for x in x0.max(lk.x0)..x1.min(lk.x0 + lk.w as i32) {
                lk.silhouettes[(y - lk.y0) as usize * lk.w + (x - lk.x0) as usize] = placed(x, y);
            }
        }
    }

    /// The world pixels `w` by `h` from (x0, y0), y up, made fixed ground in the colour given, or cleared where
    /// `None`. The solver's terrain and the picture's both change; matter caught inside leaves with the next tick.
    pub fn set_ground(&mut self, x0: i32, y0: i32, w: usize, h: usize, colours: &[Option<[u8; 3]>]) {
        let solid: Vec<bool> = colours.iter().map(Option::is_some).collect();
        if self.matter.set_ground(x0, y0, w, h, &solid) {
            self.stamps.ground_changed([x0, y0, x0 + w as i32, y0 + h as i32]);
        }
        let s = self.matter.p.s;
        self.matter.sleep.wake([x0 as f32 * s, y0 as f32 * s, (x0 + w as i32) as f32 * s, (y0 + h as i32) as f32 * s]);
        let lk = &mut self.look;
        let base = terrain_at(lk);
        for y in 0..h as i32 {
            let ly = y0 + y - lk.y0;
            if ly < 0 || ly as usize >= lk.h {
                continue;
            }
            let row = ly as usize * lk.w;
            let (mut lo, mut hi) = (usize::MAX, 0);
            for x in 0..w as i32 {
                let lx = x0 + x - lk.x0;
                if lx < 0 || lx as usize >= lk.w {
                    continue;
                }
                let c = colours.get((y * w as i32 + x) as usize).copied().flatten();
                lk.terrain[row + lx as usize] = c;
                (lo, hi) = (lo.min(lx as usize), hi.max(lx as usize + 1));
            }
            if lo < hi {
                let words: Vec<u32> =
                    (row + lo..row + hi).map(|pixel| lk.terrain[pixel].map_or_else(|| self.stamps.colour_at(pixel), |c| lk.static_word(pixel, c))).collect();
                self.matter.gpu.queue.write_buffer(&self.colours, 4 * (base + row + lo) as u64, bytemuck::cast_slice(&words));
            }
        }
    }

    /// The heat tool over the next tick at (x, y) in surface pixels, `width_px` world pixels across: `sign` 1 warms, -1
    /// cools (heat.rs `warm`).
    pub fn warm(&mut self, x: f32, y: f32, width_px: u32, sign: f32) {
        let (wx, wy) = self.to_world(x, y);
        let r = 0.5 * width_px.max(1) as f32 * self.matter.p.s;
        self.matter.heat.warm(wx, wy, r, sign);
        self.matter.sleep.wake([wx - r, wy - r, wx + r, wy + r]);
    }

    /// The heat tool's four fluxes as shares of the top one (low, medium, high, max), for `warm`'s `sign`, then the
    /// default's index, 0 to 3 (heat.rs `tool_levels`).
    pub fn tool_levels(&self) -> [f32; 5] {
        self.matter.heat.tool_levels()
    }

    /// The fire brush over the next tick at (x, y) in surface pixels, `width_px` world pixels across (heat.rs `light`).
    pub fn light(&mut self, x: f32, y: f32, width_px: u32) {
        let (wx, wy) = self.to_world(x, y);
        let r = 0.5 * width_px.max(1) as f32 * self.matter.p.s;
        self.matter.heat.light(wx, wy, r);
        self.matter.sleep.wake([wx - r, wy - r, wx + r, wy + r]);
    }

    /// Surface pixels from top-left to world pixels, y up.
    pub fn to_world_px(&self, x: f32, y: f32) -> (f32, f32) {
        let (wx, wy) = self.to_world(x, y);
        let s = self.matter.p.s;
        (wx / s, wy / s)
    }

    /// Heat tool directly in world pixels (y up), radius in world pixels.
    pub fn warm_world(&mut self, wx_px: f32, wy_px: f32, radius_px: f32, sign: f32) {
        let s = self.matter.p.s;
        let (wx, wy, r) = (wx_px * s, wy_px * s, radius_px.max(0.5) * s);
        self.matter.heat.warm(wx, wy, r, sign);
        self.matter.sleep.wake([wx - r, wy - r, wx + r, wy + r]);
    }

    /// Fire pixels directly in world pixels (y up), radius in world pixels.
    pub fn light_world(&mut self, wx_px: f32, wy_px: f32, radius_px: f32) {
        let s = self.matter.p.s;
        let (wx, wy, r) = (wx_px * s, wy_px * s, radius_px.max(0.5) * s);
        self.matter.heat.light(wx, wy, r);
        self.matter.sleep.wake([wx - r, wy - r, wx + r, wy + r]);
    }

    /// Shock-compacts compactable grains in world pixels x0..x1, y0..y1 toward `frac` (0..=1) of their dense limit
    /// and optionally raises their scorch level.
    pub fn compact_shock(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, frac: f32, level: u8) -> bool {
        if self.erase.len() >= ERASE_RECTS || !frac.is_finite() {
            return false;
        }
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return false };
        self.erase.push((r, [frac.clamp(0.0, 1.0), 0.0, 4.0, f32::from(level)]));
        true
    }

    /// A laser ray's stop on loose matter for the next tick at (x, y) m in the world, along `u` (heat.rs `beam`,
    /// pixel-game-4#111): `heat_j` into the first cell holding matter, by its absorptance.
    pub fn beam(&mut self, x_m: f32, y_m: f32, u: [f32; 2], heat_j: f32) {
        self.matter.beam(x_m, y_m, u, heat_j);
        let r = 4.0 * self.matter.p.s;
        self.matter.sleep.wake([x_m - r, y_m - r, x_m + r, y_m + r]);
    }

    /// A puff into the air over the next tick at (x, y) m in the world (heat.rs `puff`, #166): `soot_kg` and `heat_j`
    /// spread over the open air within `radius_m`.
    pub fn puff(&mut self, x_m: f32, y_m: f32, radius_m: f32, soot_kg: f32, heat_j: f32) {
        self.matter.heat.puff(x_m, y_m, radius_m, soot_kg, heat_j);
    }

    /// Steam poured at (x, y) m for one tick of `dt_s` (#252): `STEAM_KG_S` of water vapour at 100 C straight into the
    /// air over `STEAM_RADIUS_M`, with the sensible heat of steam over the ambient (`STEAM_CP` x (100 C - ambient)).
    /// A source, not boiled matter: the steam is tallied in `AirReading::puffed_steam_kg`. No particles are offered,
    /// so it returns zero.
    pub(super) fn pour_steam(&mut self, at: (f32, f32), dt_s: f32) -> u32 {
        let kg = STEAM_KG_S * dt_s;
        let dt_k = (100.0 - self.matter.heat.air_c()).max(0.0);
        self.matter.heat.puff_steam(at.0, at.1, STEAM_RADIUS_M, 0.0, kg, kg * STEAM_CP * dt_k);
        0
    }

    /// Takes out the matter in world pixels x0..x1, y0..y1 with the next tick. A tick keeps ERASE_RECTS of them, so a
    /// round brush stays round; past that each further one widens the last.
    pub fn erase(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return };
        let full = self.erase.len() >= ERASE_RECTS;
        match self.erase.last_mut() {
            Some((e, k)) if full => {
                *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])];
                *k = [0.0; 4];
            }
            _ => self.erase.push((r, [0.0; 4])),
        }
    }

    /// Removes only particles of `material` in these world pixels. Never widens into another edit if the queue is full.
    pub fn erase_material(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, material: u16) -> bool {
        if !self.erase_room() || material == 0 {
            return false;
        }
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return false };
        self.erase.push((r, [0.0, 0.0, 0.0, f32::from(material)]));
        true
    }

    /// Sets the velocity of the matter in world pixels x0..x1, y0..y1 to (vx, vy) m/s at the end of the next tick: an
    /// impact throwing what lies loose there (ADR 0064). False, and nothing done, once the tick's rectangles are used.
    pub fn kick(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, vx: f32, vy: f32) -> bool {
        self.kick_scorched(x0, y0, x1, y1, vx, vy, 0)
    }

    /// `kick`, and the matter's scorch level raised to at least `level` (0 to 15): a stain drawn dark that moves with
    /// the matter, being a field of its particle (bits 24-27 of the material word).
    #[allow(clippy::too_many_arguments)]
    pub fn kick_scorched(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, vx: f32, vy: f32, level: u8) -> bool {
        if self.erase.len() >= ERASE_RECTS || !(vx.is_finite() && vy.is_finite()) {
            return false;
        }
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return false };
        self.erase.push((r, [vx, vy, 1.0, f32::from(level)]));
        true
    }

    /// Adds (dvx, dvy) m/s to the velocity of the matter in world pixels x0..x1, y0..y1 at the end of the next tick: the
    /// share of a round's momentum that pixel takes, an impulse, not a velocity assigned (the shader bounds the result
    /// at 8 m/s). Impulses over the same matter in one tick add, and a kick or stain over it does not block one: every
    /// rectangle holding a particle applies, in the order queued (pixel-game-4#315). The scorch level is raised to at
    /// least `level`. False, and nothing done, once the rectangles are used.
    #[allow(clippy::too_many_arguments)]
    pub fn impulse(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, dvx: f32, dvy: f32, level: u8) -> bool {
        if self.erase.len() >= ERASE_RECTS || !(dvx.is_finite() && dvy.is_finite()) {
            return false;
        }
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return false };
        self.erase.push((r, [dvx, dvy, 3.0, f32::from(level)]));
        true
    }

    /// Raises the scorch level of the loose matter in the pixels x0..x1, y0..y1 to at least `level`, moving nothing.
    pub fn scorch(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, level: u8) -> bool {
        if self.erase.len() >= ERASE_RECTS {
            return false;
        }
        let Some(r) = self.edit_rect(x0, y0, x1, y1) else { return false };
        self.erase.push((r, [0.0, 0.0, 2.0, f32::from(level)]));
        true
    }

    /// Wakes settled matter when an edit changes the strength of its support.
    pub fn wake_rect_px(&mut self, rect: [i32; 4]) {
        self.matter.sleep.wake(rect.map(|p| p as f32 * self.matter.p.s));
    }

    /// The world pixel at the lower left of the grid cell holding pixel (x, y): a cell is two pixels square and solid
    /// while two of its four are ground, so ground broken for matter to move in goes a cell at a time.
    pub fn cell_px(&self, x: i32, y: i32) -> (i32, i32) {
        let (ox, oy) = self.matter.origin_px;
        (ox + (x - ox).div_euclid(2) * 2, oy + (y - oy).div_euclid(2) * 2)
    }

    /// Whether another `erase` or `kick` this tick stays its own rectangle.
    pub fn erase_room(&self) -> bool {
        self.erase.len() < ERASE_RECTS
    }

    /// A pixel rectangle in metres, waking what stands on it; none when empty.
    fn edit_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<[f32; 4]> {
        let s = self.matter.p.s;
        let r = [x0 as f32 * s, y0 as f32 * s, x1 as f32 * s, y1 as f32 * s];
        if r[2] <= r[0] || r[3] <= r[1] {
            return None;
        }
        // What stood on the matter taken wakes with it, not only the regions whose count falls.
        self.matter.sleep.wake(r);
        Some(r)
    }

    /// The live prefix of pour.wgsl's eraser: bounds, count, then alternating rectangle and edit words.
    /// Returns whether the batch needs a pre-step brush removal.
    pub(super) fn upload_erases(&mut self) -> bool {
        let rects = if self.paused { &[][..] } else { self.erase.as_slice() };
        if rects.is_empty() {
            if self.erase_words.is_empty() {
                return false;
            }
            self.erase_words.clear();
            // Clear once so the previous tick's kicks and erases cannot run again.
            self.matter.gpu.queue.write_buffer(&self.erase_buf, 0, bytemuck::bytes_of(&[0.0f32; 8]));
            return false;
        }

        self.erase_words.clear();
        self.erase_words.extend([[0.0; 4], [rects.len() as f32, 0.0, 0.0, 0.0]]);
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut brush = false;
        for &(r, edit) in rects {
            brush |= edit[2] == 0.0 && edit[3] == 0.0;
            bounds = [bounds[0].min(r[0]), bounds[1].min(r[1]), bounds[2].max(r[2]), bounds[3].max(r[3])];
            self.erase_words.extend([r, edit]);
        }
        self.erase_words[0] = bounds;
        self.matter.gpu.queue.write_buffer(&self.erase_buf, 0, bytemuck::cast_slice(&self.erase_words));
        self.erase.clear();
        brush
    }

    /// A particle at rest at the centre of each world pixel in x0..x1, y0..y1 that is not ground, as the CPU's
    /// `Fill` spawns loose matter, of `material` (zero for the reference liquid); nothing for one the GPU does not
    /// take. They join the solver with the next ticks.
    /// Whether grains of `material` hold pore water, so `set_spawn_saturation` applies to them.
    pub fn holds_pore_water(&self, material: u16) -> bool {
        self.matter.pore.on && self.matter.pore.saturation(material, 0.0).is_some()
    }

    /// The saturation S, 0 dry to 1 full, that every pore grain spawned from now on holds (pixel-game-4#153): porosity
    /// x S of a pixel of water in its pores, new water, counted as held. Clamped to [0, 1]; 0 to start with.
    pub fn set_spawn_saturation(&mut self, s: f32) {
        let s = if s.is_finite() { s.clamp(0.0, 1.0) } else { 0.0 };
        self.matter.gpu.queue.write_buffer(&self.tally, 12, bytemuck::bytes_of(&s));
    }

    pub fn place(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, material: u16) {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return };
        let (ox, oy) = self.matter.origin_px;
        let ph = (self.matter.ground.px.len() / self.matter.ground.w.max(1)) as i32;
        let mut placed = std::mem::take(&mut self.placed);
        for y in y0..y1 {
            let start = placed.len();
            for x in x0..x1 {
                let g = &self.matter.ground;
                let (bx, by) = (x - ox, y - oy);
                if bx < 0 || by < 0 || bx >= g.w as i32 || by >= ph {
                    continue;
                }
                // A rectangular fill occupies the connected half in front of the player (ADR 0155).
                // Leave sealed chambers and full-depth stops untouched.
                let i = (by * g.w as i32 + bx) as usize;
                let shared = (bx ^ by) & 1 == 0 && self.standing_section(g.close[i]);
                if g.at(i) != 0 || (g.kg[i] > 0.0 && !shared) {
                    continue;
                }
                let m = crate::taken::word(m, crate::taken::seed(self.spawned));
                self.spawned += 1;
                self.matter.grains |= self.matter.taken.is_grain(m);
                self.matter.freezable |= self.matter.taken.freezes(m);
                self.matter.viscous |= self.matter.taken.is_viscous(m);
                self.matter.heat.on |= self.matter.heat.spawns_hot(m);
                placed.push(Part { x: [(x as f32 + 0.5) * s, (y as f32 + 0.5) * s], m, d, ..Part::default() });
            }
            self.beans_in(&mut placed[start..], material);
        }
        self.placed = placed;
    }

    /// Whether there is room even if every particle in flight and queued for placement survives.
    pub fn can_place_particles(&self, extra: usize) -> bool {
        (self.rb.bound as usize).saturating_add(self.placed.len()).saturating_add(extra) <= self.matter.capacity as usize
    }

    /// One particle of `material` at world pixel (x, y), y up, moving at (vx, vy) m/s, as `place` spawns them: the
    /// impact's thrown matter (ADR 0064). False inside ground, outside the grid, or for a material not taken.
    pub fn place_moving(&mut self, x: f32, y: f32, vx: f32, vy: f32, material: u16) -> bool {
        self.queue_fragment([x, y], [vx, vy], material, false)
    }

    /// A host replacing an anchored pixel can reserve its fragment before
    /// clearing the ground. It must remove the pixel before the next step.
    pub fn queue_fragment(&mut self, [x, y]: [f32; 2], [vx, vy]: [f32; 2], material: u16, replacing: bool) -> bool {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return false };
        let (ox, oy) = self.matter.origin_px;
        let g = &self.matter.ground;
        let ph = (g.px.len() / g.w.max(1)) as i32;
        let (bx, by) = (x.floor() as i32 - ox, y.floor() as i32 - oy);
        if !(vx.is_finite() && vy.is_finite()) || bx < 0 || by < 0 || bx >= g.w as i32 || by >= ph || (g.px[(by * g.w as i32 + bx) as usize] != 0) != replacing {
            return false;
        }
        let m = crate::taken::word(m, crate::taken::seed(self.spawned));
        self.spawned += 1;
        self.matter.grains |= self.matter.taken.is_grain(m);
        self.matter.freezable |= self.matter.taken.freezes(m);
        self.matter.viscous |= self.matter.taken.is_viscous(m);
        self.matter.heat.on |= self.matter.heat.spawns_hot(m);
        let cu = [0., if replacing { TRANSFER_MARK } else { 0. }];
        self.placed.push(Part { x: [x * s, y * s], v: [vx, vy], cu, m, d, ..Part::default() });
        true
    }

    /// Like `place_moving`, spawning the particle at an explicit temperature `temp_c` (using `pour.wgsl`'s `SHAPE_MARK`).
    pub fn place_moving_temp(&mut self, x: f32, y: f32, vx: f32, vy: f32, material: u16, temp_c: f32) -> bool {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return false };
        let (ox, oy) = self.matter.origin_px;
        let g = &self.matter.ground;
        let ph = (g.px.len() / g.w.max(1)) as i32;
        let (bx, by) = (x.floor() as i32 - ox, y.floor() as i32 - oy);
        if !(vx.is_finite() && vy.is_finite() && temp_c.is_finite()) || bx < 0 || by < 0 || bx >= g.w as i32 || by >= ph || g.px[(by * g.w as i32 + bx) as usize] != 0 {
            return false;
        }
        let m = crate::taken::word(m, crate::taken::seed(self.spawned));
        self.spawned += 1;
        self.matter.grains |= self.matter.taken.is_grain(m);
        self.matter.freezable |= self.matter.taken.freezes(m);
        self.matter.viscous |= self.matter.taken.is_viscous(m);
        self.matter.heat.on = true;
        let (lo, hi) = self.spawn_range_c;
        self.placed.push(Part {
            x: [x * s, y * s],
            v: [vx, vy],
            cu: [temp_c.clamp(lo, hi), 3.0e38],
            m,
            d,
            ..Part::default()
        });
        true
    }
}
