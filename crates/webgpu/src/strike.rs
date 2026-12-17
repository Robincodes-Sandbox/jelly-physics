//! The game (ADR 0064, 0068) on the live solver: jp-play's rules reach the matter through [`World`], this shell's
//! [`Matter`]. What breaks and what flies is the engine's, the chips too, from the pixel they broke from; the rules
//! decide it, and own everything in flight. Glue only.

use crate::GpuView;
use jp_gpu::Live;
use jp_materials::{Family, MaterialId};
use jp_play::{Cell, Flown, Kind, Matter, Props};
use jp_sim::{PixelRect, Sim};
use wasm_bindgen::prelude::*;

/// What the game knows of the loose matter: the material per pixel from the last particle copy, a few frames old.
#[derive(Default)]
pub(crate) struct Sensed {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(super) loose: Vec<u16>,
    /// The last particle copy for probes (`game_probe.rs`): x, y in world pixels, vx, vy in m/s, material; and the
    /// tick it was asked for at.
    pub(crate) copy: Vec<f32>,
    pub(crate) copy_tick: f64,
    pub(crate) environment: Vec<jp_gpu::EnvironmentRequest>,
    pub(crate) replies: std::collections::BTreeMap<u64, jp_gpu::EnvironmentRequest>,
    pub(crate) retired_heat_j: f64,
    /// The ground broken or erased since the last tick, for the hold (`platforms.rs`).
    pub(crate) cut: Vec<PixelRect>,
    pub(crate) carried_contacts: Option<Vec<(u32, f32)>>,
}

/// The live solver as the game's matter: the ground from the sim's record, the loose matter from the copy.
pub(crate) struct World<'a> {
    pub(crate) sim: &'a mut Sim,
    pub(crate) live: &'a mut Live,
    pub(crate) sensed: &'a mut Sensed,
}

impl Sensed {
    pub(crate) fn clear_particles(&mut self) {
        self.loose.fill(0);
        self.copy.clear();
        self.copy_tick = 0.0;
    }

    pub(super) fn pixel(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| y as usize * self.w as usize + x as usize)
    }
}

impl World<'_> {
    /// The ground record is authoritative, including loose material laid as held terrain.
    pub(crate) fn ground_material(&self, x: i32, y: i32) -> u16 {
        let p = self.sim.world.pixel(x, y);
        if self.sim.table.family(p.material) == Some(Family::Solid) || p.flags & jp_world::FLAG_ANCHORED != 0 { p.material.0 } else { 0 }
    }

    pub(crate) fn vacate_material(&mut self, x: i32, y: i32, material: u16) {
        let s = &mut self.sensed;
        if let Some(p) = s.pixel(x, y)
            && s.loose[p] == material
        {
            s.loose[p] = 0;
        }
    }

    pub(crate) fn blast_body_impulse(&mut self, id: u32, (x, y): (f32, f32), p_ns: [f32; 2]) -> f32 {
        let s = self.pixel_m();
        // Keep a generous margin below the viewer's runaway guard (30 m/s) for subsequent gravity and contacts.
        let limit = jp_gpu::MAX_FACE_SPEED_M_S * 0.55 * self.world_scale().min(1.0);
        self.sim.bodies.impulse_at_bounded(id, [x * s, y * s], p_ns, s, limit)
    }
}

