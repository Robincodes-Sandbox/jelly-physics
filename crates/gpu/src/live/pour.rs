//! Matter in and out of the live view: the pour's offers, spawned by the CPU's rule and claimed by pour.wgsl, and
//! the kernels that take out what left the world after each tick.

use super::{Input, Live, Rows};
use crate::kernels::{Cfg, Op, groups};
use crate::{GpuMatter, PART_BYTES, Part};

/// The default pour is this fraction of the box wide.
const NOZZLE_WIDTH: f32 = 0.008;
/// The viewer's tap (viewer.js ROWS_PER_S): one row a tick at 60 ticks a second, 0.9 m/s at 1.5 cm. At a finer pixel
/// the rows come faster, so the stream keeps its speed in metres. At a world scale k (pixel-game-4#218) the tap is k
/// times the size and runs sqrt(k) times faster, Froude's rule for a stream falling under gravity: it pours the same
/// shape in pixels, 2.8 m/s at x10 and 9 m/s at x100, a row every few ticks there.
const TAP_ROWS_PER_S: f32 = 60.0;
const TAP_PIXEL_M: f32 = 0.015;
/// The hose's slowest jet, m/s: a dribble, a third of the tap's 0.9 m/s.
const HOSE_MIN_M_S: f32 = 0.3;
/// The hose's ceiling (ADR 0051): the exit speed whose CFL alone takes this many substeps a tick, twice the two a
/// tick runs anyway (`max_substep_s`). 28.8 m/s at 1.5 cm, about 4 bar of water: a mains hose. A coarser pixel keeps
/// the 28.8 m/s (pixel-game-4#218): the cells' ceiling there is 288 m/s at x10, a water jet nothing real makes.
const HOSE_SUBSTEPS: f32 = 4.0;
/// Particles offered a tick at most: a 128 px nozzle running a few rows a tick is under 600; a drawn shape (ADR 0106)
/// goes in one tick up to this, a packed circle 70 px across, so it does not fall apart while the rest waits.
pub(super) const POUR_MAX: u32 = 65536;
/// The widest hose left running, pixels: past this it fills the box in seconds.
const HOSE_MAX_PX: i32 = 64;
/// Half pixels the hose's walk back from the nozzle takes at most: a tick of travel at its ceiling is 64 at 1.5 cm.
const MAX_BACK_STEPS: f32 = 1024.0;

/// The tally (`Count` in pour.wgsl) holding `np` particles, the candidates' buffer, and the kernels before and after
/// a tick.
pub(super) fn ops(matter: &mut GpuMatter, np: u32, erase: &wgpu::Buffer, play_pixel_m: f32, tick_hz: u32) -> (wgpu::Buffer, wgpu::Buffer, Vec<Op>, [Op; 4]) {
    let cap = matter.capacity;
    let g = &mut matter.gpu;
    let tally = g.storage("tally", super::TALLY_BYTES + 4 * u64::from(cap));
    g.queue.write_buffer(&tally, 0, bytemuck::cast_slice(&[np, 0, cap, 0, 0, 0, 0, super::edit::NO_SPAWN_TEMP]));
    let cand = g.storage("pour candidates", PART_BYTES * u64::from(POUR_MAX));
    let moves = g.storage("leavers", 8 * u64::from(cap));
    let m = g.module("pour", include_str!("../shaders/pour.wgsl"), 10);
    let (state, mats) = (&matter.heat.state, &matter.heat.mats);
    let b = g.bind(
        &m,
        Cfg { a: (1.44 * play_pixel_m / TAP_PIXEL_M).to_bits(), b: (tick_hz / 12).clamp(2, 255), ..Cfg::default() },
        &matter.params,
        &[&matter.parts, &matter.count, &cand, &tally, &moves, &matter.ground.solid_pxb, erase, state, mats, &matter.src],
    );
    let op = |g: &mut crate::kernels::Gpu, name: &str, n: u32| Op { pipe: g.pipe(&m, name), bind: b, groups: groups(n) };
    let pour = vec![op(g, "pour", POUR_MAX), op(g, "commit", 1)];
    let leave = [op(g, "leave_count", cap), op(g, "leave_pair", cap), op(g, "leave_move", cap), op(g, "leave_commit", 1)];
    (tally, cand, pour, leave)
}

