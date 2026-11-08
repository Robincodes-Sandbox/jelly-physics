//! Characters 2 (pixel-game-4#300, docs/plans/figure2.md, ADR 0117): the figure and the world, both ways. Glue
//! around crates/webgpu/src/character.rs's tick.
//!
//! - The matter's push on the puppet, measured by the GPU's pressure solve as for any body, is held on the box as a
//!   force over the next tick: water drags and floats it, sand it wades into holds it back.
//! - What the ground gives the box (its weight's normal, the legs' drive, a landing's stop, a jump's push-off) is
//!   taken back by the grains under the feet, the loose share of it, as the tanks' shoes do (`jp_bodies::Reaction`
//!   into `jp_scene::bodies::react`): along the ground a layer `LAYER_PX` deep under the box takes −J / its mass, and
//!   down the bed's stress bulb under the feet does. Rock takes the rest.
//! - A dynamic body that comes into the box meets it in a plastic contact along the line between them, the impulse
//!   that stops their approach given both ways through `impulse_at`: the figure takes its share as a knock, the body
//!   the opposite. A gun fired from the hand gives the figure its momentum back along the aim, the same way.
//! - Figures are saved and loaded as a cast (`characters_save`, `characters_load`), each by `Figure::save`.

use crate::GpuView;
use crate::character::{Drawn, Footing, Slot, covers, puppet_mask};
use crate::strike::World;
use jp_base::bytes::{Reader, Writer};
use jp_bodies::{LAYER_PX, Reaction};
use jp_character::Character;
use jp_character::figure::Figure;
use jp_character::held::{Bed, Beds, Held, split};
use jp_play::{Kind, Matter, cell};
use wasm_bindgen::prelude::*;

/// What a figure's last tick did with the world, for the page and the checks.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Record {
    /// The knock its puppet was handed (rounds, blasts, bodies, its own gun), N s.
    pub knock_ns: [f32; 2],
    /// The matter's push measured on the puppet, N s, the share of it held on the box, the share the ground bore and
    /// what went back to the matter round it.
    pub push_ns: [f32; 2],
    pub held_ns: [f32; 2],
    pub borne_ns: [f32; 2],
    pub spare_ns: [f32; 2],
    /// What the grains under the feet were given, N s, the loose share of the support and the layer's mass, kg.
    pub reaction_ns: [f32; 2],
    pub loose: f32,
    pub layer_kg: f32,
    /// The bodies' push on the figure this tick (their opposite went to them), N s.
    pub bodies_ns: [f32; 2],
    /// The last shot's recoil handed the puppet, N s.
    pub recoil_ns: [f32; 2],
    /// The last knock that was not nothing, N s, the change in the box's speed over its tick, m/s, and how many ticks
    /// have had one: knockback against the impulse, read however often the page looks.
    pub hit_ns: [f32; 2],
    pub hit_dv_m_s: [f32; 2],
    pub hits: u32,
    /// What else that tick gave the box, N s: the ground's contact and the matter's push held, so that the box's mass
    /// times its change of speed is the knock plus this plus its weight over the tick.
    pub hit_rest_ns: [f32; 2],
    /// The matter's push held and not yet given, N s (jp-character held.rs `settle`).
    pub pending_ns: [f32; 2],
    /// The last few poses' footings, by the tick each ran in, to split the push measured on it.
    pub beds: Beds,
    /// What went back to the bed of the matter's push the ground bore, N s: each push's by the share of the pose it was
    /// measured on (`bed_reaction`), so a take-off's lands with the figure in the air.
    pub bed_ns: [f32; 2],
}

impl Record {
    /// A tick's knock `knock` and the matter's push `push`, and what of it was held, borne and spare.
    pub(crate) fn held(&mut self, knock: [f32; 2], push: [f32; 2], h: Held, dt: f32) {
        (self.knock_ns, self.push_ns) = (knock, push);
        (self.held_ns, self.borne_ns, self.spare_ns) = ([h.force_n[0] * dt, h.force_n[1] * dt], h.borne_ns, h.spare_ns);
    }

