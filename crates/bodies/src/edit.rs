//! Deterministic mask edits, represented mass and connected pieces (ADR 0096).
use crate::{Bodies, Mask, Pose};
use jp_materials::{Settings, Table};

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;

/// Microgram quantum: 2.2 kg is 2.2 billion units, exactly transferable through fuel, edits and debris.
pub const KG_PER_UNIT: f64 = 1.0e-9;
/// New edit API bounds, not a change to the rigid or matter solver's guards.
pub const EDIT_CELLS_MAX: usize = 65_536;
/// Bodies a world holds at once. The GPU path draws and couples no more than this (`jp_gpu::MAX_BODIES`).
pub const BODIES_MAX: usize = 256;
pub const SPLIT_PIECES_MAX: usize = 128;

#[derive(Clone, Debug)]
pub struct Piece {
    pub mask: Mask,
    /// Cropped frame's origin in the old mask, pixels.
    pub offset_px: [i32; 2],
    /// New occupied cell index -> original cell index, for component/mount membership.
    pub cells: Vec<(u32, u32)>,
}

pub struct Edit {
    /// Removed matter still has an owner. The caller must transfer it or keep this record pending.
    pub removed: Mask,
    /// Largest component first; ties use its lowest original cell index.
    pub pieces: Vec<Piece>,
}

pub struct BodyEdit {
    pub removed: Mask,
    pub old_pose: Pose,
    /// Stable original id for the first piece; new monotonically allocated ids for the rest.
    pub pieces: Vec<(u32, Piece)>,
}

impl Mask {
    /// Drain represented matter in stable original-cell order; returned matter owns every transferred unit.
    /// Partial cells retain their material; an exhausted cell becomes empty. No rigid mass override.
    pub fn drained(&self, cells: &[u32], amount: u64) -> Result<(Mask, Mask), String> {
        let units = self.units.as_ref().ok_or("drain requires represented matter")?;
        if self.material.len() > EDIT_CELLS_MAX
            || units.len() != self.material.len()
            || self.seed.len() != self.material.len()
            || cells.len() > self.material.len()
        {
            return Err("drain mask exceeds edit contract".into());
        }
        let mut cells = cells.to_vec();
        cells.sort_unstable();
        cells.dedup();
        let mut available = 0u64;
        for &i in &cells {
            let i = i as usize;
            let u = units.get(i).ok_or("drain cell outside frame")?;
            available = available.checked_add(*u).ok_or("drain mass overflow")?;
        }
        if amount > available {
            return Err("drain exceeds region's represented matter".into());
        }
        let (mut kept, mut removed) = (self.clone(), self.clone());
        removed.material.fill(0);
        removed.units.as_mut().expect("represented mask").fill(0);
        let mut left = amount;
        for i in cells {
            let i = i as usize;
            let take = units[i].min(left);
            if take == 0 {
                continue;
            }
            kept.units.as_mut().expect("represented mask")[i] -= take;
            removed.units.as_mut().expect("represented mask")[i] = take;
            removed.material[i] = self.material[i];
            if units[i] == take {
                kept.material[i] = 0;
            }
            left -= take;
        }
        Ok((kept, removed))
    }

    pub fn total_units(&self) -> Option<u64> {
        self.units.as_ref().map(|u| u.iter().sum())
    }

    /// Allocate a fixed integer total by positive cell weights, with largest remainders and cell-order ties.
    pub fn represent(&mut self, total: u64, weights: &[f64]) -> Result<(), String> {
        if weights.len() != self.material.len() || weights.len() > EDIT_CELLS_MAX {
            return Err("represented mask size outside edit contract".into());
        }
        let sum: f64 = weights.iter().zip(&self.material).filter(|(_, m)| **m != 0).map(|(w, _)| *w).sum();
        if !sum.is_finite() || sum <= 0.0 || weights.iter().any(|w| !w.is_finite() || *w < 0.0) {
            return Err("represented cell weights must be finite and nonnegative".into());
        }
        let mut units = vec![0; weights.len()];
        let mut remainders = Vec::new();
        for (i, (&w, &m)) in weights.iter().zip(&self.material).enumerate() {
            if m == 0 || w == 0.0 {
                continue;
            }
            let exact = total as f64 * w / sum;
            units[i] = exact.floor() as u64;
            remainders.push((i, exact.fract()));
        }
        remainders.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let allocated = units.iter().try_fold(0u64, |sum, u| sum.checked_add(*u)).ok_or("represented mass overflow")?;
        let left = total.checked_sub(allocated).ok_or("represented mass overflow")?;
        if left > remainders.len() as u64 {
            return Err("represented mass precision exhausted".into());
        }
        for &(i, _) in remainders.iter().take(left as usize) {
            units[i] += 1;
        }
        self.units = Some(units);
        Ok(())
    }

