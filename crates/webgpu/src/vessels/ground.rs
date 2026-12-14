//! Pressure regions in the fixed terrain. They only change when the world's pixels change.

use std::collections::BTreeMap;

use jp_materials::{Family, MaterialId, Table};
use jp_sim::Sim;
use jp_world::{CHUNK_SIZE, FLAG_ANCHORED};

const BASE_MIN_CAVITY_PX: usize = 16;
const BASE_MAX_CAVITY_PX: usize = 28_000;
const ABS_MAX_CAVITY_PX: usize = 260_000;
const OPEN: u32 = u32::MAX;
pub(super) const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

#[derive(Default)]
pub(super) struct Ground {
    w: i32,
    h: i32,
    revision: Option<u64>,
    solid_mat: Vec<bool>,
    solid: Vec<u16>,
    // Zero until searched, OPEN or THROAT for exterior pixels, otherwise a one-based cavity index.
    labels: Vec<u32>,
    /// Previous scan box `(x0, y0, x1, y1)` inclusive whose `labels` need clearing before the next refresh.
    prev_box: Option<(i32, i32, i32, i32)>,
    queue: Vec<usize>,
    pub cavities: Vec<Cavity>,
}

pub(super) struct Cavity {
    pub area: usize,
    pub vent_px: usize,
    pub cx: f32,
    pub cy: f32,
    pub walls: Vec<Wall>,
}

#[derive(Clone, Copy)]
pub(super) struct Wall {
    pub x: i32,
    pub y: i32,
    pub nx: f32,
    pub ny: f32,
    pub material: u16,
}

impl Ground {
    pub fn new(table: &Table) -> Self {
        let solid_mat = (0..=table.len()).map(|id| table.family(MaterialId(id as u16)) == Some(Family::Solid)).collect();
        Ground { solid_mat, ..Ground::default() }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.revision = None;
        self.prev_box = None;
        self.cavities.clear();
        let n = w.max(0) as usize * h.max(0) as usize;
        self.solid.clear();
        self.solid.resize(n, 0);
        self.labels.clear();
        self.labels.resize(n, 0);
    }

    pub fn refresh(&mut self, sim: &Sim, border: i32, density: i32) {
        let revision = sim.world.revision();
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        self.cavities.clear();

        let n = self.w.max(0) as usize * self.h.max(0) as usize;
        if self.solid.len() != n {
            self.solid.resize(n, 0);
        }
        if self.labels.len() != n {
            self.labels.resize(n, 0);
            self.prev_box = None;
        }
        if let Some((px0, py0, px1, py1)) = self.prev_box.take() {
            let w = self.w as usize;
            for y in py0.max(0)..=py1.min(self.h - 1) {
                let row = y as usize * w;
                let a = row + px0.max(0) as usize;
                let b = row + px1.min(self.w - 1) as usize;
                if a <= b {
                    self.labels[a..=b].fill(0);
                }
            }
        }
        self.solid.fill(0);

        let right_lim = self.w - border;
        let top_lim = self.h - 1;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);

