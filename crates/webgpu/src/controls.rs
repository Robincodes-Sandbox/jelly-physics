//! Optional spatial admission and activity controls, ADR 0169. The host
//! chooses priorities. No camera, actor or material-specific policy here.
use crate::GpuView;
use jp_materials::{Family, MaterialId};
use jp_play::Matter;
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

#[derive(Default, Clone, Copy)]
struct Port {
    material: u16,
    x: i32,
    y: i32,
    rate: f64,
    credit: f64,
}

#[derive(Default, Clone)]
struct Region {
    cap: u32,
    count: u32,
    pending: u32,
    active: u32,
    admitted: u32,
    refused: u32,
    drains: u32,
}

pub(crate) struct Controls {
    size: [u32; 2],
    columns: u32,
    limit: u32,
    regions: Vec<Region>,
    strides: Vec<u32>,
    tick: u64,
    // Offers at tick T are absent from the copy taken before stepping T.
    offers: VecDeque<(u64, usize)>,
    pub(crate) asleep: Vec<bool>,
    cells: Vec<bool>,
    pitch: usize,
    ports: [Port; 16],
}

impl Controls {
    fn index(&self, x: f32, y: f32) -> usize {
        let i = (x.max(0.) as u32 / self.size[0]).min(self.columns - 1);
        let j = (y.max(0.) as u32 / self.size[1]).min(self.regions.len() as u32 / self.columns - 1);
        (j * self.columns + i) as usize
    }
    pub(crate) fn observe(&mut self, tick: u64, copy: &[f32]) {
        self.tick = tick;
        for r in &mut self.regions {
            r.count = 0;
            r.active = 0;
        }
        while let Some(&(t, i)) = self.offers.front() {
            if t >= tick {
                break;
            }
            self.regions[i].pending -= 1;
            self.offers.pop_front();
        }
        self.cells.fill(false);
        for (k, p) in copy.as_chunks::<5>().0.iter().enumerate() {
            let i = self.index(p[0], p[1]);
            let r = &mut self.regions[i];
            r.count += 1;
            if self.asleep[k] {
                continue;
            }
            let x = p[0] as usize / 2;
            let y = p[1] as usize / 2;
            if x < self.pitch && y < self.cells.len() / self.pitch && !self.cells[y * self.pitch + x] {
                self.cells[y * self.pitch + x] = true;
                r.active += 1;
            }
        }
    }
    fn room(&self, i: usize) -> bool {
        let r = &self.regions[i];
        r.count + r.pending < r.cap && self.regions.iter().map(|r| r.count + r.pending).sum::<u32>() < self.limit
    }
}
#[wasm_bindgen]
impl GpuView {
    /// Start on a sized view. Disable with limit zero. Up to 64 regions in bottom-up row order.
    pub fn control_regions(&mut self, width: u32, height: u32, limit: u32) -> bool {
        if limit == 0 {
            self.controls = None;
            self.live.activity_grid(0, 0, 0, &[]);
            return true;
        }
        let (w, h) = (self.sensed.w.max(0) as u32, self.sensed.h.max(0) as u32);
        if width == 0 || height == 0 || w == 0 || h == 0 || self.controls.is_some() {
            return false;
        }
        let columns = w.div_ceil(width);
        let n = columns.saturating_mul(h.div_ceil(height));
        if n > 64 {
            return false;
        }
        let pitch = w.div_ceil(2) as usize;
        let mut c = Controls {
            size: [width, height],
            columns,
            limit,
            regions: vec![Region { cap: limit, ..Default::default() }; n as usize],
            strides: vec![1; n as usize],
            tick: 0,
            offers: VecDeque::new(),
            asleep: vec![false; self.sensed.copy.len() / 5],
            cells: vec![false; pitch * h.div_ceil(2) as usize],
            pitch,
            ports: Default::default(),
        };
        c.observe(self.sensed.copy_tick as u64, &self.sensed.copy);
        self.live.activity_grid(width, height, columns, &c.strides);
        self.controls = Some(c);
        true
    }

    pub fn control_activity(&mut self, index: usize, stride: u32, limit: u32) -> bool {
        let Some(c) = &mut self.controls else { return false };
        if !matches!(stride, 1 | 2 | 4) || index >= c.regions.len() {
            return false;
        }
        c.regions[index].cap = limit;
        if c.strides[index] != stride {
            c.strides[index] = stride;
            self.live.activity_grid(c.size[0], c.size[1], c.columns, &c.strides);
        }
        true
    }

