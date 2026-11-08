//! The trajectory preview (pixel-game-4#266): the next shot flown ahead by the same code as the shot itself, against a
//! read-only view of the world, so the arc drawn is the arc flown. A gun row's shot is fired into a scratch flight with
//! a copy of the draws and stepped by `Flight::step`; a matter row's clump by the solver's law for matter in the air.

use crate::flight::Flight;
use crate::impact::Impacts;
use crate::mounts::powered;
use crate::{Cell, Charge, Kind, Matter, Play, Props};

/// Ticks the preview flies at most: the round's life of 2 s and then some, at 60 ticks a second.
pub const PREVIEW_TICKS_MAX: usize = 600;
/// The matter's arc runs this many substeps a tick at most (the solver's own cap is higher; the arc's error is under
/// a pixel by then).
const ARC_SUBSTEPS_MAX: u32 = 16;
/// The segment's march between ticks, steps a pixel.
const MARCH_PER_PX: f32 = 2.0;
/// Steps one segment marches at most.
const MARCH_MAX: usize = 4000;
/// Points round a clump's rim the arc tests for contact each substep.
const RIM_POINTS: usize = 16;

/// An arc: the points a tick apart from the muzzle, world pixels; where it ends and why, and its time, s.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arc {
    pub points: Vec<[f32; 2]>,
    pub end: [f32; 2],
    /// It met something: matter, ground or a body. False: it left the world, burst or ran out of time.
    pub hit: bool,
    pub t_s: f32,
}

/// The world as the preview sees it: every read passes through, every write is refused and marks a contact.
pub struct Ghost<'a, M: Matter> {
    pub m: &'a M,
    pub touched: bool,
}

impl<M: Matter> Matter for Ghost<'_, M> {
    fn table(&self) -> &jp_materials::Table {
        self.m.table()
    }
    fn body_insert(&mut self, mask: jp_bodies::Mask, _: jp_bodies::Pose) -> Result<u32, jp_bodies::Mask> {
        self.touched = true;
        Err(mask)
    }
    fn body_state(&self, id: u32) -> Option<(jp_bodies::MassProps, jp_bodies::Pose)> {
        self.m.body_state(id)
    }
    fn body_mask(&self, id: u32) -> Option<&jp_bodies::Mask> {
        self.m.body_mask(id)
    }
    fn body_take(&mut self, _: u32) -> Option<(jp_bodies::Mask, jp_bodies::Pose)> {
        self.touched = true;
        None
    }
    fn body_hit(&self, x: f32, y: f32) -> Option<jp_bodies::Hit> {
        self.m.body_hit(x, y)
    }
    fn body_impulse(&mut self, _: u32, _: (f32, f32), _: [f32; 2]) -> bool {
        self.touched = true;
        false
    }
    fn body_damage(&mut self, _: u32, _: &[[f32; 2]]) -> Option<jp_bodies::Damage> {
        self.touched = true;
        None
    }
    fn body_lodge(&mut self, _: u32, _: (f32, f32), _: u64) -> Option<u32> {
        self.touched = true;
        None
    }
    fn body_share(&self, id: u32) -> f32 {
        self.m.body_share(id)
    }
    fn body_driven(&self, id: u32) -> bool {
        self.m.body_driven(id)
    }
    fn size(&self) -> (i32, i32) {
        self.m.size()
    }
    fn pixel_m(&self) -> f32 {
        self.m.pixel_m()
    }
    fn world_scale(&self) -> f32 {
        self.m.world_scale()
    }
    fn gravity_m_s2(&self) -> f32 {
        self.m.gravity_m_s2()
    }
    fn air_kg_m3(&self) -> f32 {
        self.m.air_kg_m3()
    }
    fn at(&self, x: i32, y: i32) -> Cell {
        self.m.at(x, y)
    }
    fn props(&self, material: u16) -> Option<Props> {
        self.m.props(material)
    }
    fn cell_of(&self, x: i32, y: i32) -> (i32, i32) {
        self.m.cell_of(x, y)
    }
    fn room(&self) -> bool {
        false
    }
    fn kick(&mut self, _: i32, _: i32, _: [f32; 2]) -> bool {
        self.touched = true;
        false
    }
    fn kick_scorched(&mut self, _: i32, _: i32, _: [f32; 2], _: u8) -> bool {
        self.touched = true;
        false
    }
    fn push(&mut self, _: i32, _: i32, _: [f32; 2], _: u8) -> bool {
        self.touched = true;
        false
    }
    fn scorch(&mut self, _: i32, _: i32, _: u8) -> bool {
        false
    }
    fn vacate(&mut self, _: i32, _: i32) {
        self.touched = true;
    }
    fn break_cell(&mut self, _: (i32, i32), _: &[(i32, i32)]) {
        self.touched = true;
    }
    fn place(&mut self, _: f32, _: f32, _: [f32; 2], _: u16) -> bool {
        self.touched = true;
        false
    }
    fn calm_m_s(&self) -> f32 {
        self.m.calm_m_s()
    }
}

