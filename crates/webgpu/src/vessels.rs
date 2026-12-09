//! Fixed-ground pressure vessels & hydraulic overpressure cracking (`vessels` branch).
//!
//! Vessels (Ring, Box, Cup — plus any sealed fixed-ground cavity drawn by hand with the Fixed pen) live
//! natively in the fixed terrain grid (`Command::Fill` + `live.set_ground`), giving 100% leak-proof,
//! zero-jitter fluid & grain simulation at full frame rate.
//!
//! When the unstoppable hose keeps pumping matter into a sealed cavity past 100% occupancy, local particle
//! compression (`mean_occ > 1.10`) builds real hoop stress against enclosing walls proportional to
//! `excess / (strength(material) * thickness^0.85)` (Barlow thin-wall pressure vessel law):
//! - High-strain wall pixels glow on the Pressure/Stress map (`P`) and show micro-strain glints.
//! - Past 45% fatigue, visible dark hairline cracks bite into the wall and concentrate stress at crack tips.
//! - At 100% failure, the crack breaches through the wall (`World::break_cell`), throwing real debris chips
//!   and fracture sparks while launching a pressurized hydraulic blowdown jet of trapped liquid out the gap.

use std::collections::{HashMap, HashSet};

use jp_materials::{Family, MaterialId};
use jp_play::{Kind, Matter};
use jp_sim::{Command, PixelRect};

use crate::explosives::FX_SPALL;
use crate::strike::{self, World};

/// FX event code for a vessel wall crack / burst (consumed by `public/viewer/guns.js`).
pub(crate) const FX_VESSEL_BURST: f32 = 7.0;

/// Per-material overpressure burst resistance (dimensionless occupancy excess above 1.10 for a 3 px wall)
/// and whether the material shatters brittlely with a wider breach.
#[derive(Clone, Copy, Debug)]
struct WallStrength {
    /// Over-compression excess needed to rapidly crack a 3 px wall.
    burst_excess: f32,
    /// Brittle solids shatter a wider wedge; ductile metals tear a tighter high-velocity slit.
    brittle: bool,
}

fn wall_strength(name: &str) -> WallStrength {
    match name {
        "plaster" => WallStrength { burst_excess: 0.14, brittle: true },
        "ice" => WallStrength { burst_excess: 0.16, brittle: true },
        "wood" => WallStrength { burst_excess: 0.20, brittle: false },
        "glass" => WallStrength { burst_excess: 0.22, brittle: true },
        "brick" => WallStrength { burst_excess: 0.28, brittle: true },
        "concrete" => WallStrength { burst_excess: 0.34, brittle: true },
        "rock" | "basalt" => WallStrength { burst_excess: 0.44, brittle: true },
        "steel" => WallStrength { burst_excess: 0.56, brittle: false },
        _ => WallStrength { burst_excess: 0.32, brittle: true },
    }
}