    pub fn control_motion(&mut self, material: u16, drag_per_s: f32, full_s: f32) -> bool {
        if self.controls.is_none() || !drag_per_s.is_finite() || !full_s.is_finite() || material == 0 {
            return false;
        }
        self.live.motion_response(material, drag_per_s, (full_s.clamp(0., 60.) / self.tick_s).round() as u32);
        true
    }

    /// A controlled source transfers ownership only on success.
    pub fn control_emit(&mut self, material: u16, x: f32, y: f32, vx: f32, vy: f32) -> bool {
        self.offer(material, [x, y], [vx, vy], false)
    }

    fn offer(&mut self, material: u16, [x, y]: [f32; 2], [vx, vy]: [f32; 2], replacing: bool) -> bool {
        let Some(c) = &mut self.controls else { return false };
        if !matches!(self.sim.table.family(MaterialId(material)), Some(Family::Liquid | Family::Granular)) {
            return false;
        }
        if !(0.0..self.sensed.w as f32).contains(&x) || !(0.0..self.sensed.h as f32).contains(&y) || !(0.0..=30.).contains(&vx.hypot(vy)) {
            return false;
        }
        let i = c.index(x, y);
        if !c.room(i) || !self.live.can_place_particles(1) || !self.live.queue_fragment([x, y], [vx, vy], material, replacing) {
            c.regions[i].refused += 1;
            return false;
        }
        c.regions[i].pending += 1;
        c.regions[i].admitted += 1;
        c.offers.push_back((self.ticks, i));
        true
    }

    /// Transfer one anchored pixel without clearing any neighbouring or overlapping matter.
    pub fn control_release(&mut self, x: i32, y: i32, expected: u16, loose: u16, vx: f32, vy: f32) -> bool {
        if self.controls.is_none() || expected == 0 || self.sensed.pixel(x, y).is_none() {
            return false;
        }
        let (world, _) = self.world();
        if world.ground_material(x, y) != expected || world.protected_ground(x, y) {
            return false;
        }
        if !self.offer(loose, [x as f32 + 0.5, y as f32 + 0.5], [vx, vy], true) {
            return false;
        }
        self.world().0.break_cell((x & !1, y & !1), &[(x, y)]);
        true
    }

    pub fn control_port(&mut self, index: usize, material: u16, x: i32, y: i32, rate: f64) -> bool {
        let Some(c) = &mut self.controls else { return false };
        let Some(p) = c.ports.get_mut(index) else { return false };
        if !rate.is_finite()
            || rate.abs() > f64::from(self.sim.settings.tick_hz)
            || !(0..self.sensed.w).contains(&x)
            || !(0..self.sensed.h).contains(&y)
            || !matches!(self.sim.table.family(MaterialId(material)), Some(Family::Liquid | Family::Granular))
            || self.live.particle_kg(material).is_none()
        {
            return false;
        }
        let credit = if p.material == material && rate * p.rate > 0. { p.credit } else { 0. };
        *p = Port { material, x, y, rate, credit };
        true
    }

    /// Sample tick then [population, active cells, pending, accepted, rejected, drain requests, stride, ceiling] per region.
    pub fn control_read(&self) -> Vec<f64> {
        let Some(c) = &self.controls else { return vec![] };
        let mut out = vec![c.tick as f64];
        for (r, &stride) in c.regions.iter().zip(&c.strides) {
            out.extend([r.count, r.active, r.pending, r.admitted, r.refused, r.drains, stride, r.cap].map(f64::from));
        }
        out
    }
}

impl GpuView {
    pub(crate) fn step_ports(&mut self) {
        for k in 0..16 {
            let Some(c) = &mut self.controls else { return };
            let p = c.ports[k];
            if p.rate == 0. {
                continue;
            }
            let i = c.index(p.x as f32, p.y as f32);
            let cadence = c.strides[i].min((f64::from(self.sim.settings.tick_hz) / p.rate.abs()) as u32).max(1);
            c.ports[k].credit += p.rate.abs() * f64::from(self.tick_s);
            if !self.ticks.is_multiple_of(u64::from(cadence)) || c.ports[k].credit < 1. {
                continue;
            }
            c.ports[k].credit -= 1.;
            if p.rate > 0. {
                self.control_emit(p.material, p.x as f32 + 0.5, p.y as f32 + 0.5, 0., 0.);
            } else if self.live.erase_material(p.x, p.y, p.x + 1, p.y + 1, p.material) {
                self.live.wake_rect_px([p.x, p.y, p.x + 1, p.y + 1]);
                c.regions[i].drains += 1;
            }
        }
    }
}
