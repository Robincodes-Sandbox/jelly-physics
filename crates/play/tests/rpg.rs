//! The RPG's laws (pixel-game-4#112, #186): the PG-7V round at its real numbers, flown natively in a world far larger
//! than the sandbox so its flight can be measured against the RPG-7 manual (S8 in docs/plans/objects.md) and Lovi (S9).
//! The booster throws it out at 120 m/s, the sustainer lights about 16.7 m out and takes it to 300 m/s over an active
//! section of 100 to 120 m; its mean trajectory follows the manual's heights above the line of sight; a side wind turns
//! its nose into the wind and it drifts upwind; its shot-to-shot spread is the manual's. The motor's energy is
//! accounted, and its delay fuze stops it at the face of whatever it strikes.

use jp_materials::{Family, MaterialId, Table};
use jp_play::flight::Flown;
use jp_play::object::{ThermalReply, ThermalRequest};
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

fn rpg(p: &Play) -> usize {
    jp_play::guns::index(&p.guns, "rpg").unwrap()
}

/// Open air as far as the round can fly: nothing to strike, the wind the round samples everywhere the same. It holds
/// no cells, so it can be 600 m long.
struct Sky {
    pixel_m: f32,
    w: i32,
    h: i32,
    wind: [f32; 2],
    table: Table,
}

impl Matter for Sky {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        self.pixel_m
    }
    fn gravity_m_s2(&self) -> f32 {
        9.81
    }
    fn thermal_exchange(&mut self, _: ThermalRequest) -> ThermalReply {
        ThermalReply { wind_m_s: self.wind, has_wind: true, ..ThermalReply::default() }
    }
    fn at(&self, _: i32, _: i32) -> Cell {
        Cell { kind: Kind::Empty, material: 0 }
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
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        true
    }
}

/// One round's flight, a sample a tick: metres downrange and up from the muzzle, speed, age; and the exhaust puffs.
struct Track {
    at: Vec<[f32; 4]>,
    puffs: usize,
    sweep_exhausted: u32,
}

impl Track {
    /// Height at `range_m` downrange, between the ticks either side.
    fn y_at(&self, range_m: f32) -> f32 {
        let i = self.at.iter().position(|a| a[0] >= range_m).unwrap_or_else(|| panic!("never reached {range_m} m"));
        let (a, b) = (self.at[i - 1], self.at[i]);
        a[1] + (b[1] - a[1]) * (range_m - a[0]) / (b[0] - a[0])
    }
    /// Range and speed at the first tick at least `age_s` old.
    fn at_age(&self, age_s: f32) -> [f32; 4] {
        *self.at.iter().find(|a| a[3] + 1e-4 >= age_s).unwrap()
    }
}

/// Fire one round from `seed` at `elevation_rad` in a sky of `pixel_m` pixels with `wind`, out to `range_m`;
/// `exact` takes its tip-off and thrust error away.
fn fly(seed: u64, pixel_m: f32, wind: [f32; 2], elevation_rad: f32, range_m: f32, exact: bool) -> Track {
    let mut p = Play::new(seed).unwrap();
    let k = rpg(&p);
    if exact {
        let a = p.guns[k].aero.as_mut().unwrap();
        a.tip_off_rad_s = 0.0;
        a.thrust_error_rad = 0.0;
    }
    let mut sky = Sky { pixel_m, w: ((range_m + 40.0) / pixel_m) as i32, h: (100.0 / pixel_m) as i32, wind, table: Table::builtin().unwrap() };
    let (x0, y0) = (20.0, sky.h as f32 * 0.5);
    p.fire(k, x0, y0, elevation_rad);
    let mut t = Track { at: vec![[0.0, 0.0, p.flight.nades[0].v[0].hypot(p.flight.nades[0].v[1]), 0.0]], puffs: 0, sweep_exhausted: 0 };
    while t.at.last().unwrap()[0] < range_m {
        for f in p.fly(&mut sky, DT) {
            if let Flown::Exhaust { puffs } = f {
                t.puffs += puffs.len();
            }
        }
        let n = p.flight.nades.first().unwrap_or_else(|| panic!("the round went at {:?}", t.at.last()));
        assert!(!n.stuck);
        t.sweep_exhausted = n.object.as_ref().unwrap().sweep_exhausted;
        t.at.push([(n.x - x0) * pixel_m, (n.y - y0) * pixel_m, n.v[0].hypot(n.v[1]), n.age_s]);
    }
    t
}

