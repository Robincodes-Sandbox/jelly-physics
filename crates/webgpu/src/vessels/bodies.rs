//! Pressure cavities, overpressure cracking & blast shattering on moving `jp-bodies` rigid bodies.
//!
//! Each rigid body's cavity topology is computed once in its own mask frame and cached by `(body_id, edits)`.
//! Solid shards without an enclosed cavity are cached as empty (`has_cavity = false`) so they add zero per-tick
//! work. Closed moving vessels (such as detached intact rings or drawn hollow bodies) accumulate fatigue damage
//! in body-local coordinates so cracks stay locked to the ring as it falls, rolls, or spins, and rupture cleanly
//! into flying rigid-body shards via `Bodies::edit`.

mod scan;
use scan::{BodyCache, measure_body_pressure};
use std::collections::{HashMap, HashSet};

use jp_bodies::{Mask, Pose};
use jp_gpu::MAX_FACE_SPEED_M_S;
use jp_play::Matter;

use super::{
    FX_VESSEL_BURST, Fill, Vessels, WallStrength,
    ground::{DIRS, Wall},
    hash01,
};
use crate::{explosives::FX_SPALL, strike::World};

const MAX_ACTIVE_BODIES: usize = 120;
const MAX_BODY_BURSTS_PER_TICK: usize = 4;

/// Active cavity-bearing body snapshot for the current tick's readback.
struct ActiveBody {
    id: u32,
    pose: Pose,
    ox_px: f32,
    oy_px: f32,
    aabb: [f32; 4],
    w: i32,
    h: i32,
    occ: Vec<u16>,
    occupied: Vec<usize>,
    fill: Vec<Fill>,
    crowded: Vec<Vec<usize>>,
}

#[derive(Clone, Copy)]
struct BodyFault {
    wall: Wall,
    ratio: f32,
    score: f32,
    angle: f32,
    strength: WallStrength,
}

#[derive(Default)]
pub(super) struct BodyVessels {
    cache: HashMap<u32, BodyCache>,
    /// Body-local cumulative fatigue damage: `(body_id, u, v) -> 0..1.5`.
    pub(super) damage: HashMap<(u32, i32, i32), f32>,
    /// Scratch active list rebuilt only for bodies with `cavities.len() > 0`.
    active: Vec<ActiveBody>,
    /// Reusable BFS queue for one-time body mask cavity scans.
    queue: Vec<usize>,
}

