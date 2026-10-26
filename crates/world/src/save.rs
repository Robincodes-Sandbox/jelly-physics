//! The world in a save file (ADR 0031): every chunk's pixel arrays and every particle field, in storage order, so
//! a loaded world hashes as the saved one did.

use crate::{Chunk, ChunkKey, Particles, World};
use jp_base::bytes::{Reader, Writer};

impl World {
    pub fn write(&self, w: &mut Writer) {
        w.u32(self.chunks.len() as u32);
        for (k, c) in &self.chunks {
            w.i32(k.x);
            w.i32(k.y);
            w.u16s(&c.material);
            w.u8s(&c.seed);
            w.f32s(&c.enthalpy_j_kg);
            w.f32s(&c.moisture);
            w.u8s(&c.flags);
            w.u32(c.count);
        }
        self.particles.write(w);
    }

    pub fn read(r: &mut Reader) -> Result<World, String> {
        let mut world = World::default();
        let n = r.u32()?;
        for _ in 0..n {
            let key = ChunkKey { x: r.i32()?, y: r.i32()? };
            let c = Chunk { material: r.u16s()?, seed: r.u8s()?, enthalpy_j_kg: r.f32s()?, moisture: r.f32s()?, flags: r.u8s()?, count: r.u32()?, revision: 1 };
            let area = Chunk::default().material.len();
            if [c.material.len(), c.seed.len(), c.enthalpy_j_kg.len(), c.moisture.len(), c.flags.len()].iter().any(|&l| l != area) {
                return Err(format!("chunk ({}, {}) is not {area} pixels", key.x, key.y));
            }
            world.chunks.insert(key, c);
        }
        world.revision = 1;
        world.particles = Particles::read(r)?;
        Ok(world)
    }
}

impl Particles {
    fn write(&self, w: &mut Writer) {
        for v in self.f32_fields() {
            w.f32s(v);
        }
        w.u16s(&self.material);
        w.u8s(&self.seed);
        w.u16s(&self.still_ticks);
        w.u32s(&self.id);
        w.u32(self.next_id);
    }

    fn read(r: &mut Reader) -> Result<Particles, String> {
        let mut p = Particles::default();
        for v in [
            &mut p.x_m,
            &mut p.y_m,
            &mut p.vx_m_s,
            &mut p.vy_m_s,
            &mut p.cux,
            &mut p.cuy,
            &mut p.cvx,
            &mut p.cvy,
            &mut p.fe_xx,
            &mut p.fe_xy,
            &mut p.fe_yx,
            &mut p.fe_yy,
            &mut p.dilation,
            &mut p.mass_kg,
            &mut p.enthalpy_j_kg,
            &mut p.moisture,
        ] {
            *v = r.f32s()?;
        }
        p.material = r.u16s()?;
        p.seed = r.u8s()?;
        p.still_ticks = r.u16s()?;
        p.id = r.u32s()?;
        p.next_id = r.u32()?;
        let n = p.x_m.len();
        if p.f32_fields().iter().any(|v| v.len() != n) || [p.material.len(), p.seed.len(), p.still_ticks.len(), p.id.len()].iter().any(|&l| l != n) {
            return Err("particle fields differ in length".into());
        }
        Ok(p)
    }

    /// The f32 fields in the order the save writes them.
    fn f32_fields(&self) -> [&Vec<f32>; 16] {
        [
            &self.x_m,
            &self.y_m,
            &self.vx_m_s,
            &self.vy_m_s,
            &self.cux,
            &self.cuy,
            &self.cvx,
            &self.cvy,
            &self.fe_xx,
            &self.fe_xy,
            &self.fe_yx,
            &self.fe_yy,
            &self.dilation,
            &self.mass_kg,
            &self.enthalpy_j_kg,
            &self.moisture,
        ]
    }
}
