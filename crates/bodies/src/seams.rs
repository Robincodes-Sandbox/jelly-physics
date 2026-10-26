//! Internal faces of the ground. The ground is rectangles per chunk and material, so a flat floor has seams where two
//! rectangles meet, and a body sliding across one catches on the next rectangle's side: the solver sees a shallow
//! overlap with a sideways face and pushes along it. A face is internal when the pixel across it is ground too; no
//! body can rest against it from outside, so a contact pushing out through it is dropped. The pixels decide, which is
//! a chain shape's ghost vertices without the chain.

use jp_world::{FLAG_ANCHORED, World};
use rapier2d::prelude::*;

pub(crate) struct Seams<'a> {
    pub world: &'a World,
    pub pixel_m: f32,
}

impl Seams<'_> {
    fn ground(&self, x_m: f32, y_m: f32) -> bool {
        let p = self.world.pixel((x_m / self.pixel_m).floor() as i32, (y_m / self.pixel_m).floor() as i32);
        p.material.0 != 0 && p.flags & FLAG_ANCHORED != 0
    }
}

impl PhysicsHooks for Seams<'_> {
    fn modify_solver_contacts(&self, c: &mut ContactModificationContext) {
        let (Some(co1), Some(co2)) = (c.colliders.get(c.collider1), c.colliders.get(c.collider2)) else { return };
        // Which side is the ground, its sub-rectangle, and the normal pointing out of it.
        let (ground, sub, out, first) = match (co1.parent().is_none(), co2.parent().is_none()) {
            (true, false) => (co1, c.manifold.subshape1, *c.normal, true),
            (false, true) => (co2, c.manifold.subshape2, -*c.normal, false),
            _ => return,
        };
        let Some((pose, shape)) = ground.shape().as_compound().and_then(|k| k.shapes().get(sub as usize)) else { return };
        let Some(cuboid) = shape.as_cuboid() else { return };
        let (centre, half) = (ground.translation() + pose.translation, cuboid.half_extents);
        // The ground rectangles are axis-aligned: the face the normal leaves through is its dominant axis.
        let along_x = out.x.abs() >= out.y.abs();
        let h = self.pixel_m / 2.0;
        c.solver_contacts.retain(|sc| {
            let p = if first { sc.anchor1 } else { sc.anchor2 };
            // Across the face, half a pixel out, at the contact's place along it kept inside the rectangle.
            let q = if along_x {
                Vector::new(centre.x + half.x.copysign(out.x) + h.copysign(out.x), p.y.clamp(centre.y - half.y + h, centre.y + half.y - h))
            } else {
                Vector::new(p.x.clamp(centre.x - half.x + h, centre.x + half.x - h), centre.y + half.y.copysign(out.y) + h.copysign(out.y))
            };
            !self.ground(q.x, q.y)
        });
    }
}