impl BodyVessels {
    /// Evaluates over-compressed matter inside rigid-body cavities, grows body-local radial cracks,
    /// appends world-transformed stress/crack overlay points, and splits ruptured bodies via `Bodies::edit`.
    pub(super) fn step(vessels: &mut Vessels, world: &mut World<'_>, can_fill: bool, tick_dt: f32, peak: &mut f32, stress_points: &mut Vec<[f32; 4]>) {
        let s = world.sim.settings.pixel_size_m;
        if s <= 0.0 {
            return;
        }
        let d = Vessels::density(world.sim);
        let max_thick_steps = (14 * d).min(48);
        let ref_thick = 3.0 * d as f32;

        // 1. Collect active cavity-bearing rigid bodies with their current poses and world AABBs.
        vessels.bodies.active.clear();
        for (body, pose) in world.sim.bodies.iter() {
            let Some(cached) = vessels.bodies.cache.get(&body.id) else { continue };
            if cached.cavities.is_empty() {
                continue;
            }
            let (ox_px, oy_px) = (pose.x_m / s, pose.y_m / s);
            let aabb = body_aabb(ox_px, oy_px, cached.w, cached.h, pose.cos, pose.sin);
            let ncav = cached.cavities.len();
            vessels.bodies.active.push(ActiveBody {
                id: body.id,
                pose,
                ox_px,
                oy_px,
                aabb,
                w: cached.w,
                h: cached.h,
                occ: vec![0; (cached.w * cached.h) as usize],
                occupied: Vec::new(),
                fill: vec![Fill::default(); ncav],
                crowded: vec![Vec::new(); ncav],
            });
        }

        if vessels.bodies.active.is_empty() {
            vessels.bodies.damage.clear();
            return;
        }

        // 2. Tally particles inside every active body's sealed cavities (O(1) AABB reject per body).
        if can_fill {
            for part in world.sensed.copy.as_chunks::<5>().0 {
                let px = part[0];
                let py = part[1];
                let is_grain = u64::from(vessels.grain.get(part[4] as usize).copied().unwrap_or(false));
                for ab in &mut vessels.bodies.active {
                    if px < ab.aabb[0] || px > ab.aabb[2] || py < ab.aabb[1] || py > ab.aabb[3] {
                        continue;
                    }
                    let dx = px - ab.ox_px;
                    let dy = py - ab.oy_px;
                    let u = (dx * ab.pose.cos + dy * ab.pose.sin).floor() as i32;
                    let v = (-dx * ab.pose.sin + dy * ab.pose.cos).floor() as i32;
                    let Some(cached) = vessels.bodies.cache.get(&ab.id) else { continue };
                    let Some(cid) = cached.label_at(u, v) else { continue };
                    let idx = (v * ab.w + u) as usize;
                    let n = &mut ab.occ[idx];
                    if *n == 0 {
                        ab.occupied.push(idx);
                    }
                    *n = n.saturating_add(1);
                    let fill = &mut ab.fill[cid];
                    if *n == 2 {
                        fill.crowded += 1;
                        ab.crowded[cid].push(idx);
                    }
                    fill.particles += 1;
                    fill.grains += is_grain;
                }
            }
        }

        // 3. Score hoop stress, accumulate body-local damage, collect overlay points & burst plans.
        struct BodyBurstPlan {
            body_id: u32,
            cx_local: f32,
            cy_local: f32,
            p_eff: f32,
            brittle: bool,
            faults: Vec<BodyFault>,
        }
        let mut burst_plans: Vec<BodyBurstPlan> = Vec::new();
        let mut active_stress: HashMap<(u32, i32, i32), f32> = HashMap::new();
        let mut newly_cracked_world: Option<(f32, f32)> = None;

        // Snapshot active body list so we can read `vessels.bodies.cache` and mutate `vessels.bodies.damage`.
        let active_bodies = std::mem::take(&mut vessels.bodies.active);
        for ab in &active_bodies {
            let Some(cached) = vessels.bodies.cache.get(&ab.id) else { continue };
            let Some((body, _)) = world.sim.bodies.get(ab.id) else { continue };
            let mask = &body.mask;

            for (cid, cav) in cached.cavities.iter().enumerate() {
                if !can_fill {
                    break;
                }
                let Some((pressure, granular)) = measure_body_pressure(ab, cached, cid) else { continue };
                let mut candidates = Vec::with_capacity(cav.walls.len());

                for &wall in &cav.walls {
                    let Wall { x: gx, y: gy, nx, ny, material: mat_id } = wall;
                    let t_px = body_wall_thickness(mask, &vessels.bodies.damage, ab.id, (gx, gy), (nx, ny), max_thick_steps);
                    let ws = vessels.strength_of(mat_id);
                    let cap = (ws.burst_excess * (t_px as f32 / ref_thick).powf(0.85)).max(0.07);

                    let mut solid_n = 0u32;
                    for (ox, oy) in DIRS {
                        if mask.at(gx + ox, gy + oy) != 0 {
                            solid_n += 1;
                        }
                    }
                    let corner_k = if solid_n >= 3 { 1.30 } else { 1.0 };
                    let ratio = (pressure / cap) * corner_k;
                    *peak = peak.max(ratio);
                    active_stress.entry((ab.id, gx, gy)).and_modify(|s| *s = s.max(ratio.min(1.5))).or_insert(ratio.min(1.5));

                    if ratio >= 0.42 {
                        let angle = (gy as f32 - cav.cy).atan2(gx as f32 - cav.cx);
                        let sector = ((angle + std::f32::consts::PI) * 3.5).floor() as i32;
                        let flaw = 0.80 + 0.40 * hash01(sector * 37 + ab.id as i32 * 13, sector * 91 + cav.cy as i32);
                        let existing = vessels.bodies.damage.get(&(ab.id, gx, gy)).copied().unwrap_or(0.0);
                        let score = ratio * flaw + existing * 1.4;
                        candidates.push(BodyFault { wall, ratio, score, angle, strength: ws });
                    }
                }

                if candidates.is_empty() {
                    continue;
                }
                candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
                let dom_ws = candidates[0].strength;
                let min_ang = if dom_ws.brittle { 0.85 } else { 1.65 };
                let mut chosen: Vec<BodyFault> = Vec::with_capacity(dom_ws.max_cracks);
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

                let mut any_reached_failure = false;
                let mut fault_dmgs = Vec::with_capacity(chosen.len());

                for fault in chosen {
                    let Wall { x: gx, y: gy, nx, ny, .. } = fault.wall;
                    let speed_boost = if granular { 1.15 } else { 1.0 };
                    let rate = ((fault.ratio - 0.40) * 3.0 * speed_boost).clamp(0.0, 12.0);
                    let prev = vessels.bodies.damage.get(&(ab.id, gx, gy)).copied().unwrap_or(0.0);
                    let next = (prev + rate * tick_dt).min(1.5);
                    vessels.bodies.damage.insert((ab.id, gx, gy), next);

                    let t_px = body_wall_thickness(mask, &vessels.bodies.damage, ab.id, (gx, gy), (nx, ny), max_thick_steps);
                    let reach = ((next * 1.15).clamp(0.0, 1.0) * t_px as f32).ceil() as i32;
                    let (tx, ty) = (-ny, nx);
                    for step in 0..=reach {
                        let jag = if step == 0 { 0.0 } else { (hash01(gx + step * 7, gy - step * 11) - 0.5) * 1.3 };
                        let cx_p = (gx as f32 + nx * step as f32 + tx * jag).round() as i32;
                        let cy_p = (gy as f32 + ny * step as f32 + ty * jag).round() as i32;
                        if mask.at(cx_p, cy_p) == 0 {
                            continue;
                        }
                        let d_here = (next - step as f32 * 0.06).max(0.0);
                        let prev_cell = vessels.bodies.damage.get(&(ab.id, cx_p, cy_p)).copied().unwrap_or(0.0);
                        if d_here > prev_cell {
                            vessels.bodies.damage.insert((ab.id, cx_p, cy_p), d_here);
                            if prev_cell < 0.38 && d_here >= 0.38 && newly_cracked_world.is_none() {
                                newly_cracked_world = Some(local_to_world(ab.ox_px, ab.oy_px, ab.pose, cx_p as f32 + 0.5, cy_p as f32 + 0.5));
                            }
                        }
                        active_stress.entry((ab.id, cx_p, cy_p)).and_modify(|s| *s = s.max(fault.ratio.min(1.5))).or_insert(fault.ratio.min(1.5));
                    }

                    if next >= 1.0 {
                        any_reached_failure = true;
                    }
                    fault_dmgs.push((fault, next));
                }

                if any_reached_failure && burst_plans.len() < MAX_BODY_BURSTS_PER_TICK {
                    let sibling_thresh = if dom_ws.brittle { 0.35 } else { 0.92 };
                    let faults: Vec<_> = fault_dmgs.into_iter().filter_map(|(fault, damage)| (damage >= sibling_thresh).then_some(fault)).collect();
                    if !faults.is_empty() {
                        burst_plans.push(BodyBurstPlan {
                            body_id: ab.id,
                            cx_local: cav.cx,
                            cy_local: cav.cy,
                            p_eff: pressure,
                            brittle: dom_ws.brittle,
                            faults,
                        });
                    }
                }
            }
        }

        if let Some((sx, sy)) = newly_cracked_world {
            vessels.fx.extend_from_slice(&[FX_SPALL, sx, sy, 3.0, 0.75, 0.0]);
        }

        // Gently relax sub-crack elastic fatigue on rigid bodies when pressure drops.
        vessels.bodies.damage.retain(|&(id, u, v), dmg| {
            let valid = world.sim.bodies.get(id).is_some_and(|(b, _)| b.mask.at(u, v) != 0);
            if !valid {
                return false;
            }
            if !active_stress.contains_key(&(id, u, v)) && *dmg < 0.38 {
                *dmg -= tick_dt * 0.16;
                return *dmg > 0.02;
            }
            true
        });

        // 4. Execute radial fractures on ruptured rigid bodies via `Bodies::edit`!
        let mut ruptured_ids: HashSet<u32> = HashSet::new();
        for plan in burst_plans {
            if !ruptured_ids.insert(plan.body_id) {
                continue;
            }
            let Some((body, pose)) = world.sim.bodies.get(plan.body_id) else { continue };
            let (bw, bh) = (body.mask.w, body.mask.h);
            let (ox_px, oy_px) = (pose.x_m / s, pose.y_m / s);
            let (wcx, wcy) = local_to_world(ox_px, oy_px, pose, plan.cx_local, plan.cy_local);

            let mut remove_set: HashSet<u32> = HashSet::new();
            let mut jet_sites: Vec<((f32, f32), [f32; 2])> = Vec::new();

            for fault in &plan.faults {
                let Wall { x: bx, y: by, nx, ny, material: mat_id } = fault.wall;
                let half_w: i32 = if fault.strength.brittle { (2 * d).min(4) } else { d.min(2) };
                let (tx, ty) = (-ny, nx);
                let mut any_hit = false;

                for along in -1..=max_thick_steps {
                    let jag = if along <= 0 { 0.0 } else { (hash01(bx + along * 13, by - along * 7) - 0.5) * 1.4 };
                    let px0 = bx as f32 + nx * along as f32 + tx * jag;
                    let py0 = by as f32 + ny * along as f32 + ty * jag;
                    let mut hit_solid = false;
                    for side in -half_w..=half_w {
                        let gx = (px0 + tx * side as f32).round() as i32;
                        let gy = (py0 + ty * side as f32).round() as i32;
                        if gx < 0 || gy < 0 || gx >= bw || gy >= bh || body.mask.at(gx, gy) == 0 {
                            continue;
                        }
                        hit_solid = true;
                        any_hit = true;
                        remove_set.insert((gy * bw + gx) as u32);
                    }
                    if along >= 2 && !hit_solid {
                        break;
                    }
                }

                if any_hit {
                    let (wbx, wby) = local_to_world(ox_px, oy_px, pose, bx as f32 + 0.5, by as f32 + 0.5);
                    let wnx = nx * pose.cos - ny * pose.sin;
                    let wny = nx * pose.sin + ny * pose.cos;
                    jet_sites.push(((wbx, wby), [wnx, wny]));
                    let variant = if plan.brittle { 1.0 } else { 0.0 };
                    vessels.fx.extend_from_slice(&[FX_VESSEL_BURST, wbx, wby, (5.0 + plan.p_eff * 4.0).min(12.0), variant, f32::from(mat_id)]);
                }
            }

            if remove_set.is_empty() {
                continue;
            }
            let remove: Vec<u32> = remove_set.into_iter().collect();
            let removed_count = remove.len() as u32;
            let edited = {
                let table = &world.sim.table;
                let settings = &world.sim.settings;
                world.sim.bodies.edit(table, settings, plan.body_id, &remove)
            };
            let Ok(done) = edited else { continue };

            vessels.ruptured_cells += (removed_count / 4).max(1);
            vessels.bodies.damage.retain(|&(id, _, _), _| id != plan.body_id);
            vessels.bodies.cache.remove(&plan.body_id);

            // Spawn flying debris particles from the carved crack band.
            let spd = (3.0 + plan.p_eff * 4.0).clamp(2.5, 8.0);
            spawn_removed_debris(vessels, world, &done.removed, done.old_pose, wcx, wcy, spd);

            // Kick every resulting shard radially outward from the cavity center and clean up tiny splinters.
            let launch_spd = (1.3 + plan.p_eff * 2.1).clamp(1.2, 4.2);
            let piece_count = done.pieces.len();
            if piece_count > 1 {
                vessels.detached_shards += piece_count as u32;
            }
            launch_split_pieces(vessels, world, &done.pieces, wcx, wcy, launch_spd, d);

            // Launch pressurized blowdown jets out through every freshly opened breach.
            let border = jp_scene::scenes::WALL * d;
            let w_world = vessels.w;
            let h_world = vessels.h;
            for ((wbx, wby), norm) in &jet_sites {
                let jet_v = (3.8 + plan.p_eff * 5.2).clamp(3.2, 9.5);
                let back_x = (wbx - norm[0] * (5.0 * d as f32)).round() as i32;
                let back_y = (wby - norm[1] * (5.0 * d as f32)).round() as i32;
                let rad = (8 * d).min(24);
                let x0 = (back_x - rad).max(border);
                let y0 = (back_y - rad).max(border);
                let x1 = (back_x + rad + 1).min(w_world - border);
                let y1 = (back_y + rad + 1).min(h_world - 1);
                if x0 < x1 && y0 < y1 {
                    world.live.impulse(x0, y0, x1, y1, norm[0] * jet_v, norm[1] * jet_v, 0);
                }
            }
        }

        // 5. Append world-transformed strained & cracked pixels from surviving rigid-body vessels into `stress_points`.
        for ab in &active_bodies {
            if ruptured_ids.contains(&ab.id) {
                continue;
            }
            // Damaged/cracked pixels on this body.
            for (&(id, u, v), &dmg) in &vessels.bodies.damage {
                if id != ab.id {
                    continue;
                }
                let st = active_stress.get(&(id, u, v)).copied().unwrap_or(0.0).max(dmg);
                if st >= 0.28 || dmg >= 0.38 {
                    let (wx, wy) = local_to_world(ab.ox_px, ab.oy_px, ab.pose, u as f32 + 0.5, v as f32 + 0.5);
                    stress_points.push([wx, wy, st.min(1.5), if dmg >= 0.38 { 1.0 } else { 0.0 }]);
                }
            }
            for (&(id, u, v), &st) in &active_stress {
                if id != ab.id || st < 0.25 || vessels.bodies.damage.contains_key(&(id, u, v)) {
                    continue;
                }
                let (wx, wy) = local_to_world(ab.ox_px, ab.oy_px, ab.pose, u as f32 + 0.5, v as f32 + 0.5);
                stress_points.push([wx, wy, st.min(1.5), 0.0]);
            }
        }
        vessels.bodies.active = active_bodies;
    }

