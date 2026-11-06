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
    scorched: Vec<(i32, i32, u8)>,
    placed: Vec<([f32; 2], u16)>,
    pushed: Vec<(i32, i32, [f32; 2])>,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid {
            w,
            h,
            cells: vec![empty; (w * h) as usize],
            table: Table::builtin().unwrap(),
            kicks: 0,
            scorched: Vec::new(),
            placed: Vec::new(),
            pushed: Vec::new(),
        }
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
    fn table(&self) -> &Table {
        &self.table
    }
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
    fn push(&mut self, x: i32, y: i32, dv: [f32; 2], level: u8) -> bool {
        self.pushed.push((x, y, dv));
        if level > 0 {
            self.scorched.push((x, y, level));
        }
        true
    }
    fn kick_scorched(&mut self, x: i32, y: i32, v: [f32; 2], level: u8) -> bool {
        self.scorched.push((x, y, level));
        self.kick(x, y, v)
    }
    fn scorch(&mut self, x: i32, y: i32, level: u8) -> bool {
        self.scorched.push((x, y, level));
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
const RIFLE_M: f32 = 0.0057;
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
        let s = strike(g, im, &mut draws, p, v, RIFLE_KG, RIFLE_M, TICK_S);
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
    // sparks_per_hit 5 for steel, the rifle's whole energy, spread 0.4 either way before the draw rounds it (#206).
    assert!((3..=7).contains(&sparks), "a stop on steel throws a handful of sparks: {sparks}");
    let steel = f32::from(g.id("steel"));
    assert!(last.events.as_chunks::<6>().0.iter().filter(|e| e[0] == SPARK).all(|e| e[5] == steel), "each spark names steel");
    let e0 = energy(RIFLE_KG, [RIFLE_M_S, 0.0]);
    assert!((last.glanced_j - e0).abs() < 1e-3 * e0, "all {e0} J left at the face: {}", last.glanced_j);
}

/// Sparks a rifle round throws boring into `name`, one round on a fresh slab per seed.
fn bored_sparks(name: &str, seeds: u64) -> Vec<usize> {
    (1..=seeds)
        .map(|seed| {
            let mut g = Grid::new(400, 80);
            g.fill(name, (100, 0), (400, 80));
            let mut im = Impacts::default();
            let mut draws = Draws::new(seed);
            let s = strike(&mut g, &mut im, &mut draws, (10.0, 40.5), [RIFLE_M_S, 0.0], RIFLE_KG, RIFLE_M, TICK_S);
            s.events.as_chunks::<6>().0.iter().filter(|e| e[0] == SPARK).count()
        })
        .collect()
}

#[test]
fn concrete_throws_a_spark_now_and_then_and_soil_none() {
    // sparks_per_hit 0.6 for concrete (#206): a round boring in throws at most a couple, often none, about 0.6 a round.
    let c = bored_sparks("concrete", 40);
    assert!(c.iter().all(|&n| n <= 2), "at most a couple a round: {c:?}");
    let total: usize = c.iter().sum();
    assert!((10..=40).contains(&total), "about 24 in 40 rounds: {total}");
    assert_eq!(bored_sparks("soil", 10).iter().sum::<usize>(), 0, "soil throws none");
}

/// A round of `kg` and `mm` calibre fired level at `v` m/s from x = 10 into `name` from x = 100, until it stops (or
/// slows under `ROUND_SPENT`), up to 40 ticks: the strikes and the depth it reached, px.
fn bore(g: &mut Grid, kg: f32, mm: f32, v: f32) -> (Vec<Strike>, f32) {
    let mut im = Impacts::default();
    let mut draws = Draws::new(1);
    let (mut p, mut vel) = ((10.0, 40.5), [v, 0.0]);
    let mut out = Vec::new();
    for _ in 0..40 {
        let s = strike(g, &mut im, &mut draws, p, vel, kg, mm * 1e-3, TICK_S);
        p = (s.end[0], s.end[1]);
        vel = [s.end[2], s.end[3]];
        out.push(s);
        if vel[0].hypot(vel[1]) < 30.0 {
            break;
        }
    }
    (out, p.0 - 100.0)
}

fn within(got_m: f32, want_m: f32, what: &str) {
    assert!((got_m / want_m - 1.0).abs() <= 0.30, "{what}: {:.1} cm, wanted {:.1} cm +-30%", got_m * 100.0, want_m * 100.0);
}

#[test]
fn the_closed_form_depth_matches_the_march() {
    // A uniform slab, no crater to speak of beside it: the march must land on D = m / (cd rho A) ln(1 + cd rho v^2 / 2R).
    let mut g = Grid::new(900, 80);
    g.fill("sand", (100, 0), (900, 80));
    let p = Props::of(&g.table, g.id("sand")).unwrap();
    let (kg, d) = (0.004f32, 0.0057f32);
    let area = std::f32::consts::PI * 0.25 * d * d * jp_play::impact::GRANULAR_AREA;
    let want = jp_play::impact::poncelet_depth_m(900.0, kg, area, p.density_kg_m3, p.impact_pa, jp_play::impact::CD_SOLID);
    let (_, px) = bore(&mut g, kg, 5.7, 900.0);
    assert!((px * PIXEL_M / want - 1.0).abs() < 0.05, "marched {:.2} cm, closed form {:.2} cm", px * PIXEL_M * 100.0, want * 100.0);
}

