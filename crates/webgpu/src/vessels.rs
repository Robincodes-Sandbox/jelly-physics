//! Fixed-ground pressure vessels, multi-directional radial cracking & rigid-body shard detachment (`vessels` branch).
//!
//! Vessels (Ring, Box, Cup — plus any sealed fixed-ground cavity drawn by hand with the Fixed pen) live
//! natively in the fixed terrain grid (`Command::Fill` + `live.set_ground`), giving 100% leak-proof,
//! zero-jitter fluid & grain containment at full frame rate while intact.
//!
//! When the unstoppable hose keeps pumping liquid or granular matter (e.g. sand) into a sealed cavity past
//! 100% fill, a bounded whole-cavity flood fill detects the closed enclosure at any size or quality level,
//! computes both bulk compression (`avg_occ`) and jammed-core pressure (`max_core_occ`), and applies radial
//! hoop stress around the entire 360° perimeter wall (Barlow's law, scaled by material strength & wall thickness):
//! - High-strain walls glow on the Pressure/Stress map (`P`), with stress concentrations at corners & thin spots.
//! - Multi-angle radial fault lines (3–4 directions for brittle concrete/glass/brick/rock/plaster/ice; 1–2
//!   tearing slits for ductile steel/wood) grow visible dark hairline cracks outward through the wall.
//! - At failure, the cracks snap cleanly through the wall thickness (`World::break_cell`), throwing debris chips
//!   and pressurized blowdown jets. Any disconnected wall arcs no longer anchored to the floor/terrain
//!   immediately detach into real colliding, tumbling `jp-bodies` rigid-body chunks blasted outward radially!

use std::collections::{HashMap, HashSet, VecDeque};

use jp_bodies::{Launch, Mask};
use jp_materials::{Family, MaterialId};
use jp_play::{Kind, Matter};
use jp_sim::{Command, PixelRect};

use crate::explosives::FX_SPALL;
use crate::strike::{self, World};

/// FX event code for a vessel wall crack / burst (consumed by `public/viewer/guns.js`).
pub(crate) const FX_VESSEL_BURST: f32 = 7.0;

/// Max interior pixels explored per candidate sealed cavity (handles rings up to ~188 px diameter at any quality).
const MAX_CAVITY_PX: usize = 28_000;
/// Max pixels per detached rigid-body shard (prevents detaching huge hand-drawn landscapes).
const MAX_SHARD_PX: usize = 2_800;
/// Leave headroom below `jp_gpu::MAX_BODIES` (256) so shattering many vessels stays fast and safe.
const MAX_ACTIVE_BODIES: usize = 120;

/// Per-material overpressure burst resistance and fracture mode.
#[derive(Clone, Copy, Debug)]
struct WallStrength {
    /// Cavity pressure excess needed to rapidly fracture a 3 px wall.
    burst_excess: f32,
    /// Brittle solids nucleate 3–4 radial cracks in all directions and shatter into flying chunks;
    /// ductile materials tear 1–2 localized slits first.
    brittle: bool,
    /// Target number of well-spaced radial crack directions around a sealed perimeter.
    max_cracks: usize,
}

fn wall_strength(name: &str) -> WallStrength {
    match name {
        "plaster" => WallStrength { burst_excess: 0.11, brittle: true, max_cracks: 4 },
        "ice" => WallStrength { burst_excess: 0.13, brittle: true, max_cracks: 4 },
        "wood" => WallStrength { burst_excess: 0.17, brittle: false, max_cracks: 2 },
        "glass" => WallStrength { burst_excess: 0.16, brittle: true, max_cracks: 5 },
        "brick" => WallStrength { burst_excess: 0.21, brittle: true, max_cracks: 4 },
        "concrete" => WallStrength { burst_excess: 0.25, brittle: true, max_cracks: 4 },
        "rock" | "basalt" => WallStrength { burst_excess: 0.32, brittle: true, max_cracks: 4 },
        "steel" => WallStrength { burst_excess: 0.42, brittle: false, max_cracks: 2 },
        _ => WallStrength { burst_excess: 0.24, brittle: true, max_cracks: 4 },
    }
}

/// Summary of one sealed cavity found by the whole-cavity BFS.
struct SealedCavity {
    cx: f32,
    cy: f32,
    p_eff: f32,
    granular: bool,
    /// Inner wall boundary pixels `(gx, gy, nx, ny, mat_id)` bordering the cavity.
    walls: Vec<(i32, i32, f32, f32, u16)>,
}

/// Live overpressure cracking, strain & shard-detachment tracker over the fixed terrain grid.
#[derive(Default)]
pub(crate) struct Vessels {
    w: i32,
    h: i32,
    /// Last `sensed.copy_tick` processed so we only scan when fresh GPU particle positions arrive.
    last_copy_tick: f64,
    /// Scratch per-pixel total particle count (`w * h`).
    occ: Vec<u16>,
    /// Scratch per-pixel granular particle count (`w * h`) for early sand/gravel jamming detection.
    grain_occ: Vec<u16>,
    /// Scratch generation-stamped BFS visit buffer (`w * h`, zero allocations per tick).
    visit: Vec<u32>,
    visit_gen: u32,
    /// Cumulative fatigue damage per wall pixel (0..1+); >= 0.38 draws visible dark hairline cracks.
    damage: HashMap<(i32, i32), f32>,
    /// Wall pixels already visually darkened as hairline cracks.
    cracked_vis: HashSet<(i32, i32)>,
    /// Live stress/crack overlay points: `[x_px, y_px, stress_0_1, cracked_0_1]` * N.
    overlay: Vec<f32>,
    /// Peak normalized stress (0..1.5) seen on the latest tick (for diagnostics/telemetry).
    pub(crate) peak_stress: f32,
    /// Total wall cells ruptured since reset.
    pub(crate) ruptured_cells: u32,
    /// Total rigid-body shards detached since reset.
    pub(crate) detached_shards: u32,
    /// Outbound crack/burst FX tuples (6 floats each, matching `explosives.fx` format).
    fx: Vec<f32>,
    rng: u64,
}

