//! The laser's laws (pixel-game-4#111): the energy a square metre of surface takes is P / (d v), so the ground melted
//! along a sweep goes as P / (d v); and every joule the beam puts out is accounted.

use jp_materials::{Family, MaterialId, Table};
use jp_play::{Cell, Kind, Laser, Matter, Props, guns};

const PIXEL_M: f32 = 0.015;
const DT: f32 = 1.0 / 60.0;

/// A plain grid of ground and loose matter, as the game sees the world.
struct Grid {
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
    placed: usize,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        Grid { w, h, cells: vec![Cell { kind: Kind::Empty, material: 0 }; (w * h) as usize], table: Table::builtin().unwrap(), placed: 0 }
    }
    fn id(&self, name: &str) -> u16 {
        self.table.id(name).unwrap().0
    }
    fn fill(&mut self, name: &str, y1: i32) {
        let material = self.id(name);
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in 0..y1 {
            for x in 0..self.w {
                self.cells[(y * self.w + x) as usize] = Cell { kind, material };
            }
        }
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
        true
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            self.cells[(y * self.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
        }
    }
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        self.placed += 1;
        true
    }
}

fn laser() -> Laser {
    Laser::new(guns::laser(guns::GUNS_TOML).unwrap())
}

/// The beam held straight down on `ground` 40 px deep, swept 1 m along it at `v` m/s: the kilograms melted or charred,
/// and the laser.
fn sweep(ground: &str, power_w: f32, d_m: f32, v: f32) -> (f64, Laser) {
    let mut g = Grid::new(120, 60);
    g.fill(ground, 40);
    let melt = Some(g.id("lava"));
    let mut l = laser();
    let ticks = (1.0 / (v * DT)).round() as usize;
    for k in 0..ticks {
        let x = 20.0 + v * DT * k as f32 / PIXEL_M;
        l.fire(&mut g, (x, 58.0), -std::f32::consts::FRAC_PI_2, power_w, d_m, melt, k as f64 * f64::from(DT), DT);
    }
    let kg = l.ledger.melted_kg + l.ledger.charred_kg;
    (kg, l)
}

/// The kilograms a metre of sweep should melt in rock: the slab's absorbed share over the heat a kilogram takes.
fn rock_kg_m(power_w: f32, d_m: f32, v: f32) -> f64 {
    let t = Table::builtin().unwrap();
    let rock = t.get(t.id("rock").unwrap()).unwrap();
    let lava = t.get(t.id("lava").unwrap()).unwrap();
    let row = guns::laser(guns::GUNS_TOML).unwrap();
    let per_kg = rock.specific_heat_j_kg_k * (lava.temperature_c - 20.0) + row.fusion_j_kg;
    f64::from(rock.emissivity * power_w * (PIXEL_M / d_m).min(1.0) / (v * per_kg))
}

#[test]
fn rock_melted_along_a_sweep_goes_as_the_power_over_the_diameter_and_the_speed() {
    let per_kg = rock_kg_m(1.0, PIXEL_M, 1.0).recip();
    for (p, d, v) in [(1.0e6, 0.03, 0.05), (1.0e6, 0.03, 0.2), (3.0e5, 0.06, 0.05), (1.0e6, 0.03, 0.8)] {
        let (kg, l) = sweep("rock", p, d, v);
        let want = rock_kg_m(p, d, v);
        // A cell melts only once it holds all its heat, so the cells at the bottom of the cut are part-melted: their
        // heat counts at the kilograms it would melt, and the whole is within a few percent of P / (d v).
        let g = l.ledger;
        let held = (g.ground_j - g.spent_j - g.conducted_j) / (per_kg * f64::from(rock_emissivity()));
        assert!(((kg + held) / want - 1.0).abs() < 0.05, "P {p} d {d} v {v}: melted {kg:.4} kg and {held:.4} under way, P/(d v) gives {want:.4} kg");
        // A deep cut, melted alone: short by the part-melted cells at its floor and its two ends, under a fifth.
        if want > 4.0 {
            assert!((kg / want - 1.0).abs() < 0.2, "P {p} d {d} v {v}: melted {kg:.4} kg of {want:.4}");
        }
    }
    // Four times as fast, a quarter of the rock, counting the heat under way.
    let cut = |v: f32| {
        let (kg, l) = sweep("rock", 1.0e6, 0.03, v);
        let g = l.ledger;
        kg + (g.ground_j - g.spent_j - g.conducted_j) / (per_kg * f64::from(rock_emissivity()))
    };
    let (slow, fast) = (cut(0.05), cut(0.2));
    assert!((slow / fast - 4.0).abs() < 0.2, "slow {slow:.4} fast {fast:.4}");
}

