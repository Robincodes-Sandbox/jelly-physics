//! Damage (pixel-game-4#259): pixels struck out of a body, the body's mass exact in the ledger's units and what left it
//! carried on by debris bodies of the same units. A vehicle part is edited in place, keeping its id, its rapier handle,
//! its joints, its colliders over the pixels it keeps, its mass model less what left and its vehicle's weight
//! from its parts; any other body goes through `Bodies::edit`.
//! The design and its limits: docs/plans/hits.md, "Damage to bodies and vehicle parts".

use crate::edit::piece_pose;
use crate::vehicle::groups;
use crate::{Bodies, EDIT_CELLS_MAX, KG_PER_UNIT, Mask, MassProps, Pose};
use jp_materials::{Family, MaterialId, Settings, Table};
use rapier2d::prelude::*;

#[cfg(test)]
#[path = "damage_tests.rs"]
mod tests;

/// What a damage did, in the ledger's units (`KG_PER_UNIT`): `before == kept + the debris's units`, exactly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Damage {
    /// The struck body's units before and after (0 after where none of it is left under its id).
    pub before_units: u64,
    pub kept_units: u64,
    /// The bodies the matter that left went into, each with its units: the struck pixels' pieces, then any piece cut
    /// off (a placed body's pieces after its first keep their own ids).
    pub debris: Vec<(u32, u64)>,
    /// The struck mask cells, indices in its frame before the edit, ascending.
    pub removed: Vec<u32>,
}

impl Bodies {
    /// Strike out of body `id` the pixels under `points_m` (world points, m; points off it are ignored). A body without
    /// units is first given them, its mass by its own density rule. Errors leave the body as it was: a mask beyond the
    /// edit contract, or a vehicle part that would have no pixel left.
    pub fn damage(&mut self, table: &Table, settings: &Settings, id: u32, points_m: &[[f32; 2]]) -> Result<Damage, String> {
        if self.is_puppet(id) {
            return Err("damage: a puppet takes none".into());
        }
        let s = settings.pixel_size_m;
        let (b, p) = self.get(id).ok_or("damage: no such body")?;
        let mut cells: Vec<u32> = points_m
            .iter()
            .filter_map(|q| {
                let (dx, dy) = (q[0] - p.x_m, q[1] - p.y_m);
                let (u, v) = (((dx * p.cos + dy * p.sin) / s).floor() as i32, ((-dx * p.sin + dy * p.cos) / s).floor() as i32);
                (b.mask.at(u, v) != 0).then_some((v * b.mask.w + u) as u32)
            })
            .collect();
        cells.sort_unstable();
        cells.dedup();
        if cells.is_empty() {
            return Ok(Damage::default());
        }
        if cells.len() > EDIT_CELLS_MAX {
            return Err("damage exceeds the edit contract".into());
        }
        let vehicle = self.host_of(id);
        let mask = represented(b, table, f64::from(s), vehicle.is_some())?;
        let before_units = mask.total_units().ok_or("represented mask")?;
        let edit = mask.edited(&cells)?;
        match vehicle {
            Some(v) => {
                let done = self.damage_part(table, settings, id, v, mask, edit, before_units, cells);
                self.welds_struck(id, s);
                done
            }
            None => {
                let i = self.bodies.iter().position(|b| b.id == id).ok_or("damage: no such body")?;
                self.bodies[i].mass.mass_kg = before_units as f64 * KG_PER_UNIT;
                self.bodies[i].mask = mask;
                let old_com = self.bodies[i].mass.com_m;
                let done = self.edit(table, settings, id, &cells)?;
                let mut debris = self.shed(table, settings, done.removed, p, old_com, None)?;
                let mut kept_units = 0;
                for (k, (pid, piece)) in done.pieces.iter().enumerate() {
                    let units = piece.mask.total_units().unwrap_or(0);
                    if k == 0 && *pid == id {
                        kept_units = units;
                    } else {
                        debris.push((*pid, units));
                    }
                }
                Ok(Damage { before_units, kept_units, debris, removed: cells })
            }
        }
    }