impl Live {
    /// The pointer's pour, `width_px` wide (zero for a fraction of the box), centred on `at`, of `material`. With no
    /// pressure and no aim, the CPU's rule (`pour_rows`) at the viewer's tap rate; else the hose (`jet`). Returns how
    /// many.
    pub(super) fn pour(&mut self, at: (f32, f32), dt_s: f32, input: &Input) -> u32 {
        let s = self.matter.p.s;
        let width = if input.width_px > 0 { input.width_px as i32 } else { 2 * (0.5 * NOZZLE_WIDTH * self.ctl.wpx).max(3.0) as i32 };
        let (x, y) = (jp_base::dmath::floor_i32(at.0 / s), jp_base::dmath::floor_i32(at.1 / s));
        if input.pressure_pa <= 0.0 && input.aim_rad == 0.0 {
            let rows_per_s = TAP_ROWS_PER_S * (TAP_PIXEL_M * self.world_scale.sqrt() / s).max(1.0 / self.world_scale.sqrt());
            // From the bottom of the round nozzle, as the hose leaves its rim (pixel-game-4#68).
            return self.pour_rows(Rows { x: x - (width >> 1), y: y - (width >> 1), width, rows_per_s }, dt_s, input.material, true);
        }
        // On a flat behind the front a pixel is `world` times the metres, so the nozzle is that many times fewer pixels
        // wide and the jet that many times slower in pixels a second: the same hose there delivers the same matter at
        // the same speed in metres (bug 20: four times the matter at twice the speed).
        let world = self.world_at(at.1);
        let width = ((width as f32 / world).round() as i32).max(1);
        let speed = self.hose_speed(input.pressure_pa, input.material, dt_s, width as u32) / world;
        self.jet_speed = self.jet_speed.max(speed);
        let mut owed = self.jet_owed;
        let n = self.jet(((x as f32 + 0.5) * s, (y as f32 + 0.5) * s), width, speed, input.aim_rad, dt_s, input.material, &mut owed);
        self.jet_owed = owed;
        let new = std::mem::take(&mut self.placed);
        debug_assert!(n <= new.len());
        self.offer(new)
    }

    /// The hose left running: its rows join what this tick offers, whatever the pointer pours. A world near its
    /// capacity takes no more, so it cannot run past what the GPU holds.
    pub(super) fn hose_rows(&mut self, dt_s: f32) {
        let Some(mut h) = self.hose else { return };
        let s = self.matter.p.s;
        let at = self.to_world(h.x, h.y);
        let world = self.world_at(at.1);
        let width = ((h.width_px as f32 / world).round() as i32).clamp(1, HOSE_MAX_PX);
        let speed = self.hose_speed(h.pressure_pa, h.material, dt_s, width as u32) / world;
        let c = ((jp_base::dmath::floor_i32(at.0 / s) as f32 + 0.5) * s, (jp_base::dmath::floor_i32(at.1 / s) as f32 + 0.5) * s);
        let rows = (speed / s * dt_s).ceil() as usize + 1;
        if self.can_place_particles(rows * width as usize) {
            self.jet_speed = self.jet_speed.max(speed);
            self.jet(c, width, speed, h.aim_rad, dt_s, h.material, &mut h.owed);
        }
        self.hose = Some(h);
    }

    /// The world scale of the flat holding height `y`, metres in the grid: 1 in front, one over gravity's factor from
    /// the row the flats behind start at (`flats::gravity`).
    fn world_at(&self, y: f32) -> f32 {
        let p = &self.matter.p;
        let behind = p.grow != u32::MAX && ((y - p.oy) / p.h).floor() >= p.grow as f32;
        if behind && p.gk.is_finite() && p.gk > 0.0 { 1.0 / p.gk } else { 1.0 }
    }

    /// The hose's pressures, Pa, for a nozzle `width_px` wide at ticks of `dt_s`: water's at the slowest jet and at
    /// the fastest (`hose_vmax`).
    pub fn hose_range(&self, dt_s: f32, width_px: u32) -> [f32; 2] {
        let (rho, v) = (self.matter.taken.rho_ref, self.hose_vmax(dt_s, width_px));
        [0.5 * rho * HOSE_MIN_M_S * HOSE_MIN_M_S, 0.5 * rho * v * v]
    }

    /// The exit speed of `material` driven by `pressure_pa`, Bernoulli's sqrt(2 p / rho), within the hose's range:
    /// sand leaves slower than water at the same pressure.
    pub fn hose_speed(&self, pressure_pa: f32, material: u16, dt_s: f32, width_px: u32) -> f32 {
        let d = self.matter.taken.of(material).map_or(0.0, |(_, d)| d);
        let rho = (self.matter.taken.rho_ref * (1.0 + d)).max(1.0);
        let p = if pressure_pa.is_finite() { pressure_pa.max(0.0) } else { 0.0 };
        jp_base::dmath::sqrt(2.0 * p / rho).clamp(HOSE_MIN_M_S, self.hose_vmax(dt_s, width_px))
    }

