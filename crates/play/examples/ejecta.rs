//! What the weapons throw, at each world scale (pixel-game-4#263, #264): every gun row, a charge and the laser fired
//! into sand, soil, packed soil, concrete, steel and water on a plain grid of the real materials, the browser's tick
//! order (fly, then place), at x1, the game's x2.5 and x10. Each launch is recorded by channel: what the solver was
//! given (placed debris, kicked loose pixels, pushes), and what the overlay draws (sparks, fragments, dust). Then the
//! puffs for the air and the crater.
//!
//! A launch's speed is compared three ways: m/s; over sqrt(k), the Froude speed, the same at every scale when the
//! scale holds (ADR 0107); and as the height it would rise in vacuum, in pixels, which is what the eye sees.
//!
//! usage: cargo run --release -p jp-play --example ejecta -- [out dir] [tag]
//!   writes <out>/<tag>-summary.csv, <out>/<tag>-series.csv, <out>/<tag>-puffs.csv and prints the summary.

use jp_materials::{Family, MaterialId, Settings, Table};
use jp_play::impact::{DUST, FRAG, PUFF, SPARK};
use jp_play::{Cell, Flown, Kind, Matter, Play, Props, blast};
use std::fmt::Write as _;

/// The scales measured: the harness's, the game's, the drawn vehicles'.
const SCALES: [f32; 3] = [1.0, 2.5, 10.0];
const TARGETS: [&str; 6] = ["sand", "soil", "packed soil", "concrete", "steel", "water"];
const WEAPONS: [&str; 10] = ["rifle", "pistol", "shotgun", "coax", "grenade", "launcher", "rpg", "micromissile", "charge", "laser"];
/// The grid, pixels, and the ground's top.
const W: i32 = 480;
const H: i32 = 260;
const TOP: i32 = 120;
/// Shots a case: each at its own x, far enough apart that no crater meets the last.
const SHOTS: [f32; 4] = [90.0, 190.0, 290.0, 390.0];
/// The muzzle sits this far back along the aim from where the shot meets the ground, px: past the muzzle gas's reach
/// at every scale measured, so only the strike throws anything.
const STANDOFF_PX: f32 = 40.0;
/// Aimed this far below the horizontal, rad.
const DIVE_RAD: f32 = std::f32::consts::FRAC_PI_3;
/// Ticks a case runs at most, and the laser's ticks on.
const TICKS_MAX: u32 = 1800;
const LASER_TICKS: u32 = 60;
/// Raw launches kept a case and channel, for the series.
const SERIES_MAX: usize = 100;

struct Grid {
    cells: Vec<Cell>,
    table: Table,
    s: f32,
    k: f32,
    g: f32,
    calm: f32,
    /// (channel, vx, vy) m/s.
    out: Vec<(&'static str, f32, f32)>,
}

impl Grid {
    fn new(k: f32, settings: &Settings) -> Grid {
        let s = 0.015 * k;
        // The GPU's calm at default quality: its least substeps a tick times cfl matter cells (two pixels) a substep.
        let dt = 1.0 / settings.tick_hz as f32;
        let lo = (dt / settings.matter.max_substep_s).ceil().max(1.0);
        let calm = lo * settings.matter.cfl * 2.0 * s / dt;
        let empty = Cell { kind: Kind::Empty, material: 0 };
        Grid { cells: vec![empty; (W * H) as usize], table: Table::builtin().unwrap(), s, k, g: settings.gravity_m_s2, calm, out: vec![] }
    }
    fn fill(&mut self, name: &str) -> u16 {
        let material = self.table.id(name).unwrap().0;
        let kind = match self.table.family(MaterialId(material)).unwrap() {
            Family::Solid => Kind::Ground,
            Family::Granular => Kind::Grains,
            Family::Liquid => Kind::Liquid,
        };
        for y in 0..TOP {
            for x in 0..W {
                self.cells[(y * W + x) as usize] = Cell { kind, material };
            }
        }
        material
    }
    fn clear(&mut self, x: i32, y: i32) {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            self.cells[(y * W + x) as usize] = Cell { kind: Kind::Empty, material: 0 };
        }
    }
}

