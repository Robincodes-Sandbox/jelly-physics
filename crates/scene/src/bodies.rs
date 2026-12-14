//! Bodies on the GPU path (ADR 0041, 0042): the CPU's rigid step (rapier, `jp-bodies`) each tick, pushed by the
//! matter as the GPU solved it, and the bodies then stamped into the GPU's terrain and picture for the tick to come.
//!
//! Each body's velocity is an unknown of the GPU's pressure solve, which hands back the push it gave each body over a
//! tick. That push lands here a tick or more late; each is applied once, as the change of velocity it was on the GPU,
//! made over the coming rigid step as a force so that it holds against gravity substep by substep, and the body moved
//! by what that change would have moved it since it was due. The GPU meanwhile adds the pushes this side has not
//! applied yet to the velocity it is handed (`couple.wgsl`), so both sides see one motion.
//!
//! A contact pushes only as hard as it must. Had a late push come in time, a contact in the steps since would have
//! pushed that much less the same way: a plank stopped by the floor before the water's stopping push lands is not
//! stopped twice. So a late push adds only what is left of it past the contacts' push the same way since it was due,
//! and uses that up.

use jp_gpu::{BodyForces, BodyStamp, Live};
use jp_sim::Sim;
use std::collections::{BTreeMap, VecDeque};

/// Steps of contact push kept a body: the browser's push lands up to three ticks late, a lost copy more.
const HISTORY: usize = 8;
/// Leave room for a contact to turn translation into spin below the 30 m/s viewer guard.
const RIM_M_S: f32 = 18.0;

/// What is kept per body.
struct Shape {
    colours: Vec<Option<[u8; 3]>>,
    mass_kg: f32,
    inertia_kg_m2: f32,
    /// The body's edit count the colours were drawn at (`jp_bodies::Body::edits`).
    edits: u32,
    /// What each recent rigid step changed of its velocity x, y and spin past gravity and the matter's push, by the
    /// frame the step ran before, less what late pushes have used.
    contact: VecDeque<(u64, [f32; 3])>,
}

#[derive(Default)]
pub struct Coupling {
    shapes: BTreeMap<u32, Shape>,
    /// What the last tick applied, for looking at: frame, id, the push as measured (force x, y, torque, wet faces),
    /// and the change of velocity x, y and spin it made.
    pub applied: Vec<(u64, u32, [f32; 4], [f32; 3])>,
    /// The matter's push on each puppet as measured, N s, with the tick it was measured in, kept until its owner takes
    /// it (a figure, #300, splits each by the pose it was measured on): to the solver a puppet is driven, so the push is
    /// not applied here.
    pub puppet_ns: BTreeMap<u32, Vec<(u64, [f32; 2])>>,
}

impl Coupling {
    /// Before a GPU tick of `dt_s`: the push read back so far, one rigid step, and the stamps.
    pub fn tick(&mut self, sim: &mut Sim, live: &mut Live, dt_s: f32) {
        let forces = live.body_forces();
        self.tick_with_forces(sim, live, dt_s, forces);
    }

