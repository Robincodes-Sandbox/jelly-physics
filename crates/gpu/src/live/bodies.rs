//! Bodies in the live view (ADR 0041): each tick the caller hands over every body's pixels and pose from its rigid
//! step; they are stamped into the terrain and the picture where they moved, and the matter's push on each comes
//! back a tick or two later through a mapped buffer, as the fastest speed does.

use super::Live;
use super::look::{body_word, terrain_at, terrain_word};
use crate::bodies::{BODY_ENTRIES, BodyRow, Entry, FORCE_UNIT, FORCE_WORDS, MAX_BODIES, MAX_ENTRIES};
use jp_materials::BodyDepth;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One body as the caller's rigid step leaves it: its pixels in its own frame, `w` by `h` rows from the bottom with
/// a colour where there is matter, and where that frame is.
#[derive(Clone, Copy, Debug)]
pub struct BodyStamp<'a> {
    pub id: u32,
    /// Revision of the mask or its colours, independent of position.
    pub revision: u32,
    /// A background pin takes all the reaction. Use the ground boundary in the pressure solve.
    pub fixed: bool,
    /// World-space pivot for bodies with a single rotational degree of freedom.
    pub pivot_m: Option<[f32; 2]>,
    /// Use the granular wall coupling when the global setting is off.
    pub grain_grip: bool,
    /// Depth for loose matter only. The silhouette remains whole for contact and editing.
    pub depth: BodyDepth,
    /// Optical slot for gelatin masks. Their RGB bytes carry rim depth, reflection and light.
    pub gelatin_slot: Option<u8>,
    pub w: usize,
    pub h: usize,
    pub colours: &'a [Option<[u8; 3]>],
    /// The frame's origin, the bottom-left corner of pixel (0, 0), metres; its rotation as cosine and sine.
    pub origin_m: [f32; 2],
    pub cos: f32,
    pub sin: f32,
    /// The centre of mass in the world, metres, its velocity, m/s, and the spin, rad/s anticlockwise.
    pub com_m: [f32; 2],
    pub v_m_s: [f32; 2],
    pub spin_rad_s: f32,
    /// Mass, kg, and moment of inertia about the centre of mass, kg m^2, one pixel deep as the matter is.
    pub mass_kg: f32,
    pub inertia_kg_m2: f32,
}

/// What one slot was stamped with last.
#[derive(Clone, Debug, Default)]
struct Stamped {
    id: u32,
    revision: u32,
    fixed: bool,
    filled: bool,
    pivot_m: Option<[f32; 2]>,
    arm: [f32; 2],
    depth: BodyDepth,
    pose: [f32; 4],
    /// Box pixels it holds, look pixels it coloured, and the world pixel rectangle x0, y0, x1, y1 they lie in.
    pixels: Vec<usize>,
    looked: Vec<usize>,
    rect: [i32; 4],
}

/// Copies of the force sums on their way back, one a tick: the browser's land up to three ticks late.
const RING: usize = 4;
/// What a moved body wakes past its frame: pixels, and its travel over this long (two ticks at 60 Hz).
const BODY_WAKE_PX: f32 = 4.0;
const BODY_WAKE_S: f32 = 2.0 / 60.0;

/// One copy of a tick's force sums: the buffer, whether it is mapped and has landed, and the ids by slot, the
/// substeps and the frame of the tick it was made after.
struct Copy {
    buf: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    busy: bool,
    ids: Vec<(u32, [f32; 2])>,
    substeps: u32,
    frame: u64,
}

/// One tick's push on each body, a mean over its substeps: id, force x and y, N, torque about the centre of mass,
/// N m, and faces wet; with the frame of that tick.
pub type BodyForces = (u64, Vec<(u32, [f32; 4])>);

pub(super) struct Stamps {
    slots: Vec<Stamped>,
    locator: Option<u32>,
    /// Loose bodies stay in front of the liquid beside them (terrain tag 252).
    front: bool,
    /// Over the look, rows from the bottom: a body's colour where one stands.
    colours: Vec<u32>,
    ring: Vec<Copy>,
    /// Each slot's entries in the pressure solve (couple.wgsl), first and count, and the entries in all.
    spans: Vec<(u32, u32)>,
    entries: u32,
    /// `find_entries`' working room, kept from tick to tick.
    taken: Vec<(u32, usize)>,
    faces: Vec<(u32, [f32; 2], [f32; 2])>,
    /// The ids by slot, the latest tick whose push `body_forces` has handed over, and the last tick before the slots
    /// last changed: the GPU's own record of pushes the CPU has not yet applied counts only after both.
    ids: Vec<u32>,
    applied: u64,
    floor: u64,
}

