//! Sandbox props ride the existing rigid and pressure solvers. Only joined crates track a failure threshold.

use std::collections::BTreeMap;

use crate::{GpuView, character::covers, strike::World};
use jp_bodies::Mask;
use jp_gpu::{BodyForces, MAX_BODIES};
use jp_materials::Table;
use jp_play::Matter;
use jp_play::props::{PropKind, PropSpec};
use jp_scene::scenes::sandbox_density_at;
use wasm_bindgen::prelude::*;

const INTACT_LIMIT: usize = 24;
const CRATE: &str = "crate boards";
const BARREL: &str = "barrel staves";

pub(crate) struct Props {
    spec: PropSpec,
    slots: BTreeMap<u32, Prop>,
    broken: u32,
}

struct Prop {
    kind: PropKind,
    pressure_n: f32,
}

impl Props {
    pub(crate) fn new() -> Result<Self, JsError> {
        let spec = PropSpec::builtin().map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Self { spec, slots: BTreeMap::new(), broken: 0 })
    }

    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.broken = 0;
    }

    fn insert(&mut self, id: u32, kind: PropKind) {
        self.slots.insert(id, Prop { kind, pressure_n: 0.0 });
    }

    pub(crate) fn restore(&mut self, id: u32, mask: &Mask, table: &Table) {
        for (name, kind) in [(CRATE, PropKind::Crate), (BARREL, PropKind::Barrel)] {
            if table.id(name).is_some_and(|m| mask.material.contains(&m.0)) {
                self.insert(id, kind);
                return;
            }
        }
    }

    pub(crate) fn note_contact(&mut self, id: u32, force_n: f32) {
        if let Some(prop) = self.slots.get_mut(&id)
            && prop.kind == PropKind::Crate
        {
            prop.pressure_n = prop.pressure_n.max(force_n);
        }
    }

    pub(crate) fn take_pressure(&mut self, pushes: &[BodyForces]) {
        for prop in self.slots.values_mut() {
            prop.pressure_n = 0.0;
        }
        for (_, rows) in pushes {
            for (id, f) in rows {
                if let Some(prop) = self.slots.get_mut(id)
                    && prop.kind == PropKind::Crate
                {
                    prop.pressure_n = prop.pressure_n.max(f[0].hypot(f[1]));
                }
            }
        }
    }
}

impl GpuView {
    pub(crate) fn step_props(&mut self) {
        let bodies = &mut self.sim.bodies;
        self.props.slots.retain(|id, _| bodies.get(*id).is_some());
        let Some(wood) = self.sim.table.id("wood") else { return };
        let s = self.sim.settings.pixel_size_m;
        let d = sandbox_density_at(s, self.sim.settings.play_pixel_m);
        self.props.slots.retain(|id, prop| {
            if prop.kind != PropKind::Crate || bodies.len() + 3 >= MAX_BODIES {
                return true;
            }
            let Some((body, _)) = bodies.get(*id) else { return false };
            let load_n = (bodies.peak_contact_impulse_ns(*id) / self.tick_s).max(prop.pressure_n);
            if !self.props.spec.breaks(load_n, body.mask.w.min(body.mask.h), s) {
                return true;
            }
            if bodies.split_boards(&self.sim.table, &self.sim.settings, *id, wood, |x, y, w, h| self.props.spec.board(x, y, w, h, d)).is_none() {
                return true;
            }
            self.props.broken += 1;
            false
        });
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Place a free crate (0) or barrel (1), with its centre in world pixels.
    pub fn spawn_prop(&mut self, kind: u8, x: f32, y: f32) -> Option<u32> {
        if !self.entities_supported() || self.props.slots.len() >= INTACT_LIMIT || self.sim.bodies.len() >= MAX_BODIES {
            return None;
        }
        let (kind, name) = match kind {
            0 => (PropKind::Crate, CRATE),
            1 => (PropKind::Barrel, BARREL),
            _ => return None,
        };
        let material = self.sim.table.id(name)?;
        let hoop = self.sim.table.id("steel").unwrap_or(material);
        let s = self.sim.settings.pixel_size_m;
        let d = sandbox_density_at(s, self.sim.settings.play_pixel_m);
        let mask = self.props.spec.mask(kind, d, material, hoop);
        let (w, h) = (self.sensed.w, self.sensed.h);
        if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
            return None;
        }
        let x0 = (x - mask.w as f32 / 2.0).round() as i32;
        let y0 = (y - mask.h as f32 / 2.0).round() as i32;
        if x0 < 0 || y0 < 0 || x0 + mask.w > w || y0 + mask.h > h {
            return None;
        }
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        for dy in 0..mask.h {
            for dx in 0..mask.w {
                if mask.at(dx, dy) == 0 {
                    continue;
                }
                let (x, y) = (x0 + dx, y0 + dy);
                let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
                if world.at(x, y).kind.solid() || world.sim.bodies.iter().any(|(b, p)| covers(&p, &b.mask, s, wx, wy)) {
                    return None;
                }
            }
        }
        let id = self.sim.bodies.add(&self.sim.table, &self.sim.settings, mask, x0 as f32 * s, y0 as f32 * s, Default::default())?;
        self.props.insert(id, kind);
        Some(id)
    }

    pub fn props_broken(&self) -> u32 {
        self.props.broken
    }
}
