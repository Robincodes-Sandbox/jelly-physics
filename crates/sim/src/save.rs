//! A save file of a whole sim between ticks (ADR 0031): a header naming the scene and pixel size it was built from,
//! the material names to check against, then the world, the friction's warm start, the bodies and the commands
//! still running (pours, pushes, the hand's hold).

use crate::Sim;
use jp_base::bytes::{Reader, Writer};
use jp_bodies::{Mask, Pose};
use jp_world::World;

#[cfg(test)]
#[path = "save_tests.rs"]
mod tests;

const MAGIC: &[u8; 8] = b"JPSTATE\0";
/// The layout of the file; bumped when it changes. Distinct from the physics version, which the header carries.
pub const SAVE_FORMAT: u32 = 2;

/// What a reader needs to build the sim a save goes into.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveHeader {
    pub format: u32,
    pub physics: u32,
    pub scene: u32,
    pub scene_name: String,
    pub pixel_size_m: f32,
    pub tick: u64,
}

impl SaveHeader {
    pub fn read(bytes: &[u8]) -> Result<SaveHeader, String> {
        Self::from(&mut Reader::new(bytes))
    }

    fn from(r: &mut Reader) -> Result<SaveHeader, String> {
        let mut magic = [0u8; 8];
        for b in &mut magic {
            *b = r.u8()?;
        }
        if &magic != MAGIC {
            return Err("not a jp state file".into());
        }
        let format = r.u32()?;
        if !(1..=SAVE_FORMAT).contains(&format) {
            return Err(format!("save format {format}, this build reads {SAVE_FORMAT}"));
        }
        Ok(SaveHeader { format, physics: r.u32()?, scene: r.u32()?, scene_name: r.str()?, pixel_size_m: r.f32()?, tick: r.u64()? })
    }
}

impl Sim {
    pub fn save(&self, scene: u32, scene_name: &str) -> Vec<u8> {
        let mut w = Writer::default();
        w.0.extend_from_slice(MAGIC);
        w.u32(SAVE_FORMAT);
        w.u32(crate::PHYSICS_VERSION);
        w.u32(scene);
        w.str(scene_name);
        w.f32(self.settings.pixel_size_m);
        w.u64(self.tick);
        w.u64(self.seed);
        w.f64(self.outflow_kg);
        w.u32(self.table.len() as u32);
        for id in 1..=self.table.len() {
            w.str(self.table.get(jp_materials::MaterialId(id as u16)).map_or("", |m| m.name.as_str()));
        }
        self.world.write(&mut w);
        self.matter.write_warm(&mut w);
        w.u32(self.bodies.next_id());
        w.u32(self.bodies.len() as u32);
        for (b, p) in self.bodies.iter() {
            w.u32(b.id);
            w.i32(b.mask.w);
            w.i32(b.mask.h);
            w.u16s(&b.mask.material);
            w.u8s(&b.mask.seed);
            w.u8(u8::from(b.mask.units.is_some()));
            if let Some(units) = &b.mask.units {
                w.u32(units.len() as u32);
                for &unit in units {
                    w.u64(unit);
                }
            }
            for x in [p.x_m, p.y_m, p.cos, p.sin, p.vx_m_s, p.vy_m_s, p.spin_rad_s] {
                w.f32(x);
            }
            w.u8(u8::from(p.sleeping));
        }
        crate::command::write_running(self, &mut w);
        w.0
    }

    /// Replaces this sim's state with a save's. The sim must be built from the header's scene and pixel size, with
    /// the same materials in the same order; anything else is refused rather than guessed.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<SaveHeader, String> {
        let mut r = Reader::new(bytes);
        let head = SaveHeader::from(&mut r)?;
        if head.pixel_size_m != self.settings.pixel_size_m {
            return Err(format!("saved at {} m pixels, this sim is {} m", head.pixel_size_m, self.settings.pixel_size_m));
        }
        self.tick = head.tick;
        self.seed = r.u64()?;
        self.outflow_kg = r.f64()?;
        let n = r.u32()? as usize;
        let names: Vec<String> = (0..n).map(|_| r.str()).collect::<Result<_, _>>()?;
        let ours: Vec<&str> = (1..=self.table.len()).map(|id| self.table.get(jp_materials::MaterialId(id as u16)).map_or("", |m| m.name.as_str())).collect();
        if names != ours {
            return Err(format!("saved materials {names:?} differ from this build's {ours:?}"));
        }
        self.world = World::read(&mut r)?;
        self.band = None;
        self.matter.read_warm(&mut r)?;
        self.bodies = jp_bodies::Bodies::default();
        let next = r.u32()?;
        for _ in 0..r.u32()? {
            let id = r.u32()?;
            let mut mask = Mask { w: r.i32()?, h: r.i32()?, material: r.u16s()?, seed: r.u8s()?, units: None };
            if head.format >= 2 && r.u8()? != 0 {
                let n = r.u32()? as usize;
                if n != mask.material.len() {
                    return Err(format!("body {id}'s represented mass is not its size"));
                }
                mask.units = Some((0..n).map(|_| r.u64()).collect::<Result<_, _>>()?);
            }
            if mask.material.len() != (mask.w.max(0) * mask.h.max(0)) as usize || mask.seed.len() != mask.material.len() {
                return Err(format!("body {id}'s mask is not its size"));
            }
            let mut f = [0.0f32; 7];
            for x in &mut f {
                *x = r.f32()?;
            }
            let pose = Pose { x_m: f[0], y_m: f[1], cos: f[2], sin: f[3], vx_m_s: f[4], vy_m_s: f[5], spin_rad_s: f[6], sleeping: r.u8()? != 0 };
            self.bodies.restore(&self.table, &self.settings, id, mask, pose).ok_or(format!("body {id} has no matter"))?;
        }
        self.bodies.set_next_id(next);
        crate::command::read_running(self, &mut r)?;
        if !r.done() {
            return Err("bytes left after the bodies".into());
        }
        self.last = crate::TickStats::default();
        Ok(head)
    }
}