impl Stamps {
    pub(super) fn new() -> Stamps {
        Stamps { slots: Vec::new(), locator: None, front: false, colours: Vec::new(), ring: Vec::new(), spans: Vec::new(), entries: 0, taken: Vec::new(), faces: Vec::new(), ids: Vec::new(), applied: 0, floor: 0 }
    }

    pub(super) fn ground_changed(&mut self, [x0, y0, x1, y1]: [i32; 4]) {
        for stamp in &mut self.slots {
            let [left, bottom, right, top] = stamp.rect;
            if left < x1 && right > x0 && bottom < y1 && top > y0 {
                stamp.pose = [f32::NAN; 4];
            }
        }
    }

    pub(super) fn colour_at(&self, pixel: usize) -> u32 {
        self.colours.get(pixel).copied().unwrap_or_default()
    }

    /// Forgets what was stamped, so the next `set_bodies` draws every body again: for a picture rebuilt from its
    /// terrain alone.
    pub(super) fn forget(&mut self) {
        for s in &mut self.slots {
            s.pose = [f32::NAN; 4];
        }
    }
}

impl Live {
    /// Mark just the controlled silhouette for a locator under opaque liquid (terrain tag 253).
    pub fn locate_under_liquid(&mut self, id: Option<u32>) {
        if self.stamps.locator != id {
            self.stamps.locator = id;
            self.stamps.forget();
        }
    }

    /// Keep the picture's liquid off loose bodies. The cover of ADR 0138 works a row at a time and was made for
    /// slim figures: over a wide drawn shape its rows disagree and leave bands (pixel-game-4#514).
    pub fn bodies_in_front(&mut self, on: bool) {
        if self.stamps.front != on {
            self.stamps.front = on;
            self.stamps.forget();
        }
    }

    /// A newly drawn support can replace loose matter in a single tick.
    /// Route that footprint once, before the ordinary moving-body sweep.
    pub fn displace_stamp(&mut self, id: u32) {
        if (self.rb.bound > 0 || !self.placed.is_empty())
            && let Some(slot) = self.stamps.slots.iter().find(|slot| slot.id == id)
        {
            self.covered.extend_from_slice(&slot.pixels);
        }
    }