impl Matter for World<'_> {
    fn thermal_exchange(&mut self, r: jp_play::object::ThermalRequest) -> jp_play::object::ThermalReply {
        let ack = self.sensed.replies.remove(&r.id);
        let mut out = jp_play::object::ThermalReply {
            received_j: ack.as_ref().map_or(0.0, |a| a.reply[0]),
            wind_m_s: ack.as_ref().map_or([0.0; 2], |a| [a.reply[2], a.reply[3]]),
            submitted: false,
            has_wind: ack.is_some(),
        };
        if !self.live.environment_busy() && self.sensed.environment.len() < jp_gpu::ENV_MAX && r.id <= u64::from(u32::MAX) {
            self.sensed.environment.push(jp_gpu::EnvironmentRequest {
                id: r.id as u32,
                x_m: r.at_m[0],
                y_m: r.at_m[1],
                cos: r.axis[0],
                sin: r.axis[1],
                half_length_m: r.half_size_m[0],
                half_width_m: r.half_size_m[1],
                casing_k: r.casing_k + out.received_j / r.capacity_j_k,
                capacity_j_k: r.capacity_j_k,
                conductance_dt_j_k: r.conductance_dt_j_k,
                surface_area_dt_m2_s: r.surface_area_dt_m2_s,
                reply: [0.0; 5],
            });
            out.submitted = true;
        }
        out
    }
    fn table(&self) -> &jp_materials::Table {
        &self.sim.table
    }
    fn body_insert(&mut self, mask: jp_bodies::Mask, pose: jp_bodies::Pose) -> Result<u32, jp_bodies::Mask> {
        let id = self.sim.bodies.next_id();
        if self.sim.bodies.restore(&self.sim.table, &self.sim.settings, id, mask.clone(), pose).is_some() { Ok(id) } else { Err(mask) }
    }
    fn body_state(&self, id: u32) -> Option<(jp_bodies::MassProps, jp_bodies::Pose)> {
        self.sim.bodies.get(id).map(|(b, p)| (b.mass, p))
    }
    fn body_mask(&self, id: u32) -> Option<&jp_bodies::Mask> {
        self.sim.bodies.get(id).map(|(b, _)| &b.mask)
    }
    fn body_take(&mut self, id: u32) -> Option<(jp_bodies::Mask, jp_bodies::Pose)> {
        self.sim.bodies.take(id)
    }
    fn body_min_px(&self) -> u32 {
        self.sim.settings.hold.body_min_px
    }
    fn sweep_bodies(&self) -> bool {
        self.sensed.carried_contacts.is_some()
    }
    fn body_at_px(&self, x: f32, y: f32) -> Option<u32> {
        let s = self.sim.settings.pixel_size_m;
        self.sim.bodies.body_at(x * s, y * s, s).map(|(id, _)| id)
    }
    fn body_hit(&self, x: f32, y: f32) -> Option<jp_bodies::Hit> {
        let s = self.sim.settings.pixel_size_m;
        self.sim.bodies.hit_at(x * s, y * s, s, |x, y| jp_play::matter_at(self, x / s, y / s))
    }
    fn body_impulse(&mut self, id: u32, (x, y): (f32, f32), p_ns: [f32; 2]) -> bool {
        let s = self.sim.settings.pixel_size_m;
        if let Some(hits) = &mut self.sensed.carried_contacts {
            let taken = self.sim.bodies.impulse_at_bounded(id, [x * s, y * s], p_ns, s, jp_play::runner::MAX_SPEED);
            if taken > 0. {
                hits.push((id, taken * p_ns[0].hypot(p_ns[1])));
            }
            return taken > 0.;
        }
        self.sim.bodies.impulse_at(id, [x * s, y * s], p_ns).is_some()
    }
    fn blast_impulse(&mut self, id: u32, at: (f32, f32), p: [f32; 2]) -> f32 {
        self.blast_body_impulse(id, at, p)
    }
    fn body_damage(&mut self, id: u32, at: &[[f32; 2]]) -> Option<jp_bodies::Damage> {
        let s = self.sim.settings.pixel_size_m;
        let points: Vec<[f32; 2]> = at.iter().map(|q| [q[0] * s, q[1] * s]).collect();
        self.sim.bodies.damage(&self.sim.table, &self.sim.settings, id, &points).ok()
    }
    fn body_lodge(&mut self, id: u32, at: (f32, f32), units: u64) -> Option<u32> {
        let s = self.sim.settings.pixel_size_m;
        self.sim.bodies.lodge(&self.sim.table, &self.sim.settings, id, [at.0 * s, at.1 * s], units).ok()
    }
    fn body_share(&self, id: u32) -> f32 {
        self.sim.bodies.share_of(id)
    }
    fn body_driven(&self, id: u32) -> bool {
        self.sim.bodies.get(id).is_some_and(|(b, _)| b.driven())
    }
    fn size(&self) -> (i32, i32) {
        (self.sensed.w, self.sensed.h)
    }

    fn pixel_m(&self) -> f32 {
        self.sim.settings.pixel_size_m
    }

    fn world_scale(&self) -> f32 {
        self.sim.settings.play_pixel_m / 0.015
    }

    fn gravity_m_s2(&self) -> f32 {
        self.sim.settings.gravity_m_s2
    }
    fn air_kg_m3(&self) -> f32 {
        self.sim.settings.air.density_kg_m3
    }

    fn at(&self, x: i32, y: i32) -> Cell {
        let ground = self.ground_material(x, y);
        if ground != 0 {
            return Cell { kind: Kind::Ground, material: ground };
        }
        let s = &self.sensed;
        let m = s.pixel(x, y).map_or(0, |p| s.loose[p]);
        let kind = match self.sim.table.family(MaterialId(m)) {
            Some(Family::Granular) => Kind::Grains,
            Some(Family::Liquid) => Kind::Liquid,
            _ => Kind::Empty,
        };
        Cell { kind, material: m }
    }

    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.sim.table, material)
    }

    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        self.live.cell_px(x, y)
    }

    fn room(&self) -> bool {
        self.live.erase_room()
    }

    fn kick(&mut self, x: i32, y: i32, v: [f32; 2]) -> bool {
        self.live.kick(x, y, x + 1, y + 1, v[0], v[1])
    }

    fn kick_scorched(&mut self, x: i32, y: i32, v: [f32; 2], level: u8) -> bool {
        self.live.kick_scorched(x, y, x + 1, y + 1, v[0], v[1], level)
    }

    fn push(&mut self, x: i32, y: i32, dv: [f32; 2], level: u8) -> bool {
        self.live.impulse(x, y, x + 1, y + 1, dv[0], dv[1], level)
    }

    fn scorch(&mut self, x: i32, y: i32, level: u8) -> bool {
        let ground = self.sim.world.material_at(x, y);
        if self.sim.table.family(ground) == Some(Family::Solid) {
            // The ground holds no particles: its stain is its colour, darkened to the same curve as a grain's.
            let k = 1.0 - 0.062 * f32::from(level.min(15));
            let c: Vec<Option<[u8; 3]>> = jp_scene::look::ground_colours(self.sim, x, y, x + 1, y + 1)
                .into_iter()
                .map(|c| c.map(|[r, g, b]| [r, g, b].map(|v| (f32::from(v) * k) as u8)))
                .collect();
            self.live.set_ground(x, y, 1, 1, &c);
            return true;
        }
        self.live.scorch(x, y, x + 1, y + 1, level)
    }

    fn vacate(&mut self, x: i32, y: i32) {
        let s = &mut self.sensed;
        if let Some(p) = s.pixel(x, y) {
            s.loose[p] = 0;
        }
    }

    fn break_cell(&mut self, (qx, qy): (i32, i32), pixels: &[(i32, i32)]) {
        // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water
        // standing over it once the rectangles merge.
        let mut cut = false;
        for &(x, y) in pixels {
            if self.protected_ground(x, y) {
                continue;
            }
            cut = true;
            self.sim.erase_ground(PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 });
        }
        if cut {
            ground(self.sim, self.live, qx, qy, qx + 2, qy + 2);
            self.sensed.cut.push(PixelRect { x0: qx, y0: qy, x1: qx + 2, y1: qy + 2 });
        }
    }

    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool {
        self.live.place_moving(x, y, v[0], v[1], material)
    }
    fn calm_m_s(&self) -> f32 {
        self.live.matter.calm_m_s(1.0 / self.sim.settings.tick_hz as f32)
    }
}

