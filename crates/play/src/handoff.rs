//! Momentum goes where the round lost it (ADR 0066): each step's loss to the pixels round the nose by a fixed kernel,
//! the entry splash after Housen and Holsapple, damage and breaking, and once a tick the resolve that hands it all to
//! the matter inside the solver's bound, counting in the ledger whatever it cannot.

use crate::ledger::{Ledger, add};
use crate::{Kind, Matter, cell, inside};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The kernel's weights: the nose's pixel, its four edge neighbours and its four corners (sum 1).
const KERNEL_CENTRE: f32 = 0.5;
const KERNEL_EDGE: f32 = 1.0 / 12.0;
const KERNEL_CORNER: f32 = 1.0 / 24.0;
/// The kernel grows to this half-width, 7 by 7, to share an impulse the solver cannot carry among more mass.
const KERNEL_GROW_MAX: i32 = 3;
/// Housen and Holsapple 2011 (Icarus 211:856-875), dry sand: `v(x) / U = C1 (x / a)^(-1/mu)`.
const HH_MU: f32 = 0.41;
const HH_C1: f32 = 0.55;
/// Most pixels lifted out of the grid to fly in jp-play in one tick (ADR 0066, starting value).
pub const LIFT_PER_TICK: u32 = 64;
/// The kinds of event a resolve reports, the first of its six numbers.
pub const CHIP: f32 = 1.0;
/// A solver cell's pixels from its lowest, leftmost.
pub const QUAD: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

/// One pixel's impulses this tick: from the kernel, and from splashes (outward ring and the forward balance), kept
/// apart so that the splash alone scales when the energy budget asks.
#[derive(Clone, Copy, Default, Debug)]
struct Acc {
    p: [f32; 2],
    splash: [f32; 2],
}

/// A pixel of matter lifted out of the grid by the hand-off: it flies in jp-play from (x, y), world pixels, at `v`.
#[derive(Clone, Copy, Debug)]
pub struct Lifted {
    pub x: f32,
    pub y: f32,
    pub v: [f32; 2],
    pub mass_kg: f32,
    pub material: u16,
}

#[derive(Default)]
pub struct Handoff {
    acc: BTreeMap<(i32, i32), Acc>,
    /// Damage per ground pixel, carried between ticks; at 1 its solver cell breaks.
    pub damage: HashMap<(i32, i32), f32>,
    /// Solver cells (lowest, leftmost pixel) broken this tick, by stress or work; broken at the resolve.
    breaks: BTreeSet<(i32, i32)>,
    /// This tick's rows, and every tick's since the start.
    pub ledger: Ledger,
    pub total: Ledger,
    /// Pixels lifted at the last resolve, for the flight to fly.
    pub lifted: Vec<Lifted>,
    /// Six numbers a chip placed at the last resolve: CHIP, x, y in world pixels, vx, vy in m/s, material.
    pub events: Vec<f32>,
    /// Chips the solver refused since the start.
    pub refused: u32,
}

/// The mass of a pixel of what (x, y) holds, kg; zero for empty.
pub fn pixel_mass(m: &impl Matter, x: i32, y: i32) -> f32 {
    let c = cell(m, x, y);
    if c.kind == Kind::Empty {
        return 0.0;
    }
    let s = m.pixel_m();
    m.props(c.material).map_or(0.0, |p| p.density_kg_m3 * s * s * s)
}

fn weight(i: i32, j: i32) -> f32 {
    match (i.abs(), j.abs()) {
        (0, 0) => KERNEL_CENTRE,
        (0, _) | (_, 0) => KERNEL_EDGE,
        _ => KERNEL_CORNER,
    }
}

impl Handoff {
    /// Hands momentum `p` (N s) lost at the nose in pixel (x, y) to the matter round it by the kernel, renormalised
    /// over the pixels that hold something; with nothing there it is unplaced.
    pub fn give(&mut self, m: &impl Matter, (x, y): (i32, i32), p: [f32; 2]) {
        self.spread(m, (x, y), p, false);
    }

    fn spread(&mut self, m: &impl Matter, (x, y): (i32, i32), p: [f32; 2], splash: bool) {
        let mut cells = [((0, 0), 0.0f32); 9];
        let mut sum = 0.0;
        let mut n = 0;
        for j in -1..=1 {
            for i in -1..=1 {
                if cell(m, x + i, y + j).kind != Kind::Empty {
                    let w = weight(i, j);
                    cells[n] = ((x + i, y + j), w);
                    sum += w;
                    n += 1;
                }
            }
        }
        if n == 0 {
            add(&mut self.ledger.unplaced, p);
            return;
        }
        for &(at, w) in &cells[..n] {
            let a = self.acc.entry(at).or_default();
            let row = if splash { &mut a.splash } else { &mut a.p };
            row[0] += p[0] * w / sum;
            row[1] += p[1] * w / sum;
        }
    }

