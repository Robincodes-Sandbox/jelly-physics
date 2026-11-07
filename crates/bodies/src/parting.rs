//! A part that leaves its machine leaves its collision group (pixel-game-4#284, ADR 0114). A machine's parts share a
//! group that passes through itself (`vehicle::groups`), so its welded joints never fight their own contacts. A weld
//! that breaks frees its part from the joint, but the part kept the group, so a sheared bucket fell through the Loader
//! that lost it. A freed part now waits in `Machine::parting` until no collider of it overlaps one of the machine's,
//! then takes the free body's groups and meets the machine like anything else. Waiting for it to clear keeps a part
//! freed inside its machine from being thrown out of it by the solver.
//!
//! // POTENTIAL: debris struck off a machine (damage.rs) keeps the group on purpose; it could part ways the same.

use crate::Bodies;
use rapier2d::parry::query::intersection_test;
use rapier2d::prelude::*;

impl Bodies {
    /// Machine `mi`'s parting parts that are clear of it take the free body's groups; parts gone from the world are
    /// dropped from the list.
    pub(crate) fn part_ways(&mut self, mi: usize) {
        let m = &self.machines[mi];
        if m.parting.is_empty() {
            return;
        }
        let Some(v) = self.vehicles.iter().find(|v| v.id == m.vehicle) else { return };
        let colliders = |id: u32| -> Vec<ColliderHandle> {
            let b = self.bodies.iter().find(|b| b.id == id);
            b.and_then(|b| self.world.bodies.get(b.handle)).map(|rb| rb.colliders().to_vec()).unwrap_or_default()
        };
        let mut kept: Vec<u32> = std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun).collect();
        kept.extend(m.wheels.iter().map(|w| w.part));
        let kept: Vec<ColliderHandle> = kept.into_iter().flat_map(colliders).collect();
        let overlaps = |a: &ColliderHandle| {
            let Some(a) = self.world.colliders.get(*a) else { return false };
            kept.iter()
                .filter_map(|b| self.world.colliders.get(*b))
                .any(|b| intersection_test(a.position(), a.shape(), b.position(), b.shape()).unwrap_or(true))
        };
        let mut gone = Vec::new();
        let mut clear = Vec::new();
        for &p in &m.parting {
            let own = colliders(p);
            if own.is_empty() {
                gone.push(p);
            } else if !own.iter().any(overlaps) {
                gone.push(p);
                clear.extend(own);
            }
        }
        for h in clear {
            if let Some(c) = self.world.colliders.get_mut(h) {
                c.set_collision_groups(InteractionGroups::all());
            }
        }
        self.machines[mi].parting.retain(|p| !gone.contains(p));
    }
}

#[cfg(test)]
mod tests {
    use crate::loose_tests::add_cart;
    use crate::machine_tests::x10;
    use jp_world::World;
    use rapier2d::prelude::*;

    /// The cart's welded plate, broken off and sent forward, keeps the cart's group while it overlaps the frame, and
    /// takes the free body's groups once clear of it.
    #[test]
    fn a_broken_off_part_leaves_its_machines_group_once_clear() {
        let (table, settings) = x10();
        let world = World::default();
        let dt = 1.0 / settings.tick_hz as f32;
        let mut b = add_cart(1.0);
        let plate = b.machines[0].welds[0].b;
        let group = |b: &crate::Bodies| {
            let h = b.bodies.iter().find(|x| x.id == plate).unwrap().handle;
            let c = b.world.bodies.get(h).unwrap().colliders()[0];
            b.world.colliders.get(c).unwrap().collision_groups()
        };
        let own = group(&b);
        assert_ne!(own, InteractionGroups::all());
        b.break_weld(0, 0);
        assert_eq!(b.machines[0].parting, vec![plate]);
        b.step(&world, &table, &settings, dt);
        assert_eq!(group(&b), own, "touching the frame, it stays in the cart's group");
        let h = b.bodies.iter().find(|x| x.id == plate).unwrap().handle;
        b.world.bodies.get_mut(h).unwrap().set_linvel(Vector::new(2.0, 0.0), true);
        let mut at = None;
        for k in 0..60 {
            b.step(&world, &table, &settings, dt);
            if at.is_none() && group(&b) == InteractionGroups::all() {
                at = Some(k);
            }
        }
        println!("plate clear of the cart after {at:?} ticks");
        assert!(at.is_some(), "the plate never left the cart's group");
        assert!(b.machines[0].parting.is_empty());
    }
}