    /// A vehicle part struck: it stays in place with each of its own pieces' largest remainder; what the cut severed
    /// and the struck pixels leave as debris of its vehicle.
    #[allow(clippy::too_many_arguments)]
    fn damage_part(
        &mut self,
        table: &Table,
        settings: &Settings,
        id: u32,
        vehicle: u32,
        mask: Mask,
        edit: crate::Edit,
        before_units: u64,
        removed: Vec<u32>,
    ) -> Result<Damage, String> {
        let s = settings.pixel_size_m;
        let sd = f64::from(s);
        // A drawn part is several four-neighbour pieces already (a stair of pixels along a slope): each of its own
        // pieces keeps its largest remainder, so a cut sheds only what it severed.
        let own = mask.edited(&[])?;
        let mut piece_of = vec![usize::MAX; mask.material.len()];
        for (k, piece) in own.pieces.iter().enumerate() {
            for &(_, i) in &piece.cells {
                piece_of[i as usize] = k;
            }
        }
        let mut first = vec![true; own.pieces.len()];
        let (mut held, mut cut) = (vec![false; mask.material.len()], Vec::new());
        for piece in edit.pieces {
            let k = piece.cells.first().map_or(usize::MAX, |c| piece_of[c.1 as usize]);
            if first.get(k).copied().unwrap_or(false) {
                first[k] = false;
                for &(_, i) in &piece.cells {
                    held[i as usize] = true;
                }
            } else {
                cut.push(piece);
            }
        }
        if !held.contains(&true) {
            return Err("damage would leave a vehicle part no pixel".into());
        }
        let units = mask.units.as_ref().ok_or("represented mask")?;
        let mut kept = mask.clone();
        let (mut gone, mut gone_x, mut gone_y) = (0u64, 0.0f64, 0.0f64);
        for (i, h) in held.iter().enumerate() {
            if *h || mask.material[i] == 0 {
                continue;
            }
            let m = units[i] as f64 * KG_PER_UNIT;
            let (x, y) = ((f64::from(i as i32 % mask.w) + 0.5) * sd, (f64::from(i as i32 / mask.w) + 0.5) * sd);
            gone += units[i];
            (gone_x, gone_y) = (gone_x + m * x, gone_y + m * y);
            kept.material[i] = 0;
            kept.units.as_mut().ok_or("represented mask")?[i] = 0;
        }
        let kept_units = before_units - gone;
        let (i, b) = self.bodies.iter().enumerate().find(|(_, b)| b.id == id).ok_or("damage: no such body")?;
        let (old, handle) = (b.mass, b.handle);
        self.reshape(handle, &kept, s);
        // The part's own mass model less what left: mass and centre by first moments. Not the inertia: a part drawn
        // tighter than its pixels (a road wheel) less its struck pixels' second moment kept a tenth of its pixels' own,
        // and its next contact spun it to the runaway guard. The kept pixels' inertia about their own centre, times the
        // part's drawn-to-pixel ratio before the hit (not moved by parallel axes: the two centres are of different models).
        let (m0, m1) = (before_units as f64 * KG_PER_UNIT, kept_units as f64 * KG_PER_UNIT);
        let com = [(m0 * old.com_m[0] - gone_x) / m1, (m0 * old.com_m[1] - gone_y) / m1];
        let inertia = match (pixel_inertia(&mask, sd), pixel_inertia(&kept, sd)) {
            (Some(i0), Some(i1)) if i0 > 0.0 => old.inertia_kg_m2 / i0 * i1,
            _ => f64::NAN,
        };
        let mass = if inertia > 0.0 && inertia.is_finite() && com.iter().all(|c| c.is_finite()) {
            MassProps { mass_kg: m1, com_m: com, inertia_kg_m2: inertia }
        } else {
            kept.mass(table, sd)
        };
        let p = self.get(id).ok_or("damage: no such body")?.1;
        let rb = self.world.bodies.get_mut(handle).ok_or("damage: no rigid body")?;
        let (v, w) = (rb.linvel(), rb.angvel());
        // The point velocity at the new centre, so no point of the part changes speed.
        let shift = [(mass.com_m[0] - old.com_m[0]) as f32, (mass.com_m[1] - old.com_m[1]) as f32];
        let d = [p.cos * shift[0] - p.sin * shift[1], p.sin * shift[0] + p.cos * shift[1]];
        let props = MassProperties::new(Vector::new(mass.com_m[0] as f32, mass.com_m[1] as f32), mass.mass_kg as f32, mass.inertia_kg_m2 as f32);
        rb.set_additional_mass_properties(props, true);
        rb.recompute_mass_properties_from_colliders(&self.world.colliders);
        rb.set_linvel(Vector::new(v.x - w * d[1], v.y + w * d[0]), true);
        let b = &mut self.bodies[i];
        (b.mask, b.mass, b.edits) = (kept, mass, b.edits + 1);
        let group = Some(groups(vehicle));
        let mut debris = self.shed(table, settings, edit.removed, p, old.com_m, group)?;
        for piece in cut {
            let units = piece.mask.total_units().unwrap_or(0);
            let pose = piece_pose(p, old.com_m, piece.offset_px, piece.mask.mass(table, sd).com_m, s);
            debris.push((self.debris(table, settings, piece.mask, pose, group)?, units));
        }
        self.reweigh(vehicle, settings);
        Ok(Damage { before_units, kept_units, debris, removed })
    }

