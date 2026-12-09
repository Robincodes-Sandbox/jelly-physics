//! Separates unsupported terrain adjacent to a vessel breach.

use jp_bodies::{Launch, Mask};
use jp_play::Matter;
use jp_sim::PixelRect;

use super::{MAX_VESSEL_RADIUS, Vessels, ground::DIRS};
use crate::{explosives::FX_SPALL, strike::{self, World}};

/// Keep shard work proportional to the largest vessel the tool can stamp (scaled by density^2 at runtime).
const BASE_MAX_SHARD_PX: usize = 2_800;
const MAX_ACTIVE_BODIES: usize = 120;

impl Vessels {
    /// Detaches severed vessel/wall arcs produced by an explosion (`explosives.rs`) into real flying rigid-body shards.
    pub(crate) fn detach_after_blast(&mut self, world: &mut World<'_>, cuts: &[PixelRect]) {
        if self.w <= 0 || self.h <= 0 || cuts.is_empty() {
            return;
        }
        let mut breach_pixels: Vec<(i32, i32)> = Vec::new();
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for r in cuts {
            self.clear_rect(r.x0, r.y0, r.x1, r.y1);
            for y in r.y0.max(0)..r.y1.min(self.h) {
                for x in r.x0.max(0)..r.x1.min(self.w) {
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
        self.detach_fractured_shards(world, &breach_pixels, cx, cy, 0.85, true);
    }

    /// Inspects fixed-ground wall sections bordering freshly broken cracks: whenever cracks split a vessel into
    /// 2+ disconnected pieces (or break an upper arc free from a floor-anchored base), converts each
    /// unanchored shard into a real falling, colliding `jp-bodies` rigid body kicked radially outward!
    pub(super) fn detach_fractured_shards(
        &mut self,
        world: &mut World<'_>,
        breach_pixels: &[(i32, i32)],
        cx: f32,
        cy: f32,
        p_eff: f32,
        brittle: bool,
    ) {
        let w = self.w;
        let h = self.h;
        let d = Self::density(world.sim);
        let d2 = (d as usize).saturating_mul(d as usize);
        let max_shard_px = (BASE_MAX_SHARD_PX * d2).min(24_000);
        let max_r = MAX_VESSEL_RADIUS * d;
        let max_mask_px = (2 * max_r + 1).saturating_mul(2 * max_r + 1);
        let small_chip_px = 160 * d2;
        let border = jp_scene::scenes::WALL * d;
        let is_outer_wall = |x: i32, y: i32| y < border || x < border || x >= w - border;
        // A later seed can reach a component whose search stopped at an anchor or at the size limit.
        if self.visit_gen > u32::MAX - 2 {
            self.visit.fill(0);
            self.visit_gen = 0;
        }
        let seen = self.next_gen();
        let supported = self.next_gen();

        // Gather intact fixed-ground seed pixels right beside the freshly punched cracks.
        let mut seeds: Vec<(i32, i32)> = Vec::new();
        for &(bx, by) in breach_pixels {
            for oy in -2..=2 {
                for ox in -2..=2 {
                    let nx = bx + ox;
                    let ny = by + oy;
                    if nx >= border && nx < w - border && ny >= border && ny < h - 1 && world.ground_material(nx, ny) != 0 {
                        seeds.push((nx, ny));
                    }
                }
            }
        }

        seeds.sort_unstable_by_key(|&(x, y)| (y, x));
        seeds.dedup();
        let mut pieces = Vec::new();
        let mut queue = Vec::with_capacity(512);
        let mut has_anchored = false;

        for (sx, sy) in seeds {
            let seed = (sy * w + sx) as usize;
            if matches!(self.visit[seed], mark if mark == seen || mark == supported) {
                continue;
            }
            self.visit[seed] = seen;
            queue.clear();
            queue.push((sx, sy));

            let (mut x0, mut y0, mut x1, mut y1) = (sx, sy, sx, sy);
            let mut head = 0;
            let mut anchored = false;
            while let Some(&(x, y)) = queue.get(head) {
                head += 1;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                if queue.len() > max_shard_px || (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > max_mask_px {
                    anchored = true;
                    break;
                }
                for (dx, dy) in DIRS {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        anchored = true;
                        break;
                    }
                    let at = (ny * w + nx) as usize;
                    if self.visit[at] == seen || world.ground_material(nx, ny) == 0 {
                        continue;
                    }
                    if self.visit[at] == supported || is_outer_wall(nx, ny) {
                        anchored = true;
                        break;
                    }
                    self.visit[at] = seen;
                    queue.push((nx, ny));
                }
                if anchored {
                    break;
                }
            }
            if anchored {
                has_anchored = true;
                for &(x, y) in &queue {
                    self.visit[(y * w + x) as usize] = supported;
                }
            } else {
                pieces.push(queue.clone());
            }
        }

        let free_count = pieces.len();
        // Detach unanchored pieces whenever:
        // - cracks split a floating vessel into >= 2 disconnected shards, OR
        // - cracks broke an upper shard free from a floor-anchored base, OR
        // - a small chipped brittle chunk broke off.
        let should_detach_all_free = free_count >= 2 || (free_count >= 1 && has_anchored);
        if !should_detach_all_free && !(brittle && pieces.iter().any(|p| p.len() <= small_chip_px)) {
            return;
        }

        let s = world.sim.settings.pixel_size_m;
        let body_min = (world.sim.settings.hold.body_min_px as usize).max(8 * d2);

        let mut body_count = world.sim.bodies.iter().count();
        for mut piece in pieces {
            if !should_detach_all_free && piece.len() > small_chip_px {
                continue;
            }

            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            let (mut mx, mut my) = (0.0f32, 0.0f32);
            piece.sort_unstable_by_key(|&(x, y)| (y, x));
            let mut snapshot: Vec<(i32, i32, u16, u8)> = Vec::with_capacity(piece.len());
            for (x, y) in piece {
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

            let mut want_body = snapshot.len() >= body_min;
            if want_body && body_count >= MAX_ACTIVE_BODIES {
                // At body cap, shatter small broken pieces into debris instead of leaving them floating mid-air.
                if snapshot.len() <= small_chip_px {
                    want_body = false;
                } else {
                    continue;
                }
            }
            let mut debris = Vec::new();
            if !want_body {
                debris.extend(snapshot.iter().filter_map(|&(x, y, mat, _)| world.props(mat).and_then(|p| p.debris).map(|m| (x, y, m))));
                // Solids without a debris material (e.g. steel) still detach cleanly as spark-flashed splinters
                // instead of remaining stuck floating in mid-air.
                if !debris.is_empty() && !world.live.can_place_particles(debris.len()) {
                    continue;
                }
                if debris.is_empty() {
                    self.fx.extend_from_slice(&[FX_SPALL, mx, my, 3.0, 0.9, 0.0]);
                }
            }

            if want_body {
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
                if world.sim.bodies.add(&world.sim.table, &world.sim.settings, mask, x0 as f32 * s, y0 as f32 * s, launch).is_none() {
                    continue;
                }
                self.detached_shards += 1;
                body_count += 1;
            }

            for run in snapshot.chunk_by(|a, b| a.1 == b.1 && a.0 + 1 == b.0) {
                let (x, y, _, _) = run[0];
                world.sim.erase_ground(PixelRect { x0: x, y0: y, x1: x + run.len() as i32, y1: y + 1 });
                for &(px, py, _, _) in run {
                    self.damage.remove(&(px, py));
                    self.cracked_vis.remove(&(px, py));
                }
            }
            let e = jp_scene::look::EDGE_REACH_PX;
            strike::ground(world.sim, world.live, (x0 - e).max(0), (y0 - e).max(0), (x1 + e).min(w), (y1 + e).min(h));

            for (x, y, mat) in debris {
                let jitter = (self.next_f32() - 0.5) * 1.8;
                world.place(x as f32 + 0.5, y as f32 + 0.5, [ux * launch_spd + jitter, uy * launch_spd + 0.8], mat);
            }
        }
    }
}