    /// Batch removal followed by bounded four-neighbour connected components. Input order is irrelevant.
    pub fn edited(&self, remove: &[u32]) -> Result<Edit, String> {
        let n = self.material.len();
        if n > EDIT_CELLS_MAX
            || remove.len() > n
            || self.w <= 0
            || self.h <= 0
            || n as i64 != i64::from(self.w) * i64::from(self.h)
            || self.seed.len() != n
            || self.units.as_ref().is_some_and(|u| u.len() != n)
        {
            return Err("mask exceeds edit contract".into());
        }
        let mut kept = self.clone();
        let mut removed = self.clone();
        removed.material.fill(0);
        if let Some(u) = &mut removed.units {
            u.fill(0);
        }
        for &i in remove {
            let i = i as usize;
            if i >= n {
                return Err("mask edit cell outside frame".into());
            }
            removed.material[i] = self.material[i];
            kept.material[i] = 0;
            if let (Some(a), Some(b)) = (&mut kept.units, &mut removed.units) {
                b[i] = self.units.as_ref().expect("matching unit layout")[i];
                a[i] = 0;
            }
        }
        let mut seen = vec![false; n];
        let mut components = Vec::new();
        for first in 0..n {
            if seen[first] || kept.material[first] == 0 {
                continue;
            }
            if components.len() == SPLIT_PIECES_MAX {
                return Err("mask split piece capacity reached".into());
            }
            let mut queue = vec![first];
            seen[first] = true;
            let mut head = 0;
            while head < queue.len() {
                let i = queue[head];
                head += 1;
                let (x, y) = (i as i32 % self.w, i as i32 / self.w);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (x, y) = (x + dx, y + dy);
                    if x < 0 || y < 0 || x >= self.w || y >= self.h {
                        continue;
                    }
                    let j = (y * self.w + x) as usize;
                    if !seen[j] && kept.material[j] != 0 {
                        seen[j] = true;
                        queue.push(j);
                    }
                }
            }
            queue.sort_unstable();
            components.push(queue);
        }
        components.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
        let pieces = components
            .into_iter()
            .map(|cells| {
                let x0 = cells.iter().map(|i| *i as i32 % self.w).min().expect("nonempty component");
                let x1 = cells.iter().map(|i| *i as i32 % self.w).max().expect("nonempty component") + 1;
                let y0 = cells[0] as i32 / self.w;
                let y1 = cells[cells.len() - 1] as i32 / self.w + 1;
                let (w, h) = (x1 - x0, y1 - y0);
                let mut mask = Mask {
                    w,
                    h,
                    material: vec![0; (w * h) as usize],
                    seed: vec![0; (w * h) as usize],
                    units: self.units.as_ref().map(|_| vec![0; (w * h) as usize]),
                };
                let mut mapping = Vec::new();
                for i in cells {
                    let j = ((i as i32 / self.w - y0) * w + i as i32 % self.w - x0) as usize;
                    mask.material[j] = kept.material[i];
                    mask.seed[j] = kept.seed[i];
                    if let (Some(a), Some(b)) = (&mut mask.units, &kept.units) {
                        a[j] = b[i];
                    }
                    mapping.push((j as u32, i as u32));
                }
                Piece { mask, offset_px: [x0, y0], cells: mapping }
            })
            .collect();
        Ok(Edit { removed, pieces })
    }
}

impl Bodies {
    /// Remove a particular handle; the returned mask/pose still own all of its matter.
    pub fn take(&mut self, id: u32) -> Option<(Mask, Pose)> {
        let i = self.bodies.iter().position(|b| b.id == id)?;
        let p = self.get(id)?.1;
        let body = self.bodies.remove(i);
        self.world.remove_body(body.handle);
        self.reindex();
        Some((body.mask, p))
    }

