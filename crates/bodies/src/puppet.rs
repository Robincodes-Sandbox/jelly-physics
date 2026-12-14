//! A puppet (pixel-game-4#271, docs/plans/characters.md): a body something outside the solver poses, a character's
//! silhouette. It is driven and has no Rapier colliders, so the rigid step
//! neither moves it nor lets it move others; its mask is replaced each tick with the pose's raster, carrying the
//! figure's exact mass in units. Rounds and blasts find it by its mask as any body and hand it impulses, which it
//! keeps for its owner to take next tick, up to the most its owner can take (`room_ns`): an impulse that would pass
//! it is taken in part, the share that fills the room, and past it the world takes the rest, as a fixed body's. It
//! takes no damage and lodges nothing, since the next raster would lose either. Its frame steps a whole pixel at a
//! time, which the rigid step reads as a still body that jumps a pixel in one tick (2.2 m/s at x2.5, three times the
//! walk); the matter is given its owner's own motion instead, so the grains round a walking figure are pushed at its
//! speed, not struck every few ticks.

use crate::{Bodies, Mask, Path};
use jp_materials::{Settings, Table};

#[derive(Clone, Debug)]
pub(crate) struct Puppet {
    colours: Vec<Option<[u8; 3]>>,
    received_ns: [f32; 2],
    room_ns: f32,
    v_m_s: [f32; 2],
    matter: Option<PuppetMatter>,
    gelatin_slot: Option<u8>,
    pub(crate) visible: bool,
    contact_surface: bool,
}

/// The finite mobility of a puppet driven by its owner through the matter pressure solve.
#[derive(Clone, Copy, Debug)]
pub struct PuppetMatter {
    pub depth: jp_materials::BodyDepth,
    pub mass_kg: f32,
    pub inertia_kg_m2: f32,
    pub spin_rad_s: f32,
}

impl Bodies {
    /// Adds a puppet with its frame's origin at `origin_m`, drawn in `colours` (one per mask cell), taking at most
    /// `room_ns` of impulse between takes. None for a mask with no matter or colours of the wrong length.
    pub fn add_puppet(
        &mut self,
        table: &Table,
        settings: &Settings,
        mask: Mask,
        colours: Vec<Option<[u8; 3]>>,
        origin_m: [f32; 2],
        room_ns: f32,
    ) -> Option<u32> {
        if colours.len() != mask.material.len() || !(origin_m[0].is_finite() && origin_m[1].is_finite()) {
            return None;
        }
        let id = self.add_driven(table, settings, mask, Path::new(origin_m, [0.0, 0.0], 1.0))?;
        let handle = self.bodies.iter().find(|b| b.id == id)?.handle;
        let colliders: Vec<_> = self.world.bodies.get(handle).map(|rb| rb.colliders().to_vec()).unwrap_or_default();
        for c in colliders {
            self.world.remove_collider(c);
        }
        let room_ns = if room_ns.is_finite() { room_ns.max(0.0) } else { 0.0 };
        self.puppets.insert(
            id,
            Puppet { colours, received_ns: [0.0, 0.0], room_ns, v_m_s: [0.0, 0.0], matter: None, gelatin_slot: None, visible: true, contact_surface: false },
        );
        Some(id)
    }

    /// Puts puppet `id`'s frame at `origin_m` for the next step with a new mask and its colours, moving at `v_m_s`
    /// (its owner's motion, which its pose reads; bounded by the bodies' top speed, nothing when not finite). False,
    /// changing nothing, for a body that is not a puppet, a mask with no matter, or a non-finite origin.
    #[allow(clippy::too_many_arguments)]
    pub fn pose_puppet(
        &mut self,
        table: &Table,
        settings: &Settings,
        id: u32,
        mask: Mask,
        colours: Vec<Option<[u8; 3]>>,
        origin_m: [f32; 2],
        v_m_s: [f32; 2],
    ) -> bool {
        if !self.puppets.contains_key(&id) || colours.len() != mask.material.len() || !(origin_m[0].is_finite() && origin_m[1].is_finite()) {
            return false;
        }
        let mass = mask.mass(table, f64::from(settings.pixel_size_m));
        if mass.mass_kg <= 0.0 {
            return false;
        }
        let Some(b) = self.bodies.iter_mut().find(|b| b.id == id) else {
            self.puppets.remove(&id);
            return false;
        };
        (b.mask, b.mass, b.edits) = (mask, mass, b.edits.wrapping_add(1));
        if let Some(path) = &mut b.path {
            path.origin_m = origin_m;
        }
        if let Some(p) = self.puppets.get_mut(&id) {
            p.colours = colours;
        }
        self.set_puppet_velocity(settings, id, v_m_s);
        true
    }

