//! The game's rules as physical laws (pixel-game-4#14), on a plain grid of the real materials: a round stops on
//! steel, buries itself in sand, slows in water by the decay law; the energy it carries in is the energy accounted
//! out; a seed fixes every event.

use jp_materials::{Family, MaterialId, Table};
use jp_play::impact::{SPARK, Strike, strike};
use jp_play::{Cell, Draws, Flown, Impacts, Kind, Matter, Play, Props};

const PIXEL_M: f32 = 0.015;
const TICK_S: f32 = 1.0 / 60.0;

/// A world of pixels in the builtin materials. Loose matter kicked or particles placed fly off the grid: the grid
/// keeps only what lies still.
struct Grid {
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
    kicks: usize,
    placed: Vec<([f32; 2], u16)>,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { w, h, cells: vec![empty; (w * h) as usize], table: Table::builtin().unwrap(), kicks: 0, placed: Vec::new() }
    }

    fn id(&self, name: &str) -> u16 {
        self.table.id(name).unwrap().0
    }

    /// `name` over x0..x1, y0..y1.
    fn fill(&mut self, name: &str, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
        let material = self.id(name);
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in y0..y1 {
            for x in x0..x1 {
                self.cells[(y * self.w + x) as usize] = Cell { kind, material };
            }
        }
    }

    fn count(&self, name: &str) -> usize {
        let m = self.id(name);
        self.cells.iter().filter(|c| c.material == m && c.kind != Kind::Empty).count()
    }

    fn clear(&mut self, x: i32, y: i32) {
        self.cells[(y * self.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
    }
}

impl Matter for Grid {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        PIXEL_M
    }
    fn gravity_m_s2(&self) -> f32 {
        9.81
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        self.cells[(y * self.w + x) as usize]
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
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        self.kicks += 1;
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
    fn place(&mut self, x: f32, y: f32, _: [f32; 2], material: u16) -> bool {
        self.placed.push(([x, y], material));
        true
    }
}

const RIFLE_KG: f32 = 0.004;
const RIFLE_M_S: f32 = 900.0;

fn energy(mass_kg: f32, v: [f32; 2]) -> f32 {
    0.5 * mass_kg * (v[0] * v[0] + v[1] * v[1])
}

/// One rifle round fired level along +x from (x, 40) a tick at a time until it stops, ten at most.
fn fire_level(g: &mut Grid, im: &mut Impacts, x: f32) -> Vec<Strike> {
    let mut draws = Draws::new(1);
    let (mut p, mut v) = ((x, 40.5), [RIFLE_M_S, 0.0]);
    let mut out = Vec::new();
    for _ in 0..10 {
        let s = strike(g, im, &mut draws, p, v, RIFLE_KG, TICK_S);
        p = (s.end[0], s.end[1]);
        v = [s.end[2], s.end[3]];
        out.push(s);
        if v == [0.0, 0.0] {
            break;
        }
    }
    out
}

#[test]
fn a_round_stops_on_steel() {
    let mut g = Grid::new(400, 80);
    g.fill("steel", (300, 0), (320, 80));
    let mut im = Impacts::default();
    let s = fire_level(&mut g, &mut im, 10.0);
    let last = s.last().unwrap();
    assert_eq!(&last.end[2..], &[0.0, 0.0], "stopped");
    assert!(last.end[0] < 300.0 && last.end[0] > 298.0, "on the face, at {}", last.end[0]);
    assert_eq!(last.chips(), 0, "nothing breaks steel");
    assert_eq!(g.count("steel"), 20 * 80);
    let sparks = last.events.as_chunks::<6>().0.iter().filter(|e| e[0] == SPARK).count();
    assert_eq!(sparks, 6);
    let e0 = energy(RIFLE_KG, [RIFLE_M_S, 0.0]);
    assert!((last.glanced_j - e0).abs() < 1e-3 * e0, "all {e0} J left at the face: {}", last.glanced_j);
}

#[test]
fn a_round_buries_itself_in_sand_and_its_energy_is_the_sand_it_throws() {
    let mut g = Grid::new(400, 80);
    g.fill("sand", (100, 0), (400, 80));
    let before = g.count("sand");
    let mut im = Impacts::default();
    let s = fire_level(&mut g, &mut im, 10.0);
    let last = s.last().unwrap();
    assert_eq!(&last.end[2..], &[0.0, 0.0], "stopped");
    let depth = last.end[0] - 100.0;
    assert!(depth > 0.0 && depth < 300.0, "inside the sand, {depth} px in");
    let thrown = before - g.count("sand");
    assert_eq!(g.kicks, thrown, "every grain broken loose is kicked, once");
    // Energy in: the round's. Out: each thrown grain's impact_pa over its volume, and what the last carries as damage.
    let cost = Props::of(&g.table, g.id("sand")).unwrap().impact_pa * PIXEL_M.powi(3);
    let spent: f32 = s.iter().map(|s| s.spent_j).sum();
    let carried: f32 = im.damage.values().sum();
    let e0 = energy(RIFLE_KG, [RIFLE_M_S, 0.0]);
    assert!((spent - e0).abs() < 1e-3 * e0, "spent {spent} J of {e0}");
    assert!((thrown as f32 * cost + carried - spent).abs() < 1e-3 * e0, "{thrown} grains at {cost} J and {carried} carried, against {spent}");
    assert!(carried < cost, "damage short of one grain");
}

#[test]
fn a_round_slows_in_water_by_the_decay_law() {
    let (x0, x1) = (100, 200);
    let mut g = Grid::new(400, 80);
    g.fill("water", (x0, 0), (x1, 80));
    let mut im = Impacts::default();
    let mut draws = Draws::new(3);
    let v0 = [RIFLE_M_S, 0.0];
    let s = strike(&mut g, &mut im, &mut draws, (10.0, 40.5), v0, RIFLE_KG, TICK_S);
    assert!(s.end[0] > x1 as f32, "through the pool to {}", s.end[0]);
    let (e0, e1) = (energy(RIFLE_KG, v0), energy(RIFLE_KG, [s.end[2], s.end[3]]));
    // Energy falls as exp(-d / 0.3 m) over the d of water crossed: 1.5 m here, so to 0.67 %.
    let want = (-((x1 - x0) as f32) * PIXEL_M / 0.3).exp();
    assert!((e1 / e0 - want).abs() < 0.05 * want, "kept {} of its energy, the law says {want}", e1 / e0);
    assert!((s.wet_j + e1 - e0).abs() < 1e-3 * e0, "lost to the water {} J and kept {e1} of {e0}", s.wet_j);
    assert!(g.kicks > 0 && g.kicks <= 48, "the wake moves the water, bounded: {}", g.kicks);
    assert_eq!(s.end[3], 0.0, "level through still water");
}

#[test]
fn packed_ground_breaks_a_cell_at_a_time_and_accounts_for_every_joule() {
    let mut g = Grid::new(400, 80);
    g.fill("packed sand", (100, 0), (400, 80));
    let before = g.count("packed sand");
    let mut im = Impacts::default();
    let s = fire_level(&mut g, &mut im, 10.0);
    let broken = before - g.count("packed sand");
    assert!(broken > 0 && broken.is_multiple_of(2), "whole cells: {broken} pixels");
    let chips: usize = s.iter().map(Strike::chips).sum();
    assert_eq!(chips, g.placed.len(), "every chip reported is placed");
    assert!(g.placed.iter().all(|&(_, m)| m == g.id("sand")), "packed sand breaks to sand");
    let cost = Props::of(&g.table, g.id("packed sand")).unwrap().impact_pa * PIXEL_M.powi(3);
    let spent: f32 = s.iter().map(|s| s.spent_j).sum();
    let carried: f32 = im.damage.values().sum();
    let e0 = energy(RIFLE_KG, [RIFLE_M_S, 0.0]);
    let out: f32 = s.iter().map(|s| s.spent_j + s.glanced_j + s.wet_j).sum();
    let left = energy(RIFLE_KG, [s.last().unwrap().end[2], s.last().unwrap().end[3]]);
    assert!((out + left - e0).abs() < 1e-3 * e0, "{out} J out and {left} kept of {e0}");
    assert!((broken as f32 * cost + carried - spent).abs() < 1e-3 * e0, "{broken} px at {cost} J and {carried} carried, against {spent}");
}

/// A shotgun and a grenade into a world of every kind of matter, ticks on: the flights as numbers.
fn run(seed: u64) -> (Vec<f32>, usize, usize) {
    let mut g = Grid::new(400, 120);
    g.fill("sod", (0, 0), (400, 20));
    g.fill("water", (150, 20), (220, 40));
    g.fill("sand", (250, 20), (300, 60));
    g.fill("brick", (330, 20), (345, 100));
    g.fill("steel", (380, 20), (400, 120));
    let mut p = Play::new(seed).unwrap();
    let mut seen = Vec::new();
    let (mut blasts, mut chips) = (0, 0);
    for t in 0..240 {
        if t % 40 == 0 {
            p.fire(1, 20.0, 60.0, -0.1 + 0.01 * t as f32);
        }
        if t == 5 {
            p.fire(2, 20.0, 60.0, 0.6);
        }
        for f in p.fly(&mut g, TICK_S) {
            match f {
                Flown::Round { id, strike, .. } => {
                    chips += strike.chips();
                    seen.push(id as f32);
                    seen.extend(strike.floats());
                }
                Flown::Blast { at } => {
                    blasts += 1;
                    seen.extend(at);
                }
            }
        }
        p.place(&mut g);
    }
    (seen, blasts, chips)
}

#[test]
fn a_seed_fixes_every_event() {
    let (a, blasts, chips) = run(7);
    let (b, ..) = run(7);
    let (c, ..) = run(8);
    assert_eq!(blasts, 1, "the grenade bursts once");
    assert!(chips > 0, "something broke");
    assert_eq!(a, b, "same seed, same flights");
    assert_ne!(a, c, "another seed, other flights");
    assert!(a.iter().all(|v| v.is_finite()));
}

#[test]
fn a_shot_carries_the_momentum_of_its_rounds() {
    let mut p = Play::new(1).unwrap();
    let impulse = p.fire(1, 20.0, 60.0, 0.0);
    let sum: f32 = p.flight.rounds.iter().map(|r| r.mass_kg * r.v[0].hypot(r.v[1])).sum();
    assert_eq!(p.flight.rounds.len(), 9);
    assert!((impulse - sum).abs() < 1e-6, "{impulse} N s against {sum}");
    let g = &p.guns[1];
    assert!(p.flight.rounds.iter().all(|r| (r.v[0].hypot(r.v[1]) / g.speed_m_s - 1.0).abs() <= 0.02 + 1e-6), "inside the jitter");
    assert!(p.flight.rounds.iter().all(|r| r.v[1].atan2(r.v[0]).abs() <= g.spread_rad + 1e-6), "inside the spread");
}

#[test]
fn a_grenade_falls_rests_on_the_ground_and_bursts_into_its_fragments() {
    let mut g = Grid::new(200, 100);
    g.fill("sod", (0, 0), (200, 20));
    let mut p = Play::new(1).unwrap();
    p.lob(100.0, 80.0, 1.0);
    let mut burst = None;
    for t in 0..120 {
        for f in p.fly(&mut g, TICK_S) {
            if let Flown::Blast { at } = f {
                burst = Some((t, at));
            }
        }
        if burst.is_some() {
            break;
        }
    }
    let (t, at) = burst.expect("burst");
    assert!((59..=60).contains(&t), "a 1 s fuse is 60 ticks: {t}");
    assert!(at[1] >= 20.0 && at[1] < 22.0, "resting on the sod at y {}", at[1]);
    let frags = p.guns[2].frags as usize;
    assert_eq!(p.flight.rounds.len(), frags);
    assert!(p.flight.nades.is_empty());
    let speeds: Vec<f32> = p.flight.rounds.iter().map(|r| r.v[0].hypot(r.v[1])).collect();
    assert!(speeds.iter().all(|s| (s - p.guns[2].frag_speed_m_s()).abs() < 1e-2));
    let net = p.flight.rounds.iter().fold([0.0f32; 2], |a, r| [a[0] + r.v[0], a[1] + r.v[1]]);
    assert!(net[0].hypot(net[1]) < 0.02 * p.guns[2].frag_speed_m_s() * frags as f32, "fragments spread evenly: net {net:?}");
}
