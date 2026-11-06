//! The rocket's laws (pixel-game-4#112): its motor takes it from the booster's speed by Tsiolkovsky's c ln(m0 / m1)
//! to about 300 m/s at burn-out; the motor's energy is accounted (the rocket's kinetic energy gained and the exhaust's
//! heat make the propellant's chemical energy); its impact fuze stops it at the face of whatever it strikes, rock or
//! steel, and it goes off a couple of ticks later.

use jp_materials::{Family, MaterialId, Table};
use jp_play::flight::Flown;
use jp_play::rocket::{boost, burn};
use jp_play::{Cell, Kind, Matter, Play, Props};

const PIXEL_M: f32 = 0.015;
const DT: f32 = 1.0 / 60.0;

/// A plain grid: air, and a wall of one material from `x0` on.
struct Grid {
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        Grid { w, h, cells: vec![Cell { kind: Kind::Empty, material: 0 }; (w * h) as usize], table: Table::builtin().unwrap() }
    }
    fn wall(&mut self, name: &str, x0: i32) {
        let material = self.table.id(name).unwrap().0;
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in 0..self.h {
            for x in x0..self.w {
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
        true
    }
}

fn rocket(p: &Play) -> usize {
    p.guns.iter().position(|g| g.name == "rocket").unwrap()
}

#[test]
fn the_motor_takes_the_rocket_from_the_boosters_speed_to_its_burn_out_speed_by_tsiolkovsky() {
    let mut p = Play::new(1).unwrap();
    let k = rocket(&p);
    let gun = p.guns[k].clone();
    let mo = gun.motor.clone().unwrap();
    let dv = mo.delta_v(gun.mass_kg);
    // The game's slow rocket (data/guns.toml): 5 m/s to about 8.
    let burnout = gun.speed_m_s + dv;
    assert!((burnout - 8.0).abs() < 0.5, "burn-out {burnout}");
    // Fired level along a long open strip; the speed when the motor lights, and at burn-out.
    let mut g = Grid::new(8000, 400);
    p.guns[k].spread_rad = 0.0;
    p.fire(k, 10.0, 300.0, 0.0);
    let speed = |p: &Play| p.flight.nades[0].v[0].hypot(p.flight.nades[0].v[1]);
    // Slowed (#178), its clock runs `slow` times slower than the game's: the burn lasts `slow` times as many ticks.
    let burn_ticks = ((mo.delay_s + mo.burn_s) * gun.slow / DT).ceil() as usize;
    let (mut lit, mut out, mut puffs, mut x_first) = (None, None, 0usize, None);
    for _ in 0..burn_ticks + 2 {
        let age = p.flight.nades[0].age_s;
        if age + 1e-4 >= mo.delay_s && lit.is_none() {
            lit = Some(speed(&p));
        }
        if age + 1e-4 >= mo.delay_s + mo.burn_s && out.is_none() {
            out = Some(speed(&p));
            break;
        }
        let x0 = p.flight.nades[0].x;
        for f in p.fly(&mut g, DT) {
            if let Flown::Exhaust { puffs: e } = f {
                puffs += e.len();
            }
        }
        x_first.get_or_insert(p.flight.nades[0].x - x0);
        assert!(!p.flight.nades[0].stuck, "struck something at {}", p.flight.nades[0].x);
    }
    // It flies at the real speed over `slow`: the first tick's step in pixels.
    let step = x_first.unwrap();
    let want = gun.speed_m_s / gun.slow * DT / PIXEL_M;
    assert!((step / want - 1.0).abs() < 0.05, "first tick {step} px against {want}");
    let (lit, out) = (lit.unwrap(), out.unwrap());
    let gained = out - lit;
    eprintln!("rocket: lit at {lit:.1} m/s, burn-out {out:.1} m/s, gained {gained:.1} against Tsiolkovsky's {dv:.1}, {puffs} exhaust puffs");
    assert!((gained / dv - 1.0).abs() < 0.015, "gained {gained} m/s against {dv}");
    assert!((out - burnout).abs() < 0.05 * burnout, "burn-out {out} m/s");
    // The motor holds its weight: level all through the burn.
    assert!((p.flight.nades[0].y - 300.0).abs() < 0.5, "fell to {}", p.flight.nades[0].y);
    // Each tick of the burn lays its exhaust along the path.
    assert!(puffs * 10 >= (mo.burn_s * gun.slow / DT) as usize * 9, "{puffs} exhaust puffs over {burn_ticks} ticks");
}

#[test]
fn the_motors_energy_is_the_rockets_kinetic_energy_gained_and_the_exhausts_heat() {
    let p = Play::new(1).unwrap();
    let gun = p.guns[rocket(&p)].clone();
    let mo = gun.motor.clone().unwrap();
    let (mut v, mut age, mut heat, mut soot) = (gun.speed_m_s, 0.0f32, 0.0f64, 0.0f64);
    for _ in 0..120 {
        let b = burn(&mo, gun.mass_kg, age, v, DT);
        v += b.dv;
        age += DT;
        heat += f64::from(b.heat_j);
        soot += f64::from(b.soot_kg);
    }
    let m1 = f64::from(gun.mass_kg - mo.propellant_kg());
    let ke = 0.5 * m1 * f64::from(v).powi(2) - 0.5 * f64::from(gun.mass_kg) * f64::from(gun.speed_m_s).powi(2);
    let chem = f64::from(mo.propellant_kg()) * f64::from(mo.energy_j_kg);
    assert!(((ke + heat) / chem - 1.0).abs() < 1e-3, "ke {ke} + heat {heat} against {chem}");
    assert!((soot / (f64::from(mo.propellant_kg() * mo.soot_kg_kg)) - 1.0).abs() < 1e-3);
    // The booster: its charge less the rocket's kinetic energy at the muzzle, the slab's slice, half out of each end.
    let b = boost(&mo, &gun, (100.0, 50.0), 0.0, PIXEL_M);
    let slice = 3.0 * PIXEL_M / (4.0 * mo.plume_m);
    let want = (mo.booster_kg * mo.energy_j_kg - 0.5 * gun.mass_kg * gun.speed_m_s.powi(2)) * slice;
    assert_eq!(b.len(), 2);
    assert!(((b[0][4] + b[1][4]) / want - 1.0).abs() < 1e-5 && (100.0 - b[1][0] - mo.tube_m / PIXEL_M).abs() < 1e-3, "{b:?}");
}

#[test]
fn the_mask_nose_contacts_before_the_centre_and_the_delay_uses_physical_time() {
    for wall in ["rock", "steel", "packed sand"] {
        let mut g = Grid::new(600, 200);
        g.wall(wall, 300);
        let mut p = Play::new(1).unwrap();
        let k = rocket(&p);
        p.fire(k, 20.0, 100.0, 0.0);
        let mut contact_x = None;
        let mut blast = None;
        for _ in 0..600 {
            for f in p.fly(&mut g, DT) {
                if let Flown::Blast { at, .. } = f {
                    blast = Some(at);
                }
            }
            if let Some(n) = p.flight.nades.first()
                && n.object.as_ref().unwrap().contacted
            {
                contact_x.get_or_insert(n.x);
            }
            if blast.is_some() {
                break;
            }
        }
        let x = contact_x.unwrap_or_else(|| panic!("{wall}: never contacted"));
        let length_px = p.guns[k].object.as_ref().unwrap().length_m / PIXEL_M;
        assert!(x < 300.0 && x > 300.0 - length_px, "{wall}: centre at {x}, length {length_px}");
        let sample = &p.flight.object_samples[0];
        assert!((sample.contact_s - 0.01).abs() < 1e-6, "{wall}: {sample:?}");
        assert!(blast.is_some());
        assert_eq!(p.flight.burst_units + p.flight.exhaust_units, p.guns[k].object.as_ref().unwrap().mass_units);
    }
}