fn rock_emissivity() -> f32 {
    let t = Table::builtin().unwrap();
    t.get(t.id("rock").unwrap()).unwrap().emissivity
}

#[test]
fn every_joule_of_the_beam_is_accounted() {
    for ground in ["rock", "wood", "steel", "packed sand"] {
        let (_, l) = sweep(ground, 1.0e6, 0.03, 0.5);
        let g = l.ledger;
        let off_slab = g.emitted_j - g.slab_j;
        let held: f64 = g.ground_j - g.spent_j - g.conducted_j;
        assert!(held >= -1e-6 * g.emitted_j, "{ground}: more spent than absorbed");
        let sum = off_slab + g.reflected_j + g.ground_j + g.loose_j + g.out_j;
        assert!((sum / g.emitted_j - 1.0).abs() < 1e-9, "{ground}: {sum} of {}", g.emitted_j);
        assert!(g.ground_j > 0.0, "{ground}: nothing absorbed");
    }
    // Wood chars rather than melting; steel reflects most of the beam.
    let (_, wood) = sweep("wood", 1.0e6, 0.03, 0.5);
    assert!(wood.ledger.charred_kg > 0.0 && wood.ledger.melted_kg == 0.0);
    let (_, steel) = sweep("steel", 1.0e6, 0.03, 0.5);
    assert!(steel.ledger.reflected_j > steel.ledger.ground_j);
}

#[test]
fn water_takes_the_beam_as_heat_for_the_engine() {
    let mut g = Grid::new(40, 40);
    g.fill("water", 20);
    let mut l = laser();
    let shot = l.fire(&mut g, (20.0, 38.0), -std::f32::consts::FRAC_PI_2, 1.0e6, 0.03, None, 0.0, DT);
    assert_eq!(shot.spots.len(), 2);
    let q: f32 = shot.spots.iter().map(|s| s[2]).sum();
    assert!((f64::from(q) - l.ledger.slab_j).abs() < 1.0);
    assert!((shot.spots[0][1] - 19.5).abs() <= 0.5);
}

#[test]
fn the_beams_own_melt_is_blown_out_and_the_beam_goes_on_to_the_face() {
    let mut g = Grid::new(40, 40);
    g.fill("rock", 20);
    let lava = g.id("lava");
    for x in 18..22 {
        g.cells[(22 * g.w + x) as usize] = Cell { kind: Kind::Liquid, material: lava };
    }
    let mut l = laser();
    let shot = l.fire(&mut g, (20.0, 38.0), -std::f32::consts::FRAC_PI_2, 1.0e6, 0.03, Some(lava), 0.0, DT);
    assert!(shot.blown > 0 && shot.spots.is_empty(), "blown {} spots {}", shot.blown, shot.spots.len());
    assert!(l.ledger.loose_j == 0.0 && l.ledger.ground_j > 0.0);
    // Other liquids still take the beam as heat.
    let water = g.id("water");
    for x in 18..22 {
        g.cells[(22 * g.w + x) as usize] = Cell { kind: Kind::Liquid, material: water };
    }
    let shot = l.fire(&mut g, (20.0, 38.0), -std::f32::consts::FRAC_PI_2, 1.0e6, 0.03, Some(lava), DT as f64, DT);
    assert!(shot.blown == 0 && !shot.spots.is_empty());
}
