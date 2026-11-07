//! Plan step 3 (pixel-game-4#11): the controller on a plain grid of the real materials at 3 cm, against the numbers in
//! `data/character.toml` and the laws they come from.

use jp_base::rng::random_unit;
use jp_character::Character;
use jp_character::controller::{Controller, Intent, Push};
use jp_character::ground::{PxBox, Traction, fits};
use jp_materials::{Family, MaterialId, Table};
use jp_play::{Cell, Kind, Matter, Props};

const P: f32 = 0.03;
const DT: f32 = 1.0 / 60.0;
const G: f32 = 9.81;

struct Grid {
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { w, h, cells: vec![empty; (w * h) as usize], table: Table::builtin().unwrap() }
    }

    fn set(&mut self, name: &str, x: i32, y: i32) {
        let material = self.table.id(name).unwrap().0;
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.cells[(y * self.w + x) as usize] = Cell { kind, material };
        }
    }

    /// `name` in every column x0..x1 up to (not including) `top(x)`.
    fn ground(&mut self, name: &str, x0: i32, x1: i32, top: impl Fn(i32) -> i32) {
        for x in x0..x1 {
            for y in 0..top(x) {
                self.set(name, x, y);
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
        P
    }
    fn gravity_m_s2(&self) -> f32 {
        G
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
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {}
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {}
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        false
    }
}

fn controller(g: &Grid) -> Controller {
    Controller::new(&Character::builtin().unwrap(), &g.table, P, DT).unwrap()
}

/// A flat floor of `name` with its surface at row 10.
fn flat(name: &str, w: i32) -> Grid {
    let mut g = Grid::new(w, 120);
    g.ground(name, 0, w, |_| 10);
    g
}

fn walk(x: f32) -> Intent {
    Intent { move_x: x, ..Intent::default() }
}

const NONE: Push = Push { force_n: [0.0, 0.0], impulse_n_s: [0.0, 0.0] };

#[test]
fn the_traction_table_names_real_materials_and_covers_every_standing_one() {
    let ch = Character::builtin().unwrap();
    let table = Table::builtin().unwrap();
    let t = Traction::new(&table, &ch.sole).unwrap();
    assert!(t.defaulted().is_empty(), "no row: {:?}", t.defaulted());
    assert_eq!(t.mu(table.id("rock").unwrap().0), 1.1);
    assert_eq!(t.mu(table.id("water").unwrap().0), 0.0);
    let mut bad = ch.sole.clone();
    bad[0].material = "unobtainium".into();
    assert!(Traction::new(&table, &bad).is_err());
}

#[test]
fn the_box_is_15_by_57_px_and_steps_3_px_at_3_cm() {
    let g = flat("rock", 100);
    let mut c = controller(&g);
    assert!(c.reset(&g, [1.5, 0.30], [0.0, 0.0]));
    assert_eq!(c.bbox(), PxBox { x: 43, y: 10, w: 15, h: 57 });
    assert_eq!(c.step_px(), 3);
    assert!(c.grounded());
    assert!((c.mass_kg() - 75.02).abs() < 0.01, "{}", c.mass_kg());
}

/// Walks at a rise of `rise_px` at column 60 for 2 s; how far the feet got, m.
fn walk_at_step(rise_px: i32) -> f32 {
    let mut g = flat("rock", 200);
    g.ground("rock", 60, 200, |_| 10 + rise_px);
    let mut c = controller(&g);
    c.reset(&g, [1.0, 0.30], [0.0, 0.0]);
    for _ in 0..120 {
        c.step(&g, walk(1.0), NONE);
    }
    c.feet_m()[0]
}

#[test]
fn a_3_px_step_is_walked_up_and_4_px_is_a_wall() {
    let (up, wall) = (walk_at_step(3), walk_at_step(4));
    println!("2 s walking from 1 m at a step of 3 px: feet at {up:.3} m; at 4 px: {wall:.3} m (the step at 1.8 m)");
    assert!(up > 2.6, "{up}");
    assert!(wall < 1.8 - 7.0 * P + 1e-3, "{wall}");
}

/// A ramp of `deg` from column 40, flat below it; the figure set on it at column 100.
fn ramp(deg: f32) -> Grid {
    let mut g = Grid::new(260, 220);
    let k = deg.to_radians().tan();
    g.ground("rock", 0, 260, |x| 10 + ((x - 40).max(0) as f32 * k) as i32);
    g
}

fn on_ramp(g: &Grid, c: &mut Controller, x_px: i32) {
    let top = (0..g.h).rev().find(|&y| g.at(x_px + 14, y).kind.solid()).unwrap() + 1;
    assert!(c.reset(g, [(x_px as f32 + 7.5) * P, top as f32 * P], [0.0, 0.0]));
}

#[test]
fn rock_holds_and_is_walked_up_at_45_degrees_and_is_slid_off_at_50() {
    // mu 1.1 for boot on rock: tan 45 = 1.0 holds, tan 50 = 1.19 does not
    let g = ramp(45.0);
    let mut c = controller(&g);
    on_ramp(&g, &mut c, 100);
    let start = c.feet_m();
    for _ in 0..60 {
        c.step(&g, walk(0.0), NONE);
    }
    let held = c.feet_m();
    for _ in 0..180 {
        c.step(&g, walk(1.0), NONE);
    }
    let climbed = c.feet_m();
    println!("45 deg: stood 1 s, moved {:.3} m; walked 3 s, rose {:.3} m", (held[0] - start[0]).abs(), climbed[1] - held[1]);
    assert!((held[0] - start[0]).abs() < 2.0 * P && (held[1] - start[1]).abs() < 2.0 * P, "{start:?} {held:?}");
    assert!(climbed[1] - held[1] > 0.5, "{climbed:?}");

    let g = ramp(50.0);
    let mut c = controller(&g);
    on_ramp(&g, &mut c, 100);
    let start = c.feet_m();
    for _ in 0..60 {
        c.step(&g, walk(0.0), NONE);
    }
    let slid = c.feet_m();
    // from rest at g (sin 50 - mu cos 50) = 0.576 m/s^2 along the slope: 0.288 m in 1 s, 0.221 m of it down
    let (s, co) = 50f32.to_radians().sin_cos();
    let law = 0.5 * G * (s - 1.1 * co) * s;
    println!("50 deg: stood 1 s, slid {:.3} m down against {law:.3}", start[1] - slid[1]);
    assert!((start[1] - slid[1] - law).abs() <= 0.1 * law, "{start:?} {slid:?}");
}

/// The highest the feet rise after a jump pressed standing on rock, carrying `kg`, m.
fn apex(kg: f32) -> f32 {
    let g = flat("rock", 100);
    let mut c = controller(&g);
    c.carry(kg);
    c.reset(&g, [1.5, 0.30], [0.0, 0.0]);
    let y0 = c.feet_m()[1];
    let mut top = y0;
    c.step(&g, Intent { jump: true, ..Intent::default() }, NONE);
    for _ in 0..90 {
        top = top.max(c.feet_m()[1]);
        c.step(&g, Intent::default(), NONE);
    }
    top - y0
}

#[test]
fn the_jump_rises_0_45_m_and_a_15_kg_pack_takes_it_by_the_mass_ratio_squared() {
    let (light, heavy) = (apex(0.0), apex(15.0));
    let want = (75.02f32 / 90.02).powi(2);
    println!("apex {light:.4} m (v^2 / 2 g = 0.4524); with 15 kg {heavy:.4} m, ratio {:.4} against (m / m')^2 = {want:.4}", heavy / light);
    assert!((light - 0.45).abs() <= 0.02, "{light}");
    assert!((heavy / light - want).abs() <= 0.02 * want, "{}", heavy / light);
}

/// Walks off a ledge, then presses jump on the `n`th tick in the air; the vertical speed after it.
fn coyote(n: u32) -> f32 {
    let mut g = Grid::new(200, 120);
    g.ground("rock", 0, 100, |_| 60);
    g.ground("rock", 100, 200, |_| 2);
    let mut c = controller(&g);
    c.reset(&g, [2.4, 1.8], [0.0, 0.0]);
    for _ in 0..600 {
        if !c.grounded() {
            break;
        }
        c.step(&g, walk(1.0), NONE);
    }
    assert!(!c.grounded(), "never left the ledge");
    for _ in 1..n {
        c.step(&g, walk(1.0), NONE);
    }
    c.step(&g, Intent { move_x: 1.0, jump: true, ..Intent::default() }, NONE);
    c.velocity()[1]
}

#[test]
fn coyote_time_allows_a_jump_up_to_0_1_s_after_the_ledge() {
    let (on, late) = (coyote(6), coyote(7));
    println!("jump pressed 6 ticks (0.100 s) off the ledge: vy {on:.3} m/s; 7 ticks (0.117 s): {late:.3}");
    assert!(on > 2.5 && late < 0.0, "{on} {late}");
}

/// Drops from 1 m and presses jump `d` ticks before the first tick on the ground; whether it fired there.
fn buffered(d: Option<u32>) -> (u32, bool) {
    let g = flat("rock", 100);
    let mut c = controller(&g);
    c.reset(&g, [1.5, 1.3], [0.0, 0.0]);
    let mut k = 0;
    let first = loop {
        if c.grounded() || k > 600 {
            break k;
        }
        let jump = d.is_some_and(|d| k + d == LANDS);
        c.step(&g, Intent { jump, ..Intent::default() }, NONE);
        k += 1;
    };
    c.step(&g, Intent::default(), NONE);
    (first, c.velocity()[1] > 2.5)
}

/// The tick the drop from 1 m is first on the ground, from `buffered(None)`.
const LANDS: u32 = 27;

#[test]
fn a_jump_pressed_up_to_0_12_s_before_landing_fires_on_landing() {
    let (lands, _) = buffered(None);
    assert_eq!(lands, LANDS, "the drop's landing tick moved");
    let (on, late) = (buffered(Some(7)).1, buffered(Some(8)).1);
    println!("drop from 1 m on the ground at tick {lands}; pressed 7 ticks (0.117 s) before: {on}; 8 (0.133 s): {late}");
    assert!(on && !late);
}

#[test]
fn a_run_on_turf_reaches_3_5_m_s_in_0_3_s() {
    let g = flat("turf", 300);
    let mut c = controller(&g);
    c.reset(&g, [1.0, 0.30], [0.0, 0.0]);
    for _ in 0..18 {
        c.step(&g, Intent { move_x: 1.0, run: true, ..Intent::default() }, NONE);
    }
    let v = c.velocity()[0];
    println!("run on turf: {v:.3} m/s at 0.30 s");
    assert!((0.98 * 3.5..=3.5).contains(&v), "{v}");
}

#[test]
fn let_go_on_ice_at_3_5_m_s_slides_v2_over_2_mu_g() {
    let g = flat("ice", 400);
    let mut c = controller(&g);
    c.reset(&g, [1.0, 0.30], [3.5, 0.0]);
    let x0 = c.feet_m()[0];
    let mut ticks = 0;
    while c.velocity()[0] > 0.0 && ticks < 600 {
        c.step(&g, walk(0.0), NONE);
        ticks += 1;
    }
    let (got, want) = (c.feet_m()[0] - x0, 3.5f32 * 3.5 / (2.0 * 0.1 * G));
    println!("ice: slid {got:.3} m in {:.2} s against {want:.3} m", ticks as f32 * DT);
    assert!((got - want).abs() <= 0.05 * want, "{got} {want}");
}

#[test]
fn ten_thousand_random_ticks_never_put_the_box_in_a_solid_pixel() {
    let mut g = Grid::new(400, 200);
    g.ground("rock", 0, 400, |x| 10 + if (120..160).contains(&x) { (x - 120) * 2 / 3 } else { 0 });
    g.ground("turf", 160, 220, |x| 36 + (x % 7) / 3);
    g.ground("ice", 220, 300, |_| 14);
    g.ground("sand", 300, 340, |x| 14 + (x - 300) / 4);
    for x in 60..100 {
        for y in 70..74 {
            g.set("steel", x, y); // a ceiling
        }
    }
    for x in 250..262 {
        for y in 14..18 {
            g.set("rock", x, y); // a 4 px block
        }
    }
    let mut c = controller(&g);
    assert!(c.reset(&g, [1.0, 0.30], [0.0, 0.0]));
    let u = |k: u64, purpose: u32| random_unit(23, k, 0, purpose);
    for k in 0..10_000u64 {
        let intent = Intent { move_x: u(k, 0) * 2.0 - 1.0, run: u(k, 1) < 0.5, crouch: u(k, 2) < 0.2, jump: u(k, 3) < 0.3, ..Intent::default() };
        let impulse = if u(k, 4) < 0.02 { [(u(k, 5) * 2.0 - 1.0) * 400.0, (u(k, 6) * 2.0 - 1.0) * 400.0] } else { [0.0, 0.0] };
        let force = [(u(k, 7) * 2.0 - 1.0) * 300.0, 0.0];
        c.step(&g, intent, Push { force_n: force, impulse_n_s: impulse });
        assert!(fits(&g, c.bbox()), "{k}: {:?}", c.bbox());
        assert!(c.feet_m().iter().chain(&c.velocity()).all(|v| v.is_finite()), "{k}");
    }
    println!("10 000 random ticks: last box {:?}, {} px capped", c.bbox(), c.capped());
}

#[test]
fn a_crouch_under_a_low_ceiling_holds_until_there_is_room_to_stand() {
    let mut g = flat("rock", 300);
    for x in 80..140 {
        for y in 50..54 {
            g.set("steel", x, y); // 40 px of headroom: under the 57 px box, over the 32 px crouch
        }
    }
    let mut c = controller(&g);
    c.reset(&g, [1.5, 0.30], [0.0, 0.0]);
    let crouch = Intent { move_x: 1.0, crouch: true, ..Intent::default() };
    let mut ticks = 0;
    while c.bbox().x < 100 && ticks < 600 {
        c.step(&g, crouch, NONE);
        ticks += 1;
    }
    assert!(c.crouched() && c.bbox().x >= 100, "{:?}", c.bbox());
    c.step(&g, Intent::default(), NONE);
    assert!(c.crouched(), "stood up into the ceiling");
    while c.bbox().x < 140 && ticks < 1200 {
        c.step(&g, walk(1.0), NONE);
        ticks += 1;
    }
    c.step(&g, walk(1.0), NONE);
    println!("crouched under a 40 px ceiling, stood at column {} after {ticks} ticks", c.bbox().x);
    assert!(!c.crouched());
}