/// Live overpressure cracking & strain tracker over the fixed terrain grid.
#[derive(Default)]
pub(crate) struct Vessels {
    w: i32,
    h: i32,
    /// Last `sensed.copy_tick` processed so we only scan when fresh GPU particle positions arrive.
    last_copy_tick: f64,
    /// Scratch per-pixel particle count buffer (`w * h`).
    occ: Vec<u16>,
    /// Cumulative fatigue damage per wall pixel (0..1+); >= 0.45 draws visible dark hairline crack.
    damage: HashMap<(i32, i32), f32>,
    /// Wall pixels already visually darkened as hairline cracks (so we don't re-upload unchanged pixels).
    cracked_vis: HashSet<(i32, i32)>,
    /// Live stress/crack overlay points: `[x_px, y_px, stress_0_1, cracked_0_1]` * N.
    overlay: Vec<f32>,
    /// Peak normalized stress (0..1.5) seen on the latest tick (for diagnostics/telemetry).
    pub(crate) peak_stress: f32,
    /// Total wall cells ruptured since reset (for tests/diagnostics).
    pub(crate) ruptured_cells: u32,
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
        self.occ.resize((self.w * self.h) as usize, 0);
        self.clear_runtime();
    }

    pub(crate) fn clear_runtime(&mut self) {
        self.last_copy_tick = -1.0;
        self.damage.clear();
        self.cracked_vis.clear();
        self.overlay.clear();
        self.peak_stress = 0.0;
        self.ruptured_cells = 0;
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

    /// True when the fluid at `(fx, fy)` is enclosed inside a full sealed cavity (no open-air free surface
    /// reachable upward or laterally before hitting solid enclosing walls). Prevents hose splash pile-ups
    /// in a partially filled ring or open cup from falsely triggering overpressure cracks.
    fn is_sealed_fluid(&self, world: &World<'_>, fx: i32, fy: i32) -> bool {
        const DIRS: [(i32, i32); 5] = [(0, 1), (-1, 1), (1, 1), (-1, 0), (1, 0)];
        let w = self.w;
        let h = self.h;
        for (dx, dy) in DIRS {
            let mut x = fx;
            let mut y = fy;
            let mut air_run = 0u32;
            let mut hit_wall = false;
            for _ in 0..72 {
                x += dx;
                y += dy;
                if x < 0 || y < 0 || x >= w || y >= h {
                    return false;
                }
                if world.at(x, y).kind == Kind::Ground {
                    hit_wall = true;
                    break;
                }
                if self.occ[(y * w + x) as usize] == 0 {
                    air_run += 1;
                    // Three consecutive empty pixels = real open air surface (tolerates tiny 1-2 px bubbles).
                    if air_run >= 3 {
                        return false;
                    }
                } else {
                    air_run = 0;
                }
            }
            if !hit_wall {
                return false;
            }
        }
        true
    }

    /// Evaluates over-compressed fluid against enclosing fixed walls, grows visible hairline cracks,
    /// and ruptures breached walls with debris + pressurized hydraulic blowdown jets.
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

        // 1. Build exact per-pixel particle occupancy count from the latest GPU particle copy.
        self.occ.fill(0);
        let w = self.w;
        let h = self.h;
        let copy = &world.sensed.copy;
        let mut hot_pixels: Vec<(i32, i32)> = Vec::new();
        for chunk in copy.chunks_exact(5) {
            let px = chunk[0].floor() as i32;
            let py = chunk[1].floor() as i32;
            if px >= 0 && py >= 0 && px < w && py < h {
                let idx = (py * w + px) as usize;
                let n = self.occ[idx].saturating_add(1);
                self.occ[idx] = n;
                if n == 2 {
                    hot_pixels.push((px, py));
                }
            }
        }

        // Fast exit: if zero pixels have >= 2 particles and no existing fatigue damage, nothing is overpressurised!
        if hot_pixels.is_empty() && self.damage.is_empty() {
            self.overlay.clear();
            self.peak_stress = 0.0;
            return;
        }

        let d = jp_scene::scenes::sandbox_density_at(world.sim.settings.pixel_size_m, world.sim.settings.play_pixel_m);
        let border = jp_scene::scenes::WALL * d;
        let is_outer_wall = |x: i32, y: i32| y < border || x < border || x >= w - border;

        // 2. Collect fixed-ground wall pixels bordering over-compressed fluid patches (`mean_occ > 1.10`).
        //    Also evaluate pressure along a short 2 px band around hot pixels so inner wall faces are always caught.
        let mut wall_load: HashMap<(i32, i32), (f32, f32, f32, u16)> = HashMap::new(); // (excess, nx, ny, mat)
        let mut checked_fluid: HashSet<(i32, i32)> = HashSet::new();

        for (fx, fy) in hot_pixels {
            // Subsample slightly (every 2x2 patch) so scanning thousands of compressed pixels stays < 0.1 ms.
            let key = (fx & !1, fy & !1);
            if !checked_fluid.insert(key) {
                continue;
            }
            // Measure 5x5 neighborhood mean occupancy across occupied pixels AND verify the fluid is actually packed
            // (not an isolated splash droplet in open air).
            let mut sum_occ = 0u32;
            let mut fluid_n = 0u32;
            let mut air_n = 0u32;
            for oy in -2..=2 {
                let yy = fy + oy;
                if yy < 0 || yy >= h {
                    continue;
                }
                for ox in -2..=2 {
                    let xx = fx + ox;
                    if xx < 0 || xx >= w {
                        continue;
                    }
                    let c = self.occ[(yy * w + xx) as usize];
                    if c > 0 {
                        sum_occ += u32::from(c);
                        fluid_n += 1;
                    } else if world.at(xx, yy).kind == Kind::Empty {
                        air_n += 1;
                    }
                }
            }
            if fluid_n < 8 || air_n > 3 {
                continue;
            }
            let mean_occ = sum_occ as f32 / fluid_n as f32;
            if mean_occ <= 1.12 || !self.is_sealed_fluid(world, fx, fy) {
                continue;
            }
            let excess = mean_occ - 1.10;

            // Find fixed-ground wall pixels within 2 px of this over-compressed fluid patch.
            for oy in -2..=2 {
                let gy = fy + oy;
                if gy < border || gy >= h - 1 {
                    continue;
                }
                for ox in -2..=2 {
                    let gx = fx + ox;
                    if is_outer_wall(gx, gy) {
                        continue;
                    }
                    let cell = world.at(gx, gy);
                    if cell.kind != Kind::Ground {
                        continue;
                    }
                    let (nx, ny) = (gx as f32 - fx as f32, gy as f32 - fy as f32);
                    let nl = nx.hypot(ny).max(1.0);
                    let entry = wall_load.entry((gx, gy)).or_insert((0.0, 0.0, 0.0, cell.material));
                    if excess > entry.0 {
                        *entry = (excess, nx / nl, ny / nl, cell.material);
                    }
                }
            }
        }

        // 3. Accumulate fatigue damage with real wall-thickness measurement & crack-tip stress concentration.
        let mut newly_cracked: Vec<(i32, i32)> = Vec::new();
        let mut breaches: Vec<((i32, i32), [f32; 2], f32, u16, bool)> = Vec::new();
        let mut peak = 0.0f32;

        // Propagate pressure stress from inner wall faces into already-cracked outer layers (so cracks grow right through!).
        let mut active_walls: Vec<((i32, i32), f32, f32, f32, u16)> =
            wall_load.iter().map(|(&(x, y), &(ex, nx, ny, m))| ((x, y), ex, nx, ny, m)).collect();

        // Add one-step crack-tip continuation into intact wall pixels immediately ahead of cracked pixels under load.
        let mut tip_additions = Vec::new();
        for &((gx, gy), ex, nx, ny, _) in &active_walls {
            if self.damage.get(&(gx, gy)).copied().unwrap_or(0.0) >= 0.42 {
                let tx = gx + nx.round() as i32;
                let ty = gy + ny.round() as i32;
                if !is_outer_wall(tx, ty) && !wall_load.contains_key(&(tx, ty)) {
                    let c = world.at(tx, ty);
                    if c.kind == Kind::Ground {
                        tip_additions.push(((tx, ty), ex * 1.15, nx, ny, c.material));
                    }
                }
            }
        }
        active_walls.extend(tip_additions);

        // Build fast lookup of currently loaded positions for overlay + breach checks.
        let mut stress_map: HashMap<(i32, i32), f32> = HashMap::new();

        for ((gx, gy), excess, nx, ny, mat_id) in active_walls {
            // Measure local remaining intact wall thickness along outward normal `(nx, ny)`.
            let mut t_px = 1i32;
            for step in 1..=14 {
                let sx = gx + (nx * step as f32).round() as i32;
                let sy = gy + (ny * step as f32).round() as i32;
                if sx < 0 || sy < 0 || sx >= w || sy >= h || world.at(sx, sy).kind != Kind::Ground {
                    break;
                }
                // Already-cracked pixels contribute far less load-bearing thickness!
                if self.damage.get(&(sx, sy)).copied().unwrap_or(0.0) < 0.55 {
                    t_px += 1;
                }
            }
            let mat_name = world.sim.table.get(MaterialId(mat_id)).map_or("", |m| m.name.as_str());
            let ws = wall_strength(mat_name);
            let cap = (ws.burst_excess * (t_px as f32 / 3.0).powf(0.85)).max(0.08);
            let ratio = excess / cap;
            peak = peak.max(ratio);
            stress_map.insert((gx, gy), ratio.min(1.5));

            // Below 50% of burst strength, walls hold elastically without cracking!
            if ratio < 0.50 {
                continue;
            }

            // Stress concentration near existing cracks makes fractures localize along crisp fault lines.
            let mut near_crack = false;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx != 0 || dy != 0) && self.damage.get(&(gx + dx, gy + dy)).copied().unwrap_or(0.0) >= 0.45 {
                        near_crack = true;
                        break;
                    }
                }
                if near_crack {
                    break;
                }
            }
            let tip_k = if near_crack { 2.6 } else { 1.0 };
            // Small deterministic jitter breaks perfect circle symmetry so one weak point initiates the first crack!
            let jitter = 0.72 + 0.56 * hash01(gx, gy);
            let rate = ((ratio - 0.48) * 1.45 * tip_k * jitter).clamp(0.0, 6.0);
            let prev = self.damage.get(&(gx, gy)).copied().unwrap_or(0.0);
            let next = (prev + rate * tick_dt).min(1.5);
            self.damage.insert((gx, gy), next);

            if next >= 0.45 && self.cracked_vis.insert((gx, gy)) {
                newly_cracked.push((gx, gy));
            }
            if next >= 1.0 {
                breaches.push(((gx, gy), [nx, ny], excess, mat_id, ws.brittle));
            }
        }

        // Gently relax very light elastic fatigue when pressure drops, while keeping permanent hairline cracks (>= 0.45)!
        self.damage.retain(|&(x, y), dmg| {
            if world.at(x, y).kind != Kind::Ground {
                return false;
            }
            if !stress_map.contains_key(&(x, y)) && *dmg < 0.45 {
                *dmg -= tick_dt * 0.18;
                return *dmg > 0.02;
            }
            true
        });
        self.cracked_vis.retain(|k| self.damage.contains_key(k));

        // 4. Darken newly cracked pixels right in the GPU ground picture (visible dark hairline cracks!).
        for (cx, cy) in &newly_cracked {
            let dark: Vec<Option<[u8; 3]>> = jp_scene::look::ground_colours(world.sim, *cx, *cy, *cx + 1, *cy + 1)
                .into_iter()
                .map(|c| c.map(|[r, g, b]| [(r as f32 * 0.34) as u8, (g as f32 * 0.34) as u8, (b as f32 * 0.38) as u8]))
                .collect();
            world.live.set_ground(*cx, *cy, 1, 1, &dark);
        }
        if !newly_cracked.is_empty() {
            let (sx, sy) = newly_cracked[0];
            self.fx.extend_from_slice(&[FX_SPALL, sx as f32 + 0.5, sy as f32 + 0.5, 3.0, 0.75, 0.0]);
        }

        // 5. Rupture breached wall points: break a realistic jagged opening through the full wall thickness,
        //    throw real debris chips, emit burst FX, and fire a pressurized hydraulic blowdown jet!
        let mut broken_cells: HashSet<(i32, i32)> = HashSet::new();
        let mut jet_sites: Vec<((i32, i32), [f32; 2], f32)> = Vec::new();
        // Limit to at most 4 distinct rupture sites per sense tick so bursts feel crisp, staggered, and calm.
        breaches.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        for ((bx, by), norm, excess, mat_id, brittle) in breaches {
            if jet_sites.len() >= 4 {
                break;
            }
            if jet_sites.iter().any(|((ox, oy), _, _)| ((bx - ox) as f32).hypot((by - oy) as f32) < 6.0) {
                continue;
            }
            // March all the way through the wall along `norm` to punch a clean breach through!
            let half_w: i32 = if brittle { 3 } else { 2 };
            let (tx, ty) = (-norm[1], norm[0]); // tangent along wall
            let mut any_broken = false;

            for along in -1..=10 {
                let px0 = bx as f32 + norm[0] * along as f32;
                let py0 = by as f32 + norm[1] * along as f32;
                let mut hit_ground = false;
                for side in -half_w..=half_w {
                    let gx = (px0 + tx * side as f32).round() as i32;
                    let gy = (py0 + ty * side as f32).round() as i32;
                    if is_outer_wall(gx, gy) || gy >= h - 1 {
                        continue;
                    }
                    if world.at(gx, gy).kind != Kind::Ground {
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
                    }
                    let spd = (3.5 + excess * 4.5).clamp(3.0, 9.5);
                    for (qx, qy, dmat) in debris_list {
                        if let Some(dm) = dmat {
                            let spread = (self.next_f32() - 0.5) * 2.4;
                            let vx = norm[0] * spd + tx * spread;
                            let vy = norm[1] * spd + ty * spread + 1.0;
                            world.place(qx as f32 + 0.5, qy as f32 + 0.5, [vx, vy], dm);
                        }
                    }
                }
                if along >= 2 && !hit_ground {
                    break;
                }
            }

            if any_broken {
                jet_sites.push(((bx, by), norm, excess));
                let variant = if brittle { 1.0 } else { 0.0 };
                self.fx.extend_from_slice(&[FX_VESSEL_BURST, bx as f32 + 0.5, by as f32 + 0.5, (5.0 + excess * 4.0).min(12.0), variant, f32::from(mat_id)]);
            }
        }

        // 6. Launch pressurized hydraulic blowdown jet out through every freshly opened breach!
        for ((bx, by), norm, excess) in jet_sites {
            let jet_v = (4.5 + excess * 6.5).clamp(4.0, 11.5);
            // Apply directed outward impulse to the compressed pocket right behind the breach.
            let back_x = (bx as f32 - norm[0] * 6.0).round() as i32;
            let back_y = (by as f32 - norm[1] * 6.0).round() as i32;
            let rad = 9;
            let x0 = (back_x - rad).max(border);
            let y0 = (back_y - rad).max(border);
            let x1 = (back_x + rad + 1).min(w - border);
            let y1 = (back_y + rad + 1).min(h - 1);
            if x0 < x1 && y0 < y1 {
                world.live.impulse(x0, y0, x1, y1, norm[0] * jet_v, norm[1] * jet_v, 0);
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
            if st >= 0.30 || dmg >= 0.45 {
                self.overlay.extend_from_slice(&[gx as f32 + 0.5, gy as f32 + 0.5, st.min(1.5), if dmg >= 0.45 { 1.0 } else { 0.0 }]);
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
    }
}