    /// Update motion without replacing the mask, its mass or its revision.
    pub fn set_puppet_velocity(&mut self, settings: &Settings, id: u32, v_m_s: [f32; 2]) {
        let Some(puppet) = self.puppets.get_mut(&id) else { return };
        let most = settings.bodies.max_speed_m_s;
        let size = v_m_s[0].hypot(v_m_s[1]);
        puppet.v_m_s = if !(size.is_finite() && most.is_finite()) {
            [0.0, 0.0]
        } else if size <= most {
            v_m_s
        } else {
            [v_m_s[0] * most / size, v_m_s[1] * most / size]
        };
    }

    /// Puppet `id`'s motion as its owner gave it (`pose_puppet`), m/s; None for any other body. The matter takes this
    /// rather than the rigid step's, which is zero between whole-pixel steps and a spike on one.
    pub fn puppet_velocity(&self, id: u32) -> Option<[f32; 2]> {
        self.puppets.get(&id).map(|q| q.v_m_s)
    }

    /// Enable finite mobility for a puppet whose owner takes the solver's impulses at the start of each tick.
    pub fn set_puppet_matter(&mut self, id: u32, motion: PuppetMatter) {
        if let Some(p) = self.puppets.get_mut(&id) {
            p.matter = Some(motion);
        }
    }

    pub fn puppet_matter(&self, id: u32) -> Option<PuppetMatter> {
        self.puppets.get(&id)?.matter
    }

    /// The impulse puppet `id` was given since the last take, N s, and a fresh start; None once its body is gone
    /// (removed by a tool or fallen out of the world), which forgets it.
    pub fn take_puppet(&mut self, id: u32) -> Option<[f32; 2]> {
        if self.bodies.iter().all(|b| b.id != id) {
            self.puppets.remove(&id);
            return None;
        }
        let p = self.puppets.get_mut(&id)?;
        Some(std::mem::take(&mut p.received_ns))
    }

    pub fn set_gelatin_slot(&mut self, id: u32, slot: u8) {
        if let Some(p) = self.puppets.get_mut(&id) {
            p.gelatin_slot = Some(slot);
        }
    }

    pub fn gelatin_slot(&self, id: u32) -> Option<u8> {
        self.puppets.get(&id)?.gelatin_slot
    }

    pub fn is_puppet(&self, id: u32) -> bool {
        self.puppets.contains_key(&id)
    }

    /// Opt in when the mask itself is the contact surface for other actors.
    pub fn expose_surface(&mut self, id: u32) {
        if let Some(p) = self.puppets.get_mut(&id) {
            p.contact_surface = true;
        }
    }
    pub fn exposed_surface(&self, id: u32) -> bool {
        self.puppets.get(&id).is_some_and(|p| p.contact_surface || p.gelatin_slot.is_some())
    }

    /// A hidden puppet keeps its id while terrain encloses it, without adding a second solid mask.
    pub fn set_puppet_visible(&mut self, id: u32, visible: bool) {
        if let Some(p) = self.puppets.get_mut(&id) {
            p.visible = visible;
        }
    }

    pub fn mask_visible(&self, id: u32) -> bool {
        self.puppets.get(&id).is_none_or(|p| p.visible)
    }

