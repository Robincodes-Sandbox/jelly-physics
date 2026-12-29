//! Sandbox structures are ordinary material masks. Only a chosen pixel is fixed to the background.
use crate::{GpuView, character::covers};
use jp_bodies::{EDIT_CELLS_MAX, JointMode, Launch, Mask};
use jp_materials::MaterialId;
use jp_sim::PixelRect;
use wasm_bindgen::prelude::*;

pub(crate) const LIMIT: usize = 64;
const ROW: usize = 14;

pub(crate) fn mode(code: u8) -> Option<JointMode> {
    Some(match code {
        1 => JointMode::Fixed,
        2 => JointMode::Pivot,
        3 => JointMode::Motor,
        4 => JointMode::Hammer,
        5 => JointMode::Scoop,
        _ => return None,
    })
}

fn build(kind: JointMode, d: i32, wood: u16, steel: u16) -> (Mask, [i32; 2]) {
    let scoop = kind == JointMode::Scoop;
    let (w, h, ox, oy) = if scoop { (88, 23, 58, 6) } else { (73, 19, 17, 9) };
    let mut material = Vec::new();
    let mut seed = Vec::new();
    for y in 0..h * d {
        for x in 0..w * d {
            let (u, v) = (x / d - ox, y / d - oy);
            let hub = u * u + v * v <= 30;
            let mat = if hub {
                steel
            } else if scoop {
                if (u <= -55 && (0..=13).contains(&v)) || ((-34..=-32).contains(&u) && (0..=5).contains(&v)) || u <= -32 && (-2..=1).contains(&v) {
                    wood
                } else if u >= 19 && (-5..=5).contains(&v) {
                    steel
                } else if u >= -34 && v.abs() <= 2 {
                    wood
                } else {
                    0
                }
            } else if (u >= 42 || u <= -10) && v.abs() <= if u >= 42 { 9 } else { 6 } {
                steel
            } else if v.abs() <= 3 {
                wood
            } else {
                0
            };
            material.push(mat);
            seed.push(((x / d * 17 + y / d * 83) % 256) as u8);
        }
    }
    (Mask { w: w * d, h: h * d, material, seed, units: None }, [ox * d, oy * d])
}

impl GpuView {
    // Editing between ticks should leave queued impulses for the next real frame.
    pub(crate) fn refresh_stamps(&mut self) {
        self.bodies.tick_with_forces(&mut self.sim, &mut self.live, 0., Vec::new());
    }
    fn space_for(&self, x: i32, y: i32, m: &Mask) -> bool {
        if self.sim.bodies.len() >= jp_gpu::MAX_BODIES || x < 0 || y < 0 || x > self.sensed.w - m.w || y > self.sensed.h - m.h {
            return false;
        }
        let s = self.sim.settings.pixel_size_m;
        let others: Vec<_> = self.sim.bodies.iter().collect();
        for (i, mat) in m.material.iter().enumerate() {
            if *mat == 0 {
                continue;
            }
            let (u, v) = (x + i as i32 % m.w, y + i as i32 / m.w);
            if self.sim.world.material_at(u, v).0 != 0 || others.iter().any(|(b, p)| covers(p, &b.mask, s, (u as f32 + 0.5) * s, (v as f32 + 0.5) * s)) {
                return false;
            }
        }
        true
    }

