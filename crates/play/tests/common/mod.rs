//! The CPU `Matter` the laws are tested on (ADR 0066): a plain grid of the builtin materials at a chosen pixel size.
//! What it is handed is recorded, not moved: impulses summed per pixel, lifted pixels and broken chips taken out of the
//! grid, placed particles listed. Every speed handed to it is checked against `v_solver`.
#![allow(dead_code)]

use jp_materials::{Family, MaterialId, Table};
use jp_play::guns::{Projectile, builtin_all};
use jp_play::projectile::{Body, march};
use jp_play::resist::v_solver;
use jp_play::{Cell, Draws, Flight, Flown, Handoff, Kind, Matter, Props, substeps_affordable};
use std::collections::BTreeMap;

pub const TICK_HZ: f32 = 60.0;
pub const TICK_S: f32 = 1.0 / TICK_HZ;
/// data/settings.toml's `cfl`: matter cells a particle crosses at most a substep.
pub const CFL: f32 = 4.0;
/// The two play pixels the bands are judged at, m.
pub const PIXELS_M: [f32; 2] = [0.03, 0.015];

pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub pixel_m: f32,
    pub gravity: f32,
    pub cells: Vec<Cell>,
    pub table: Table,
    pub vmax: f32,
    pub impulses: BTreeMap<(i32, i32), [f64; 2]>,
    pub placed: Vec<([f32; 4], u16)>,
    pub lifts: usize,
    pub broken: usize,
    /// Speeds over `v_solver` the grid was handed: impulses that would move their pixel faster, placed particles.
    pub over: usize,
    pub fastest: f32,
}

impl Grid {
    pub fn new(w: i32, h: i32, pixel_m: f32, gravity: f32) -> Grid {
        let empty = Cell { kind: Kind::Empty, material: 0 };
        let vmax = v_solver(substeps_affordable(), CFL, 2.0 * pixel_m, TICK_HZ);
        Grid {
            w,
            h,
            pixel_m,
            gravity,
            cells: vec![empty; (w * h) as usize],
            table: Table::builtin().unwrap(),
            vmax,
            impulses: BTreeMap::new(),
            placed: Vec::new(),
            lifts: 0,
            broken: 0,
            over: 0,
            fastest: 0.0,
        }
    }

    pub fn id(&self, name: &str) -> u16 {
        self.table.id(name).unwrap_or_else(|| panic!("no material {name}")).0
    }

    /// `name` over x0..x1, y0..y1.
    pub fn fill(&mut self, name: &str, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
        let material = self.id(name);
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                self.cells[(y * self.w + x) as usize] = Cell { kind, material };
            }
        }
    }

    pub fn clear(&mut self, x: i32, y: i32) {
        self.cells[(y * self.w + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
    }

    fn mass(&self, x: i32, y: i32) -> f32 {
        let c = self.at(x, y);
        let s = self.pixel_m;
        self.props(c.material).map_or(0.0, |p| p.density_kg_m3 * s * s * s)
    }

    fn check(&mut self, v: f32) {
        self.fastest = self.fastest.max(v);
        if v > self.vmax * (1.0 + 1e-4) {
            self.over += 1;
        }
    }
}

impl Matter for Grid {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn pixel_m(&self) -> f32 {
        self.pixel_m
    }
    fn gravity_m_s2(&self) -> f32 {
        self.gravity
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
    fn v_solver(&self) -> f32 {
        self.vmax
    }
    fn room(&self) -> bool {
        true
    }
    fn impulse(&mut self, x: i32, y: i32, p: [f32; 2]) -> bool {
        let m = self.mass(x, y);
        if m > 0.0 {
            self.check(p[0].hypot(p[1]) / m);
        }
        let e = self.impulses.entry((x, y)).or_default();
        e[0] += f64::from(p[0]);
        e[1] += f64::from(p[1]);
        true
    }
    fn lift(&mut self, x: i32, y: i32) -> bool {
        self.lifts += 1;
        self.clear(x, y);
        true
    }
    fn break_cell(&mut self, _: (i32, i32), pixels: &[(i32, i32)]) {
        self.broken += 1;
        for &(x, y) in pixels {
            self.clear(x, y);
        }
    }
    fn place(&mut self, x: f32, y: f32, v: [f32; 2], material: u16) -> bool {
        self.check(v[0].hypot(v[1]));
        self.placed.push(([x, y, v[0], v[1]], material));
        true
    }
}

pub fn projectile(name: &str) -> Projectile {
    builtin_all().unwrap().projectile(name).unwrap_or_else(|| panic!("no projectile {name}")).clone()
}

/// The momentum of everything in flight, N s.
pub fn flying(f: &Flight) -> [f64; 2] {
    let mut p = [0.0f64; 2];
    for b in f.bodies.iter().chain(f.nades.iter().map(|n| &n.body)) {
        let q = b.momentum();
        p[0] += f64::from(q[0]);
        p[1] += f64::from(q[1]);
    }
    p
}

/// One body of `row` from world pixel `at` at `v`, ticked with its hand-off until nothing is in flight (lifted pixels
/// included), at most `ticks`. Returns where the round ended and the hand-off.
pub fn shoot(g: &mut Grid, row: &Projectile, at: (f32, f32), v: [f32; 2], ticks: u32) -> ([f32; 4], Handoff) {
    let mut f = Flight::default();
    let mut h = Handoff::default();
    let mut draws = Draws::new(1);
    f.bodies.push(Body::of(row, 1, at, v));
    let mut end = [at.0, at.1, v[0], v[1]];
    for _ in 0..ticks {
        h.begin();
        for o in f.step(g, &mut h, &mut draws, &[], TICK_S) {
            if let Flown::Round { id: 1, strike, .. } = o {
                end = strike.end;
            }
        }
        h.resolve(g);
        f.lifted(&h, g.pixel_m);
        if f.bodies.is_empty() {
            break;
        }
    }
    (end, h)
}

/// A body of `row` marched in short steps of `dt` through the matter, without the grid moving: its (x, y, speed)
/// after each, until it stops or leaves, at most `steps`.
pub fn trace(g: &Grid, row: &Projectile, at: (f32, f32), v: [f32; 2], dt: f32, steps: u32) -> Vec<[f32; 3]> {
    let mut h = Handoff::default();
    let mut draws = Draws::new(1);
    let mut b = Body::of(row, 1, at, v);
    let mut out = vec![[b.x, b.y, b.speed()]];
    for _ in 0..steps {
        let st = march(&mut b, g, &mut h, &mut draws, dt);
        out.push([b.x, b.y, b.speed()]);
        if st.stopped || st.left {
            break;
        }
    }
    out
}