    /// The bodies from now on, in slots in the order given, at most `MAX_BODIES`; none stops the bodies' kernels.
    /// Only a body that moved, or changed slot, is stamped again, and the cells beside the bodies found again.
    pub fn set_bodies(&mut self, bodies: &[BodyStamp]) {
        let bodies = &bodies[..bodies.len().min(MAX_BODIES)];
        self.matter.has_bodies = !bodies.is_empty();
        let grip_all = self.matter.grip_all_bodies;
        self.matter.has_gripping_bodies = self.matter.has_bodies && (grip_all || bodies.iter().any(|b| b.grain_grip));
        let ids: Vec<u32> = bodies.iter().map(|b| b.id).collect();
        if ids != self.stamps.ids {
            (self.stamps.ids, self.stamps.floor) = (ids, self.frame);
        }
        let st = &self.stamps;
        let moved: Vec<bool> = (0..bodies.len().max(st.slots.len()))
            .map(|k| match (bodies.get(k), st.slots.get(k)) {
                (Some(b), Some(s)) => {
                    s.id != b.id
                        || s.fixed != b.fixed
                        || s.pivot_m != b.pivot_m
                        || s.depth != b.depth
                        || s.revision != b.revision
                        || s.pose != [b.origin_m[0], b.origin_m[1], b.cos, b.sin]
                }
                _ => true,
            })
            .collect();
        if moved.contains(&true) {
            // Matter asleep against a body that moved wakes: the body's frame grown by its travel over two ticks at
            // its speed, the faces' cap at most, and a few pixels.
            let s = self.matter.p.s;
            for (b, _) in bodies.iter().zip(&moved).filter(|(_, m)| **m) {
                let [x0, y0, x1, y1] = bounds(b, s).map(|v| v as f32 * s);
                let speed = b.v_m_s[0].hypot(b.v_m_s[1]);
                let g = BODY_WAKE_PX * s + if speed.is_finite() { speed.min(MAX_FACE_SPEED_M_S) * BODY_WAKE_S } else { 0.0 };
                self.matter.sleep.wake([x0 - g, y0 - g, x1 + g, y1 + g]);
            }
            self.stamp(bodies, &moved);
            self.find_entries(bodies);
        }
        let m = &self.matter;
        let kappa = m.rho_ref * m.p.h * m.p.h * m.p.s;
        let rows: Vec<BodyRow> = bodies
            .iter()
            .zip(&self.stamps.spans)
            .zip(&self.stamps.slots)
            .zip(&moved)
            .map(|(((b, &(first, count)), slot), &changed)| {
                let rim = b.w.max(b.h) as f32 * m.p.s;
                // ADR 0148. A stationary raster has zero normal velocity.
                let chamber = b.gelatin_slot.is_some();
                let (cv, cw) = if chamber && !changed {
                    ([0.; 2], 0.)
                } else {
                    bounded(if b.pivot_m.is_some() { [0.0; 2] } else { b.v_m_s }, b.spin_rad_s, rim)
                };
                let inv = |x: f32| if x.is_finite() && x > 0.0 { 1.0 / x } else { 0.0 };
                // The four load receivers belong to one mesh. Return their
                // pressure to that mesh without advancing four extra bodies.
                let (im, ii) = if chamber {
                    (0., 0.)
                } else if b.pivot_m.is_some() {
                    let [x, y] = slot.arm;
                    (0.0, inv(b.inertia_kg_m2 + b.mass_kg * (x * x + y * y)))
                } else {
                    (inv(b.mass_kg), inv(b.inertia_kg_m2))
                };
                BodyRow {
                    com: b.pivot_m.unwrap_or(b.com_m),
                    v: cv,
                    spin: cw,
                    cw,
                    cv,
                    wm: kappa * im,
                    wi: kappa * ii,
                    im,
                    ii,
                    rim,
                    first,
                    count,
                    pad: 0,
                    grip: [u32::from(grip_all || b.grain_grip), u32::from(b.gelatin_slot.is_some()), u32::from(slot.filled), u32::from(b.pivot_m.is_some())],
                }
            })
            .collect();
        self.rim_speed = rows.iter().map(|r| r.v[0].hypot(r.v[1]) + r.spin.abs() * r.rim).fold(0.0, f32::max);
        if !rows.is_empty() {
            m.gpu.queue.write_buffer(&m.bodies.table, 0, bytemuck::cast_slice(&rows));
        }
    }