#[test]
fn a_762_ball_goes_126_mm_into_loose_sand() {
    // Measured: 7.62x51 ball (9.65 g, 7.82 mm, 845 m/s) in dry sand, 126 mm (Materials 2020, PMC7699796).
    let mut g = Grid::new(900, 80);
    g.fill("sand", (100, 0), (900, 80));
    let (strikes, px) = bore(&mut g, 0.00965, 7.82, 845.0);
    within(px * PIXEL_M, 0.126, "7.62 ball in sand");
    assert!(strikes.last().unwrap().end[2] < 30.0, "stopped");
}

#[test]
fn a_556_round_goes_a_hand_into_sand_and_a_9mm_half_that() {
    // 5.56 in sand: 10.8 cm (ADR 0066, from the same measurements). 9 mm: no measured figure was found, so the
    // model's own 5.4 cm is held, to show the ordering and the order of magnitude.
    let mut g = Grid::new(900, 80);
    g.fill("sand", (100, 0), (900, 80));
    let (_, rifle) = bore(&mut g, 0.004, 5.7, 900.0);
    within(rifle * PIXEL_M, 0.108, "5.56 in sand");
    let mut g = Grid::new(900, 80);
    g.fill("sand", (100, 0), (900, 80));
    let (_, pistol) = bore(&mut g, 0.008, 9.0, 360.0);
    within(pistol * PIXEL_M, 0.054, "9 mm in sand");
    assert!(pistol < rifle, "the pistol round is shorter than the rifle's");
}

#[test]
fn a_rifle_round_in_water_stops_metres_in() {
    // DTIC AD0713445: 5.56 ball effective to about 11 ft (3.4 m), 7.62 ball about 15 ft (4.6 m).
    for (kg, mm, v, want) in [(0.004, 5.7, 900.0, 3.35), (0.00965, 7.82, 845.0, 4.57)] {
        let mut g = Grid::new(900, 80);
        g.fill("water", (100, 0), (900, 80));
        let (_, px) = bore(&mut g, kg, mm, v);
        within(px * PIXEL_M, want, "rifle round in water");
    }
}

#[test]
fn energy_is_accounted_in_sand_and_in_packed_ground() {
    for name in ["sand", "packed sand", "concrete"] {
        let mut g = Grid::new(900, 80);
        g.fill(name, (100, 0), (900, 80));
        let (s, _) = bore(&mut g, RIFLE_KG, 5.7, RIFLE_M_S);
        let e0 = energy(RIFLE_KG, [RIFLE_M_S, 0.0]);
        let out: f32 = s.iter().map(|s| s.spent_j + s.glanced_j + s.wet_j).sum();
        let l = s.last().unwrap();
        let left = energy(RIFLE_KG, [l.end[2], l.end[3]]);
        assert!((out + left - e0).abs() < 2e-3 * e0, "{name}: {out} J out and {left} kept of {e0}");
        assert!(s.iter().map(|s| s.depth_px).sum::<f32>() > 0.0, "{name}: went in");
    }
}

#[test]
fn a_round_slows_in_water_by_the_drag_law() {
    let (x0, x1) = (100, 200);
    let mut g = Grid::new(400, 80);
    g.fill("water", (x0, 0), (x1, 80));
    let mut im = Impacts::default();
    let mut draws = Draws::new(3);
    let v0 = [RIFLE_M_S, 0.0];
    let s = strike(&mut g, &mut im, &mut draws, (10.0, 40.5), v0, RIFLE_KG, RIFLE_M, TICK_S);
    assert!(s.end[0] > x1 as f32, "through the pool to {}", s.end[0]);
    let (e0, e1) = (energy(RIFLE_KG, v0), energy(RIFLE_KG, [s.end[2], s.end[3]]));
    // v falls as exp(-cd rho A l / 2m), so the energy as exp(-cd rho A l / m).
    let area = std::f32::consts::PI * 0.25 * RIFLE_M * RIFLE_M;
    let want = (-jp_play::impact::CD_LIQUID * 1000.0 * area * ((x1 - x0) as f32 * PIXEL_M) / RIFLE_KG).exp();
    assert!((e1 / e0 - want).abs() < 0.05 * want, "kept {} of its energy, the law says {want}", e1 / e0);
    assert!((s.wet_j + e1 - e0).abs() < 1e-3 * e0, "lost to the water {} J and kept {e1} of {e0}", s.wet_j);
    assert!(!g.pushed.is_empty() && g.pushed.len() <= 800, "the wake moves the water, bounded: {}", g.pushed.len());
    assert_eq!(s.end[3], 0.0, "level through still water");
}

#[test]
fn packed_ground_breaks_a_cell_at_a_time() {
    let mut g = Grid::new(900, 80);
    g.fill("packed sand", (100, 0), (900, 80));
    let before = g.count("packed sand");
    let mut im = Impacts::default();
    // One round's crater fills less than half a cell of the slice (#166); its damage carries, and the next on the same
    // line breaks what the two together fill half of.
    let mut s = fire_level(&mut g, &mut im, 10.0);
    let one = before - g.count("packed sand");
    s.extend(fire_level(&mut g, &mut im, 10.0));
    let broken = before - g.count("packed sand");
    assert!(!im.damage.is_empty() || one > 0, "the first round leaves damage");
    assert!(broken > 0 && broken.is_multiple_of(2), "whole cells: {broken} pixels");
    let chips: usize = s.iter().map(Strike::chips).sum();
    assert_eq!(chips, g.placed.len(), "every chip reported is placed");
    assert!(g.placed.iter().all(|&(_, m)| m == g.id("sand")), "packed sand breaks to sand");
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
    let (mut blasts, mut hits) = (0, 0);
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
                    hits += usize::from(strike.spent_j + strike.glanced_j + strike.wet_j > 0.0);
                    seen.push(id as f32);
                    seen.extend(strike.floats());
                }
                Flown::Blast { at, .. } => {
                    blasts += 1;
                    seen.extend(at);
                }
                Flown::Muzzle { at, strike, .. } => {
                    hits += usize::from(strike.spent_j + strike.glanced_j + strike.wet_j > 0.0);
                    seen.extend(at);
                    seen.extend(strike.events);
                }
                Flown::Exhaust { puffs } => seen.extend(puffs.into_iter().flatten()),
            }
        }
        p.place(&mut g);
    }
    (seen, blasts, hits)
}

