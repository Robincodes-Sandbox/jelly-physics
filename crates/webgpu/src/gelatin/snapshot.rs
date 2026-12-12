//! Optional length-delimited gelatin extension of the sandbox setup format.
use super::{Cube, Gelatin, LIMIT, MAX_DENSITY, Membrane, NODES, SIDES_PLAY_PX, Slosh, WALL_PLAY_PX};
use crate::GpuView;

pub(crate) const LEGACY_MAGIC: &[u8; 4] = b"GEL1";
pub(crate) const MAGIC: &[u8; 4] = b"GEL2";
const LEGACY_RECORD: usize = 12 + (NODES * 4 + 2) * 4;
const RECORD: usize = LEGACY_RECORD + 18;

impl Gelatin {
    pub(crate) fn snapshot(&self, out: &mut Vec<u8>) {
        if self.cubes.is_empty() {
            return;
        }
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&((self.cubes.len() * RECORD) as u32).to_le_bytes());
        for c in &self.cubes {
            out.extend_from_slice(&c.fill.to_le_bytes());
            out.extend_from_slice(&(c.side_px as u16).to_le_bytes());
            out.extend_from_slice(&(c.wall_px as u16).to_le_bytes());
            out.extend_from_slice(&[c.tear.map_or(u8::MAX, |e| e as u8), 0]);
            out.extend_from_slice(&c.next.to_le_bytes());
            for value in c.mesh.points.iter().chain(&c.mesh.velocity).flatten().copied().chain([c.mesh.damage, c.mesh.strain]) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&(c.fill_rows as u16).to_le_bytes());
            for value in c.slosh.record() {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
    }
}

impl GpuView {
    pub(crate) fn load_gelatin(&mut self, data: &[u8], materials: &[u16], legacy: bool) {
        if !self.entities_supported() {
            return;
        }
        let s = self.sim.settings.pixel_size_m;
        let record = if legacy { LEGACY_RECORD } else { RECORD };
        for bytes in data.chunks_exact(record).take(LIMIT) {
            let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
            let Some(&fill) = materials.get(u16_at(0) as usize) else { continue };
            let side = i32::from(u16_at(2));
            let wall = i32::from(u16_at(4));
            let next = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
            let edge = usize::from(bytes[6]);
            let density = wall / WALL_PLAY_PX;
            if !(1..=MAX_DENSITY).contains(&density)
                || wall != WALL_PLAY_PX * density
                || side % density != 0
                || !SIDES_PLAY_PX.contains(&(side / density))
                || next >= (side * side) as u32
                || (edge >= NODES && (edge != u8::MAX as usize || next != 0))
            {
                continue;
            }
            let mut fields = bytes[12..LEGACY_RECORD].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
            let ratio = (side / density) as f32 / SIDES_PLAY_PX[0] as f32;
            let mut mesh = Membrane::square([0.; 2], side as f32 / 2., ratio);
            for v in mesh.points.iter_mut().chain(&mut mesh.velocity).flatten() {
                *v = fields.next().unwrap_or_default();
            }
            mesh.damage = fields.next().unwrap_or_default();
            mesh.strain = fields.next().unwrap_or_default();
            let centre = mesh.centre();
            let area = mesh.area();
            let span = side as f32;
            if !mesh.points.iter().all(|p| {
                p.iter().enumerate().all(|(k, v)| v.is_finite() && (v - centre[k]).abs() < span * 2.)
                    && p[0] > -span * 2.
                    && p[0] < self.sensed.w as f32 + span * 2.
                    && p[1] > -span * 2.
                    && p[1] < self.sensed.h as f32 + span * 2.
            }) || !mesh.velocity.iter().flatten().all(|v| v.is_finite() && v.abs() <= 100_000.)
                || !mesh.damage.is_finite()
                || !mesh.strain.is_finite()
                || (edge == u8::MAX as usize && !(0.45 * span * span..1.6 * span * span).contains(&area))
            {
                continue;
            }
            let Some(slot) = self.gelatin.free_slot() else { break };
            let mut cube = Cube::new(mesh, side, wall, fill, slot);
            if !legacy {
                let saved_rows = i32::from(u16_at(LEGACY_RECORD));
                if !(1..=cube.inner()).contains(&saved_rows) {
                    continue;
                }
                // A tear may already have released some of its parcels. Only intact chambers are topped up.
                if edge < NODES {
                    cube.fill_rows = saved_rows;
                }
                let floats = bytes[LEGACY_RECORD + 2..].as_chunks::<4>().0;
                cube.slosh = Slosh::restore(std::array::from_fn(|i| f32::from_le_bytes(floats[i])));
            }
            let Some(mats) = cube.materials(&self.sim.table, &self.live, s) else { continue };
            if edge < NODES {
                cube.tear = Some(edge);
                cube.next = next;
            } else {
                cube.buried = cube.fixed_cover(&self.sim.world, &self.sim.table);
                if cube.buried {
                    cube.mesh.velocity = [[0.; 2]; NODES];
                }
                if !cube.register(&mut self.sim, mats) {
                    continue;
                }
            }
            self.gelatin.cubes.push(cube);
        }
    }
}
