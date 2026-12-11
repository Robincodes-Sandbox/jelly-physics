//! Shared terrain sweeps and finite-mass disc contacts (ADR 0127).

use super::shape::{cross, dot};
use super::{BlobSpec, Entity, LIMIT, Loads, Shape, Space, Surface, terrain};
use terrain::{Reaction, Terrain};

/// Inputs for one body in the fixed tick. The caller retains ownership of each actor.
pub struct BodyStep<'a> {
    pub entity: &'a mut Entity,
    pub spec: BlobSpec,
    pub loads: Loads,
}

// Alternating pair and terrain projections keep stacks from pushing their bottoms through the floor.
const PAIR_PASSES: usize = 4;
const SOCIAL_RANGE_RADII: f32 = 5.0;

pub fn step_cast(cast: &mut [Option<BodyStep<'_>>], space: Space, surface: impl Fn(i32, i32) -> Option<Surface>) {
    step_cast_with_reactions(cast, space, surface, |_| {});
}

pub fn step_cast_with_reactions(
    cast: &mut [Option<BodyStep<'_>>],
    space: Space,
    surface: impl Fn(i32, i32) -> Option<Surface>,
    mut react: impl FnMut(Reaction),
) {
    debug_assert!(cast.len() <= LIMIT);
    let mut poses = [None; LIMIT];
    for (s, pose) in cast.iter().zip(&mut poses) {
        *pose = s.as_ref().filter(|s| !s.entity.buried).map(|s| (s.entity.centre_px, s.spec.radius_px(space)));
    }
    let mut most_m_s = 0.0f32;
    let mut smallest_px = f32::INFINITY;
    let mut room_px = [0.0; LIMIT];
    for (i, s) in cast.iter_mut().enumerate().filter_map(|(i, s)| s.as_mut().map(|s| (i, s))) {
        let terrain = Terrain::new(s.spec, space, s.entity.angle_rad, &surface);
        if terrain.centre_blocked(s.entity.centre_px) {
            s.entity.buried = true;
            s.entity.velocity_m_s = [0.0; 2];
            s.entity.spin_rad_s = 0.0;
            s.entity.grounded = false;
            s.entity.swimming = false;
            s.entity.submerged_s = 0.0;
            continue;
        }
        s.entity.buried = false;
        steer_social(s, &poses, i, space);
        s.entity.prepare(s.spec, space, s.loads, &terrain);
        let [vx, vy] = s.entity.velocity_m_s;
        let arc_m_s = if s.spec.shape() == Shape::Circle { 0.0 } else { terrain.radius * space.pixel_m * s.entity.spin_rad_s.abs() };
        let speed = vx.hypot(vy) + arc_m_s;
        most_m_s = most_m_s.max(speed);
        smallest_px = smallest_px.min(terrain.radius);
        // Repay at most the planned motion and a one-cell contact error over the entire tick.
        room_px[i] = terrain::FOOTING_SHELL_PX + speed * space.dt_s / space.pixel_m;
    }
    // Each disc can cover half a cell, so a pair closes by at most about one cell in a step.
    let dt = space.dt_s;
    let reach_px = terrain::STEP_PX.min(smallest_px * 0.5);
    let steps = ((most_m_s * dt / space.pixel_m / reach_px).ceil() as usize).clamp(1, terrain::MAX_STEPS);
    let step_px_s_m = dt / (steps as f32 * space.pixel_m);
    for _ in 0..steps {
        for (s, room) in cast.iter_mut().zip(&mut room_px).filter_map(active) {
            for (p, v) in s.entity.centre_px.iter_mut().zip(s.entity.velocity_m_s) {
                *p += v * step_px_s_m;
            }
            if s.spec.shape() != Shape::Circle {
                let spin_limit = s.spec.max_speed(space) / s.spec.radius_m(space);
                let spin = s.entity.spin_rad_s.clamp(-spin_limit, spin_limit);
                s.entity.angle_rad = (s.entity.angle_rad + spin * step_px_s_m * space.pixel_m) % core::f32::consts::TAU;
            }
            Terrain::new(s.spec, space, s.entity.angle_rad, &surface).separate(s.entity, s.spec, space, room, &mut react);
        }
        for _ in 0..PAIR_PASSES {
            let contacts = solve_pairs(cast, space);
            if contacts == 0 {
                break;
            }
            for (i, (s, room)) in cast.iter_mut().zip(&mut room_px).enumerate() {
                if contacts & (1 << i) != 0
                    && let Some(s) = s
                {
                    Terrain::new(s.spec, space, s.entity.angle_rad, &surface).separate(s.entity, s.spec, space, room, &mut react);
                }
            }
        }
    }
    for s in cast.iter_mut().flatten().filter(|s| !s.entity.buried) {
        let terrain = Terrain::new(s.spec, space, s.entity.angle_rad, &surface);
        s.entity.finish(s.spec, space, &terrain);
    }
}

fn active<'a, 'body>((body, room): (&'a mut Option<BodyStep<'body>>, &'a mut f32)) -> Option<(&'a mut BodyStep<'body>, &'a mut f32)> {
    body.as_mut().filter(|s| !s.entity.buried).map(|s| (s, room))
}

fn steer_social(s: &mut BodyStep<'_>, poses: &[Option<([f32; 2], f32)>], own: usize, space: Space) {
    let social = s.spec.social();
    if social == 0.0 || !s.entity.grounded || s.loads.burning {
        return;
    }
    let [x, y] = s.entity.centre_px;
    let radius = s.spec.radius_px(space);
    let mut nearest = SOCIAL_RANGE_RADII * radius;
    for (i, pose) in poses.iter().enumerate() {
        let Some(([px, py], other_r)) = *pose else { continue };
        let dx = px - x;
        if i == own || (py - y).abs() > radius.max(other_r) || dx.abs() >= nearest || dx.abs() < f32::EPSILON {
            continue;
        }
        if social > 0.0 && dx.abs() < (radius + other_r) * 1.15 {
            continue;
        }
        nearest = dx.abs();
        s.entity.face = (dx * social).signum();
    }
}

fn solve_pairs(cast: &mut [Option<BodyStep<'_>>], space: Space) -> u32 {
    let mut contacts = 0;
    for i in 0..cast.len() {
        let (left, right) = cast.split_at_mut(i + 1);
        let Some(a) = left[i].as_mut().filter(|s| !s.entity.buried) else { continue };
        for (j, b) in right.iter_mut().enumerate() {
            if let Some(b) = b.as_mut().filter(|s| !s.entity.buried)
                && separate_pair(a, b, space)
            {
                contacts |= (1 << i) | (1 << (i + j + 1));
            }
        }
    }
    contacts
}

fn separate_pair<'a>(a: &mut BodyStep<'a>, b: &mut BodyStep<'a>, space: Space) -> bool {
    let ar = a.spec.radius_px(space);
    let br = b.spec.radius_px(space);
    let offset = [b.entity.centre_px[0] - a.entity.centre_px[0], b.entity.centre_px[1] - a.entity.centre_px[1]];
    let d2 = dot(offset, offset);
    let sum = ar + br;
    if d2 >= sum * sum {
        return false;
    }
    let (n, overlap, arms_px) = if a.spec.shape() == Shape::Circle && b.spec.shape() == Shape::Circle {
        let distance = jp_base::dmath::sqrt(d2);
        let n = if distance > f32::EPSILON { offset.map(|v| v / distance) } else { [1.0, 0.0] };
        (n, sum - distance, [n.map(|v| ar * v), n.map(|v| -br * v)])
    } else {
        let first = a.spec.shape().outline(ar, a.entity.angle_rad);
        let second = b.spec.shape().outline(br, b.entity.angle_rad);
        let Some((n, depth)) = first.meeting(&second, offset, |_| true) else { return false };
        (n, depth, [first.support(n), second.support(n.map(|v| -v))])
    };
    let arms = arms_px.map(|arm| arm.map(|v| v * space.pixel_m));
    let velocity = |entity: &Entity, [x, y]: [f32; 2]| [entity.velocity_m_s[0] - y * entity.spin_rad_s, entity.velocity_m_s[1] + x * entity.spin_rad_s];
    let av = velocity(a.entity, arms[0]);
    let bv = velocity(b.entity, arms[1]);
    let relative = [bv[0] - av[0], bv[1] - av[1]];
    let inv = [1.0 / a.spec.mass_kg(space), 1.0 / b.spec.mass_kg(space)];
    let depth = overlap / (inv[0] + inv[1]);
    for (i, normal) in n.into_iter().enumerate() {
        a.entity.centre_px[i] -= depth * inv[0] * normal;
        b.entity.centre_px[i] += depth * inv[1] * normal;
    }
    let closing = -dot(relative, n);
    if closing > 0.0 {
        exchange(a, b, space, relative, n, inv, arms);
    }
    let rest_m_s = space.gravity_m_s2 * space.dt_s;
    if closing.abs() <= rest_m_s {
        a.entity.grounded |= n[1] < -0.5;
        b.entity.grounded |= n[1] > 0.5;
    }
    true
}

fn exchange<'a>(a: &mut BodyStep<'a>, b: &mut BodyStep<'a>, space: Space, v: [f32; 2], n: [f32; 2], inv: [f32; 2], arms: [[f32; 2]; 2]) {
    let closing = -dot(v, n);
    let restitution = if closing > space.gravity_m_s2 * space.dt_s { jp_base::dmath::sqrt(a.spec.restitution * b.spec.restitution) } else { 0.0 };
    let t = [-n[1], n[0]];
    let ai = 1.0 / a.spec.inertia_kg_m2(space);
    let bi = 1.0 / b.spec.inertia_kg_m2(space);
    let [an, bn] = arms.map(|arm| cross(arm, n));
    let [at, bt] = arms.map(|arm| cross(arm, t));
    let normal = closing * (1.0 + restitution) / (inv[0] + inv[1] + an * an * ai + bn * bn * bi);
    let slip = dot(v, t) + normal * (an * at * ai + bn * bt * bi);
    let grip = jp_base::dmath::sqrt(a.spec.friction * b.spec.friction) * normal;
    let tangent = (-slip / (inv[0] + inv[1] + at * at * ai + bt * bt * bi)).clamp(-grip, grip);
    for i in 0..2 {
        let j = normal * n[i] + tangent * t[i];
        a.entity.velocity_m_s[i] -= inv[0] * j;
        b.entity.velocity_m_s[i] += inv[1] * j;
    }
    a.entity.spin_rad_s -= (an * normal + at * tangent) * ai;
    b.entity.spin_rad_s += (bn * normal + bt * tangent) * bi;
    for (body, outward) in [(a, [-n[0], -n[1]]), (b, n)] {
        let reference = body.spec.hop_speed(space).max(f32::EPSILON);
        body.entity.compress((closing / reference).min(1.0) * body.spec.squash_limit, outward);
    }
}