    /// The colours a puppet is drawn in, one per mask cell, None for any other body.
    pub fn puppet_colours(&self, id: u32) -> Option<&[Option<[u8; 3]>]> {
        self.puppets.get(&id).map(|p| p.colours.as_slice())
    }

    /// For `impulse_at`: None when `id` is not a puppet; else the share taken, all or the part that fills its room, or
    /// None once its room is used up.
    pub(crate) fn puppet_impulse(&mut self, id: u32, p_ns: [f32; 2]) -> Option<Option<f32>> {
        let p = self.puppets.get_mut(&id)?;
        if !(p_ns[0].is_finite() && p_ns[1].is_finite()) {
            return Some(None);
        }
        // The share that keeps the sum within the room, by the triangle inequality: all of it, a part, or none.
        let size = p_ns[0].hypot(p_ns[1]);
        let left = p.room_ns - p.received_ns[0].hypot(p.received_ns[1]);
        let share = if size <= 0.0 { 1.0 } else { (left / size).min(1.0) };
        if share <= 0.0 {
            return Some(None);
        }
        p.received_ns = [p.received_ns[0] + p_ns[0] * share, p.received_ns[1] + p_ns[1] * share];
        Some(Some(share))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Bodies, KG_PER_UNIT, Mask};
    use jp_materials::{MaterialId, Settings, Table};

    fn setup() -> (Table, Settings) {
        let table = Table::builtin().expect("table");
        let settings = Settings { pixel_size_m: 0.0375, ..Settings::builtin().expect("settings") };
        (table, settings)
    }

    /// A w by h mask of wood carrying `kg` exactly.
    fn mask(table: &Table, w: i32, h: i32, kg: f64) -> (Mask, Vec<Option<[u8; 3]>>) {
        let wood = table.id("wood").unwrap_or(MaterialId(1));
        let mut m = Mask::filled(w, h, wood, |_, _| 0);
        let n = (w * h) as u64;
        let total = (kg / KG_PER_UNIT).round() as u64;
        m.units = Some((0..n).map(|i| total / n + u64::from(i < total % n)).collect());
        let colours = vec![Some([1, 2, 3]); n as usize];
        (m, colours)
    }

    #[test]
    fn a_puppet_weighs_its_units_exactly_and_follows_its_pose_without_colliding() {
        let (table, settings) = setup();
        let mut b = Bodies::default();
        let (m, c) = mask(&table, 3, 11, 1.17);
        let id = b.add_puppet(&table, &settings, m, c, [1.0, 1.0], 14.0).expect("added");
        assert!(b.is_puppet(id));
        assert!(b.world.bodies.get(b.bodies[0].handle).is_some_and(|rb| rb.colliders().is_empty()));
        assert!((b.get(id).expect("body").0.mass.mass_kg - 1.17).abs() < 1e-9);
        let world = jp_world::World::default();
        for k in 1..=10 {
            let (m, c) = mask(&table, 3, 11, 1.17);
            assert!(b.pose_puppet(&table, &settings, id, m, c, [1.0 + 0.01 * k as f32, 1.0], [0.6, 0.0]));
            b.step(&world, &table, &settings, 1.0 / 60.0);
        }
        let (body, p) = b.get(id).expect("body");
        assert!((p.x_m - 1.1).abs() < 1e-5 && (p.vx_m_s - 0.6).abs() < 1e-6, "{p:?}");
        assert_eq!(body.edits, 10);
        assert_eq!(b.puppet_colours(id).map(<[_]>::len), Some(33));
    }

