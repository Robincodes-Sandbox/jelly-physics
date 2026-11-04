//! The grenade launcher's and the charge's laws (pixel-game-4#113): a 40 mm grenade at 76 m/s seats in sand and soil
//! and bounces off rock and concrete, by its Poncelet depth against its diameter; its fuse starts on the first touch;
//! a charge's energy is accounted in full, and its crater scales as the cube root of the charge and is smaller in
//! stronger ground.

use jp_materials::{Family, MaterialId, Table};
use jp_play::blast::{crater_radius_m, detonate};
use jp_play::flight::Flown;
use jp_play::{Cell, Kind, Matter, Play, Props, guns};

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

fn launcher(p: &Play) -> usize {
    p.guns.iter().position(|g| g.name == "launcher").unwrap()
}

/// The launcher fired straight down at `ground` from 20 px above it: whether it seated, and where it stopped.
fn shoot_down(ground: &str) -> (bool, bool, f32) {
    let mut g = Grid::new(60, 80);
    g.fill(ground, 40);
    let mut p = Play::new(1).unwrap();
    let k = launcher(&p);
    p.fire(k, 30.0, 60.0, -std::f32::consts::FRAC_PI_2);
    let mut armed = false;
    for _ in 0..20 {
        p.fly(&mut g, DT);
        armed |= p.flight.nades.first().is_some_and(|n| n.armed);
    }
    let n = p.flight.nades.first().cloned().unwrap();
    (n.stuck, armed, n.y)
}

#[test]
fn the_launchers_grenade_seats_in_sand_and_soil_and_bounces_off_rock_and_concrete() {
    for ground in ["packed sand", "packed soil"] {
        let (stuck, armed, _) = shoot_down(ground);
        assert!(stuck && armed, "{ground}: stuck {stuck} armed {armed}");
    }
    for ground in ["rock", "concrete"] {
        let (stuck, armed, y) = shoot_down(ground);
        assert!(!stuck && armed, "{ground}: stuck {stuck} armed {armed}");
        assert!(y >= 40.0, "{ground}: went through to {y}");
    }
    // In the air the fuse waits.
    let mut g = Grid::new(400, 200);
    let mut p = Play::new(1).unwrap();
    let k = launcher(&p);
    p.fire(k, 10.0, 100.0, 0.3);
    p.fly(&mut g, DT);
    let n = &p.flight.nades[0];
    assert!(!n.armed && n.fuse_s == p.guns[k].fuse_s.unwrap());
}

/// The launcher at `speed` m/s straight down into 40 rows of `ground`: how far it went in once seated, m, and the soot it
/// laid over the 20 px it flew, kg.
fn embed_at(ground: &str, speed: f32) -> (f32, f32) {
    let mut g = Grid::new(60, 80);
    g.fill(ground, 40);
    let mut p = Play::new(1).unwrap();
    let k = launcher(&p);
    p.guns[k].speed_m_s = speed;
    p.fire(k, 30.0, 60.0, -std::f32::consts::FRAC_PI_2);
    let mut soot = 0.0;
    for _ in 0..20 {
        for f in p.fly(&mut g, DT) {
            if let jp_play::Flown::Exhaust { puffs } = f {
                soot += puffs.iter().map(|q| q[3]).sum::<f32>();
            }
        }
    }
    let n = p.flight.nades.first().cloned().unwrap();
    assert!(n.stuck, "{ground} at {speed}: not seated");
    (n.embed_m, soot)
}

#[test]
fn the_grenade_sits_deeper_the_harder_it_hits_and_lays_its_marker_trail_by_the_metre() {
    let (slow, soot) = embed_at("packed sand", 76.0);
    let (fast, _) = embed_at("packed sand", 241.0);
    assert!(slow > 0.0 && fast > 1.5 * slow, "76 m/s {slow} m, 241 m/s {fast} m");
    // Twenty pixels of flight at 20 mg a metre, give or take the pixel it seated in.
    let want = 2.0e-5 * 20.0 * 0.015;
    assert!((soot - want).abs() < 0.1 * want, "soot {soot} kg, want {want}");
    println!("embed 76 m/s {:.1} cm, 241 m/s {:.1} cm; trail soot {soot:.2e} kg", slow * 100.0, fast * 100.0);
}

#[test]
fn a_charges_energy_is_accounted_and_its_crater_goes_as_the_cube_root_and_the_ground() {
    let row = guns::charge(guns::GUNS_TOML).unwrap();
    let t = Table::builtin().unwrap();
    let sigma = |n: &str| t.get(t.id(n).unwrap()).unwrap().impact_pa;
    let e = |w: f64| w * f64::from(row.tnt_j_kg);
    // Cube root: eight times the charge, twice the radius.
    let (r1, r8) = (crater_radius_m(e(0.032), row.crater_share, sigma("packed soil")), crater_radius_m(e(0.256), row.crater_share, sigma("packed soil")));
    assert!((r8 / r1 - 2.0).abs() < 1e-9);
    assert!(crater_radius_m(e(0.032), row.crater_share, sigma("rock")) < r1);
    for ground in ["packed soil", "rock", "steel"] {
        let mut g = Grid::new(120, 80);
        g.fill(ground, 40);
        let b = detonate(&mut g, &row, (60.0, 40.5), 0.032);
        let sum = b.bond_j + b.throw_j + b.heat_j + b.air_j;
        assert!((sum / b.energy_j - 1.0).abs() < 1e-12 && b.air_j >= 0.0, "{ground}: {b:?}");
        assert!((b.energy_j - 0.032 * 4.184e6).abs() < 1.0);
        let r = crater_radius_m(b.energy_j, row.crater_share, sigma(ground));
        // The slab's crater: its cells within the radius in that ground, a half-disc, to within the cells' grain.
        let want = std::f64::consts::FRAC_PI_2 * (r / f64::from(PIXEL_M)).powi(2) / 4.0;
        if ground == "steel" {
            assert_eq!(b.cells, 0);
        } else {
            assert!((f64::from(b.cells) - want).abs() <= 0.35 * want + 2.0, "{ground}: {} cells, want {want:.1}", b.cells);
            assert!(b.throw_m_s > 0.0 && g.placed > 0);
        }
    }
    // A steel plate between the charge and the soil shadows what is behind it.
    let mut g = Grid::new(120, 80);
    g.fill("packed soil", 40);
    let steel = g.id("steel");
    for y in 30..40 {
        for x in 62..64 {
            g.cells[(y * g.w + x) as usize] = Cell { kind: Kind::Ground, material: steel };
        }
    }
    let b = detonate(&mut g, &row, (60.0, 40.5), 0.032);
    let right = (64..80).filter(|&x| g.cells[(39 * g.w + x) as usize].kind == Kind::Empty).count();
    let left = (40..56).filter(|&x| g.cells[(39 * g.w + x) as usize].kind == Kind::Empty).count();
    assert!(b.cells > 0 && left > right, "left {left} right {right}");
    let _ = Flown::Blast { at: [0.0, 0.0], blast: b };
}

#[test]
fn a_charge_in_loose_sand_throws_it_rather_than_breaking_it() {
    let row = guns::charge(guns::GUNS_TOML).unwrap();
    let mut g = Grid::new(120, 80);
    g.fill("sand", 40);
    let b = detonate(&mut g, &row, (60.0, 40.5), 0.032);
    assert!(b.cells == 0 && b.loose > 0 && b.throw_m_s > 0.0, "{b:?}");
    assert!(((b.bond_j + b.throw_j + b.heat_j + b.air_j) / b.energy_j - 1.0).abs() < 1e-12);
}
