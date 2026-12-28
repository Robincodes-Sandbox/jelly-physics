//! Full live setup snapshots (fixed terrain + rigid bodies + GPU particles/velocities/temperatures/wetness).
//!
//! Binary format `JPS1` (little-endian):
//! - magic `[u8; 4] = *b"JPS1"`, version `u32 = 1`
//! - `w: i32, h: i32, pixel_size_m: f32, play_pixel_m: f32, density: i32`
//! - material table: `count: u16`, then for each entry `len: u16, utf8_bytes` (id = index)
//! - ground RLE: `run_count: u32`, then for each horizontal run `x0: i32, y: i32, len: u16, mat: u16, flags: u8`
//! - rigid bodies: `body_count: u32`, then for each body:
//!   `x_m: f32, y_m: f32, cos: f32, sin: f32, vx_m_s: f32, vy_m_s: f32, spin_rad_s: f32, sleeping: u8, w: i32, h: i32,`
//!   `mat_len: u32` (u16 per cell, little-endian), `seed_len: u32` (u8 per cell)
//! - GPU particles: `np: u32, parts_len: u32, parts_bytes, states_len: u32, states_bytes`

use jp_bodies::{Mask, Pose};

mod workshop;
use jp_materials::MaterialId;
use jp_sim::PixelRect;
use jp_world::{CHUNK_SIZE, Pixel};
use wasm_bindgen::prelude::*;

use crate::{GpuView, strike};

const MAGIC: &[u8; 4] = b"JPS1";
const VERSION: u32 = 1;
const GROWTH_MAGIC: &[u8; 4] = b"GRW1";

struct Reader<'a> {
    buf: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or_else(|| "snapshot truncated".to_string())?;
        if end > self.buf.len() {
            return Err("snapshot truncated".into());
        }
        let s = &self.buf[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn saved_bodies(view: &GpuView) -> impl Iterator<Item = (&jp_bodies::Body, Pose)> {
    view.sim.bodies.iter().filter(|(b, _)| {
        !b.driven()
            && !view.sim.bodies.is_puppet(b.id)
            && b.mask.w > 0
            && b.mask.h > 0
            && !view
                .carried
                .flight
                .nades
                .iter()
                .any(|n| matches!(n.object.as_ref().map(|p| &p.motion), Some(jp_play::object::Motion::Coupled(id)) if *id==b.id))
    })
}

fn encode_snapshot_prefix(view: &GpuView, w: i32, h: i32) -> Vec<u8> {
    let sim = &view.sim;
    let mut out = Vec::with_capacity(4096);
    out.extend_from_slice(MAGIC);
    push_u32(&mut out, VERSION);
    push_i32(&mut out, w);
    push_i32(&mut out, h);
    push_f32(&mut out, sim.settings.pixel_size_m);
    push_f32(&mut out, sim.settings.play_pixel_m);
    let d = jp_scene::scenes::sandbox_density_at(sim.settings.pixel_size_m, sim.settings.play_pixel_m).max(1);
    push_i32(&mut out, d);

    // Material name table (id = index, 0 = empty).
    let mat_count = (sim.table.len() + 1).min(u16::MAX as usize);
    push_u16(&mut out, mat_count as u16);
    for id in 0..mat_count {
        let name = sim.table.get(MaterialId(id as u16)).map_or("", |m| m.name.as_str());
        let nb = name.as_bytes();
        push_u16(&mut out, nb.len().min(u16::MAX as usize) as u16);
        out.extend_from_slice(&nb[..nb.len().min(u16::MAX as usize)]);
    }

    // Fixed terrain horizontal RLE runs across all non-empty chunks.
    let mut rows: Vec<(i32, i32, u16, u8)> = Vec::new();
    for (key, chunk) in sim.world.chunks() {
        let (x0, y0) = (key.x * CHUNK_SIZE, key.y * CHUNK_SIZE);
        for y in y0.max(0)..(y0 + CHUNK_SIZE).min(h) {
            let row_off = ((y - y0) * CHUNK_SIZE) as usize;
            for x in x0.max(0)..(x0 + CHUNK_SIZE).min(w) {
                let k = row_off + (x - x0) as usize;
                let m = chunk.material[k];
                if m != 0 {
                    rows.push((y, x, m, chunk.flags[k]));
                }
            }
        }
    }
    rows.sort_unstable_by_key(|&(y, x, _, _)| (y, x));
    let mut runs: Vec<(i32, i32, u16, u16, u8)> = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let (y, x0, mat, flags) = rows[i];
        let mut len = 1u16;
        i += 1;
        while i < rows.len() && rows[i].0 == y && rows[i].1 == x0 + i32::from(len) && rows[i].2 == mat && rows[i].3 == flags && len < u16::MAX {
            len += 1;
            i += 1;
        }
        runs.push((x0, y, len, mat, flags));
    }
    push_u32(&mut out, runs.len() as u32);
    for (x0, y, len, mat, flags) in runs {
        push_i32(&mut out, x0);
        push_i32(&mut out, y);
        push_u16(&mut out, len);
        push_u16(&mut out, mat);
        out.push(flags);
    }

    // Dynamic / rigid bodies (skipping puppets and driven machines).
    let bodies: Vec<_> = saved_bodies(view).collect();
    push_u32(&mut out, bodies.len() as u32);
    for (b, pose) in bodies {
        push_f32(&mut out, pose.x_m);
        push_f32(&mut out, pose.y_m);
        push_f32(&mut out, pose.cos);
        push_f32(&mut out, pose.sin);
        push_f32(&mut out, pose.vx_m_s);
        push_f32(&mut out, pose.vy_m_s);
        push_f32(&mut out, pose.spin_rad_s);
        out.push(u8::from(pose.sleeping));
        push_i32(&mut out, b.mask.w);
        push_i32(&mut out, b.mask.h);
        push_u32(&mut out, b.mask.material.len() as u32);
        for &m in &b.mask.material {
            push_u16(&mut out, m);
        }
        push_u32(&mut out, b.mask.seed.len() as u32);
        out.extend_from_slice(&b.mask.seed);
    }

    out
}