#[test]
fn a_seed_fixes_every_event() {
    let (a, blasts, hits) = run(7);
    let (b, ..) = run(7);
    let (c, ..) = run(8);
    assert_eq!(blasts, 1, "the grenade bursts once");
    assert!(hits > 0, "material was struck; fracture has separate law tests");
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
            if let Flown::Blast { at, .. } = f {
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
    let inherited = p.flight.object_samples[0].velocity_m_s;
    let speeds: Vec<f32> = p.flight.rounds.iter().map(|r| (r.v[0] - inherited[0]).hypot(r.v[1] - inherited[1])).collect();
    assert!(speeds.iter().all(|s| (s - p.guns[2].frag_speed_m_s).abs() < 1e-2));
    let net = p.flight.rounds.iter().fold([0.0f32; 2], |a, r| [a[0] + r.v[0] - inherited[0], a[1] + r.v[1] - inherited[1]]);
    assert!(net[0].hypot(net[1]) < 0.02 * p.guns[2].frag_speed_m_s * frags as f32, "fragments spread evenly: net {net:?}");
}

/// One shot of gun `name` fired level along +x at `into` (its face at x = 100) from `x`, the flights run to rest:
/// penetration px, crater radius px (the largest of the rounds', the muzzle's), cells thrown, fastest throw m/s and
/// dust events.
fn shoot(name: &str, into: &str, x: f32) -> (f32, f32, u32, f32, usize) {
    let mut g = Grid::new(900, 120);
    g.fill(into, (100, 0), (900, 120));
    let mut p = Play::new(5).unwrap();
    let gun = p.guns.iter().position(|g| g.name == name).unwrap();
    p.fire(gun, x, 60.5, 0.0);
    let (mut deep, mut crater, mut ej, mut vmax, mut dust) = (0.0f32, 0.0f32, 0u32, 0.0f32, 0usize);
    for _ in 0..40 {
        for f in p.fly(&mut g, TICK_S) {
            let st = match &f {
                Flown::Round { strike, .. } | Flown::Muzzle { strike, .. } => strike,
                Flown::Blast { .. } | Flown::Exhaust { .. } => continue,
            };
            if let Flown::Round { .. } = f {
                deep = deep.max(st.end[0] - 100.0);
            }
            crater = crater.max(st.push_vmax);
            ej += st.pushed;
            vmax = vmax.max(st.push_vmax);
            dust += st.dust();
        }
    }
    (deep, crater, ej, vmax, dust)
}

/// Each gun into sand and water at point blank (muzzle 2 px off the face, 3 cm) and about a metre off: the numbers a
/// player sees, printed with `--nocapture`, and the orderings they must keep.
#[test]
fn the_shot_table() {
    println!("{:8} {:6} {:>6} {:>10} {:>9} {:>7} {:>7} {:>5}", "gun", "into", "range", "depth px", "crater px", "ejecta", "vmax", "dust");
    for name in ["rifle", "pistol", "shotgun"] {
        let mut sand = Vec::new();
        for into in ["sand", "water"] {
            for (label, x) in [("blank", 98.0), ("1 m", 33.0)] {
                let r = shoot(name, into, x);
                println!("{name:8} {into:6} {label:>6} {:10.1} {:9.1} {:7} {:7.2} {:5}", r.0, r.1, r.2, r.3, r.4);
                if into == "sand" {
                    sand.push(r);
                }
            }
        }
        assert!(sand[0].2 > sand[1].2, "{name}: the muzzle blast throws more at point blank ({} against {})", sand[0].2, sand[1].2);
        assert!(sand[0].3 <= jp_play::impact::EJECT_MAX_M_S + 1e-3, "{name}: ceilings hold");
    }
}

#[test]
fn a_hit_stains_the_matter_it_strikes_and_a_point_blank_shot_burns_it() {
    let level = |x: f32| {
        let mut g = Grid::new(900, 120);
        g.fill("sand", (100, 0), (900, 120));
        let mut p = Play::new(5).unwrap();
        p.fire(0, x, 60.5, 0.0);
        for _ in 0..4 {
            p.fly(&mut g, TICK_S);
        }
        g
    };
    let near = level(98.0);
    let far = level(33.0);
    assert!(!far.scorched.is_empty(), "the round stains its hit");
    assert!(near.scorched.len() > far.scorched.len(), "the powder burns a point-blank target as well: {} against {}", near.scorched.len(), far.scorched.len());
    assert!(near.scorched.iter().all(|&(x, _, l)| x >= 100 && (1..=15).contains(&l)), "levels are 1 to 15, on matter");
}

/// A round of `kg` and `mm` calibre fired level at `v` m/s into `name` filling x >= 100 of a 80-row world, flown to a
/// stop with its liquid memory kept: the strikes' sums and the depth, px.
fn bore_wet(name: &str, kg: f32, mm: f32, v: f32) -> (Strike, f32) {
    let mut g = Grid::new(1400, 120);
    g.fill(name, (100, 0), (1400, 120));
    let mut im = Impacts::default();
    let mut draws = Draws::new(1);
    let mut wet = jp_play::impact::Wet::default();
    let (mut p, mut vel) = ((10.0, 60.5), [v, 0.0]);
    let mut sum = Strike::default();
    for _ in 0..200 {
        let s = jp_play::impact::strike_wet(&mut g, &mut im, &mut draws, p, vel, kg, mm * 1e-3, TICK_S, &mut wet);
        p = (s.end[0], s.end[1]);
        vel = [s.end[2], s.end[3]];
        sum.p_lost[0] += s.p_lost[0];
        sum.p_lost[1] += s.p_lost[1];
        sum.p_given[0] += s.p_given[0];
        sum.p_given[1] += s.p_given[1];
        sum.p_slice[0] += s.p_slice[0];
        sum.p_slice[1] += s.p_slice[1];
        sum.clipped_ns += s.clipped_ns;
        sum.radial_clipped_j += s.radial_clipped_j;
        sum.p_net[0] += s.p_net[0];
        sum.unhanded_ns += s.unhanded_ns;
        sum.push_j += s.push_j;
        sum.pushed += s.pushed;
        sum.spent_j += s.spent_j;
        sum.wet_j += s.wet_j;
        sum.raw_vmax = sum.raw_vmax.max(s.raw_vmax);
        sum.push_vmax = sum.push_vmax.max(s.push_vmax);
        if vel[0].hypot(vel[1]) < 30.0 {
            break;
        }
    }
    sum.depth_px = p.0 - 100.0;
    (sum, p.0 - 100.0)
}

/// The momentum a round loses to a liquid or a grain bed is what the matter is given, forward, within the share the
/// speed cap and the tick's rectangles could not hand on, which is counted; and the push's kinetic energy is a part of
/// what the round lost. Printed: per material, the round's momentum lost, given, clipped, the kinetic energy.
#[test]
fn the_matter_is_given_the_momentum_the_round_loses() {
    println!(
        "{:10} {:>9} {:>10} {:>10} {:>9} {:>8} {:>9} {:>8} {:>9}",
        "into", "lost N s", "given N s", "clipped", "share", "vmax raw", "KE J", "lost J", "cut KE J"
    );
    for name in ["sand", "gravel", "water"] {
        let (s, _) = bore_wet(name, RIFLE_KG, 5.7, RIFLE_M_S);
        // The slice's part: all of the loss in liquid, the column's share of the 3D sphere in grains (#166).
        let lost = s.p_slice[0];
        let given = s.p_given[0];
        let lost_j = s.spent_j + s.wet_j;
        println!(
            "{name:10} {lost:9.3} {given:10.3} {:10.3} {:8.0}% {:8.1} {:9.2} {lost_j:8.1} {:9.2}",
            s.clipped_ns,
            100.0 * given / lost,
            s.raw_vmax,
            s.push_j,
            s.radial_clipped_j
        );
        assert!(lost > 0.0 && lost <= s.p_lost[0] * 1.0001);
        println!("{name:10} slice share {:.3} of the {:.3} N s lost", lost / s.p_lost[0], s.p_lost[0]);
        assert!(given > 0.9 * lost && given < 1.02 * lost, "{name}: given {given} of {lost} N s forward");
        assert!(s.push_j < lost_j, "{name}: the push's kinetic energy is part of the energy lost");
    }
}

/// Every liquid in the table, three guns: where the round stops (or is slowed to 30 m/s), from the drag the liquid's own
/// density and viscosity give through Schiller-Naumann Cd(Re), and the momentum it takes up. No liquid is tuned.
/// Sources: Schiller and Naumann 1933 (Cd = 24/Re (1 + 0.15 Re^0.687), Re < 1000); Clift, Grace and Weber 1978 for the
/// range; DTIC AD0713445 and Wolberg's wound-ballistics gelatin and water tests for the metres a 5.56 round keeps going.
#[test]
fn every_liquid_stops_every_gun() {
    let liquids = ["water", "brine", "oil", "crude", "lava", "tar", "honey", "mercury", "oobleck", "liquid nitrogen", "baked beans"];
    let guns: [(&str, f32, f32, f32); 3] = [("rifle 5.56", 0.004, 5.7, 900.0), ("pistol 9mm", 0.008, 9.0, 360.0), ("buckshot", 0.0035, 8.4, 400.0)];
    println!("{:16} {:12} {:>8} {:>9} {:>8} {:>9} {:>10}", "liquid", "gun", "rho", "mu Pa s", "Re", "Cd", "stops m");
    let mut stops = std::collections::BTreeMap::new();
    for l in liquids {
        for (gun, kg, mm, v) in guns {
            let mut g = Grid::new(1400, 120);
            g.fill(l, (100, 0), (1400, 120));
            let id = g.id(l);
            let p = g.props(id).unwrap();
            let re = p.density_kg_m3 * v * mm * 1e-3 / p.viscosity_pa_s;
            let cd = jp_play::impact::liquid_cd(v, mm * 1e-3, p.density_kg_m3, p.viscosity_pa_s);
            let (s, px) = bore_wet(l, kg, mm, v);
            let m = px * PIXEL_M;
            println!(
                "{l:16} {gun:12} {:8.0} {:9.4} {re:8.0} {cd:9.2} {m:10.2}   given {:.0}% of {:.3} N s",
                p.density_kg_m3,
                p.viscosity_pa_s,
                100.0 * s.p_given[0] / s.p_lost[0].max(1e-9),
                s.p_lost[0]
            );
            stops.insert((l, gun), m);
        }
    }
    let w = |l, g| stops[&(l, g)];
    assert!((0.6..=1.6).contains(&w("water", "rifle 5.56")), "a rifle round breaks up in about a metre of water: {}", w("water", "rifle 5.56"));
    assert!((1.0..=2.8).contains(&w("water", "pistol 9mm")), "a pistol round about two metres: {}", w("water", "pistol 9mm"));
    for g in ["rifle 5.56", "pistol 9mm", "buckshot"] {
        assert!(w("lava", g) < w("water", g), "{g}: lava (2500 kg/m3, 300 Pa s) stops it sooner than water: {} against {}", w("lava", g), w("water", g));
        assert!(w("tar", g) < w("lava", g) * 1.01 || w("tar", g) < w("water", g), "{g}: tar stops it in less than water");
    }
}

/// A charge's pellets, fired from one point one after another into sand with the tick's rectangles shared out, bore the
/// same depth and are given the same number of pixels to push whatever their order: nothing vacates cells ahead of the
/// next pellet, and no pellet takes the rectangles the next one needs.
#[test]
fn a_shotgun_charge_bores_every_pellet_alike() {
    let mut g = Grid::new(400, 80);
    g.fill("sand", (100, 0), (400, 80));
    let mut im = Impacts { push_px: 900 / 9, ..Impacts::default() };
    let (mut depths, mut pushes) = (Vec::new(), Vec::new());
    for _ in 0..9 {
        let (s, px) = bore_in(&mut g, &mut im, 0.0035, 8.4, 400.0);
        pushes.push(s.pushed);
        depths.push(px);
    }
    println!("pellet depths px {depths:?}, pushes {pushes:?}");
    assert!(depths.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-3), "{depths:?}");
    assert!(pushes.windows(2).all(|w| w[0] == w[1]) && pushes[0] > 0, "{pushes:?}");
    assert!(pushes.iter().sum::<u32>() <= 1024, "within one tick's rectangles");
}

