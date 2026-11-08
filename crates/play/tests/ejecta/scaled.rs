//! A plain grid of one real material at a world scale, and every weapon fired into it the way the browser ticks (fly,
//! then place), with each launch recorded by channel (pixel-game-4#263, #264). Shared by the ejecta measurement
//! (examples/ejecta.rs) and its cases (tests/ejecta.rs); each uses its own part of it.
#![allow(dead_code)]

use jp_materials::{Family, MaterialId, Settings, Table};
use jp_play::impact::{DUST, FRAG, PUFF, SPARK};
use jp_play::{Cell, Flown, Kind, Matter, Play, Props, blast};

/// The grid, pixels, and the ground's top.
pub const W: i32 = 480;
pub const H: i32 = 260;
pub const TOP: i32 = 120;
/// Shots a case: each at its own x, far enough apart that no crater meets the last.
pub const SHOTS: [f32; 4] = [90.0, 190.0, 290.0, 390.0];
/// The muzzle sits this far back along the aim from where the shot meets the ground, px: past the muzzle gas's reach
/// at every scale measured, so only the strike throws anything.
pub const STANDOFF_PX: f32 = 40.0;
/// Aimed this far below the horizontal, rad.
pub const DIVE_RAD: f32 = std::f32::consts::FRAC_PI_3;
/// Ticks a case runs at most, and the laser's ticks on.
pub const TICKS_MAX: u32 = 1800;
pub const LASER_TICKS: u32 = 60;

/// The world: one material up to [`TOP`], air above, at world scale `k` (a pixel of 0.015 k m).
pub struct Grid {
    cells: Vec<Cell>,
    table: Table,
    s: f32,
    k: f32,
    g: f32,
    calm: f32,
    /// (channel, vx, vy) m/s.
    out: Vec<Launch>,
}

