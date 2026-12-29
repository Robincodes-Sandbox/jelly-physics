//! What the contact solver holds after a step, for the stability bench: how deep contacts are and how many there are.

use crate::Bodies;

/// The contacts of one step: the deepest overlap in metres, between two bodies and between a body and the ground,
/// and the collider pairs, manifolds and points that touch.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contacts {
    pub body_m: f32,
    pub ground_m: f32,
    pub pairs: usize,
    pub manifolds: usize,
    pub points: usize,
}

impl Bodies {
    pub fn contacts(&self) -> Contacts {
        let mut out = Contacts::default();
        for pair in self.world.narrow_phase.contact_pairs() {
            let before = out.manifolds;
            for m in &pair.manifolds {
                let deep = m.points.iter().map(|p| -p.dist).fold(0.0f32, f32::max);
                let side = if m.data.rigid_body1.is_some() && m.data.rigid_body2.is_some() { &mut out.body_m } else { &mut out.ground_m };
                *side = side.max(deep);
                let n = m.points.iter().filter(|p| p.dist <= 0.0).count();
                out.points += n;
                out.manifolds += usize::from(n > 0);
            }
            out.pairs += usize::from(out.manifolds > before);
        }
        out
    }

    /// Rectangles a body's contact shape is made of, summed over its materials.
    pub fn rects_of(&self, id: u32) -> usize {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return 0 };
        let Some(rb) = self.world.bodies.get(b.handle) else { return 0 };
        rb.colliders().iter().filter_map(|c| self.world.colliders.get(*c)?.shape().as_compound().map(|k| k.shapes().len())).sum()
    }
}
