//! Bodies on the GPU path (ADR 0041): the CPU's rigid step (rapier, `jp-bodies`) each tick, pushed by the matter
//! as the GPU last summed it, and the bodies then stamped into the GPU's terrain and picture for the tick to come.
//!
//! The push comes a tick or more late, and liquid moved by a body pushes back on it as hard as it was pushed: a body
//! lighter than the liquid it moves would ring and fly apart under that lag. So each wet body carries an estimate of
//! that liquid as added mass, which the forces act on but gravity does not, and the measured push gets back the part
//! that was the reaction to the body's own change of speed in the tick it was measured over: the part the forces
//! applied explain, not a stop against the ground, whose reaction the ground takes. An impact then shares its
//! momentum with the liquid, and the float and the terminal speed are as the pressure alone gives them.

use jp_gpu::{BodyStamp, Live};
use jp_sim::Sim;
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::PI;

/// Frames of stamped motion kept: the browser's force copy lands up to three behind.
const HISTORY: usize = 16;

/// What is kept per body.
struct Shape {
    colours: Vec<Option<[u8; 3]>>,
    /// Faces on its boundary, in cells; the liquid it carries fully wet and now, kg; its mass and inertia.
    faces: f32,
    full_kg: f32,
    carried_kg: f32,
    mass_kg: f32,
    inertia_kg_m2: f32,
    /// The steady push the liquid can give it: its weight in water and the arm, half the longest side, m.
    buoyant_n: f32,
    arm_m: f32,
}

/// A body's motion as stamped for one tick, and the acceleration and spin-up the forces applied in the step before
/// it asked for, gravity included.
#[derive(Clone, Copy)]
struct Motion {
    id: u32,
    v: [f32; 3],
    asked: [f32; 3],
}

#[derive(Default)]
pub struct Coupling {
    shapes: BTreeMap<u32, Shape>,
    stamped: VecDeque<(u64, Vec<Motion>)>,
    /// What the last tick applied, for looking at: frame, id, the push as measured, the reaction added back.
    pub applied: Vec<(u64, u32, [f32; 4], [f32; 3])>,
}

impl Coupling {
    /// Before a GPU tick of `dt_s`: the push read back so far, one rigid step, and the stamps.
    pub fn tick(&mut self, sim: &mut Sim, live: &mut Live, dt_s: f32) {
        let mut applied: BTreeMap<u32, [f32; 3]> = BTreeMap::new();
        self.applied.clear();
        // Each tick's push once, however late it lands; two landing together act together.
        for (frame, forces) in live.body_forces() {
            for (id, f) in forces {
                let (back, seen) = (self.reaction(frame, id, dt_s), self.motion(frame, id));
                let Some(shape) = self.shapes.get_mut(&id) else { continue };
                shape.carried_kg = shape.full_kg * (f[3] / shape.faces.max(1.0)).min(1.0);
                sim.bodies.set_added_mass(id, shape.carried_kg);
                if f == [0.0; 4] {
                    continue;
                }
                let (ma, ia) = (shape.carried_kg, shape.carried_kg * shape.inertia_kg_m2 / shape.mass_kg);
                if f.iter().any(|x| !x.is_finite()) {
                    continue;
                }
                let (Some((_, p)), Some(seen)) = (sim.bodies.get(id), seen) else { continue };
                let w = [f[0] + ma * back[0], f[1] + ma * back[1], f[2] + ia * back[2]];
                let w = shape.inelastic(w, seen.v, [p.vx_m_s, p.vy_m_s, p.spin_rad_s], dt_s);
                self.applied.push((frame, id, f, [ma * back[0], ma * back[1], ia * back[2]]));
                sim.bodies.add_wrench(id, [w[0], w[1]], w[2]);
                let sum = applied.entry(id).or_default();
                (0..3).for_each(|i| sum[i] += w[i]);
            }
        }
        sim.outflow_kg += sim.bodies.step(&sim.world, &sim.table, &sim.settings, dt_s);
        self.shapes.retain(|id, _| sim.bodies.get(*id).is_some());
        let rho = sim.table.id("water").and_then(|w| sim.table.get(w)).map_or(0.0, |m| m.density_kg_m3);
        let (s, share) = (sim.settings.pixel_size_m, sim.settings.bodies.added_mass_share);
        for (b, _) in sim.bodies.iter() {
            self.shapes.entry(b.id).or_insert_with(|| {
                let m = &b.mask;
                let colours = m.material.iter().zip(&m.seed).map(|(&mat, &seed)| {
                    sim.table.get(jp_materials::MaterialId(mat)).filter(|_| mat != 0).map(|t| jp_render::pixel_rgb(t, seed))
                });
                // A disc across the longest side, one pixel deep, as the mass is.
                let side = m.w.max(m.h) as f32 * s;
                let volume_m3 = m.material.iter().filter(|&&x| x != 0).count() as f32 * s * s * s;
                Shape {
                    colours: colours.collect(),
                    faces: boundary_px(m.w, m.h, &m.material) as f32 / 2.0,
                    full_kg: share * rho * PI * side * side / 4.0 * s,
                    carried_kg: 0.0,
                    mass_kg: b.mass.mass_kg as f32,
                    inertia_kg_m2: b.mass.inertia_kg_m2 as f32,
                    buoyant_n: rho * sim.settings.gravity_m_s2 * volume_m3,
                    arm_m: side / 2.0,
                }
            });
        }
        let g = sim.settings.gravity_m_s2;
        let mut motion = Vec::new();
        let stamps: Vec<BodyStamp> = sim
            .bodies
            .iter()
            .filter_map(|(b, p)| {
                let shape = self.shapes.get(&b.id)?;
                let k = 1.0 + shape.carried_kg / shape.mass_kg;
                let f = applied.get(&b.id).copied().unwrap_or_default();
                let asked = [f[0] / (shape.mass_kg * k), f[1] / (shape.mass_kg * k) - g / k, f[2] / (shape.inertia_kg_m2 * k)];
                motion.push(Motion { id: b.id, v: [p.vx_m_s, p.vy_m_s, p.spin_rad_s], asked });
                let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
                Some(BodyStamp {
                    id: b.id,
                    w: b.mask.w.max(0) as usize,
                    h: b.mask.h.max(0) as usize,
                    colours: &shape.colours,
                    origin_m: [p.x_m, p.y_m],
                    cos: p.cos,
                    sin: p.sin,
                    com_m: [p.x_m + cx * p.cos - cy * p.sin, p.y_m + cx * p.sin + cy * p.cos],
                    v_m_s: [p.vx_m_s, p.vy_m_s],
                    spin_rad_s: p.spin_rad_s,
                })
            })
            .collect();
        live.set_bodies(&stamps);
        self.stamped.push_back((live.frames() + 1, motion));
        if self.stamped.len() > HISTORY {
            self.stamped.pop_front();
        }
    }