fn bore_in(g: &mut Grid, im: &mut Impacts, kg: f32, mm: f32, v: f32) -> (Strike, f32) {
    let mut draws = Draws::new(1);
    let mut wet = jp_play::impact::Wet::default();
    let (mut p, mut vel) = ((10.0, 40.5), [v, 0.0]);
    let mut sum = Strike::default();
    for _ in 0..200 {
        let s = jp_play::impact::strike_wet(g, im, &mut draws, p, vel, kg, mm * 1e-3, TICK_S, &mut wet);
        p = (s.end[0], s.end[1]);
        vel = [s.end[2], s.end[3]];
        sum.pushed += s.pushed;
        if vel[0].hypot(vel[1]) < 30.0 {
            break;
        }
    }
    (sum, p.0 - 100.0)
}

/// One round of each gun from a metre off into a face of concrete, sand and snow (#166): the crater in the slice. For
/// ground, the pixels broken, how deep the deepest is and how wide across the path the broken ones spread; for grains,
/// the pixels pushed, the farthest off the path pushed over 0.05 m/s and the fastest. Printed with `--nocapture`.
#[test]
fn the_crater_table() {
    println!("{:8} {:9} {:>7} {:>8} {:>8} {:>7} {:>8} {:>7}", "gun", "into", "broken", "depth px", "width px", "pushed", "reach px", "vmax");
    for name in ["rifle", "pistol"] {
        for into in ["concrete", "sand", "snow"] {
            let mut g = Grid::new(900, 120);
            g.fill(into, (100, 0), (900, 120));
            let before = g.count(into);
            let mut p = Play::new(5).unwrap();
            let gun = p.guns.iter().position(|g| g.name == name).unwrap();
            p.fire(gun, 33.0, 60.5, 0.0);
            let mut carved = jp_play::impact::Carved::default();
            let (mut frags, mut fv) = (0usize, Vec::new());
            // Puffs into the air (round four step 3): the crater's fines and the muzzle's smoke, soot kg and heat J.
            let (mut fines, mut smoke) = ([0.0f32; 2], [0.0f32; 2]);
            for _ in 0..40 {
                for f in p.fly(&mut g, TICK_S) {
                    if let Flown::Muzzle { strike, .. } = &f {
                        for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::PUFF) {
                            smoke = [smoke[0] + e[4], smoke[1] + e[5]];
                        }
                    }
                    if let Flown::Round { strike, .. } = f {
                        for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::PUFF) {
                            fines = [fines[0] + e[4], fines[1] + e[5]];
                        }
                        for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::FRAG) {
                            frags += 1;
                            fv.push(e[3].hypot(e[4]));
                        }
                        carved.drawn_kg += strike.carved.drawn_kg;
                        carved.undrawn_kg += strike.carved.undrawn_kg;
                        carved.cavity_kg += strike.carved.cavity_kg;
                        carved.spray_kg += strike.carved.spray_kg;
                        carved.depth_px = carved.depth_px.max(strike.carved.depth_px);
                        carved.radius_px = carved.radius_px.max(strike.carved.radius_px);
                    }
                }
            }
            println!(
                "{name:8} {into:9} fragments drawn {frags}, median {:.0} m/s, {:.1} g of a {:.1} g budget",
                {
                    fv.sort_by(f32::total_cmp);
                    fv.get(fv.len() / 2).copied().unwrap_or(0.0)
                },
                carved.drawn_kg * 1e3,
                (carved.drawn_kg + carved.undrawn_kg) * 1e3
            );
            println!("{name:8} {into:9} puffs: fines as soot {:.3} mg; muzzle smoke {:.3} mg soot, {:.0} J", fines[0] * 1e6, smoke[0] * 1e6, smoke[1]);
            assert!(fines.iter().chain(&smoke).all(|v| v.is_finite() && *v >= 0.0), "{name} {into}: puffs finite");
            assert!(smoke[0] > 0.0, "{name}: a shot smokes");
            assert_eq!(fines[0] > 0.0, into != "snow", "{name} {into}: dry mineral impacts make physical fines");
            assert!(frags <= jp_play::impact::FRAGS_MAX * 2, "bounded");
            if carved.cavity_kg > 0.0 {
                println!(
                    "{name:8} {into:9} 3D crater {:.1} g, {:.1} cm deep, {:.1} cm across; outside the slab {:.1} g",
                    carved.cavity_kg * 1e3,
                    carved.depth_px * 1.5,
                    carved.radius_px * 3.0,
                    carved.spray_kg * 1e3
                );
            }
            let id = g.id(into);
            let gone: Vec<(i32, i32)> =
                (0..120).flat_map(|y| (100..900).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).material != id || g.at(x, y).kind == Kind::Empty).collect();
            let depth = gone.iter().map(|p| p.0 - 99).max().unwrap_or(0);
            let width = if gone.is_empty() { 0 } else { gone.iter().map(|p| p.1).max().unwrap() - gone.iter().map(|p| p.1).min().unwrap() + 1 };
            let moving: Vec<&(i32, i32, [f32; 2])> = g.pushed.iter().filter(|p| p.2[0].hypot(p.2[1]) > 0.05).collect();
            let reach = moving.iter().map(|p| ((p.1 as f32 + 0.5 - 60.5).abs()).max(0.0)).fold(0.0f32, f32::max);
            let vmax = g.pushed.iter().map(|p| p.2[0].hypot(p.2[1])).fold(0.0f32, f32::max);
            println!("{name:8} {into:9} {:7} {depth:8} {width:8} {:7} {reach:8.1} {vmax:7.2}", before - g.count(into), g.pushed.len());
            if into == "concrete" {
                // The same face, two more rounds on the same line: the crater the slice shows as the damage adds up.
                for k in 2..=3 {
                    p.fire(gun, 33.0, 60.5, 0.0);
                    for _ in 0..40 {
                        p.fly(&mut g, TICK_S);
                    }
                    let gone = (0..120).flat_map(|y| (100..900).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).kind == Kind::Empty);
                    let (n, deep) = gone.fold((0, 0), |(n, d), (x, _)| (n + 1, d.max(x - 99)));
                    println!("{name:8} {:9} {n:7} {deep:8}", format!("x{k}"));
                }
            }
        }
    }
}