    /// A round's matter left in body `id` where it stopped (pixel-game-4#262): one steel pixel of exactly `units`, in the
    /// cell of `at_m` (a world point, m) on that body's grid and turned with it, at rest, in its vehicle's group if it is
    /// a part. A debris body, not more matter of the struck one: a world pixel or a body's cell holds its material's
    /// density, a round's mass is any. At rest because the round was stopped to rest and the body took all it lost.
    /// Not a round whose pixel would be lighter than any solid in the table (wood, 500 kg/m3): the matter's push and
    /// the contacts take it as a whole pixel's faces, so a shell of a pixel is thrown (a rifle round in the viewer's
    /// 3.75 cm pixels, 7.8 mg, 0.15 kg/m3: 1100 m/s from a 0.5 N push, pad-check after the RPG). Refused, the round is
    /// retired with its units counted, as before #262. The x10 rifle round in 15 cm pixels, 1185 kg/m3, lodges.
    pub fn lodge(&mut self, table: &Table, settings: &Settings, id: u32, at_m: [f32; 2], units: u64) -> Result<u32, String> {
        if units == 0 {
            return Err("lodge: no units".into());
        }
        if self.is_puppet(id) {
            return Err("lodge: a puppet keeps nothing".into());
        }
        let s = settings.pixel_size_m;
        let steel = table.id("steel").ok_or("lodge: no steel in the table")?;
        let lightest = (1..=table.len() as u16)
            .filter_map(|m| table.get(MaterialId(m)).filter(|t| t.family == Family::Solid))
            .map(|t| f64::from(t.density_kg_m3))
            .fold(f64::INFINITY, f64::min);
        if (units as f64) * KG_PER_UNIT < lightest * f64::from(s).powi(3) {
            return Err("lodge: the round's pixel would be lighter than any solid".into());
        }
        let p = self.get(id).ok_or("lodge: no such body")?.1;
        let (dx, dy) = (at_m[0] - p.x_m, at_m[1] - p.y_m);
        let (u, v) = (((dx * p.cos + dy * p.sin) / s).floor() * s, ((-dx * p.sin + dy * p.cos) / s).floor() * s);
        let mut mask = Mask::filled(1, 1, steel, |_, _| 0);
        mask.units = Some(vec![units]);
        let pose = Pose {
            x_m: p.x_m + p.cos * u - p.sin * v,
            y_m: p.y_m + p.sin * u + p.cos * v,
            cos: p.cos,
            sin: p.sin,
            vx_m_s: 0.0,
            vy_m_s: 0.0,
            spin_rad_s: 0.0,
            sleeping: false,
        };
        let group = self.host_of(id).map(groups);
        self.debris(table, settings, mask, pose, group)
    }