    /// The entry splash into loose matter or liquid at pixel (x, y) with outward normal `n`, at speed `u` for a nose
    /// of radius `a`: the first ring of loose pixels to either side of the path is thrown out of the surface at 45
    /// degrees at Housen and Holsapple's `C1 U (x / a)^(-1/mu)`, `x` half a pixel, and the same momentum is added
    /// forward at the nose, so the splash's sum is zero.
    pub fn splash(&mut self, m: &impl Matter, (x, y): (i32, i32), n: [f32; 2], u: f32, a: f32) {
        let s = m.pixel_m();
        if a <= 0.0 || !u.is_finite() {
            return;
        }
        let v = HH_C1 * u * (0.5 * s / a).powf(-1.0 / HH_MU);
        let t = [-n[1], n[0]];
        let mut sum = [0.0f32; 2];
        for j in -1..=1 {
            for i in -1..=1 {
                let side = i as f32 * t[0] + j as f32 * t[1];
                let c = cell(m, x + i, y + j);
                if side.abs() < 0.5 || !matches!(c.kind, Kind::Grains | Kind::Liquid) {
                    continue;
                }
                let k = side.signum();
                let d = [k * t[0] + n[0], k * t[1] + n[1]];
                let len = d[0].hypot(d[1]);
                let pm = pixel_mass(m, x + i, y + j) * v / len;
                let q = [d[0] * pm, d[1] * pm];
                let a = self.acc.entry((x + i, y + j)).or_default();
                a.splash[0] += q[0];
                a.splash[1] += q[1];
                sum[0] += q[0];
                sum[1] += q[1];
            }
        }
        self.spread(m, (x, y), [-sum[0], -sum[1]], true);
    }

    /// Damage `d` to ground pixel (x, y) that can break (has debris): at 1 its solver cell breaks at the resolve.
    pub fn damage(&mut self, m: &impl Matter, (x, y): (i32, i32), d: f32) {
        let c = cell(m, x, y);
        if c.kind != Kind::Ground || d <= 0.0 || !inside(m, x, y) || m.props(c.material).and_then(|p| p.debris).is_none() {
            return;
        }
        let e = self.damage.entry((x, y)).or_insert(0.0);
        *e += d;
        if *e >= 1.0 {
            let q = m.cell_of(x, y);
            for (i, j) in QUAD {
                self.damage.remove(&(q.0 + i, q.1 + j));
            }
            self.breaks.insert(q);
        }
    }

    /// The tick's energy lost by projectiles in matter, J.
    pub fn lost(&mut self, de: f32) {
        self.ledger.lost_j += f64::from(de.max(0.0));
    }

    /// Hands this tick's impulses to the matter (ADR 0066): the splash scaled to the energy lost, ground that holds
    /// to the ledger, packed ground past its jam speed and broken cells to chips, everything inside `v_solver` by a
    /// growing kernel, then by lifting, then capped with the rest unplaced.
    pub fn resolve(&mut self, m: &mut impl Matter) {
        self.lifted.clear();
        self.events.clear();
        let s = m.pixel_m();
        let vmax = m.v_solver();
        let k = self.splash_scale(m);
        // Each pixel's momentum, its mass and whether it is a chip of a broken cell.
        let mut px: BTreeMap<(i32, i32), ([f32; 2], f32)> = BTreeMap::new();
        let acc = std::mem::take(&mut self.acc);
        for (&(x, y), a) in &acc {
            let p = [a.p[0] + k * a.splash[0], a.p[1] + k * a.splash[1]];
            let c = cell(m, x, y);
            let Some(props) = m.props(c.material) else {
                add(&mut self.ledger.unplaced, p);
                continue;
            };
            let mass = props.density_kg_m3 * s * s * s;
            match c.kind {
                Kind::Empty => add(&mut self.ledger.unplaced, p),
                Kind::Grains | Kind::Liquid => {
                    px.insert((x, y), (p, mass));
                }
                Kind::Ground => {
                    let q = m.cell_of(x, y);
                    let unjams = inside(m, x, y) && props.jam_speed_m_s > 0.0 && props.debris.is_some() && p[0].hypot(p[1]) > props.jam_speed_m_s * mass;
                    if unjams && !self.breaks.contains(&q) {
                        self.breaks.insert(q);
                        self.ledger.unjammed += 1;
                    }
                    if self.breaks.contains(&q) {
                        px.insert((x, y), (p, mass));
                    } else {
                        add(&mut self.ledger.to_ground, p);
                    }
                }
            }
        }
        // The broken cells' pixels that break: ground with debris; the rest of the cell (steel) stays.
        let mut chips: BTreeMap<(i32, i32), u16> = BTreeMap::new();
        let breaks = std::mem::take(&mut self.breaks);
        for &q in &breaks {
            for (i, j) in QUAD {
                let (x, y) = (q.0 + i, q.1 + j);
                let c = cell(m, x, y);
                if let (Kind::Ground, true, Some(p)) = (c.kind, inside(m, x, y), m.props(c.material))
                    && let Some(d) = p.debris
                {
                    chips.insert((x, y), d);
                    px.entry((x, y)).or_insert(([0.0; 2], p.density_kg_m3 * s * s * s));
                }
            }
        }
        // Any ground momentum left on a pixel that did not break after all (a cell of steel and sand) is the ground's.
        px.retain(|at, (p, _)| {
            let ground = cell(m, at.0, at.1).kind == Kind::Ground;
            if ground && !chips.contains_key(at) {
                add(&mut self.ledger.to_ground, *p);
                return false;
            }
            true
        });
        self.grow(m, &mut px, &chips, vmax);
        self.apply(m, px, chips, breaks, vmax);
        let l = self.ledger;
        self.total.add(&l);
    }