    /// A tick that took knock `j` from speed `v0` to `v1` with the ground's contact `contact`, N s (the matter's push
    /// held is this tick's, from [`Record::held`]).
    pub(crate) fn knocked(&mut self, j: [f32; 2], v0: [f32; 2], v1: [f32; 2], contact: [f32; 2]) {
        if j == [0.0, 0.0] {
            return;
        }
        (self.hit_ns, self.hit_dv_m_s) = (j, [v1[0] - v0[0], v1[1] - v0[1]]);
        self.hit_rest_ns = [contact[0] + self.held_ns[0], contact[1] + self.held_ns[1]];
        self.hits = self.hits.saturating_add(1);
    }
}

/// The matter's push `push_ns` over one tick on figure `f` posed on `bed`, under gravity `g`, m/s². On the bed the
/// push's vertical share is support (the puppet's feet meeting the grains they stand on, as the pressure solve sees
/// them) that the box has from the ground already: the ground bears it, and it goes back under the feet
/// (`bed_reaction`). Off it the matter can float the figure but not throw it: what is held upward is at most its weight
/// over the tick, which a figure as dense as water is given when under it; the rest is spare. Sideways the loose share
/// of the bed bears the push too, its friction, which the walk has already: grains in front of a foot are what the foot
/// is kicking, not a drag on the box. The rest sideways and all of it down is held (water drags, sand falling on it
/// presses), bounded at what would change the figure's speed by its knock bound in a tick, the bound its hits keep.
/// `bed` is the pose the push was measured on, not the figure now (`held::Bed`).
pub(crate) fn matter_force(f: &Figure, bed: Bed, push_ns: [f32; 2], g: f32, dt: f32) -> Held {
    let mass = f.mass_kg();
    let loose = if bed.on { bed.loose } else { 0.0 };
    split(push_ns, bed.on, loose, f.character().figure.knock_max_m_s * mass, mass * g * dt, dt)
}

/// How far under a stamped cell the pressure solve reaches matter, px: a grain's mass goes to the grid nodes within
/// one and a half cells of it (the quadratic B-spline of p2g.wgsl), so grains in the two cells under a sole share a
/// face with it in the solve, and its wall, which the solve holds to the puppet's velocity both ways, pulls them up
/// after a leaving sole and the sole down after them, across a gap no grain touches (docs/plans/figure2.md).
const BED_REACH_PX: i32 = 2;

/// Figure `f`'s footing as posed for tick `frame`, drawn as `drawn` (`puppet_mask`): the box's columns and bottom row,
/// on the bed while the controller is on the ground or solid matter is within `BED_REACH_PX` under the lowest stamped
/// cell of any column, and the grains' share of what is under the box (`loose_share`), or with nothing there, of what
/// is in that reach.
pub(crate) fn bed_of(f: &Figure, drawn: Option<&Drawn>, m: &impl Matter, s: f32, frame: u64) -> Bed {
    let b = f.controller().bbox();
    let (mut solid, mut loose) = under(m, b.x, b.w, b.y - 1);
    let mut near = solid > 0;
    if let Some((mask, _, origin)) = drawn.filter(|_| !near) {
        let (ox, oy) = ((origin[0] / s).round() as i32, (origin[1] / s).round() as i32);
        for x in 0..mask.w {
            let Some(y) = (0..mask.h).find(|&y| mask.material.get((y * mask.w + x) as usize).is_some_and(|&k| k != 0)) else { continue };
            for d in 1..=BED_REACH_PX {
                let (a, l) = under(m, ox + x, 1, oy + y - d);
                (solid, loose) = (solid + a, loose + l);
            }
        }
        near = solid > 0;
    }
    let share = if loose == 0 { 0.0 } else { loose as f32 / solid as f32 };
    Bed { frame, x: b.x, w: b.w, sole: b.y, on: f.controller().grounded() || near, loose: share }
}

