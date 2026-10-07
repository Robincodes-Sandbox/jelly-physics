//! The grid's momentum budget, recorded only when asked (`jp flow`, ADR 0033). Each stage of a substep changes the
//! face velocities; the probe credits each change to the matter cells beside it, summed over a tick on a fixed window
//! of world cells, so a stage's sum over the tick's length is its force per unit mass there. It also keeps the
//! time-weighted pressure, velocity, fill and divergence, the force the matter puts on fixed terrain, and the
//! particles' own change of velocity over the tick. The solver never reads it: results are bit-identical on or off.

use crate::grid::{Mac, MATTER, SOLID};
use jp_world::Particles;

/// The stages a substep's grid velocity passes through, in order. `walls` takes the terrain's normal constraint and,
/// for grains, the friction after the projection.
pub const STAGES: [&str; 4] = ["viscosity", "gravity", "walls", "pressure"];
pub const VISCOSITY: usize = 0;
pub const GRAVITY: usize = 1;
pub const WALLS: usize = 2;
pub const PRESSURE: usize = 3;

/// One tick's record over a window of world cells (2 px each), row-major from the bottom left.
#[derive(Clone, Debug)]
pub struct Probe {
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
    /// The tick's length, s.
    pub dt_s: f32,
    /// Seconds each cell was matter in the tick.
    pub t_s: Vec<f32>,
    /// Per stage, per cell: velocity change in m/s summed over the substeps the cell was matter, (x, y).
    pub dv: [Vec<[f32; 2]>; STAGES.len()],
    /// Time-weighted sums over the tick (divide by `t_s`): velocity after the projection (m/s), pressure (Pa), fill
    /// (particle volume over cell volume) and divergence after the projection (1/s).
    pub vel: Vec<[f32; 2]>,
    pub p_pa: Vec<f32>,
    pub fill: Vec<f32>,
    pub div: Vec<f32>,
    /// Impulse the cell's matter put on the terrain beside it this tick, N s, (x, y): pressure on the wall faces plus
    /// the momentum the wall stopped.
    pub wall: Vec<[f32; 2]>,
    /// The particles' own velocity change over the tick, summed per cell they started in, and how many started there.
    pub dvp: Vec<[f32; 2]>,
    pub np: Vec<u32>,
    /// The cell's kind at the tick's last substep: 0 air, 1 matter, 2 terrain.
    pub kind: Vec<u8>,
    u: Vec<f32>,
    v: Vec<f32>,
    start: Vec<[f32; 4]>,
}

impl Probe {
    /// A window `w` by `h` world cells whose bottom-left cell is (x0, y0).
    pub fn new(x0: i32, y0: i32, w: usize, h: usize) -> Probe {
        let n = w * h;
        Probe {
            x0,
            y0,
            w,
            h,
            dt_s: 0.0,
            t_s: vec![0.0; n],
            dv: std::array::from_fn(|_| vec![[0.0; 2]; n]),
            vel: vec![[0.0; 2]; n],
            p_pa: vec![0.0; n],
            fill: vec![0.0; n],
            div: vec![0.0; n],
            wall: vec![[0.0; 2]; n],
            dvp: vec![[0.0; 2]; n],
            np: vec![0; n],
            kind: vec![0; n],
            u: Vec::new(),
            v: Vec::new(),
            start: Vec::new(),
        }
    }

    fn at(&self, wx: i32, wy: i32) -> Option<usize> {
        let (i, j) = (wx - self.x0, wy - self.y0);
        (i >= 0 && j >= 0 && (i as usize) < self.w && (j as usize) < self.h).then(|| j as usize * self.w + i as usize)
    }

    /// The window cell of grid cell (i, j).
    fn of(&self, mac: &Mac, i: usize, j: usize) -> Option<usize> {
        self.at(mac.ox_px / 2 + i as i32, mac.oy_px / 2 + j as i32)
    }

    pub(crate) fn begin_tick(&mut self, p: &Particles, dt: f32) {
        self.dt_s = dt;
        self.start.clear();
        self.start.extend((0..p.len()).map(|k| [p.x_m[k], p.y_m[k], p.vx_m_s[k], p.vy_m_s[k]]));
    }

    pub(crate) fn end_tick(&mut self, p: &Particles, s: f32) {
        if p.len() != self.start.len() {
            return;
        }
        for k in 0..p.len() {
            let [x, y, vx, vy] = self.start[k];
            let cell = |m: f32| jp_base::dmath::floor_i32(m / (2.0 * s));
            if let Some(c) = self.at(cell(x), cell(y)) {
                self.dvp[c][0] += p.vx_m_s[k] - vx;
                self.dvp[c][1] += p.vy_m_s[k] - vy;
                self.np[c] += 1;
            }
        }
    }

