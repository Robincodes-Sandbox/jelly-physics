//! Energetic & explosive materials on the live WebGPU view:
//! 1. Gunpowder: granular deflagrant (open-air burning fuse + sparks/smoke) that transitions to a
//!    real confined pressure blast when buried or tamped inside walls; wet gunpowder will not ignite.
//! 2. Nitroglycerin: dense shock-sensitive liquid HE that sinks under water and detonates on heat,
//!    sudden impact/deceleration, falling rigid bodies, or sympathetic shockwaves.
//! 3. C4: stiff mouldable putty HE, insensitive to fire and impacts, detonated cleanly by the Spark
//!    tool or sympathetic blast waves.
//! 4. Thermite: high-activation non-explosive incendiary that burns white-hot into molten slag and
//!    melts straight through steel beams, concrete, rock, ice, and snow.
//!
//! Every detonation reuses `jp_play::blast::detonate` + `Heave` (exact 3D-equivalent mass scaling,
//! 64-ray reflection off hard walls like steel, calm-speed-capped growth so solver substeps never
//! spike), plus Zone 2 shockwave compaction (ADR 0102 `Part.r` hook), brittle pressure spalling
//! (glass/ice/plaster), and underwater shock geysers.

use std::collections::{HashMap, HashSet, VecDeque};

use jp_materials::{MaterialId, Table};
use jp_play::blast::{self, Row};
use jp_play::heave::Heave;
use jp_play::{Kind, Matter};
use wasm_bindgen::prelude::*;

use crate::GpuView;
use crate::strike::World;

/// FX event codes consumed by `public/viewer/guns.js`.
pub(crate) const FX_BLAST: f32 = 1.0;
pub(crate) const FX_SPARK_TOOL: f32 = 2.0;
pub(crate) const FX_FUSE_SPARK: f32 = 3.0;
pub(crate) const FX_THERMITE_SPARK: f32 = 4.0;
pub(crate) const FX_SPALL: f32 = 5.0;

/// Pore-water saturation units (~11% of gunpowder's 0.42 porosity * 2^23) above which gunpowder is wet.
const GP_WET_UNITS: u32 = 400_000;

/// Cached material IDs for fast per-tick dispatch (0 = absent from table).
#[derive(Clone, Copy, Default)]
pub(crate) struct Ids {
    pub gunpowder: u16,
    pub nitro: u16,
    pub c4: u16,
    pub thermite: u16,
    pub lava: u16,
    pub steel: u16,
    pub glass: u16,
    pub ice: u16,
    pub concrete: u16,
    pub plaster: u16,
    pub brick: u16,
    pub wood: u16,
    pub rock: u16,
}

impl Ids {
    pub(crate) fn from_table(t: &Table) -> Ids {
        let id = |name: &str| t.id(name).map_or(0, |m| m.0);
        Ids {
            gunpowder: id("gunpowder"),
            nitro: id("nitroglycerin"),
            c4: id("c4"),
            thermite: id("thermite"),
            lava: id("lava"),
            steel: id("steel"),
            glass: id("glass"),
            ice: id("ice"),
            concrete: id("concrete"),
            plaster: id("plaster"),
            brick: id("brick"),
            wood: id("wood"),
            rock: id("rock"),
        }
    }

    #[inline]
    pub(crate) fn is_energetic(self, mat: u16) -> bool {
        mat != 0 && (mat == self.gunpowder || mat == self.nitro || mat == self.c4 || mat == self.thermite)
    }
}

#[derive(Clone, Copy, Default)]
struct EnergeticCell {
    mat: u16,
    temp_c: f32,
    vx: f32,
    vy: f32,
    wet: bool,
}

#[derive(Clone, Copy)]
struct PendingSpark {
    x: f32,
    y: f32,
    r_px: f32,
}

#[derive(Clone, Copy)]
struct SympatheticPulse {
    x: f32,
    y: f32,
    radius_px: f32,
    delay_ticks: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlastKind {
    Gunpowder,
    Nitro,
    C4,
}

impl BlastKind {
    fn variant(self) -> f32 {
        match self {
            BlastKind::Gunpowder => 1.0,
            BlastKind::Nitro => 2.0,
            BlastKind::C4 => 3.0,
        }
    }

    fn row(self) -> Row {
        match self {
            BlastKind::Gunpowder => Row {
                tnt_j_kg: 4.184e6,
                crater_share: 0.24,
                throw_share: 0.11,
                heat_share: 0.34,
                soot_kg_kg: 0.45,
                fireball_m_kg3: 1.15,
                charge_min_g: 5.0,
                charge_max_g: 8000.0,
                source: String::new(),
            },
            BlastKind::Nitro => Row {
                tnt_j_kg: 4.184e6,
                crater_share: 0.36,
                throw_share: 0.09,
                heat_share: 0.28,
                soot_kg_kg: 0.14,
                fireball_m_kg3: 1.05,
                charge_min_g: 5.0,
                charge_max_g: 14000.0,
                source: String::new(),
            },
            BlastKind::C4 => Row {
                tnt_j_kg: 4.184e6,
                crater_share: 0.42,
                throw_share: 0.08,
                heat_share: 0.24,
                soot_kg_kg: 0.18,
                fireball_m_kg3: 0.95,
                charge_min_g: 5.0,
                charge_max_g: 16000.0,
                source: String::new(),
            },
        }
    }
}

#[derive(Default)]
pub(crate) struct Stats {
    pub blasts: u32,
    pub gunpowder_blasts: u32,
    pub nitro_blasts: u32,
    pub c4_blasts: u32,
    pub player_blasts: u32,
    pub thermite_melted: u32,
    pub compacted_rects: u32,
    pub fuse_burned: u32,
    pub wet_blocked: u32,
    pub energetic_px: u32,
    pub spalled_px: u32,
}

pub(crate) struct Explosives {
    pub ids: Ids,
    w: i32,
    h: i32,
    /// True once any energetic material or Spark tool has been used; auto-idles when nothing remains.
    pub armed: bool,
    /// Energetic pixel grid updated from GPU readbacks with heat+pore state.
    cells: Vec<EnergeticCell>,
    /// Fast index list of energetic pixels present in the latest readback.
    list: Vec<(i32, i32)>,
    /// Hot non-energetic particles (deg C, >= 180 C) from the latest readback for direct contact ignition (lava, molten glass, etc.).
    hot_c: Vec<u16>,
    hot_list: Vec<(i32, i32)>,
    /// Tick when each pixel was erased/consumed by a blast or burn, to guard against stale async readbacks.
    consumed_tick: Vec<u64>,
    /// Recent blast centers (x, y, tick) to prevent stray flung edge pixels from re-blasting the same spot.
    recent_blasts: Vec<(f32, f32, u64)>,
    /// Coarse 4x4 grid tracking recent peak speed of nitroglycerin for impact deceleration detection.
    cw: i32,
    ch: i32,
    nitro_peak_v: Vec<f32>,
    nitro_peak_age: Vec<u8>,
    /// Active open-air gunpowder burn pixels: (x, y) -> remaining burn time (s).
    burning_gp: HashMap<(i32, i32), f32>,
    /// Active thermite burn pixels: (x, y) -> remaining burn time (s).
    burning_th: HashMap<(i32, i32), f32>,
    /// Accumulated thermal melt dose on solid ground pixels adjacent to burning thermite.
    melt_dose: HashMap<(i32, i32), f32>,
    /// Pending sparks from the Spark/Detonator tool.
    sparks: Vec<PendingSpark>,
    /// Delayed sympathetic detonation pulses (for dramatic chain waves).
    pulses: Vec<SympatheticPulse>,
    /// Active blast heaves stepped smoothly across 3..12 ticks.
    pub(crate) heaves: Vec<Heave>,
    /// Queued visual FX records [kind, x_px, y_px, radius_px, intensity, variant] drained by JS.
    fx: Vec<f32>,
    /// Deterministic PRNG state for spark jitter & melt timing.
    rng: u64,
    /// Idle readback counter when energetic_px == 0 so we can turn off pore readback when empty.
    empty_reads: u32,
    pub stats: Stats,
}

impl Explosives {
    pub(crate) fn new(table: &Table) -> Explosives {
        Explosives {
            ids: Ids::from_table(table),
            w: 0,
            h: 0,
            armed: false,
            cells: Vec::new(),
            list: Vec::new(),
            hot_c: Vec::new(),
            hot_list: Vec::new(),
            consumed_tick: Vec::new(),
            recent_blasts: Vec::new(),
            cw: 0,
            ch: 0,
            nitro_peak_v: Vec::new(),
            nitro_peak_age: Vec::new(),
            burning_gp: HashMap::new(),
            burning_th: HashMap::new(),
            melt_dose: HashMap::new(),
            sparks: Vec::new(),
            pulses: Vec::new(),
            heaves: Vec::new(),
            fx: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
            empty_reads: 0,
            stats: Stats::default(),
        }
    }