    /// The largest share of the splash, 0 to 1, whose kinetic energy with the kernel's stays within the energy lost.
    /// Ground's share counts as if it all broke into chips, so the budget holds whatever breaks.
    fn splash_scale(&self, m: &impl Matter) -> f32 {
        let s = m.pixel_m();
        let (mut qa, mut qb, mut qc) = (0.0f64, 0.0f64, 0.0f64);
        for (&(x, y), a) in &self.acc {
            let c = cell(m, x, y);
            if c.kind == Kind::Empty {
                continue;
            }
            let mass = m.props(c.material).map_or(0.0, |p| p.density_kg_m3 * s * s * s);
            if mass <= 0.0 {
                continue;
            }
            let m2 = 2.0 * f64::from(mass);
            let (p, q) = ([f64::from(a.p[0]), f64::from(a.p[1])], [f64::from(a.splash[0]), f64::from(a.splash[1])]);
            qa += (q[0] * q[0] + q[1] * q[1]) / m2;
            qb += 2.0 * (p[0] * q[0] + p[1] * q[1]) / m2;
            qc += (p[0] * p[0] + p[1] * p[1]) / m2;
        }
        let budget = self.ledger.lost_j - qc;
        if qa <= 0.0 || qa + qb <= budget {
            return 1.0;
        }
        if budget <= 0.0 {
            return 0.0;
        }
        // The positive root of qa k^2 + qb k = budget.
        let k = (-qb + (qb * qb + 4.0 * qa * budget).sqrt()) / (2.0 * qa);
        k.clamp(0.0, 1.0) as f32
    }

    /// Shares the momentum of any pixel faster than `vmax` among the loose pixels and chips round it at one speed,
    /// 5 by 5 then 7 by 7, fastest first.
    fn grow(&mut self, m: &impl Matter, px: &mut BTreeMap<(i32, i32), ([f32; 2], f32)>, chips: &BTreeMap<(i32, i32), u16>, vmax: f32) {
        let mut fast: Vec<((i32, i32), f32)> = px.iter().map(|(&at, &(p, mass))| (at, p[0].hypot(p[1]) / mass.max(1e-9))).filter(|&(_, v)| v > vmax).collect();
        fast.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (at, _) in fast {
            let (p, mass) = px[&at];
            if p[0].hypot(p[1]) <= vmax * mass {
                continue;
            }
            for r in 2..=KERNEL_GROW_MAX {
                let mut near = Vec::new();
                let mut total = 0.0;
                for j in -r..=r {
                    for i in -r..=r {
                        let q = (at.0 + i, at.1 + j);
                        let c = cell(m, q.0, q.1);
                        let loose = matches!(c.kind, Kind::Grains | Kind::Liquid) || chips.contains_key(&q);
                        if !loose {
                            continue;
                        }
                        let mq = px.get(&q).map_or_else(|| pixel_mass(m, q.0, q.1), |e| e.1);
                        if mq > 0.0 {
                            near.push((q, mq));
                            total += mq;
                        }
                    }
                }
                if total <= mass {
                    continue;
                }
                let dv = [p[0] / total, p[1] / total];
                if let Some(e) = px.get_mut(&at) {
                    e.0 = [dv[0] * mass, dv[1] * mass];
                }
                for &(q, mq) in &near {
                    if q == at {
                        continue;
                    }
                    let e = px.entry(q).or_insert(([0.0; 2], mq));
                    e.0[0] += dv[0] * mq;
                    e.0[1] += dv[1] * mq;
                }
                if dv[0].hypot(dv[1]) <= vmax {
                    break;
                }
                // Not enough: take the share back to the pixel and try the wider kernel.
                for &(q, mq) in &near {
                    if q == at {
                        continue;
                    }
                    if let Some(e) = px.get_mut(&q) {
                        e.0[0] -= dv[0] * mq;
                        e.0[1] -= dv[1] * mq;
                    }
                }
                if let Some(e) = px.get_mut(&at) {
                    e.0 = p;
                }
            }
        }
    }