    #[test]
    fn a_puppet_stepping_whole_pixels_moves_the_matter_at_its_owners_speed() {
        // A walk at 0.7 m/s on 0.0375 m pixels steps the frame a pixel every third tick or so; its pose reads the
        // walk each tick for the matter, never a still body or one jumping 2.25 m/s.
        let (table, settings) = setup();
        let mut b = Bodies::default();
        let (m, c) = mask(&table, 3, 11, 1.17);
        let id = b.add_puppet(&table, &settings, m, c, [1.0, 1.0], 14.0).expect("added");
        let (world, s, dt) = (jp_world::World::default(), settings.pixel_size_m, 1.0 / 60.0);
        for k in 1..=12 {
            let x = 1.0 + 0.7 * dt * k as f32;
            let (m, c) = mask(&table, 3, 11, 1.17);
            assert!(b.pose_puppet(&table, &settings, id, m, c, [(x / s).round() * s, 1.0], [0.7, 0.0]));
            b.step(&world, &table, &settings, dt);
            assert_eq!(b.puppet_velocity(id), Some([0.7, 0.0]), "{k}");
        }
        let (m, c) = mask(&table, 3, 11, 1.17);
        assert!(b.pose_puppet(&table, &settings, id, m, c, [1.0, 1.0], [f32::NAN, 1.0]));
        assert_eq!(b.puppet_velocity(id), Some([0.0, 0.0]));
        let (m, c) = mask(&table, 3, 11, 1.17);
        let most = settings.bodies.max_speed_m_s;
        assert!(b.pose_puppet(&table, &settings, id, m, c, [1.0, 1.0], [0.0, -4.0 * most]));
        assert_eq!(b.puppet_velocity(id), Some([0.0, -most]));
    }

    #[test]
    fn the_raster_origin_below_zero_does_not_remove_a_puppet_above_it() {
        let (table, settings) = setup();
        let mut b = Bodies::default();
        let (m, c) = mask(&table, 3, 11, 1.17);
        let id = b.add_puppet(&table, &settings, m, c, [1.0, -0.05], 14.0).expect("added");
        let world = jp_world::World::default();
        b.step(&world, &table, &settings, 1.0 / 60.0);
        assert!(b.get(id).is_some());
        b.set_puppet_visible(id, false);
        b.remove(id);
        assert!(!b.is_puppet(id));
        assert!(b.get(id).is_none());
    }

    #[test]
    fn erasing_under_a_puppet_uses_its_mask_centre() {
        let (table, settings) = setup();
        let mut b = Bodies::default();
        let (m, c) = mask(&table, 3, 11, 1.17);
        let id = b.add_puppet(&table, &settings, m, c, [1.0, 1.0], 14.0).expect("added");
        b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
        b.remove_in(0.95, 0.95, 1.15, 1.04);
        assert!(b.get(id).is_some(), "erasing the bottom only took the mask's origin");
        b.remove_in(0.95, 1.15, 1.15, 1.25);
        assert!(b.get(id).is_none(), "erasing the mask's centre takes the puppet");
    }

    #[test]
    fn a_puppet_keeps_impulses_up_to_its_room_taking_a_part_to_fill_it() {
        let (table, settings) = setup();
        let mut b = Bodies::default();
        let (m, c) = mask(&table, 3, 11, 1.17);
        let id = b.add_puppet(&table, &settings, m, c, [1.0, 1.0], 10.0).expect("added");
        assert_eq!(b.impulse_at(id, [1.05, 1.2], [6.0, 0.0]), Some(1.0));
        let part = b.impulse_at(id, [1.05, 1.2], [8.0, 0.0]).expect("a part");
        assert!((part - 0.5).abs() < 1e-6, "{part}");
        assert_eq!(b.impulse_at(id, [1.05, 1.2], [0.0, -3.0]), None);
        assert_eq!(b.take_puppet(id), Some([10.0, 0.0]));
        assert_eq!(b.impulse_at(id, [1.05, 1.2], [0.0, -3.0]), Some(1.0));
        assert_eq!(b.take_puppet(id), Some([0.0, -3.0]));
        assert_eq!(b.take_puppet(id), Some([0.0, 0.0]));
        assert!(b.damage(&table, &settings, id, &[[1.05, 1.2]]).is_err());
        assert!(b.lodge(&table, &settings, id, [1.05, 1.2], 1_000_000).is_err());
        b.remove_in(0.0, 0.0, 10.0, 10.0);
        assert_eq!(b.take_puppet(id), None);
        assert!(!b.is_puppet(id));
    }
}