    /// Stamps the bodies that `moved` into the terrain and the picture, after taking every moved slot's old pixels
    /// out.
    fn stamp(&mut self, bodies: &[BodyStamp], moved: &[bool]) {
        let m = &mut self.matter;
        let st = &mut self.stamps;
        let lk = &self.look;
        st.colours.resize(lk.w * lk.h, 0);
        let g = &mut m.ground;
        let mut dirty: Vec<[i32; 4]> = Vec::new();
        // Overlapping masks share storage. Repaint the stationary neighbours too, in slot order,
        // otherwise moving an arc away can erase the mask beneath it.
        let mut repaint = moved.to_vec();
        if repaint.contains(&false) {
            let mut regions: Vec<_> = st.slots.iter().zip(moved).filter(|(_, m)| **m).map(|(s, _)| s.rect).collect();
            regions.extend(bodies.iter().zip(moved).filter(|(_, m)| **m).map(|(b, _)| bounds(b, m.p.s)));
            while let Some([x0, y0, x1, y1]) = regions.pop() {
                for (slot, draw) in st.slots.iter().zip(&mut repaint) {
                    let [l, b, r, t] = slot.rect;
                    if !*draw && x0 < r && y0 < t && x1 > l && y1 > b {
                        *draw = true;
                        regions.push(slot.rect);
                    }
                }
            }
        }
        // Every moved slot's old pixels first, so a body that moved into another's old place keeps its new ones.
        for (k, s) in st.slots.iter_mut().enumerate() {
            if !repaint[k] {
                continue;
            }
            for &i in &s.pixels {
                g.body[i] = 0;
                g.kg[i] = 0.0;
            }
            for &c in &s.looked {
                st.colours[c] = 0;
            }
            dirty.push(s.rect);
            s.pixels.clear();
            s.looked.clear();
        }
        st.slots.resize(bodies.len(), Stamped::default());
        let s_m = m.p.s;
        let (ox, oy) = m.origin_px;
        let (pw, ph) = (g.w as i32, g.rows() as i32);
        for (k, b) in bodies.iter().enumerate() {
            if !repaint[k] {
                continue;
            }
            let slot = &mut st.slots[k];
            slot.fixed = b.fixed;
            slot.pivot_m = b.pivot_m;
            slot.arm = b.pivot_m.map_or([0.0; 2], |p| [b.com_m[0] - p[0], b.com_m[1] - p[1]]);
            slot.depth = b.depth;
            (slot.id, slot.revision, slot.pose) = (b.id, b.revision, [b.origin_m[0], b.origin_m[1], b.cos, b.sin]);
            // Cut to the box and the look: a body thrown far away would otherwise walk billions of pixels here.
            let r = bounds(b, s_m);
            let (lo_x, lo_y) = (ox.min(lk.x0), oy.min(lk.y0));
            let (hi_x, hi_y) = ((ox + pw).max(lk.x0 + lk.w as i32), (oy + ph).max(lk.y0 + lk.h as i32));
            let rect = [r[0].clamp(lo_x, hi_x), r[1].clamp(lo_y, hi_y), r[2].clamp(lo_x, hi_x), r[3].clamp(lo_y, hi_y)];
            slot.rect = rect;
            dirty.push(rect);
            let depth = if m.flat.on && self.ctl.nflat <= 1 && !b.fixed { b.depth } else { BodyDepth::Full };
            let pitch = m.flat.pitch_px;
            // Each pixel's share of the mass, so the columns carry the body's mass exactly (ADR 0119).
            let pixels = b.colours.iter().filter(|c| c.is_some()).count();
            slot.filled = b.w.min(b.h) >= 4 && pixels == b.w * b.h && depth == BodyDepth::Full;
            let per_px = if pixels > 0 && b.mass_kg.is_finite() { b.mass_kg / pixels as f32 } else { 0.0 };
            for y in rect[1]..rect[3] {
                let dy = (y as f32 + 0.5) * s_m - b.origin_m[1];
                for x in row_span(b, s_m, dy, rect[0], rect[2]) {
                    let dx = (x as f32 + 0.5) * s_m - b.origin_m[0];
                    let (u, v) = ((dx * b.cos + dy * b.sin) / s_m, (-dx * b.sin + dy * b.cos) / s_m);
                    if u < 0.0 || v < 0.0 || u >= b.w as f32 || v >= b.h as f32 {
                        continue;
                    }
                    let Some(colour) = b.colours.get(v as usize * b.w + u as usize).copied().flatten() else { continue };
                    let (bx, by) = (x - ox, y - oy);
                    if bx >= 0 && by >= 0 && bx < pw && by < ph && g.px[(by * pw + bx) as usize] == 0 {
                        let i = (by * pw + bx) as usize;
                        // Load the entire footprint, including the space shared with loose matter.
                        // Never clear another body's stop to open a passage through this one.
                        let solid = depth == BodyDepth::Full || depth.blocks(bx / pitch, by / pitch);
                        if solid || g.body[i] == 0 {
                            if solid {
                                g.body[i] = if b.fixed { 1 } else { k as u32 + 2 };
                            }
                            g.kg[i] = if b.fixed { 0.0 } else { per_px };
                            slot.pixels.push(i);
                        }
                    }
                    if let Some(c) = look_index(lk, x, y) {
                        let pixel = body_word(colour, b.gelatin_slot);
                        st.colours[c] = if st.locator == Some(b.id) {
                            (pixel & 0xffffff) | 0xfd00_0000
                        } else if st.front && b.gelatin_slot.is_none() && b.pivot_m.is_none() && !b.fixed {
                            (pixel & 0xffffff) | 0xfc00_0000
                        } else {
                            pixel
                        };
                        slot.looked.push(c);
                    }
                }
            }
        }
        st.slots.truncate(bodies.len());
        self.ctl.runner_x = st.slots.iter().find(|b| Some(b.id) == st.locator).map_or(0, |slot| {
            let [l, _, r, _] = slot.rect;
            ((l + (r - l) / 2 - lk.x0).clamp(0, lk.w as i32 - 1) + 1) as u32
        });
        let base = terrain_at(lk);
        // Merge overlapping old and new rows before crossing the WebGPU boundary. Bound the staging
        // allocation even when the view and the matter box differ greatly in size or origin.
        dirty.retain(|r| r[1] < r[3] && r[0] < r[2]);
        dirty.sort_unstable_by_key(|r| r[1]);
        let mut bands: Vec<[i32; 2]> = Vec::new();
        for [_, y0, _, y1] in dirty {
            if let Some(last) = bands.last_mut().filter(|last| y0 <= last[1]) {
                last[1] = last[1].max(y1);
            } else {
                bands.push([y0, y1]);
            }
        }
        for [bottom, top] in bands {
            g.upload(&m.gpu.queue, (bottom - oy).max(0) as usize, (top - oy).max(0) as usize, 0, g.w);
            let lo = (bottom - lk.y0).max(0) as usize;
            let hi = ((top - lk.y0).max(0) as usize).min(lk.h);
            for y in (lo..hi).step_by(64) {
                let start = y * lk.w;
                let words: Vec<u32> = (start..(y + 64).min(hi) * lk.w).map(|i| lk.terrain[i].map_or(st.colours[i], |c| terrain_word(Some(c)))).collect();
                m.gpu.queue.write_buffer(&self.colours, 4 * (base + start) as u64, bytemuck::cast_slice(&words));
            }
        }
    }