    // Selected fixed drawings can be released as bodies. Stop at the boundary and
    // reject oversized or supported terrain without changing any pixels.
    fn lift(&mut self, x: i32, y: i32) -> Option<(u32, [f32; 2])> {
        if self.sim.bodies.len() >= jp_gpu::MAX_BODIES {
            return None;
        }
        let wall = self.sim.table.id(crate::boundary::NAME)?;
        let mut open = vec![(x, y)];
        let mut seen = std::collections::BTreeSet::new();
        let mut px = Vec::new();
        let (mut l, mut b, mut r, mut t) = (x, y, x, y);
        while let Some((u, v)) = open.pop() {
            if !seen.insert((u, v)) {
                continue;
            }
            let cell = self.sim.world.pixel(u, v);
            if cell.material.0 == 0 {
                continue;
            }
            if cell.material == wall || px.len() >= EDIT_CELLS_MAX {
                return None;
            }
            l = l.min(u);
            b = b.min(v);
            r = r.max(u);
            t = t.max(v);
            if (r - l + 1) * (t - b + 1) > 250_000 {
                return None;
            }
            px.push((u, v, cell.material.0));
            open.extend([(u - 1, v), (u + 1, v), (u, v - 1), (u, v + 1)]);
        }
        if px.is_empty() {
            return None;
        }
        let (w, h) = (r - l + 1, t - b + 1);
        let mut mask = Mask { w, h, material: vec![0; (w * h) as usize], seed: vec![0; (w * h) as usize], units: None };
        for &(u, v, m) in &px {
            mask.material[((v - b) * w + u - l) as usize] = m;
        }
        let s = self.sim.settings.pixel_size_m;
        let id = self.sim.bodies.add(&self.sim.table, &self.sim.settings, mask, l as f32 * s, b as f32 * s, Launch::default())?;
        for (u, v, _) in px {
            self.sim.erase_ground(PixelRect { x0: u, y0: v, x1: u + 1, y1: v + 1 });
        }
        crate::strike::ground(&self.sim, &mut self.live, l, b, r + 1, t + 1);
        Some((id, [(x - l) as f32 * s + 0.5 * s, (y - b) as f32 * s + 0.5 * s]))
    }

    pub(crate) fn cut_mounts(&mut self, r: PixelRect, keep: &mut Vec<u32>) {
        let s = self.sim.settings.pixel_size_m;
        let mut ids: Vec<_> = self.sim.bodies.pins().map(|(id, _)| id).collect();
        if self.cuts_loose {
            let b = &self.sim.bodies;
            let loose: Vec<_> = b.iter().map(|(b, _)| b.id).filter(|id| !ids.contains(id) && !keep.contains(id) && !b.is_puppet(*id)).collect();
            ids.extend(loose);
        }
        for id in ids {
            let Some((body, p)) = self.sim.bodies.get(id) else { continue };
            // The turned mask's bounds: a body the eraser is nowhere near isn't walked cell by cell.
            let (w, h) = (body.mask.w as f32, body.mask.h as f32);
            let (x, y) = (p.x_m / s + (w * p.cos).min(0.) + (-h * p.sin).min(0.), p.y_m / s + (w * p.sin).min(0.) + (h * p.cos).min(0.));
            let (wide, high) = (w * p.cos.abs() + h * p.sin.abs(), w * p.sin.abs() + h * p.cos.abs());
            if x > r.x1 as f32 || y > r.y1 as f32 || x + wide < r.x0 as f32 || y + high < r.y0 as f32 {
                keep.push(id);
                continue;
            }
            let mut cells = vec![];
            for (k, m) in body.mask.material.iter().enumerate() {
                if *m == 0 {
                    continue;
                }
                let (u, v) = (k as i32 % body.mask.w, k as i32 / body.mask.w);
                let (a, b) = (u as f32 + 0.5, v as f32 + 0.5);
                let x = (p.x_m / s + a * p.cos - b * p.sin).floor() as i32;
                let y = (p.y_m / s + a * p.sin + b * p.cos).floor() as i32;
                if (r.x0..r.x1).contains(&x) && (r.y0..r.y1).contains(&y) {
                    cells.push(k as u32);
                }
            }
            if cells.is_empty() {
                keep.push(id);
            } else {
                match self.sim.bodies.edit(&self.sim.table, &self.sim.settings, id, &cells) {
                    Ok(done) => keep.extend(done.pieces.iter().map(|p| p.0)),
                    // No room for its pieces: it stays whole.
                    Err(_) => keep.push(id),
                }
            }
        }
    }

