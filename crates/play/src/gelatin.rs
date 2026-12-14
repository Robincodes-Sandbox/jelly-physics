//! The elastic perimeter of a liquid-filled square (ADR 0130). Positions are world pixels, y up.

mod outline;
mod slosh;
pub use outline::{OUTLINE_POINTS, POINTS_PER_NODE, RimPoint, contour};
pub use slosh::{LiquidFlow, Slosh};

pub type Point = [f32; 2];
pub const NODES: usize = 8;
const REST: [Point; NODES] = [[-1., -1.], [0., -1.], [1., -1.], [1., 0.], [1., 1.], [0., 1.], [-1., 1.], [-1., 0.]];
const EDGES: [(usize, usize); 24] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 0),
    (0, 2),
    (2, 4),
    (4, 6),
    (6, 0),
    (1, 3),
    (3, 5),
    (5, 7),
    (7, 1),
    (0, 4),
    (2, 6),
    (1, 5),
    (3, 7),
    (0, 3),
    (2, 5),
    (4, 7),
    (6, 1),
];
const ITERATIONS: usize = 6;
// Effective XPBD compliances in s² with equal, normalized node inverse masses.
const EDGE_COMPLIANCE_S2: f32 = 0.00020;
const SHEAR_COMPLIANCE_S2: f32 = 0.0022;
const AREA_COMPLIANCE_S2: f32 = 0.0000007;
const DRIFT_DAMPING_PER_S: f32 = 2.3;
const SHAPE_DAMPING_PER_S: f32 = 0.9;
const SIDE_WEIGHTS: [f32; 3] = [0.16, 0.68, 0.16];
const SLIDE_PER_S: f32 = 14.0;
const MEMBRANE_RESTITUTION: f32 = 0.55;
const BOUNCE_MIN_SPEED_SHARE: f32 = 0.11;
// Effective compliance of a pair during impact. Calibrated on the offset stack drop.
const PAIR_COMPLIANCE_SCALE: f32 = 4.;
const TEAR_STRAIN: f32 = 0.35;
const SNAP_STRAIN: f32 = 0.67;
const MAX_AREA_LOSS: f32 = 0.23;
const DAMAGE_PER_S: f32 = 95.0;
const RECOVERY_PER_S: f32 = 2.5;
const SAMPLE_PX: f32 = 3.0;
const MAX_SWEEP_PX: f32 = 2.0;

#[derive(Clone, Copy)]
pub struct Contact {
    pub at: Point,
    pub incoming_px_s: Point,
    pub normal: Point,
    pub body: u32,
}

#[derive(Clone, Copy)]
pub struct Wall {
    pub compliant: bool,
    pub body: u32,
    pub grip: f32,
    pub restitution: f32,
    pub velocity_px_s: Point,
}

pub struct Membrane {
    pub points: [Point; NODES],
    pub velocity: [Point; NODES],
    pub half_px: f32,
    size_ratio: f32,
    pub damage: f32,
    pub strain: f32,
}

impl Membrane {
    pub fn square(centre: Point, half_px: f32, size_ratio: f32) -> Self {
        Self { points: REST.map(|p| add(centre, mul(p, half_px))), velocity: [[0.; 2]; NODES], half_px, size_ratio, damage: 0., strain: 0. }
    }

    pub fn area(&self) -> f32 {
        area(&self.points)
    }

    pub fn centre(&self) -> Point {
        average(&self.points)
    }

    pub fn side_velocity(&self, side: usize) -> Point {
        let start = side * 2;
        SIDE_WEIGHTS.into_iter().enumerate().fold([0.; 2], |sum, (i, share)| add(sum, mul(self.velocity[(start + i) % NODES], share)))
    }

    /// Resolves the side load into a force at midspan and smaller shares at both corners.
    pub fn side_kick(dv: &mut [Point; NODES], side: usize, change: Point) {
        let start = side * 2;
        for (i, share) in SIDE_WEIGHTS.into_iter().enumerate() {
            let j = (start + i) % NODES;
            dv[j] = add(dv[j], mul(change, share));
        }
    }