fn assemble(mut out: Vec<u8>, np: u32, parts: &[u8], states: &[u8], extensions: &[u8]) -> Vec<u8> {
    out.reserve(12 + parts.len() + states.len() + extensions.len());
    push_u32(&mut out, np);
    push_u32(&mut out, parts.len() as u32);
    out.extend_from_slice(parts);
    push_u32(&mut out, states.len() as u32);
    out.extend_from_slice(states);
    out.extend_from_slice(extensions);
    out
}

/// One undo step on its way: the ground, bodies and blobs at the press, and the particles' own copy.
#[wasm_bindgen]
pub struct HeldSetup {
    prefix: Vec<u8>,
    extensions: Vec<u8>,
    aside: jp_gpu::Aside,
    blobs: crate::entities::KeptBlobs,
    failed: bool,
}

#[wasm_bindgen]
impl HeldSetup {
    /// The encoded `JPS1` snapshot once the particles have landed, handed over once.
    pub fn take(&mut self, view: &GpuView) -> Option<Vec<u8>> {
        match view.live.take_aside(&self.aside) {
            jp_gpu::AsideState::Waiting => None,
            jp_gpu::AsideState::Failed => {
                self.failed = true;
                None
            }
            jp_gpu::AsideState::Landed(parts, states, np) => {
                Some(assemble(std::mem::take(&mut self.prefix), np, &parts, &states, &std::mem::take(&mut self.extensions)))
            }
        }
    }

    /// The copy was lost and will never land.
    pub fn failed(&self) -> bool {
        self.failed
    }
}