    /// Carves and shatters non-vehicle, non-puppet rigid bodies caught within an explosive blast radius,
    /// so C4 / nitro / confined gunpowder detonated inside a fallen ring blows it apart into flying shards.
    pub(super) fn shatter_in_blast(vessels: &mut Vessels, world: &mut World<'_>, cx: f32, cy: f32, reach_px: f32, w_kg: f32) {
        if world.sim.bodies.is_empty() || reach_px <= 1.0 {
            return;
        }
        let s = world.sim.settings.pixel_size_m;
        if s <= 0.0 {
            return;
        }
        let d = Vessels::density(world.sim);
        let max_r = (reach_px * 1.15).clamp(4.0, 48.0 * d as f32);

        // Identify candidate rigid bodies overlapping the blast AABB.
        let targets: Vec<(u32, Pose)> = world
            .sim
            .bodies
            .iter()
            .filter_map(|(body, pose)| {
                if body.driven() || world.sim.bodies.host_of(body.id).is_some() || world.sim.bodies.is_puppet(body.id) {
                    return None;
                }
                let (ox, oy) = (pose.x_m / s, pose.y_m / s);
                let aabb = body_aabb(ox, oy, body.mask.w, body.mask.h, pose.cos, pose.sin);
                if cx + max_r < aabb[0] || cx - max_r > aabb[2] || cy + max_r < aabb[1] || cy - max_r > aabb[3] {
                    return None;
                }
                Some((body.id, pose))
            })
            .collect();

        if targets.is_empty() {
            return;
        }

        let blast_power = (w_kg.cbrt() * 1.2).clamp(0.45, 2.2);
        for (body_id, pose) in targets {
            let Some((body, _)) = world.sim.bodies.get(body_id) else { continue };
            let (bw, bh) = (body.mask.w, body.mask.h);
            let (ox, oy) = (pose.x_m / s, pose.y_m / s);

            let mut remove = Vec::new();
            let mut hit_mat = 0u16;
            for v in 0..bh {
                for u in 0..bw {
                    let mat = body.mask.at(u, v);
                    if mat == 0 {
                        continue;
                    }
                    let (wx, wy) = local_to_world(ox, oy, pose, u as f32 + 0.5, v as f32 + 0.5);
                    let dist = (wx - cx).hypot(wy - cy);
                    let ws = vessels.strength_of(mat);
                    // Weaker / brittle materials shatter across a wider blast radius; steel requires near-contact.
                    let mat_factor = (0.24 / ws.burst_excess.max(0.08)).clamp(0.42, 1.35);
                    let eff_r = (reach_px * 0.85 * mat_factor).clamp(2.5, max_r);
                    if dist <= eff_r {
                        remove.push((v * bw + u) as u32);
                        if hit_mat == 0 {
                            hit_mat = mat;
                        }
                    }
                }
            }
            if remove.is_empty() {
                continue;
            }
            let removed_count = remove.len() as u32;
            let edited = {
                let table = &world.sim.table;
                let settings = &world.sim.settings;
                world.sim.bodies.edit(table, settings, body_id, &remove)
            };
            let Ok(done) = edited else { continue };

            vessels.ruptured_cells += (removed_count / 4).max(1);
            vessels.bodies.damage.retain(|&(id, _, _), _| id != body_id);
            vessels.bodies.cache.remove(&body_id);

            let debris_spd = (3.5 + blast_power * 2.5).clamp(2.8, 8.0);
            spawn_removed_debris(vessels, world, &done.removed, done.old_pose, cx, cy, debris_spd);

            let shard_spd = (2.0 + blast_power * 1.6).clamp(1.6, 5.2);
            if done.pieces.len() > 1 {
                vessels.detached_shards += done.pieces.len() as u32;
            }
            launch_split_pieces(vessels, world, &done.pieces, cx, cy, shard_spd, d);

            vessels.fx.extend_from_slice(&[FX_VESSEL_BURST, cx, cy, (5.0 + blast_power * 3.0).min(12.0), 1.0, f32::from(hit_mat)]);
        }
    }
}