    /// Returns the edge that gives way. Each solver pass projects the perimeter against terrain;
    /// both vertices and points along long edges are swept, including the flat faces of the square.
    pub fn step(
        &mut self,
        dt_s: f32,
        gravity_px_s2: f32,
        max_speed_px_s: f32,
        dv_px_s: [Point; NODES],
        wall: impl Fn(Point) -> Option<Wall>,
        mut react: impl FnMut(Contact),
    ) -> Option<usize> {
        let before = self.points;
        let mut velocity = self.velocity;
        for (i, p) in self.points.iter_mut().enumerate() {
            velocity[i] = bounded(add(add(velocity[i], dv_px_s[i]), [0., -gravity_px_s2 * dt_s]), max_speed_px_s);
            *p = add(*p, mul(velocity[i], dt_s));
        }
        let incoming_centre = average(&velocity);
        let mut bulk_rebound: Option<(Point, f32, f32)> = None;
        let mut friction = [0.0f32; NODES];
        let mut normals = [[0.; 2]; NODES];
        let mut bounce = [0.0f32; NODES];
        let mut wall_velocity = [[0.; 2]; NODES];
        let mut edge_lambda = [0.; EDGES.len()];
        let mut area_lambda = 0.;
        let mut reported = [false; NODES];
        let mut blocked = 0;
        // A longer wall flexes more under transverse load, as a strip of the same thickness would.
        let wall_span = self.size_ratio.powi(3) / (dt_s * dt_s);
        let mut compliance_scale = 1.;
        for pass in 0..ITERATIONS {
            for (k, ((a, b), lambda)) in EDGES.into_iter().zip(&mut edge_lambda).enumerate() {
                let compliance = if k < NODES { EDGE_COMPLIANCE_S2 } else { SHEAR_COMPLIANCE_S2 };
                let edge = sub(self.points[b], self.points[a]);
                let len = length(edge);
                if len > 0.001 {
                    let rest = length(sub(REST[b], REST[a])) * self.half_px;
                    let alpha = compliance * wall_span * compliance_scale;
                    let correction = (rest - len - alpha * *lambda) / (2. + alpha);
                    *lambda += correction;
                    let d = mul(edge, correction / len);
                    self.points[a] = sub(self.points[a], d);
                    self.points[b] = add(self.points[b], d);
                }
            }
            self.restore_area(dt_s, &mut area_lambda);

            for (i, reported) in reported.iter_mut().enumerate() {
                for segment in 0..=outline::ARC_STEPS {
                    let a = outline::support(i, segment, 0.).at(&self.points);
                    let b = outline::support(i, segment, 1.).at(&self.points);
                    let samples = (length(sub(b, a)) / SAMPLE_PX).ceil().clamp(1., 48.) as usize;
                    for k in 0..samples {
                        let t = k as f32 / samples as f32;
                        // Sweep points on the same sampled arcs that are stamped into the matter grid.
                        let point = outline::support(i, segment, t);
                        let from = point.at(&before);
                        let to = point.at(&self.points);
                        let Some((rest, hit, normal, embedded)) = sweep(from, to, &wall) else { continue };
                        let restitution = dmath::sqrt(MEMBRANE_RESTITUTION * hit.restitution.max(0.));
                        let closing = -dot(sub(incoming_centre, hit.velocity_px_s), normal);
                        // Another membrane yields at the contact. Its nodes already exchange
                        // impulses below, so a rigid whole-body rebound would add energy twice.
                        if !embedded && closing > max_speed_px_s * BOUNCE_MIN_SPEED_SHARE {
                            if hit.compliant {
                                compliance_scale = PAIR_COMPLIANCE_SCALE;
                            } else if bulk_rebound.is_none_or(|(_, _, speed)| closing > speed) {
                                let target = dot(hit.velocity_px_s, normal) + closing * restitution;
                                bulk_rebound = Some((normal, target, closing));
                            }
                        }
                        if pass == ITERATIONS - 1 && segment == outline::ARC_STEPS / 2 && k == 0 && wall(rest).is_some() {
                            blocked += 1;
                        }
                        let displacement = sub(rest, to);
                        let vertices = point.vertices();
                        let weight: f32 = vertices.iter().map(|(_, share)| share * share).sum();
                        for (vertex, share) in vertices {
                            self.points[vertex] = add(self.points[vertex], mul(displacement, share / weight));
                            if share > 0.05 {
                                normals[vertex] = add(normals[vertex], mul(normal, share));
                                friction[vertex] = friction[vertex].max(hit.grip * share);
                                let incoming = dot(sub(velocity[vertex], hit.velocity_px_s), normal);
                                if !embedded && incoming < -max_speed_px_s * BOUNCE_MIN_SPEED_SHARE {
                                    let rebound = -incoming * restitution * share;
                                    if rebound > bounce[vertex] {
                                        bounce[vertex] = rebound;
                                        wall_velocity[vertex] = hit.velocity_px_s;
                                    }
                                }
                            }
                        }
                        if !embedded && hit.body != 0 && !*reported {
                            *reported = true;
                            react(Contact { at: rest, incoming_px_s: sub(point.at(&velocity), hit.velocity_px_s), normal, body: hit.body });
                        }
                    }
                }
            }
        }
        let travel = sub(self.centre(), average(&before));
        let correction = sub(bounded(travel, max_speed_px_s * dt_s + 0.75), travel);
        for p in &mut self.points {
            *p = add(*p, correction);
        }
        for i in 0..NODES {
            let normal = unit(normals[i]);
            let mut v = mul(sub(self.points[i], before[i]), 1.0 / dt_s);
            let vn = dot(v, normal);
            if bounce[i] > 0. {
                let target = dot(wall_velocity[i], normal) + bounce[i];
                v = add(v, mul(normal, (target - vn).max(0.)));
            }
            let tangent = sub(v, mul(normal, vn));
            v = sub(v, mul(tangent, (SLIDE_PER_S * friction[i] * dt_s).min(1.)));
            self.velocity[i] = bounded(v, max_speed_px_s);
        }
        let bulk = average(&self.velocity);
        let drift = mul(bulk, 1.0 / (1. + DRIFT_DAMPING_PER_S * dt_s));
        let shape_decay = 1.0 / (1. + SHAPE_DAMPING_PER_S * dt_s / self.size_ratio);
        for v in &mut self.velocity {
            *v = bounded(add(drift, mul(sub(*v, bulk), shape_decay)), max_speed_px_s);
        }
        // Position projection takes penetration out but also dissipates the centre's approach velocity.
        // Resolve the whole membrane's restitution once, preserving relative motion in its vertices.
        if let Some((normal, target, _)) = bulk_rebound {
            let change = mul(normal, (target - dot(average(&self.velocity), normal)).max(0.));
            for v in &mut self.velocity {
                *v = bounded(add(*v, change), max_speed_px_s);
            }
        }
        let (edge, strain) = (0..NODES)
            .map(|i| {
                let ext = length(sub(self.points[(i + 1) % NODES], self.points[i])) / self.half_px - 1.;
                (i, ext)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.));
        let area_loss = 1. - self.area() / (4. * self.half_px * self.half_px);
        self.strain = strain.max(area_loss).max(0.);
        let overload = (strain - TEAR_STRAIN).max(0.) + (area_loss - MAX_AREA_LOSS).max(0.) * 2.;
        self.damage = (self.damage + dt_s * (DAMAGE_PER_S * overload - RECOVERY_PER_S)).max(0.);
        (strain >= SNAP_STRAIN || area_loss > 0.5 || self.damage >= 1. || blocked >= NODES / 2).then_some(edge)
    }