    /// The grid's velocities as they stand, the base the next stage's change is measured from.
    pub(crate) fn snapshot(&mut self, mac: &Mac) {
        self.u.clone_from(&mac.u);
        self.v.clone_from(&mac.v);
    }

    /// Credits the change since the last snapshot to `stage` at every matter cell in the window, then snapshots.
    pub(crate) fn mark(&mut self, mac: &Mac, stage: usize, dt: f32) {
        for j in 0..mac.ny {
            for i in mac.span[j].0..mac.span[j].1 {
                if mac.cell[mac.ci(i, j)] != MATTER {
                    continue;
                }
                let Some(c) = self.of(mac, i, j) else { continue };
                let (l, r, b, t) = (mac.ui(i, j), mac.ui(i + 1, j), mac.vi(i, j), mac.vi(i, j + 1));
                let du = 0.5 * ((mac.u[l] - self.u[l]) + (mac.u[r] - self.u[r]));
                let dv = 0.5 * ((mac.v[b] - self.v[b]) + (mac.v[t] - self.v[t]));
                self.dv[stage][c][0] += du;
                self.dv[stage][c][1] += dv;
                if stage == WALLS {
                    self.wall_stops(mac, i, j, c, (l, r, b, t));
                }
                if stage == PRESSURE {
                    self.state(mac, i, j, c, dt);
                }
            }
        }
        self.snapshot(mac);
    }

    /// The momentum the wall faces of cell (i, j) stopped, as impulse on the terrain. Each face's mass is shared by
    /// the cells either side of it; only the matter side is credited, and a wall face has only one.
    fn wall_stops(&mut self, mac: &Mac, i: usize, j: usize, c: usize, (l, r, b, t): (usize, usize, usize, usize)) {
        let (ii, jj) = (i as isize, j as isize);
        if mac.kind(ii - 1, jj) == SOLID {
            self.wall[c][0] -= mac.um[l] * (mac.u[l] - self.u[l]);
        }
        if mac.kind(ii + 1, jj) == SOLID {
            self.wall[c][0] -= mac.um[r] * (mac.u[r] - self.u[r]);
        }
        if mac.kind(ii, jj - 1) == SOLID {
            self.wall[c][1] -= mac.vm[b] * (mac.v[b] - self.v[b]);
        }
        if mac.kind(ii, jj + 1) == SOLID {
            self.wall[c][1] -= mac.vm[t] * (mac.v[t] - self.v[t]);
        }
    }

    /// After the projection: the cell's time-weighted state, and its pressure on any terrain beside it. A pixel is
    /// `s` thick, so a face is h by s.
    fn state(&mut self, mac: &Mac, i: usize, j: usize, c: usize, dt: f32) {
        let (ii, jj) = (i as isize, j as isize);
        let (l, r, b, t) = (mac.ui(i, j), mac.ui(i + 1, j), mac.vi(i, j), mac.vi(i, j + 1));
        let p = mac.p[mac.ci(i, j)];
        self.t_s[c] += dt;
        self.vel[c][0] += dt * 0.5 * (mac.u[l] + mac.u[r]);
        self.vel[c][1] += dt * 0.5 * (mac.v[b] + mac.v[t]);
        self.p_pa[c] += dt * p;
        self.fill[c] += dt * mac.occupancy[mac.ci(i, j)];
        self.div[c] += dt * (mac.u[r] - mac.u[l] + mac.v[t] - mac.v[b]) / mac.h;
        let push = p * mac.h * mac.s * dt;
        for (di, dj, axis, sign) in [(-1, 0, 0, -1.0), (1, 0, 0, 1.0), (0, -1, 1, -1.0), (0, 1, 1, 1.0)] {
            if mac.kind(ii + di, jj + dj) == SOLID {
                self.wall[c][axis] += sign * push;
            }
        }
    }

    /// Every cell's kind in the window at the last substep.
    pub(crate) fn kinds(&mut self, mac: &Mac) {
        self.kind.fill(0);
        for j in 0..mac.ny {
            for i in 0..mac.nx {
                if let Some(c) = self.of(mac, i, j) {
                    self.kind[c] = mac.cell[mac.ci(i, j)];
                }
            }
        }
    }
}