impl Matter for Grid {
    fn table(&self) -> &Table {
        &self.table
    }
    fn size(&self) -> (i32, i32) {
        (W, H)
    }
    fn pixel_m(&self) -> f32 {
        self.s
    }
    fn world_scale(&self) -> f32 {
        self.k
    }
    fn gravity_m_s2(&self) -> f32 {
        self.g
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        self.cells[(y * W + x) as usize]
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
    fn kick(&mut self, _: i32, _: i32, v: [f32; 2]) -> bool {
        self.out.push(("kicked", v[0], v[1]));
        true
    }
    fn push(&mut self, _: i32, _: i32, dv: [f32; 2], _: u8) -> bool {
        self.out.push(("pushed", dv[0], dv[1]));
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
    fn place(&mut self, _: f32, _: f32, v: [f32; 2], _: u16) -> bool {
        self.out.push(("placed", v[0], v[1]));
        true
    }
    fn calm_m_s(&self) -> f32 {
        self.calm
    }
}

/// One case: what was launched, the puffs (source, radius px, soot kg, heat J) and the pixels dug.
struct Case {
    launches: Vec<(&'static str, f32, f32)>,
    puffs: Vec<(&'static str, f32, f32, f32)>,
    dug: Vec<(i32, i32)>,
    /// Each shot's crater radius, px: the carved cavity's in ground, the pushed disc's in grains and liquid, a blast's
    /// reach.
    radius: Vec<f32>,
}

fn events(c: &mut Case, ev: &[f32], from: &'static str) {
    for e in ev.as_chunks::<6>().0 {
        match e[0] {
            k if k == SPARK => c.launches.push(("spark", e[3], e[4])),
            k if k == FRAG => c.launches.push(("frag", e[3], e[4])),
            k if k == DUST => c.launches.push(("dust", e[3], e[4])),
            k if k == PUFF => c.puffs.push((from, e[3], e[4], e[5])),
            _ => {}
        }
    }
}

fn run(weapon: &str, target: &str, k: f32, settings: &Settings) -> Case {
    let mut g = Grid::new(k, settings);
    let material = g.fill(target);
    let mut play = Play::new(7).unwrap();
    play.at_scale(k).unwrap();
    let dt = 1.0 / settings.tick_hz as f32;
    let s = g.s;
    let mut c = Case { launches: vec![], puffs: vec![], dug: vec![], radius: vec![] };
    let aim = -DIVE_RAD;
    let back = |x: f32| (x - STANDOFF_PX * aim.cos(), TOP as f32 + STANDOFF_PX * DIVE_RAD.sin());
    match weapon {
        "charge" => {
            // A 32 g charge at x1 taken by the charge's law, k^3: the crater the same pixels at every scale.
            let w = 0.032 * k * k * k;
            for &x in &SHOTS {
                let (b, mut heave) = blast::detonate(&g, &play.charge, (x, TOP as f32 + 0.5), w, dt);
                c.puffs.push(("blast", b.puff[2] / s, b.puff[3], b.puff[4]));
                c.radius.push(b.reach_m / s);
                while !heave.step(&mut g) {}
            }
        }
        "laser" => {
            let row = play.laser.row.clone();
            let melt = g.table.id(&row.melt).map(|m| m.0);
            for &x in &SHOTS {
                let at = back(x);
                for t in 0..LASER_TICKS {
                    let shot = play.laser.fire(&mut g, at, aim, row.power_w, row.diameter_mm * 1e-3, melt, f64::from(t) * f64::from(dt), dt);
                    c.puffs.extend(shot.puffs.iter().map(|p| ("laser", p[2] / s, p[3], p[4])));
                }
                play.laser.release();
            }
        }
        _ => {
            let gun = play.guns.iter().position(|r| r.name == weapon).unwrap_or_else(|| panic!("no row {weapon}"));
            for &x in &SHOTS {
                let (mx, my) = back(x);
                play.fire(gun, mx, my, aim);
                let mut r = 0.0f32;
                for _ in 0..TICKS_MAX {
                    for f in play.fly(&mut g, dt) {
                        match f {
                            Flown::Round { strike, .. } => {
                                r = r.max(strike.carved.radius_px).max((2.0 * strike.pushed as f32 / std::f32::consts::PI).sqrt());
                                events(&mut c, &strike.events, "impact");
                            }
                            Flown::Muzzle { strike, .. } => events(&mut c, &strike.events, "muzzle"),
                            Flown::Blast { blast: b, .. } => {
                                r = r.max(b.reach_m / s);
                                c.puffs.push(("blast", b.puff[2] / s, b.puff[3], b.puff[4]));
                            }
                            Flown::Exhaust { puffs } => c.puffs.extend(puffs.iter().map(|p| ("exhaust", p[2] / s, p[3], p[4]))),
                        }
                    }
                    play.place(&mut g);
                    if play.flight.rounds.is_empty() && play.flight.nades.is_empty() && play.flight.heaves.is_empty() {
                        break;
                    }
                }
                c.radius.push(r);
            }
        }
    }
    c.launches.append(&mut g.out);
    for y in 0..TOP {
        for x in 0..W {
            if g.at(x, y).material != material || g.at(x, y).kind == Kind::Empty {
                c.dug.push((x, y));
            }
        }
    }
    c
}

fn pct(v: &mut [f32], p: f32) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * p).round() as usize]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).cloned().unwrap_or_else(|| "docs/plans/ejecta".into());
    let tag = args.get(2).cloned().unwrap_or_else(|| "before".into());
    let only: Option<&str> = args.get(3).map(String::as_str);
    let settings = Settings::builtin().unwrap();
    let g = settings.gravity_m_s2;
    let mut sum = String::from(
        "weapon,target,scale,channel,n,v_med_m_s,v_p95_m_s,v_max_m_s,froude_med,froude_p95,froude_max,apex_med_px,apex_p95_px,apex_max_px,elev_p10_deg,elev_med_deg,elev_p90_deg,crater_r_px,vgr_med,vgr_p95,range_r_med,range_r_p95,range_r_max,crater_px,crater_halfwidth_px,crater_depth_px\n",
    );
    let mut series = String::from("weapon,target,scale,channel,vx_m_s,vy_m_s\n");
    let mut puffs = String::from("weapon,target,scale,source,n,r_med_px,r_max_px,soot_kg,heat_j,soot_per_k3,heat_per_k3,heat_per_k4\n");
    for weapon in WEAPONS.iter().filter(|w| only.is_none_or(|o| o == **w)) {
        for target in TARGETS {
            for k in SCALES {
                let c = run(weapon, target, k, &settings);
                let s = 0.015 * k;
                let n = SHOTS.len() as f32;
                let (cx, cd) = crater(&c.dug);
                let cr = if c.radius.is_empty() { f32::NAN } else { c.radius.iter().sum::<f32>() / c.radius.len() as f32 };
                let mut channels: Vec<&str> = c.launches.iter().map(|l| l.0).collect();
                channels.sort();
                channels.dedup();
                for ch in channels {
                    let l: Vec<(f32, f32)> = c.launches.iter().filter(|l| l.0 == ch).map(|l| (l.1, l.2)).collect();
                    let mut v: Vec<f32> = l.iter().map(|&(x, y)| x.hypot(y)).collect();
                    let mut apex: Vec<f32> = l.iter().map(|&(_, y)| if y > 0.0 { y * y / (2.0 * g * s) } else { 0.0 }).collect();
                    let mut el: Vec<f32> = l.iter().map(|&(x, y)| y.atan2(x.abs()).to_degrees()).collect();
                    let r = k.sqrt();
                    let (m, p, x) = (pct(&mut v, 0.5), pct(&mut v, 0.95), pct(&mut v, 1.0));
                    // Against the crater (Housen and Holsapple 2011): speed over sqrt(g R), and the flat-ground range in R.
                    let gr = (g * cr * s).sqrt();
                    let mut range: Vec<f32> = l.iter().map(|&(x, y)| 2.0 * x.abs() * y.max(0.0) / g / (cr * s)).collect();
                    let _ = writeln!(
                        sum,
                        "{weapon},{target},{k},{ch},{},{m:.3},{p:.3},{x:.3},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1},{:.0},{:.0},{:.0},{cr:.1},{:.2},{:.2},{:.2},{:.2},{:.2},{:.0},{cx:.1},{cd:.1}",
                        l.len(),
                        m / r,
                        p / r,
                        x / r,
                        pct(&mut apex, 0.5),
                        pct(&mut apex, 0.95),
                        pct(&mut apex, 1.0),
                        pct(&mut el, 0.1),
                        pct(&mut el, 0.5),
                        pct(&mut el, 0.9),
                        m / gr,
                        p / gr,
                        pct(&mut range, 0.5),
                        pct(&mut range, 0.95),
                        pct(&mut range, 1.0),
                        c.dug.len() as f32 / n,
                    );
                    for &(vx, vy) in l.iter().step_by(l.len().div_ceil(SERIES_MAX).max(1)) {
                        let _ = writeln!(series, "{weapon},{target},{k},{ch},{vx:.4},{vy:.4}");
                    }
                }
                if c.launches.is_empty() {
                    let _ = writeln!(sum, "{weapon},{target},{k},none,0,,,,,,,,,,,,,{cr:.1},,,,,,{:.0},{cx:.1},{cd:.1}", c.dug.len() as f32 / n);
                }
                let mut srcs: Vec<&str> = c.puffs.iter().map(|p| p.0).collect();
                srcs.sort();
                srcs.dedup();
                for src in srcs {
                    let p: Vec<_> = c.puffs.iter().filter(|p| p.0 == src).collect();
                    let mut r: Vec<f32> = p.iter().map(|p| p.1).collect();
                    let soot: f32 = p.iter().map(|p| p.2).sum::<f32>() / n;
                    let heat: f32 = p.iter().map(|p| p.3).sum::<f32>() / n;
                    let k3 = k * k * k;
                    let _ = writeln!(
                        puffs,
                        "{weapon},{target},{k},{src},{},{:.2},{:.2},{soot:.3e},{heat:.3e},{:.3e},{:.3e},{:.3e}",
                        p.len(),
                        pct(&mut r, 0.5),
                        pct(&mut r, 1.0),
                        soot / k3,
                        heat / k3,
                        heat / (k3 * k)
                    );
                }
            }
        }
        eprintln!("ejecta: {weapon} done");
    }
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(format!("{dir}/{tag}-summary.csv"), &sum).unwrap();
    std::fs::write(format!("{dir}/{tag}-series.csv"), &series).unwrap();
    std::fs::write(format!("{dir}/{tag}-puffs.csv"), &puffs).unwrap();
    print!("{sum}");
    print!("{puffs}");
}

/// A case's craters: the mean half width and the deepest, px, over the shots; each shot's pixels by the nearest aim.
fn crater(dug: &[(i32, i32)]) -> (f32, f32) {
    let mut half = 0.0;
    let mut deep = 0.0f32;
    for (i, &x0) in SHOTS.iter().enumerate() {
        let lo = if i == 0 { 0.0 } else { 0.5 * (SHOTS[i - 1] + x0) };
        let hi = SHOTS.get(i + 1).map_or(W as f32, |&n| 0.5 * (x0 + n));
        let mine: Vec<_> = dug.iter().filter(|&&(x, _)| (x as f32) >= lo && (x as f32) < hi).collect();
        if mine.is_empty() {
            continue;
        }
        let (a, b) = mine.iter().fold((i32::MAX, i32::MIN), |(a, b), &&(x, _)| (a.min(x), b.max(x)));
        half += 0.5 * (b - a + 1) as f32;
        deep = deep.max(mine.iter().map(|&&(_, y)| (TOP - y) as f32).fold(0.0, f32::max));
    }
    (half / SHOTS.len() as f32, deep)
}