    /// Each body's entries in the pressure solve (couple.wgsl): every open cell beside one of its cells, with j
    /// summed over the faces between them. In slot order and by cell, so the GPU's sums run in a fixed order; the
    /// second owner of a cell also gathers its third and fourth neighbours in the shared pass.
    fn find_entries(&mut self, bodies: &[BodyStamp]) {
        let m = &mut self.matter;
        let (g, (nx, ny), h) = (&m.ground, m.cells, m.p.h);
        let (nx, ny) = (nx as usize, ny as usize);
        let centre = |i: usize, j: usize| [m.p.ox + (i as f32 + 0.5) * h, m.p.oy + (j as f32 + 0.5) * h];
        let mut entries: Vec<Entry> = Vec::new();
        let st = &mut self.stamps;
        // Per cell, how many bodies have it so far and the entry of the second; and one body's faces as found.
        let mut taken = std::mem::take(&mut st.taken);
        taken.clear();
        taken.resize(nx * ny, (0, 0));
        let mut faces = std::mem::take(&mut st.faces);
        st.spans.clear();
        for (k, (b, slot)) in bodies.iter().zip(&st.slots).enumerate() {
            let word = k as u32 + 2;
            let axis = b.pivot_m.unwrap_or(b.com_m);
            // A cell belongs to this slot only if one of its pixels does. Visit the clipped box in
            // the same x-major order as the old sorted set, without allocating a tree per pixel mask.
            let (ox, oy) = m.origin_px;
            let [x0, y0, x1, y1] = slot.rect;
            let xs = (x0 - ox).max(0) as usize / 2..((x1 - ox).max(0) as usize).div_ceil(2).min(nx);
            let ys = (y0 - oy).max(0) as usize / 2..((y1 - oy).max(0) as usize).div_ceil(2).min(ny);
            let cells = xs.flat_map(|i| ys.clone().map(move |j| (i, j)));
            faces.clear();
            for (i, j) in cells.filter(|&(i, j)| g.touches(i, j, word) && g.cell_at(i, j) == word) {
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (oi, oj) = (i as i32 + dx, j as i32 + dy);
                    if oi < 0 || oj < 0 || oi as usize >= nx || oj as usize >= ny || g.cell_at(oi as usize, oj as usize) != 0 {
                        continue;
                    }
                    // n from the open cell into the body; r from the active axis to the face between.
                    let (n, c) = ([-dx as f32, -dy as f32], centre(i, j));
                    let r = [c[0] + 0.5 * h * dx as f32 - axis[0], c[1] + 0.5 * h * dy as f32 - axis[1]];
                    faces.push((oj as u32 * nx as u32 + oi as u32, n, r));
                }
            }
            // By cell; a stable sort keeps the order a cell's faces were found in, and so their sum to the last bit.
            faces.sort_by_key(|f| f.0);
            let first = entries.len();
            for same in faces.chunk_by(|a, b| a.0 == b.0).take(BODY_ENTRIES) {
                let cell = same[0].0;
                let j = same.iter().fold([0.0f32; 3], |e, (_, n, r)| [e[0] + n[0], e[1] + n[1], e[2] + r[0] * n[1] - r[1] * n[0]]);
                if entries.len() >= MAX_ENTRIES {
                    break;
                }
                let (turn, shared) = &mut taken[cell as usize];
                match *turn {
                    1 => *shared = entries.len(),
                    2 | 3 => entries[*shared].extra[*turn as usize - 2] = entries.len() as u32,
                    _ => {}
                }
                entries.push(Entry { cell, turn: *turn, j, slot: k as u32, extra: [0; 2] });
                *turn += 1;
            }
            st.spans.push((first as u32, (entries.len() - first) as u32));
        }
        (st.taken, st.faces) = (taken, faces);
        st.entries = entries.len() as u32;
        m.shared_cells = entries.iter().any(|e| e.turn == 1);
        let q = &m.gpu.queue;
        if !entries.is_empty() {
            q.write_buffer(&m.bodies.entries, 0, bytemuck::cast_slice(&entries));
        }
        let shared = if m.shared_cells { st.entries.div_ceil(256) } else { 0 };
        q.write_buffer(&m.gpu.indirect[m.bodies.couple_args], 0, bytemuck::cast_slice(&[bodies.len() as u32, 1, 1, 0]));
        q.write_buffer(&m.gpu.indirect[m.bodies.shared_args], 0, bytemuck::cast_slice(&[shared, 1, 1, 0]));
    }

    /// Before a tick's substeps, with bodies: the frame, the pushes the CPU has applied, the bodies and entries.
    pub(super) fn body_state(&self, n: u32) {
        let st = &self.stamps;
        let words = [self.frame as u32, st.applied.max(st.floor) as u32, st.slots.len() as u32, st.entries, n, st.floor as u32];
        self.matter.gpu.queue.write_buffer(&self.matter.bodies.state, 0, bytemuck::cast_slice(&words));
    }

    /// The matter's push on each body for every tick whose copy has landed since the last call, oldest first; each
    /// tick is given once. Natively after `wait`, the tick just run; in the browser up to three ticks late, and a
    /// tick whose copy found the ring full is lost.
    pub fn body_forces(&mut self) -> Vec<BodyForces> {
        let _ = self.matter.gpu.device.poll(wgpu::PollType::Poll);
        let mut out = Vec::new();
        for c in &mut self.stamps.ring {
            if !c.busy || !c.ready.swap(false, Ordering::Acquire) {
                continue;
            }
            if let Ok(range) = c.buf.slice(..).get_mapped_range() {
                let words: &[i32] = bytemuck::cast_slice(&range);
                let (k, wet) = (1.0 / (FORCE_UNIT * c.substeps.max(1) as f32), 1.0 / c.substeps.max(1) as f32);
                let forces = c.ids.iter().enumerate().map(|(i, &(id, [rx, ry]))| {
                    let w = &words[FORCE_WORDS * i..FORCE_WORDS * (i + 1)];
                    // Return torque about the centre at submission time, even if the joint moved.
                    let (fx, fy) = (w[0] as f32 * k, w[1] as f32 * k);
                    (id, [fx, fy, w[2] as f32 * k - (rx * fy - ry * fx), w[3] as f32 * wet])
                });
                out.push((c.frame, forces.collect()));
                self.stamps.applied = self.stamps.applied.max(c.frame);
            }
            c.buf.unmap();
            c.busy = false;
        }
        out.sort_by_key(|f| f.0);
        out
    }

    /// Ticks run since the view was made; the coming tick is this plus one.
    pub fn frames(&self) -> u64 {
        self.frame
    }

    /// After a tick of `substeps`: copies the force sums back into a free buffer of the ring.
    pub(super) fn copy_forces(&mut self, substeps: u32) {
        let st = &mut self.stamps;
        let g = &self.matter.gpu;
        if st.slots.is_empty() || substeps == 0 {
            return;
        }
        if st.ring.len() < RING && st.ring.iter().all(|c| c.busy) {
            let buf = g.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("body forces readback"),
                size: (4 * FORCE_WORDS * MAX_BODIES) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            st.ring.push(Copy { buf, ready: Arc::new(AtomicBool::new(false)), busy: false, ids: Vec::new(), substeps: 0, frame: 0 });
        }
        let Some(c) = st.ring.iter_mut().find(|c| !c.busy) else { return };
        let bytes = (4 * FORCE_WORDS * st.slots.len()) as u64;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("body forces") });
        enc.copy_buffer_to_buffer(&self.matter.bodies.forces, 0, &c.buf, 0, bytes);
        g.queue.submit([enc.finish()]);
        let ready = c.ready.clone();
        c.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| ready.store(r.is_ok(), Ordering::Release));
        (c.ids, c.substeps, c.frame, c.busy) = (st.slots.iter().map(|s| (s.id, s.arm)).collect(), substeps, self.frame, true);
    }
}