fn body_wall_thickness(mask: &Mask, damage: &HashMap<(u32, i32, i32), f32>, body_id: u32, (gx, gy): (i32, i32), (nx, ny): (f32, f32), max_steps: i32) -> i32 {
    let mut t_px = 1i32;
    for step in 1..=max_steps {
        let sx = gx + (nx * step as f32).round() as i32;
        let sy = gy + (ny * step as f32).round() as i32;
        if mask.at(sx, sy) == 0 {
            break;
        }
        if damage.get(&(body_id, sx, sy)).copied().unwrap_or(0.0) < 0.55 {
            t_px += 1;
        }
    }
    t_px
}

fn local_to_world(ox_px: f32, oy_px: f32, pose: Pose, lx: f32, ly: f32) -> (f32, f32) {
    (ox_px + lx * pose.cos - ly * pose.sin, oy_px + lx * pose.sin + ly * pose.cos)
}

fn body_aabb(ox_px: f32, oy_px: f32, w: i32, h: i32, cos: f32, sin: f32) -> [f32; 4] {
    let (fw, fh) = (w as f32, h as f32);
    let corners = [(0.0, 0.0), (fw, 0.0), (0.0, fh), (fw, fh)].map(|(u, v)| (ox_px + u * cos - v * sin, oy_px + u * sin + v * cos));
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in corners {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    [x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0]
}

fn spawn_removed_debris(vessels: &mut Vessels, world: &mut World<'_>, removed: &Mask, pose: Pose, wcx: f32, wcy: f32, spd: f32) {
    let s = world.sim.settings.pixel_size_m;
    if s <= 0.0 {
        return;
    }
    let (ox, oy) = (pose.x_m / s, pose.y_m / s);
    let mut to_place: Vec<(f32, f32, [f32; 2], u16)> = Vec::new();
    for v in 0..removed.h {
        for u in 0..removed.w {
            let mat = removed.at(u, v);
            if mat == 0 {
                continue;
            }
            let Some(dm) = world.props(mat).and_then(|p| p.debris) else { continue };
            let (wx, wy) = local_to_world(ox, oy, pose, u as f32 + 0.5, v as f32 + 0.5);
            let rx = wx - wcx;
            let ry = wy - wcy;
            let rl = rx.hypot(ry).max(1.0);
            let (nx, ny) = (rx / rl, ry / rl);
            let (tx, ty) = (-ny, nx);
            let spread = (vessels.next_f32() - 0.5) * 2.2;
            let vx = pose.vx_m_s + nx * spd + tx * spread;
            let vy = pose.vy_m_s + ny * spd + ty * spread + 0.8;
            to_place.push((wx, wy, [vx, vy], dm));
        }
    }
    if !to_place.is_empty() && world.live.can_place_particles(to_place.len()) {
        for (wx, wy, vel, dm) in to_place {
            world.place(wx, wy, vel, dm);
        }
    }
}

fn launch_split_pieces(vessels: &mut Vessels, world: &mut World<'_>, pieces: &[(u32, jp_bodies::Piece)], wcx: f32, wcy: f32, launch_spd: f32, density: i32) {
    let s = world.sim.settings.pixel_size_m;
    let d2 = (density.max(1) as usize).saturating_mul(density.max(1) as usize);
    let body_min = (world.sim.settings.hold.body_min_px as usize).max(8 * d2);
    let limit = 0.55 * MAX_FACE_SPEED_M_S;

    for &(pid, ref piece) in pieces {
        let count = piece.cells.len();
        let over_cap = world.sim.bodies.len() > MAX_ACTIVE_BODIES;
        if count < body_min || (over_cap && count <= 160 * d2) {
            if let Some((mask, pose)) = world.sim.bodies.take(pid) {
                spawn_removed_debris(vessels, world, &mask, pose, wcx, wcy, launch_spd + 1.2);
            }
            continue;
        }
        let Some((body, pose)) = world.sim.bodies.get(pid) else { continue };
        let com_w = [
            pose.x_m + body.mass.com_m[0] as f32 * pose.cos - body.mass.com_m[1] as f32 * pose.sin,
            pose.y_m + body.mass.com_m[0] as f32 * pose.sin + body.mass.com_m[1] as f32 * pose.cos,
        ];
        let rx = com_w[0] / s - wcx;
        let ry = com_w[1] / s - wcy;
        let rl = rx.hypot(ry).max(1.0);
        let mass = body.mass.mass_kg as f32;
        if !mass.is_finite() || mass <= 0.0 {
            continue;
        }
        // Apply radial kick slightly off-center so broken ring arcs tumble naturally.
        let jitter = (vessels.next_f32() - 0.5) * 0.25 * (body.mask.w.max(body.mask.h) as f32 * s);
        let at_m = [com_w[0] - (ry / rl) * jitter, com_w[1] + (rx / rl) * jitter];
        let p_ns = [mass * (rx / rl) * launch_spd, mass * ((ry / rl) * launch_spd + 0.5)];
        world.sim.bodies.impulse_at_bounded(pid, at_m, p_ns, s, limit);
    }
}
