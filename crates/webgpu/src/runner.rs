//! Sprite player in the sandbox. One visible puppet, one set of opaque cells for all contact.
use crate::{GpuView, character::covers};
use jp_bodies::{Mask, PuppetMatter};
use jp_gpu::{BodyForces, EnvironmentRequest};
use jp_materials::{Family, MaterialId};
use jp_play::carried::{Grip, launch};
use jp_play::runner::{Cell, MAX_SPEED, Runner};
use wasm_bindgen::prelude::*;

const THERMAL: u32 = 1 << 30;
const HEAT_PERIOD: u64 = 4;

pub(crate) struct Player {
    pub id: u32,
    pub state: Runner,
    pub slot: u8,
    cooldown: f32,
    grip: Grip,
    kick_s: f32,
    interval_s: f32,
    trigger: bool,
    hose: u16,
    hose_pressure_pa: f32,
    aim: [f32; 2],
}

impl Player {
    pub fn absorb(&mut self, r: &EnvironmentRequest) -> bool {
        if r.id != (self.id | THERMAL) {
            return false;
        }
        if r.reply[1] > 485. && self.state.wet < 0.38 {
            self.state.burning = 2.;
        }
        let delta = r.reply[0] / r.capacity_j_k.max(0.01);
        if delta.is_finite() {
            self.state.temp_k = (self.state.temp_k + delta).clamp(150., 1500.);
        }
        true
    }
}

fn mask(r: &Runner, backing: u16) -> Mask {
    let f = r.shape();
    let material = f.colours.iter().map(|c| if c.is_some() { backing } else { 0 }).collect();
    Mask { w: f.w, h: f.h, material, seed: vec![0; f.colours.len()], units: None }
}

impl GpuView {
    pub(crate) fn play_density(&self) -> i32 {
        jp_scene::scenes::sandbox_density_at(self.sim.settings.pixel_size_m, self.sim.settings.play_pixel_m).clamp(1, 3)
    }