    fn restore_area(&mut self, dt_s: f32, lambda: &mut f32) {
        let span = self.half_px * 2.;
        let delta = (self.area() - span * span) / span;
        let g: [Point; NODES] = std::array::from_fn(|i| {
            let across = sub(self.points[(i + 1) % NODES], self.points[(i + NODES - 1) % NODES]);
            mul([across[1], -across[0]], 0.5 / span)
        });
        let alpha = AREA_COMPLIANCE_S2 / (dt_s * dt_s);
        let change = (-delta - alpha * *lambda) / (g.iter().map(|&p| dot(p, p)).sum::<f32>() + alpha);
        for (p, gradient) in self.points.iter_mut().zip(g) {
            *p = add(*p, mul(gradient, change));
        }
        *lambda += change;
    }

    /// Advect a rest-space parcel with the membrane. The eight triangles share a common centre.
    pub fn map(&self, rest: Point) -> Point {
        let centre = self.centre();
        for (i, &a) in REST.iter().enumerate() {
            let j = (i + 1) % NODES;
            let det = cross(a, REST[j]);
            let u = cross(rest, REST[j]) / det;
            let v = cross(a, rest) / det;
            if u >= -0.0001 && v >= -0.0001 {
                return add(centre, add(mul(sub(self.points[i], centre), u), mul(sub(self.points[j], centre), v)));
            }
        }
        centre
    }
}

