//! Pressure regions move with their mask and only change when it is edited.
use super::{ActiveBody, BodyVessels};
use crate::vessels::{
    ground::{Cavity, DIRS, Wall},
    vents,
};
use jp_bodies::Mask;
use jp_sim::Sim;
use std::collections::{BTreeMap, HashSet};

const BASE_MIN_CAVITY_PX: usize = 16;
const BASE_MAX_CAVITY_PX: usize = 28_000;
const ABS_MAX_CAVITY_PX: usize = 260_000;
const OPEN: u32 = u32::MAX;

/// Cached local cavity geometry for one rigid body at a specific `edits` revision.
pub(super) struct BodyCache {
    edits: u32,
    pub(super) w: i32,
    pub(super) h: i32,
    /// One-based cavity index, zero for solids, OPEN or THROAT for exterior pixels.
    labels: Vec<u32>,
    pub(super) cavities: Vec<Cavity>,
}

impl BodyVessels {
    pub(in crate::vessels) fn clear_runtime(&mut self) {
        self.cache.clear();
        self.damage.clear();
        self.active.clear();
    }

    /// Ensures every non-vehicle, non-puppet, non-driven rigid body has an up-to-date local cavity cache,
    /// prunes dead body ids, and returns true if at least one live rigid body has a pressure region.
    pub(in crate::vessels) fn refresh(&mut self, sim: &Sim, density: i32) -> bool {
        if sim.bodies.is_empty() {
            if !self.cache.is_empty() {
                self.cache.clear();
                self.damage.clear();
                self.active.clear();
            }
            return false;
        }
        let d2 = (density.max(1) as usize).saturating_mul(density.max(1) as usize);
        let min_area = BASE_MIN_CAVITY_PX * d2;
        let max_area = (BASE_MAX_CAVITY_PX * d2).min(ABS_MAX_CAVITY_PX);

        let mut alive: HashSet<u32> = HashSet::with_capacity(sim.bodies.len());
        let mut any_cavity = false;
        for (body, _pose) in sim.bodies.iter() {
            if body.driven() || sim.bodies.host_of(body.id).is_some() || sim.bodies.is_puppet(body.id) {
                continue;
            }
            alive.insert(body.id);
            let needs_scan = self.cache.get(&body.id).is_none_or(|c| c.edits != body.edits);
            if needs_scan {
                let entry = scan_mask(&body.mask, body.edits, min_area, max_area, &mut self.queue);
                if !entry.cavities.is_empty() {
                    any_cavity = true;
                }
                self.cache.insert(body.id, entry);
            } else if self.cache.get(&body.id).is_some_and(|c| !c.cavities.is_empty()) {
                any_cavity = true;
            }
        }
        if self.cache.len() != alive.len() {
            self.cache.retain(|id, _| alive.contains(id));
            self.damage.retain(|&(id, _, _), _| alive.contains(&id));
        }
        any_cavity
    }

    /// True if world pixel `(wx, wy)` lies inside a sealed cavity of any cached rigid body.
    pub(in crate::vessels) fn in_sealed_cavity(&self, sim: &Sim, wx: i32, wy: i32) -> bool {
        if self.cache.is_empty() {
            return false;
        }
        let s = sim.settings.pixel_size_m;
        if s <= 0.0 {
            return false;
        }
        let (px, py) = (wx as f32 + 0.5, wy as f32 + 0.5);
        for (body, pose) in sim.bodies.iter() {
            let Some(cached) = self.cache.get(&body.id) else { continue };
            if cached.cavities.is_empty() {
                continue;
            }
            let (ox, oy) = (pose.x_m / s, pose.y_m / s);
            let (dx, dy) = (px - ox, py - oy);
            let u = (dx * pose.cos + dy * pose.sin).floor() as i32;
            let v = (-dx * pose.sin + dy * pose.cos).floor() as i32;
            if cached.label_at(u, v).is_some_and(|id| cached.cavities[id].vent_px == 0) {
                return true;
            }
        }
        false
    }
}

impl BodyCache {
    pub(super) fn label_at(&self, u: i32, v: i32) -> Option<usize> {
        if u < 0 || v < 0 || u >= self.w || v >= self.h {
            return None;
        }
        match self.labels[(v * self.w + u) as usize] {
            0 | OPEN | vents::THROAT => None,
            label => Some(label as usize - 1),
        }
    }
}

