//! Sealed air spaces in the fixed terrain. They only change when the world's pixels change.

use std::collections::BTreeMap;

use jp_materials::{Family, MaterialId};
use jp_sim::Sim;
use jp_world::{CHUNK_SIZE, FLAG_ANCHORED};

const MAX_CAVITY_PX: usize = 28_000;
const OPEN: u32 = u32::MAX;
pub(super) const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

#[derive(Default)]
pub(super) struct Ground {
    w: i32,
    h: i32,
    revision: Option<u64>,
    solid: Vec<u16>,
    roof: Vec<i32>,
    // Zero until searched, OPEN for vented or oversized regions, otherwise a one-based index into cavities.
    labels: Vec<u32>,
    queue: Vec<usize>,
    pub cavities: Vec<Cavity>,
}

pub(super) struct Cavity {
    pub area: usize,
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
    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.revision = None;
        self.cavities.clear();
    }

    pub fn refresh(&mut self, sim: &Sim, border: i32) {
        let revision = sim.world.revision();
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        self.cavities.clear();
        self.roof.resize(self.w as usize, 0);
        self.roof.fill(border);
        let n = self.w as usize * self.h as usize;
        self.solid.resize(n, 0);
        self.solid.fill(0);
        self.labels.resize(n, 0);
        self.labels.fill(0);
        let solid: Vec<_> = (0..=sim.table.len()).map(|id| sim.table.family(MaterialId(id as u16)) == Some(Family::Solid)).collect();
        for (key, chunk) in sim.world.chunks() {
            let (x0, y0) = (key.x * CHUNK_SIZE, key.y * CHUNK_SIZE);
            for y in y0.max(0)..(y0 + CHUNK_SIZE).min(self.h) {
                for x in x0.max(0)..(x0 + CHUNK_SIZE).min(self.w) {
                    let k = ((y - y0) * CHUNK_SIZE + x - x0) as usize;
                    let m = chunk.material[k];
                    if m == 0 || !(solid.get(m as usize).copied().unwrap_or(false) || chunk.flags[k] & FLAG_ANCHORED != 0) {
                        continue;
                    }
                    let p = self.index(x, y);
                    self.solid[p] = m;
                    if y < self.h - 1 {
                        self.roof[x as usize] = self.roof[x as usize].max(y);
                    }
                }
            }
        }
        let left = border + 1;
        let right = self.w - border - 1;
        if left >= right {
            return;
        }
        let top = self.roof[left as usize..right as usize].iter().copied().max().unwrap_or(left);
        for y in left..top {
            for x in left..right {
                let seed = self.index(x, y);
                if y < self.roof[x as usize] && self.solid[seed] == 0 && self.labels[seed] == 0 {
                    self.find_cavity(seed, border);
                }
            }
        }
    }

    fn find_cavity(&mut self, seed: usize, border: i32) {
        self.queue.clear();
        self.queue.push(seed);
        self.labels[seed] = OPEN;
        let mut enclosed = true;
        let mut head = 0;
        while let Some(&p) = self.queue.get(head) {
            head += 1;
            let (x, y) = self.xy(p);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                let q = self.index(nx, ny);
                if self.solid[q] != 0 {
                    continue;
                }
                if nx <= border || nx >= self.w - border - 1 || ny <= border || ny >= self.h - 2 || ny >= self.roof[nx as usize] {
                    enclosed = false;
                } else if self.labels[q] == 0 {
                    self.labels[q] = OPEN;
                    self.queue.push(q);
                }
            }
        }
        let area = self.queue.len();
        if !enclosed || !(16..=MAX_CAVITY_PX).contains(&area) {
            return;
        }

        let label = self.cavities.len() as u32 + 1;
        let (mut sx, mut sy) = (0i64, 0i64);
        let mut faces: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        for &p in &self.queue {
            self.labels[p] = label;
            let (x, y) = self.xy(p);
            sx += i64::from(x);
            sy += i64::from(y);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= border && nx < self.w - border && ny >= border && self.material(nx, ny) != 0 {
                    let (fx, fy) = faces.entry((nx, ny)).or_default();
                    *fx += dx;
                    *fy += dy;
                }
            }
        }
        let (cx, cy) = (sx as f32 / area as f32, sy as f32 / area as f32);
        let walls = faces.into_iter().map(|((x, y), (fx, fy))| {
            let (rx, ry) = (x as f32 - cx, y as f32 - cy);
            let rl = rx.hypot(ry).max(1.0);
            let (fx, fy) = (fx as f32, fy as f32);
            let fl = fx.hypot(fy).max(1.0);
            let (nx, ny) = (0.55 * fx / fl + 0.45 * rx / rl, 0.55 * fy / fl + 0.45 * ry / rl);
            let length = nx.hypot(ny).max(1e-4);
            Wall { x, y, nx: nx / length, ny: ny / length, material: self.material(x, y) }
        }).collect();
        self.cavities.push(Cavity { area, cx, cy, walls });
    }

    pub fn material(&self, x: i32, y: i32) -> u16 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.solid[self.index(x, y)]
        } else {
            0
        }
    }

    pub fn label(&self, pixel: usize) -> Option<usize> {
        match self.labels[pixel] {
            0 | OPEN => None,
            label => Some(label as usize - 1),
        }
    }

    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.w as usize + x as usize
    }

    fn xy(&self, idx: usize) -> (i32, i32) {
        let w = self.w as usize;
        ((idx % w) as i32, (idx / w) as i32)
    }
}