/// The GPU's ground colours over x0..x1, y0..y1 from the sim's record.
pub(crate) fn ground(sim: &Sim, live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    live.mark_silhouettes(x0, y0, x1, y1, |x, y| jp_scene::look::is_silhouette(sim.world.pixel(x, y).flags));
    let c = jp_scene::look::ground_colours(sim, x0, y0, x1, y1);
    live.set_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
}

pub(crate) fn paint_ground(sim: &Sim, live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    live.mark_silhouettes(x0, y0, x1, y1, |x, y| jp_scene::look::is_silhouette(sim.world.pixel(x, y).flags));
    let c = jp_scene::look::ground_colours(sim, x0, y0, x1, y1);
    live.paint_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
}

impl GpuView {
    pub(crate) fn world(&mut self) -> (World<'_>, &mut jp_play::Play) {
        (World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed }, &mut self.play)
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Sizes the game's maps to the world, `w` by `h` pixels, and clears what is in flight; the draws run on.
    pub fn game_world(&mut self, w: i32, h: i32) {
        self.clear_growth();
        self.sensed = Sensed { w, h, loose: vec![0; (w.max(0) * h.max(0)) as usize], ..Sensed::default() };
        self.explosives.resize(w, h);
        self.vessels.resize(w, h);
        self.play.clear();
        self.carried = Default::default();
    }

