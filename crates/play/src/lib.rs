//! The game rules (ADR 0068): rounds, fragments and grenades, one owner for all of them (pixel-game-4#19), and what
//! they do to the matter they meet (ADR 0064). Engine-free: the world is reached through [`Matter`], which the
//! WebGPU shell implements over its live solver and the tests over a plain grid. One step is one engine tick at its
//! `tick_s` (#17), and every draw comes from one seeded stream (`rng`).
//!
//! Positions are world pixels, y up; velocities m/s; masses kg.

pub mod aero;
pub mod blast;
pub mod bubbles;
pub mod carried;
pub mod control;
pub mod cpu;
pub mod ejecta;
pub mod entities;
pub mod flight;
pub mod game;
mod game_json;
pub mod gelatin;
pub mod guns;
pub mod heave;
pub mod hits;
pub mod impact;
pub mod laser;
pub mod machines;
pub mod mounts;
pub mod object;
pub mod place;
pub mod preview;
pub mod props;
pub mod rng;
pub mod robots;
pub mod rocket;
pub mod runner;
pub mod search;
pub mod sprayer;

pub use flight::{Flight, Flown, Nade, Round};
pub use guns::{TOY_DRAWN_AT, toy_factor};

/// The world scale of a play pixel `play_pixel_m` (pixel-game-4#218): over ADR 0015's 1.5 cm, to a thousandth so
/// x2.5 is 2.5 and not 2.4999998 (ADR 0107: any positive scale, not only whole ones).
pub fn world_scale_of(play_pixel_m: f32) -> f32 {
    ((play_pixel_m / 0.015) * 1000.0).round() / 1000.0
}
pub use guns::Gun;
pub use impact::{Impacts, Strike};
pub use laser::Laser;
pub use rng::Draws;

/// What a pixel holds, as the game sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Empty,
    /// Solid ground: fixed, breakable by its `impact_pa`.
    Ground,
    Grains,
    Liquid,
}

impl Kind {
    /// The page's code for it: 0 empty, 1 ground, 2 grains, 3 liquid.
    pub fn code(self) -> u8 {
        match self {
            Kind::Empty => 0,
            Kind::Ground => 1,
            Kind::Grains => 2,
            Kind::Liquid => 3,
        }
    }

    /// What a figure or a grenade stands on: ground and grains.
    pub fn solid(self) -> bool {
        matches!(self, Kind::Ground | Kind::Grains)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub kind: Kind,
    pub material: u16,
}

/// The material columns the rules read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Props {
    /// Energy a cubic metre takes to break or throw under impact, J/m³ (ADR 0064); zero for what nothing breaks.
    pub impact_pa: f32,
    /// Energy a cubic metre takes to dig out under a blast, J/m³; zero for `impact_pa` (pixel-game-4#89).
    pub crater_pa: f32,
    /// Dynamic target resistance a round meets boring through a body of this, Pa; zero: it does not bore it (#248).
    pub target_resistance_pa: f32,
    /// Mean sparks a rifle round's whole energy throws off this, at the reference energy (pixel-game-4#206).
    pub sparks_per_hit: f32,
    pub density_kg_m3: f32,
    pub restitution: f32,
    /// Coulomb coefficient, tan of the registered friction angle.
    pub friction_mu: f32,
    /// What a broken pixel of this becomes.
    pub debris: Option<u16>,
    /// Dynamic viscosity of a liquid, Pa s: what its drag on a round depends on beside its density.
    pub viscosity_pa_s: f32,
    /// The heat columns the laser reads (pixel-game-4#111): J/kg K, W/m K, the emissivity (its absorptance, by
    /// Kirchhoff), and the temperature it spawns at, C.
    pub specific_heat_j_kg_k: f32,
    pub conductivity_w_m_k: f32,
    pub emissivity: f32,
    pub temperature_c: f32,
}