/// The solid cells and the grains among them on row `y`, columns `x` to `x + w`.
fn under(m: &impl Matter, x: i32, w: i32, y: i32) -> (u32, u32) {
    let (mut solid, mut loose) = (0u32, 0u32);
    for x in x..x + w {
        let k = cell(m, x, y).kind;
        solid += u32::from(k.solid());
        loose += u32::from(k == Kind::Grains);
    }
    (solid, loose)
}

/// The share of the solid cells under the box's feet that are grains; 0 on none.
pub(crate) fn loose_share(f: &Figure, m: &impl Matter) -> f32 {
    let b = f.controller().bbox();
    let (solid, loose) = under(m, b.x, b.w, b.y - 1);
    if loose == 0 { 0.0 } else { loose as f32 / solid as f32 }
}

/// The grains and liquid in world px `x0..x1` by `y0..y1`, kg.
fn matter_kg(m: &impl Matter, s: f32, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) -> f32 {
    let mut kg = 0.0f32;
    for y in y0..y1 {
        for x in x0..x1 {
            let c = cell(m, x, y);
            if matches!(c.kind, Kind::Grains | Kind::Liquid) {
                kg += m.props(c.material).map_or(0.0, |p| p.density_kg_m3) * s * s * s;
            }
        }
    }
    kg
}

/// The push the figure did not take, `spare_ns`, back to the grains and liquid round its box, `LAYER_PX` out: none
/// where there is nothing there to take it (the walls and rock do).
pub(crate) fn round_reaction(f: &Figure, m: &impl Matter, s: f32, spare_ns: [f32; 2]) -> Option<Reaction> {
    if spare_ns == [0.0, 0.0] {
        return None;
    }
    let b = f.controller().bbox();
    let d = LAYER_PX as i32;
    let (xs, ys) = ((b.x - d, b.x + b.w + d), (b.y - d, b.y + b.h + d));
    let kg = matter_kg(m, s, xs, ys);
    if kg.is_nan() || kg <= 0.0 {
        return None;
    }
    let rect_m = [xs.0 as f32 * s, ys.0 as f32 * s, xs.1 as f32 * s, ys.1 as f32 * s];
    Some(Reaction { rect_m, dv_m_s: [-spare_ns[0] / kg, -spare_ns[1] / kg] })
}

/// How far down a footing's load reaches, in footing widths: under a strip footing the stress spreads at about 45
/// degrees and is down to a tenth of the footing's about two widths below it (Boussinesq's stress bulb, as any soil
/// mechanics text draws it).
const BULB_WIDTHS: i32 = 2;

/// The grains under the box take back the loose share of what the ground gave it, `contact_ns` (its weight's support,
/// the legs' drive, a landing's stop): a footing's load. The grains under a planted sole do not slip on the bed while
/// the drive is within their friction on it, which is the sole's own (grip is mu times the normal), so it goes through
/// them into the bed, which carries it in its stress bulb, `BULB_WIDTHS` of the box's width deep and as far out either
/// side. With it goes what the bed takes back of the matter's push, `bed_ns` (`bed_reaction`), in the one bulb: the
/// matter takes a change of speed from the first impulse rect a particle is in and no other (pour.wgsl
/// `leave_count`), so a second rect over the same grains gives them nothing, and given apart, the bed's share went in
/// and the weight's did not. Under the box while it stands on grains, else under the pose `bed` the push was measured
/// on (a take-off's, read back with the figure in the air). The reaction, what it gives, N s, and for the record the
/// loose share under the box and the layer's mass there.
pub(crate) fn feet_reaction(f: &Figure, m: &impl Matter, s: f32, bed_ns: [f32; 2], bed: Option<Bed>) -> (Option<Reaction>, [f32; 2], f32, f32) {
    let b = f.controller().bbox();
    let share = loose_share(f, m);
    let c = f.controller().contact_ns();
    let c = if share > 0.0 && c[0].is_finite() && c[1].is_finite() { [-c[0] * share, -c[1] * share] } else { [0.0, 0.0] };
    let layer_kg = if share > 0.0 { matter_kg(m, s, (b.x, b.x + b.w), (b.y - LAYER_PX as i32, b.y)) } else { 0.0 };
    let at = if share > 0.0 { Some((b.x, b.w, b.y)) } else { bed.map(|d| (d.x, d.w, d.sole)) };
    let r = at.and_then(|at| bulb(m, s, at, [c[0] + bed_ns[0], c[1] + bed_ns[1]]));
    let given = r.map_or([0.0, 0.0], |(_, j)| j);
    (r.map(|(r, _)| r), given, share.max(0.0), layer_kg)
}