/// Fastest a body's faces are handed to the GPU, m/s: a fall of 45 m, ten times the tallest box run. Past it the
/// rigid step has blown up, and faces that fast would fling the liquid (docs/learnings/gpu-hangs.md).
pub const MAX_FACE_SPEED_M_S: f32 = 30.0;

/// A body's velocity and spin as its faces may carry them: finite, and no point of a body `size_m` across faster
/// than `MAX_FACE_SPEED_M_S`.
fn bounded(v: [f32; 2], spin: f32, size_m: f32) -> ([f32; 2], f32) {
    let v = if v.iter().all(|x| x.is_finite()) { v } else { [0.0; 2] };
    let spin = if spin.is_finite() { spin } else { 0.0 };
    let speed = v[0].hypot(v[1]) + size_m * spin.abs();
    let k = if speed > MAX_FACE_SPEED_M_S { MAX_FACE_SPEED_M_S / speed } else { 1.0 };
    ([v[0] * k, v[1] * k], spin * k)
}

/// The world pixels a body's rotated frame can cover: x0, y0, x1, y1, ends exclusive.
fn bounds(b: &BodyStamp, s: f32) -> [i32; 4] {
    let (w, h) = (b.w as f32 * s, b.h as f32 * s);
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(u, v)| (b.origin_m[0] + u * b.cos - v * b.sin, b.origin_m[1] + u * b.sin + v * b.cos));
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in corners {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    [(x0 / s).floor() as i32, (y0 / s).floor() as i32, (x1 / s).ceil() as i32 + 1, (y1 / s).ceil() as i32 + 1]
}