    pub(crate) fn fatigue(&mut self) {
        let s = self.sim.settings.pixel_size_m;
        let d = self.play_density();
        let bodies = &mut self.sim.bodies;
        let ids: Vec<_> = bodies.pins().filter(|(_, q)| matches!(q.mode, JointMode::Scoop | JointMode::Hammer)).collect();
        for (id, q) in ids {
            let Some((b, p)) = bodies.get(id) else { continue };
            let impact = bodies.peak_contact_impulse_ns(id) / (b.mass.mass_kg as f32).max(0.001);
            let blocked = q.mode == JointMode::Scoop && q.stroke_s > 0. && q.load > 0.95 && p.spin_rad_s.abs() < 0.38;
            let strain = (q.strain + if blocked { self.tick_s * 2.8 } else { -self.tick_s * 0.25 } + impact.max(0.).powi(2) / 12.).clamp(0., 1.);
            if strain < 1. {
                if let Some(pin) = bodies.pin_mut(id) {
                    pin.strain = strain;
                }
                continue;
            }
            // Break the loaded wood just outside the hub. The cut itself becomes debris too.
            let u = q.local_m[0] / s + if q.mode == JointMode::Scoop { -10. } else { 10. } * d as f32;
            let mut cut = Vec::new();
            for y in 0..b.mask.h {
                let x = u.floor() as i32;
                if b.mask.at(x, y) == 0 {
                    continue;
                }
                let (a, c) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
                cut.push([p.x_m + a * p.cos - c * p.sin, p.y_m + a * p.sin + c * p.cos]);
            }
            if let Some(pin) = bodies.pin_mut(id) {
                pin.burnt = true;
                pin.drive = 0.;
                pin.mode = JointMode::Pivot;
                pin.stroke_s = 0.;
                pin.load = 0.;
                pin.torque_nm = 0.;
                pin.strain = 1.;
            }
            if !cut.is_empty() {
                let _ = bodies.damage(&self.sim.table, &self.sim.settings, id, &cut);
            }
        }
    }
}

#[wasm_bindgen]
impl GpuView {
    pub fn platform(&mut self, x: i32, y: i32, w: i32, h: i32, material: u16, pinned: bool) -> Option<u32> {
        if self.sim.table.family(MaterialId(material)) != Some(jp_materials::Family::Solid)
            || !(2..=1500).contains(&w)
            || !(2..=100).contains(&h)
            || (pinned && self.sim.bodies.pins().count() >= LIMIT)
        {
            return None;
        }
        let mask = Mask::filled(w, h, MaterialId(material), |_, _| 1);
        if !self.space_for(x, y, &mask) {
            return None;
        }
        let id = self.sim.add_shape(MaterialId(material), x, y, w, h, &vec![true; (w * h) as usize])?;
        if pinned {
            let s = self.sim.settings.pixel_size_m;
            self.sim.bodies.pin(id, [w as f32 * 0.5 * s, h as f32 * 0.5 * s], JointMode::Fixed, s)?;
        }
        // A following pour, even while paused, must see these cells as occupied.
        self.refresh_stamps();
        self.live.displace_stamp(id);
        Some(id)
    }
    /// A drawn shape as one falling body (pixel-game-4#513): the mask's rows from the bottom, corner at world pixel
    /// (x0, y0). What ground or another body already holds is left out, and the largest piece remaining is the shape,
    /// so nothing starts wedged and gets thrown. Loose matter under it is moved aside. None when no piece is left, or
    /// there are as many bodies as the engine takes.
    #[allow(clippy::too_many_arguments)]
    pub fn drawn_body(&mut self, material: u16, x0: i32, y0: i32, w: i32, h: i32, mask: &[u8]) -> Option<u32> {
        let mat = MaterialId(material);
        if self.sim.table.family(mat) != Some(jp_materials::Family::Solid)
            || !(1..=self.sensed.w).contains(&w)
            || !(1..=self.sensed.h).contains(&h)
            || mask.len() != (w * h) as usize
            || self.sim.bodies.len() >= jp_gpu::MAX_BODIES
        {
            return None;
        }
        let s = self.sim.settings.pixel_size_m;
        let (cx, cy, reach) = ((x0 as f32 + 0.5 * w as f32) * s, (y0 as f32 + 0.5 * h as f32) * s, (w as f32).hypot(h as f32) * s);
        let near: Vec<_> =
            self.sim.bodies.iter().filter(|(b, p)| (p.x_m - cx).hypot(p.y_m - cy) < reach + 1.5 * (b.mask.w as f32).hypot(b.mask.h as f32) * s).collect();
        let free: Vec<bool> = mask
            .iter()
            .enumerate()
            .map(|(i, &on)| {
                let (u, v) = (x0 + i as i32 % w, y0 + i as i32 / w);
                on != 0
                    && (0..self.sensed.w).contains(&u)
                    && (0..self.sensed.h).contains(&v)
                    && self.sim.world.material_at(u, v).0 == 0
                    && !near.iter().any(|(b, p)| covers(p, &b.mask, s, (u as f32 + 0.5) * s, (v as f32 + 0.5) * s))
            })
            .collect();
        let (l, b, pw, ph, piece) = jp_bodies::largest_piece(&free, w, h)?;
        let id = self.sim.add_shape(mat, x0 + l, y0 + b, pw, ph, &piece)?;
        self.refresh_stamps();
        self.live.displace_stamp(id);
        Some(id)
    }