/// What the bed takes back of the matter's push the ground bore on the pose `bed` (`borne_ns`, whose opposite the
/// pressure solve gave the matter already), N s: its loose share, through the feet into the bed's stress bulb, as the
/// contact goes (`feet_reaction`). Given to the layer `LAYER_PX` deep under the feet, where the solve took it, it fed
/// back into the sole by the next tick's solve and was measured as push again: at x1 that loop held the grains under a
/// still figure rising at 0.65 m/s mean, and the figure stood in a hole of its own (docs/plans/figure2.md). The pose's
/// share, not the figure's now: a take-off's push is read back with the figure in the air. None off the bed or on no
/// grains.
pub(crate) fn bed_reaction(bed: Bed, borne_ns: [f32; 2]) -> Option<[f32; 2]> {
    let j = [borne_ns[0] * bed.loose, borne_ns[1] * bed.loose];
    (bed.on && bed.loose > 0.0 && j[0].is_finite() && j[1].is_finite()).then_some(j)
}

/// Impulse `j`, N s, into the stress bulb under a sole at columns `x` to `x + w` on row `sole`: the reaction and what
/// it gives. None for nothing there to take it.
fn bulb(m: &impl Matter, s: f32, (x, w, sole): (i32, i32, i32), j: [f32; 2]) -> Option<(Reaction, [f32; 2])> {
    let reach = BULB_WIDTHS * w;
    let (xs, ys) = ((x - reach, x + w + reach), (sole - reach, sole));
    let kg = matter_kg(m, s, xs, ys);
    if kg.is_nan() || kg <= 0.0 || j == [0.0, 0.0] || !(j[0].is_finite() && j[1].is_finite()) {
        return None;
    }
    let rect_m = [xs.0 as f32 * s, ys.0 as f32 * s, xs.1 as f32 * s, ys.1 as f32 * s];
    Some((Reaction { rect_m, dv_m_s: [j[0] / kg, j[1] / kg] }, j))
}

/// The ground's mean height either side of the box, a box's width out, world px: above the feet, the figure stands
/// in a hole; level with them, on the surface. NaN where neither side has ground in reach.
pub(crate) fn surround_px(f: &Figure, m: &impl Matter) -> f32 {
    let b = f.controller().bbox();
    let (top, bottom) = (b.y + b.h, b.y - b.h);
    let (mut sum, mut n) = (0.0f32, 0u32);
    for x in (b.x - b.w..b.x).chain(b.x + b.w..b.x + 2 * b.w) {
        if let Some(y) = (bottom..top).rev().find(|&y| cell(m, x, y).kind.solid()) {
            sum += (y + 1) as f32;
            n += 1;
        }
    }
    if n == 0 { f32::NAN } else { sum / n as f32 }
}

impl GpuView {
    /// A figure at the vehicles' scale (ADR 0107), its puppet's colour material and its impulse room, N s.
    pub(crate) fn new_figure(&self) -> Option<(Figure, u16, f32)> {
        let b = jp_play::toy_factor(jp_play::world_scale_of(self.sim.settings.play_pixel_m));
        let ch = Character::builtin().and_then(|c| c.at_scale(b)).ok()?;
        let figure = Figure::new(&ch, &self.sim.table, self.sim.settings.pixel_size_m, self.tick_s).ok()?;
        let wood = self.sim.table.id(&ch.figure.material)?;
        let room_ns = ch.figure.knock_max_m_s * figure.mass_kg();
        Some((figure, wood.0, room_ns))
    }