    pub(crate) fn surroundings(&self, at: [f32; 2], id: u32) -> impl Fn(i32, i32) -> Cell + '_ {
        let s = self.sim.settings.pixel_size_m;
        let d = self.play_density() as f32;
        let around: Vec<_> = self
            .sim
            .bodies
            .iter()
            .filter(|(b, p)| {
                let reach = (b.mask.w + b.mask.h) as f32 + 48. * d;
                b.id != id
                    && b.mask.w.max(b.mask.h) > 2 * d as i32
                    && self.sim.bodies.mask_visible(b.id)
                    && (p.x_m / s - at[0]).abs() <= reach
                    && (p.y_m / s - at[1]).abs() <= reach
            })
            .collect();
        let water = self.sim.table.id("water").map_or(0, |m| m.0);
        let lava = self.sim.table.id("lava").map_or(0, |m| m.0);
        move |x, y| {
            let Some(i) = self.sensed.pixel(x, y) else { return Cell::default() };
            // Require an attached run in at least one direction. Keep narrow
            // beams and walls solid, but let the sprite pass isolated chips.
            let solid = |x, y| self.sim.world.material_at(x, y).0 != 0;
            if solid(x, y)
                && [[0, 1], [1, 0], [1, 1], [1, -1]].into_iter().any(|[dx, dy]| {
                    let span = 2 * d as i32;
                    let run = |sign: i32| (1..=span).take_while(|&i| solid(x + sign * dx * i, y + sign * dy * i)).count();
                    run(1) + run(-1) >= span as usize
                })
            {
                return Cell { hard: true, ..Cell::default() };
            }
            let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
            for (b, p) in &around {
                if covers(p, &b.mask, s, wx, wy) {
                    let [cx, cy] = b.mass.com_m.map(|v| v as f32);
                    let rx = wx - p.x_m - cx * p.cos + cy * p.sin;
                    let ry = wy - p.y_m - cy * p.cos - cx * p.sin;
                    let velocity = self.sim.bodies.puppet_velocity(b.id).unwrap_or([p.vx_m_s - ry * p.spin_rad_s, p.vy_m_s + rx * p.spin_rad_s]);
                    return Cell { hard: true, body: b.id + 1, velocity, ..Cell::default() };
                }
            }
            let m = self.sensed.loose[i];
            Cell {
                grain: m != 0 && self.sim.table.family(MaterialId(m)) == Some(Family::Granular),
                cohesion_pa: self.sim.table.get(MaterialId(m)).map_or(0., |m| m.cohesion_pa),
                wet: m != 0 && m == water,
                hot: m != 0 && m == lava,
                ..Cell::default()
            }
        }
    }

    pub(crate) fn step_player(&mut self, forces: &[BodyForces]) {
        let Some(mut player) = self.player.take() else { return };
        let id = player.id;
        let Some(mut impulse) = self.sim.bodies.take_puppet(id) else { return };
        let s = self.sim.settings.pixel_size_m;
        let d = self.play_density() as f32;
        let dt = self.tick_s;
        let r = &mut player.state;
        let last = (r.frame, r.origin());
        let kg = r.mass(s);
        let knock = (impulse[0].abs() / kg - r.stride_speed()).max(0.).hypot(impulse[1] / kg);
        r.health = (r.health - (knock - 3.5).max(0.) * 6.).max(0.);
        for (_, rows) in forces {
            if let Some((_, f)) = rows.iter().find(|(k, _)| *k == id)
                && f[0].is_finite()
                && f[1].is_finite()
            {
                impulse[0] += f[0] * dt;
                impulse[1] += f[1] * dt;
            }
        }
        let mut contacts = Vec::new();
        let get = self.surroundings(r.at, id);
        r.step(dt, s, self.sim.settings.gravity_m_s2, impulse, &get, |c, p, j| contacts.push((c.body - 1, p, j)));
        drop(get);
        for (target, at, j) in contacts {
            self.sim.bodies.impulse_at_bounded(target, at.map(|v| v * s), j, s, MAX_SPEED);
            self.props.note_contact(target, j[0].hypot(j[1]) / dt);
        }
        let [x, y] = r.at;
        if y + 36. * d < 0. || x + 13. * d < 0. || x - 13. * d > self.sensed.w as f32 {
            self.sim.bodies.remove(id);
            self.live.locate_under_liquid(None);
            return;
        }
        if last != (r.frame, r.origin()) {
            if let Some(mat) = self.sim.table.id("wood") {
                self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, id, mask(r, mat.0), r.shape().colours.clone(), r.origin().map(|p| p * s), r.v);
            }
        } else {
            self.sim.bodies.set_puppet_velocity(&self.sim.settings, id, r.v);
        }
        if r.burning > 0. && r.health > 0. {
            self.live.light_world(x, y + 30. * d, 10. * d);
        }
        if self.live.heat_active() && !self.live.environment_busy() && self.ticks % HEAT_PERIOD == 2 {
            let area = 100. * d * s * s;
            let sample_s = dt * HEAT_PERIOD as f32;
            self.live.queue_environment(&[EnvironmentRequest {
                id: id | THERMAL,
                x_m: x * s,
                y_m: (y + 18. * d) * s,
                cos: 1.,
                sin: 0.,
                half_length_m: 12. * d * s,
                half_width_m: 19. * d * s,
                casing_k: r.temp_k,
                capacity_j_k: area * 150.,
                conductance_dt_j_k: area * 90. * sample_s,
                surface_area_dt_m2_s: area * sample_s,
                reply: [0.; 5],
            }]);
        }
        player.cooldown = (player.cooldown - dt).max(0.);
        player.kick_s = (player.kick_s - dt).max(0.);
        let w = crate::strike::World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        player.grip = Grip::pose(&w, id, r, player.slot, player.aim);
        if player.trigger
            && player.slot != 5
            && player.cooldown == 0.
            && let Some(shot) = launch(&mut self.play, &mut self.carried.flight, r, player.slot, player.grip, s)
        {
            player.cooldown = shot.cooldown_s;
            player.interval_s = shot.cooldown_s;
            player.kick_s = 0.18;
            self.carried.flash(player.grip, player.slot, shot.count);
            self.sim.bodies.set_puppet_velocity(&self.sim.settings, id, r.v);
        }
        self.player = Some(player);
    }

    pub(crate) fn player_stream(&self) -> Option<jp_gpu::Input> {
        let p = self.player.as_ref()?;
        if p.slot != 5 || !p.trigger || p.state.trapped || p.state.health <= 0. || !p.grip.clear {
            return None;
        }
        let [u, v] = p.grip.tip;
        let (x, y) = self.live.screen_at(u, v);
        Some(jp_gpu::Input {
            x,
            y,
            pour: true,
            width_px: 4 * self.play_density() as u32,
            material: p.hose,
            aim_rad: p.grip.angle + std::f32::consts::FRAC_PI_2,
            pressure_pa: p.hose_pressure_pa,
            ..Default::default()
        })
    }

    pub(crate) fn put_player(&mut self, r: Runner, slot: u8) -> Option<u32> {
        let s = self.sim.settings.pixel_size_m;
        let backing = self.sim.table.id("wood")?.0;
        let kg = r.mass(s);
        let id = self.sim.bodies.add_puppet(
            &self.sim.table,
            &self.sim.settings,
            mask(&r, backing),
            r.shape().colours.clone(),
            r.origin().map(|v| v * s),
            kg * MAX_SPEED,
        )?;
        self.sim.bodies.expose_surface(id);
        self.sim.bodies.set_puppet_matter(
            id,
            PuppetMatter {
                depth: jp_materials::BodyDepth::Standing { contact_px: jp_play::runner::FOOT_CONTACT_PX },
                mass_kg: kg,
                inertia_kg_m2: kg * (12. * self.play_density() as f32 * s).powi(2),
                spin_rad_s: 0.,
            },
        );
        if let Some(old) = self.player.take() {
            self.sim.bodies.remove(old.id);
        }
        let dir = if r.frame >= 6 { -1. } else { 1. };
        let aim = [r.at[0] + dir * 80. * self.play_density() as f32, r.at[1] + 17. * self.play_density() as f32];
        let grip = Grip::pose(&self.world().0, id, &r, slot, aim);
        self.live.locate_under_liquid(Some(id));
        let hose = self.sim.table.id("water").map_or(0, |m| m.0);
        self.player = Some(Player { id, hose, hose_pressure_pa: 6000., state: r, slot, cooldown: 0., trigger: false, aim, grip, interval_s: 0., kick_s: 0. });
        Some(id)
    }
}