#[test]
fn the_rpg_lights_at_about_sixteen_metres_and_burns_out_at_three_hundred_metres_a_second() {
    let p = Play::new(1).unwrap();
    let gun = p.guns[rpg(&p)].clone();
    let mo = gun.motor.clone().unwrap();
    let t = fly(1, PIXEL_M, [0.0; 2], 0.0, 200.0, true);
    // It flies at its real speed on the world tick (#217), past the 6 m sandbox in its first three ticks.
    let step = t.at[1][0];
    assert!((step / (gun.speed_m_s * DT) - 1.0).abs() < 0.05, "first tick {step} m");
    let lit = t.at_age(mo.delay_s);
    let out = t.at_age(mo.delay_s + mo.burn_s);
    let dv = mo.delta_v(gun.mass_kg);
    eprintln!(
        "rpg: lit {:.1} m out at {:.1} m/s, burn-out {:.1} m out at {:.1} m/s (Tsiolkovsky in a vacuum {:.1} m/s), {} exhaust puffs",
        lit[0],
        lit[2],
        out[0],
        out[2],
        lit[2] + dv,
        t.puffs
    );
    // S9: the sustainer lights 15 to 20 m out and burns over 100 to 120 m; S8: 300 m/s at most.
    assert!((15.0..=20.0).contains(&lit[0]), "lit {} m out", lit[0]);
    assert!((100.0..=120.0).contains(&(out[0] - lit[0])), "active section {} m", out[0] - lit[0]);
    assert!((out[2] / 300.0 - 1.0).abs() < 0.02, "burn-out {} m/s", out[2]);
    // Drag takes a fifth of what Tsiolkovsky gives: at 300 m/s it is about 280 N on the round.
    assert!(out[2] - lit[2] < dv && out[2] - lit[2] > 0.75 * dv, "gained {} of {dv}", out[2] - lit[2]);
    assert!(t.puffs * 10 >= (mo.burn_s / DT) as usize * 9, "{} exhaust puffs", t.puffs);
    assert_eq!(t.sweep_exhausted, 0);
}

/// The elevation that brings the round back to the line of sight at `zero_m`, by the secant method.
fn zero(pixel_m: f32, zero_m: f32) -> (f32, Track) {
    let (mut a, mut b) = (0.0f32, 0.02f32);
    let mut ya = fly(1, pixel_m, [0.0; 2], a, zero_m, true).y_at(zero_m);
    for _ in 0..12 {
        let t = fly(1, pixel_m, [0.0; 2], b, zero_m, true);
        let yb = t.y_at(zero_m);
        if yb.abs() < 0.005 {
            return (b, t);
        }
        let c = b - yb * (b - a) / (yb - ya);
        (a, ya, b) = (b, yb, c);
    }
    panic!("no zero for {zero_m} m");
}

#[test]
fn the_mean_trajectory_follows_the_manuals_heights_above_the_line_of_sight() {
    // S8, appendix 3, PG-7V: heights above the line of sight every 50 m for sights 2 to 5 (zeroed at 200 to 500 m).
    let table: [(f32, &[f32]); 4] = [
        (200.0, &[0.6, 1.0, 0.7]),
        (300.0, &[0.9, 1.5, 1.8, 1.6, 1.0]),
        (400.0, &[1.6, 2.7, 3.0, 3.3, 3.5, 2.6, 1.4]),
        (500.0, &[1.8, 3.5, 4.3, 5.1, 5.4, 5.5, 5.1, 4.2, 2.5]),
    ];
    let (mut sum, mut count) = (0.0f32, 0);
    for (zero_m, heights) in table {
        let (elevation, t) = zero(0.15, zero_m);
        let ours: Vec<f32> = (1..=heights.len()).map(|i| t.y_at(50.0 * i as f32)).collect();
        eprintln!("sight {}: {:.2} mrad, ours {:.1?} against {heights:?}", zero_m / 100.0, elevation * 1e3, ours);
        for (o, h) in ours.iter().zip(heights) {
            assert!((o - h).abs() < 0.6, "sight {}: {o} against {h}", zero_m / 100.0);
            sum += (o - h).powi(2);
            count += 1;
        }
    }
    let rms = (sum / count as f32).sqrt();
    eprintln!("rpg trajectory: RMS {rms:.2} m over {count} heights");
    assert!(rms < 0.3, "RMS {rms}");
}