    /// Dynamic bodies come into each figure's box: a plastic contact between them, before the figures take their
    /// knocks. Bodies are looked at only near the figure.
    pub(crate) fn hit_by_bodies(&mut self, slots: &mut [Slot]) {
        let s = self.sim.settings.pixel_size_m;
        for slot in slots.iter_mut() {
            slot.record.bodies_ns = [0.0, 0.0];
            let f = &slot.figure;
            let b = f.controller().bbox();
            let (mf, vf) = (f.mass_kg(), f.readout().v_m_s);
            let centre = [(b.x as f32 + b.w as f32 / 2.0) * s, (b.y as f32 + b.h as f32 / 2.0) * s];
            let reach = (b.w.max(b.h) as f32) * s;
            let mut hits = Vec::new();
            for (body, p) in self.sim.bodies.iter() {
                if body.driven() || self.sim.bodies.is_puppet(body.id) || body.mass.mass_kg <= 0.0 {
                    continue;
                }
                let size = (body.mask.w.max(body.mask.h) as f32) * s * 1.5;
                if (p.x_m - centre[0]).hypot(p.y_m - centre[1]) > size + reach {
                    continue;
                }
                let (mut sum, mut n) = ([0.0f32; 2], 0u32);
                for y in b.y..b.y + b.h {
                    for x in b.x..b.x + b.w {
                        let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
                        if covers(&p, &body.mask, s, wx, wy) {
                            (sum[0], sum[1], n) = (sum[0] + wx, sum[1] + wy, n + 1);
                        }
                    }
                }
                if n == 0 {
                    continue;
                }
                let c = [sum[0] / n as f32, sum[1] / n as f32];
                let (cx, cy) = (body.mass.com_m[0] as f32, body.mass.com_m[1] as f32);
                let com = [p.x_m + cx * p.cos - cy * p.sin, p.y_m + cx * p.sin + cy * p.cos];
                let r = [c[0] - com[0], c[1] - com[1]];
                let vb = [p.vx_m_s - p.spin_rad_s * r[1], p.vy_m_s + p.spin_rad_s * r[0]];
                let rel = [vb[0] - vf[0], vb[1] - vf[1]];
                // Along the line from the contact to the box's centre; a body centred on the box, along its motion.
                let d = [centre[0] - c[0], centre[1] - c[1]];
                let dn = d[0].hypot(d[1]);
                let rn = rel[0].hypot(rel[1]);
                let nrm = if dn > 0.25 * s {
                    [d[0] / dn, d[1] / dn]
                } else if rn > 0.0 {
                    [rel[0] / rn, rel[1] / rn]
                } else {
                    continue;
                };
                let vn = rel[0] * nrm[0] + rel[1] * nrm[1];
                if vn <= 0.0 {
                    continue;
                }
                let arm = r[0] * nrm[1] - r[1] * nrm[0];
                let ib = body.mass.inertia_kg_m2 as f32;
                let k = 1.0 / body.mass.mass_kg as f32 + 1.0 / mf + if ib > 0.0 { arm * arm / ib } else { 0.0 };
                let j = vn / k;
                if j.is_finite() {
                    hits.push((body.id, c, [j * nrm[0], j * nrm[1]]));
                }
            }
            for (id, c, j) in hits {
                // The figure takes its share up to its room; the body the opposite of all of it, the world the rest.
                let share = self.sim.bodies.impulse_at(slot.body, c, j).unwrap_or(0.0);
                self.sim.bodies.impulse_at(id, c, [-j[0], -j[1]]);
                let r = &mut slot.record.bodies_ns;
                (r[0], r[1]) = (r[0] + j[0] * share, r[1] + j[1] * share);
            }
        }
    }