/// The first point on `from`..`to` (world pixels) in a cell that is not empty, marched at half pixels; or `None`.
pub fn first_matter(m: &impl Matter, from: [f32; 2], to: [f32; 2]) -> Option<[f32; 2]> {
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    let n = ((len * MARCH_PER_PX).ceil() as usize).clamp(1, MARCH_MAX);
    (0..=n).map(|k| k as f32 / n as f32).map(|f| [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f]).find(|p| {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        let (w, h) = m.size();
        x >= 0 && y >= 0 && x < w && y < h && m.at(x, y).kind != Kind::Empty
    })
}

fn lerp(a: [f32; 2], b: [f32; 2], f: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
}

/// The overhead band for the matter's arc (ADR 0078): above row `top_px` no grid, Newton drag `kd_per_m` |v| a second
/// (the solver's `kd / (1 + d)`), and at `ceil_px` the matter stops.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub top_px: f32,
    pub ceil_px: f32,
    pub kd_per_m: f32,
}

/// A clump of matter's arc from `from` (world pixels) at `v` m/s, as the solver flies it through the air: per
/// substep (`substeps` a tick of `dt`) gravity then the step, no drag in the grid, the band's above it. It ends where
/// the clump, a disc of `lead_px` about its centre, first meets a cell that is not empty (its rim marched along each
/// step at half pixels, so a fast clump cannot pass through a wall), or where it leaves the world.
pub fn matter_arc(m: &impl Matter, from: [f32; 2], v: [f32; 2], dt: f32, substeps: u32, lead_px: f32, band: Option<Band>) -> Arc {
    let (s, g) = (m.pixel_m(), m.gravity_m_s2());
    let (w, h) = m.size();
    let n = substeps.clamp(1, ARC_SUBSTEPS_MAX);
    let ds = dt / n as f32;
    let (mut x, mut v) = (from, v);
    let mut arc = Arc { points: vec![from], end: from, ..Arc::default() };
    let touches = |c: [f32; 2]| {
        (0..RIM_POINTS).any(|k| {
            let a = k as f32 * std::f32::consts::TAU / RIM_POINTS as f32;
            let p = [c[0] + lead_px * a.cos(), c[1] + lead_px * a.sin()];
            first_matter(m, p, p).is_some()
        })
    };
    for tick in 1..=PREVIEW_TICKS_MAX {
        for sub in 0..n {
            v[1] -= g * ds;
            if let Some(b) = band.filter(|b| x[1] >= b.top_px) {
                if x[1] >= b.ceil_px {
                    arc.end = x;
                    arc.t_s = tick as f32 * dt;
                    return arc;
                }
                let k = 1.0 + b.kd_per_m * v[0].hypot(v[1]) * ds;
                v = [v[0] / k, v[1] / k];
            }
            let next = [x[0] + v[0] * ds / s, x[1] + v[1] * ds / s];
            // The rim along the step at half pixels: where it first touches is where the clump lands.
            let len = (next[0] - x[0]).hypot(next[1] - x[1]);
            let steps = ((len * MARCH_PER_PX).ceil() as usize).clamp(1, MARCH_MAX);
            if let Some(j) = (1..=steps).find(|&j| touches(lerp(x, next, j as f32 / steps as f32))) {
                arc.end = lerp(x, next, j as f32 / steps as f32);
                arc.points.push(arc.end);
                arc.hit = true;
                arc.t_s = (tick - 1) as f32 * dt + (sub as f32 + j as f32 / steps as f32) * ds;
                return arc;
            }
            x = next;
            let above = band.map_or(h as f32, |b| b.ceil_px);
            if x[0] < 0.0 || x[1] < 0.0 || x[0] >= w as f32 || x[1] >= above {
                arc.points.push(x);
                arc.end = x;
                arc.t_s = tick as f32 * dt;
                return arc;
            }
        }
        arc.points.push(x);
        arc.end = x;
        arc.t_s = tick as f32 * dt;
    }
    arc
}

/// The shot followed: the first grenade if `nade`, else the first round; where it is (world pixels) and its velocity,
/// m/s. A grenade's fragments are rounds, so a burst ends it rather than following a fragment.
pub fn lead_shot(f: &Flight, nade: bool) -> Option<([f32; 2], [f32; 2])> {
    if nade { f.nades.first().map(|n| ([n.x, n.y], n.v)) } else { f.rounds.first().map(|r| ([r.x, r.y], r.v)) }
}