/// What comes back off concrete (#166 round four): a rifle round at incidences from square to grazing on a wall. For each,
/// whether the round glanced and the share of its speed it kept, and of the drawn fragments the share of their kinetic energy
/// thrown back within 30 degrees of the round's own path, the fastest such, and the share within 15 degrees.
#[test]
fn the_concrete_rebound_table() {
    println!("{:>5} {:>8} {:>8} {:>6} {:>7} {:>9} {:>9} {:>9}", "inc", "ricochet", "kept", "frags", "median", "back KE %", "back vmax", "15deg KE%");
    for inc in [0.0f32, 30.0, 45.0, 60.0, 70.0, 75.0, 80.0, 85.0] {
        let mut g = Grid::new(900, 160);
        g.fill("concrete", (100, 0), (900, 160));
        let mut p = Play::new(5).unwrap();
        let gun = p.guns.iter().position(|g| g.name == "rifle").unwrap();
        let a = inc.to_radians();
        let x0 = 100.0 - (60.0 / a.tan().max(1e-3)).min(67.0);
        p.fire(gun, x0, 20.5, a);
        let (d0, d1) = (a.cos(), a.sin());
        let (mut ric, mut kept, mut v0) = (false, 0.0f32, 0.0f32);
        let (mut fv, mut back_e, mut all_e, mut back_v, mut straight_e) = (Vec::new(), 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for _ in 0..40 {
            for f in p.fly(&mut g, TICK_S) {
                if let Flown::Round { strike, v0: v, .. } = f {
                    if v0 == 0.0 {
                        v0 = v;
                    }
                    if strike.glanced_j > 0.0 {
                        ric = true;
                        kept = kept.max(strike.end[2].hypot(strike.end[3]) / v0.max(1e-6));
                    }
                    for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::FRAG) {
                        let s = e[3].hypot(e[4]);
                        fv.push(s);
                        let ke = s * s;
                        all_e += ke;
                        if -(e[3] * d0 + e[4] * d1) > s * 30.0f32.to_radians().cos() {
                            back_e += ke;
                            back_v = back_v.max(s);
                        }
                        if -(e[3] * d0 + e[4] * d1) > s * 15.0f32.to_radians().cos() {
                            straight_e += ke;
                        }
                    }
                }
            }
        }
        fv.sort_by(f32::total_cmp);
        let med = fv.get(fv.len() / 2).copied().unwrap_or(0.0);
        println!(
            "{inc:5.0} {ric:>8} {kept:8.2} {:6} {med:7.0} {:9.0} {back_v:9.0} {:9.0}",
            fv.len(),
            100.0 * back_e / all_e.max(1e-9),
            100.0 * straight_e / all_e.max(1e-9)
        );
    }
}