fn sweep(from: Point, to: Point, wall: &impl Fn(Point) -> Option<Wall>) -> Option<(Point, Wall, Point, bool)> {
    let path = sub(to, from);
    if let Some(hit) = wall(from) {
        let out = unit(path);
        for distance in [0.5, 1.0, MAX_SWEEP_PX] {
            for direction in [out, [0., 1.], [-1., 0.], [1., 0.], [0., -1.]] {
                let escape = add(from, mul(direction, distance));
                if wall(escape).is_none() {
                    // A sample a fraction of a pixel inside a shelf only needs that
                    // fraction back. A fixed half-pixel correction vents into velocity.
                    let (mut inside, mut outside) = (from, escape);
                    for _ in 0..6 {
                        let mid = mix(inside, outside, 0.5);
                        if wall(mid).is_some() {
                            inside = mid;
                        } else {
                            outside = mid;
                        }
                    }
                    return Some((outside, hit, direction, true));
                }
            }
        }
        return Some((from, hit, mul(out, -1.), true));
    }
    let steps = (length(path) / 0.7).ceil().clamp(1., 16.) as usize;
    let mut low = from;
    for k in 1..=steps {
        let mut high = mix(from, to, k as f32 / steps as f32);
        let Some(hit) = wall(high) else {
            low = high;
            continue;
        };
        for _ in 0..4 {
            let mid = mix(low, high, 0.5);
            if wall(mid).is_some() {
                high = mid;
            } else {
                low = mid;
            }
        }
        // Prefer the grid face normal, so a diagonal impact still keeps its tangential slip.
        let h = wall([high[0], low[1]]).is_some();
        let v = wall([low[0], high[1]]).is_some();
        let normal = match (h, v) {
            (true, false) => [-path[0].signum(), 0.],
            (false, true) => [0., -path[1].signum()],
            _ => mul(unit(path), -1.),
        };
        return Some((low, hit, normal, false));
    }
    None
}

pub fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: Point, scale: f32) -> Point {
    [a[0] * scale, a[1] * scale]
}
pub fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: Point, b: Point) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn length(a: Point) -> f32 {
    dmath::sqrt(dot(a, a))
}
pub fn unit(a: Point) -> Point {
    mul(a, 1. / length(a).max(0.0001))
}
pub fn mix(a: Point, b: Point, t: f32) -> Point {
    add(a, mul(sub(b, a), t))
}
pub fn average(points: &[Point; NODES]) -> Point {
    mul(points.iter().copied().fold([0.; 2], add), 1. / NODES as f32)
}

pub fn bounded(a: Point, most: f32) -> Point {
    if a.iter().all(|v| v.is_finite()) { mul(a, most / most.max(length(a))) } else { [0.; 2] }
}

fn area(points: &[Point; NODES]) -> f32 {
    let centre = points[0];
    (1..NODES - 1).map(|i| cross(sub(points[i], centre), sub(points[i + 1], centre))).sum::<f32>() * 0.5
}

use jp_base::dmath;
