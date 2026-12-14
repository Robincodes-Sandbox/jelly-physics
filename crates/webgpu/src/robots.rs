//! Workshop robots share the player's terrain query and the world's moving masks.
use crate::GpuView;
use jp_bodies::{Mask, PuppetMatter};
use jp_gpu::BodyForces;
use jp_play::{
    robots::{Environment, LIMIT, Robot},
    runner::{MAX_SPEED, spray_damage},
};
use wasm_bindgen::prelude::*;

pub(crate) struct Enemy {
    pub id: u32,
    pub hits: u8,
    pub state: Robot,
}

fn raster(r: &Robot, d: i32, backing: u16) -> (Mask, Vec<Option<[u8; 3]>>) {
    let [w, h] = r.size().map(|n| n * d);
    let colours: Vec<_> = (0..w * h).map(|i| r.pixel((i % w) / d, (i / w) / d)).collect();
    let material = colours.iter().map(|c| if c.is_some() { backing } else { 0 }).collect();
    (Mask { w, h, material, seed: vec![0; colours.len()], units: None }, colours)
}

impl GpuView {
    pub(crate) fn put_robot(&mut self, state: Robot) -> Option<u32> {
        if self.robots.len() >= LIMIT {
            return None;
        }
        let s = self.sim.settings.pixel_size_m;
        let d = self.play_density();
        let kg = state.mass(d, s);
        let (mask, colours) = raster(&state, d, self.sim.table.id("wood")?.0);
        let id = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, state.origin(d).map(|v| v * s), kg * MAX_SPEED)?;
        self.sim.bodies.expose_surface(id);
        self.sim.bodies.set_puppet_matter(
            id,
            PuppetMatter { depth: jp_materials::BodyDepth::HalfWide, mass_kg: kg, inertia_kg_m2: kg * (7. * d as f32 * s).powi(2), spin_rad_s: 0. },
        );
        self.sim.bodies.set_puppet_velocity(&self.sim.settings, id, state.v);
        self.robots.push(Enemy { id, state, hits: 0 });
        Some(id)
    }

    pub(crate) fn step_robots(&mut self, forces: &[BodyForces]) {
        if self.robots.is_empty() {
            return;
        }
        let s = self.sim.settings.pixel_size_m;
        let dt = self.tick_s;
        let d = self.play_density();
        let Some(wood) = self.sim.table.id("wood") else { return };
        let env = Environment {
            d,
            s,
            dt,
            gravity: self.sim.settings.gravity_m_s2,
            player: self.player.as_ref().filter(|p| p.state.health > 0.).map(|p| (p.id, p.state.at)),
            bounds: [self.sensed.w, self.sensed.h],
        };
        let spraying = self.player_stream().is_some();
        let mut group = std::mem::take(&mut self.robots);
        group.retain_mut(|e| {
            let id = e.id;
            let Some(mut j) = self.sim.bodies.take_puppet(id) else { return false };
            let r = &mut e.state;
            let last = (r.pose(), r.origin(d));
            let knock = j[0].hypot(j[1]) / r.mass(d, s);
            // Keep the solver load separate from rigid contact to avoid counting either twice.
            let hits = std::mem::take(&mut e.hits);
            r.hurt(if hits > 0 { 32. * f32::from(hits) } else { (knock - 2.5).max(0.) * 9. });
            let before = j;
            for (_, rows) in forces {
                if let Some((_, f)) = rows.iter().find(|(k, _)| *k == id)
                    && f[0].is_finite()
                    && f[1].is_finite()
                {
                    j[0] += dt * f[0];
                    j[1] += dt * f[1];
                }
            }
            if spraying {
                r.hurt(spray_damage((j[0] - before[0]).hypot(j[1] - before[1]) / r.mass(d, s)));
            }
            let hit = r.step(&env, j, self.surroundings(r.at, id));
            if let Some(dir) = hit
                && let Some(p) = self.player.as_mut()
            {
                p.state.robot_contact(dir);
            }
            let [x, y] = r.origin(d);
            let [w, h] = r.size();
            if r.hp <= 0. || y < -((h * d) as f32) || x < -((w * d) as f32) || x > env.bounds[0] as f32 || y > env.bounds[1] as f32 + 128. {
                self.sim.bodies.remove(id);
                self.bodies.puppet_ns.remove(&id);
                return false;
            }
            if last != (r.pose(), r.origin(d)) {
                let (mask, colours) = raster(r, d, wood.0);
                self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, id, mask, colours, [x * s, y * s], r.v);
            } else {
                self.sim.bodies.set_puppet_velocity(&self.sim.settings, id, r.v);
            }
            true
        });
        self.robots = group;
    }
}

#[wasm_bindgen]
impl GpuView {
    pub fn spawn_robot(&mut self, kind: u8, x: f32, y: f32) -> Option<u32> {
        let d = self.play_density();
        let r = Robot::new(kind == 1, [x, y - (if kind == 1 { 6 } else { 9 } * d) as f32]);
        let [w, h] = r.size();
        let [u, v] = r.origin(d);
        if !self.entities_supported()
            || kind > 1
            || !x.is_finite()
            || !y.is_finite()
            || u < 0.
            || v < 0.
            || u + (w * d) as f32 > self.sensed.w as f32
            || v + (h * d) as f32 > self.sensed.h as f32
            || r.blocked(r.at, d, &self.surroundings(r.at, u32::MAX)).is_some()
        {
            return None;
        }
        let id = self.put_robot(r)?;
        self.refresh_stamps();
        Some(id)
    }
    pub fn robot_state(&self) -> Vec<f32> {
        self.robots
            .iter()
            .flat_map(|e| {
                let r = &e.state;
                [e.id as f32, u8::from(r.flying) as f32, r.at[0], r.at[1], r.v[0], r.v[1], r.hp, r.flash]
            })
            .collect()
    }
}