/// One shot of gun `name` slowed by `slow` (the row's game choice set aside or kept), fired level at a sand bank
/// whose face is 20 px off, its flights run to rest: the energy the rounds lost into the sand, J; the momentum the sand
/// was given along the shot, N s; the deepest a round went, px; and the real speed at the first tick's start, m/s.
fn hit(name: &str, slow: f32) -> (f32, f32, f32, f32) {
    let mut g = Grid::new(600, 120);
    g.fill("sand", (100, 0), (600, 120));
    let mut p = Play::new(9).unwrap();
    let k = p.guns.iter().position(|g| g.name == name).unwrap();
    p.guns[k].slow = slow;
    p.fire(k, 80.0, 60.5, 0.0);
    let (mut lost, mut given, mut deep, mut v0) = (0.0f32, 0.0f32, 0.0f32, None);
    for _ in 0..40 {
        for f in p.fly(&mut g, TICK_S) {
            if let Flown::Round { strike, v0: s, .. } = f {
                v0.get_or_insert(s);
                lost += strike.spent_j + strike.wet_j;
                given += strike.p_given[0];
                deep = deep.max(strike.end[0] - 100.0);
            }
        }
    }
    (lost, given, deep, v0.unwrap())
}

/// pixel-game-4#178: the guns fly four times slower than the real rounds (a game choice), and what a hit delivers is
/// unchanged by it: the energy lost into the sand, the momentum the sand is given and the depth the rounds reach are
/// the real rounds' within 2 %, not a sixteenth of them. The rounds carry the real speed into what they strike.
#[test]
fn slowing_a_gun_leaves_its_hit_as_the_real_rounds() {
    for name in ["rifle", "pistol", "shotgun"] {
        let p = Play::new(1).unwrap();
        let slow = p.guns.iter().find(|g| g.name == name).unwrap().slow;
        assert!(slow >= 4.0, "{name} is slowed: {slow}");
        let (a, b) = (hit(name, 1.0), hit(name, slow));
        println!(
            "{name:8} real: {:7.1} J {:6.3} N s {:5.1} px at {:5.0} m/s   slowed {slow}: {:7.1} J {:6.3} N s {:5.1} px at {:5.0} m/s",
            a.0, a.1, a.2, a.3, b.0, b.1, b.2, b.3
        );
        let near = |x: f32, y: f32| (x / y - 1.0).abs() < 0.02;
        assert!(a.0 > 100.0 && near(b.0, a.0), "{name}: energy into the sand {} J slowed against {} J", b.0, a.0);
        assert!(a.1 > 0.1 && near(b.1, a.1), "{name}: momentum given {} N s slowed against {} N s", b.1, a.1);
        assert!(a.2 >= 1.0 && near(b.2, a.2), "{name}: depth {} px slowed against {} px", b.2, a.2);
        assert!(near(b.3, a.3), "{name}: the round carries the real speed, {} against {}", b.3, a.3);
    }
}