/// Runs a fast rim flood in a body's local mask frame to find pressure regions.
fn scan_mask(mask: &Mask, edits: u32, min_area: usize, max_area: usize, queue: &mut Vec<usize>) -> BodyCache {
    let (w, h) = (mask.w, mask.h);
    let n = (w.max(0) as usize) * (h.max(0) as usize);
    if w < 5 || h < 5 || n == 0 || mask.material.len() != n {
        return BodyCache { edits, w, h, labels: Vec::new(), cavities: Vec::new() };
    }
    let wu = w as usize;
    let mut labels = vec![0u32; n];
    queue.clear();

    // Seed open-air pixels on the outer 1-pixel rim of the body's bounding box.
    for x in 0..w {
        for y in [0, h - 1] {
            let p = y as usize * wu + x as usize;
            if mask.material[p] == 0 && labels[p] == 0 {
                labels[p] = OPEN;
                queue.push(p);
            }
        }
    }
    for y in 1..h - 1 {
        for x in [0, w - 1] {
            let p = y as usize * wu + x as usize;
            if mask.material[p] == 0 && labels[p] == 0 {
                labels[p] = OPEN;
                queue.push(p);
            }
        }
    }

    let seeds = queue.len();
    // Flood OPEN inward across air pixels.
    let mut head = 0;
    while let Some(&p) = queue.get(head) {
        head += 1;
        let (x, y) = ((p % wu) as i32, (p / wu) as i32);
        if x > 0 {
            let q = p - 1;
            if mask.material[q] == 0 && labels[q] == 0 {
                labels[q] = OPEN;
                queue.push(q);
            }
        }
        if x + 1 < w {
            let q = p + 1;
            if mask.material[q] == 0 && labels[q] == 0 {
                labels[q] = OPEN;
                queue.push(q);
            }
        }
        if y > 0 {
            let q = p - wu;
            if mask.material[q] == 0 && labels[q] == 0 {
                labels[q] = OPEN;
                queue.push(q);
            }
        }
        if y + 1 < h {
            let q = p + wu;
            if mask.material[q] == 0 && labels[q] == 0 {
                labels[q] = OPEN;
                queue.push(q);
            }
        }
    }

    vents::restrict(&mask.material, &mut labels, wu, queue, seeds, (min_area / BASE_MIN_CAVITY_PX).isqrt().max(1));
    let mut cavities = Vec::new();
    for y in 1..h - 1 {
        let row = y as usize * wu;
        for x in 1..w - 1 {
            let seed = row + x as usize;
            if mask.material[seed] != 0 || labels[seed] != 0 {
                continue;
            }
            let label = cavities.len() as u32 + 1;
            queue.clear();
            queue.push(seed);
            labels[seed] = label;
            let mut hq = 0;
            while let Some(&p) = queue.get(hq) {
                hq += 1;
                let (px, py) = ((p % wu) as i32, (p / wu) as i32);
                if px > 0 {
                    let q = p - 1;
                    if mask.material[q] == 0 && labels[q] == 0 {
                        labels[q] = label;
                        queue.push(q);
                    }
                }
                if px + 1 < w {
                    let q = p + 1;
                    if mask.material[q] == 0 && labels[q] == 0 {
                        labels[q] = label;
                        queue.push(q);
                    }
                }
                if py > 0 {
                    let q = p - wu;
                    if mask.material[q] == 0 && labels[q] == 0 {
                        labels[q] = label;
                        queue.push(q);
                    }
                }
                if py + 1 < h {
                    let q = p + wu;
                    if mask.material[q] == 0 && labels[q] == 0 {
                        labels[q] = label;
                        queue.push(q);
                    }
                }
            }
            let area = queue.len();
            if !(min_area..=max_area).contains(&area) {
                for &p in queue.iter() {
                    labels[p] = OPEN;
                }
                continue;
            }
            let (mut sx, mut sy) = (0i64, 0i64);
            let mut faces: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
            for &p in queue.iter() {
                let (px, py) = ((p % wu) as i32, (p / wu) as i32);
                sx += i64::from(px);
                sy += i64::from(py);
                for (dx, dy) in DIRS {
                    let (nx, ny) = (px + dx, py + dy);
                    if mask.at(nx, ny) != 0 {
                        let (fx, fy) = faces.entry((nx, ny)).or_default();
                        *fx += dx;
                        *fy += dy;
                    }
                }
            }
            if faces.is_empty() {
                for &p in queue.iter() {
                    labels[p] = OPEN;
                }
                continue;
            }
            let (cx, cy) = (sx as f32 / area as f32, sy as f32 / area as f32);
            let walls = faces
                .into_iter()
                .map(|((ux, uy), (fx, fy))| {
                    let (rx, ry) = (ux as f32 - cx, uy as f32 - cy);
                    let rl = rx.hypot(ry).max(1.0);
                    let (fx, fy) = (fx as f32, fy as f32);
                    let fl = fx.hypot(fy).max(1.0);
                    let (nx, ny) = (0.55 * fx / fl + 0.45 * rx / rl, 0.55 * fy / fl + 0.45 * ry / rl);
                    let len = nx.hypot(ny).max(1e-4);
                    Wall { x: ux, y: uy, nx: nx / len, ny: ny / len, material: mask.at(ux, uy) }
                })
                .collect();
            let vent_px = vents::openings(queue, &labels, wu);
            cavities.push(Cavity { area, vent_px, cx, cy, walls });
        }
    }

    if cavities.is_empty() {
        // Free label memory immediately for solid shards without cavities.
        labels.clear();
        labels.shrink_to_fit();
    }
    BodyCache { edits, w, h, labels, cavities }
}

