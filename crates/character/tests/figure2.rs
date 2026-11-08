//! Characters 2 (pixel-game-4#300, docs/plans/figure2.md) on a plain grid: what the ground gives the box and so takes
//! back, harm from a hit and a landing, a fall stopped by a wall, and a figure saved and restored mid-fall.

use jp_character::Character;
use jp_character::controller::{Intent, Push};
use jp_character::figure::{Figure, State};
use jp_materials::{Family, MaterialId, Table};
use jp_play::{Cell, Kind, Matter, Props};

const P: f32 = 0.03;
const DT: f32 = 1.0 / 60.0;
const G: f32 = 9.81;

struct Grid {
    p: f32,
    w: i32,
    h: i32,
    cells: Vec<Cell>,
    table: Table,
}

impl Grid {
    fn new(w: i32, h: i32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { p: P, w, h, cells: vec![empty; (w * h) as usize], table: Table::builtin().unwrap() }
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
        self.p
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

const NONE: Push = Push { force_n: [0.0, 0.0], impulse_n_s: [0.0, 0.0] };

/// A rock floor with its surface at row 10, `w` columns of `p` m.
fn flat(w: i32, p: f32) -> Grid {
    let mut g = Grid::new(w, 160);
    g.p = p;
    g.ground("rock", 0, w, |_| 10);
    g
}

fn figure(g: &Grid, b: f32, x_m: f32) -> Figure {
    let ch = Character::builtin().unwrap().at_scale(b).unwrap();
    let mut f = Figure::new(&ch, &g.table, g.p, DT).unwrap();
    assert!(f.place(g, [x_m, 10.0 * g.p], 1.0));
    for _ in 0..10 {
        f.step(g, Intent::default(), NONE);
    }
    f
}

const SCALES: [(f32, f32); 3] = [(1.0, P), (0.25, 0.0375), (0.1, 0.015)];

#[test]
fn standing_the_ground_gives_the_weight_and_a_jump_its_push_off() {
    for (b, p) in SCALES {
        let g = flat(400, p);
        let mut f = figure(&g, b, 1.0);
        let m = f.mass_kg();
        f.step(&g, Intent::default(), NONE);
        let c = f.controller().contact_ns();
        assert!(c[0].abs() < 1e-4 * m && (c[1] - m * G * DT).abs() < 1e-3 * m * G * DT, "b {b}: {c:?}");
        f.step(&g, Intent { jump: true, ..Intent::default() }, NONE);
        let push = f.character().controller.leg_n * f.character().controller.push_s;
        assert!((f.controller().contact_ns()[1] - push).abs() < 1e-3 * push);
        let mut landed = 0.0f32;
        for _ in 0..240 {
            f.step(&g, Intent::default(), NONE);
            landed = landed.max(f.controller().landed_m_s());
        }
        let v = push / m;
        assert!((landed - v).abs() < 0.1 * v, "b {b}: landed at {landed}, took off at {v}");
        assert_eq!(f.health(), 1.0, "b {b}: its own jump does not hurt it");
    }
}

#[test]
fn walking_off_the_legs_push_the_ground_back() {
    for (b, p) in SCALES {
        let g = flat(400, p);
        let mut f = figure(&g, b, 1.0);
        f.step(&g, Intent { move_x: 1.0, ..Intent::default() }, NONE);
        assert!(f.controller().contact_ns()[0] > 0.0, "b {b}: the ground pushes it forward, so it takes a push back");
    }
}

#[test]
fn a_hit_past_hurt_downs_it_inside_the_capture_point_and_enough_hits_kill_it() {
    for (b, p) in SCALES {
        let g = flat(600, p);
        let mut f = figure(&g, b, 4.0 * b + 0.5);
        let (hurt, lethal) = (f.character().figure.hurt_m_s, f.character().figure.lethal_m_s);
        assert!((hurt - 4.5 * b.sqrt()).abs() < 1e-4 && (lethal - 17.0 * b.sqrt()).abs() < 1e-4, "speeds scale by sqrt b");
        let capture = f.capture_m_s(G);
        assert!(capture > 0.5 * hurt, "b {b}: capture {capture}");
        // Straight down: no lean from it, so only the harm can down it.
        let dv = hurt + 0.6 * (lethal - hurt);
        f.step(&g, Intent::default(), Push { force_n: [0.0, 0.0], impulse_n_s: [0.0, -dv * f.mass_kg()] });
        assert!((f.health() - 0.4).abs() < 1e-3, "b {b}: health {}", f.health());
        assert_eq!(f.state(), State::Fall);
        for _ in 0..600 {
            f.step(&g, Intent::default(), NONE);
        }
        assert_eq!(f.state(), State::Stand, "b {b}: hurt, it gets up");
        f.step(&g, Intent::default(), Push { force_n: [0.0, 0.0], impulse_n_s: [0.0, -dv * f.mass_kg()] });
        assert!(f.dead(), "b {b}");
        for _ in 0..1200 {
            f.step(&g, Intent { move_x: 1.0, jump: true, ..Intent::default() }, NONE);
        }
        assert_eq!(f.state(), State::Down, "b {b}: dead, it stays down");
    }
}

#[test]
fn a_drop_landing_past_hurt_harms_it_by_the_landing_speed() {
    for (b, p) in SCALES {
        let mut g = Grid::new(400, 400);
        g.p = p;
        g.ground("rock", 0, 400, |_| 10);
        let ch = Character::builtin().unwrap().at_scale(b).unwrap();
        let mut f = Figure::new(&ch, &g.table, p, DT).unwrap();
        let fp = &ch.figure;
        let v = fp.hurt_m_s + 0.3 * (fp.lethal_m_s - fp.hurt_m_s);
        let h = v * v / (2.0 * G);
        assert!(!f.place(&g, [1.0, 10.0 * p + h], 1.0) || f.state() == State::Air);
        let mut landed = 0.0f32;
        for _ in 0..600 {
            f.step(&g, Intent::default(), NONE);
            landed = landed.max(f.controller().landed_m_s());
        }
        assert!((landed - v).abs() < 0.05 * v + G * DT, "b {b}: landed at {landed}, wants {v}");
        let want = 1.0 - (landed - fp.hurt_m_s) / (fp.lethal_m_s - fp.hurt_m_s);
        assert!((f.health() - want).abs() < 1e-3, "b {b}: health {}, wants {want}", f.health());
        assert_eq!(f.readout().falls, 1);
    }
}

/// The lean a figure knocked toward a wall `gap` heights to its right comes to rest at, and whether a bone went into
/// the wall falling or lying.
fn fall_at_wall(b: f32, p: f32, gap: f32) -> (f32, bool, Figure) {
    fall_at_wall_from(b, p, gap, 1.2)
}

/// As [`fall_at_wall`], knocked at `capture` times the speed that tips it.
fn fall_at_wall_from(b: f32, p: f32, gap: f32, capture: f32) -> (f32, bool, Figure) {
    let mut g = flat(600, p);
    let ch = Character::builtin().unwrap().at_scale(b).unwrap();
    let x = 4.0 * b + 0.5;
    let wall = ((x + gap * ch.skeleton.height_m) / p).round() as i32;
    g.ground("rock", wall, wall + 10, |_| 150);
    let mut f = figure(&g, b, x);
    let dv = capture * f.capture_m_s(G);
    f.step(&g, Intent::default(), Push { force_n: [0.0, 0.0], impulse_n_s: [dv * f.mass_kg(), 0.0] });
    let mut through = false;
    let mut rest = 0.0;
    for _ in 0..240 {
        f.step(&g, Intent::default(), NONE);
        if matches!(f.state(), State::Fall | State::Down) {
            through |= f.poses().iter().any(|q| q.x > (wall as f32 + 1.0) * p);
        }
        if f.state() == State::Down {
            rest = f.readout().theta;
        }
    }
    (rest, through, f)
}

#[test]
fn a_fall_toward_a_wall_stops_leaning_on_it_and_gets_up_from_there() {
    for (b, p) in SCALES {
        let (open, _, _) = fall_at_wall(b, p, 3.0);
        assert!((open - core::f32::consts::FRAC_PI_2).abs() < 1e-3, "b {b}: with room it lies flat, {open}");
        // The arms flung ahead reach the wall first.
        let (lean, through, f) = fall_at_wall(b, p, 0.8);
        assert!(lean > 0.15 && lean < 1.2, "b {b}: 0.8 of a height off, it leans on the wall at {lean} rad");
        assert!(!through, "b {b}: no bone past the wall's face");
        // Knocked hard, as hard as a knock goes, the box slides toward the wall as it turns: it leans on it, or where it
        // came flush, the wall turns it back the other way; never through.
        let knock = Character::builtin().unwrap().at_scale(b).unwrap().figure.knock_max_m_s;
        let hard = knock / f.capture_m_s(G);
        let (lean, through, _) = fall_at_wall_from(b, p, 0.4, hard);
        let leans = lean > 0.05 && lean < 1.2;
        let back = (lean + core::f32::consts::FRAC_PI_2).abs() < 1e-3;
        assert!(leans || back, "b {b}: knocked at {knock} m/s 0.4 of a height off, it leans on it or falls back off it: {lean}");
        assert!(!through, "b {b}: knocked hard, no bone past the wall's face");
        let mut up = false;
        let g = flat(600, p);
        let mut f = f;
        for _ in 0..600 {
            f.step(&g, Intent::default(), NONE);
            up |= f.state() == State::Stand;
        }
        assert!(up, "b {b}: it gets up from the lean");
    }
}

#[test]
fn a_figure_saved_mid_fall_and_restored_goes_on_exactly_as_the_original() {
    for (b, p) in SCALES {
        let g = flat(600, p);
        let mut f = figure(&g, b, 4.0 * b + 0.5);
        let dv = 1.5 * f.capture_m_s(G);
        f.step(&g, Intent { move_x: 1.0, ..Intent::default() }, Push { force_n: [0.0, 0.0], impulse_n_s: [dv * f.mass_kg(), 0.0] });
        for _ in 0..3 {
            f.step(&g, Intent::default(), NONE);
        }
        let mut w = jp_base::bytes::Writer::default();
        f.save(&mut w);
        let mut copy = figure(&g, b, 1.0);
        copy.restore(&g, &mut jp_base::bytes::Reader::new(&w.0)).unwrap();
        assert_eq!(copy.readout(), f.readout(), "b {b}");
        for k in 0..300 {
            let i = Intent { move_x: if k > 200 { 1.0 } else { 0.0 }, ..Intent::default() };
            f.step(&g, i, NONE);
            copy.step(&g, i, NONE);
            assert_eq!(copy.readout(), f.readout(), "b {b} tick {k}");
            assert_eq!(copy.poses(), f.poses());
        }
        let other = flat(600, p * 2.0);
        let mut wrong = figure(&other, b, 4.0 * b + 0.5);
        assert!(wrong.restore(&other, &mut jp_base::bytes::Reader::new(&w.0)).is_err());
        assert!(copy.restore(&g, &mut jp_base::bytes::Reader::new(&w.0[..w.0.len() - 2])).is_err());
    }
}