    /// The grains' reaction to the ground's contact and to the matter's push the bed bore, `bed_ns`, on the pose `bed`
    /// it was last measured on (`feet_reaction`), and the record after figure `slot`'s step on `m`.
    pub(crate) fn react_feet(slot: &mut Slot, m: &impl Matter, s: f32, bed_ns: [f32; 2], bed: Option<Bed>) -> Option<Reaction> {
        let (r, given, loose, layer_kg) = feet_reaction(&slot.figure, m, s, bed_ns, bed);
        (slot.record.reaction_ns, slot.record.loose, slot.record.layer_kg, slot.record.bed_ns) = (given, loose, layer_kg, bed_ns);
        r
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Figure `id` and the world, its last tick: health (1 to 0), the hardest change of speed (m/s), the knock its
    /// puppet took x, y, the matter's push measured x, y and held x, y, what the ground gave the box x, y, what the
    /// grains under it took x, y (all N s), the loose share of its support, the grains' layer (kg), the ground's mean
    /// height either side (world px, NaN for none), the bodies' push x, y and the last recoil x, y (N s), the last knock
    /// x, y (N s), its tick's change of speed x, y (m/s), the count of knocked ticks and the matter's push the ground
    /// bore x, y, what went back to the matter round it x, y and what else the last knock's tick gave the box x, y (N s:
    /// the ground and the matter held, `Record::hit_rest_ns`), and what went back to the bed of the push the ground bore
    /// x, y (N s, `Record::bed_ns`). Empty for no figure.
    pub fn character_world(&mut self, id: u32) -> Vec<f32> {
        let Some(i) = self.cast.slots.iter().position(|s| s.body == id) else { return Vec::new() };
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let slot = &self.cast.slots[i];
        let surround = surround_px(&slot.figure, &world);
        let (r, f) = (slot.record, &slot.figure);
        let c = f.controller().contact_ns();
        vec![
            f.health(),
            f.readout().hit_m_s,
            r.knock_ns[0],
            r.knock_ns[1],
            r.push_ns[0],
            r.push_ns[1],
            r.held_ns[0],
            r.held_ns[1],
            c[0],
            c[1],
            r.reaction_ns[0],
            r.reaction_ns[1],
            r.loose,
            r.layer_kg,
            surround,
            r.bodies_ns[0],
            r.bodies_ns[1],
            r.recoil_ns[0],
            r.recoil_ns[1],
            r.hit_ns[0],
            r.hit_ns[1],
            r.hit_dv_m_s[0],
            r.hit_dv_m_s[1],
            r.hits as f32,
            r.borne_ns[0],
            r.borne_ns[1],
            r.spare_ns[0],
            r.spare_ns[1],
            r.hit_rest_ns[0],
            r.hit_rest_ns[1],
            r.bed_ns[0],
            r.bed_ns[1],
        ]
    }

    /// The figures as bytes: how many, then each (`Figure::save`). What the player asks of them is not kept.
    pub fn characters_save(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.u32(self.cast.slots.len() as u32);
        for slot in &self.cast.slots {
            slot.figure.save(&mut w);
        }
        w.0
    }

    /// Replaces the figures with those `characters_save` wrote, each where and as it was. Returns their ids, or
    /// nothing changed and an empty list for bytes that do not read (another layout, grid or scale), or too many.
    pub fn characters_load(&mut self, bytes: &[u8]) -> Vec<u32> {
        let mut r = Reader::new(bytes);
        let Ok(n) = r.u32() else { return Vec::new() };
        if n as usize > crate::character::CHARACTERS_MAX {
            return Vec::new();
        }
        let s = self.sim.settings.pixel_size_m;
        let mut drawn = Vec::new();
        {
            let Some((proto, wood, room)) = self.new_figure() else { return Vec::new() };
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            let foot = Footing { world, near: Vec::new() };
            for _ in 0..n {
                let mut f = proto.clone();
                if f.restore(&foot, &mut r).is_err() {
                    return Vec::new();
                }
                let Some(d) = puppet_mask(&f, wood, s, &foot) else { return Vec::new() };
                drawn.push((f, d, room));
            }
        }
        for id in self.characters() {
            self.character_remove(id);
        }
        let mut ids = Vec::new();
        for (figure, (mask, colours, origin), room) in drawn {
            let Some(body) = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, origin, room) else { continue };
            let facing = figure.readout().facing;
            self.cast.slots.push(Slot::new(body, figure, facing));
            ids.push(body);
        }
        ids
    }
}