pub(super) fn measure_body_pressure(ab: &ActiveBody, cached: &BodyCache, cid: usize) -> Option<(f32, bool)> {
    let fill = ab.fill[cid];
    let avg = fill.particles as f32 / cached.cavities[cid].area as f32;
    let granular = fill.grains * 2 >= fill.particles;
    let min_avg = if granular { 0.92 } else { 1.02 };
    if avg < min_avg || fill.crowded == 0 {
        return None;
    }

    let w = ab.w as usize;
    let h = ab.h as usize;
    let crowded = &ab.crowded[cid];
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
                let (qx, qy) = ((q % w) as i32, (q / w) as i32);
                if cached.label_at(qx, qy) == Some(cid) && ab.occ[q] > 0 {
                    sum += u32::from(ab.occ[q]);
                    count += 1;
                }
            }
        }
        if count >= 5 {
            core = core.max(sum as f32 / count as f32);
        }
    }
    cached.cavities[cid].pressure(avg, core, granular)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_bodies::{Bodies, Launch};
    use jp_materials::{Settings, Table};

    fn ring_mask(mat: u16, r_out: i32, wall: i32) -> Mask {
        let r_in = r_out - wall;
        let size = 2 * r_out + 1;
        let mut material = vec![0u16; (size * size) as usize];
        let seed = vec![1u8; (size * size) as usize];
        let ro2 = (r_out as f32 + 0.35).powi(2);
        let ri2 = (r_in as f32 - 0.15).max(0.0).powi(2);
        for y in 0..size {
            for x in 0..size {
                let dx = (x - r_out) as f32;
                let dy = (y - r_out) as f32;
                let d2 = dx * dx + dy * dy;
                if d2 <= ro2 && d2 >= ri2 {
                    material[(y * size + x) as usize] = mat;
                }
            }
        }
        Mask { w: size, h: size, material, seed, units: None }
    }

    #[test]
    fn scan_mask_detects_ring_cavity_and_rejects_solid_chunk() {
        let mut queue = Vec::new();
        let ring = ring_mask(10, 20, 4);
        let cached = scan_mask(&ring, 0, 16, 28_000, &mut queue);
        assert_eq!(cached.cavities.len(), 1);
        assert!(cached.cavities[0].area > 600);
        assert_eq!(cached.cavities[0].vent_px, 0);
        assert!(cached.label_at(20, 20) == Some(0));
        assert!(cached.label_at(0, 0).is_none());

        let solid = Mask { w: 12, h: 12, material: vec![10; 144], seed: vec![1; 144], units: None };
        let empty = scan_mask(&solid, 0, 16, 28_000, &mut queue);
        assert!(empty.cavities.is_empty());
        assert!(empty.labels.is_empty());
    }

    #[test]
    fn a_throat_is_open_to_matter_but_limits_pressure_relief() {
        for density in [1, 2] {
            let r = 24 * density;
            let mut ring = ring_mask(10, r, 4 * density);
            for half in [2 * density, 6 * density] {
                for y in r - half..r + half {
                    for x in r..ring.w {
                        ring.material[(y * ring.w + x) as usize] = 0;
                    }
                }
                let cache = scan_mask(&ring, 1, 16 * (density * density) as usize, 28_000, &mut Vec::new());
                if half == 2 * density {
                    assert_eq!(cache.label_at(r, r), Some(0));
                    assert_eq!(cache.label_at(2 * r - 1, r), None);
                    assert!(cache.cavities[0].vent_px > 0);
                    assert!(cache.cavities[0].pressure(1., 4., false).is_none());
                    assert!(cache.cavities[0].pressure(1.3, 4., false).is_some());
                } else {
                    assert!(cache.cavities.is_empty());
                }
            }
        }
    }

    #[test]
    fn bodies_edit_splits_ring_along_radial_cuts() {
        let table = Table::builtin().expect("materials");
        let settings = Settings::builtin().expect("settings");
        let concrete = table.id("concrete").expect("concrete").0;
        let mask = ring_mask(concrete, 20, 4);
        let mut bodies = Bodies::default();
        let id = bodies.add(&table, &settings, mask.clone(), 1.0, 1.0, Launch::default()).expect("add ring");

        // Cut three radial bands across top, bottom-left, and bottom-right walls.
        let mut remove = Vec::new();
        for y in 0..mask.h {
            for x in 0..mask.w {
                if mask.at(x, y) == 0 {
                    continue;
                }
                let dx = x - 20;
                let dy = y - 20;
                let cut_top = dy > 0 && dx.abs() <= 2;
                let cut_bl = dy < 0 && dx < 0 && (dx - dy).abs() <= 2;
                let cut_br = dy < 0 && dx > 0 && (dx + dy).abs() <= 2;
                if cut_top || cut_bl || cut_br {
                    remove.push((y * mask.w + x) as u32);
                }
            }
        }
        let done = bodies.edit(&table, &settings, id, &remove).expect("split ring");
        assert_eq!(done.pieces.len(), 3, "three radial cuts split a ring into three rigid-body arcs");
        assert_eq!(bodies.len(), 3);
    }
}