    /// Starts the game's one stream of draws (pixel-game-4#17) at `seed`: a seeded run draws every spread, fragment
    /// and spark the same.
    pub fn game_seed(&mut self, seed: f64) {
        self.play.draws = jp_play::Draws::new(seed as u64);
    }

    /// Asks for a particle copy and folds in one that has landed; once a frame keeps the loose map a few frames old.
    pub fn sense(&mut self) {
        if let Some(replies) = self.live.take_environment() {
            for r in replies {
                if self.player.as_mut().is_some_and(|p| p.absorb(&r)) || self.entities.receive_heat(r) {
                    continue;
                }
                if self.play.flight.nades.iter().chain(&self.carried.flight.nades).any(|n| n.id == u64::from(r.id)) {
                    self.sensed.replies.insert(u64::from(r.id), r);
                } else {
                    self.sensed.retired_heat_j += f64::from(r.reply[0]);
                }
            }
        }
        if self.snapshot_prefix.is_some() {
            return;
        }
        if let Some((tick, parts, materials, states)) = self.live.take_particles_observed(self.controls.as_mut().map(|c| &mut c.asleep)) {
            let s = self.sim.settings.pixel_size_m;
            if self.reset_at > 0 && tick <= self.reset_at {
                return;
            }
            if self.explosives.armed || states.is_some() {
                self.explosives.ingest_readback(tick, s, &self.sim.table, &parts, &materials, states.as_deref());
            }
            let g = &mut self.sensed;
            g.loose.fill(0);
            g.copy.clear();
            g.copy_tick = tick as f64;
            for (p, (m, _)) in parts.iter().zip(materials) {
                g.copy.extend_from_slice(&[p[0] / s, p[1] / s, p[2], p[3], f32::from(m)]);
                let (x, y) = ((p[0] / s).floor() as i32, (p[1] / s).floor() as i32);
                if x >= 0 && y >= 0 && x < g.w && y < g.h {
                    g.loose[(y * g.w + x) as usize] = m;
                }
            }
            if let Some(c) = &mut self.controls {
                c.observe(tick, &g.copy);
            }
            self.finish_plant_request(tick);
        }
        if self.explosives.armed {
            self.live.request_pore(self.ticks);
        } else {
            self.live.request_particles(self.ticks);
        }
    }