        for (key, chunk) in sim.world.chunks() {
            let (x0, y0) = (key.x * CHUNK_SIZE, key.y * CHUNK_SIZE);
            let cy0 = y0.max(0);
            let cy1 = (y0 + CHUNK_SIZE).min(self.h);
            let cx0 = x0.max(0);
            let cx1 = (x0 + CHUNK_SIZE).min(self.w);
            for y in cy0..cy1 {
                let row_chunk = ((y - y0) * CHUNK_SIZE - x0) as usize;
                let row_world = y as usize * self.w as usize;
                for x in cx0..cx1 {
                    let k = row_chunk + x as usize;
                    let m = chunk.material[k];
                    if m == 0 || !(self.solid_mat.get(m as usize).copied().unwrap_or(false) || chunk.flags[k] & FLAG_ANCHORED != 0) {
                        continue;
                    }
                    self.solid[row_world + x as usize] = m;
                    if x >= border && x < right_lim && y >= border && y < top_lim {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
        }

        // Fast exit: no interior fixed terrain exists, so zero sealed cavities are possible.
        if min_x > max_x || min_y > max_y {
            return;
        }

        let bx0 = (min_x - 1).max(border);
        let bx1 = (max_x + 1).min(right_lim - 1);
        let by0 = (min_y - 1).max(border);
        let by1 = (max_y + 1).min(self.h - 2);
        if bx0 > bx1 || by0 > by1 {
            return;
        }
        self.prev_box = Some((bx0, by0, bx1, by1));

        // 1. Inverse rim flood: seed open-air pixels on the scan box edges that do not rest against a solid
        //    outer border wall, then flood OPEN inward. Any air pixel left with label 0 inside the box is sealed!
        self.queue.clear();
        let w = self.w as usize;
        // Top edge is always open to the sky (sandbox has no roof).
        for x in bx0..=bx1 {
            let p = by1 as usize * w + x as usize;
            if self.solid[p] == 0 && self.labels[p] == 0 {
                self.labels[p] = OPEN;
                self.queue.push(p);
            }
        }
        // Bottom edge is open air unless flush against the floor border.
        if by0 > border {
            for x in bx0..=bx1 {
                let p = by0 as usize * w + x as usize;
                if self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }
        // Left edge is open air unless flush against the left border wall.
        if bx0 > border {
            for y in by0..=by1 {
                let p = y as usize * w + bx0 as usize;
                if self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }
        // Right edge is open air unless flush against the right border wall.
        if bx1 < right_lim - 1 {
            for y in by0..=by1 {
                let p = y as usize * w + bx1 as usize;
                if self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }
        // If any pixel on a border-adjacent edge is open to a missing border wall (e.g. erased outer wall),
        // treat it as OPEN too so vented pockets never falsely register as sealed.
        if by0 == border && border > 0 {
            for x in bx0..=bx1 {
                let below = (by0 - 1) as usize * w + x as usize;
                let p = by0 as usize * w + x as usize;
                if self.solid[below] == 0 && self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }
        if bx0 == border && border > 0 {
            for y in by0..=by1 {
                let left = y as usize * w + (bx0 - 1) as usize;
                let p = y as usize * w + bx0 as usize;
                if self.solid[left] == 0 && self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }
        if bx1 == right_lim - 1 && right_lim < self.w {
            for y in by0..=by1 {
                let right = y as usize * w + (bx1 + 1) as usize;
                let p = y as usize * w + bx1 as usize;
                if self.solid[right] == 0 && self.solid[p] == 0 && self.labels[p] == 0 {
                    self.labels[p] = OPEN;
                    self.queue.push(p);
                }
            }
        }

        let seeds = self.queue.len();
        let mut head = 0;
        while let Some(&p) = self.queue.get(head) {
            head += 1;
            let (x, y) = self.xy(p);
            if x > bx0 {
                let q = p - 1;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = OPEN;
                    self.queue.push(q);
                }
            }
            if x < bx1 {
                let q = p + 1;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = OPEN;
                    self.queue.push(q);
                }
            }
            if y > by0 {
                let q = p - w;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = OPEN;
                    self.queue.push(q);
                }
            }
            if y < by1 {
                let q = p + w;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = OPEN;
                    self.queue.push(q);
                }
            }
        }

        super::vents::restrict(&self.solid, &mut self.labels, w, &self.queue, seeds, density.max(1) as usize);
        // Unvisited spaces can now have a restricted outlet.
        let d2 = (density.max(1) as usize).saturating_mul(density.max(1) as usize);
        let min_area = BASE_MIN_CAVITY_PX * d2;
        let max_area = (BASE_MAX_CAVITY_PX * d2).min(ABS_MAX_CAVITY_PX);

        for y in by0..=by1 {
            let row = y as usize * w;
            for x in bx0..=bx1 {
                let seed = row + x as usize;
                if self.solid[seed] == 0 && self.labels[seed] == 0 {
                    self.collect_cavity(seed, (bx0, by0, bx1, by1), border, min_area, max_area);
                }
            }
        }
    }

    fn collect_cavity(&mut self, seed: usize, (bx0, by0, bx1, by1): (i32, i32, i32, i32), border: i32, min_area: usize, max_area: usize) {
        let label = self.cavities.len() as u32 + 1;
        let w = self.w as usize;
        self.queue.clear();
        self.queue.push(seed);
        self.labels[seed] = label;
        let mut head = 0;
        while let Some(&p) = self.queue.get(head) {
            head += 1;
            let (x, y) = self.xy(p);
            if x > bx0 {
                let q = p - 1;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = label;
                    self.queue.push(q);
                }
            }
            if x < bx1 {
                let q = p + 1;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = label;
                    self.queue.push(q);
                }
            }
            if y > by0 {
                let q = p - w;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = label;
                    self.queue.push(q);
                }
            }
            if y < by1 {
                let q = p + w;
                if self.solid[q] == 0 && self.labels[q] == 0 {
                    self.labels[q] = label;
                    self.queue.push(q);
                }
            }
        }
        let area = self.queue.len();
        if !(min_area..=max_area).contains(&area) {
            for &p in &self.queue {
                self.labels[p] = OPEN;
            }
            return;
        }

        let (mut sx, mut sy) = (0i64, 0i64);
        let mut faces: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        for &p in &self.queue {
            let (x, y) = self.xy(p);
            sx += i64::from(x);
            sy += i64::from(y);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= border && nx < self.w - border && ny >= border && ny < self.h - 1 && self.material(nx, ny) != 0 {
                    let (fx, fy) = faces.entry((nx, ny)).or_default();
                    *fx += dx;
                    *fy += dy;
                }
            }
        }
        if faces.is_empty() {
            for &p in &self.queue {
                self.labels[p] = OPEN;
            }
            return;
        }
        let (cx, cy) = (sx as f32 / area as f32, sy as f32 / area as f32);
        let walls = faces
            .into_iter()
            .map(|((x, y), (fx, fy))| {
                let (rx, ry) = (x as f32 - cx, y as f32 - cy);
                let rl = rx.hypot(ry).max(1.0);
                let (fx, fy) = (fx as f32, fy as f32);
                let fl = fx.hypot(fy).max(1.0);
                let (nx, ny) = (0.55 * fx / fl + 0.45 * rx / rl, 0.55 * fy / fl + 0.45 * ry / rl);
                let length = nx.hypot(ny).max(1e-4);
                Wall { x, y, nx: nx / length, ny: ny / length, material: self.material(x, y) }
            })
            .collect();
        let vent_px = super::vents::openings(&self.queue, &self.labels, w);
        self.cavities.push(Cavity { area, vent_px, cx, cy, walls });
    }

    pub fn material(&self, x: i32, y: i32) -> u16 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { self.solid[self.index(x, y)] } else { 0 }
    }

    pub fn label(&self, pixel: usize) -> Option<usize> {
        match self.labels.get(pixel).copied().unwrap_or(0) {
            0 | OPEN | super::vents::THROAT => None,
            label => Some(label as usize - 1),
        }
    }

    pub fn in_sealed_cavity(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.label(self.index(x, y)).is_some_and(|id| self.cavities[id].vent_px == 0)
    }

    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.w as usize + x as usize
    }

    fn xy(&self, idx: usize) -> (i32, i32) {
        let w = self.w as usize;
        ((idx % w) as i32, (idx / w) as i32)
    }
}
