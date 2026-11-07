//! Commands: the only way anything enters the simulation. The harness builds scenes from the same commands the
//! viewer's tools send.

use crate::Sim;
use jp_base::{hash::StateHasher, rng::random_u64};
use jp_bodies::{Launch, Mask};
use jp_materials::{Family, MaterialId};
use jp_world::{FLAG_ANCHORED, Pixel, Spawn};

const PURPOSE_COLOUR: u32 = 1;

/// Pixels x0..x1, y0..y1 (end exclusive), y up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Fill a rectangle: fixed materials become anchored world pixels; loose matter becomes particles at rest.
    Fill { material: MaterialId, rect: PixelRect },
    /// A solid rectangle as one free body, launched with the given motion.
    Body { material: MaterialId, rect: PixelRect, launch: Launch },
    /// A steady force on whichever body covers (x_m, y_m), for a number of ticks: a finger pushing. The point moves
    /// with the body; the force keeps its direction in the world.
    Push { x_m: f32, y_m: f32, fx_n: f32, fy_n: f32, duration_ticks: u32 },
    /// The hand takes hold of whichever body covers (x_m, y_m), at that point.
    Grab { x_m: f32, y_m: f32 },
    /// The hand moves to (x_m, y_m); a held body is pulled after it.
    Hand { x_m: f32, y_m: f32 },
    /// The hand lets go.
    Release,
    /// Remove everything in a rectangle: world pixels, particles, and bodies centred in it. A tool, not physics.
    Erase { rect: PixelRect },
    /// A stream of loose matter leaving a spout downward. The pixel is the unit of matter, so the rate is in rows of
    /// pixels a second; the exit speed follows as rows_per_s times the pixel size.
    Pour { material: MaterialId, x: i32, y: i32, width: i32, rows_per_s: f32, duration_ticks: u32 },
    /// The loose matter moving in a rectangle takes this velocity: a throw. A tool, not physics; it changes no pixels.
    Throw { rect: PixelRect, vx_m_s: f32, vy_m_s: f32 },
    /// A drawn shape (ADR 0106): a solid as fixed ground over the mask, as `Fill`; a liquid or grain as the particles
    /// `shape::plan` makes, packed and warmed along its gradients, at rest; `hang`, laid as held ground that releases
    /// them when it falls (`Sim::hang`).
    Shape { material: MaterialId, mask: Box<crate::shape::Mask>, spec: crate::shape::Spec, hang: bool },
    /// The eraser over a rectangle, and then what lost its hold falls (pixel-game-4#224): held ground's grains placed at
    /// rest as particles. Bodies it cuts off are made by `Sim::detach`.
    Cut { rect: PixelRect },
}

/// A command and the tick it applies at: a replay is an initial state plus a list of these.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamped {
    pub tick: u64,
    pub command: Command,
}