    /// The fastest jet: `HOSE_SUBSTEPS` by the CFL rule, and no more particles a tick than `POUR_MAX`.
    pub(super) fn hose_vmax(&self, dt_s: f32, width_px: u32) -> f32 {
        let (s, dt) = (self.matter.p.s, dt_s.max(1e-4));
        let cfl = (HOSE_SUBSTEPS * self.matter.cfl * self.matter.p.h / dt).min(HOSE_SUBSTEPS * self.matter.cfl * (2.0 * TAP_PIXEL_M) / dt);
        let offers = POUR_MAX as f32 * s / (dt * width_px.max(1) as f32);
        cfl.min(offers).max(HOSE_MIN_M_S)
    }

    /// The hose for one tick: the rows owed at `speed`, the part of a row left over carried to the next tick, each
    /// `width` particles across the aim centred on `c`, the earliest row furthest along it, all moving along the aim,
    /// placed so that after this tick's substeps they run from the nozzle out. They join `placed`; returns how many.
    #[allow(clippy::too_many_arguments)]
    fn jet(&mut self, c: (f32, f32), width: i32, speed: f32, aim: f32, dt_s: f32, material: u16, owed: &mut f32) -> usize {
        let s = self.matter.p.s;
        let mut new = std::mem::take(&mut self.placed);
        let Some((m, d)) = self.matter.taken.of(material) else {
            *owed = 0.0;
            self.placed = new;
            return 0;
        };
        let before = new.len();
        let (sin, cos) = jp_base::dmath::sin_cos(aim);
        let (along, across) = ((sin, -cos), (cos, sin));
        let rows_max = (POUR_MAX as i32 / width.max(1)).max(1) as f32;
        *owed = (*owed + speed / s * dt_s).min(rows_max);
        let shift = self.jet_shift(c, width, along, across, speed * dt_s);
        while *owed >= 1.0 {
            *owed -= 1.0;
            let start = new.len();
            // A tick of travel back: the substeps carry the rows that far, so the stream starts at the nozzle.
            let ahead = *owed * s - speed * dt_s + shift;
            for i in 0..width {
                let (side, front) = rim(width, i, s);
                let x = [c.0 + side * across.0 + (front + ahead) * along.0, c.1 + side * across.1 + (front + ahead) * along.1];
                let m = crate::taken::word(m, crate::taken::seed(self.spawned));
                self.spawned += 1;
                self.matter.grains |= self.matter.taken.is_grain(m);
                self.matter.freezable |= self.matter.taken.freezes(m);
                self.matter.viscous |= self.matter.taken.is_viscous(m);
                self.matter.heat.on |= self.matter.heat.spawns_hot(m);
                new.push(Part { x, v: [speed * along.0, speed * along.1], m, d, ..Part::default() });
            }
            self.beans_in(&mut new[start..], material);
            self.route_depth(&mut new[start..]);
        }
        let made = new.len() - before;
        self.placed = new;
        made
    }

    /// How far along the aim the hose's rows must start so that the tick of travel back `back` behind the nozzle is
    /// open for every one of its `width` lines that starts in the open: a nozzle nearer a wall behind it than that
    /// placed rows behind the wall, outside the box, where the substeps held them against its outer face and most were
    /// gone in the tick (bug 19: three quarters of a sideways hose at the left wall). The stream then starts up to a
    /// tick of travel out from the nozzle, its rows spaced as ever.
    fn jet_shift(&self, c: (f32, f32), width: i32, along: (f32, f32), across: (f32, f32), back: f32) -> f32 {
        let (s, g) = (self.matter.p.s, &self.matter.ground);
        let (pw, ph) = (g.w as i32, (g.px.len() / g.w.max(1)) as i32);
        let edge = 2 * crate::MARGIN;
        let open = |x: f32, y: f32| {
            let px = jp_base::dmath::floor_i32((x - self.matter.p.ox) / s);
            let py = jp_base::dmath::floor_i32((y - self.matter.p.oy) / s);
            px >= edge && py >= edge && px < pw - edge && py < ph - edge && g.px[(py * pw + px) as usize] == 0
        };
        let steps = (2.0 * back.max(0.0) / s).ceil().min(MAX_BACK_STEPS) as i32;
        let mut shift = 0.0f32;
        for i in 0..width {
            let (side, front) = rim(width, i, s);
            let (x, y) = (c.0 + side * across.0 + front * along.0, c.1 + side * across.1 + front * along.1);
            // A line whose nozzle end is in the rock places nothing (pour.wgsl's `in_ground`) and moves no other.
            if !open(x, y) {
                continue;
            }
            for k in 1..=steps {
                let t = (k as f32 * 0.5 * s).min(back);
                if !open(x - t * along.0, y - t * along.1) {
                    shift = shift.max(back - t + 0.5 * s);
                    break;
                }
            }
        }
        shift.min(back)
    }