impl Props {
    /// A material's columns from the table, its debris by id.
    pub fn of(table: &jp_materials::Table, material: u16) -> Option<Props> {
        let m = table.get(jp_materials::MaterialId(material))?;
        let debris = m.debris.as_deref().and_then(|d| table.id(d)).map(|d| d.0);
        Some(Props {
            impact_pa: m.impact_pa,
            crater_pa: m.crater_pa,
            target_resistance_pa: m.target_resistance_pa,
            sparks_per_hit: m.sparks_per_hit,
            density_kg_m3: m.density_kg_m3,
            restitution: m.restitution,
            friction_mu: jp_base::dmath::tan(m.friction_angle_deg * jp_base::dmath::DEG),
            debris,
            viscosity_pa_s: m.viscosity_pa_s,
            specific_heat_j_kg_k: m.specific_heat_j_kg_k,
            conductivity_w_m_k: m.conductivity_w_m_k,
            emissivity: m.emissivity,
            temperature_c: m.temperature_c,
        })
    }
}

/// What outside the world reads as: ground of material 1, so a round leaving the frame stops on its edge.
pub const OUTSIDE: Cell = Cell { kind: Kind::Ground, material: 1 };

/// The world as the game reaches it. Only [`at`](Matter::at) is asked inside the world; [`cell`] answers outside.
pub trait Matter {
    /// The same material table as the matter solver, for material-mask mass properties.
    fn table(&self) -> &jp_materials::Table;
    /// Transfer the only mask owner into the shell's calm rigid/pressure solver, or return ownership on refusal.
    fn body_insert(&mut self, mask: jp_bodies::Mask, _pose: jp_bodies::Pose) -> Result<u32, jp_bodies::Mask> {
        Err(mask)
    }
    fn body_state(&self, _id: u32) -> Option<(jp_bodies::MassProps, jp_bodies::Pose)> {
        None
    }
    fn body_mask(&self, _id: u32) -> Option<&jp_bodies::Mask> {
        None
    }
    fn body_take(&mut self, _id: u32) -> Option<(jp_bodies::Mask, jp_bodies::Pose)> {
        None
    }
    /// `[hold] body_min_px`: a piece a bore cuts loose with fewer pixels, moving faster than a round is spent, flies
    /// on as a fragment (ADR 0118, hits.rs `throw`). 0, none does.
    fn body_min_px(&self) -> u32 {
        0
    }
    /// Whether the sandbox boundary protects this ground pixel from simulation damage.
    fn protected_ground(&self, x: i32, y: i32) -> bool {
        self.table().get(jp_materials::MaterialId(self.at(x, y).material)).is_some_and(|p| p.protected)
    }
    /// Include dynamic masks in the flying object sweep when the host supplies bounded contact reactions.
    fn sweep_bodies(&self) -> bool {
        false
    }
    /// A coverage test needs no surface normal.
    fn body_at_px(&self, x: f32, y: f32) -> Option<u32> {
        self.body_hit(x, y).map(|hit| hit.id)
    }
    /// The body pixel at world pixel (x, y), y up, if any (pixel-game-4#248): shots meet bodies through this.
    fn body_hit(&self, _x: f32, _y: f32) -> Option<jp_bodies::Hit> {
        None
    }
    /// An impulse on body `id` at world pixel (x, y), N s, the whole of what struck it (a vehicle's part takes its slice's
    /// share, `Bodies::impulse_at`); false where the body cannot take it (the world does).
    fn body_impulse(&mut self, _id: u32, _at: (f32, f32), _p_ns: [f32; 2]) -> bool {
        false
    }
    /// Accepted share of a burst impulse. Live worlds can limit rigid motion without changing the ray budget.
    fn blast_impulse(&mut self, id: u32, at: (f32, f32), p: [f32; 2]) -> f32 {
        if self.body_impulse(id, at, p) { 1. } else { 0. }
    }
    /// Strike out of body `id` the pixels under world pixel points `at` (pixel-game-4#259, `Bodies::damage`): what it
    /// did in the ledger's units, or None where the body takes no damage (the shell has none, or refused it).
    fn body_damage(&mut self, _id: u32, _at: &[[f32; 2]]) -> Option<jp_bodies::Damage> {
        None
    }
    /// Leave `units` of a round's matter in body `id` at world pixel `at`, where it stopped (pixel-game-4#262,
    /// `Bodies::lodge`): the id of the body now holding them, or None where the shell keeps no such matter (the round
    /// is retired as before).
    fn body_lodge(&mut self, _id: u32, _at: (f32, f32), _units: u64) -> Option<u32> {
        None
    }
    /// The share of a whole object body `id` is: its vehicle's slice share, or 1 (`Bodies::share_of`).
    fn body_share(&self, _id: u32) -> f32 {
        1.0
    }
    /// Whether body `id` is driven (`Body::driven`, a path poses it: a character's puppet), not moved by the rigid step:
    /// what it takes is not bounded by two free masses meeting (hits.rs `held`, ADR 0118). False, a free body.
    fn body_driven(&self, _id: u32) -> bool {
        false
    }
    /// Paired thermal exchange and local air sample. The shell owns unacknowledged heat until its reply is consumed.
    fn thermal_exchange(&mut self, _request: object::ThermalRequest) -> object::ThermalReply {
        object::ThermalReply::default()
    }
    /// The world's size in pixels.
    fn size(&self) -> (i32, i32);
    /// One pixel's side, m.
    fn pixel_m(&self) -> f32;
    /// The world scale (pixel-game-4#218): the play pixel over ADR 0015's 1.5 cm, which the quality divides. The game
    /// choices that are lengths about a small charge or a round (a blast's vent, a share's radius) go with it.
    fn world_scale(&self) -> f32 {
        1.0
    }
    /// Gravity's pull, m/s², downward.
    fn gravity_m_s2(&self) -> f32;
    /// The still air's density, kg/m3: by default `data/settings.toml`'s `[air]` value, dry air at 20 C and 1 atm.
    fn air_kg_m3(&self) -> f32 {
        1.204
    }
    /// What pixel (x, y), inside the world, holds.
    fn at(&self, x: i32, y: i32) -> Cell;
    fn props(&self, material: u16) -> Option<Props>;
    /// The lowest, leftmost pixel of the solver cell holding (x, y): ground breaks a cell at a time.
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32);
    /// Whether this tick can take another kick.
    fn room(&self) -> bool;
    /// Sets whatever loose matter is in pixel (x, y) moving at `v`; false if refused.
    fn kick(&mut self, x: i32, y: i32, v: [f32; 2]) -> bool;
    /// `kick`, and the matter's scorch level (0 to 15) raised to at least `level`: a dark stain that goes with it.
    fn kick_scorched(&mut self, x: i32, y: i32, v: [f32; 2], _level: u8) -> bool {
        self.kick(x, y, v)
    }
    /// Adds `dv` m/s to the velocity of the loose matter in pixel (x, y), and raises its scorch to at least `level`:
    /// the pixel's share of a round's momentum, an impulse the solver takes with the next tick, never a velocity
    /// assigned; false if refused.
    fn push(&mut self, x: i32, y: i32, dv: [f32; 2], _level: u8) -> bool {
        let _ = (x, y, dv);
        false
    }
    /// Raises the scorch of the matter in pixel (x, y), loose or ground, to at least `level`, moving nothing; false if
    /// refused or the world does not stain.
    fn scorch(&mut self, _x: i32, _y: i32, _level: u8) -> bool {
        false
    }
    /// The loose matter in pixel (x, y) has been thrown: the game's view forgets it until the matter is seen again.
    fn vacate(&mut self, x: i32, y: i32);
    /// Breaks the ground `pixels` of the solver cell at `cell`.
    fn break_cell(&mut self, cell: (i32, i32), pixels: &[(i32, i32)]);
    /// A particle of `material` at (x, y) moving at `v` joins the solver; false if refused.
    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool;
    /// The fastest the solver takes matter moving without more work a tick, m/s: a blast's heave goes no faster.
    fn calm_m_s(&self) -> f32 {
        f32::INFINITY
    }
}