    /// Per world pixel, rows from the bottom: 0 empty, 1 ground, 2 grains, 3 liquid.
    pub fn occupancy(&mut self) -> Vec<u8> {
        let (w, h) = (self.sensed.w, self.sensed.h);
        let (world, _) = self.world();
        let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize];
        for y in 0..h {
            for x in 0..w {
                out[(y * w + x) as usize] = world.at(x, y).kind.code();
            }
        }
        out
    }

    /// The material at world pixel (x, y) as the game sees it (ground, else the loose matter of the last copy), 0 for
    /// empty or outside: what a piece meets, for its drag, buoyancy, bounce and cooling (pixel-game-4#206).
    pub fn material_at(&mut self, x: i32, y: i32) -> u16 {
        let (w, h) = (self.sensed.w, self.sensed.h);
        if x < 0 || y < 0 || x >= w || y >= h {
            return 0;
        }
        let (world, _) = self.world();
        world.at(x, y).material
    }

    /// Material names, families, restitution and colours as JSON, for the page's chips and its tool bar.
    pub fn materials(&self) -> String {
        let t = &self.sim.table;
        let rows: Vec<String> = (1..=t.len() as u16)
            .filter_map(|id| t.get(MaterialId(id)).map(|m| (id, m)))
            .map(|(id, m)| {
                let fam = match m.family {
                    Family::Solid => "solid",
                    Family::Liquid => "liquid",
                    Family::Granular => "granular",
                };
                let [r, g, b] = m.colour_rgb;
                // The columns the page's pieces and sparks move and cool by (pixel-game-4#206): a grain's own density
                // beside the bulk, friction as Coulomb's mu, the liquid's viscosity, the heat columns.
                format!(
                    r#"{{"id":{id},"name":"{}","family":"{fam}","restitution":{},"rgb":[{r},{g},{b}],"impact_pa":{},"density":{},"particle_density":{},"friction":{},"viscosity":{},"specific_heat":{},"conductivity":{},"emissivity":{},"temperature":{}}}"#,
                    m.name,
                    m.restitution,
                    m.impact_pa,
                    m.density_kg_m3,
                    m.particle_density_kg_m3,
                    m.friction_angle_deg.to_radians().tan(),
                    m.viscosity_pa_s,
                    m.specific_heat_j_kg_k,
                    m.conductivity_w_m_k,
                    m.emissivity,
                    m.temperature_c
                )
            })
            .collect();
        format!("[{}]", rows.join(","))
    }

    /// The guns from `data/guns.toml` as JSON: name, rate, pellets and the fuse where there is one.
    pub fn guns(&self) -> String {
        jp_play::guns::json(&self.play.guns)
    }

    /// How many sprayed particles and chips the solver has refused since the start.
    pub fn refused(&self) -> u32 {
        self.play.impacts.refused
    }

    /// A particle of `material` thrown from world pixel (x, y) at (vx, vy) m/s, joining with the tick after next.
    pub fn spray(&mut self, material: u16, x: f32, y: f32, vx: f32, vy: f32) {
        self.play.impacts.spray(material, (x, y), [vx, vy]);
    }

    /// A shot of gun `gun` from world pixel (x, y) aimed `aim_rad` from +x, anticlockwise. Returns its momentum, N s.
    pub fn fire(&mut self, gun: u32, x: f32, y: f32, aim_rad: f32) -> f32 {
        self.play.fire(gun as usize, x, y, aim_rad)
    }

    /// A grenade set at rest at world pixel (x, y) with `fuse_s` to go.
    pub fn lob(&mut self, x: f32, y: f32, fuse_s: f32) {
        self.play.lob(x, y, fuse_s);
    }

    /// One game step, one engine tick long, of everything in flight. Returns, as numbers: the rounds and grenades in
    /// flight after it; x, y, fuse, heading rad and what it is (0 a grenade in flight, 1 a rocket coasting, 2 a rocket
    /// burning, 3 a grenade seated in what it struck) of each grenade; then a record per round flown (1, id, mass kg, x0, y0, speed at
    /// the start m/s, ricochet 0 or 1, done 0 or 1, then n and the n numbers of its strike: x, y, vx, vy, and six
    /// an event, as `jp_play::Strike::floats`) per burst (2, x, y, 11, then its charge's energy, bonds, throw, heat and air
    /// J, cells broken, kg moved, the throw m/s, the crater's reach m loose pixels thrown and fragment kinetic J) and per muzzle blast (3, x, y, aim rad, n, then n numbers of events).
    /// The strikes' puffs (a crater's fines, a muzzle's smoke) go into the engine's air for the next tick too.
    pub fn fly(&mut self) -> Vec<f32> {
        let dt = self.tick_s;
        let mut world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let play = &mut self.play;
        let flown = play.fly(&mut world, dt);
        self.game.flown(&world, &play.flight, dt);
        let mut out = vec![play.flight.rounds.len() as f32, play.flight.nades.len() as f32];
        for n in &play.flight.nades {
            let gun = play.guns.get(n.gun);
            let burning = gun.and_then(|g| g.motor.as_ref()).is_some_and(|mo| mo.burning(n.age_s) && !n.stuck);
            let kind = match gun.map(|g| g.motor.is_some()) {
                Some(true) => 1.0 + f32::from(u8::from(burning)),
                _ if n.stuck => 3.0,
                _ => 0.0,
            };
            out.extend_from_slice(&[n.x, n.y, n.fuse_s, n.v[1].atan2(n.v[0]), kind]);
        }
        let mut puffs: Vec<[f32; 6]> = Vec::new();
        for f in flown {
            if let Flown::Round { strike, .. } | Flown::Muzzle { strike, .. } = &f {
                puffs.extend(strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::PUFF));
            }
            match f {
                Flown::Round { id, mass_kg, from, v0, strike, ricochet, done } => {
                    let s = strike.floats();
                    let (r, d) = (f32::from(u8::from(ricochet)), f32::from(u8::from(done)));
                    out.extend_from_slice(&[1.0, id as f32, mass_kg, from[0], from[1], v0, r, d, s.len() as f32]);
                    out.extend(s);
                }
                Flown::Blast { at, blast: b } => {
                    out.extend_from_slice(&[2.0, at[0], at[1], 11.0]);
                    out.extend(
                        [
                            b.energy_j,
                            b.bond_j,
                            b.throw_j,
                            b.heat_j,
                            b.air_j,
                            f64::from(b.cells),
                            b.broken_kg,
                            f64::from(b.throw_m_s),
                            f64::from(b.reach_m),
                            f64::from(b.loose),
                            b.fragment_j,
                        ]
                        .map(|v| v as f32),
                    );
                    if b.puff[2] > 0.0 {
                        let p = b.puff;
                        puffs.push([0.0, p[0], p[1], p[2] / self.sim.settings.pixel_size_m, p[3], p[4]]);
                    }
                }
                Flown::Exhaust { puffs: p } => {
                    let px = self.sim.settings.pixel_size_m;
                    puffs.extend(p.iter().map(|p| [0.0, p[0], p[1], p[2] / px, p[3], p[4]]));
                }
                Flown::Muzzle { at, aim, strike } => {
                    out.extend_from_slice(&[3.0, at[0], at[1], aim, strike.events.len() as f32]);
                    out.extend_from_slice(&strike.events);
                }
            }
        }
        let s = self.sim.settings.pixel_size_m;
        for e in puffs {
            self.live.puff(e[1] * s, e[2] * s, e[3] * s, e[4], e[5]);
        }
        if !self.sensed.environment.is_empty() {
            assert!(self.live.queue_environment(&self.sensed.environment), "validated environment batch refused");
            self.sensed.environment.clear();
        }
        out
    }

    /// Shared liquid trail for an overlay fragment, sampled on the game's fixed tick.
    pub fn liquid_trail(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, diameter_m: f32) {
        let (world, play) = self.world();
        play.flight.bubbles.trail(&world, [x0, y0], [x1, y1], diameter_m);
    }

    /// Versioned, named bubble snapshot. Drawing reads it and never advances it.
    pub fn bubbles(&self) -> String {
        let b = &self.play.flight.bubbles;
        let rows: Vec<String> = b
            .rows
            .iter()
            .map(|r| {
                format!(r#"{{"x":{},"y":{},"diameter_m":{},"rise_m_s":{},"material":{},"pop_s":{}}}"#, r.x, r.y, r.diameter_m, r.rise_m_s, r.material, r.pop_s)
            })
            .collect();
        format!(r#"{{"version":1,"emitted":{},"refused":{},"rows":[{}]}}"#, b.emitted, b.refused, rows.join(","))
    }

    /// One game step's length, s: the engine's tick, from its rate in full precision. The f32 the engine steps with
    /// is a part in ten million long, enough to put six ticks at 60 Hz under the rifle's 10 Hz band.
    pub fn tick_s(&self) -> f64 {
        1.0 / f64::from(self.sim.settings.tick_hz)
    }

    /// Hands the particles held since the last tick to the solver.
    pub(crate) fn place_held(&mut self) {
        let (mut world, play) = self.world();
        play.place(&mut world);
    }
}