/// The first point from `from` to `to` (world pixels) holding matter, or a body not of `host`'s (whose bodies the
/// shot passes), marched at `MARCH_PER_PX` a pixel.
pub fn first_stop(m: &impl Matter, from: [f32; 2], to: [f32; 2], host: Option<u32>) -> Option<[f32; 2]> {
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    let n = ((len * MARCH_PER_PX).ceil() as usize).clamp(1, MARCH_MAX);
    let (w, h) = m.size();
    (0..=n).map(|k| lerp(from, to, k as f32 / n as f32)).find(|p| {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        let matter = x >= 0 && y >= 0 && x < w && y < h && m.at(x, y).kind != Kind::Empty;
        matter || m.body_hit(p[0], p[1]).is_some_and(|b| host.is_none() || b.host != host)
    })
}

/// `to` held to the world's box along the line from `from` (inside it): where a shot leaving the world leaves it.
fn clip(m: &impl Matter, from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    let (w, h) = m.size();
    let mut f = 1.0f32;
    for (a, b, hi) in [(from[0], to[0], w as f32), (from[1], to[1], h as f32)] {
        if b < 0.0 && a > b {
            f = f.min(a / (a - b));
        }
        if b > hi && b > a {
            f = f.min((hi - a) / (b - a));
        }
    }
    lerp(from, to, f.clamp(0.0, 1.0))
}

/// Where a shot of `host`'s that went from `from` at `v` (before the tick's gravity) to `to` (`None`: gone) in one
/// tick of `dt` ended, and whether it met something: matter or another's body on the line it flew; or, if it
/// `stopped` (met something, burst, retired), on the line it would have flown, else where it stopped, met if it is
/// still there (a contact the world was asked to take); gone without meeting anything (a burst in the air, out of
/// the world), the end of that line held to the world, not met. `None` while it flies on.
pub fn landing(m: &impl Matter, from: [f32; 2], v: [f32; 2], to: Option<[f32; 2]>, stopped: bool, host: Option<u32>, dt: f32) -> Option<([f32; 2], bool)> {
    if let Some(p) = first_stop(m, from, to.unwrap_or(from), host) {
        return Some((p, true));
    }
    if !stopped {
        return None;
    }
    let s = m.pixel_m();
    let free = [from[0] + v[0] * dt / s, from[1] + (v[1] - m.gravity_m_s2() * dt) * dt / s];
    Some(match (first_stop(m, from, free, host), to) {
        (Some(p), _) | (None, Some(p)) => (p, true),
        (None, None) => (clip(m, from, free), false),
    })
}

impl Play {
    /// The next shot of gun row `row` at `power` from (x, y) world pixels aimed `aim_rad` from +x, fired by host
    /// `host` (whose bodies its rounds pass, as `host_fire`'s), flown ahead tick by tick at `dt` against `m` without
    /// touching it: its first pellet's arc. The draws are a copy of the game's, so the arc is the shot's own spread and
    /// jitter if it is fired before anything else draws. The game is left as it was.
    #[allow(clippy::too_many_arguments)]
    pub fn preview(&self, m: &impl Matter, row: usize, (x, y): (f32, f32), aim_rad: f32, power: f32, host: Option<u32>, dt: f32) -> Arc {
        let mut arc = Arc { points: vec![[x, y]], end: [x, y], ..Arc::default() };
        let Some(g) = self.guns.get(row).map(|g| powered(g, power)) else { return arc };
        let mut draws = self.draws.clone();
        let mut flight = Flight::default();
        flight.fire(row, &g, (x, y), aim_rad, &mut draws);
        flight.rounds.truncate(1);
        flight.nades.truncate(1);
        flight.quiet();
        for r in &mut flight.rounds {
            r.host = host;
        }
        let mut im = Impacts::default();
        let mut ghost = Ghost { m, touched: false };
        let charge = Charge { row: &self.charge, g: self.charge_g };
        let nade = !flight.nades.is_empty();
        for tick in 1..=PREVIEW_TICKS_MAX {
            let Some((from, v)) = lead_shot(&flight, nade) else { break };
            flight.step(&mut ghost, &mut im, &mut draws, &self.guns, charge, dt);
            flight.quiet();
            arc.t_s = tick as f32 * dt;
            let to = lead_shot(&flight, nade).map(|(x, _)| x);
            let contacted = flight.nades.first().and_then(|n| n.object.as_ref()).is_some_and(|p| p.contacted);
            if let Some((p, hit)) = landing(m, from, v, to, ghost.touched || contacted || to.is_none(), host, dt) {
                (arc.end, arc.hit) = (p, hit);
                if p != from {
                    arc.points.push(p);
                }
                return arc;
            }
            let Some(to) = to else { break };
            arc.points.push(to);
            arc.end = to;
        }
        arc
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