/// What pixel (x, y) holds, [`OUTSIDE`] past the world's edge.
pub fn cell(m: &impl Matter, x: i32, y: i32) -> Cell {
    let (w, h) = m.size();
    if x < 0 || y < 0 || x >= w || y >= h { OUTSIDE } else { m.at(x, y) }
}

/// Whether world point (x, y), pixels, holds matter (anything not empty, or past the world's edge): what a body's face
/// normal counts as filled beside the body (`Bodies::hit_at`, pixel-game-4#261).
pub fn matter_at(m: &impl Matter, x: f32, y: f32) -> bool {
    cell(m, x.floor() as i32, y.floor() as i32).kind != Kind::Empty
}

/// What the fused guns' charges go off with: the row, and the slider's grams if it is set.
#[derive(Clone, Copy)]
pub struct Charge<'a> {
    pub row: &'a blast::Row,
    pub g: Option<f32>,
}

/// The game's whole state: the impacts' memory, what is in flight, and the one stream of draws.
pub struct Play {
    pub impacts: Impacts,
    pub flight: Flight,
    pub draws: Draws,
    pub guns: Vec<Gun>,
    pub laser: Laser,
    /// What a charge does, and the charge the page's slider sets for every fused gun that carries one, g TNT
    /// equivalent; `None`, each gun's own.
    pub charge: blast::Row,
    pub charge_g: Option<f32>,
    /// What each kind of host carries (pixel-game-4#243, data/mounts.toml).
    pub hosts: Vec<mounts::Host>,
}