    /// A struck vehicle's weight from its parts' masses as they now are (hull, stations, gun), so the drive's traction
    /// cap follows what is left of it. Drawn, the parts weigh the slice's share of its class's mass; only damage changes it.
    fn reweigh(&mut self, vehicle: u32, settings: &Settings) {
        let Some(k) = self.vehicles.iter().position(|v| v.id == vehicle) else { return };
        let v = &self.vehicles[k];
        let parts = std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun);
        let kg: f64 = parts.filter_map(|id| self.bodies.iter().find(|b| b.id == id)).map(|b| b.mass.mass_kg).sum();
        self.vehicles[k].weight_n = kg * f64::from(settings.gravity_m_s2);
    }

    /// A part's own colliders (all but the track's belts) rebuilt over the pixels it has left: each becomes the
    /// rectangles of the mask's filled cells whose centres it held (a cell held by one is not taken again), keeping
    /// its friction, restitution, groups and hooks, so the part collides where its pixels are. Drawn shapes on the
    /// first damage, their rectangles after, which hold exactly their cells' centres: the same rule each time.
    pub(crate) fn reshape(&mut self, handle: RigidBodyHandle, mask: &Mask, s: f32) {
        let Some(rb) = self.world.bodies.get(handle) else { return };
        let own: Vec<ColliderHandle> = rb.colliders().iter().copied().filter(|h| !self.belts.contains_key(h)).collect();
        let mut taken = vec![false; mask.material.len()];
        let mut built = Vec::new();
        for h in &own {
            let Some(c) = self.world.colliders.get(*h) else { continue };
            let at = c.position_wrt_parent().copied().unwrap_or_default();
            let mut held = vec![false; mask.material.len()];
            for (i, m) in mask.material.iter().enumerate() {
                let (u, v) = (i as i32 % mask.w, i as i32 / mask.w);
                let centre = Vector::new((u as f32 + 0.5) * s, (v as f32 + 0.5) * s);
                if *m != 0 && !taken[i] && c.shape().contains_point(&at, centre) {
                    (held[i], taken[i]) = (true, true);
                }
            }
            let shapes = crate::cuboids(s, mask.w, mask.h, |u, v| held[(v * mask.w + u) as usize]);
            if !shapes.is_empty() {
                built.push(
                    ColliderBuilder::compound(shapes)
                        .density(0.0)
                        .friction(c.friction())
                        .friction_combine_rule(c.friction_combine_rule())
                        .restitution(c.restitution())
                        .restitution_combine_rule(c.restitution_combine_rule())
                        .collision_groups(c.collision_groups())
                        .solver_groups(c.solver_groups())
                        .active_hooks(c.active_hooks()),
                );
            }
        }
        for h in own {
            self.world.remove_collider(h);
        }
        for c in built {
            self.world.insert_collider(c, Some(handle));
        }
        // The CCD solver's lists are rebuilt from the colliders: count them changed.
        self.ccd_seen.0 = usize::MAX;
    }

    /// How many joints hold body `id` (a vehicle part's station springs or trunnion); 0 for none or no such body.
    pub fn joints_of(&self, id: u32) -> usize {
        self.bodies.iter().find(|b| b.id == id).map_or(0, |b| self.world.impulse_joints.attached_joints(b.handle).count())
    }

    /// The pieces of `removed` (a mask in the frame of a body that was in pose `p`, its centre `old_com`) as debris
    /// bodies, each with the old rigid motion's point velocity at its own centre.
    fn shed(
        &mut self,
        table: &Table,
        settings: &Settings,
        removed: Mask,
        p: Pose,
        old_com: [f64; 2],
        group: Option<InteractionGroups>,
    ) -> Result<Vec<(u32, u64)>, String> {
        let s = settings.pixel_size_m;
        let mut out = Vec::new();
        for piece in removed.edited(&[])?.pieces {
            let units = piece.mask.total_units().unwrap_or(0);
            let pose = piece_pose(p, old_com, piece.offset_px, piece.mask.mass(table, f64::from(s)).com_m, s);
            out.push((self.debris(table, settings, piece.mask, pose, group)?, units));
        }
        Ok(out)
    }

    /// One debris body under a new id; with `group`, its colliders pass through that vehicle's parts.
    fn debris(&mut self, table: &Table, settings: &Settings, mask: Mask, pose: Pose, group: Option<InteractionGroups>) -> Result<u32, String> {
        let id = self.next_id;
        self.insert(table, settings, mask, pose, id, None).ok_or("debris piece has zero mass")?;
        self.next_id += 1;
        if let (Some(g), Some(b)) = (group, self.bodies.last()) {
            let colliders = self.world.bodies.get(b.handle).map(|rb| rb.colliders().to_vec()).unwrap_or_default();
            for h in colliders {
                if let Some(c) = self.world.colliders.get_mut(h) {
                    c.set_collision_groups(g);
                }
            }
        }
        Ok(id)
    }
}

/// Body `b`'s mask with units: its own, or its mass given them by its density rule (a vehicle part's evenly over its
/// pixels, as its given mass is over its drawing; any other body's by each pixel's material density).
/// A mask's inertia about its centre from its units, each pixel's spread over its square; none without units.
fn pixel_inertia(m: &Mask, sd: f64) -> Option<f64> {
    let units = m.units.as_ref()?;
    let (mut w, mut sx, mut sy, mut sxx) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (i, &u) in units.iter().enumerate() {
        if u == 0 || m.material[i] == 0 {
            continue;
        }
        let (x, y) = ((f64::from(i as i32 % m.w) + 0.5) * sd, (f64::from(i as i32 / m.w) + 0.5) * sd);
        let k = u as f64 * KG_PER_UNIT;
        (w, sx, sy, sxx) = (w + k, sx + k * x, sy + k * y, sxx + k * (x * x + y * y + sd * sd / 6.0));
    }
    (w > 0.0).then(|| sxx - (sx * sx + sy * sy) / w)
}

fn represented(b: &crate::Body, table: &Table, s: f64, part: bool) -> Result<Mask, String> {
    let mut mask = b.mask.clone();
    if mask.units.is_none() {
        let cube = s * s * s;
        let weights: Vec<f64> = mask
            .material
            .iter()
            .map(|&m| {
                if m == 0 {
                    0.0
                } else if part {
                    1.0
                } else {
                    table.get(MaterialId(m)).map_or(0.0, |t| f64::from(t.density_kg_m3) * cube)
                }
            })
            .collect();
        mask.represent((b.mass.mass_kg / KG_PER_UNIT).round() as u64, &weights)?;
    }
    Ok(mask)
}