    /// Breaks the cells, places the chips, sends the impulses; lifts what is still too fast, caps what cannot lift.
    fn apply(&mut self, m: &mut impl Matter, px: BTreeMap<(i32, i32), ([f32; 2], f32)>, chips: BTreeMap<(i32, i32), u16>, breaks: BTreeSet<(i32, i32)>, vmax: f32) {
        // Whether each broken cell is open afterwards: chips join only where the grid will not still see a solid
        // cell (ADR 0064's revision); in a cell left solid they go as dust.
        let mut open = BTreeSet::new();
        for &q in &breaks {
            let pixels: Vec<(i32, i32)> = QUAD.iter().map(|&(i, j)| (q.0 + i, q.1 + j)).filter(|at| chips.contains_key(at)).collect();
            if pixels.is_empty() {
                continue;
            }
            let left = QUAD.len() - pixels.len() - QUAD.iter().filter(|&&(i, j)| cell(m, q.0 + i, q.1 + j).kind == Kind::Empty).count();
            m.break_cell(q, &pixels);
            self.ledger.broken += 1;
            if left < 2 {
                open.insert(q);
            }
        }
        for (at, (p, mass)) in px {
            let speed = p[0].hypot(p[1]) / mass.max(1e-9);
            let chip = chips.get(&at).copied();
            let material = chip.unwrap_or_else(|| cell(m, at.0, at.1).material);
            if speed > vmax && self.ledger.lifted < LIFT_PER_TICK && (chip.is_some() || m.lift(at.0, at.1)) {
                if chip.is_some_and(|_| !open.contains(&m.cell_of(at.0, at.1))) {
                    add(&mut self.ledger.unplaced, p);
                    continue;
                }
                // In flight its momentum is the body's, and counted where the body hands it on; only its energy is
                // handed out as motion now.
                self.ledger.lifted += 1;
                self.ledger.moving_j += f64::from(p[0] * p[0] + p[1] * p[1]) / (2.0 * f64::from(mass.max(1e-9)));
                let v = [p[0] / mass, p[1] / mass];
                self.lifted.push(Lifted { x: at.0 as f32 + 0.5, y: at.1 as f32 + 0.5, v, mass_kg: mass, material });
                continue;
            }
            let mut q = p;
            if speed > vmax {
                if self.ledger.lifted >= LIFT_PER_TICK {
                    self.ledger.lift_refused += 1;
                }
                self.ledger.over_solver += 1;
                let k = vmax / speed;
                q = [p[0] * k, p[1] * k];
                add(&mut self.ledger.unplaced, [p[0] - q[0], p[1] - q[1]]);
            }
            match chip {
                Some(d) => {
                    let v = [q[0] / mass, q[1] / mass];
                    let (cx, cy) = (at.0 as f32 + 0.5, at.1 as f32 + 0.5);
                    if open.contains(&m.cell_of(at.0, at.1)) && m.place(cx, cy, v, d) {
                        self.sent(q, mass);
                        self.events.extend_from_slice(&[CHIP, cx, cy, v[0], v[1], f32::from(d)]);
                    } else {
                        self.refused += 1;
                        add(&mut self.ledger.unplaced, q);
                    }
                }
                None if m.room() && m.impulse(at.0, at.1, q) => self.sent(q, mass),
                None => add(&mut self.ledger.unplaced, q),
            }
        }
    }

    fn sent(&mut self, p: [f32; 2], mass: f32) {
        add(&mut self.ledger.applied, p);
        self.ledger.moving_j += f64::from(p[0] * p[0] + p[1] * p[1]) / (2.0 * f64::from(mass.max(1e-9)));
    }

    /// Starts a new tick's rows.
    pub fn begin(&mut self) {
        self.ledger = Ledger::default();
    }
}
