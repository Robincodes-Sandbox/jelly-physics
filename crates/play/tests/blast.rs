//! A blast's crater as a growing invisible solid (pixel-game-4#89): the rays spend their energy on what they cross, a
//! stiff layer turns them back and they hand what is left to the rest, the crater grows over several ticks and moves
//! nothing faster than the solver's calm, and every pixel it takes is put back once.

use jp_materials::{Family, MaterialId, Table};
use jp_play::blast::{RAYS, crater_radius_m, detonate, rays};
use jp_play::{Cell, Kind, Matter, Props, guns};

/// High's pixel, m.
const PIXEL_M: f32 = 0.0075;
const DT: f32 = 1.0 / 60.0;
/// High's calm speed: two substeps of cfl 4 over a 0.015 m cell, at 60 Hz.
const CALM_M_S: f32 = 7.2;

/// A grid of ground and loose matter that keeps what the blast did to it.
struct Grid {
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
    /// Ground pixels broken, debris placed and loose pixels kicked, with their speeds.
    broken: usize,
    placed: Vec<[f32; 2]>,
    kicked: Vec<(Kind, [f32; 2])>,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { w, h, cells: vec![empty; (w * h) as usize], table: Table::builtin().unwrap(), broken: 0, placed: vec![], kicked: vec![] }
    }
    fn paint(&mut self, name: &str, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) {
        let material = self.table.id(name).unwrap().0;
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
    fn get(&self, x: i32, y: i32) -> Cell {
        self.cells[(y * self.w + x) as usize]
    }
    fn count(&self, name: &str, xs: std::ops::Range<i32>, ys: std::ops::Range<i32>) -> usize {
        let m = self.table.id(name).unwrap().0;
        ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|&(x, y)| self.get(x, y).kind != Kind::Empty && self.get(x, y).material == m).count()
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
        self.get(x, y)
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
    fn kick(&mut self, x: i32, y: i32, v: [f32; 2]) -> bool {
        self.kicked.push((self.get(x, y).kind, v));
        true
    }
    fn vacate(&mut self, x: i32, y: i32) {
        self.cells[(y * self.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
    }
    fn break_cell(&mut self, _: (i32, i32), pixels: &[(i32, i32)]) {
        for &(x, y) in pixels {
            assert_eq!(self.get(x, y).kind, Kind::Ground, "broke ({x}, {y}) twice");
            self.cells[(y * self.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
            self.broken += 1;
        }
    }
    fn place(&mut self, _: f32, _: f32, v: [f32; 2], _: u16) -> bool {
        self.placed.push(v);
        true
    }
    fn calm_m_s(&self) -> f32 {
        CALM_M_S
    }
}

/// A launcher's 32 g going off at (x, y) and grown to the end, tick by tick: the blast and the ticks it took.
fn blast(g: &mut Grid, at: (f32, f32)) -> (jp_play::blast::Blast, u32) {
    let row = guns::charge(guns::GUNS_TOML).unwrap();
    let (b, mut h) = detonate(g, &row, at, 0.032, DT);
    let (again, _) = detonate(g, &row, at, 0.032, DT);
    assert_eq!(b, again, "not deterministic");
    let mut ticks = 1;
    while !h.step(g) {
        ticks += 1;
    }
    let sum = b.bond_j + b.throw_j + b.heat_j + b.air_j;
    assert!((sum / b.energy_j - 1.0).abs() < 1e-12 && b.air_j >= 0.0 && b.bond_j >= 0.0, "{b:?}");
    // Never one tick (#52), never faster than calm, and every pixel taken is put back once.
    assert!(ticks >= 3, "{ticks} ticks");
    let fast = g.placed.iter().chain(g.kicked.iter().map(|k| &k.1)).map(|v| v[0].hypot(v[1])).fold(0.0, f32::max);
    assert!(fast <= CALM_M_S * 1.0001, "moved at {fast} m/s");
    assert_eq!(g.placed.len(), g.broken, "every broken pixel is placed as its debris");
    (b, ticks)
}

#[test]
fn soil_over_rock_blasts_the_soil_away_and_only_cracks_the_rock() {
    // Packed soil alone, then three centimetres of it over rock.
    let mut soil = Grid::new(240, 120);
    soil.paint("packed soil", (0, 240), (0, 60));
    let (alone, _) = blast(&mut soil, (120.0, 60.5));
    let mut g = Grid::new(240, 120);
    g.paint("rock", (0, 240), (0, 56));
    g.paint("packed soil", (0, 240), (56, 60));
    let (b, ticks) = blast(&mut g, (120.0, 60.5));
    let rock_gone = 240 * 56 - g.count("rock", 0..240, 0..56);
    let deepest = (0..56).find(|&y| (0..240).any(|x| g.get(x, y).kind == Kind::Empty)).unwrap_or(56);
    let soil_gone = 240 * 4 - g.count("packed soil", 0..240, 56..60);
    println!(
        "soil alone: reach {:.3} m, {} cells; over rock: reach {:.3} m, soil {soil_gone} px, rock {rock_gone} px down to y {deepest}, {ticks} ticks, {:.1} m/s",
        alone.reach_m, alone.cells, b.reach_m, b.throw_m_s
    );
    // The rock is cracked within a few pixels of the layer, the soil blasted further to the sides than alone.
    let crack_px = (0.02 / PIXEL_M).ceil() as i32 + 2;
    assert!(deepest >= 56 - crack_px, "rock broken to y {deepest}");
    // What the rock turned back goes to the rays still in the soil: more of the layer goes than of the same layer of
    // soil with soil under it.
    let alone_gone = 240 * 4 - soil.count("packed soil", 0..240, 56..60);
    assert!(soil_gone > alone_gone, "over rock {soil_gone} px of the layer gone, alone {alone_gone}");
    // A bowl that reads: game-check's blast-ground wants 0.2 to 0.5 m across.
    let across_m = (0..240).filter(|&x| soil.get(x, 59).kind == Kind::Empty).count() as f32 * PIXEL_M;
    assert!((0.2..=0.5).contains(&across_m), "soil alone {across_m} m across");
}

#[test]
fn a_charge_against_a_concrete_wall_takes_a_bite_out_of_its_face() {
    let mut g = Grid::new(260, 160);
    g.paint("rock", (0, 260), (0, 20));
    g.paint("concrete", (130, 160), (20, 120));
    let (b, _) = blast(&mut g, (129.5, 70.0));
    let gone = 30 * 100 - g.count("concrete", 130..160, 20..120);
    let r = crater_radius_m(b.energy_j, 0.3, 70e6) / f64::from(PIXEL_M);
    println!("concrete: {gone} px gone, reach {:.3} m, hemisphere {r:.1} px", b.reach_m);
    assert!(gone > 0, "nothing broken");
    // A bite out of the face, the far side whole.
    assert_eq!(g.count("concrete", 150..160, 20..120), 10 * 100, "breached");
    assert_eq!(g.count("rock", 0..260, 0..20), 260 * 20, "the floor is out of reach");
}

#[test]
fn a_charge_on_sand_under_water_throws_both_and_breaks_nothing() {
    let mut g = Grid::new(240, 140);
    g.paint("sand", (0, 240), (0, 40));
    g.paint("water", (0, 240), (40, 90));
    let (b, _) = blast(&mut g, (120.0, 40.5));
    let sand = g.kicked.iter().filter(|k| k.0 == Kind::Grains).count();
    let water = g.kicked.iter().filter(|k| k.0 == Kind::Liquid).count();
    println!("sand under water: {sand} sand, {water} water kicked, reach {:.3} m", b.reach_m);
    assert!(b.cells == 0 && g.broken == 0 && sand > 0 && water > 0, "{b:?}");
}

#[test]
fn a_ray_turned_back_hands_its_energy_to_the_rest() {
    // Uniform soil, then the same with steel on the left: the rays left stop at once, the right reach further.
    let row = guns::charge(guns::GUNS_TOML).unwrap();
    let e = f64::from(row.crater_share) * 0.032 * f64::from(row.tnt_j_kg);
    let mut g = Grid::new(240, 120);
    g.paint("packed soil", (0, 240), (0, 60));
    let (even, unspent) = rays(&g, (120.0, 60.5), e);
    g.paint("steel", (0, 120), (0, 60));
    let (half, _) = rays(&g, (120.0, 60.5), e);
    let down_right = RAYS * 7 / 8;
    println!("down-right reach {} px alone, {} with the left in steel; unspent {unspent:.1} J", even[down_right], half[down_right]);
    assert!(half[down_right] > 1.15 * even[down_right]);
    assert!(half[RAYS * 5 / 8] == 0.0);
}

#[test]
fn a_charge_in_its_own_chips_breaks_the_concrete_round_it() {
    // A charge at the foot of a 4 px bore 20 px into concrete, the bore open, then the bore full of concrete's gravel:
    // the round's own chips read back (pixel-game-4#281). The gravel is not the charge's seat, so the concrete is not
    // ground twice as hard as the seat, and the same cells break.
    let bore = |gravel: bool| {
        let mut g = Grid::new(200, 160);
        g.paint("concrete", (0, 200), (0, 120));
        g.paint(if gravel { "gravel" } else { "concrete" }, (98, 102), (100, 120));
        if !gravel {
            for y in 100..120 {
                for x in 98..102 {
                    g.cells[(y * g.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
                }
            }
        }
        let (b, _) = blast(&mut g, (100.0, 101.0));
        b.cells
    };
    let (open, chips) = (bore(false), bore(true));
    println!("cells broken: bore open {open}, bore full of gravel {chips}");
    assert!(open > 20 && chips * 5 >= open * 4, "open {open}, chips {chips}");
}