#[wasm_bindgen]
impl GpuView {
    pub fn spawn_runner(&mut self, x: f32, y: f32) -> Option<u32> {
        let d = self.play_density();
        if !self.entities_supported() || !(0.0..self.sensed.w as f32).contains(&x) || !(0.0..self.sensed.h as f32).contains(&y) {
            return None;
        }
        let r = Runner::new([x, y - 18. * d as f32], d);
        if r.at[1] < 0. || r.shape().hit(r.at, &self.surroundings(r.at, self.player.as_ref().map_or(u32::MAX, |p| p.id))).is_some() {
            return None;
        }
        let id = self.put_player(r, 1)?;
        self.refresh_stamps();
        Some(id)
    }

    pub fn runner_motion_v1(&mut self, values: &[f32]) -> bool {
        self.player.as_mut().is_some_and(|p| p.state.motion_profile(values))
    }

    pub fn runner_swim(&mut self, held: bool) {
        if let Some(p) = &mut self.player {
            p.state.input.swim_held = held;
        }
    }

    pub fn runner_pourable(&self, material: u16) -> bool {
        self.live.particle_kg(material).is_some()
    }

    pub fn runner_hose_pressure(&mut self, pressure_pa: f32) {
        if pressure_pa.is_finite()
            && let Some(p) = &mut self.player
        {
            p.hose_pressure_pa = pressure_pa.clamp(1000., 120000.);
        }
    }