    /// Advance rigid bodies and stamp their poses after the owners of finite-mobility puppets have consumed this copy.
    pub fn tick_with_forces(&mut self, sim: &mut Sim, live: &mut Live, dt_s: f32, forces: Vec<BodyForces>) {
        self.applied.clear();
        // The coming tick's step is the first that sees a push that lands now; one from tick `frame` was due in the
        // step after it, live.frames() - frame ticks ago.
        let last = live.frames();
        let mut pushes: Vec<(u32, [f32; 2])> = Vec::new();
        // The pushes made inside the coming step, kept out of what it says the contacts did.
        let mut pushed: BTreeMap<u32, [f32; 3]> = BTreeMap::new();
        let mut remaining = BTreeMap::<u32, (f32, f32)>::new();
        let pixel = sim.settings.pixel_size_m;
        for (frame, forces) in forces {
            let late_s = last.saturating_sub(frame) as f32 * dt_s;
            for (id, f) in forces {
                pushes.retain(|p| p.0 != id);
                pushes.push((id, [f[0], f[1]]));
                if sim.bodies.is_puppet(id) && sim.bodies.puppet_matter(id).is_none() && f[0].is_finite() && f[1].is_finite() {
                    self.puppet_ns.entry(id).or_default().push((frame, [f[0] * dt_s, f[1] * dt_s]));
                }
                let Some(shape) = self.shapes.get_mut(&id) else { continue };
                if shape.mass_kg <= 0.0 {
                    continue;
                }
                if f[..3] == [0.0; 3] || f.iter().any(|x| !x.is_finite()) {
                    continue;
                }
                // A tank's hull stands for the whole tank (stamps below): its push is over the whole mass, about its centre.
                let (kg, ikg) = sim.bodies.matter_mass(id).map_or((shape.mass_kg, shape.inertia_kg_m2), |w| (w.0 as f32, w.1 as f32));
                let mut dv = [f[0] * dt_s / kg, f[1] * dt_s / kg, f[2] * dt_s / ikg];
                for (_, c) in shape.contact.iter_mut().filter(|c| c.0 > frame) {
                    for i in 0..3 {
                        if dv[i] * c[i] > 0.0 {
                            let used = dv[i].abs().min(c[i].abs());
                            (dv[i], c[i]) = (dv[i] - used * dv[i].signum(), c[i] - used * c[i].signum());
                        }
                    }
                }
                // A delayed readback can contain several pushes and can predate a fracture. Limit the
                // accumulated change at the current rim and sweep at most two pixels of catch-up per tick.
                let Some((body, pose)) = sim.bodies.get(id) else { continue };
                let rim = body.mask.w.max(body.mask.h) as f32 * pixel;
                let change = dv[0].hypot(dv[1]) + dv[2].abs() * rim;
                if !change.is_finite() {
                    continue;
                }
                let (speed, distance) = remaining.entry(id).or_insert(((4.0 * pixel / dt_s).min(6.0), 2.0 * pixel));
                let before = pose.vx_m_s.hypot(pose.vy_m_s) + pose.spin_rad_s.abs() * rim;
                let after = (pose.vx_m_s + dv[0]).hypot(pose.vy_m_s + dv[1]) + (pose.spin_rad_s + dv[2]).abs() * rim;
                let mut accepted = change.min(*speed);
                if after > RIM_M_S && after > before {
                    accepted = accepted.min(change * (RIM_M_S - before).max(0.0) / (after - before));
                }
                if change > accepted {
                    dv = dv.map(|v| v * (accepted / change));
                }
                *speed -= accepted;
                let late_s = if accepted > 0.0 { late_s.min(*distance / accepted) } else { 0.0 };
                *distance = (*distance - late_s * accepted).max(0.0);
                for (part, d) in parts_push(sim, id, dv) {
                    sim.bodies.kick(part, [d[0], d[1]], d[2], late_s, dt_s);
                    let sum = pushed.entry(part).or_default();
                    (0..3).for_each(|i| sum[i] += d[i]);
                }
                self.applied.push((frame, id, f, dv));
            }
        }
        if dt_s > 0.0 {
            if !sim.bodies.vehicles().is_empty() {
                loose_ground(sim, live, &pushes, dt_s);
            }
            let before: BTreeMap<u32, [f32; 3]> = sim.bodies.iter().map(|(b, p)| (b.id, [p.vx_m_s, p.vy_m_s, p.spin_rad_s])).collect();
            sim.outflow_kg += sim.bodies.step(&sim.world, &sim.table, &sim.settings, dt_s);
            sim.bodies.limit_rim_speed(pixel, RIM_M_S);
            let fall = sim.settings.gravity_m_s2 * dt_s;
            for (b, p) in sim.bodies.iter() {
                let (Some(v0), Some(shape)) = (before.get(&b.id), self.shapes.get_mut(&b.id)) else { continue };
                let k = pushed.get(&b.id).copied().unwrap_or_default();
                shape.contact.push_back((last + 1, [p.vx_m_s - v0[0] - k[0], p.vy_m_s - v0[1] + fall - k[1], p.spin_rad_s - v0[2] - k[2]]));
                if shape.contact.len() > HISTORY {
                    shape.contact.pop_front();
                }
            }
        }
        self.shapes.retain(|id, _| sim.bodies.get(*id).is_some());
        self.puppet_ns.retain(|id, _| sim.bodies.is_puppet(*id));
        for (b, _) in sim.bodies.iter() {
            if self.shapes.get(&b.id).is_some_and(|shape| shape.edits == b.edits) {
                continue;
            }
            let m = &b.mask;
            let colours: Vec<Option<[u8; 3]>> = match sim.bodies.puppet_colours(b.id) {
                Some(own) => own.to_vec(),
                None => m
                    .material
                    .iter()
                    .zip(&m.seed)
                    .map(|(&mat, &seed)| sim.table.get(jp_materials::MaterialId(mat)).filter(|_| mat != 0).map(|t| jp_render::pixel_rgb(t, seed)))
                    .collect(),
            };
            // A driven body is infinitely heavy to the matter: no mass, no inertia, and the push is not applied.
            let (mass_kg, inertia_kg_m2) = if b.driven() { (0.0, 0.0) } else { (b.mass.mass_kg as f32, b.mass.inertia_kg_m2 as f32) };
            // An edited body keeps its contact history: it is the same body, less what left it.
            let contact = self.shapes.remove(&b.id).map(|shape| shape.contact).unwrap_or_default();
            self.shapes.insert(b.id, Shape { colours, mass_kg, inertia_kg_m2, edits: b.edits, contact });
        }
        let stamps: Vec<BodyStamp> = sim
            .bodies
            .iter()
            .filter(|(b, _)| sim.bodies.mask_visible(b.id))
            .filter_map(|(b, p)| {
                let shape = self.shapes.get(&b.id)?;
                let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
                let com_m = [p.x_m + cx * p.cos - cy * p.sin, p.y_m + cx * p.sin + cy * p.cos];
                // A tank's hull is seen as the whole tank its footprint bears (jp-bodies footprint.rs), moving with the
                // hull; its push moves the whole tank (parts_push).
                let (mass_kg, inertia_kg_m2, com_m, v_m_s) = match sim.bodies.matter_mass(b.id) {
                    Some((m, i, c)) if shape.mass_kg > 0.0 => {
                        let r = [c[0] - com_m[0], c[1] - com_m[1]];
                        (m as f32, i as f32, c, [p.vx_m_s - p.spin_rad_s * r[1], p.vy_m_s + p.spin_rad_s * r[0]])
                    }
                    _ => (shape.mass_kg, shape.inertia_kg_m2, com_m, sim.bodies.puppet_velocity(b.id).unwrap_or([p.vx_m_s, p.vy_m_s])),
                };
                let (mass_kg, inertia_kg_m2, spin_rad_s) =
                    sim.bodies.puppet_matter(b.id).map_or((mass_kg, inertia_kg_m2, p.spin_rad_s), |q| (q.mass_kg, q.inertia_kg_m2, q.spin_rad_s));
                Some(BodyStamp {
                    id: b.id,
                    revision: b.edits,
                    fixed: sim.bodies.pinned_fixed(b.id),
                    pivot_m: sim.bodies.pivot_m(b.id),
                    grain_grip: sim.bodies.puppet_matter(b.id).is_some(),
                    depth: sim.bodies.puppet_matter(b.id).map(|p| p.depth).unwrap_or_default(),
                    gelatin_slot: sim.bodies.gelatin_slot(b.id),
                    w: b.mask.w.max(0) as usize,
                    h: b.mask.h.max(0) as usize,
                    colours: &shape.colours,
                    origin_m: [p.x_m, p.y_m],
                    cos: p.cos,
                    sin: p.sin,
                    com_m,
                    v_m_s,
                    spin_rad_s,
                    mass_kg,
                    inertia_kg_m2,
                })
            })
            .collect();
        live.set_bodies(&stamps);
    }
}

