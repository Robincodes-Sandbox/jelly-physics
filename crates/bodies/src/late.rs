//! Where a late push moves a body (pixel-game-4#219). `Bodies::kick` moves a body by what a push due `late_s` ago
//! would have moved it since; set as a pose, that move ignored the ground, and a body at rest on a thin floor kicked
//! down a few pixels late landed inside it, was pushed out through the bottom and was removed as outflow. The move is
//! now swept against the fixed colliders and stops a skin short of the first face it would enter. A hit on a face
//! with ground behind it (a seam between two ground rectangles, which a body sliding along the floor meets) does not
//! stop it unless the whole move would also end deeper in the ground. The turn is kept unless it alone goes deeper.

use rapier2d::parry::query::ShapeCastOptions;
use rapier2d::prelude::*;

/// Each of the body's colliders, its shape and its pose relative to the body.
fn parts(world: &PhysicsWorld, h: RigidBodyHandle) -> Vec<(ColliderHandle, Pose)> {
    let Some(rb) = world.bodies.get(h) else { return Vec::new() };
    rb.colliders().iter().filter_map(|c| world.colliders.get(*c).map(|co| (*c, co.position_wrt_parent().copied().unwrap_or(Pose::IDENTITY)))).collect()
}

/// How deep the body at `pose` is in the ground: the deepest overlap of any of its colliders with a fixed one, 0
/// where none overlaps.
fn depth(world: &PhysicsWorld, parts: &[(ColliderHandle, Pose)], pose: Pose) -> f32 {
    let q = world.query_pipeline_with_filter(QueryFilter::only_fixed());
    let d = world.narrow_phase.query_dispatcher();
    let mut deepest = 0.0f32;
    for (c, rel) in parts {
        let Some(co) = world.colliders.get(*c) else { continue };
        let at = pose * *rel;
        for (_, g) in q.intersect_shape(at, co.shape()) {
            if let Ok(Some(k)) = d.contact(&at.inv_mul(g.position()), co.shape(), g.shape(), 0.0) {
                deepest = deepest.max(-k.dist);
            }
        }
    }
    deepest
}

/// The body's pose after the late move: from `from`, turned to `turned` (about the centre of mass), then moved by `d`.
pub(crate) fn late_pose(world: &PhysicsWorld, h: RigidBodyHandle, from: Pose, turned: Pose, d: Vector, skin: f32) -> Pose {
    let parts = parts(world, h);
    if parts.is_empty() {
        return Pose::from_parts(turned.translation + d, turned.rotation);
    }
    let base = depth(world, &parts, from);
    let start = if depth(world, &parts, turned) > base + skin { from } else { turned };
    let end = Pose::from_parts(start.translation + d, start.rotation);
    let len = d.length();
    if len <= skin {
        return end;
    }
    let q = world.query_pipeline_with_filter(QueryFilter::only_fixed());
    let opts = ShapeCastOptions { max_time_of_impact: 1.0, target_distance: 0.0, stop_at_penetration: false, compute_impact_geometry_on_penetration: true };
    let mut first: Option<ShapeCastHit> = None;
    for (c, rel) in &parts {
        let Some(co) = world.colliders.get(*c) else { continue };
        if let Some((_, hit)) = q.cast_shape(&(start * *rel), d, co.shape(), opts)
            && first.is_none_or(|f| hit.time_of_impact < f.time_of_impact)
        {
            first = Some(hit);
        }
    }
    let Some(hit) = first else { return end };
    // Ground across the face: the hit is a seam, and only a move that ends deeper in the ground stops at it.
    let behind = q.intersect_point(hit.witness1 + hit.normal1 * skin).next().is_some();
    if behind && depth(world, &parts, end) <= base + skin {
        return end;
    }
    let t = ((hit.time_of_impact * len - skin) / len).clamp(0.0, 1.0);
    Pose::from_parts(start.translation + d * t, start.rotation)
}