#[derive(Clone, Debug)]
pub(crate) struct ActivePour {
    material: MaterialId,
    x: i32,
    y: i32,
    width: i32,
    rows_per_s: f32,
    ticks_left: u32,
    rows_owed: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct ActivePush {
    body: u32,
    local_m: [f32; 2],
    force_n: [f32; 2],
    ticks_left: u32,
}

/// The hand's hold: a point fixed in a body, and where the hand is.
#[derive(Clone, Debug)]
pub(crate) struct Hold {
    body: u32,
    local_m: [f32; 2],
    to_m: [f32; 2],
}

impl Hold {
    pub(crate) fn hash(&self, h: &mut StateHasher) {
        h.u32s(&[self.body]);
        h.f32s(&[self.local_m[0], self.local_m[1], self.to_m[0], self.to_m[1]]);
    }
}

impl ActivePush {
    pub(crate) fn hash(&self, h: &mut StateHasher) {
        h.u32s(&[self.body, self.ticks_left]);
        h.f32s(&[self.local_m[0], self.local_m[1], self.force_n[0], self.force_n[1]]);
    }
}

impl ActivePour {
    pub(crate) fn hash(&self, h: &mut StateHasher) {
        h.u16s(&[self.material.0]);
        h.u32s(&[self.x as u32, self.y as u32, self.width as u32, self.ticks_left]);
        h.f32s(&[self.rows_per_s, self.rows_owed]);
    }
}

/// A new body's pixel colours, by its id and the pixel.
fn body_seed(sim: &Sim) -> impl Fn(i32, i32) -> u8 {
    let (tick, seed) = (sim.tick, sim.seed);
    let id = u64::from(sim.bodies.next_id()) << 40;
    move |x, y| random_u64(seed, tick, id | ((x as u32 as u64) << 20) | y as u32 as u64, PURPOSE_COLOUR) as u8
}

impl Sim {
    /// A drawn shape of a solid as one free body at rest: `w` by `h` world pixels from (x0, y0), y up, rows from the
    /// bottom, matter where `inside` is set. Its id, or none for a material that is not solid or an empty shape.
    pub fn add_shape(&mut self, material: MaterialId, x0: i32, y0: i32, w: i32, h: i32, inside: &[bool]) -> Option<u32> {
        if self.table.family(material) != Some(Family::Solid) || w <= 0 || h <= 0 || inside.len() < (w * h) as usize {
            return None;
        }
        let mut mask = Mask::filled(w, h, material, body_seed(self));
        for (m, &on) in mask.material.iter_mut().zip(inside) {
            if !on {
                *m = 0;
            }
        }
        let s = self.settings.pixel_size_m;
        self.bodies.add(&self.table, &self.settings, mask, x0 as f32 * s, y0 as f32 * s, Launch::default())
    }
}

impl Sim {
    /// A driven body (pixel-game-4#252): as `add_shape` (`rect` is x0, y0, w, h), but kinematic, its frame's origin moving on a sine of
    /// `stroke_px` (x, y) and `period_s`, centred where `add_shape` would put it. The wave maker's paddle.
    pub fn add_paddle(&mut self, material: MaterialId, rect: [i32; 4], stroke_px: [f32; 2], period_s: f32) -> Option<u32> {
        let [x0, y0, w, h] = rect;
        if self.table.family(material) != Some(Family::Solid) || w <= 0 || h <= 0 || period_s.is_nan() || period_s <= 0.0 {
            return None;
        }
        let mask = Mask::filled(w, h, material, body_seed(self));
        let s = self.settings.pixel_size_m;
        let path = jp_bodies::Path::new([x0 as f32 * s, y0 as f32 * s], [stroke_px[0] * s, stroke_px[1] * s], period_s);
        self.bodies.add_driven(&self.table, &self.settings, mask, path)
    }
}

fn spawn(sim: &mut Sim, material: MaterialId, x_m: f32, y_m: f32, vy_m_s: f32) {
    let s = sim.settings.pixel_size_m;
    let Some(m) = sim.table.get(material) else { return };
    let id = sim.world.particles.next_id;
    let seed = random_u64(sim.seed, sim.tick, u64::from(id), PURPOSE_COLOUR) as u8;
    sim.world.particles.push(Spawn {
        x_m,
        y_m,
        vx_m_s: 0.0,
        vy_m_s,
        mass_kg: m.pixel_mass_kg(s),
        material,
        seed,
        enthalpy_j_kg: m.spawn_enthalpy_j_kg(),
        moisture: 0.0,
    });
}

/// Applies a command; returns the pixels it changed, which wake settled matter beside them (ADR 0019).
pub(crate) fn apply(sim: &mut Sim, c: &Command) -> Option<PixelRect> {
    let s = sim.settings.pixel_size_m;
    match *c {
        Command::Fill { material, rect } => {
            let family = sim.table.family(material)?;
            for y in rect.y0..rect.y1 {
                for x in rect.x0..rect.x1 {
                    if family == Family::Solid {
                        let seed = random_u64(sim.seed, sim.tick, ((x as u32 as u64) << 32) | y as u32 as u64, 2) as u8;
                        let p = Pixel { material, seed, flags: FLAG_ANCHORED, ..Default::default() };
                        sim.world.set_pixel(x, y, p);
                    } else {
                        spawn(sim, material, (x as f32 + 0.5) * s, (y as f32 + 0.5) * s, 0.0);
                    }
                }
            }
            return Some(rect);
        }
        Command::Body { material, rect, launch } => {
            if sim.table.family(material) != Some(Family::Solid) {
                return None;
            }
            let mask = Mask::filled(rect.x1 - rect.x0, rect.y1 - rect.y0, material, body_seed(sim));
            sim.bodies.add(&sim.table, &sim.settings, mask, rect.x0 as f32 * s, rect.y0 as f32 * s, launch);
        }
        Command::Push { x_m, y_m, fx_n, fy_n, duration_ticks } => {
            if let Some((body, local_m)) = sim.bodies.body_at(x_m, y_m, s) {
                sim.pushes.push(ActivePush { body, local_m, force_n: [fx_n, fy_n], ticks_left: duration_ticks });
            }
        }
        Command::Grab { x_m, y_m } => {
            sim.hold = sim.bodies.body_at(x_m, y_m, s).map(|(body, local_m)| Hold { body, local_m, to_m: [x_m, y_m] });
        }
        Command::Hand { x_m, y_m } => {
            if let Some(h) = &mut sim.hold {
                h.to_m = [x_m, y_m];
            }
        }
        Command::Release => sim.hold = None,
        Command::Shape { material, ref mask, spec, hang: true } => {
            sim.hang(material, mask, &spec)?;
            return Some(PixelRect { x0: mask.x0, y0: mask.y0, x1: mask.x0 + mask.w, y1: mask.y0 + mask.h });
        }
        Command::Cut { rect } => {
            apply(sim, &Command::Erase { rect });
            let d = sim.detach(&[rect]);
            for l in d.loose {
                let Some(row) = sim.table.get(l.material).cloned() else { continue };
                spawn(sim, l.material, l.x_m, l.y_m, 0.0);
                let pa = &mut sim.world.particles;
                let k = pa.len() - 1;
                pa.dilation[k] = l.dilation;
                if let Some(t) = l.temp_c {
                    pa.enthalpy_j_kg[k] = crate::shape::enthalpy_at(&row, t);
                }
            }
            return Some(rect);
        }
        Command::Shape { material, ref mask, spec, hang: false } => {
            let row = sim.table.get(material)?.clone();
            let mask = &crate::shape::open(&sim.world, mask);
            if row.family == Family::Solid {
                for (x, y) in mask.pixels() {
                    let seed = random_u64(sim.seed, sim.tick, ((x as u32 as u64) << 32) | y as u32 as u64, 2) as u8;
                    sim.world.set_pixel(x, y, Pixel { material, seed, flags: FLAG_ANCHORED, ..Default::default() });
                }
            } else {
                let range = (sim.settings.heat.tool_min_c, sim.settings.heat.tool_max_c);
                for g in crate::shape::plan(&row, mask, &spec, s, range).grains {
                    spawn(sim, material, g.x_m, g.y_m, 0.0);
                    let pa = &mut sim.world.particles;
                    let k = pa.len() - 1;
                    pa.dilation[k] = g.dilation;
                    if let Some(t) = g.temp_c {
                        pa.enthalpy_j_kg[k] = crate::shape::enthalpy_at(&row, t);
                    }
                }
            }
            return Some(PixelRect { x0: mask.x0, y0: mask.y0, x1: mask.x0 + mask.w, y1: mask.y0 + mask.h });
        }
        Command::Erase { rect } => {
            sim.hung.clear(rect.x0, rect.y0, rect.x1, rect.y1);
            for y in rect.y0..rect.y1 {
                for x in rect.x0..rect.x1 {
                    sim.world.set_pixel(x, y, Pixel::default());
                }
            }
            let (x0, y0, x1, y1) = (rect.x0 as f32 * s, rect.y0 as f32 * s, rect.x1 as f32 * s, rect.y1 as f32 * s);
            sim.world.particles.retain(|p, k| !(p.x_m[k] >= x0 && p.x_m[k] < x1 && p.y_m[k] >= y0 && p.y_m[k] < y1));
            sim.bodies.remove_in(x0, y0, x1, y1);
            return Some(rect);
        }
        Command::Pour { material, x, y, width, rows_per_s, duration_ticks } => {
            // The same tap poured last tick under a row a tick: its part of a row carries on (pixel-game-4#293), as
            // the GPU's `pour_rows` carries its tap's. A pour of 0 ticks runs one, as it always has.
            let tail = sim
                .pours
                .iter()
                .position(|p| p.ticks_left == 0 && p.material == material && p.width == width && p.rows_per_s.to_bits() == rows_per_s.to_bits());
            let rows_owed = tail.map_or(0.0, |i| sim.pours.remove(i).rows_owed);
            sim.pours.push(ActivePour { material, x, y, width, rows_per_s, ticks_left: duration_ticks.max(1), rows_owed });
        }
        Command::Throw { rect, vx_m_s, vy_m_s } => {
            let (x0, y0, x1, y1) = (rect.x0 as f32 * s, rect.y0 as f32 * s, rect.x1 as f32 * s, rect.y1 as f32 * s);
            let p = &mut sim.world.particles;
            for k in 0..p.len() {
                if p.x_m[k] >= x0 && p.x_m[k] < x1 && p.y_m[k] >= y0 && p.y_m[k] < y1 {
                    (p.vx_m_s[k], p.vy_m_s[k]) = (vx_m_s, vy_m_s);
                    (p.cux[k], p.cuy[k], p.cvx[k], p.cvy[k]) = (0.0, 0.0, 0.0, 0.0);
                    p.still_ticks[k] = 0;
                }
            }
        }
    }
    None
}

/// Each pour emits whole rows; a row owed for part of a tick has already travelled that far, so it starts lower.
/// A pour under a row a tick that ends owing part of a row stays one more tick at 0 ticks left, emitting nothing, for
/// a fresh pour from the same tap to take its part up (the viewer's hose is a one-tick pour a tick, so at a coarse
/// pixel it would owe 0 every tick and pour nothing, pixel-game-4#293). Parts of rows are not matter: mass is the
/// particles spawned, whole.
pub(crate) fn run_pours(sim: &mut Sim, dt: f32) {
    let s = sim.settings.pixel_size_m;
    let mut pours = std::mem::take(&mut sim.pours);
    pours.retain(|p| p.ticks_left > 0);
    for p in &mut pours {
        p.rows_owed += p.rows_per_s * dt;
        let speed = p.rows_per_s * s;
        while p.rows_owed >= 1.0 {
            p.rows_owed -= 1.0;
            let y_m = (p.y as f32 + 0.5) * s - p.rows_owed * s;
            for x in p.x..p.x + p.width {
                spawn(sim, p.material, (x as f32 + 0.5) * s, y_m, -speed);
            }
        }
        p.ticks_left = p.ticks_left.saturating_sub(1);
    }
    pours.retain(|p| p.ticks_left > 0 || (p.rows_owed > 0.0 && p.rows_per_s * dt < 1.0));
    sim.pours = pours;
}

/// Each push's force, and the hand's, for the coming rigid step.
pub(crate) fn run_pushes(sim: &mut Sim) {
    for p in &mut sim.pushes {
        sim.bodies.add_force(p.body, p.local_m, p.force_n);
        p.ticks_left = p.ticks_left.saturating_sub(1);
    }
    sim.pushes.retain(|p| p.ticks_left > 0);
    let Some(h) = sim.hold.clone() else { return };
    let (Some((b, _)), Some((at, v))) = (sim.bodies.get(h.body), sim.bodies.point_motion(h.body, h.local_m)) else {
        sim.hold = None;
        return;
    };
    // A damped spring to the hand on the body's own mass, plus its weight, capped at the hand's strength.
    let (m, hand) = (b.mass.mass_kg as f32, &sim.settings.hand);
    let w = std::f32::consts::TAU * hand.grip_hz;
    let pull = |d: f32, v: f32| m * (w * w * d - 2.0 * hand.grip_damping_ratio * w * v);
    let mut f = [pull(h.to_m[0] - at[0], v[0]), pull(h.to_m[1] - at[1], v[1]) + m * sim.settings.gravity_m_s2];
    let size = f[0].hypot(f[1]);
    if size > hand.max_force_n {
        f = [f[0] * hand.max_force_n / size, f[1] * hand.max_force_n / size];
    }
    sim.bodies.add_force(h.body, h.local_m, f);
}

/// The commands still running, for a save file (ADR 0031).
pub(crate) fn write_running(sim: &Sim, w: &mut jp_base::bytes::Writer) {
    w.u32(sim.pours.len() as u32);
    for p in &sim.pours {
        w.u16(p.material.0);
        [p.x, p.y, p.width].iter().for_each(|&v| w.i32(v));
        w.f32(p.rows_per_s);
        w.u32(p.ticks_left);
        w.f32(p.rows_owed);
    }
    w.u32(sim.pushes.len() as u32);
    for p in &sim.pushes {
        w.u32(p.body);
        [p.local_m[0], p.local_m[1], p.force_n[0], p.force_n[1]].iter().for_each(|&v| w.f32(v));
        w.u32(p.ticks_left);
    }
    w.u8(u8::from(sim.hold.is_some()));
    if let Some(h) = &sim.hold {
        w.u32(h.body);
        [h.local_m[0], h.local_m[1], h.to_m[0], h.to_m[1]].iter().for_each(|&v| w.f32(v));
    }
}

pub(crate) fn read_running(sim: &mut Sim, r: &mut jp_base::bytes::Reader) -> Result<(), String> {
    sim.pours.clear();
    for _ in 0..r.u32()? {
        let p = ActivePour {
            material: MaterialId(r.u16()?),
            x: r.i32()?,
            y: r.i32()?,
            width: r.i32()?,
            rows_per_s: r.f32()?,
            ticks_left: r.u32()?,
            rows_owed: r.f32()?,
        };
        sim.pours.push(p);
    }
    sim.pushes.clear();
    for _ in 0..r.u32()? {
        let p = ActivePush { body: r.u32()?, local_m: [r.f32()?, r.f32()?], force_n: [r.f32()?, r.f32()?], ticks_left: r.u32()? };
        sim.pushes.push(p);
    }
    sim.hold = if r.u8()? != 0 { Some(Hold { body: r.u32()?, local_m: [r.f32()?, r.f32()?], to_m: [r.f32()?, r.f32()?] }) } else { None };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_materials::{Settings, Table};

    const DT: f32 = 1.0 / 60.0;

    fn sim() -> (Sim, MaterialId) {
        let sim = Sim::new(Table::builtin().unwrap(), Settings::builtin().unwrap(), 7);
        let water = sim.table.id("water").unwrap();
        (sim, water)
    }

    /// `ticks` ticks of the viewer's hose: a fresh one-tick pour each tick, as `jp_pour` queues it, then `rest` ticks
    /// with none. The particles spawned.
    fn hose(rows_per_s: f32, width: i32, ticks: u32, rest: u32) -> (Sim, usize) {
        let (mut sim, water) = sim();
        for _ in 0..ticks {
            apply(&mut sim, &Command::Pour { material: water, x: 10, y: 50, width, rows_per_s, duration_ticks: 1 });
            run_pours(&mut sim, DT);
        }
        for _ in 0..rest {
            run_pours(&mut sim, DT);
        }
        let n = sim.world.particles.len();
        (sim, n)
    }

    // pixel-game-4#293: at x2.5 the viewer's hose is 60 / sqrt(2.5) = 37.95 rows a second, 0.63 rows a tick. Fresh each
    // tick it owed 0.63, poured nothing and ended. Carried, ten seconds pour the rows the rate owes, whole rows only.
    #[test]
    fn a_one_tick_hose_under_a_row_a_tick_pours_its_rate() {
        let rate = 60.0 / 2.5f32.sqrt();
        let (sim, n) = hose(rate, 4, 600, 0);
        let rows = (rate * DT * 600.0).floor() as usize;
        assert!(n % 4 == 0 && (rows - 1..=rows).contains(&(n / 4)), "{n} particles, {rows} rows owed");
        // The same as one pour held for the 600 ticks.
        let (mut held, water) = self::sim();
        apply(&mut held, &Command::Pour { material: water, x: 10, y: 50, width: 4, rows_per_s: rate, duration_ticks: 600 });
        for _ in 0..600 {
            run_pours(&mut held, DT);
        }
        assert_eq!(held.world.particles.len(), n);
        // Mass is the particles, whole: the carried part of a row is not matter.
        let m = sim.table.get(water).unwrap().pixel_mass_kg(sim.settings.pixel_size_m);
        let total: f64 = (0..n).map(|k| f64::from(sim.world.particles.mass_kg[k])).sum();
        assert_eq!(total, n as f64 * f64::from(m));
    }

    // A tap let go keeps its part of a row one tick and pours nothing more; a pour of another width does not take it.
    #[test]
    fn a_stopped_tap_pours_nothing_and_its_carry_is_its_own() {
        let (sim, n) = hose(30.0, 4, 61, 0);
        assert_eq!(sim.pours.len(), 1, "the part of a row kept one tick");
        let (sim, after) = hose(30.0, 4, 61, 5);
        assert!(sim.pours.is_empty() && after == n);
        let (mut sim, water) = self::sim();
        apply(&mut sim, &Command::Pour { material: water, x: 10, y: 50, width: 4, rows_per_s: 30.0, duration_ticks: 1 });
        run_pours(&mut sim, DT);
        apply(&mut sim, &Command::Pour { material: water, x: 10, y: 50, width: 6, rows_per_s: 30.0, duration_ticks: 1 });
        run_pours(&mut sim, DT);
        assert_eq!(sim.world.particles.len(), 0, "half a row each, not carried between taps");
    }
}
