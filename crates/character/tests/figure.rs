//! The figure (pixel-game-4#271, docs/plans/characters.md) on a plain grid: walking speed, the jump's apex, the feet
//! on the ground, a knock past the capture point falling it and the get-up, at the adult's size and the toy scale.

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

fn walk(x: f32) -> Intent {
    Intent { move_x: x, ..Intent::default() }
}

/// A flat rock floor with its surface at row 10, `w` columns of `p` m.
fn flat(w: i32, p: f32) -> Grid {
    let mut g = Grid::new(w, 120);
    g.p = p;
    g.ground("rock", 0, w, |_| 10);
    g
}

fn figure(g: &Grid, b: f32, x_m: f32) -> Figure {
    let ch = Character::builtin().unwrap().at_scale(b).unwrap();
    let mut f = Figure::new(&ch, &g.table, g.p, DT).unwrap();
    assert!(f.place(g, [x_m, 10.0 * g.p], 1.0));
    f
}

fn finite(f: &Figure) -> bool {
    f.poses().iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.a.is_finite())
}

/// The lowest point of the figure's circles, m.
fn lowest(f: &Figure) -> f32 {
    f.character().skeleton.lowest(f.poses())
}

#[test]
fn it_walks_at_the_walking_speed_with_its_feet_on_the_floor() {
    for (b, p) in [(1.0, P), (0.25, 0.0375)] {
        let g = flat(400, p);
        let mut f = figure(&g, b, 2.0 * b + 0.5);
        let floor = 10.0 * p;
        let mut xs = Vec::new();
        for k in 0..240 {
            f.step(&g, walk(1.0), NONE);
            assert!(finite(&f));
            xs.push(f.readout().feet_m[0]);
            if k > 30 {
                let low = lowest(&f);
                assert!((low - floor).abs() < 0.06 * b + p, "b {b} tick {k}: lowest {low}, floor {floor}");
            }
        }
        let v = (xs[239] - xs[179]) / (60.0 * DT);
        let want = f.character().controller.walk_m_s;
        assert!((v - want).abs() < 0.05 * want, "b {b}: walked {v} m/s, wants {want}");
        assert_eq!(f.state(), State::Walk);
    }
}

#[test]
fn the_jump_reaches_v_squared_over_2g() {
    for (b, p) in [(1.0, P), (0.25, 0.0375)] {
        let g = flat(200, p);
        let mut f = figure(&g, b, 1.0);
        for _ in 0..10 {
            f.step(&g, Intent::default(), NONE);
        }
        let y0 = f.readout().feet_m[1];
        let mut top = y0;
        let mut air = false;
        for k in 0..120 {
            f.step(&g, Intent { jump: k < 3, ..Intent::default() }, NONE);
            top = top.max(f.readout().feet_m[1]);
            air |= f.state() == State::Air;
            assert!(finite(&f));
        }
        let c = &f.character().controller;
        let v = c.leg_n * c.push_s / f.mass_kg();
        let want = v * v / (2.0 * G);
        assert!(air && (top - y0 - want).abs() < want * 0.1 + p, "b {b}: apex {} m, wants {want}", top - y0);
        assert_eq!(f.state(), State::Stand);
    }
}

/// Knocks a standing figure at `dv` m/s along +x; the states it went through and the ticks to standing again.
fn knock(b: f32, p: f32, dv: f32) -> (Vec<State>, usize, Figure) {
    let g = flat(600, p);
    let mut f = figure(&g, b, 4.0 * b + 0.5);
    for _ in 0..10 {
        f.step(&g, Intent::default(), NONE);
    }
    let j = Push { force_n: [0.0, 0.0], impulse_n_s: [dv * f.mass_kg(), 0.0] };
    let mut seen = vec![f.state()];
    let mut back = usize::MAX;
    for k in 0..600 {
        f.step(&g, Intent::default(), if k == 0 { j } else { NONE });
        assert!(finite(&f));
        if seen.last() != Some(&f.state()) {
            seen.push(f.state());
        }
        if f.state() == State::Down {
            assert!((lowest(&f) - 10.0 * p).abs() < 1e-3, "lying on the floor");
        }
        if k > 0 && f.state() == State::Stand && back == usize::MAX {
            back = k;
        }
    }
    (seen, back, f)
}

#[test]
fn a_knock_inside_the_capture_point_is_walked_off() {
    let (seen, _, f) = knock(1.0, P, 1.5);
    assert!(!seen.contains(&State::Fall), "{seen:?}");
    assert_eq!(f.readout().falls, 0);
}

#[test]
fn a_knock_past_the_capture_point_falls_it_and_it_gets_up() {
    for (b, p) in [(1.0, P), (0.25, 0.0375)] {
        let ch = Character::builtin().unwrap().at_scale(b).unwrap();
        let g = flat(10, p);
        let cap = Figure::new(&ch, &g.table, p, DT).unwrap().capture_m_s(G);
        let (seen, back, f) = knock(b, p, 1.3 * cap);
        let order = [State::Stand, State::Fall, State::Down, State::GetUp, State::Stand];
        assert!(seen.starts_with(&order), "b {b}: {seen:?}");
        let fig = &ch.figure;
        let most = (fig.getup_s + fig.down_still_s + 2.0 * b.sqrt()) / DT;
        assert!((back as f32) < most, "b {b}: up after {back} ticks, at most {most}");
        assert!(back as f32 > (fig.getup_s + fig.down_still_s) / DT);
        assert_eq!(f.readout().falls, 1);
    }
}

#[test]
fn a_knock_is_capped_at_the_most_the_figure_takes() {
    let (_, _, f) = knock(0.25, 0.0375, 1000.0);
    let fig = &f.character().figure;
    assert!(finite(&f));
    let g = flat(600, 0.0375);
    let mut f = figure(&g, 0.25, 1.5);
    f.step(&g, Intent::default(), Push { force_n: [0.0, 0.0], impulse_n_s: [1.0e6, 0.0] });
    let v = f.readout().v_m_s[0];
    assert!(v <= fig.knock_max_m_s + 1e-3, "{v}");
}

#[test]
fn it_faces_and_points_at_the_aim() {
    let g = flat(200, P);
    let mut f = figure(&g, 1.0, 3.0);
    for _ in 0..60 {
        f.step(&g, Intent { aim: Some([1.0, 0.3 + 1.4]), ..Intent::default() }, NONE);
    }
    let r = f.readout();
    assert_eq!(r.facing, -1.0);
    assert!(r.aim_rad.abs() < 0.2, "{}", r.aim_rad);
    assert!(r.hand_m[0] < r.feet_m[0] - 0.3, "the hand is out toward the aim: {:?}", r.hand_m);
}