impl Play {
    pub fn new(seed: u64) -> Result<Play, String> {
        let guns = guns::builtin()?;
        Ok(Play {
            hosts: mounts::builtin(&guns)?,
            impacts: Impacts::default(),
            flight: Flight::default(),
            draws: Draws::new(seed),
            guns,
            laser: Laser::new(guns::laser(guns::GUNS_TOML)?),
            charge: guns::charge(guns::GUNS_TOML)?,
            charge_g: None,
        })
    }

    /// The weapons at world scale `k` (pixel-game-4#218): each row by `guns::at_scale`, the charge slider's ends k^3
    /// times. The laser keeps its real powers.
    pub fn at_scale(&mut self, k: f32) -> Result<(), String> {
        self.guns = guns::builtin()?.iter().map(|g| guns::at_scale(g, k)).collect();
        let row = guns::charge(guns::GUNS_TOML)?;
        let m = k * k * k;
        self.charge = blast::Row { charge_min_g: row.charge_min_g * m, charge_max_g: row.charge_max_g * m, ..row };
        self.charge_g = None;
        Ok(())
    }

    /// Clears the impacts and what is in flight for a new world; the draws and the shot counts run on.
    pub fn clear(&mut self) {
        self.impacts = Impacts::default();
        self.flight.clear();
        self.laser.clear();
    }

    /// A shot of gun `gun` from (x, y) aimed `aim_rad` from +x: its rounds or grenade, each drawn into the spread.
    /// Returns the momentum the shot carries, N s, the figure's recoil.
    pub fn fire(&mut self, gun: usize, x: f32, y: f32, aim_rad: f32) -> f32 {
        let Some(g) = self.guns.get(gun) else { return 0.0 };
        self.flight.fire(gun, g, (x, y), aim_rad, &mut self.draws)
    }

    /// A grenade of the first fused gun set at rest at (x, y) with `fuse_s` to go.
    pub fn lob(&mut self, x: f32, y: f32, fuse_s: f32) {
        if let Some(g) = self.guns.iter().position(|g| g.fuse_s.is_some()) {
            self.flight.lob(g, (x, y), [0.0, 0.0], fuse_s, self.guns[g].object.as_ref().expect("fused gun row").mass_units);
        }
    }

    /// One step of `dt` seconds for everything in flight, through the matter.
    pub fn fly(&mut self, m: &mut impl Matter, dt: f32) -> Vec<Flown> {
        let charge = Charge { row: &self.charge, g: self.charge_g };
        self.flight.step(m, &mut self.impacts, &mut self.draws, &self.guns, charge, dt)
    }

    /// The particles sprayed since the last tick, placed; once a tick, after the engine's.
    pub fn place(&mut self, m: &mut impl Matter) {
        self.impacts.place_held(m);
    }
}