impl Grid {
    fn new(k: f32, settings: &Settings) -> Grid {
        let s = 0.015 * k;
        // The GPU's calm at default quality: its least substeps a tick times cfl matter cells (two pixels) a substep.
        let dt = 1.0 / settings.tick_hz as f32;
        let lo = (dt / settings.matter.max_substep_s).ceil().max(1.0);
        let calm = lo * settings.matter.cfl * 2.0 * s / dt;
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { cells: vec![empty; (W * H) as usize], table: Table::builtin().unwrap(), s, k, g: settings.gravity_m_s2, calm, out: vec![] }
    }
    fn fill(&mut self, name: &str) -> u16 {
        let material = self.table.id(name).unwrap().0;
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in 0..TOP {
            for x in 0..W {
                self.cells[(y * W + x) as usize] = Cell { kind, material };
            }
        }
        material
    }
    fn clear(&mut self, x: i32, y: i32) {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            self.cells[(y * W + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
        }
    }
}

impl Matter for Grid {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (W, H)
    }
    fn pixel_m(&self) -> f32 {
        self.s
    }
    fn world_scale(&self) -> f32 {
        self.k
    }
    fn gravity_m_s2(&self) -> f32 {
        self.g
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        self.cells[(y * W + x) as usize]
    }
    fn props(&self, material: u16) -> Option<Props> {
        Props::of(&self.table, material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        (x & !1, y & !1)
    }
    fn room(&self) -> bool {
        true
    }
    fn kick(&mut self, _: i32, _: i32, v: [f32; 2]) -> bool {
        self.out.push(("kicked", v[0], v[1], 0.0, 0));
        true
    }
    fn push(&mut self, _: i32, _: i32, dv: [f32; 2], _: u8) -> bool {
        self.out.push(("pushed", dv[0], dv[1], 0.0, 0));
        true
    }
    fn vacate(&mut self, x: i32, y: i32) {
        self.clear(x, y);
    }
    fn break_cell(&mut self, _: (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            self.clear(x, y);
        }
    }
    fn place(&mut self, _: f32, _: f32, v: [f32; 2], _: u16) -> bool {
        self.out.push(("placed", v[0], v[1], 0.0, 0));
        true
    }
    fn calm_m_s(&self) -> f32 {
        self.calm
    }
}

pub type Launch = (&'static str, f32, f32, f32, u16);

/// One case: what was launched, the puffs (source, radius px, soot kg, heat J) and the pixels dug.
pub struct Case {
    /// Channel, vx, vy m/s, and for a drawn piece its diameter m and material (0 for the solver's matter).
    pub launches: Vec<Launch>,
    pub puffs: Vec<(&'static str, f32, f32, f32)>,
    pub dug: Vec<(i32, i32)>,
    /// Each shot's crater radius, px: the carved cavity's in ground, the pushed disc's in grains and liquid, a blast's
    /// reach.
    pub radius: Vec<f32>,
}

fn events(c: &mut Case, ev: &[f32], from: &'static str) {
    for e in ev.as_chunks::<6>().0 {
        match e[0] {
            k if k == SPARK => c.launches.push(("spark", e[3], e[4], SPARK_D_M, e[5] as u16)),
            k if k == FRAG => c.launches.push(("frag", e[3], e[4], (e[5] % 32.0) * 1e-3, (e[5] / 32.0).floor() as u16)),
            k if k == DUST => c.launches.push(("dust", e[3], e[4], 0.0, 0)),
            k if k == PUFF => c.puffs.push((from, e[3], e[4], e[5])),
            _ => {}
        }
    }
}

pub fn run(weapon: &str, target: &str, k: f32, settings: &Settings) -> Case {
    run_aimed(weapon, target, k, settings, DIVE_RAD)
}

/// [`run`], each round aimed `dive_rad` below the horizontal from [`STANDOFF_PX`] back along its line.
pub fn run_aimed(weapon: &str, target: &str, k: f32, settings: &Settings, dive_rad: f32) -> Case {
    let mut g = Grid::new(k, settings);
    let material = g.fill(target);
    let mut play = Play::new(7).unwrap();
    play.at_scale(k).unwrap();
    let dt = 1.0 / settings.tick_hz as f32;
    let s = g.s;
    let mut c = Case { launches: vec![], puffs: vec![], dug: vec![], radius: vec![] };
    let aim = -dive_rad;
    let back = |x: f32| (x - STANDOFF_PX * aim.cos(), TOP as f32 + STANDOFF_PX * dive_rad.sin());
    match weapon {
        "charge" => {
            // A 32 g charge at x1 taken by the charge's law, k^3: the crater the same pixels at every scale.
            let w = 0.032 * k * k * k;
            for &x in &SHOTS {
                let (b, mut heave) = blast::detonate(&g, &play.charge, (x, TOP as f32 + 0.5), w, dt);
                c.puffs.push(("blast", b.puff[2] / s, b.puff[3], b.puff[4]));
                c.radius.push(b.reach_m / s);
                while !heave.step(&mut g) {}
            }
        }
        "laser" => {
            let row = play.laser.row.clone();
            let melt = g.table.id(&row.melt).map(|m| m.0);
            for &x in &SHOTS {
                let at = back(x);
                for t in 0..LASER_TICKS {
                    let shot = play.laser.fire(&mut g, at, aim, row.power_w, row.diameter_mm * 1e-3, melt, f64::from(t) * f64::from(dt), dt);
                    c.puffs.extend(shot.puffs.iter().map(|p| ("laser", p[2] / s, p[3], p[4])));
                }
                play.laser.release();
            }
        }
        _ => {
            let gun = play.guns.iter().position(|r| r.name == weapon).unwrap_or_else(|| panic!("no row {weapon}"));
            for &x in &SHOTS {
                let (mx, my) = back(x);
                play.fire(gun, mx, my, aim);
                let mut r = 0.0f32;
                for _ in 0..TICKS_MAX {
                    for f in play.fly(&mut g, dt) {
                        match f {
                            Flown::Round { strike, .. } => {
                                r = r.max(strike.carved.radius_px).max((2.0 * strike.pushed as f32 / std::f32::consts::PI).sqrt());
                                events(&mut c, &strike.events, "impact");
                            }
                            Flown::Muzzle { strike, .. } => events(&mut c, &strike.events, "muzzle"),
                            Flown::Blast { blast: b, .. } => {
                                r = r.max(b.reach_m / s);
                                c.puffs.push(("blast", b.puff[2] / s, b.puff[3], b.puff[4]));
                            }
                            Flown::Exhaust { puffs } => c.puffs.extend(puffs.iter().map(|p| ("exhaust", p[2] / s, p[3], p[4]))),
                        }
                    }
                    play.place(&mut g);
                    if play.flight.rounds.is_empty() && play.flight.nades.is_empty() && play.flight.heaves.is_empty() {
                        break;
                    }
                }
                c.radius.push(r);
            }
        }
    }
    c.launches.append(&mut g.out);
    for y in 0..TOP {
        for x in 0..W {
            if g.at(x, y).material != material || g.at(x, y).kind == Kind::Empty {
                c.dug.push((x, y));
            }
        }
    }
    c
}

/// The overlay's spark diameter, m: the median of public/viewer/sparks.js's log-uniform 0.3 to 1 mm.
pub const SPARK_D_M: f32 = 5.48e-4;