    pub(crate) fn resize(&mut self, w: i32, h: i32) {
        self.w = w.max(0);
        self.h = h.max(0);
        let n = (self.w * self.h) as usize;
        self.cells.clear();
        self.cells.resize(n, EnergeticCell::default());
        self.hot_c.clear();
        self.hot_c.resize(n, 0);
        self.consumed_tick.clear();
        self.consumed_tick.resize(n, 0);
        self.cw = (self.w + 3) / 4;
        self.ch = (self.h + 3) / 4;
        let cn = (self.cw * self.ch) as usize;
        self.nitro_peak_v.clear();
        self.nitro_peak_v.resize(cn, 0.0);
        self.nitro_peak_age.clear();
        self.nitro_peak_age.resize(cn, 0);
        self.clear_runtime();
    }

    pub(crate) fn clear_runtime(&mut self) {
        self.list.clear();
        self.hot_list.clear();
        self.burning_gp.clear();
        self.burning_th.clear();
        self.melt_dose.clear();
        self.sparks.clear();
        self.pulses.clear();
        self.heaves.clear();
        self.fx.clear();
        self.recent_blasts.clear();
        self.cells.fill(EnergeticCell::default());
        self.hot_c.fill(0);
        self.consumed_tick.fill(0);
        self.nitro_peak_v.fill(0.0);
        self.nitro_peak_age.fill(0);
        self.empty_reads = 0;
        self.stats = Stats::default();
        self.armed = false;
    }

    pub(crate) fn arm_if_energetic(&mut self, mat: u16) {
        if self.ids.is_energetic(mat) {
            self.armed = true;
            self.empty_reads = 0;
        }
    }

    pub(crate) fn has_active_work(&self) -> bool {
        !self.sparks.is_empty() || !self.pulses.is_empty() || !self.heaves.is_empty() || !self.burning_gp.is_empty() || !self.burning_th.is_empty()
    }

    pub(crate) fn busy(&self) -> bool {
        self.armed || self.has_active_work() || !self.fx.is_empty()
    }

    #[inline]
    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { Some((y * self.w + x) as usize) } else { None }
    }

