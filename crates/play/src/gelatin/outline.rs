//! Arc supports shared by the contact, matter and picture boundaries (ADR 0130).
use super::{NODES, Point, add, mul, sub, unit};

pub const ARC_STEPS: usize = 6;
pub const POINTS_PER_NODE: usize = ARC_STEPS + 1;
pub const OUTLINE_POINTS: usize = NODES * POINTS_PER_NODE;

#[derive(Clone, Copy)]
pub struct RimPoint {
    pub at: Point,
    pub normal: Point,
}

#[derive(Clone, Copy)]
pub(super) struct Support {
    node: usize,
    weights: [f32; 3],
}

impl Support {
    pub(super) fn vertices(self) -> [(usize, f32); 3] {
        std::array::from_fn(|i| ((self.node + NODES - 1 + i) % NODES, self.weights[i]))
    }

    pub(super) fn at(self, points: &[Point; NODES]) -> Point {
        self.vertices().into_iter().fold([0.; 2], |sum, (i, w)| add(sum, mul(points[i], w)))
    }
}

// Fractions of a half-side trimmed at the corner and at the midpoint. Leave a short straight section between arcs.
const CORNER_TRIM: f32 = 0.30;
const MIDPOINT_TRIM: f32 = 0.62;
const MIDPOINT_TANGENT: f32 = 0.92;

fn trim(node: usize) -> f32 {
    if node.is_multiple_of(2) { CORNER_TRIM } else { MIDPOINT_TRIM }
}

// Two Hermite spans through the loaded midpoint with the same tangent there. The other tangents
// follow the straight wall sections. Returning weights lets a contact on the curve move the same controls.
fn mid_weights(t: f32, tangent: bool) -> [f32; 3] {
    let right = t > 0.5;
    let u = 2. * if right { 1. - t } else { t };
    let a = MIDPOINT_TRIM;
    let mut weights = if tangent {
        let h00 = 6. * u * (u - 1.);
        let h10 = (3. * u - 4.) * u + 1.;
        let h11 = (3. * u - 2.) * u;
        let prev = a * (h00 - h10 - MIDPOINT_TANGENT * h11);
        let next = MIDPOINT_TANGENT * a * h11;
        [prev, -prev - next, next]
    } else {
        let h00 = (1. + 2. * u) * (1. - u).powi(2);
        let h10 = u * (1. - u).powi(2);
        let h11 = u * u * (u - 1.);
        let prev = a * (h00 - h10 - MIDPOINT_TANGENT * h11);
        let next = MIDPOINT_TANGENT * a * h11;
        [prev, 1. - prev - next, next]
    };
    if right {
        weights.swap(0, 2);
        if tangent {
            weights = weights.map(|w| -w);
        }
    }
    weights
}

pub(super) fn support(node: usize, segment: usize, t: f32) -> Support {
    let weights = if segment == ARC_STEPS {
        let a = trim(node);
        let b = 1. - trim((node + 1) % NODES);
        let q = a + (b - a) * t;
        [0., 1. - q, q]
    } else {
        let t = (segment as f32 + t) / ARC_STEPS as f32;
        if node.is_multiple_of(2) {
            let prev = CORNER_TRIM * (1. - t).powi(2);
            let next = CORNER_TRIM * t * t;
            [prev, 1. - prev - next, next]
        } else {
            mid_weights(t, false)
        }
    };
    Support { node, weights }
}

/// Quadratic corners and interpolating midspan curves, joined tangentially to the straight wall sections.
pub fn contour(points: &[Point; NODES]) -> [RimPoint; OUTLINE_POINTS] {
    std::array::from_fn(|i| {
        let node = i / POINTS_PER_NODE;
        let segment = i % POINTS_PER_NODE;
        let t = segment as f32 / ARC_STEPS as f32;
        let here = points[node];
        let incoming = sub(here, points[(node + NODES - 1) % NODES]);
        let outgoing = sub(points[(node + 1) % NODES], here);
        let tangent =
            if node.is_multiple_of(2) { add(mul(incoming, 1. - t), mul(outgoing, t)) } else { Support { node, weights: mid_weights(t, true) }.at(points) };
        let at = support(node, segment, 0.).at(points);
        RimPoint { at, normal: unit([tangent[1], -tangent[0]]) }
    })
}