    /// With `on`, the eraser cuts what it crosses out of a loose body, as it does a pinned one, and its pieces fall on
    /// their own. Without, a loose body goes whole when its centre is erased and is untouched otherwise.
    pub fn eraser_cuts_bodies(&mut self, on: bool) {
        self.cuts_loose = on;
    }

    /// Loose bodies stay in front of the liquid beside them instead of taking its tint.
    pub fn bodies_in_front(&mut self, on: bool) {
        self.live.bodies_in_front(on);
    }

    /// A body's place for a record: its centre of mass in world pixels, and its angle in radians.
    pub fn body_pose(&self, id: u32) -> Vec<f32> {
        let s = self.sim.settings.pixel_size_m;
        self.sim.bodies.iter().find(|(b, _)| b.id == id).map_or_else(Vec::new, |(b, p)| {
            let (u, v) = jp_bodies::mask_centre(&b.mask);
            let (u, v) = (u * s, v * s);
            vec![(p.x_m + u * p.cos - v * p.sin) / s, (p.y_m + u * p.sin + v * p.cos) / s, p.sin.atan2(p.cos)]
        })
    }

    pub fn workshop_place(&mut self, kind: u8, x: f32, y: f32, drive: f32, strength: f32) -> Option<u32> {
        if kind > 5
            || ![x, y, drive, strength].iter().all(|v| v.is_finite())
            || !(0.0..self.sensed.w as f32).contains(&x)
            || !(0.0..self.sensed.h as f32).contains(&y)
        {
            return None;
        }
        let s = self.sim.settings.pixel_size_m;
        let d = self.play_density();
        if kind != 0 && self.sim.bodies.pins().count() >= LIMIT {
            return None;
        }
        let (id, local) = if kind >= 4 {
            let (mask, [u, v]) = build(mode(kind)?, d, self.sim.table.id("wood")?.0, self.sim.table.id("steel")?.0);
            let (l, b) = (x.floor() as i32 - u, y.floor() as i32 - v);
            if !self.space_for(l, b, &mask) {
                return None;
            }
            let id = self.sim.bodies.add(&self.sim.table, &self.sim.settings, mask, l as f32 * s, b as f32 * s, Launch::default())?;
            (id, [(u as f32 + 0.5) * s, (v as f32 + 0.5) * s])
        } else {
            let found = self.sim.bodies.body_at(x * s, y * s, s);
            if let Some((id, _)) = found
                && kind == 0
            {
                self.sim.bodies.unpin(id)?;
                self.refresh_stamps();
                return Some(id);
            }
            let hit = found.or_else(|| self.lift(x.floor() as i32, y.floor() as i32))?;
            if kind == 0 {
                self.refresh_stamps();
                return Some(hit.0);
            }
            hit
        };
        self.sim.bodies.pin(id, local, mode(kind)?, s)?;
        self.set_drive(id, drive, strength, false);
        self.refresh_stamps();
        if kind == 1 || kind >= 4 {
            self.live.displace_stamp(id);
        }
        Some(id)
    }

    pub fn set_drive(&mut self, id: u32, drive: f32, strength: f32, cycle: bool) -> bool {
        let Some(q) = self.sim.bodies.pin_mut(id) else { return false };
        if !drive.is_finite() || !strength.is_finite() || q.burnt {
            return false;
        }
        q.drive = drive.clamp(-1., 1.);
        q.strength = strength.clamp(0.2, 3.);
        if cycle && q.mode == JointMode::Scoop && q.stroke_s <= 0. {
            q.stroke_s = 0.72;
        }
        true
    }
    pub fn mounts(&self) -> Vec<f32> {
        let s = self.sim.settings.pixel_size_m;
        let mut v = Vec::new();
        for (id, q) in self.sim.bodies.pins() {
            let Some((_, p)) = self.sim.bodies.get(id) else { continue };
            let row: [f32; ROW] = [
                id as f32,
                q.mode as u8 as f32,
                q.at_m[0] / s,
                q.at_m[1] / s,
                p.sin.atan2(p.cos),
                p.spin_rad_s,
                q.drive,
                q.strength,
                q.torque_nm,
                q.load,
                q.heat,
                q.burnt as u8 as f32,
                q.stroke_s,
                q.strain,
            ];
            v.extend(row);
        }
        v
    }
}