impl Vessels {
    pub(crate) fn new() -> Vessels {
        Vessels { rng: 0x9e37_79b9_7f4a_7c15, ..Vessels::default() }
    }

    pub(crate) fn resize(&mut self, w: i32, h: i32) {
        self.w = w.max(0);
        self.h = h.max(0);
        let n = (self.w * self.h) as usize;
        self.occ.resize(n, 0);
        self.grain_occ.resize(n, 0);
        self.visit.resize(n, 0);
        self.visit_gen = 0;
        self.clear_runtime();
    }

    pub(crate) fn clear_runtime(&mut self) {
        self.last_copy_tick = -1.0;
        self.damage.clear();
        self.cracked_vis.clear();
        self.overlay.clear();
        self.peak_stress = 0.0;
        self.ruptured_cells = 0;
        self.detached_shards = 0;
        self.fx.clear();
    }

    /// Clears fatigue/crack records inside an edited or erased rectangle.
    pub(crate) fn clear_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.damage.retain(|&(x, y), _| x < x0 || x >= x1 || y < y0 || y >= y1);
        self.cracked_vis.retain(|&(x, y)| x < x0 || x >= x1 || y < y0 || y >= y1);
    }

    pub(crate) fn stress_overlay(&self) -> &[f32] {
        &self.overlay
    }

    pub(crate) fn take_fx(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.fx)
    }

    fn next_f32(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.rng >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn next_gen(&mut self) -> u32 {
        self.visit_gen = self.visit_gen.wrapping_add(1);
        if self.visit_gen == 0 {
            self.visit.fill(0);
            self.visit_gen = 1;
        }
        self.visit_gen
    }

    /// Stamps a hollow fixed-ground Ring (`shape=0`), Box (`shape=1`), or open-top Cup (`shape=2`)
    /// centred at world pixel `(cx, cy)` with outer radius `radius_px` and wall thickness `wall_px`.
    /// Returns the number of solid wall pixels painted.
    pub(crate) fn paint_vessel(
        &mut self,
        world: &mut World<'_>,
        shape: u32,
        material: u16,
        cx: i32,
        cy: i32,
        radius_px: i32,
        wall_px: i32,
    ) -> u32 {
        let m = MaterialId(material);
        if world.sim.table.family(m) != Some(Family::Solid) {
            return 0;
        }
        let d = jp_scene::scenes::sandbox_density_at(world.sim.settings.pixel_size_m, world.sim.settings.play_pixel_m);
        let border = jp_scene::scenes::WALL * d;
        let r_out = radius_px.clamp(10, 84);
        let thick = wall_px.clamp(2, 14).min(r_out - 4).max(2);
        let r_in = r_out - thick;

        let x0 = (cx - r_out).max(border);
        let x1 = (cx + r_out + 1).min(self.w - border);
        let y0 = (cy - r_out).max(border);
        let y1 = (cy + r_out + 1).min(self.h - 2);
        if x0 >= x1 || y0 >= y1 {
            return 0;
        }

        let r_out_sq = (r_out as f32 + 0.35) * (r_out as f32 + 0.35);
        let r_in_sq = (r_in as f32 - 0.15).max(0.0) * (r_in as f32 - 0.15).max(0.0);
        let mut painted = 0u32;

        // Paint horizontal runs per row so Command::Fill stays fast and clean.
        for y in y0..y1 {
            let dy = (y - cy) as f32;
            let mut run_start: Option<i32> = None;
            for x in x0..=x1 {
                let inside = if x < x1 {
                    let dx = (x - cx) as f32;
                    match shape {
                        // Ring: hollow circle
                        0 => {
                            let d2 = dx * dx + dy * dy;
                            d2 <= r_out_sq && d2 >= r_in_sq
                        }
                        // Box: hollow square
                        1 => {
                            let ax = dx.abs();
                            let ay = dy.abs();
                            ax <= r_out as f32 && ay <= r_out as f32 && (ax >= r_in as f32 || ay >= r_in as f32)
                        }
                        // Cup: open-top U-shape (left, bottom, right walls)
                        _ => {
                            let ax = dx.abs();
                            let ay = dy.abs();
                            ax <= r_out as f32 && ay <= r_out as f32 && (ax >= r_in as f32 || dy <= -(r_in as f32))
                        }
                    }
                } else {
                    false
                };

                match (run_start, inside) {
                    (None, true) => run_start = Some(x),
                    (Some(sx), false) => {
                        world.sim.edit(&Command::Fill { material: m, rect: PixelRect { x0: sx, y0: y, x1: x, y1: y + 1 } });
                        // Clear any trapped loose particles inside the newly drawn solid wall.
                        world.live.erase(sx, y, x, y + 1);
                        painted += (x - sx) as u32;
                        run_start = None;
                    }
                    _ => {}
                }
            }
        }

        if painted > 0 {
            strike::ground(world.sim, world.live, x0, y0, x1, y1);
            self.clear_rect(x0, y0, x1, y1);
        }
        painted
    }

    /// Flood-fills from an over-compressed pixel `(sx, sy)` through all non-`Ground` pixels to determine
    /// whether it sits inside a truly closed cavity (at any ring size or quality level), and computes
    /// bulk cavity compression, jammed-core peak pressure, and every inner boundary wall pixel around 360°.
    /// Shares `step_gen` across the whole tick so every open-room pixel is visited at most ONCE per readback!
    fn flood_sealed_cavity(&mut self, world: &World<'_>, sx: i32, sy: i32, border: i32, step_gen: u32) -> Option<SealedCavity> {
        let w = self.w;
        let h = self.h;
        let start_idx = (sy * w + sx) as usize;
        if self.visit[start_idx] == step_gen {
            return None;
        }

        // Fast O(h) open-sky rejection: if a vertical ray straight up hits the open ceiling without hitting
        // fixed ground, this seed is guaranteed to be in the open room (never inside a sealed cavity!).
        let mut hit_roof = false;
        for ry in (sy + 1)..(h - 1) {
            if world.at(sx, ry).kind == Kind::Ground {
                hit_roof = true;
                break;
            }
        }
        if !hit_roof {
            self.visit[start_idx] = step_gen;
            return None;
        }

        self.visit[start_idx] = step_gen;

        let mut queue: VecDeque<(i32, i32)> = VecDeque::with_capacity(1024);
        queue.push_back((sx, sy));

        let mut area_px = 0u32;
        let mut total_parts = 0u64;
        let mut total_grains = 0u64;
        let mut sum_x = 0.0f64;
        let mut sum_y = 0.0f64;
        let mut hot_coords: Vec<(i32, i32)> = Vec::new();
        let mut walls_map: HashMap<(i32, i32), (f32, f32, u16)> = HashMap::new();
        let mut sealed = true;

        const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

        while let Some((px, py)) = queue.pop_front() {
            // Hitting the sandbox outer edge or ceiling means this region opens into the room!
            if px <= border || px >= w - border - 1 || py <= border || py >= h - 2 {
                sealed = false;
                break;
            }
            area_px += 1;
            if area_px as usize > MAX_CAVITY_PX {
                sealed = false;
                break;
            }
            let idx = (py * w + px) as usize;
            let c = self.occ[idx];
            if c > 0 {
                total_parts += u64::from(c);
                total_grains += u64::from(self.grain_occ[idx]);
                if c >= 2 {
                    hot_coords.push((px, py));
                }
            }
            sum_x += f64::from(px);
            sum_y += f64::from(py);

            for (dx, dy) in DIRS {
                let nx = px + dx;
                let ny = py + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    sealed = false;
                    break;
                }
                let nidx = (ny * w + nx) as usize;
                if self.visit[nidx] == step_gen {
                    continue;
                }
                let cell = world.at(nx, ny);
                if cell.kind == Kind::Ground {
                    let is_outer = ny < border || nx < border || nx >= w - border;
                    if !is_outer && ny < h - 1 {
                        let e = walls_map.entry((nx, ny)).or_insert((0.0, 0.0, cell.material));
                        e.0 += dx as f32;
                        e.1 += dy as f32;
                    }
                    continue;
                }
                self.visit[nidx] = step_gen;
                queue.push_back((nx, ny));
            }
            if !sealed {
                break;
            }
        }

        if !sealed || area_px < 16 || walls_map.is_empty() {
            return None;
        }

        let avg_occ = total_parts as f32 / area_px as f32;
        let granular = total_grains * 2 >= total_parts;

        // `avg_occ` is the exact fill ratio of the sealed cavity (`1.0` = 100% full, immune to sub-pixel
        // Poisson binning and immune to hose splashes in a partially filled ring!).
        // Granular fill (sand) jams stiffly around 92%+ fill (with small top-shoulder repose voids), while
        // liquids fill smoothly to 102%+ before building hydraulic hoop pressure.
        let min_avg = if granular { 0.92 } else { 1.02 };
        if avg_occ < min_avg {
            return None;
        }

        // Measure peak smoothed 3x3 occupancy inside the cavity to catch jammed sand cores immediately
        // BEFORE the GPU friction solver ever reaches the unstable 3x+ compression regime!
        let mut max_core_occ = 0.0f32;
        let step_stride = (hot_coords.len() / 160).max(1);
        for &(hx, hy) in hot_coords.iter().step_by(step_stride) {
            let mut s_occ = 0u32;
            let mut s_n = 0u32;
            for oy in -1..=1 {
                let yy = hy + oy;
                if yy < 0 || yy >= h {
                    continue;
                }
                for ox in -1..=1 {
                    let xx = hx + ox;
                    if xx < 0 || xx >= w {
                        continue;
                    }
                    let cc = self.occ[(yy * w + xx) as usize];
                    if cc > 0 {
                        s_occ += u32::from(cc);
                        s_n += 1;
                    }
                }
            }
            if s_n >= 5 {
                let m = s_occ as f32 / s_n as f32;
                if m > max_core_occ {
                    max_core_occ = m;
                }
            }
        }

        let p_eff = if granular {
            // Granular solids (sand/gravel/soil) are stiff and jam quickly past full: transmit full cavity
            // + core jamming stress early so the vessel cracks & shatters cleanly before solver instability!
            let bulk = (avg_occ - 0.90).max(0.0) * 1.85;
            let core = (max_core_occ - 1.35).max(0.0) * 0.45;
            let emergency = (max_core_occ - 2.00).max(0.0) * 1.35;
            bulk + core + emergency
        } else {
            // Liquids distribute pressure smoothly (Pascal's law), letting pressure glow and build visibly.
            let bulk = (avg_occ - 1.01).max(0.0) * 1.45;
            let core = (max_core_occ - 1.60).max(0.0) * 0.22;
            let emergency = (max_core_occ - 2.25).max(0.0) * 1.15;
            bulk + core + emergency
        };

        if p_eff <= 0.03 {
            return None;
        }

        let cx = (sum_x / f64::from(area_px)) as f32;
        let cy = (sum_y / f64::from(area_px)) as f32;

        let mut walls = Vec::with_capacity(walls_map.len());
        for ((gx, gy), (nx0, ny0, mat)) in walls_map {
            // Blend local wall face normal with radial outward vector from cavity centroid for clean radial cracks!
            let rx = gx as f32 - cx;
            let ry = gy as f32 - cy;
            let rl = rx.hypot(ry).max(1.0);
            let nl = nx0.hypot(ny0).max(1.0);
            let bx = 0.55 * (nx0 / nl) + 0.45 * (rx / rl);
            let by = 0.55 * (ny0 / nl) + 0.45 * (ry / rl);
            let bl = bx.hypot(by).max(1e-4);
            walls.push((gx, gy, bx / bl, by / bl, mat));
        }

        Some(SealedCavity { cx, cy, p_eff, granular, walls })
    }

    /// Measures remaining intact wall thickness (in pixels) marching outward from `(gx, gy)` along `(nx, ny)`.
    fn wall_thickness(&self, world: &World<'_>, gx: i32, gy: i32, nx: f32, ny: f32) -> i32 {
        let mut t_px = 1i32;
        for step in 1..=14 {
            let sx = gx + (nx * step as f32).round() as i32;
            let sy = gy + (ny * step as f32).round() as i32;
            if sx < 0 || sy < 0 || sx >= self.w || sy >= self.h || world.at(sx, sy).kind != Kind::Ground {
                break;
            }
            if self.damage.get(&(sx, sy)).copied().unwrap_or(0.0) < 0.55 {
                t_px += 1;
            }
        }
        t_px
    }

    /// Evaluates over-compressed matter inside sealed fixed-ground cavities, grows multi-directional hairline
    /// cracks outward through enclosing walls, ruptures breached fault lines, and detaches severed wall arcs
    /// into real tumbling `jp-bodies` rigid-body chunks blasted radially outward.
    pub(crate) fn step(&mut self, world: &mut World<'_>, dt: f32) {
        if self.w <= 0 || self.h <= 0 || dt <= 0.0 {
            return;
        }
        let copy_tick = world.sensed.copy_tick;
        if copy_tick <= self.last_copy_tick || world.sensed.copy.is_empty() {
            return;
        }
        let tick_dt = if self.last_copy_tick > 0.0 {
            ((copy_tick - self.last_copy_tick) as f32 * dt).clamp(dt, 0.25)
        } else {
            dt
        };
        self.last_copy_tick = copy_tick;

        // 1. Build per-pixel total + granular occupancy grids from the latest GPU particle readback.
        self.occ.fill(0);
        self.grain_occ.fill(0);
        let w = self.w;
        let h = self.h;

        // Fast O(1) lookup for granular material ids.
        let mut is_grain = [false; 256];
        for (id, slot) in is_grain.iter_mut().enumerate() {
            if world.sim.table.family(MaterialId(id as u16)) == Some(Family::Granular) {
                *slot = true;
            }
        }

        let mut hot_seeds: Vec<(i32, i32)> = Vec::new();
        for chunk in world.sensed.copy.chunks_exact(5) {
            let px = chunk[0].floor() as i32;
            let py = chunk[1].floor() as i32;
            if px >= 0 && py >= 0 && px < w && py < h {
                let idx = (py * w + px) as usize;
                let n = self.occ[idx].saturating_add(1);
                self.occ[idx] = n;
                let mat = (chunk[4] as u32).min(255) as usize;
                if is_grain[mat] {
                    self.grain_occ[idx] = self.grain_occ[idx].saturating_add(1);
                }
                if n == 2 {
                    hot_seeds.push((px, py));
                }
            }
        }

        if hot_seeds.is_empty() && self.damage.is_empty() {
            self.overlay.clear();
            self.peak_stress = 0.0;
            return;
        }

        let d = jp_scene::scenes::sandbox_density_at(world.sim.settings.pixel_size_m, world.sim.settings.play_pixel_m);
        let border = jp_scene::scenes::WALL * d;
        let is_outer_wall = |x: i32, y: i32| y < border || x < border || x >= w - border;

        // 2. Discover every distinct over-pressurised sealed cavity via bounded whole-cavity BFS.
        //    One shared `step_gen` ensures every pixel (including open-room rejections!) is visited at most ONCE.
        let mut cavities: Vec<SealedCavity> = Vec::new();
        let mut tested_region: HashSet<(i32, i32)> = HashSet::new();
        let step_gen = self.next_gen();

        for (sx, sy) in hot_seeds {
            // Coarse grid dedup so we don't re-seed the same room thousands of times.
            let cell_key = (sx >> 3, sy >> 3);
            if !tested_region.insert(cell_key) {
                continue;
            }
            if self.visit[(sy * w + sx) as usize] == step_gen {
                continue;
            }
            if cavities.len() >= 6 {
                break;
            }
            if let Some(cav) = self.flood_sealed_cavity(world, sx, sy, border, step_gen) {
                cavities.push(cav);
            }
        }

        // 3. Apply 360° hoop stress & grow multi-directional radial fault lines for every pressurized cavity!
        let mut stress_map: HashMap<(i32, i32), f32> = HashMap::new();
        let mut newly_cracked: Vec<(i32, i32)> = Vec::new();
        let mut peak = 0.0f32;

        // Collect cavities that actually breach this tick: (cavity_cx, cavity_cy, p_eff, breach_sites)
        struct BurstPlan {
            cx: f32,
            cy: f32,
            p_eff: f32,
            brittle: bool,
            /// Each breach ray: (start_gx, start_gy, nx, ny, mat_id, brittle)
            faults: Vec<(i32, i32, f32, f32, u16, bool)>,
        }
        let mut burst_plans: Vec<BurstPlan> = Vec::new();

        for cav in &cavities {
            // Score every inner boundary pixel around the 360° perimeter.
            let mut candidates: Vec<(i32, i32, f32, f32, u16, f32, f32, WallStrength)> = Vec::with_capacity(cav.walls.len());
            let mut dom_ws = wall_strength("concrete");

            for &(gx, gy, nx, ny, mat_id) in &cav.walls {
                let t_px = self.wall_thickness(world, gx, gy, nx, ny);
                let mat_name = world.sim.table.get(MaterialId(mat_id)).map_or("", |m| m.name.as_str());
                let ws = wall_strength(mat_name);
                let cap = (ws.burst_excess * (t_px as f32 / 3.0).powf(0.85)).max(0.07);

                // Corner stress concentration: walls with 2+ solid orthogonal neighbors + concave inner corner.
                let mut ground_n = 0u32;
                for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    if world.at(gx + ox, gy + oy).kind == Kind::Ground {
                        ground_n += 1;
                    }
                }
                let corner_k = if ground_n >= 3 { 1.30 } else { 1.0 };

                let ratio = (cav.p_eff / cap) * corner_k;
                peak = peak.max(ratio);
                let prev_s = stress_map.entry((gx, gy)).or_insert(0.0);
                if ratio > *prev_s {
                    *prev_s = ratio.min(1.5);
                }

                if ratio >= 0.42 {
                    let angle = (gy as f32 - cav.cy).atan2(gx as f32 - cav.cx);
                    // Coarse sector flaw breaks ring symmetry so real weak points initiate cracks cleanly.
                    let sector = ((angle + std::f32::consts::PI) * 3.5).floor() as i32;
                    let flaw = 0.80 + 0.40 * hash01(sector * 37 + cav.cx as i32, sector * 91 + cav.cy as i32);
                    // Existing damage strongly attracts continued crack growth on the same fault line!
                    let existing = self.damage.get(&(gx, gy)).copied().unwrap_or(0.0);
                    let score = ratio * flaw + existing * 1.4;
                    candidates.push((gx, gy, nx, ny, mat_id, ratio, score, ws));
                    dom_ws = ws;
                }
            }

            if candidates.is_empty() {
                continue;
            }

            // Pick up to `max_cracks` well-spaced radial fault origins around the 360° perimeter!
            candidates.sort_by(|a, b| b.6.partial_cmp(&a.6).unwrap_or(std::cmp::Ordering::Equal));
            let min_ang = if dom_ws.brittle { 0.85f32 } else { 1.65f32 }; // ~49° for brittle (3–5 dirs), ~95° for ductile (1–2 dirs)
            let mut chosen: Vec<(i32, i32, f32, f32, u16, f32, f32, WallStrength)> = Vec::new();
            for cand in candidates {
                if chosen.len() >= cand.7.max_cracks {
                    break;
                }
                let ang = (cand.1 as f32 - cav.cy).atan2(cand.0 as f32 - cav.cx);
                let too_close = chosen.iter().any(|c| {
                    let a2 = (c.1 as f32 - cav.cy).atan2(c.0 as f32 - cav.cx);
                    let mut da = (ang - a2).abs();
                    if da > std::f32::consts::PI {
                        da = std::f32::consts::TAU - da;
                    }
                    da < min_ang
                });
                if !too_close {
                    chosen.push((cand.0, cand.1, cand.2, cand.3, cand.4, cand.5, ang, cand.7));
                }
            }

            // Grow every chosen radial crack outward from inner face through the wall thickness!
            let mut any_reached_failure = false;
            let mut fault_dmgs: Vec<(i32, i32, f32, f32, u16, f32, WallStrength)> = Vec::with_capacity(chosen.len());

            for &(gx, gy, nx, ny, mat_id, ratio, _, ws) in &chosen {
                let speed_boost = if cav.granular { 1.15 } else { 1.0 };
                let rate = ((ratio - 0.40) * 3.0 * speed_boost).clamp(0.0, 12.0);
                let prev = self.damage.get(&(gx, gy)).copied().unwrap_or(0.0);
                let next = (prev + rate * tick_dt).min(1.5);
                self.damage.insert((gx, gy), next);

                // March visible hairline crack pixels outward along `(nx, ny)` proportionally to `next`!
                let t_px = self.wall_thickness(world, gx, gy, nx, ny);
                let reach = ((next * 1.15).clamp(0.0, 1.0) * t_px as f32).ceil() as i32;
                let (tx, ty) = (-ny, nx);
                for step in 0..=reach {
                    let jag = if step == 0 { 0.0 } else { (hash01(gx + step * 7, gy - step * 11) - 0.5) * 1.3 };
                    let cx_p = (gx as f32 + nx * step as f32 + tx * jag).round() as i32;
                    let cy_p = (gy as f32 + ny * step as f32 + ty * jag).round() as i32;
                    if is_outer_wall(cx_p, cy_p) || cy_p >= h - 1 || world.at(cx_p, cy_p).kind != Kind::Ground {
                        continue;
                    }
                    let d_here = (next - step as f32 * 0.06).max(0.0);
                    let entry = self.damage.entry((cx_p, cy_p)).or_insert(0.0);
                    if d_here > *entry {
                        *entry = d_here;
                    }
                    stress_map.entry((cx_p, cy_p)).and_modify(|s| *s = s.max(ratio.min(1.5))).or_insert(ratio.min(1.5));
                    if d_here >= 0.38 && self.cracked_vis.insert((cx_p, cy_p)) {
                        newly_cracked.push((cx_p, cy_p));
                    }
                }

                if next >= 1.0 {
                    any_reached_failure = true;
                }
                fault_dmgs.push((gx, gy, nx, ny, mat_id, next, ws));
            }

            if any_reached_failure {
                // In brittle solids (concrete, glass, brick, rock, plaster, ice), stored elastic hoop tension
                // snaps all active sibling cracks (>= 0.45) together so the ring shatters in ALL directions!
                // In ductile steel/wood, only cracks that individually reached >= 0.92 tear open.
                let sibling_thresh = if dom_ws.brittle { 0.35 } else { 0.92 };
                let faults: Vec<_> = fault_dmgs
                    .into_iter()
                    .filter(|&(_, _, _, _, _, dmg, _)| dmg >= sibling_thresh)
                    .map(|(gx, gy, nx, ny, mat_id, _, ws)| (gx, gy, nx, ny, mat_id, ws.brittle))
                    .collect();
                if !faults.is_empty() {
                    burst_plans.push(BurstPlan { cx: cav.cx, cy: cav.cy, p_eff: cav.p_eff, brittle: dom_ws.brittle, faults });
                }
            }
        }

        // Gently relax very light elastic fatigue when pressure drops, while keeping permanent hairline cracks (>= 0.38).
        self.damage.retain(|&(x, y), dmg| {
            if world.at(x, y).kind != Kind::Ground {
                return false;
            }
            if !stress_map.contains_key(&(x, y)) && *dmg < 0.38 {
                *dmg -= tick_dt * 0.16;
                return *dmg > 0.02;
            }
            true
        });
        self.cracked_vis.retain(|k| self.damage.contains_key(k));

        // 4. Darken newly cracked pixels right in the GPU ground picture (visible dark hairline cracks!).
        for (cx, cy) in &newly_cracked {
            let dark: Vec<Option<[u8; 3]>> = jp_scene::look::ground_colours(world.sim, *cx, *cy, *cx + 1, *cy + 1)
                .into_iter()
                .map(|c| c.map(|[r, g, b]| [(r as f32 * 0.28) as u8, (g as f32 * 0.28) as u8, (b as f32 * 0.32) as u8]))
                .collect();
            world.live.set_ground(*cx, *cy, 1, 1, &dark);
        }
        if !newly_cracked.is_empty() {
            let (sx, sy) = newly_cracked[0];
            self.fx.extend_from_slice(&[FX_SPALL, sx as f32 + 0.5, sy as f32 + 0.5, 3.0, 0.75, 0.0]);
        }

        // 5. Execute radial breaches, throw debris chips & pressurized jets, AND detach severed arcs as rigid bodies!
        let mut broken_cells: HashSet<(i32, i32)> = HashSet::new();
        for plan in burst_plans {
            let mut breach_pixels: Vec<(i32, i32)> = Vec::new();
            let mut jet_sites: Vec<((i32, i32), [f32; 2])> = Vec::new();

            for (bx, by, nx, ny, mat_id, brittle) in plan.faults {
                let half_w: i32 = if brittle { 2 } else { 1 };
                let (tx, ty) = (-ny, nx);
                let mut any_broken = false;

                for along in -1..=14 {
                    let jag = if along <= 0 { 0.0 } else { (hash01(bx + along * 13, by - along * 7) - 0.5) * 1.4 };
                    let px0 = bx as f32 + nx * along as f32 + tx * jag;
                    let py0 = by as f32 + ny * along as f32 + ty * jag;
                    let mut hit_ground = false;
                    for side in -half_w..=half_w {
                        let gx = (px0 + tx * side as f32).round() as i32;
                        let gy = (py0 + ty * side as f32).round() as i32;
                        if is_outer_wall(gx, gy) || gy >= h - 1 || world.at(gx, gy).kind != Kind::Ground {
                            continue;
                        }
                        hit_ground = true;
                        let cell_key = world.cell_of(gx, gy);
                        if !broken_cells.insert(cell_key) {
                            continue;
                        }
                        let pixels: Vec<(i32, i32)> = (0..4)
                            .map(|k| (cell_key.0 + k % 2, cell_key.1 + k / 2))
                            .filter(|&(qx, qy)| !is_outer_wall(qx, qy) && world.at(qx, qy).kind == Kind::Ground)
                            .collect();
                        if pixels.is_empty() {
                            continue;
                        }
                        let debris_list: Vec<_> = pixels
                            .iter()
                            .map(|&(qx, qy)| (qx, qy, world.props(world.at(qx, qy).material).and_then(|p| p.debris)))
                            .collect();
                        world.break_cell(cell_key, &pixels);
                        self.ruptured_cells += 1;
                        any_broken = true;
                        for &(qx, qy) in &pixels {
                            self.damage.remove(&(qx, qy));
                            self.cracked_vis.remove(&(qx, qy));
                            breach_pixels.push((qx, qy));
                        }
                        let spd = (3.0 + plan.p_eff * 4.0).clamp(2.5, 8.0);
                        for (qx, qy, dmat) in debris_list {
                            if let Some(dm) = dmat {
                                let spread = (self.next_f32() - 0.5) * 2.2;
                                let vx = nx * spd + tx * spread;
                                let vy = ny * spd + ty * spread + 0.8;
                                world.place(qx as f32 + 0.5, qy as f32 + 0.5, [vx, vy], dm);
                            }
                        }
                    }
                    if along >= 2 && !hit_ground {
                        break;
                    }
                }

                if any_broken {
                    jet_sites.push(((bx, by), [nx, ny]));
                    let variant = if brittle { 1.0 } else { 0.0 };
                    self.fx.extend_from_slice(&[
                        FX_VESSEL_BURST,
                        bx as f32 + 0.5,
                        by as f32 + 0.5,
                        (5.0 + plan.p_eff * 4.0).min(12.0),
                        variant,
                        f32::from(mat_id),
                    ]);
                }
            }

            // Launch pressurized blowdown jets out through every freshly opened breach.
            for ((bx, by), norm) in &jet_sites {
                let jet_v = (3.8 + plan.p_eff * 5.2).clamp(3.2, 9.5);
                let back_x = (*bx as f32 - norm[0] * 5.0).round() as i32;
                let back_y = (*by as f32 - norm[1] * 5.0).round() as i32;
                let rad = 8;
                let x0 = (back_x - rad).max(border);
                let y0 = (back_y - rad).max(border);
                let x1 = (back_x + rad + 1).min(w - border);
                let y1 = (back_y + rad + 1).min(h - 1);
                if x0 < x1 && y0 < y1 {
                    world.live.impulse(x0, y0, x1, y1, norm[0] * jet_v, norm[1] * jet_v, 0);
                }
            }

            // 6. Detach disconnected wall arcs into real tumbling `jp-bodies` rigid-body chunks!
            if !breach_pixels.is_empty() {
                self.detach_fractured_shards(world, &breach_pixels, plan.cx, plan.cy, plan.p_eff, border, plan.brittle);
            }
        }

        // 7. Rebuild compact stress & crack overlay array (`[x, y, stress, cracked]` per point).
        self.overlay.clear();
        self.peak_stress = peak;
        const MAX_PTS: usize = 1600;
        let mut pts = 0usize;
        for (&(gx, gy), &dmg) in &self.damage {
            if pts >= MAX_PTS {
                break;
            }
            let st = stress_map.get(&(gx, gy)).copied().unwrap_or(0.0).max(dmg);
            if st >= 0.28 || dmg >= 0.38 {
                self.overlay.extend_from_slice(&[gx as f32 + 0.5, gy as f32 + 0.5, st.min(1.5), if dmg >= 0.38 { 1.0 } else { 0.0 }]);
                pts += 1;
            }
        }
        for (&(gx, gy), &st) in &stress_map {
            if pts >= MAX_PTS {
                break;
            }
            if st >= 0.25 && !self.damage.contains_key(&(gx, gy)) {
                self.overlay.extend_from_slice(&[gx as f32 + 0.5, gy as f32 + 0.5, st.min(1.5), 0.0]);
                pts += 1;
            }
        }
        if self.fx.len() > 6 * 128 {
            let cut = self.fx.len() - 6 * 128;
            self.fx.drain(..cut);
        }
    }

    /// Detaches severed vessel/wall arcs produced by an explosion (`explosives.rs`) into real flying rigid-body shards.
    pub(crate) fn detach_after_blast(&mut self, world: &mut World<'_>, cuts: &[PixelRect]) {
        if self.w <= 0 || self.h <= 0 || cuts.is_empty() {
            return;
        }
        let d = jp_scene::scenes::sandbox_density_at(world.sim.settings.pixel_size_m, world.sim.settings.play_pixel_m);
        let border = jp_scene::scenes::WALL * d;
        let mut breach_pixels: Vec<(i32, i32)> = Vec::new();
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for r in cuts {
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    breach_pixels.push((x, y));
                    sx += f64::from(x) + 0.5;
                    sy += f64::from(y) + 0.5;
                }
            }
        }
        if breach_pixels.is_empty() {
            return;
        }
        let cx = (sx / breach_pixels.len() as f64) as f32;
        let cy = (sy / breach_pixels.len() as f64) as f32;
        self.detach_fractured_shards(world, &breach_pixels, cx, cy, 0.85, border, true);
    }

    /// Inspects fixed-ground wall sections bordering freshly broken cracks: whenever cracks split a vessel into
    /// 2+ disconnected pieces (or break an upper arc free from a floor-anchored base), converts each
    /// unanchored shard into a real falling, colliding `jp-bodies` rigid body kicked radially outward!
    fn detach_fractured_shards(
        &mut self,
        world: &mut World<'_>,
        breach_pixels: &[(i32, i32)],
        cx: f32,
        cy: f32,
        p_eff: f32,
        border: i32,
        brittle: bool,
    ) {
        let w = self.w;
        let h = self.h;
        let is_outer_wall = |x: i32, y: i32| y < border || x < border || x >= w - border;
        let vgen = self.next_gen();

        // Gather intact fixed-ground seed pixels right beside the freshly punched cracks.
        let mut seeds: Vec<(i32, i32)> = Vec::new();
        for &(bx, by) in breach_pixels {
            for oy in -2..=2 {
                for ox in -2..=2 {
                    let nx = bx + ox;
                    let ny = by + oy;
                    if nx >= border && nx < w - border && ny >= border && ny < h - 1 && world.at(nx, ny).kind == Kind::Ground {
                        seeds.push((nx, ny));
                    }
                }
            }
        }

        struct Piece {
            pixels: Vec<(i32, i32)>,
            anchored: bool,
        }

        let mut pieces: Vec<Piece> = Vec::new();
        let mut queue: VecDeque<(i32, i32)> = VecDeque::with_capacity(512);
        const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

        for (sx, sy) in seeds {
            let sidx = (sy * w + sx) as usize;
            if self.visit[sidx] == vgen || world.at(sx, sy).kind != Kind::Ground {
                continue;
            }
            self.visit[sidx] = vgen;
            queue.clear();
            queue.push_back((sx, sy));

            let mut pixels: Vec<(i32, i32)> = Vec::new();
            let mut anchored = false;

            while let Some((px, py)) = queue.pop_front() {
                if is_outer_wall(px, py) {
                    anchored = true;
                    break;
                }
                pixels.push((px, py));
                if pixels.len() > MAX_SHARD_PX {
                    anchored = true;
                    break;
                }
                for (dx, dy) in DIRS {
                    let nx = px + dx;
                    let ny = py + dy;
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        anchored = true;
                        break;
                    }
                    if is_outer_wall(nx, ny) {
                        if world.at(nx, ny).kind == Kind::Ground {
                            anchored = true;
                            break;
                        }
                        continue;
                    }
                    if world.at(nx, ny).kind != Kind::Ground {
                        continue;
                    }
                    let nidx = (ny * w + nx) as usize;
                    if self.visit[nidx] != vgen {
                        self.visit[nidx] = vgen;
                        queue.push_back((nx, ny));
                    }
                }
                if anchored {
                    break;
                }
            }
            pieces.push(Piece { pixels, anchored });
        }

        let free_count = pieces.iter().filter(|p| !p.anchored).count();
        let has_anchored = pieces.iter().any(|p| p.anchored);
        // Detach unanchored pieces whenever:
        // - cracks split a floating vessel into >= 2 disconnected shards, OR
        // - cracks broke an upper shard free from a floor-anchored base, OR
        // - a small chipped brittle chunk broke off.
        let should_detach_all_free = free_count >= 2 || (free_count >= 1 && has_anchored);
        if !should_detach_all_free && !(brittle && pieces.iter().any(|p| !p.anchored && p.pixels.len() <= 160)) {
            return;
        }

        let s = world.sim.settings.pixel_size_m;
        let body_min = world.sim.settings.hold.body_min_px.max(8) as usize;

        for piece in pieces {
            if piece.anchored {
                continue;
            }
            if !should_detach_all_free && piece.pixels.len() > 160 {
                continue;
            }
            if piece.pixels.is_empty() {
                continue;
            }

            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            let (mut mx, mut my) = (0.0f32, 0.0f32);
            let mut snapshot: Vec<(i32, i32, u16, u8)> = Vec::with_capacity(piece.pixels.len());
            for &(x, y) in &piece.pixels {
                let p = world.sim.world.pixel(x, y);
                if p.material.0 == 0 {
                    continue;
                }
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
                mx += x as f32 + 0.5;
                my += y as f32 + 0.5;
                snapshot.push((x, y, p.material.0, p.seed));
            }
            if snapshot.is_empty() {
                continue;
            }
            let n_px = snapshot.len() as f32;
            mx /= n_px;
            my /= n_px;

            // Outward radial blast direction away from the pressurized cavity centroid.
            let rx = mx - cx;
            let ry = my - cy;
            let rl = rx.hypot(ry).max(1.0);
            let ux = rx / rl;
            let uy = ry / rl;
            let launch_spd = (1.3 + p_eff * 2.1).clamp(1.2, 4.2);

            // Erase the shard's pixels from fixed ground (in horizontal runs) and refresh GPU terrain!
            for &(x, y, _, _) in &snapshot {
                world.sim.edit(&Command::Erase { rect: PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 } });
                self.damage.remove(&(x, y));
                self.cracked_vis.remove(&(x, y));
            }
            let e = jp_scene::look::EDGE_REACH_PX;
            strike::ground(world.sim, world.live, x0 - e, y0 - e, x1 + e, y1 + e);

            let can_spawn_body = snapshot.len() >= body_min && world.sim.bodies.iter().count() < MAX_ACTIVE_BODIES;
            if can_spawn_body {
                let bw = x1 - x0;
                let bh = y1 - y0;
                let mut mask = Mask {
                    w: bw,
                    h: bh,
                    material: vec![0; (bw * bh) as usize],
                    seed: vec![0; (bw * bh) as usize],
                    units: None,
                };
                for &(x, y, mat, seed) in &snapshot {
                    let i = ((y - y0) * bw + (x - x0)) as usize;
                    mask.material[i] = mat;
                    mask.seed[i] = seed;
                }
                let spin = (self.next_f32() - 0.5) * 4.5;
                let launch = Launch { vx_m_s: ux * launch_spd, vy_m_s: uy * launch_spd + 0.6, spin_rad_s: spin };
                if world.sim.bodies.add(&world.sim.table, &world.sim.settings, mask, x0 as f32 * s, y0 as f32 * s, launch).is_some() {
                    self.detached_shards += 1;
                    continue;
                }
            }

            // Tiny slivers (or if body cap is reached) shatter into flying loose debris grains!
            for &(x, y, mat, _) in &snapshot {
                if let Some(dm) = world.props(mat).and_then(|p| p.debris) {
                    let jitter = (self.next_f32() - 0.5) * 1.8;
                    world.place(x as f32 + 0.5, y as f32 + 0.5, [ux * launch_spd + jitter, uy * launch_spd + 0.8], dm);
                }
            }
        }
    }
}

/// Deterministic spatial hash in `[0, 1)` so symmetric circles initiate realistic cracks at subtle weak points.
fn hash01(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0x00ff_ffff) as f32 / (0x0100_0000u32 as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_burst_strengths_order_physically() {
        let plaster = wall_strength("plaster");
        let wood = wall_strength("wood");
        let glass = wall_strength("glass");
        let concrete = wall_strength("concrete");
        let steel = wall_strength("steel");
        assert!(plaster.burst_excess < wood.burst_excess);
        assert!(wood.burst_excess < concrete.burst_excess);
        assert!(concrete.burst_excess < steel.burst_excess);
        assert!(glass.brittle && concrete.brittle && !steel.brittle && !wood.brittle);
        assert!(concrete.max_cracks >= 4 && glass.max_cracks >= 4);
    }
}