    /// A body's motion as stamped for the tick of `frame`.
    fn motion(&self, frame: u64, id: u32) -> Option<Motion> {
        self.stamped.iter().find(|f| f.0 == frame)?.1.iter().find(|m| m.id == id).copied()
    }

    /// The acceleration and spin-up whose reaction the liquid put into the push measured over the tick of `frame`:
    /// the change of motion into that tick, each component as far as the forces applied asked for it.
    fn reaction(&self, frame: u64, id: u32, dt_s: f32) -> [f32; 3] {
        let at = |k: u64| self.motion(k, id);
        let (Some(now), Some(before)) = (at(frame), frame.checked_sub(1).and_then(at)) else { return [0.0; 3] };
        [0, 1, 2].map(|i| {
            let (real, asked) = ((now.v[i] - before.v[i]) / dt_s, now.asked[i]);
            if real * asked <= 0.0 { 0.0 } else { real.signum() * real.abs().min(asked.abs()) }
        })
    }
}

impl Shape {
    /// The push `w` limited as an impact with liquid is. Where it opposed the motion `seen` (x, y, spin) the liquid
    /// was pushed by in the tick measured, its impulse is at most what still stops that motion in the body's motion
    /// now, `v`, and the steady push, twice the body's weight in water, over a tick. The squeeze of a plank landing on
    /// a puddle is many times its stopping impulse, and lands after the floor has stopped it: applied whole, it threw
    /// the plank off at 84 m/s.
    fn inelastic(&self, w: [f32; 3], seen: [f32; 3], v: [f32; 3], dt_s: f32) -> [f32; 3] {
        let k = 1.0 + self.carried_kg / self.mass_kg;
        let mass = [self.mass_kg * k, self.mass_kg * k, self.inertia_kg_m2 * k];
        let steady = 2.0 * self.buoyant_n * dt_s;
        let steady = [steady, steady, steady * self.arm_m];
        [0, 1, 2].map(|c| {
            if w[c] * seen[c] > 0.0 {
                return w[c];
            }
            let against = (-v[c] * w[c].signum()).clamp(0.0, seen[c].abs());
            let room = against * mass[c] + steady[c];
            w[c].signum() * (w[c].abs() * dt_s).min(room) / dt_s
        })
    }
}

/// Pixel edges between matter and none in a `w` by `h` mask.
fn boundary_px(w: i32, h: i32, material: &[u16]) -> usize {
    let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && material[(y * w + x) as usize] != 0;
    let mut n = 0;
    for y in 0..h {
        for x in 0..w {
            if at(x, y) {
                n += [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dy)| !at(x + dx, y + dy)).count();
            }
        }
    }
    n
}