/// The pixels x of the row `dy` above the body's origin that can lie in its frame, within `x0..x1`, with a pixel to
/// spare either end: a turned body fills little of the box around it. The caller still tests each pixel.
fn row_span(b: &BodyStamp, s: f32, dy: f32, x0: i32, x1: i32) -> std::ops::Range<i32> {
    let (mut lo, mut hi) = (f32::NEG_INFINITY, f32::INFINITY);
    // 0 <= dx * a + c <= size on each axis of the frame.
    for (a, c, size) in [(b.cos, dy * b.sin, b.w as f32 * s), (-b.sin, dy * b.cos, b.h as f32 * s)] {
        if a.abs() > 1e-3 {
            let (p, q) = (-c / a, (size - c) / a);
            (lo, hi) = (lo.max(p.min(q)), hi.min(p.max(q)));
        }
    }
    let at = |dx: f32| (b.origin_m[0] + dx) / s;
    let (from, to) = (at(lo).floor() - 2.0, at(hi).ceil() + 2.0);
    // A cast from f32 saturates, and one that is not a number gives the whole row.
    if from.is_nan() || to.is_nan() { x0..x1 } else { x0.max(from as i32)..x1.min(to as i32) }
}

fn look_index(lk: &super::Look, x: i32, y: i32) -> Option<usize> {
    let (lx, ly) = (x - lk.x0, y - lk.y0);
    (lx >= 0 && ly >= 0 && (lx as usize) < lk.w && (ly as usize) < lk.h).then(|| ly as usize * lk.w + lx as usize)
}