/// The slowed rounds fly at the real speed over the row's `slow`: a tick's path in open air, in pixels, is
/// speed / slow x tick / pixel (the scale check of #178), and the shot's momentum is still the real round's.
#[test]
fn a_slowed_round_flies_its_speed_over_slow_a_tick() {
    for name in ["rifle", "pistol", "shotgun"] {
        let mut g = Grid::new(4000, 400);
        let mut p = Play::new(3).unwrap();
        let k = p.guns.iter().position(|g| g.name == name).unwrap();
        p.guns[k].spread_rad = 0.0;
        let gun = p.guns[k].clone();
        let impulse = p.fire(k, 10.0, 200.0, 0.0);
        let speeds: Vec<f32> = p.flight.rounds.iter().map(|r| r.v[0]).collect();
        let fl = p.fly(&mut g, TICK_S);
        let mut n = 0;
        for (f, s) in fl.iter().zip(&speeds) {
            if let Flown::Round { from, strike, .. } = f {
                let px = strike.end[0] - from[0];
                let want = s / gun.slow * TICK_S / PIXEL_M;
                assert!((px / want - 1.0).abs() < 0.01, "{name}: {px} px a tick against {want}");
                n += 1;
            }
        }
        assert_eq!(n, gun.pellets as usize);
        let want = gun.mass_kg * gun.speed_m_s * gun.pellets as f32;
        assert!((impulse / want - 1.0).abs() < 0.03, "{name}: {impulse} N s against the real {want}");
        println!(
            "{name:8} {:6.1} px a tick at {:5.1} m/s flight ({} real over {})",
            speeds[0] / gun.slow * TICK_S / PIXEL_M,
            speeds[0] / gun.slow,
            gun.speed_m_s,
            gun.slow
        );
    }
}

/// One drawn fragment flown by the viewer's laws (public/viewer/motion.js): gravity and Schiller-Naumann drag floored at
/// Cd 1 in air at 300 K, the added mass of a sphere. From its seed it is first unburied along its direction of travel
/// (debris.js `unbury`), then flown until it comes back under `top(x)`. Returns the launch point's rise to the peak,
/// px, the range, px, and the time in the air, s.
/// The top of a scene's bed at x, px.
type Top<'a> = &'a dyn Fn(f32) -> f32;