/// Sight 5's elevation, near enough: the flights below stay within a few metres of the line of sight to 500 m.
const SIGHT_5_RAD: f32 = 0.0564;

/// Upwind deflection at 100 to 500 m in a 4 m/s side wind, against the same round in still air.
fn crosswind(pixel_m: f32) -> Vec<f32> {
    // In the slab the only side is up and down: a wind blowing down, from above, is the side wind.
    let calm = fly(1, pixel_m, [0.0; 2], SIGHT_5_RAD, 500.0, true);
    let windy = fly(1, pixel_m, [0.0, -4.0], SIGHT_5_RAD, 500.0, true);
    (1..=5).map(|i| windy.y_at(100.0 * i as f32) - calm.y_at(100.0 * i as f32)).collect()
}

#[test]
fn a_side_wind_turns_its_nose_into_the_wind_and_it_drifts_upwind() {
    // S8, paragraphs 126-127: a 4 m/s wind across the line of fire deflects PG-7V into the wind by 1.4, 2.7, 4.1, 5.5
    // and 6.9 m at 100 to 500 m.
    let manual = [1.4f32, 2.7, 4.1, 5.5, 6.9];
    let fine = crosswind(PIXEL_M);
    let coarse = crosswind(0.15);
    eprintln!("rpg crosswind: 1.5 cm {fine:.2?}, 15 cm {coarse:.2?}, manual {manual:?}");
    for (i, (f, c)) in fine.iter().zip(&coarse).enumerate() {
        // Upwind, growing with range, and near the same at both scales: the 15 cm mask is 6 px by 1, so its centre of
        // mass and inertia are coarser.
        assert!(*f > 0.0 && (i == 0 || *f > fine[i - 1]), "{fine:?}");
        assert!((f / c - 1.0).abs() < 0.15, "1.5 cm {f} against 15 cm {c}");
    }
    assert!((fine[0] / manual[0] - 1.0).abs() < 0.15, "100 m: {} against {}", fine[0], manual[0]);
    // A known gap (#186): beyond 100 m the model drifts about one and a half times the manual's. The real round rolls,
    // and the table is the manual's rounded rule; this holds the gap where it was measured.
    assert!(fine[4] / manual[4] < 1.7, "500 m: {} against {}", fine[4], manual[4]);
}

#[test]
fn its_shot_to_shot_spread_is_the_manuals() {
    // S8, appendix 2: PG-7V's vertical probable error at 100 to 500 m, m; a normal spread's SD is E / 0.6745.
    let probable = [0.2f32, 0.3, 0.4, 0.5, 0.7];
    let shots: Vec<Track> = (0..20).map(|seed| fly(100 + seed, PIXEL_M, [0.0; 2], SIGHT_5_RAD, 500.0, false)).collect();
    let sd: Vec<f32> = (1..=5)
        .map(|i| {
            let y: Vec<f32> = shots.iter().map(|t| t.y_at(100.0 * i as f32)).collect();
            let mean = y.iter().sum::<f32>() / y.len() as f32;
            (y.iter().map(|y| (y - mean).powi(2)).sum::<f32>() / (y.len() - 1) as f32).sqrt()
        })
        .collect();
    let want: Vec<f32> = probable.iter().map(|e| e / 0.6745).collect();
    eprintln!("rpg spread, 20 shots: SD {sd:.2?} m against the manual's {want:.2?}");
    // Twenty shots know an SD to about a sixth; the band is twice that.
    for (s, w) in sd.iter().zip(&want).skip(1) {
        assert!((s / w - 1.0).abs() < 0.35, "SD {s} against {w}: {sd:?}");
    }
}

#[test]
fn the_motors_energy_is_the_rockets_kinetic_energy_gained_and_the_exhausts_heat() {
    let p = Play::new(1).unwrap();
    let gun = p.guns[rpg(&p)].clone();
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
        let k = rpg(&p);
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