    fn next_f32(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 40) as f32) * (1.0 / ((1u32 << 24) as f32))
    }

    /// Folds the GPU particle + heat/pore readback into the energetic grid.
    pub(crate) fn ingest_readback(
        &mut self,
        copy_tick: u64,
        s: f32,
        table: &Table,
        parts: &[[f32; 4]],
        materials: &[(u16, u8)],
        states: Option<&[(f32, u32)]>,
    ) {
        if self.w <= 0 || self.h <= 0 {
            return;
        }
        // Clear previous energetic & hot pixels in O(prev_count) instead of zeroing the entire screen.
        for &(x, y) in &self.list {
            if let Some(i) = self.idx(x, y) {
                self.cells[i] = EnergeticCell::default();
            }
        }
        self.list.clear();
        for &(x, y) in &self.hot_list {
            if let Some(i) = self.idx(x, y) {
                self.hot_c[i] = 0;
            }
        }
        self.hot_list.clear();

        // Age coarse nitro speed map.
        for (v, age) in self.nitro_peak_v.iter_mut().zip(self.nitro_peak_age.iter_mut()) {
            if *age > 0 {
                *age -= 1;
                *v *= 0.88;
                if *age == 0 {
                    *v = 0.0;
                }
            }
        }

        let ids = self.ids;
        let mut count = 0u32;
        for (i, (p, &(mat, _))) in parts.iter().zip(materials).enumerate() {
            let x = (p[0] / s).floor() as i32;
            let y = (p[1] / s).floor() as i32;
            let Some(gi) = self.idx(x, y) else { continue };

            if !ids.is_energetic(mat) {
                // Record hot non-energetic particles (lava, molten glass, fire-heated matter) for direct contact ignition.
                let temp_c = if let Some(st) = states.and_then(|v| v.get(i)) {
                    table.get(MaterialId(mat)).map_or(20.0, |m| m.temperature_at(st.0))
                } else {
                    table.get(MaterialId(mat)).map_or(20.0, |m| m.temperature_c)
                };
                if temp_c >= 180.0 {
                    let tc = temp_c.min(4000.0) as u16;
                    if self.hot_c[gi] == 0 {
                        self.hot_list.push((x, y));
                    }
                    if tc > self.hot_c[gi] {
                        self.hot_c[gi] = tc;
                    }
                }
                continue;
            }
            // Guard against stale async readbacks re-introducing pixels already consumed by a blast/burn.
            if self.consumed_tick[gi] > 0 && copy_tick <= self.consumed_tick[gi] + 6 {
                continue;
            }
            let (temp_c, wet) = if let Some(st) = states.and_then(|v| v.get(i)) {
                let t = table.get(MaterialId(mat)).map_or(20.0, |m| m.temperature_at(st.0));
                let w = mat == ids.gunpowder && (st.1 & 0x00ff_ffff) >= GP_WET_UNITS;
                (t, w)
            } else {
                (20.0, false)
            };

            let cell = &mut self.cells[gi];
            if cell.mat == 0 {
                self.list.push((x, y));
                *cell = EnergeticCell { mat, temp_c, vx: p[2], vy: p[3], wet };
            } else {
                // Keep hottest / fastest reading when multiple particles share a pixel.
                if temp_c > cell.temp_c {
                    cell.temp_c = temp_c;
                }
                if p[2].hypot(p[3]) > cell.vx.hypot(cell.vy) {
                    cell.vx = p[2];
                    cell.vy = p[3];
                }
                cell.wet |= wet;
            }
            count += 1;
        }
        self.stats.energetic_px = count;
        if count > 0 {
            self.armed = true;
            self.empty_reads = 0;
        } else if !self.has_active_work() {
            self.empty_reads = self.empty_reads.saturating_add(1);
            // After ~20 readbacks (~0.5 s) with zero energetic pixels and no active work, disarm to save readback bandwidth.
            if self.empty_reads > 20 {
                self.armed = false;
            }
        }
    }

    fn mark_consumed(&mut self, x: i32, y: i32, tick: u64, dilate: bool) {
        let r = if dilate { 1 } else { 0 };
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(i) = self.idx(x + dx, y + dy) {
                    self.consumed_tick[i] = self.consumed_tick[i].max(tick);
                    if dx == 0 && dy == 0 {
                        self.cells[i] = EnergeticCell::default();
                    }
                }
            }
        }
    }

    /// Collects connected pixels of `target_mat` (optionally requiring dry) within `max_radius` of `(sx, sy)`,
    /// up to `cap` pixels, returning them sorted by row for horizontal-run erase merging.
    fn collect_cluster(&self, sx: i32, sy: i32, target_mat: u16, require_dry: bool, max_radius: i32, cap: usize) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut q = VecDeque::new();
        let r2 = max_radius * max_radius;
        // Seed from 3x3 around (sx, sy) so a trigger right next to a blob finds it.
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (nx, ny) = (sx + dx, sy + dy);
                if let Some(gi) = self.idx(nx, ny) {
                    let c = self.cells[gi];
                    if c.mat == target_mat && (!require_dry || !c.wet) && seen.insert((nx, ny)) {
                        q.push_back((nx, ny));
                    }
                }
            }
        }
        while let Some((x, y)) = q.pop_front() {
            out.push((x, y));
            if out.len() >= cap {
                break;
            }
            for dy in -2..=2 {
                for dx in -2..=2 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if (nx - sx) * (nx - sx) + (ny - sy) * (ny - sy) > r2 {
                        continue;
                    }
                    if let Some(gi) = self.idx(nx, ny) {
                        let c = self.cells[gi];
                        if c.mat == target_mat && (!require_dry || !c.wet) && seen.insert((nx, ny)) {
                            q.push_back((nx, ny));
                        }
                    }
                }
            }
        }
        out
    }

    /// Queues contiguous runs of one energetic material. Returns the pixels accepted before the GPU edit limit.
    /// When `dilate` is true (liquid nitro), expands the material-filtered GPU erase rect by 1 px so moving
    /// droplets that drifted between the async readback and GPU erase are cleanly consumed without touching water.
    fn erase_cluster(&mut self, world: &mut World<'_>, mut pixels: Vec<(i32, i32)>, material: u16, tick: u64, dilate: bool) -> Vec<(i32, i32)> {
        pixels.sort_unstable_by_key(|&(x, y)| (y, x));
        pixels.dedup();
        let pad = if dilate { 1 } else { 0 };
        let mut accepted = 0;
        for run in pixels.chunk_by(|a, b| a.1 == b.1 && a.0 + 1 == b.0) {
            let (x, y) = run[0];
            let x0 = (x - pad).max(0);
            let y0 = (y - pad).max(0);
            let x1 = (x + run.len() as i32 + pad).min(self.w);
            let y1 = (y + 1 + pad).min(self.h);
            if !world.live.erase_material(x0, y0, x1, y1, material) {
                break;
            }
            for &(x, y) in run {
                self.mark_consumed(x, y, tick, dilate);
                world.vacate_material(x, y, material);
            }
            accepted += run.len();
        }
        pixels.truncate(accepted);
        pixels
    }

    /// Measures how confined `(x, y)` is (0.0 = wide open air, 1.0 = completely enclosed by walls or deep overburden).
    fn confinement(&self, world: &World<'_>, x: i32, y: i32) -> f32 {
        const DIRS: usize = 12;
        let mut blocked = 0u32;
        for i in 0..DIRS {
            let a = (i as f32) * std::f32::consts::TAU / (DIRS as f32);
            let (dx, dy) = (a.cos(), a.sin());
            let mut dense_steps = 0u32;
            let mut hit_wall = false;
            for step in 2..=11 {
                let px = (x as f32 + dx * step as f32).round() as i32;
                let py = (y as f32 + dy * step as f32).round() as i32;
                if px < 0 || py < 0 || px >= self.w || py >= self.h {
                    hit_wall = true;
                    break;
                }
                let c = world.at(px, py);
                if c.kind == Kind::Ground {
                    hit_wall = true;
                    break;
                }
                if c.kind != Kind::Empty && c.material != self.ids.gunpowder {
                    dense_steps += 1;
                    if dense_steps >= 5 {
                        hit_wall = true;
                        break;
                    }
                }
            }
            if hit_wall {
                blocked += 1;
            }
        }
        blocked as f32 / DIRS as f32
    }

    /// Simple line-of-sight check: returns false if blocked by unbreakable ground (steel) or thick solid ground (> 4 px).
    fn has_shock_los(&self, world: &World<'_>, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let dist = dx.hypot(dy);
        if dist < 1.5 {
            return true;
        }
        let steps = (dist as i32).min(120);
        let mut solid_px = 0i32;
        for k in 1..steps {
            let t = k as f32 / steps as f32;
            let px = (x0 + dx * t).floor() as i32;
            let py = (y0 + dy * t).floor() as i32;
            let ground = world.ground_material(px, py);
            if ground != 0 {
                if ground == self.ids.steel {
                    return false;
                }
                solid_px += 1;
                if solid_px > 7 {
                    return false;
                }
            }
        }
        true
    }

    /// Executes a mass-scaled 3D-equivalent detonation using `jp_play::blast::detonate` + `Heave` + Zone 2 effects.
    fn detonate_cluster(&mut self, world: &mut World<'_>, vessels: &mut crate::vessels::Vessels, kind: BlastKind, pixels: Vec<(i32, i32)>, tick: u64, dt: f32) {
        let material = match kind {
            BlastKind::Nitro => self.ids.nitro,
            BlastKind::C4 => self.ids.c4,
            BlastKind::Gunpowder => self.ids.gunpowder,
        };
        let next = pixels.first().copied();
        let n = pixels.len();
        let pixels = self.erase_cluster(world, pixels, material, tick, kind == BlastKind::Nitro);
        if pixels.len() < n
            && let Some((x, y)) = next
        {
            self.pulses.push(SympatheticPulse { x: x as f32 + 0.5, y: y as f32 + 0.5, radius_px: 32.0, delay_ticks: 1 });
        }
        if kind == BlastKind::Gunpowder {
            for p in &pixels {
                self.burning_gp.remove(p);
            }
        }
        if pixels.is_empty() {
            return;
        }
        let n = pixels.len() as f32;
        let (mut sx, mut sy) = (0.0f32, 0.0f32);
        for &(x, y) in &pixels {
            sx += x as f32 + 0.5;
            sy += y as f32 + 0.5;
        }
        let cx = sx / n;
        let cy = sy / n;

        // Stray 1-2 px droplets or pixels inside a very recent blast's core just flash & vanish cleanly without re-blasting.
        let too_recent = self.recent_blasts.iter().any(|&(bx, by, bt)| tick.saturating_sub(bt) < 12 && (bx - cx).hypot(by - cy) < 18.0);
        if pixels.len() < 3 || too_recent {
            self.fx.extend_from_slice(&[FX_FUSE_SPARK, cx, cy, 4.0, 1.0, 0.0]);
            return;
        }
        self.recent_blasts.push((cx, cy, tick));

        // Resolution-invariant 3D sphere equivalent mass: V_3d = (4 / (3 sqrt(pi))) * N^(3/2) * s^3.
        let s = world.pixel_m();
        let vol_3d = 0.752_252_8 * n.powf(1.5) * s * s * s;
        let (rho, re, w_min, w_max) = match kind {
            BlastKind::Gunpowder => (1000.0f32, 0.55f32, 0.018f32, 8.0f32),
            BlastKind::Nitro => (1600.0f32, 1.50f32, 0.030f32, 14.0f32),
            BlastKind::C4 => (1650.0f32, 1.34f32, 0.045f32, 16.0f32),
        };
        let w_kg = (vol_3d * rho * re).clamp(w_min, w_max);

        let row = kind.row();
        let (mut blast, heave) = blast::detonate(world, &row, (cx, cy), w_kg, dt);
        if !world.sim.bodies.is_empty() {
            blast::push_with(world, (cx, cy), w_kg, blast.air_j, &mut blast, World::blast_body_impulse);
        }

        if heave.reach_px() > 0.5 {
            self.heaves.push(heave);
        }
        self.finish_blast(world, vessels, [cx, cy], w_kg, &blast, kind.variant());
        match kind {
            BlastKind::Gunpowder => self.stats.gunpowder_blasts += 1,
            BlastKind::Nitro => self.stats.nitro_blasts += 1,
            BlastKind::C4 => self.stats.c4_blasts += 1,
        }
    }

    pub(crate) fn player_row() -> Row {
        BlastKind::C4.row()
    }

    /// Flight has already spent the fragment budget and stepped the crater once.
    pub(crate) fn player_blast(&mut self, world: &mut World<'_>, vessels: &mut crate::vessels::Vessels, at: [f32; 2], kg: f32, blast: &blast::Blast) {
        self.stats.player_blasts += 1;
        self.finish_blast(world, vessels, at, kg, blast, BlastKind::C4.variant());
    }

    fn finish_blast(
        &mut self,
        world: &mut World<'_>,
        vessels: &mut crate::vessels::Vessels,
        [cx, cy]: [f32; 2],
        w_kg: f32,
        blast: &blast::Blast,
        variant: f32,
    ) {
        let s = world.pixel_m();
        let reach_px = (blast.reach_m / s).max((w_kg.cbrt() * 0.28 / s).clamp(5.0, 44.0));
        if !world.sim.bodies.is_empty() {
            vessels.shatter_bodies_in_blast(world, cx, cy, reach_px, w_kg);
        }

        // 1. Fireball puff + hot ignition flash into the air grid (with DDA wall occlusion).
        if blast.puff[2] > 0.0 {
            let p = blast.puff;
            // Boost fireball heat slightly so the thermal glow in airview reads vividly.
            world.live.puff(p[0] * s, p[1] * s, p[2], p[3], p[4] * 1.35);
        }
        world.live.light_world(cx, cy, (reach_px * 0.55).clamp(3.0, 12.0));

        // 3. Zone 2A: Shockwave compaction halo (ADR 0102 `Part.r` hook) on nearby snow/sand/soil/gravel/flour!
        self.apply_shock_compaction(world, cx, cy, reach_px, w_kg);

        // 4. Zone 2B: Brittle pressure spalling (glass, ice, plaster, exposed thin brick/concrete) + underwater shock geyser!
        self.apply_pressure_spall_and_splash(world, cx, cy, reach_px, w_kg);

        // 5. Sympathetic detonation shockwave (2-tick delay -> crisp chain-reaction ripple).
        let shock_r = (reach_px * 2.5).clamp(16.0, 96.0);
        self.pulses.push(SympatheticPulse { x: cx, y: cy, radius_px: shock_r, delay_ticks: 2 });

        // 6. Visual FX event for HDR core flash, expanding shockwave ring, ballistic sparks & camera micro-shake.
        self.fx.extend_from_slice(&[FX_BLAST, cx, cy, reach_px, w_kg.cbrt(), variant]);

        self.stats.blasts += 1;
    }

    /// Tiles a radial compaction halo (`0.8 * R .. 2.4 * R`) into coarse `5x5 px` `compact_shock` rects.
    fn apply_shock_compaction(&mut self, world: &mut World<'_>, cx: f32, cy: f32, reach_px: f32, w_kg: f32) {
        let r_in = (reach_px * 0.75).max(3.0);
        let r_out = (reach_px * 2.35).clamp(12.0, 72.0);
        let r_in2 = r_in * r_in;
        let r_out2 = r_out * r_out;
        let step = 5i32;
        let x0 = ((cx - r_out).floor() as i32).max(0);
        let x1 = ((cx + r_out).ceil() as i32).min(self.w - 1);
        let y0 = ((cy - r_out).floor() as i32).max(0);
        let y1 = ((cy + r_out).ceil() as i32).min(self.h - 1);
        let scale = w_kg.cbrt().clamp(0.45, 1.8);
        let mut by = y0;
        while by <= y1 {
            let my = by as f32 + step as f32 * 0.5;
            let dy = my - cy;
            let dy2 = dy * dy;
            let mut bx = x0;
            while bx <= x1 {
                let mx = bx as f32 + step as f32 * 0.5;
                let dx = mx - cx;
                let d2 = dx * dx + dy2;
                if d2 >= r_in2 && d2 <= r_out2 && world.room() {
                    // Only emit rect if the block actually contains granular matter.
                    let mut has_grain = false;
                    'probe: for py in by..(by + step).min(self.h) {
                        for px in bx..(bx + step).min(self.w) {
                            if world.at(px, py).kind == Kind::Grains {
                                has_grain = true;
                                break 'probe;
                            }
                        }
                    }
                    if has_grain && self.has_shock_los(world, cx, cy, mx, my) {
                        let d = d2.sqrt();
                        let t = 1.0 - (d - r_in) / (r_out - r_in).max(1.0);
                        let frac = (0.35 + 0.65 * t * scale).clamp(0.25, 0.98);
                        let scorch = (t * 10.0).round() as u8;
                        if world.live.compact_shock(bx, by, (bx + step).min(self.w), (by + step).min(self.h), frac, scorch) {
                            self.stats.compacted_rects += 1;
                        }
                    }
                }
                bx += step;
            }
            by += step;
        }
    }

    /// Zone 2B/2C: shatters brittle glass/ice/plaster in the overpressure halo and kicks nearby liquids
    /// radially outward/upward (creating dramatic submerged geysers).
    fn apply_pressure_spall_and_splash(&mut self, world: &mut World<'_>, cx: f32, cy: f32, reach_px: f32, w_kg: f32) {
        let r_out = (reach_px * 2.1).clamp(12.0, 68.0);
        let r_out2 = r_out * r_out;
        let spall_r2 = (reach_px * 1.45) * (reach_px * 1.45);
        let step = 4i32;
        let x0 = ((cx - r_out).floor() as i32).max(0);
        let x1 = ((cx + r_out).ceil() as i32).min(self.w - 1);
        let y0 = ((cy - r_out).floor() as i32).max(0);
        let y1 = ((cy + r_out).ceil() as i32).min(self.h - 1);
        let v_base = (4.2 + 1.8 * w_kg.cbrt()).min(7.5);
        let mut spall_fx = 0u32;

        let mut by = y0;
        while by <= y1 {
            let my = by as f32 + step as f32 * 0.5;
            let dy = my - cy;
            let dy2 = dy * dy;
            let mut bx = x0;
            while bx <= x1 {
                let mx = bx as f32 + step as f32 * 0.5;
                let dx = mx - cx;
                let d2 = dx * dx + dy2;
                if d2 >= 2.25 && d2 <= r_out2 && world.room() {
                    let check_ground = d2 <= spall_r2;
                    let mut has_brittle = false;
                    let mut has_liquid = false;
                    let mut brittle_ground: Option<(i32, i32)> = None;
                    for py in by..(by + step).min(self.h) {
                        for px in bx..(bx + step).min(self.w) {
                            let c = world.at(px, py);
                            if c.kind == Kind::Liquid {
                                has_liquid = true;
                            } else if c.material == self.ids.glass || c.material == self.ids.ice {
                                has_brittle = true;
                            } else if check_ground
                                && c.kind == Kind::Ground
                                && (c.material == self.ids.plaster || c.material == self.ids.brick)
                                && brittle_ground.is_none()
                            {
                                brittle_ground = Some((px, py));
                            }
                        }
                    }

                    if (has_brittle || has_liquid || brittle_ground.is_some()) && self.has_shock_los(world, cx, cy, mx, my) {
                        let d = d2.sqrt();
                        let falloff = (1.0 - d / r_out).powf(0.85);
                        let ux = dx / d;
                        let uy = dy / d;
                        if has_brittle {
                            let v = v_base * (0.45 + 0.55 * falloff);
                            world.live.impulse(bx, by, (bx + step).min(self.w), (by + step).min(self.h), ux * v, (uy + 0.25) * v, 4);
                            self.stats.spalled_px += 1;
                            if spall_fx < 8 {
                                self.fx.extend_from_slice(&[FX_SPALL, mx, my, 4.0, falloff, 0.0]);
                                spall_fx += 1;
                            }
                        } else if has_liquid {
                            // Bias submerged shock impulse slightly upward so underwater blasts erupt in tall geysers.
                            let v = v_base * (0.35 + 0.65 * falloff);
                            world.live.impulse(bx, by, (bx + step).min(self.w), (by + step).min(self.h), ux * v * 0.9, (uy + 0.45).min(1.0) * v, 0);
                        }
                        if let Some((gx, gy)) = brittle_ground {
                            let key = world.cell_of(gx, gy);
                            let pixels: Vec<(i32, i32)> = (0..4)
                                .map(|k| (key.0 + k % 2, key.1 + k / 2))
                                .filter(|&(px, py)| {
                                    let c = world.at(px, py);
                                    c.kind == Kind::Ground && (c.material == self.ids.plaster || c.material == self.ids.brick)
                                })
                                .collect();
                            if !pixels.is_empty() {
                                let debris: Vec<_> =
                                    pixels.iter().map(|&(px, py)| (px, py, world.props(world.at(px, py).material).and_then(|p| p.debris))).collect();
                                world.break_cell(key, &pixels);
                                let v = v_base * 0.6 * falloff;
                                for (px, py, dmat) in debris {
                                    if let Some(dm) = dmat {
                                        world.place(px as f32 + 0.5, py as f32 + 0.5, [ux * v, (uy + 0.2) * v], dm);
                                    }
                                }
                                self.stats.spalled_px += pixels.len() as u32;
                            }
                        }
                    }
                }
                bx += step;
            }
            by += step;
        }
    }

    /// One tick of energetic materials: sparks, sympathetic shockwaves, nitro impact/heat, gunpowder fuse/confinement,
    /// thermite burning & steel melting, and active crater heaves.
    pub(crate) fn step(&mut self, world: &mut World<'_>, vessels: &mut crate::vessels::Vessels, tick: u64, dt: f32) {
        if !self.busy() || self.w <= 0 || self.h <= 0 {
            return;
        }
        let ids = self.ids;

        // 1. Step active crater heaves smoothly (calm-speed bounded) and prune expired recent-blast deduplicators.
        self.heaves.retain_mut(|h| !h.step(world));
        self.recent_blasts.retain(|&(_, _, bt)| tick.saturating_sub(bt) < 14);

        // 2. Process Spark / Detonator tool events.
        let mut nitro_seeds: Vec<(i32, i32)> = Vec::new();
        let mut c4_seeds: Vec<(i32, i32)> = Vec::new();
        let mut gp_ignite: Vec<(i32, i32)> = Vec::new();
        let mut th_ignite: Vec<(i32, i32)> = Vec::new();

        let sparks = std::mem::take(&mut self.sparks);
        for sp in sparks {
            world.live.light_world(sp.x, sp.y, sp.r_px.max(2.5));
            world.live.warm_world(sp.x, sp.y, sp.r_px.max(3.5), 1.0);
            let s = world.pixel_m();
            world.live.puff(sp.x * s, sp.y * s, (sp.r_px * 1.4).max(3.0) * s, 0.0008, 1800.0);
            self.fx.extend_from_slice(&[FX_SPARK_TOOL, sp.x, sp.y, sp.r_px, 1.0, 0.0]);

            let r = (sp.r_px + 3.5).ceil() as i32;
            let r2 = (sp.r_px + 3.5) * (sp.r_px + 3.5);
            let (cx, cy) = (sp.x.floor() as i32, sp.y.floor() as i32);
            for dy in -r..=r {
                for dx in -r..=r {
                    if (dx * dx + dy * dy) as f32 > r2 {
                        continue;
                    }
                    let (px, py) = (cx + dx, cy + dy);
                    let Some(gi) = self.idx(px, py) else { continue };
                    let c = self.cells[gi];
                    if c.mat == 0 {
                        continue;
                    }
                    if c.mat == ids.c4 {
                        c4_seeds.push((px, py));
                    } else if c.mat == ids.nitro {
                        nitro_seeds.push((px, py));
                    } else if c.mat == ids.gunpowder {
                        if c.wet {
                            self.stats.wet_blocked += 1;
                        } else {
                            gp_ignite.push((px, py));
                        }
                    } else if c.mat == ids.thermite {
                        th_ignite.push((px, py));
                    }
                }
            }
        }

        // 3. Process delayed sympathetic detonation pulses.
        let mut ready_pulses = Vec::new();
        self.pulses.retain_mut(|p| {
            if p.delay_ticks == 0 {
                ready_pulses.push(*p);
                false
            } else {
                p.delay_ticks -= 1;
                true
            }
        });
        for p in ready_pulses {
            let r2 = p.radius_px * p.radius_px;
            // Scan energetic list (usually hundreds/few thousand px — super fast!).
            for &(px, py) in &self.list {
                let dx = px as f32 + 0.5 - p.x;
                let dy = py as f32 + 0.5 - p.y;
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                let Some(gi) = self.idx(px, py) else { continue };
                let c = self.cells[gi];
                if c.mat == 0 {
                    continue;
                }
                if !self.has_shock_los(world, p.x, p.y, px as f32 + 0.5, py as f32 + 0.5) {
                    continue;
                }
                if c.mat == ids.nitro {
                    nitro_seeds.push((px, py));
                } else if c.mat == ids.c4 {
                    c4_seeds.push((px, py));
                } else if c.mat == ids.gunpowder && !c.wet {
                    gp_ignite.push((px, py));
                } else if c.mat == ids.thermite && dx * dx + dy * dy < r2 * 0.25 {
                    th_ignite.push((px, py));
                }
            }
        }

        // 4. Scan energetic particles for thermal & shock triggers.
        // Cache moving rigid body positions/speeds for nitro impact check (`pose.x_m, pose.y_m` is already the body's COM).
        let fast_bodies: Vec<(f32, f32, f32)> = {
            let s = world.pixel_m();
            world
                .sim
                .bodies
                .iter()
                .filter_map(|(b, pose)| {
                    let spd = pose.vx_m_s.hypot(pose.vy_m_s);
                    if spd >= 1.8 {
                        let rad = b.mask.w.max(b.mask.h) as f32 * 0.65 + 2.5;
                        Some((pose.x_m / s, pose.y_m / s, rad))
                    } else {
                        None
                    }
                })
                .collect()
        };

        let list_len = self.list.len();
        for li in 0..list_len {
            let (px, py) = self.list[li];
            let Some(gi) = self.idx(px, py) else { continue };
            let c = self.cells[gi];
            if c.mat == 0 {
                continue;
            }
            // Max temperature of any adjacent hot non-energetic particle (lava, molten glass, heated matter) in 5x5.
            let mut max_hot = 0u16;
            if !self.hot_list.is_empty() {
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        if let Some(hi) = self.idx(px + dx, py + dy) {
                            max_hot = max_hot.max(self.hot_c[hi]);
                        }
                    }
                }
            }
            if c.mat == ids.nitro {
                let spd = c.vx.hypot(c.vy);
                // Thermal detonation (> 165 C or direct contact with hot matter >= 220 C).
                if c.temp_c >= 165.0 || max_hot >= 220 {
                    nitro_seeds.push((px, py));
                    continue;
                }
                // Rigid body slam check.
                let hit_body = fast_bodies.iter().any(|&(bx, by, br)| (px as f32 - bx).hypot(py as f32 - by) <= br);
                if hit_body {
                    nitro_seeds.push((px, py));
                    continue;
                }
                // Check recent fast nitro in 3x3 coarse cells for sudden deceleration.
                let (cx, cy) = (px / 4, py / 4);
                let mut peak = 0.0f32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (cx + dx, cy + dy);
                        if nx >= 0 && ny >= 0 && nx < self.cw && ny < self.ch {
                            peak = peak.max(self.nitro_peak_v[(ny * self.cw + nx) as usize]);
                        }
                    }
                }
                // Impact shock: short-circuit before touching world terrain when nitro is calm (huge speedup on calm pools).
                if peak >= 5.2 || spd >= 5.6 {
                    let near_ground = world.ground_material(px, py - 1) != 0
                        || world.ground_material(px, py - 2) != 0
                        || world.ground_material(px - 1, py) != 0
                        || world.ground_material(px + 1, py) != 0
                        || world.ground_material(px, py + 1) != 0;
                    let decel_shock = near_ground && peak >= 5.2 && (peak - spd) >= 3.4;
                    let wall_slam = near_ground && spd >= 5.6;
                    let extreme_splash = spd >= 6.8 && {
                        let c2 = world.at(px, py - 2);
                        c2.kind != Kind::Empty && c2.material != ids.nitro
                    };
                    if decel_shock || wall_slam || extreme_splash {
                        nitro_seeds.push((px, py));
                        continue;
                    }
                }
                if spd >= 4.5 && cx >= 0 && cy >= 0 && cx < self.cw && cy < self.ch {
                    let ci = (cy * self.cw + cx) as usize;
                    if spd > self.nitro_peak_v[ci] {
                        self.nitro_peak_v[ci] = spd;
                    }
                    self.nitro_peak_age[ci] = 7;
                }
            } else if c.mat == ids.gunpowder {
                if c.temp_c >= 220.0 || max_hot >= 280 {
                    if c.wet {
                        self.stats.wet_blocked += 1;
                    } else {
                        gp_ignite.push((px, py));
                    }
                }
            } else if c.mat == ids.thermite {
                // Thermite needs high activation heat (lava at 1150 C, molten glass at 1800 C, intense heat, or Spark;
                // immune to boiling water or mild warmth).
                if c.temp_c >= 520.0 || max_hot >= 900 {
                    th_ignite.push((px, py));
                }
            }
            // Note: C4 intentionally ignores thermal (< 1500 C) and impact triggers!
        }

        // 5. Detonate triggered Nitroglycerin clusters (cap at 2 clusters per tick for smooth 120 fps cascades).
        let mut blasts_this_tick = 0u32;
        for (sx, sy) in nitro_seeds {
            if blasts_this_tick >= 2 {
                self.pulses.push(SympatheticPulse { x: sx as f32 + 0.5, y: sy as f32 + 0.5, radius_px: 18.0, delay_ticks: 1 });
                break;
            }
            let Some(gi) = self.idx(sx, sy) else { continue };
            if self.cells[gi].mat != ids.nitro {
                continue;
            }
            let cluster = self.collect_cluster(sx, sy, ids.nitro, false, 28, 1200);
            if !cluster.is_empty() {
                self.detonate_cluster(world, vessels, BlastKind::Nitro, cluster, tick, dt);
                blasts_this_tick += 1;
            }
        }

        // 6. Detonate triggered C4 clusters.
        for (sx, sy) in c4_seeds {
            if blasts_this_tick >= 3 {
                self.pulses.push(SympatheticPulse { x: sx as f32 + 0.5, y: sy as f32 + 0.5, radius_px: 18.0, delay_ticks: 1 });
                break;
            }
            let Some(gi) = self.idx(sx, sy) else { continue };
            if self.cells[gi].mat != ids.c4 {
                continue;
            }
            let cluster = self.collect_cluster(sx, sy, ids.c4, false, 28, 1200);
            if !cluster.is_empty() {
                self.detonate_cluster(world, vessels, BlastKind::C4, cluster, tick, dt);
                blasts_this_tick += 1;
            }
        }

        // 7. Gunpowder: ignite new dry pixels -> confined blast (including inside sealed vessels!) OR open-air burning fuse!
        for (sx, sy) in gp_ignite {
            let Some(gi) = self.idx(sx, sy) else { continue };
            let c = self.cells[gi];
            if c.mat != ids.gunpowder || c.wet {
                continue;
            }
            // Check confinement: sealed inside a vessel cavity OR buried/tamped inside walls -> pressure burst!
            if blasts_this_tick < 3 && (vessels.in_sealed_cavity(world.sim, sx, sy) || self.confinement(world, sx, sy) >= 0.65) {
                let cluster = self.collect_cluster(sx, sy, ids.gunpowder, true, 24, 900);
                if cluster.len() >= 6 {
                    self.detonate_cluster(world, vessels, BlastKind::Gunpowder, cluster, tick, dt);
                    blasts_this_tick += 1;
                    continue;
                }
            }
            self.burning_gp.entry((sx, sy)).or_insert(0.055);
        }

        // Step burning gunpowder fuse pixels.
        if !self.burning_gp.is_empty() {
            let mut next_gp: Vec<(i32, i32)> = Vec::new();
            let mut finished_gp: Vec<(i32, i32)> = Vec::new();
            let mut puffs = 0u32;
            let mut spark_fx = 0u32;
            let s = world.pixel_m();

            let keys: Vec<(i32, i32)> = self.burning_gp.keys().copied().collect();
            for (x, y) in keys {
                let rem = match self.burning_gp.get_mut(&(x, y)) {
                    Some(r) => {
                        *r -= dt;
                        *r
                    }
                    None => continue,
                };
                // Spread to dry neighbouring gunpowder (~60 px/s crisp fuse speed) and ignite adjacent nitro/thermite.
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        if dx == 0 && dy == 0 || dx * dx + dy * dy > 5 {
                            continue;
                        }
                        let (nx, ny) = (x + dx, y + dy);
                        let Some(gi) = self.idx(nx, ny) else { continue };
                        let nc = self.cells[gi];
                        if nc.mat == ids.gunpowder {
                            if nc.wet {
                                self.stats.wet_blocked += 1;
                            } else if !self.burning_gp.contains_key(&(nx, ny)) {
                                next_gp.push((nx, ny));
                            }
                        } else if nc.mat == ids.nitro {
                            // Fuse reaches nitro -> BOOM!
                            self.pulses.push(SympatheticPulse { x: nx as f32 + 0.5, y: ny as f32 + 0.5, radius_px: 5.0, delay_ticks: 0 });
                        } else if nc.mat == ids.thermite && !self.burning_th.contains_key(&(nx, ny)) {
                            // Hot black powder sparks can light thermite if in direct contact.
                            th_ignite.push((nx, ny));
                        }
                    }
                }
                if puffs < 2 && self.next_f32() < 0.35 {
                    world.live.puff((x as f32 + 0.5) * s, (y as f32 + 0.5) * s, 3.0 * s, 0.0025, 3200.0);
                    world.live.light_world(x as f32 + 0.5, y as f32 + 0.5, 2.5);
                    puffs += 1;
                }
                if spark_fx < 8 && self.next_f32() < 0.45 {
                    self.fx.extend_from_slice(&[FX_FUSE_SPARK, x as f32 + 0.5, y as f32 + 0.5, 2.5, 1.0, 0.0]);
                    spark_fx += 1;
                }
                if rem <= 0.0 {
                    finished_gp.push((x, y));
                }
            }
            let consumed = self.erase_cluster(world, finished_gp, ids.gunpowder, tick, false);
            self.stats.fuse_burned += consumed.len() as u32;
            for pt in consumed {
                self.burning_gp.remove(&pt);
            }
            // Add newly spread fuse pixels — checking if the fuse just reached a confined charge!
            for (nx, ny) in next_gp {
                let Some(gi) = self.idx(nx, ny) else { continue };
                if self.cells[gi].mat != ids.gunpowder || self.cells[gi].wet {
                    continue;
                }
                if blasts_this_tick < 3 && (vessels.in_sealed_cavity(world.sim, nx, ny) || self.confinement(world, nx, ny) >= 0.65) {
                    let cluster = self.collect_cluster(nx, ny, ids.gunpowder, true, 24, 900);
                    if cluster.len() >= 6 {
                        self.detonate_cluster(world, vessels, BlastKind::Gunpowder, cluster, tick, dt);
                        blasts_this_tick += 1;
                        continue;
                    }
                }
                self.burning_gp.entry((nx, ny)).or_insert(0.055);
            }
        }

        // 8. Thermite: intense non-explosive white-hot burn -> melts steel/concrete/rock into molten slag!
        for (sx, sy) in th_ignite {
            let Some(gi) = self.idx(sx, sy) else { continue };
            if self.cells[gi].mat == ids.thermite {
                let dur = 0.48 + 0.22 * self.next_f32();
                self.burning_th.entry((sx, sy)).or_insert(dur);
            }
        }

        if !self.burning_th.is_empty() {
            let mut next_th: Vec<(i32, i32)> = Vec::new();
            let mut finished_th: Vec<(i32, i32)> = Vec::new();
            let mut warm_spots = 0u32;
            let mut spark_fx = 0u32;
            let s = world.pixel_m();

            let keys: Vec<(i32, i32)> = self.burning_th.keys().copied().collect();
            for (x, y) in keys {
                let rem = match self.burning_th.get_mut(&(x, y)) {
                    Some(r) => {
                        *r -= dt;
                        *r
                    }
                    None => continue,
                };

                // Spread slowly across touching thermite + heat solid ground directly below/beside!
                for dy in -3..=2 {
                    for dx in -2..=2 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= self.w || ny >= self.h {
                            continue;
                        }
                        let dist2 = dx * dx + dy * dy;
                        if dist2 <= 3
                            && let Some(gi) = self.idx(nx, ny)
                        {
                            let nc = self.cells[gi];
                            if nc.mat == ids.thermite && !self.burning_th.contains_key(&(nx, ny)) && self.next_f32() < 0.25 {
                                next_th.push((nx, ny));
                            } else if nc.mat == ids.gunpowder && !nc.wet {
                                self.burning_gp.entry((nx, ny)).or_insert(0.05);
                            } else if nc.mat == ids.nitro {
                                self.pulses.push(SympatheticPulse { x: nx as f32 + 0.5, y: ny as f32 + 0.5, radius_px: 5.0, delay_ticks: 0 });
                            }
                        }
                        // Thermal erosion of solid ground (especially downward through steel beams!).
                        if dist2 <= 9 {
                            let c = world.at(nx, ny);
                            if c.kind == Kind::Ground && !world.protected_ground(nx, ny) {
                                let gravity_bias = if dy < 0 {
                                    2.4
                                } else if dy == 0 {
                                    1.0
                                } else {
                                    0.4
                                };
                                let flux = dt * gravity_bias / (dist2 as f32).sqrt();
                                *self.melt_dose.entry((nx, ny)).or_insert(0.0) += flux;
                            }
                        }
                    }
                }

                if warm_spots < 3 && self.next_f32() < 0.45 {
                    world.live.warm_world(x as f32 + 0.5, y as f32 + 0.5, 4.5, 1.0);
                    world.live.light_world(x as f32 + 0.5, y as f32 + 0.5, 3.0);
                    world.live.puff((x as f32 + 0.5) * s, (y as f32 + 0.5) * s, 3.5 * s, 0.0012, 9000.0);
                    warm_spots += 1;
                }
                if spark_fx < 10 && self.next_f32() < 0.55 {
                    self.fx.extend_from_slice(&[FX_THERMITE_SPARK, x as f32 + 0.5, y as f32 + 0.5, 3.5, 1.0, 0.0]);
                    spark_fx += 1;
                }
                if rem <= 0.0 {
                    finished_th.push((x, y));
                }
            }

            // Melt any solid ground cells whose thermal dose exceeded their melting threshold!
            let mut to_melt: Vec<(i32, i32)> = Vec::new();
            for (&(gx, gy), &dose) in &self.melt_dose {
                let c = world.at(gx, gy);
                if c.kind != Kind::Ground {
                    continue;
                }
                let thresh = if c.material == ids.steel {
                    0.36
                } else if c.material == ids.rock {
                    0.55
                } else if c.material == ids.concrete || c.material == ids.brick {
                    0.32
                } else if c.material == ids.wood || c.material == ids.plaster {
                    0.18
                } else {
                    0.28
                };
                if dose >= thresh {
                    to_melt.push((gx, gy));
                }
            }
            let mut melted_cells: HashSet<(i32, i32)> = HashSet::new();
            for (gx, gy) in to_melt {
                let key = world.cell_of(gx, gy);
                if !melted_cells.insert(key) {
                    continue;
                }
                let pixels: Vec<(i32, i32)> = (0..4)
                    .map(|k| (key.0 + k % 2, key.1 + k / 2))
                    .filter(|&(px, py)| !world.protected_ground(px, py) && world.at(px, py).kind == Kind::Ground)
                    .collect();
                if pixels.is_empty() {
                    continue;
                }
                world.break_cell(key, &pixels);
                for &(px, py) in &pixels {
                    self.melt_dose.remove(&(px, py));
                    self.stats.thermite_melted += 1;
                    // Spawn super-heated molten slag/iron (lava at 2100 C) for ~70% of melted pixels.
                    if ids.lava != 0 && self.next_f32() < 0.72 {
                        let vx = (self.next_f32() - 0.5) * 0.9;
                        let vy = -0.3 - self.next_f32() * 0.6;
                        world.live.place_moving_temp(px as f32 + 0.5, py as f32 + 0.5, vx, vy, ids.lava, 2100.0);
                    }
                }
                self.fx.extend_from_slice(&[FX_THERMITE_SPARK, key.0 as f32 + 1.0, key.1 as f32 + 1.0, 4.5, 1.3, 1.0]);
            }

            // Convert finished thermite pixels into white-hot molten slag (lava at 2200 C)!
            for (x, y) in self.erase_cluster(world, finished_th, ids.thermite, tick, false) {
                self.burning_th.remove(&(x, y));
                if ids.lava != 0 && self.next_f32() < 0.68 {
                    let vx = (self.next_f32() - 0.5) * 1.4;
                    let vy = 0.4 + self.next_f32() * 1.0;
                    world.live.place_moving_temp(x as f32 + 0.5, y as f32 + 0.5, vx, vy, ids.lava, 2200.0);
                }
            }
            for pt in next_th {
                let dur = 0.48 + 0.22 * self.next_f32();
                self.burning_th.entry(pt).or_insert(dur);
            }
        } else if !self.melt_dose.is_empty() {
            // Cool down residual thermal doses when no thermite is burning.
            self.melt_dose.retain(|_, v| {
                *v -= dt * 0.35;
                *v > 0.01
            });
        }

        // Prevent unbounded FX growth if JS doesn't drain while paused.
        if self.fx.len() > 6 * 256 {
            let cut = self.fx.len() - 6 * 256;
            self.fx.drain(..cut);
        }
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Spark / Detonator tool at canvas pixels `(x, y)` (top-left origin), `width_px` world pixels across.
    /// Lights gunpowder fuses & thermite, and triggers C4 & nitroglycerin cleanly without drowning builds in lava.
    pub fn spark(&mut self, x: f32, y: f32, width_px: u32) {
        self.ignite_growth(x, y, width_px);
        let (wx, wy) = self.live.to_world_px(x, y);
        let r_px = (0.5 * width_px.max(2) as f32).clamp(2.0, 28.0);
        self.ignite_entities_world([wx, wy], r_px);
        self.explosives.armed = true;
        self.explosives.empty_reads = 0;
        self.explosives.sparks.push(PendingSpark { x: wx, y: wy, r_px });
    }

    /// Spark directly in world pixels `(wx, wy)` (y up), for scripted tests & probes.
    pub fn spark_world(&mut self, wx: f32, wy: f32, radius_px: f32) {
        self.ignite_entities_world([wx, wy], radius_px.clamp(2.0, 32.0));
        self.explosives.armed = true;
        self.explosives.empty_reads = 0;
        self.explosives.sparks.push(PendingSpark { x: wx, y: wy, r_px: radius_px.clamp(2.0, 32.0) });
    }

    /// True while energetic materials exist in the world or any blast/burn/heave/spark is active.
    pub fn explosives_busy(&self) -> bool {
        self.explosives.busy()
    }

    /// True when the next FX drain has events to send to the viewer.
    pub fn has_explosive_fx(&self) -> bool {
        !self.explosives.fx.is_empty() || self.vessels.has_fx()
    }

    /// Drains queued visual FX events as flat 6-float records: [kind, x_px, y_px, radius_px, intensity, variant].
    pub fn take_explosive_fx(&mut self) -> Vec<f32> {
        let mut out = std::mem::take(&mut self.explosives.fx);
        out.extend(self.vessels.take_fx());
        out
    }

    /// JSON telemetry counters for automated testing & diagnostics.
    pub fn explosives_stats(&self) -> String {
        let s = &self.explosives.stats;
        format!(
            r#"{{"blasts":{},"gunpowder_blasts":{},"nitro_blasts":{},"c4_blasts":{},"player_blasts":{},"thermite_melted":{},"compacted_rects":{},"fuse_burned":{},"wet_blocked":{},"energetic_px":{},"spalled_px":{}}}"#,
            s.blasts,
            s.gunpowder_blasts,
            s.nitro_blasts,
            s.c4_blasts,
            s.player_blasts,
            s.thermite_melted,
            s.compacted_rects,
            s.fuse_burned,
            s.wet_blocked,
            s.energetic_px,
            s.spalled_px
        )
    }
}
