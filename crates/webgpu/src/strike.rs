//! The game (ADR 0064, 0068) on the live solver: jp-play's rules reach the matter through [`World`], this shell's
//! [`Matter`]. What breaks and what flies is the engine's, the chips too, from the pixel they broke from; the rules
//! decide it, and own everything in flight. Glue only.

use crate::GpuView;
use jp_gpu::Live;
use jp_materials::{Family, MaterialId};
use jp_play::{Cell, Flown, Kind, Matter, Props};
use jp_sim::{Command, PixelRect, Sim};
use wasm_bindgen::prelude::*;

/// A matter cell's side in pixels (`Live::cell_px`), for the solver's bound.
const CELL_PX: f32 = 2.0;

/// What the game knows of the loose matter: the material per pixel from the last particle copy, a few frames old.
#[derive(Default)]
pub(crate) struct Sensed {
    w: i32,
    h: i32,
    loose: Vec<u16>,
    /// The last particle copy for probes (`game_probe.rs`): x, y in world pixels, vx, vy in m/s, material; and the
    /// tick it was asked for at.
    pub(crate) copy: Vec<f32>,
    pub(crate) copy_tick: f64,
}

/// The live solver as the game's matter: the ground from the sim's record, the loose matter from the copy.
pub(crate) struct World<'a> {
    pub(crate) sim: &'a mut Sim,
    pub(crate) live: &'a mut Live,
    pub(crate) sensed: &'a mut Sensed,
}

impl Matter for World<'_> {
    fn size(&self) -> (i32, i32) {
        (self.sensed.w, self.sensed.h)
    }

    fn pixel_m(&self) -> f32 {
        self.sim.settings.pixel_size_m
    }

    fn gravity_m_s2(&self) -> f32 {
        self.sim.settings.gravity_m_s2
    }

    fn at(&self, x: i32, y: i32) -> Cell {
        let ground = self.sim.world.material_at(x, y);
        if self.sim.table.family(ground) == Some(Family::Solid) {
            return Cell { kind: Kind::Ground, material: ground.0 };
        }
        let s = &self.sensed;
        let m = s.loose.get((y * s.w + x) as usize).copied().unwrap_or(0);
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

    fn v_solver(&self) -> f32 {
        let st = &self.sim.settings;
        jp_play::resist::v_solver(jp_play::substeps_affordable(), st.matter.cfl, CELL_PX * st.pixel_size_m, st.tick_hz as f32)
    }

    fn room(&self) -> bool {
        self.live.erase_room()
    }

    fn impulse(&mut self, x: i32, y: i32, p: [f32; 2]) -> bool {
        self.live.impulse(x, y, p[0], p[1])
    }

    fn lift(&mut self, x: i32, y: i32) -> bool {
        if !self.live.erase_room() {
            return false;
        }
        self.live.erase(x, y, x + 1, y + 1);
        let s = &mut self.sensed;
        if let Some(m) = s.loose.get_mut((y * s.w + x) as usize) {
            *m = 0;
        }
        true
    }

    fn break_cell(&mut self, (qx, qy): (i32, i32), pixels: &[(i32, i32)]) {
        // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water
        // standing over it once the rectangles merge.
        for &(x, y) in pixels {
            self.sim.edit(&Command::Erase { rect: PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 } });
        }
        ground(self.sim, self.live, qx, qy, qx + 2, qy + 2);
    }

    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool {
        self.live.place_moving(x, y, v[0], v[1], material)
    }
}

/// The GPU's ground colours over x0..x1, y0..y1 from the sim's record.
pub(crate) fn ground(sim: &Sim, live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let c = jp_scene::look::ground_colours(sim, x0, y0, x1, y1);
    live.set_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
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
        self.sensed = Sensed { w, h, loose: vec![0; (w.max(0) * h.max(0)) as usize], ..Sensed::default() };
        self.play.clear();
    }

    /// Starts the game's one stream of draws (pixel-game-4#17) at `seed`: a seeded run draws every spread, fragment
    /// and spark the same.
    pub fn game_seed(&mut self, seed: f64) {
        self.play.draws = jp_play::Draws::new(seed as u64);
    }

    /// Asks for a particle copy and folds in one that has landed; once a frame keeps the loose map a few frames old.
    pub fn sense(&mut self) {
        if let Some((tick, parts, materials)) = self.live.take_particles() {
            let s = self.sim.settings.pixel_size_m;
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
        }
        self.live.request_particles(self.ticks);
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
                format!(r#"{{"id":{id},"name":"{}","family":"{fam}","restitution":{},"rgb":[{r},{g},{b}]}}"#, m.name, m.restitution)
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
    /// flight after it; x, y, fuse of each grenade; then a record per round flown (1, id, mass kg, x0, y0, speed at
    /// the start m/s, ricochet 0 or 1, done 0 or 1, then n and the n numbers of its strike: x, y, vx, vy, and six
    /// an event, as `jp_play::Strike::floats`), per burst (2, x, y) and per chip of broken ground (3, x, y, vx, vy,
    /// material). Rounds include the pellets, fragments and lifted pixels in flight.
    pub fn fly(&mut self) -> Vec<f32> {
        let dt = self.tick_s;
        let (mut world, play) = self.world();
        let flown = play.fly(&mut world, dt);
        let mut out = vec![play.flight.bodies.len() as f32, play.flight.nades.len() as f32];
        for n in &play.flight.nades {
            out.extend_from_slice(&[n.body.x, n.body.y, n.fuse_s]);
        }
        for f in flown {
            match f {
                Flown::Round { id, mass_kg, from, v0, strike, done } => {
                    let s = strike.floats();
                    let (r, d) = (f32::from(u8::from(strike.ricochet)), f32::from(u8::from(done)));
                    out.extend_from_slice(&[1.0, id as f32, mass_kg, from[0], from[1], v0, r, d, s.len() as f32]);
                    out.extend(s);
                }
                Flown::Blast { at } => out.extend_from_slice(&[2.0, at[0], at[1]]),
                Flown::Chip { at, v, material } => out.extend_from_slice(&[3.0, at[0], at[1], v[0], v[1], f32::from(material)]),
            }
        }
        out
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