    pub fn runner_hose(&mut self, material: u16) {
        if self.runner_pourable(material)
            && let Some(p) = &mut self.player
        {
            p.hose = material;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn runner_input(&mut self, axis: f32, jump: bool, duck: bool, x: f32, y: f32, trigger: bool, slot: u8) {
        let Some(p) = &mut self.player else { return };
        if ![axis, x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        p.state.input.axis = axis.clamp(-1., 1.);
        p.state.input.jump |= jump;
        p.state.input.duck = duck;
        p.state.input.pouring = trigger && slot == 5 && p.grip.clear;
        p.state.input.face = if axis != 0. && !trigger {
            axis
        } else if x < p.state.at[0] {
            -1.
        } else {
            1.
        };
        p.aim = [x, y];
        p.trigger = trigger;
        p.slot = slot.clamp(1, 5);
    }
    /// Cover the separate foreground artwork at the same height as the banks either side
    /// of the sprite. Reuse the last contact sample, without another readback.
    pub fn runner_cover(&self) -> Vec<f32> {
        let Some(p) = &self.player else { return Vec::new() };
        let [x, y] = p.state.at.map(|f| f.round() as i32);
        let d = self.play_density();
        let flank = |row: i32, side: i32| {
            // Start beyond the shared centre so a single drop cannot count as two banks.
            let mut liquid = None;
            let mut grains = 0;
            for i in 5..=24 {
                let col = x + side * i * d;
                let index = self.sensed.pixel(col, row)?;
                if self.sim.world.material_at(col, row).0 != 0 {
                    break;
                }
                let m = self.sensed.loose[index];
                if m == 0 {
                    continue;
                }
                match self.sim.table.family(MaterialId(m)) {
                    Some(Family::Liquid) if i <= 12 => {
                        liquid.get_or_insert(m);
                    }
                    Some(Family::Granular) => {
                        grains += 1;
                        if grains >= 3 {
                            return Some(0);
                        }
                    }
                    _ => {}
                }
            }
            liquid
        };
        let mut cover = vec![0.; 64];
        let mut depth = 0;
        for (i, a) in cover.iter_mut().enumerate().rev() {
            let row = y + (i as i32 - 12) * d;
            let (left, right) = (flank(row, -1), flank(row, 1));
            if left == Some(0) && right == Some(0) {
                // As in immersion.wgsl, the pile goes opaque ten play pixels below its crest.
                depth = (depth + 1).min(10);
                let f = depth as f32 / 10.;
                *a = f * f * (3. - 2. * f);
                continue;
            }
            depth = 0;
            if let Some(m) = left
                && right == Some(m)
                && let Some(liquid) = self.sim.table.get(MaterialId(m))
            {
                let alpha = 1. - (-0.65 * liquid.absorption_per_m).exp();
                *a = if alpha > 0.94 { 1. } else { alpha };
            }
        }
        cover
    }

    /// Straight RGBA, top row first, sampled from the collision pose.
    pub fn runner_art(&self) -> Vec<u8> {
        let Some(p) = &self.player else { return Vec::new() };
        let shape = p.state.shape();
        let mut rgba = Vec::with_capacity(shape.colours.len() * 4);
        for row in shape.colours.chunks_exact(shape.w as usize).rev() {
            for colour in row {
                rgba.extend(colour.map_or([0; 4], |[r, g, b]| [r, g, b, 255]));
            }
        }
        rgba
    }

    pub fn runner_state(&self) -> Vec<f32> {
        let Some(p) = &self.player else { return vec![] };
        let r = &p.state;
        vec![
            r.at[0],
            r.at[1],
            r.v[0],
            r.v[1],
            r.frame as f32,
            r.health,
            r.burning,
            r.air_s,
            r.trapped as u8 as f32,
            r.grounded as u8 as f32,
            r.wet,
            p.slot as f32,
            p.cooldown,
            r.shape().pixels.len() as f32,
            p.grip.shoulder[0],
            p.grip.shoulder[1],
            p.grip.tip[0],
            p.grip.tip[1],
            p.grip.angle,
            p.kick_s,
            p.grip.clear as u8 as f32,
            p.cooldown / p.interval_s.max(f32::EPSILON),
            p.hose_pressure_pa,
            r.contact_grace_s,
        ]
    }
}