/// Vehicles on loose ground (pixel-game-4#223): the tracks' traction from the matter's push on each station, and its
/// reaction into the grains under the shoes.
fn loose_ground(sim: &mut Sim, live: &mut Live, pushes: &[(u32, [f32; 2])], dt_s: f32) {
    let s = sim.settings.pixel_size_m;
    let grain = sim.table.id("sand").and_then(|m| sim.table.get(m)).map_or(1600.0, |r| r.density_kg_m3);
    let reactions = sim.bodies.loose_ground(pushes, dt_s, s, grain);
    // The bearing lock holds the sand under the shoes as ground (ADR 0119): the earth takes the tracks' shear there
    // as it takes the weight, through the held faces. Kicked, the held layer passed FREE, came loose under the tank
    // and was dug out (10 s of driving sank x2.5 17 cm, x10 26 cm with a 5 m/s dash on entry; 0.9 mm and 3.6 cm
    // without the kick; the footprint's kick alone held back, the wheels' still bucked the tank at x2.5).
    if sim.settings.matter.bearing_lock {
        return;
    }
    react(live, s, &reactions);
}

/// Reactions into the loose matter on `s` m pixels: a vehicle's shoes' or a figure's feet's (#300).
pub fn react(live: &mut Live, s: f32, reactions: &[jp_sim::Reaction]) {
    for r in reactions {
        let [x0, y0, x1, y1] = r.rect_m.map(|m| m / s);
        live.impulse(x0.floor() as i32, y0.floor() as i32, x1.ceil() as i32, y1.ceil() as i32, r.dv_m_s[0], r.dv_m_s[1], 0);
    }
}

/// A push `dv` [m/s, m/s, rad/s] on what the matter sees as `id`, per body it moves: a tank's hull moves its whole
/// tank as one about the tank's centre, each part by the push at its own centre; any other body just itself.
fn parts_push(sim: &Sim, id: u32, dv: [f32; 3]) -> Vec<(u32, [f32; 3])> {
    let (Some((_, _, c)), Some(parts)) = (sim.bodies.matter_mass(id), sim.bodies.matter_parts(id)) else { return vec![(id, dv)] };
    parts.iter().map(|(p, q, _)| (*p, [dv[0] - dv[2] * (q[1] - c[1]), dv[1] + dv[2] * (q[0] - c[0]), dv[2]])).collect()
}
