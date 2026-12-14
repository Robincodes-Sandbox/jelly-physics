//! Measures the particle fill in sealed or narrowly vented cavities and turns sustained pressure into wall fractures.

use std::collections::{BTreeMap, HashSet};

use jp_play::Matter;

use super::{FX_VESSEL_BURST, Fill, Vessels, WallStrength, ground::Wall, hash01};
use crate::{explosives::FX_SPALL, strike::World};

const MAX_PRESSURISED_CAVITIES: usize = 6;

#[derive(Clone, Copy)]
struct Fault {
    wall: Wall,
    ratio: f32,
    score: f32,
    angle: f32,
    strength: WallStrength,
}

impl Vessels {
    fn measure_fill(&mut self, copy: &[f32]) {
        for p in self.occupied.drain(..) {
            self.occ[p] = 0;
        }
        let ncav = self.ground.cavities.len();
        self.fill.clear();
        self.fill.resize(ncav, Fill::default());
        if self.crowded_by_cavity.len() < ncav {
            self.crowded_by_cavity.resize_with(ncav, Vec::new);
        }
        for bucket in &mut self.crowded_by_cavity[..ncav] {
            bucket.clear();
        }
        let w = self.w as usize;
        for part in copy.as_chunks::<5>().0 {
            let x = part[0].floor() as i32;
            let y = part[1].floor() as i32;
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                continue;
            }
            let p = y as usize * w + x as usize;
            let Some(id) = self.ground.label(p) else { continue };
            let n = &mut self.occ[p];
            if *n == 0 {
                self.occupied.push(p);
            }
            *n = n.saturating_add(1);
            let fill = &mut self.fill[id];
            if *n == 2 {
                fill.crowded += 1;
                self.crowded_by_cavity[id].push(p);
            }
            fill.particles += 1;
            fill.grains += u64::from(self.grain.get(part[4] as usize).copied().unwrap_or(false));
        }
    }

    fn pressure(&self, id: usize) -> Option<(f32, bool)> {
        let fill = self.fill[id];
        let avg = fill.particles as f32 / self.ground.cavities[id].area as f32;
        let granular = fill.grains * 2 >= fill.particles;
        let min_avg = if granular { 0.92 } else { 1.02 };
        if avg < min_avg || fill.crowded == 0 {
            return None;
        }

        let w = self.w as usize;
        let h = self.h as usize;
        let crowded = &self.crowded_by_cavity[id];
        let stride = (crowded.len() / 160).max(1);
        let mut core = 0.0f32;
        for &p in crowded.iter().step_by(stride) {
            let x = p % w;
            let y = p / w;
            if x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
                continue;
            }
            let (mut sum, mut count) = (0u32, 0u32);
            for row in [p - w, p, p + w] {
                for q in row - 1..=row + 1 {
                    if self.ground.label(q) == Some(id) && self.occ[q] > 0 {
                        sum += u32::from(self.occ[q]);
                        count += 1;
                    }
                }
            }
            if count >= 5 {
                core = core.max(sum as f32 / count as f32);
            }
        }
        self.ground.cavities[id].pressure(avg, core, granular)
    }

    /// Measures remaining intact wall thickness (in pixels) marching outward from `(gx, gy)` along `(nx, ny)`.
    fn wall_thickness(&self, gx: i32, gy: i32, nx: f32, ny: f32, max_steps: i32) -> i32 {
        let mut t_px = 1i32;
        for step in 1..=max_steps {
            let sx = gx + (nx * step as f32).round() as i32;
            let sy = gy + (ny * step as f32).round() as i32;
            if self.ground.material(sx, sy) == 0 {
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
        let d = Self::density(world.sim);
        let border = jp_scene::scenes::WALL * d;
        let max_thick_steps = (14 * d).min(48);
        let ref_thick = 3.0 * d as f32;
        let can_fill = self.needs_particles(world.sim, world.live.particles());
        let revision = world.sim.world.revision();
        let terrain_changed = self.last_ground_revision.replace(revision) != Some(revision);
        if !can_fill
            && self.peak_stress == 0.0
            && self.damage.len() == self.cracked_vis.len()
            && self.bodies.damage.is_empty()
            && (!terrain_changed || self.damage.is_empty())
        {
            return;
        }
        let copy_tick = world.sensed.copy_tick;
        if can_fill && copy_tick <= self.last_copy_tick {
            return;
        }
        let tick_dt = if can_fill && self.last_copy_tick > 0.0 { ((copy_tick - self.last_copy_tick) as f32 * dt).clamp(dt, 0.25) } else { dt };
        if can_fill {
            self.last_copy_tick = copy_tick;
            if !self.ground.cavities.is_empty() {
                self.measure_fill(&world.sensed.copy);
            }
        }
        let w = self.w;
        let h = self.h;
        let is_outer_wall = |x: i32, y: i32| y < border || x < border || x >= w - border;
        let mut active_cavities = 0;

        // 3. Apply 360° hoop stress & grow multi-directional radial fault lines for every pressurized cavity!
        let mut stress_map = BTreeMap::<(i32, i32), f32>::new();
        let mut newly_cracked: Vec<(i32, i32)> = Vec::new();
        let mut peak = 0.0f32;

        // Collect cavities that actually breach this tick: (cavity_cx, cavity_cy, p_eff, breach_sites)
        struct BurstPlan {
            cx: f32,
            cy: f32,
            p_eff: f32,
            brittle: bool,
            faults: Vec<Fault>,
        }
        let mut burst_plans: Vec<BurstPlan> = Vec::new();

        for id in 0..if can_fill { self.ground.cavities.len() } else { 0 } {
            let Some((pressure, granular)) = self.pressure(id) else { continue };
            if active_cavities >= MAX_PRESSURISED_CAVITIES {
                break;
            }
            active_cavities += 1;
            let cav = &self.ground.cavities[id];
            // Score every inner boundary pixel around the perimeter.
            let mut candidates = Vec::with_capacity(cav.walls.len());

            for &wall in &cav.walls {
                let Wall { x: gx, y: gy, nx, ny, material: mat_id } = wall;
                let t_px = self.wall_thickness(gx, gy, nx, ny, max_thick_steps);
                let ws = self.strength_of(mat_id);
                let cap = (ws.burst_excess * (t_px as f32 / ref_thick).powf(0.85)).max(0.07);

                // Corner stress concentration: walls with 2+ solid orthogonal neighbors + concave inner corner.
                let mut ground_n = 0u32;
                for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    if self.ground.material(gx + ox, gy + oy) != 0 {
                        ground_n += 1;
                    }
                }
                let corner_k = if ground_n >= 3 { 1.30 } else { 1.0 };

                let ratio = (pressure / cap) * corner_k;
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
                    candidates.push(Fault { wall, ratio, score, angle, strength: ws });
                }
            }

            if candidates.is_empty() {
                continue;
            }

            // Pick up to `max_cracks` well-spaced radial fault origins around the 360° perimeter!
            candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
            let dom_ws = candidates[0].strength;
            let min_ang = if dom_ws.brittle { 0.85 } else { 1.65 };
            let mut chosen: Vec<Fault> = Vec::with_capacity(dom_ws.max_cracks);
            for cand in candidates {
                if chosen.len() >= dom_ws.max_cracks {
                    break;
                }
                let too_close = chosen.iter().any(|fault| {
                    let da = (cand.angle - fault.angle).abs();
                    da.min(std::f32::consts::TAU - da) < min_ang
                });
                if !too_close {
                    chosen.push(cand);
                }
            }

            // Grow every chosen radial crack outward from inner face through the wall thickness.
            let mut any_reached_failure = false;
            let mut fault_dmgs = Vec::with_capacity(chosen.len());

            for fault in chosen {
                let Fault { wall: Wall { x: gx, y: gy, nx, ny, .. }, ratio, .. } = fault;
                let speed_boost = if granular { 1.15 } else { 1.0 };
                let rate = ((ratio - 0.40) * 3.0 * speed_boost).clamp(0.0, 12.0);
                let prev = self.damage.get(&(gx, gy)).copied().unwrap_or(0.0);
                let next = (prev + rate * tick_dt).min(1.5);
                self.damage.insert((gx, gy), next);

                // March visible hairline crack pixels outward along `(nx, ny)` proportionally to `next`!
                let t_px = self.wall_thickness(gx, gy, nx, ny, max_thick_steps);
                let reach = ((next * 1.15).clamp(0.0, 1.0) * t_px as f32).ceil() as i32;
                let (tx, ty) = (-ny, nx);
                for step in 0..=reach {
                    let jag = if step == 0 { 0.0 } else { (hash01(gx + step * 7, gy - step * 11) - 0.5) * 1.3 };
                    let cx_p = (gx as f32 + nx * step as f32 + tx * jag).round() as i32;
                    let cy_p = (gy as f32 + ny * step as f32 + ty * jag).round() as i32;
                    if is_outer_wall(cx_p, cy_p) || cy_p >= h - 1 || self.ground.material(cx_p, cy_p) == 0 {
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
                fault_dmgs.push((fault, next));
            }

            if any_reached_failure {
                // In brittle solids (concrete, glass, brick, rock, plaster, ice), stored elastic hoop tension
                // snaps all active sibling cracks (>= 0.45) together so the ring shatters in ALL directions!
                // In ductile steel/wood, only cracks that individually reached >= 0.92 tear open.
                let sibling_thresh = if dom_ws.brittle { 0.35 } else { 0.92 };
                let faults: Vec<_> = fault_dmgs.into_iter().filter_map(|(fault, damage)| (damage >= sibling_thresh).then_some(fault)).collect();
                if !faults.is_empty() {
                    burst_plans.push(BurstPlan { cx: cav.cx, cy: cav.cy, p_eff: pressure, brittle: dom_ws.brittle, faults });
                }
            }
        }

        // Gently relax very light elastic fatigue when pressure drops, while keeping permanent hairline cracks (>= 0.38).
        self.damage.retain(|&(x, y), dmg| {
            if self.ground.material(x, y) == 0 {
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
        if let Some(&(sx, sy)) = newly_cracked.first() {
            newly_cracked.sort_unstable_by_key(|&(x, y)| (y, x));
            for run in newly_cracked.chunk_by(|a, b| a.1 == b.1 && a.0 + 1 == b.0) {
                let (x, y) = run[0];
                let x1 = x + run.len() as i32;
                let mut colours = jp_scene::look::ground_colours(world.sim, x, y, x1, y + 1);
                for [r, g, b] in colours.iter_mut().flatten() {
                    *r = (f32::from(*r) * 0.28) as u8;
                    *g = (f32::from(*g) * 0.28) as u8;
                    *b = (f32::from(*b) * 0.32) as u8;
                }
                world.live.set_ground(x, y, run.len(), 1, &colours);
            }
            self.fx.extend_from_slice(&[FX_SPALL, sx as f32 + 0.5, sy as f32 + 0.5, 3.0, 0.75, 0.0]);
        }

        // 5. Execute radial breaches, throw debris chips & pressurized jets, AND detach severed arcs as rigid bodies!
        let mut broken_cells: HashSet<(i32, i32)> = HashSet::new();
        for plan in burst_plans {
            let mut breach_pixels: Vec<(i32, i32)> = Vec::new();
            let mut jet_sites: Vec<((i32, i32), [f32; 2])> = Vec::new();

            for fault in plan.faults {
                let Wall { x: bx, y: by, nx, ny, material: mat_id } = fault.wall;
                let brittle = fault.strength.brittle;
                let half_w: i32 = if brittle { (2 * d).min(4) } else { d.min(2) };
                let (tx, ty) = (-ny, nx);
                let mut any_broken = false;

                for along in -1..=max_thick_steps {
                    let jag = if along <= 0 { 0.0 } else { (hash01(bx + along * 13, by - along * 7) - 0.5) * 1.4 };
                    let px0 = bx as f32 + nx * along as f32 + tx * jag;
                    let py0 = by as f32 + ny * along as f32 + ty * jag;
                    let mut hit_ground = false;
                    for side in -half_w..=half_w {
                        let gx = (px0 + tx * side as f32).round() as i32;
                        let gy = (py0 + ty * side as f32).round() as i32;
                        if is_outer_wall(gx, gy) || gy >= h - 1 || world.ground_material(gx, gy) == 0 {
                            continue;
                        }
                        hit_ground = true;
                        let cell_key = world.cell_of(gx, gy);
                        if !broken_cells.insert(cell_key) {
                            continue;
                        }
                        let pixels: Vec<(i32, i32)> = (0..4)
                            .map(|k| (cell_key.0 + k % 2, cell_key.1 + k / 2))
                            .filter(|&(qx, qy)| !is_outer_wall(qx, qy) && world.ground_material(qx, qy) != 0)
                            .collect();
                        if pixels.is_empty() {
                            continue;
                        }
                        let debris_list: Vec<_> =
                            pixels.iter().map(|&(qx, qy)| (qx, qy, world.props(world.ground_material(qx, qy)).and_then(|p| p.debris))).collect();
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
                let back_x = (*bx as f32 - norm[0] * (5.0 * d as f32)).round() as i32;
                let back_y = (*by as f32 - norm[1] * (5.0 * d as f32)).round() as i32;
                let rad = (8 * d).min(24);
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
                self.detach_fractured_shards(world, &breach_pixels, plan.cx, plan.cy, plan.p_eff, plan.brittle);
            }
        }

        // 6b. Evaluate sealed cavities, hoop stress, radial cracks & bursts on moving `jp-bodies` rigid bodies!
        let mut body_stress_points: Vec<[f32; 4]> = Vec::new();
        super::bodies::BodyVessels::step(self, world, can_fill, tick_dt, &mut peak, &mut body_stress_points);

        // 7. Rebuild compact stress & crack overlay array (`[x, y, stress, cracked]` per point).
        let had_overlay = !self.overlay.is_empty();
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
            if st >= 0.25 && !self.damage.contains_key(&(gx, gy)) && world.ground_material(gx, gy) != 0 {
                self.overlay.extend_from_slice(&[gx as f32 + 0.5, gy as f32 + 0.5, st.min(1.5), 0.0]);
                pts += 1;
            }
        }
        for pt in body_stress_points {
            if pts >= MAX_PTS {
                break;
            }
            self.overlay.extend_from_slice(&pt);
            pts += 1;
        }
        if had_overlay || !self.overlay.is_empty() {
            self.overlay_revision = self.overlay_revision.wrapping_add(1);
        }
        if self.fx.len() > 6 * 128 {
            let cut = self.fx.len() - 6 * 128;
            self.fx.drain(..cut);
        }
    }
}

impl super::ground::Cavity {
    pub(super) fn pressure(&self, avg: f32, core: f32, granular: bool) -> Option<(f32, bool)> {
        let mut pressure = if granular {
            (avg - 0.90).max(0.0) * 1.85 + (core - 1.35).max(0.0) * 0.45 + (core - 2.00).max(0.0) * 1.35
        } else {
            (avg - 1.01).max(0.0) * 1.45 + (core - 1.60).max(0.0) * 0.22 + (core - 2.25).max(0.0) * 1.15
        };
        if self.vent_px > 0 {
            // Flow through the real opening already lowers the measured bulk
            // load. Discount local spikes on the scale of the open fraction
            // of a chamber span. A passing jet alone cannot load the whole rim.
            let span = (self.area as f32).sqrt();
            let retained = span / (span + self.vent_px as f32);
            pressure = pressure.min(5.0 * (avg - 1.0).max(0.0)) * retained;
        }
        (pressure > 0.03).then_some((pressure, granular))
    }
}