    /// The CPU's pour for one tick, as `run_pours` spawns it from a fresh `Command::Pour`: the rows owed this tick
    /// at the row rate, each `width` particles at pixel centres moving down at the row rate, after anything placed.
    /// Returns how many; none of a material the GPU does not take.
    pub(super) fn pour_rows(&mut self, r: Rows, dt_s: f32, material: u16, pointer: bool) -> u32 {
        let s = self.matter.p.s;
        let mat = self.matter.taken.of(material);
        let speed = r.rows_per_s * s;
        // Under a row a tick (a coarse pixel's tap, pixel-game-4#218) the part is carried, so the tap still runs.
        let step = r.rows_per_s * dt_s;
        let mut owed = if step < 1.0 { self.tap_owed + step } else { step };
        let mut new = std::mem::take(&mut self.placed);
        while let Some((m, d)) = mat.filter(|_| owed >= 1.0) {
            owed -= 1.0;
            let y = (r.y as f32 + 0.5) * s - owed * s;
            let start = new.len();
            for x in r.x..r.x + r.width {
                let m = crate::taken::word(m, crate::taken::seed(self.spawned));
                self.spawned += 1;
                self.matter.grains |= self.matter.taken.is_grain(m);
                self.matter.freezable |= self.matter.taken.freezes(m);
                self.matter.viscous |= self.matter.taken.is_viscous(m);
                self.matter.heat.on |= self.matter.heat.spawns_hot(m);
                new.push(Part { x: [(x as f32 + 0.5) * s, y], v: [0.0, -speed], m, d, ..Part::default() });
            }
            self.beans_in(&mut new[start..], material);
            if pointer {
                self.route_depth(&mut new[start..]);
            }
        }
        self.tap_owed = if step < 1.0 && mat.is_some() { owed } else { 0.0 };
        self.offer(new)
    }

    /// ADR 0140. Stratify across the pour so a narrow stream cannot alias the
    /// sampling period. cu.y is a transport tag only, cleared at admission.
    fn route_depth(&self, row: &mut [Part]) {
        if !self.pour_depth || !self.matter.flat.on || self.ctl.nflat > 1 {
            return;
        }
        let start = self.spawned - row.len() as u64;
        for (i, p) in row.iter_mut().enumerate() {
            if p.b != 0 {
                continue;
            }
            let stride = if self.matter.taken.is_grain(p.m) {
                4
            } else if self.matter.taken.is_viscous(p.m) {
                3
            } else {
                2
            };
            let n = start + i as u64;
            if n % stride == u64::from(crate::taken::seed(n / stride)) % stride {
                p.cu[1] = 2.0e38;
            }
        }
    }

    /// Change how future pointer pours are routed. Existing matter keeps its route.
    pub fn set_pour_depth(&mut self, on: bool) {
        self.pour_depth = on;
    }

    /// Accepted particles that have left through the depth boundary since reset.
    pub fn depth_outflow(&self, material: u16) -> u32 {
        self.depth_outflow.get(material as usize).copied().unwrap_or(0)
    }

    /// Writes `new` as this tick's candidates, at most `POUR_MAX`; anything over waits for the next tick.
    pub(super) fn offer(&mut self, mut new: Vec<Part>) -> u32 {
        if new.len() > POUR_MAX as usize {
            // Never between a bean's two particles (ADR 0086): the second a tick behind is torn from the first.
            let mut at = POUR_MAX as usize;
            if new[at].b != 0 && new[at].b == new[at - 1].b {
                at -= 1;
            }
            self.placed = new.split_off(at);
        }
        if !new.is_empty() {
            self.wake_spawns(&new);
            self.matter.gpu.queue.write_buffer(&self.cand, 0, bytemuck::cast_slice(&new));
        }
        new.len() as u32
    }
}

/// Line `i` of a `width`-line nozzle at pixel size `s`: its offset across the aim from the centre, and how far ahead of
/// the centre along the aim the round nozzle's rim is there, half a pixel in so the line starts on the rim's own pixel.
/// The nozzle is the circle the viewer draws `width` pixels across, and the stream leaves its front (pixel-game-4#68).
fn rim(width: i32, i: i32, s: f32) -> (f32, f32) {
    let side = (i - (width >> 1)) as f32 * s;
    let r = 0.5 * width as f32 * s;
    (side, ((r * r - side * side).max(0.0).sqrt() - 0.5 * s).max(0.0))
}