impl GpuView {
    fn write_extensions(&self, extensions: &mut Vec<u8>) {
        self.gelatin.snapshot(extensions);
        workshop::write(self, extensions);
        let start = extensions.len();
        extensions.extend_from_slice(GROWTH_MAGIC);
        self.growth_snapshot(extensions);
        if extensions.len() == start + GROWTH_MAGIC.len() {
            extensions.truncate(start);
        }
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Requests a bit-exact snapshot of terrain, bodies, particles and heat state at the current tick.
    pub fn request_setup_snapshot(&mut self) -> bool {
        if self.snapshot_prefix.is_some() {
            return true;
        }
        if self.live.readback_in_flight() {
            // Drain an older game or diagnostic copy before claiming a slot for this snapshot.
            self.live.discard_ready_readback();
        }
        if !self.live.request_pore(self.ticks) {
            return false;
        }
        // The latest presentation count can lag placement, especially while matter is held. Even a zero-count
        // request reads the real GPU tally. Save the ground and poses at submission, while they match the copy.
        self.snapshot_prefix = Some(encode_snapshot_prefix(self, self.sensed.w, self.sensed.h));
        let mut extensions = std::mem::take(&mut self.snapshot_extensions);
        extensions.clear();
        self.write_extensions(&mut extensions);
        self.snapshot_extensions = extensions;
        true
    }

    /// Returns the encoded `JPS1` snapshot once the GPU readback has landed.
    pub fn take_setup_snapshot(&mut self) -> Option<Vec<u8>> {
        self.snapshot_prefix.as_ref()?;
        let Some((_tick, parts, states, np)) = self.live.take_snapshot_raw() else {
            if !self.live.readback_in_flight() {
                self.snapshot_prefix = None;
            }
            return None;
        };
        Some(assemble(self.snapshot_prefix.take()?, np, &parts, &states, &self.snapshot_extensions))
    }

    /// Takes the world as it stands for an undo step, blobs included. Unlike `request_setup_snapshot` it is never
    /// refused: the copy has a buffer of its own, so a press can always be undone by itself.
    pub fn hold_setup(&self) -> HeldSetup {
        let mut extensions = Vec::new();
        self.write_extensions(&mut extensions);
        HeldSetup {
            prefix: encode_snapshot_prefix(self, self.sensed.w, self.sensed.h),
            extensions,
            aside: self.live.copy_aside(),
            blobs: self.entities.keep(),
            failed: false,
        }
    }

    /// Puts back the blobs an undo step holds, after its bytes went through `load_setup_snapshot`.
    pub fn return_held_blobs(&mut self, held: &HeldSetup) {
        self.return_blobs(&held.blobs);
        self.bodies.tick(&mut self.sim, &mut self.live, 0.0);
        let _ = self.present();
    }

    /// Releases the snapshot claim when the save dialog closes.
    pub fn cancel_setup_snapshot(&mut self) {
        self.snapshot_prefix = None;
    }

    /// Human-readable JSON summary of the current world state (stored alongside the binary setup snapshot on disk).
    pub fn setup_summary(&self) -> String {
        let (w, h) = (self.sensed.w, self.sensed.h);
        let d = jp_scene::scenes::sandbox_density_at(self.sim.settings.pixel_size_m, self.sim.settings.play_pixel_m).max(1);
        let border = jp_scene::scenes::WALL * d;
        let mut used = vec![false; self.sim.table.len() + 1];
        let mut ground_px = 0u64;
        for (key, chunk) in self.sim.world.chunks() {
            let (x0, y0) = (key.x * CHUNK_SIZE, key.y * CHUNK_SIZE);
            for y in y0.max(0)..(y0 + CHUNK_SIZE).min(h) {
                let row = ((y - y0) * CHUNK_SIZE) as usize;
                for x in x0.max(0)..(x0 + CHUNK_SIZE).min(w) {
                    let m = chunk.material[row + (x - x0) as usize];
                    if m != 0 && x >= border && x < w - border && y >= border && y < h - 1 {
                        ground_px += 1;
                        if let Some(slot) = used.get_mut(m as usize) {
                            *slot = true;
                        }
                    }
                }
            }
        }
        for (b, _) in self.sim.bodies.iter() {
            for &m in &b.mask.material {
                if let Some(slot) = used.get_mut(m as usize) {
                    *slot = true;
                }
            }
        }
        for chunk in self.sensed.copy.as_chunks::<5>().0 {
            let m = chunk[4] as usize;
            if let Some(slot) = used.get_mut(m) {
                *slot = true;
            }
        }
        let mut names: Vec<String> = Vec::new();
        for (id, &on) in used.iter().enumerate() {
            if on
                && id > 0
                && let Some(row) = self.sim.table.get(MaterialId(id as u16))
            {
                names.push(json_escape(&row.name));
            }
        }
        let bodies = saved_bodies(self).count();
        format!(
            r#"{{"w":{w},"h":{h},"density":{d},"pixel_size_m":{:.6},"play_pixel_m":{:.6},"particles":{},"bodies":{bodies},"ground_px":{ground_px},"materials_used":[{}]}}"#,
            self.sim.settings.pixel_size_m,
            self.sim.settings.play_pixel_m,
            self.live.particles(),
            names.join(",")
        )
    }

    /// Restores a `JPS1` binary setup snapshot (terrain, rigid bodies, GPU particles + heat/wetness) into this view.
    pub fn load_setup_snapshot(&mut self, bytes: &[u8]) -> Result<String, JsError> {
        let mut r = Reader::new(bytes);
        let magic = r.take(4).map_err(|e| JsError::new(&e))?;
        if magic != MAGIC {
            return Err(JsError::new("not a jelly physics setup snapshot"));
        }
        let version = r.u32().map_err(|e| JsError::new(&e))?;
        if version != VERSION {
            return Err(JsError::new(&format!("unsupported setup snapshot version {version}")));
        }
        let _saved_w = r.i32().map_err(|e| JsError::new(&e))?;
        let _saved_h = r.i32().map_err(|e| JsError::new(&e))?;
        let _saved_px = r.f32().map_err(|e| JsError::new(&e))?;
        let _saved_play = r.f32().map_err(|e| JsError::new(&e))?;
        let _saved_d = r.i32().map_err(|e| JsError::new(&e))?;

        let mat_count = r.u16().map_err(|e| JsError::new(&e))? as usize;
        let mut mat_remap = vec![0u16; mat_count];
        for slot in &mut mat_remap {
            let len = r.u16().map_err(|e| JsError::new(&e))? as usize;
            let raw = r.take(len).map_err(|e| JsError::new(&e))?;
            if let Ok(name) = std::str::from_utf8(raw)
                && !name.is_empty()
                && let Some(id) = self.sim.table.id(name)
            {
                *slot = id.0;
            }
        }

        let run_count = r.u32().map_err(|e| JsError::new(&e))? as usize;
        let mut runs = Vec::with_capacity(run_count.min(200_000));
        for _ in 0..run_count {
            let x0 = r.i32().map_err(|e| JsError::new(&e))?;
            let y = r.i32().map_err(|e| JsError::new(&e))?;
            let len = r.u16().map_err(|e| JsError::new(&e))?;
            let mat = r.u16().map_err(|e| JsError::new(&e))?;
            let flags = r.u8().map_err(|e| JsError::new(&e))?;
            runs.push((x0, y, len, mat, flags));
        }

        let body_count = r.u32().map_err(|e| JsError::new(&e))? as usize;
        let mut body_records = Vec::with_capacity(body_count.min(256));
        for _ in 0..body_count {
            let pose = Pose {
                x_m: r.f32().map_err(|e| JsError::new(&e))?,
                y_m: r.f32().map_err(|e| JsError::new(&e))?,
                cos: r.f32().map_err(|e| JsError::new(&e))?,
                sin: r.f32().map_err(|e| JsError::new(&e))?,
                vx_m_s: r.f32().map_err(|e| JsError::new(&e))?,
                vy_m_s: r.f32().map_err(|e| JsError::new(&e))?,
                spin_rad_s: r.f32().map_err(|e| JsError::new(&e))?,
                sleeping: r.u8().map_err(|e| JsError::new(&e))? != 0,
            };
            let bw = r.i32().map_err(|e| JsError::new(&e))?;
            let bh = r.i32().map_err(|e| JsError::new(&e))?;
            let mlen = r.u32().map_err(|e| JsError::new(&e))? as usize;
            let expected = bw.max(0).saturating_mul(bh.max(0)) as usize;
            if mlen != expected || expected > 250_000 {
                return Err(JsError::new("invalid rigid body mask in setup snapshot"));
            }
            let mut material = Vec::with_capacity(mlen);
            for _ in 0..mlen {
                let old = r.u16().map_err(|e| JsError::new(&e))? as usize;
                material.push(mat_remap.get(old).copied().unwrap_or(0));
            }
            let slen = r.u32().map_err(|e| JsError::new(&e))? as usize;
            if slen != expected {
                return Err(JsError::new("invalid rigid body seed length in setup snapshot"));
            }
            let seed = r.take(slen).map_err(|e| JsError::new(&e))?.to_vec();
            body_records.push((pose, Mask { w: bw, h: bh, material, seed, units: None }));
        }

        let _np = r.u32().map_err(|e| JsError::new(&e))?;
        let plen = r.u32().map_err(|e| JsError::new(&e))? as usize;
        let parts_bytes = r.take(plen).map_err(|e| JsError::new(&e))?;
        let slen = r.u32().map_err(|e| JsError::new(&e))? as usize;
        let states_bytes = r.take(slen).map_err(|e| JsError::new(&e))?;

        let mut tail = &bytes[r.at..];
        let gelatin_section = tail
            .strip_prefix(crate::gelatin::SNAPSHOT_MAGIC)
            .map(|s| (s, false))
            .or_else(|| tail.strip_prefix(crate::gelatin::LEGACY_SNAPSHOT_MAGIC).map(|s| (s, true)));
        let gelatin = if let Some((extension, legacy)) = gelatin_section {
            let mut section = Reader::new(extension);
            let len = section.u32().map_err(|e| JsError::new(&e))? as usize;
            let data = section.take(len).map_err(|e| JsError::new(&e))?;
            tail = &extension[section.at..];
            Some((data, legacy))
        } else {
            None
        };

        let workshop = workshop::read(&mut tail, &body_records, self).map_err(|e| JsError::new(&e))?;
        let (w, h) = (self.sensed.w, self.sensed.h);

        // 1. Clear existing terrain chunks and restore saved terrain runs.
        let chunk_keys: Vec<_> = self.sim.world.chunks().map(|(k, _)| *k).collect();
        for key in chunk_keys {
            let x0 = (key.x * CHUNK_SIZE).max(0);
            let y0 = (key.y * CHUNK_SIZE).max(0);
            let x1 = ((key.x + 1) * CHUNK_SIZE).min(w);
            let y1 = ((key.y + 1) * CHUNK_SIZE).min(h);
            if x0 < x1 && y0 < y1 {
                self.sim.erase_ground(PixelRect { x0, y0, x1, y1 });
            }
        }

        let mut ground_px = 0u64;
        for (x0, y, len, old_mat, flags) in runs {
            if y < 0 || y >= h {
                continue;
            }
            let new_mat = mat_remap.get(old_mat as usize).copied().unwrap_or(0);
            if new_mat == 0 {
                continue;
            }
            let sx = x0.max(0);
            let ex = (x0 + i32::from(len)).min(w);
            for x in sx..ex {
                let seed = jp_base::rng::random_u64(0, ((y as u64) << 16) ^ (x as u64), 1, 1) as u8;
                self.sim.world.set_pixel(x, y, Pixel { material: MaterialId(new_mat), seed, flags, ..Pixel::default() });
                ground_px += 1;
            }
        }
        if !self.sim.table.id(crate::boundary::NAME).is_some_and(|id| mat_remap.contains(&id.0)) && self.entities_supported() {
            crate::boundary::protect(&mut self.sim, w, h);
        }
        strike::ground(&self.sim, &mut self.live, 0, 0, w, h);

        // 2. Replace dynamic rigid bodies and the optional living structures.
        self.clear_growth();
        self.clear_gelatin();
        self.sim.bodies.remove_in(f32::MIN, f32::MIN, f32::MAX, f32::MAX);
        self.clear_entities();
        self.player = None;
        self.robots.clear();
        self.carried = Default::default();
        self.props.clear();
        let mut restored_bodies = 0u32;
        let mut restored_ids = vec![None; body_records.len()];
        for (i, (pose, mask)) in body_records.into_iter().enumerate() {
            let id = self.sim.bodies.next_id();
            if self.sim.bodies.restore(&self.sim.table, &self.sim.settings, id, mask, pose).is_some() {
                if let Some((body, _)) = self.sim.bodies.get(id) {
                    self.props.restore(id, &body.mask, &self.sim.table);
                }
                restored_ids[i] = Some(id);
                restored_bodies += 1;
            }
        }

        // 3. Reset runtime trackers and load exact GPU particles + heat/wetness states.
        self.snapshot_prefix = None;
        self.explosives.clear_runtime();
        self.vessels.clear_runtime();
        self.sensed.clear_particles();
        self.sensed.cut.clear();
        self.reset_at = self.ticks;

        let (loaded_np, mats_used) = self.live.load_snapshot_raw(parts_bytes, states_bytes, &mat_remap).map_err(|e| JsError::new(&e))?;
        for m in mats_used {
            self.explosives.arm_if_energetic(m);
        }

        if let Some((data, legacy)) = gelatin {
            self.load_gelatin(data, &mat_remap, legacy);
        }
        workshop.restore(self, &restored_ids);
        if let Some(growth) = tail.strip_prefix(GROWTH_MAGIC) {
            self.load_growth(growth);
        }

        // Sync rigid bodies and present immediately so the restored state renders even when paused.
        self.bodies.tick(&mut self.sim, &mut self.live, 0.0);
        let _ = self.present();

        Ok(format!(r#"{{"particles":{loaded_np},"bodies":{restored_bodies},"ground_px":{ground_px}}}"#))
    }
}