fn fly_fragment(e: &[f32; 6], rho: f32, top: Top) -> (f32, f32, f32) {
    const AIR_RHO: f32 = 1.1614;
    const AIR_MU: f32 = 1.846e-5;
    let d = (e[5] % 32.0) * 1e-3;
    let (mut x, mut y, mut vx, mut vy) = (e[1], e[2], e[3], e[4]);
    let sp = vx.hypot(vy).max(1e-6);
    for i in 0..=24 {
        let (tx, ty) = (x + vx / sp * i as f32, y + vy / sp * i as f32);
        if ty >= top(tx) {
            (x, y) = (tx, ty);
            break;
        }
    }
    let (x0, base) = (x, top(x));
    let (mut peak, mut t) = (y, 0.0f32);
    let dt = 1.0 / 2000.0;
    while t < 10.0 {
        let v = vx.hypot(vy);
        let re = AIR_RHO * v * d / AIR_MU;
        let cd = if re > 0.0 { (24.0 / re * (1.0 + 0.15 * re.powf(0.687))).max(1.0) } else { 1.0 };
        let k = 3.0 * AIR_RHO * cd * v / (4.0 * d * (rho + 0.5 * AIR_RHO));
        vx -= k * vx * dt;
        vy -= (k * vy + 9.81) * dt;
        x += vx * dt / PIXEL_M;
        y += vy * dt / PIXEL_M;
        t += dt;
        peak = peak.max(y);
        if y < top(x) {
            break;
        }
    }
    (peak - base, (x - x0).abs(), t)
}

/// A rifle round into level sand (10 and 30 degrees below level) and into a 30 degree slope of it (level shot), eight
/// seeds each (pixel-game-4#206, sand ejecta): per strike the matter outside the slab, the fragments drawn and their
/// mass against it, their launch speeds, and flown by the viewer's laws their rise, range and time in the air, and
/// the size they are drawn at (debris.js: the larger of 0.8 px and the diameter). Printed with `--nocapture`.
#[test]
fn the_sand_ejecta_table() {
    let q = |a: &mut Vec<f32>, p: f32| {
        a.sort_by(f32::total_cmp);
        a.get(((a.len() as f32 - 1.0) * p).round() as usize).copied().unwrap_or(0.0)
    };
    let slope = |x: f32| if x < 200.0 { 30.0 } else { (30.0 + (x - 200.0) * 30f32.to_radians().tan()).min(130.0) };
    let level = |_: f32| 40.0;
    let scenes: [(&str, (f32, f32), f32, Top); 3] =
        [("level -10", (40.0, 70.5), -10.0, &level), ("level -30", (40.0, 70.5), -30.0, &level), ("slope 30", (40.0, 60.5), 0.0, &slope)];
    println!(
        "{:10} {:>8} {:>6} {:>9} {:>22} {:>22} {:>22} {:>16} {:>6} {:>6}",
        "into sand",
        "budget g",
        "frags",
        "drawn mg",
        "speed m/s p50/p90/max",
        "rise px p50/p90/max",
        "range px p50/p90/max",
        "air s p50/max",
        ">=5px",
        ">=20px"
    );
    for (name, from, deg, top) in scenes {
        let (mut budget, mut drawn, mut n) = (0.0f32, 0.0f32, 0usize);
        let (mut speed, mut rise, mut range, mut air) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut drawn_px, mut seen5, mut seen20) = (Vec::new(), 0, 0);
        for seed in 1..=8 {
            let mut g = Grid::new(600, 140);
            for x in 0..600 {
                g.fill("sand", (x, 0), (x + 1, top(x as f32 + 0.5).round() as i32));
            }
            let rho = g.table.get(MaterialId(g.id("sand"))).unwrap().density_kg_m3;
            let mut p = Play::new(seed).unwrap();
            let gun = p.guns.iter().position(|g| g.name == "rifle").unwrap();
            p.fire(gun, from.0, from.1, deg.to_radians());
            for _ in 0..40 {
                for f in p.fly(&mut g, TICK_S) {
                    let Flown::Round { strike, .. } = f else { continue };
                    budget += strike.carved.drawn_kg + strike.carved.undrawn_kg;
                    drawn += strike.carved.drawn_kg;
                    for e in strike.events.as_chunks::<6>().0.iter().filter(|e| e[0] == jp_play::impact::FRAG) {
                        n += 1;
                        speed.push(e[3].hypot(e[4]));
                        let (r, l, t) = fly_fragment(e, rho, top);
                        if r >= 5.0 {
                            seen5 += 1;
                        }
                        if r >= 20.0 {
                            seen20 += 1;
                        }
                        rise.push(r);
                        range.push(l);
                        air.push(t);
                        drawn_px.push(((e[5] % 32.0) * 1e-3 / PIXEL_M).max(0.8));
                    }
                }
            }
        }
        let s = |a: &mut Vec<f32>| format!("{:.2}/{:.2}/{:.2}", q(a, 0.5), q(a, 0.9), q(a, 1.0));
        println!(
            "{name:10} {:8.1} {:6.1} {:9.2} {:>22} {:>22} {:>22} {:>16} {:6.1} {:6.1}",
            budget * 1e3 / 8.0,
            n as f32 / 8.0,
            drawn * 1e6 / 8.0,
            s(&mut speed),
            s(&mut rise),
            s(&mut range),
            format!("{:.2}/{:.2}", q(&mut air, 0.5), q(&mut air, 1.0)),
            seen5 as f32 / 8.0,
            seen20 as f32 / 8.0,
        );
        println!("{name:10} drawn px p50/max {:.2}/{:.2} (debris.js: max(0.8, d / 1.5 cm))", q(&mut drawn_px, 0.5), q(&mut drawn_px, 1.0));
        assert!(n > 0 && n <= 8 * 2 * jp_play::impact::FRAGS_MAX, "{name}: fragments bounded");
        assert!(drawn <= budget * (1.0 + 1e-5), "{name}: never more drawn than the budget");
    }
}