    /// Replace one mask atomically, or refuse it whole when its pieces would pass `BODIES_MAX`, with every piece inheriting its rigid point velocity and angular velocity.
    pub fn edit(&mut self, table: &Table, settings: &Settings, id: u32, remove: &[u32]) -> Result<BodyEdit, String> {
        let (b, p) = self.get(id).ok_or("body edit handle missing")?;
        let edit = b.mask.edited(remove)?;
        if edit.pieces.len() > 1 && self.len() - 1 + edit.pieces.len() > BODIES_MAX {
            return Err("no room for the pieces".into());
        }
        let (old, edits) = (b.mass, b.edits + 1);
        let s = settings.pixel_size_m;
        let mut poses = Vec::new();
        for piece in &edit.pieces {
            let mass = piece.mask.mass(table, f64::from(s));
            if mass.mass_kg <= 0.0 {
                return Err("edited piece has zero mass".into());
            }
            poses.push(piece_pose(p, old.com_m, piece.offset_px, mass.com_m, s));
        }
        let pin = self.unpin(id);
        self.take(id).expect("validated edit handle");
        let mut pieces = Vec::new();
        for (i, (piece, pose)) in edit.pieces.into_iter().zip(poses).enumerate() {
            let next = if i == 0 {
                id
            } else {
                let next = self.next_id;
                self.next_id += 1;
                next
            };
            self.insert(table, settings, piece.mask.clone(), pose, next, None).ok_or("edited piece has zero mass")?;
            if i == 0
                && let Some(b) = self.bodies.iter_mut().find(|b| b.id == id)
            {
                b.edits = edits;
            }
            pieces.push((next, piece));
        }
        if let Some(pin) = pin {
            self.reattach(pin, &pieces, s);
        }
        Ok(BodyEdit { removed: edit.removed, old_pose: p, pieces })
    }

    /// Separate four joined boards into independent bodies, carrying their original matter and point velocities.
    pub fn split_boards(
        &mut self,
        table: &Table,
        settings: &Settings,
        id: u32,
        wood: jp_materials::MaterialId,
        board: impl Fn(i32, i32, i32, i32) -> usize,
    ) -> Option<[u32; 4]> {
        let (b, pose) = self.get(id)?;
        let source = &b.mask;
        let mut bounds = [[source.w, source.h, 0, 0]; 4];
        for y in 0..source.h {
            for x in 0..source.w {
                if source.at(x, y) == 0 {
                    continue;
                }
                let b = bounds.get_mut(board(x, y, source.w, source.h))?;
                *b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            }
        }
        let mut pieces = Vec::with_capacity(4);
        for (i, [x0, y0, x1, y1]) in bounds.into_iter().enumerate() {
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let mut part = Mask::filled(x1 - x0, y1 - y0, jp_materials::MaterialId(0), |_, _| 0);
            part.units = source.units.as_ref().map(|_| vec![0; part.material.len()]);
            for y in y0..y1 {
                for x in x0..x1 {
                    let from = (y * source.w + x) as usize;
                    if source.material[from] == 0 || board(x, y, source.w, source.h) != i {
                        continue;
                    }
                    let to = ((y - y0) * part.w + x - x0) as usize;
                    part.material[to] = wood.0;
                    part.seed[to] = source.seed[from];
                    if let (Some(a), Some(b)) = (&mut part.units, &source.units) {
                        a[to] = b[from];
                    }
                }
            }
            let mass = part.mass(table, f64::from(settings.pixel_size_m));
            if mass.mass_kg <= 0.0 {
                return None;
            }
            let at = piece_pose(pose, b.mass.com_m, [x0, y0], mass.com_m, settings.pixel_size_m);
            pieces.push((part, at));
        }
        if pieces.len() < 2 {
            return None;
        }
        self.take(id)?;
        let mut ids = [0; 4];
        for (i, (mask, pose)) in pieces.into_iter().enumerate() {
            let next = self.next_id();
            self.restore(table, settings, next, mask, pose)?;
            ids[i] = next;
        }
        Some(ids)
    }
}

/// Where a piece cut from a body in pose `p` (its centre of mass `old_com`, frame metres) starts: its frame at
/// `offset_px` in the old frame, moving with the old rigid motion's point velocity at its own centre `com`, spin kept.
pub(crate) fn piece_pose(p: Pose, old_com: [f64; 2], offset_px: [i32; 2], com: [f64; 2], s: f32) -> Pose {
    let offset = offset_px.map(|v| v as f32 * s);
    let d = [offset[0] + com[0] as f32 - old_com[0] as f32, offset[1] + com[1] as f32 - old_com[1] as f32];
    let r = [p.cos * d[0] - p.sin * d[1], p.sin * d[0] + p.cos * d[1]];
    Pose {
        x_m: p.x_m + p.cos * offset[0] - p.sin * offset[1],
        y_m: p.y_m + p.sin * offset[0] + p.cos * offset[1],
        vx_m_s: p.vx_m_s - p.spin_rad_s * r[1],
        vy_m_s: p.vy_m_s + p.spin_rad_s * r[0],
        sleeping: false,
        ..p
    }
}
