//! The game rules (ADR 0068): rounds, fragments and grenades, one owner for all of them (pixel-game-4#19), and what
//! they do to the matter they meet (ADR 0066: a projectile is a body decelerated by what it is in). Engine-free: the
//! world is reached through [`Matter`], which the WebGPU shell implements over its live solver and the tests over a
//! plain grid. One step is one engine tick at its `tick_s` (#17), and every draw comes from one seeded stream (`rng`).
//!
//! Positions are world pixels, y up; velocities m/s; masses kg; momenta N s.

pub mod flight;
pub mod guns;
pub mod handoff;
pub mod ledger;
pub mod place;
pub mod projectile;
pub mod resist;
pub mod rng;

pub use flight::{Flight, Flown, Nade};
pub use guns::Gun;
pub use handoff::Handoff;
pub use ledger::Ledger;
pub use place::Impacts;
pub use projectile::{Body, Strike};
pub use rng::Draws;

/// What a pixel holds, as the game sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Empty,
    /// Solid ground: fixed; where it has debris it breaks by stress or work, and packed ground unjams.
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

    /// What a figure stands on: ground and grains.
    pub fn solid(self) -> bool {
        matches!(self, Kind::Ground | Kind::Grains)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub kind: Kind,
    pub material: u16,
}

/// The material columns the rules read (ADR 0066), SI.
#[derive(Clone, Copy, Debug, Default)]
pub struct Props {
    pub density_kg_m3: f32,
    pub restitution: f32,
    /// Coulomb's mu at a contact is its tangent.
    pub friction_angle_deg: f32,
    /// The stress on a nose: `resist_pa + resist_linear_pa_s_m v + resist_drag rho v^2 / 2`.
    pub resist_pa: f32,
    pub resist_linear_pa_s_m: f32,
    pub resist_drag: f32,
    /// Brittle breaking: the stress that crushes it, Pa; zero for none.
    pub compressive_strength_pa: f32,
    /// Ductile breaking: the work a cubic metre takes to fracture, J/m3; zero for none.
    pub toughness_j_m3: f32,
    /// Packed ground: an impulse that would move a pixel faster than this breaks it into its debris, m/s.
    pub jam_speed_m_s: f32,
    /// What a broken pixel of this becomes.
    pub debris: Option<u16>,
}

impl Props {
    /// A material's columns from the table, its debris by id.
    pub fn of(table: &jp_materials::Table, material: u16) -> Option<Props> {
        let m = table.get(jp_materials::MaterialId(material))?;
        let debris = m.debris.as_deref().and_then(|d| table.id(d)).map(|d| d.0);
        Some(Props {
            density_kg_m3: m.density_kg_m3,
            restitution: m.restitution,
            friction_angle_deg: m.friction_angle_deg,
            resist_pa: m.resist_pa,
            resist_linear_pa_s_m: m.resist_linear_pa_s_m,
            resist_drag: m.resist_drag,
            compressive_strength_pa: m.compressive_strength_pa,
            toughness_j_m3: m.toughness_j_m3,
            jam_speed_m_s: m.jam_speed_m_s,
            debris,
        })
    }
}

/// What outside the world reads as: ground of material 1, so a round leaving the frame stops on its edge.
pub const OUTSIDE: Cell = Cell { kind: Kind::Ground, material: 1 };

/// The world as the game reaches it. Only [`at`](Matter::at) is asked inside the world; [`cell`] answers outside.
pub trait Matter {
    /// The world's size in pixels.
    fn size(&self) -> (i32, i32);
    /// One pixel's side, m.
    fn pixel_m(&self) -> f32;
    /// Gravity's pull, m/s², downward.
    fn gravity_m_s2(&self) -> f32;
    /// What pixel (x, y), inside the world, holds.
    fn at(&self, x: i32, y: i32) -> Cell;
    fn props(&self, material: u16) -> Option<Props>;
    /// The lowest, leftmost pixel of the solver cell holding (x, y): ground breaks a cell at a time.
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32);
    /// The fastest the solver may be handed a pixel at, m/s ([`resist::v_solver`]).
    fn v_solver(&self) -> f32;
    /// Whether this tick can take another impulse or lift.
    fn room(&self) -> bool;
    /// Adds momentum `p`, N s, to the loose matter in pixel (x, y), shared over the mass there when it is applied;
    /// false if refused.
    fn impulse(&mut self, x: i32, y: i32, p: [f32; 2]) -> bool;
    /// Takes the loose matter in pixel (x, y) out of the grid, to fly in jp-play; false if refused.
    fn lift(&mut self, x: i32, y: i32) -> bool;
    /// Breaks the ground `pixels` of the solver cell at `cell`.
    fn break_cell(&mut self, cell: (i32, i32), pixels: &[(i32, i32)]);
    /// A particle of `material` at (x, y) moving at `v` joins the solver; false if refused.
    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool;
}

/// What pixel (x, y) holds, [`OUTSIDE`] past the world's edge.
pub fn cell(m: &impl Matter, x: i32, y: i32) -> Cell {
    if inside(m, x, y) { m.at(x, y) } else { OUTSIDE }
}

/// Whether pixel (x, y) is in the world. Past the edge holds whatever it is handed and never breaks.
pub fn inside(m: &impl Matter, x: i32, y: i32) -> bool {
    let (w, h) = m.size();
    x >= 0 && y >= 0 && x < w && y < h
}

/// The substeps a tick the frame affords (data/budget.toml, ADR 0040), for [`resist::v_solver`].
pub fn substeps_affordable() -> f32 {
    const BUDGET: &str = include_str!("../../../data/budget.toml");
    BUDGET
        .lines()
        .find_map(|l| l.strip_prefix("substeps_affordable"))
        .and_then(|r| r.trim_start().strip_prefix('='))
        .and_then(|r| r.split('#').next())
        .and_then(|r| r.trim().parse().ok())
        .unwrap_or(1.0)
}

/// The game's whole state: the sprayed particles, what is in flight, the hand-off and its ledger, and the one
/// stream of draws.
pub struct Play {
    pub impacts: Impacts,
    pub flight: Flight,
    pub handoff: Handoff,
    pub draws: Draws,
    pub guns: Vec<Gun>,
}

impl Play {
    pub fn new(seed: u64) -> Result<Play, String> {
        Ok(Play { impacts: Impacts::default(), flight: Flight::default(), handoff: Handoff::default(), draws: Draws::new(seed), guns: guns::builtin()? })
    }

    /// Clears what is in flight and the damage carried for a new world; the draws, counts and ledger run on.
    pub fn clear(&mut self) {
        self.impacts.held.clear();
        self.flight.clear();
        self.handoff.damage.clear();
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
            self.flight.lob(g, &self.guns[g], (x, y), [0.0, 0.0], fuse_s);
        }
    }

    /// One step of `dt` seconds for everything in flight, through the matter, then the hand-off's resolve: the
    /// tick's impulses to the matter, the broken cells' chips (reported as [`Flown::Chip`]) and the lifted pixels.
    pub fn fly(&mut self, m: &mut impl Matter, dt: f32) -> Vec<Flown> {
        self.handoff.begin();
        let mut out = self.flight.step(m, &mut self.handoff, &mut self.draws, &self.guns, dt);
        self.handoff.resolve(m);
        self.flight.lifted(&self.handoff, m.pixel_m());
        for e in self.handoff.events.as_chunks::<6>().0 {
            out.push(Flown::Chip { at: [e[1], e[2]], v: [e[3], e[4]], material: e[5] as u16 });
        }
        out
    }

    /// The particles sprayed since the last tick, placed; once a tick, after the engine's.
    pub fn place(&mut self, m: &mut impl Matter) {
        self.impacts.place_held(m);
    }
}
