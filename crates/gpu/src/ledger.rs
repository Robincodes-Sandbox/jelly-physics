//! The energy ledger (review 2026-11-04 S1 and S4, pixel-game-4#102 and #6): a tick's substeps run phase by phase,
//! each phase submitted alone, with the energy read back between them. Kinetic m |v|^2 / 2 and the affine field's
//! m h^2 ||C||^2 / 8 on the particles (the quadratic B-spline's D = h^2 / 4), m |v|^2 / 2 on the faces with the
//! scatter's mass, and the potential m g y. Energies are in J per metre of depth. A diagnostic: a readback per phase,
//! so slow; off unless `GpuMatter::ledger` is set, and then the same dispatches in the same order as a plain tick.

use super::{GpuMatter, PART_BYTES, Part};
use crate::kernels::Op;

/// The buffers the ledger reads besides the particles and kinds, kept from the build.
pub(crate) struct Bufs {
    pub vel: wgpu::Buffer,
    pub vel2: wgpu::Buffer,
    pub acc: wgpu::Buffer,
    pub dvel: wgpu::Buffer,
}

/// One entry: the substep (0 for the tick's own, before the substeps), the phase, its energy change and words.
#[derive(Clone, Debug)]
pub struct Line {
    pub substep: u32,
    pub phase: &'static str,
    pub de_j: f64,
    pub note: String,
}

/// The entries so far. `colours`: the friction measured after each colour of each sweep, not only as a whole.
#[derive(Default)]
pub struct Ledger {
    pub colours: bool,
    pub lines: Vec<Line>,
    start: Option<(Sums, u32)>,
    /// The particle count on the GPU for the next reading, set by the live tick from its tally.
    pub(crate) np: u32,
}

#[derive(Clone, Copy, Default)]
struct Sums {
    ke: f64,
    aff: f64,
    pe: f64,
}

impl Sums {
    fn total(self) -> f64 {
        self.ke + self.aff + self.pe
    }
}

const FX: f64 = 1_048_576.0;
const SOLID: u32 = 2;

impl Ledger {
    /// An empty ledger; `colours` measures every friction colour.
    pub fn new(colours: bool) -> Ledger {
        Ledger { colours, ..Default::default() }
    }

    fn put(&mut self, substep: u32, phase: &'static str, de_j: f64, note: String) {
        self.lines.push(Line { substep, phase, de_j, note });
    }
}

impl GpuMatter {
    fn words<T: bytemuck::Pod>(&self, b: &wgpu::Buffer, n: u32) -> Result<Vec<T>, String> {
        if n == 0 {
            return Ok(Vec::new());
        }
        let bytes = self.gpu.read(b, std::mem::size_of::<T>() as u64 * u64::from(n))?;
        Ok(bytemuck::pod_collect_to_vec(&bytes))
    }

    /// The live particles, `np` of them: the count is the GPU's (the pour's and the leavers' tally).
    fn parts_now(&self, np: u32) -> Result<Vec<Part>, String> {
        if np == 0 {
            return Ok(Vec::new());
        }
        let bytes = self.gpu.read(&self.parts, PART_BYTES * u64::from(np))?;
        Ok(bytemuck::pod_collect_to_vec(&bytes))
    }

    fn mass(&self, q: &Part) -> f64 {
        f64::from(self.rho_ref) * f64::from(self.p.s).powi(2) * (1.0 + f64::from(q.d))
    }

    fn sums<'a>(&self, parts: impl Iterator<Item = &'a Part>) -> Sums {
        let (h, g, oy) = (f64::from(self.p.h), f64::from(self.p.g), f64::from(self.p.oy));
        let mut s = Sums::default();
        for q in parts {
            let m = self.mass(q);
            let v2 = f64::from(q.v[0]).powi(2) + f64::from(q.v[1]).powi(2);
            let c2: f64 = q.cu.iter().chain(&q.cv).map(|c| f64::from(*c).powi(2)).sum();
            s.ke += 0.5 * m * v2;
            s.aff += m * h * h * c2 / 8.0;
            s.pe += m * g * (f64::from(q.x[1]) - oy);
        }
        s
    }

    fn cell_of(&self, q: &Part) -> usize {
        let (nx, ny) = (self.p.nx as f32, self.p.ny as f32);
        let gx = ((q.x[0] - self.p.ox) / self.p.h).clamp(1.5, nx - 2.5);
        let gy = ((q.x[1] - self.p.oy) / self.p.h).clamp(1.5, ny - 2.5);
        gy as usize * self.p.nx as usize + gx as usize
    }

    /// Each face's mass from the scatter, kg per metre: weight and density excess by volume, a pixel each.
    fn face_mass(&self) -> Result<Vec<f64>, String> {
        let (nx, ny) = (self.p.nx, self.p.ny);
        let (nu, nv) = ((nx + 1) * ny, nx * (ny + 1));
        let nf = nu + nv;
        let acc = self.words::<i32>(&self.led.acc, 3 * nf)?;
        let px = f64::from(self.rho_ref) * f64::from(self.p.s).powi(2);
        Ok((0..nf as usize)
            .map(|f| {
                let (w, d) = if f < nu as usize { (acc[f], acc[2 * nf as usize + f]) } else { (acc[nu as usize + f], acc[2 * nf as usize + f]) };
                if w > 0 { px * (f64::from(w) + f64::from(d)) / FX } else { 0.0 }
            })
            .collect())
    }

    fn grid_ke(&self, mass: &[f64], b: &wgpu::Buffer) -> Result<(f64, Vec<f32>), String> {
        let v = self.words::<f32>(b, mass.len() as u32)?;
        Ok((mass.iter().zip(&v).map(|(m, v)| 0.5 * m * f64::from(*v).powi(2)).sum(), v))
    }

    /// The fastest face carrying mass after a phase, and where it is.
    fn top(&self, mass: &[f64], v: &[f32]) -> String {
        let nu = ((self.p.nx + 1) * self.p.ny) as usize;
        let Some((f, s)) = v.iter().zip(mass).enumerate().filter(|(_, (_, m))| **m > 0.0).map(|(f, (v, _))| (f, v.abs())).max_by(|a, b| a.1.total_cmp(&b.1)) else {
            return String::new();
        };
        let (h, w) = (self.p.h, self.p.nx as usize);
        let (x, y) = if f < nu { ((f % (w + 1)) as f32 * h, ((f / (w + 1)) as f32 + 0.5) * h) } else { (((f - nu) % w) as f32 * h + 0.5 * h, ((f - nu) / w) as f32 * h) };
        format!("; fastest face {s:.2} m/s at ({:.3}, {:.3})", x + self.p.ox, y + self.p.oy)
    }

    fn run(&self, ops: &[&Op]) {
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ledger") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ledger"), timestamp_writes: None });
            for op in ops {
                self.gpu.encode(&mut pass, std::slice::from_ref(*op));
            }
        }
        self.gpu.queue.submit([enc.finish()]);
    }

    /// The substep's base ops in [lo, hi) with the extras that fall there, all but the friction's and viscosity's
    /// sweeps at `friction_at`, which `ledger_substep` runs and measures on their own. The viscosity's gather and
    /// stiff faces before the projection stay in: without them the sweeps read the plain weights as 1 / rho and
    /// divide by rho - 4 k mu, which is negative for lava (pixel-game-4#162).
    fn segment(&self, lo: usize, hi: usize) -> Vec<&Op> {
        let mut out = Vec::new();
        let mut from = lo;
        let last = hi == self.substep_ops.len();
        for (at, ops, name) in self.extras() {
            let inside = at >= lo && (at < hi || (last && at == hi));
            let apart = at == self.friction_at && (name == "friction" || name == "viscosity");
            if !inside || apart {
                continue;
            }
            out.extend(&self.substep_ops[from..at]);
            out.extend(ops);
            from = at;
        }
        out.extend(&self.substep_ops[from..hi]);
        out
    }

    fn phase_end(&self, name: &str) -> usize {
        self.phases.iter().find(|p| p.0 == name).map_or(0, |p| p.1)
    }

    /// The energy at the start of a tick, before the pour.
    pub(crate) fn ledger_open(&self, l: &mut Ledger) -> Result<(), String> {
        let parts = self.parts_now(l.np)?;
        l.start = Some((self.sums(parts.iter()), parts.len() as u32));
        Ok(())
    }

    /// The tick's `n` substeps, measured, after the pour and before the heat, sleep and leavers.
    pub(crate) fn ledger_substeps(&self, l: &mut Ledger, n: u32) -> Result<(), String> {
        let parts = self.parts_now(l.np)?;
        if let Some((s0, n0)) = l.start.take() {
            let s1 = self.sums(parts.iter());
            let note = format!("{} particles in; jet {}", parts.len() as i64 - i64::from(n0), if self.p.pour_sub > 0 { "a volume source" } else { "no source" });
            l.put(0, "pour", s1.total() - s0.total(), note);
        }
        for k in 1..=n {
            self.ledger_substep(l, k)?;
        }
        Ok(())
    }

    fn ledger_substep(&self, l: &mut Ledger, k: u32) -> Result<(), String> {
        let rest = self.words::<u32>(&self.sleep.rest, self.p.ncell)?;
        let before = self.parts_now(l.np)?;
        let band = |q: &Part| q.x[1] > self.p.top;
        let frozen = |q: &Part| q.m & 0x8000_0000 != 0 && rest[self.cell_of(q)] != 0;
        let on: Vec<bool> = before.iter().map(|q| !band(q) && !frozen(q)).collect();
        let pick = |ps: &[Part], want: bool| -> Sums {
            let it = ps.iter().zip(&on).filter(move |(_, o)| **o == want).map(|(q, _)| q);
            self.sums(it)
        };
        let (s0, b0) = (pick(&before, true), pick(&before, false));
        let faces = self.phase_end("scatter") + 2;
        self.run(&self.segment(0, faces));
        let mass = self.face_mass()?;
        let (kg, v_sc) = self.grid_ke(&mass, &self.led.vel)?;
        let kind = self.words::<u32>(&self.kind, self.p.ncell)?;
        let in_solid = before.iter().zip(&on).filter(|(q, o)| **o && kind[self.cell_of(q)] == SOLID).count();
        l.put(k, "scatter", kg - s0.ke - s0.aff, format!("particles ke {:.4e} affine {:.4e}; {in_solid} awake in SOLID cells{}; before it {}", s0.ke, s0.aff, self.top(&mass, &v_sc), self.fastest(&before, &kind)));
        self.run(&self.segment(faces, self.body_faces_at));
        let (kf, v_f) = self.grid_ke(&mass, &self.led.vel)?;
        let gdt = f64::from(self.p.g * self.p.dt);
        let nu = ((self.p.nx + 1) * self.p.ny) as usize;
        let mut grav = 0.0;
        for f in nu..mass.len() {
            let (a, b) = (f64::from(v_sc[f]), f64::from(v_f[f]));
            if (b - (a - gdt)).abs() <= 1e-5 * (1.0 + a.abs()) {
                grav += 0.5 * mass[f] * (b * b - a * a);
            }
        }
        l.put(k, "gravity", grav, String::new());
        l.put(k, "walls", kf - kg - grav, format!("faces on terrain zeroed{}", self.top(&mass, &v_f)));
        let pressure_at = self.body_solved_at + 1;
        self.run(&self.segment(self.body_faces_at, pressure_at));
        let (kp, v_p) = self.grid_ke(&mass, &self.led.vel)?;
        let src = if self.p.pour_sub > 0 { "with the pour's volume source" } else { "" };
        l.put(k, "pressure", kp - kf, format!("{src}{}", self.top(&mass, &v_p)));
        self.run(&self.segment(pressure_at, self.friction_at));
        let dv = self.words::<f32>(&self.led.dvel, mass.len() as u32)?;
        let most = dv.iter().zip(&mass).filter(|(_, m)| **m > 0.0).fold(0.0f32, |a, (d, _)| a.max(d.abs()));
        l.put(k, "overfill", 0.0, format!("a displacement, not a velocity: largest {most:.3} m/s"));
        let mut kn = kp;
        for (at, ops, name) in self.extras() {
            if at != self.friction_at || !(name == "friction" || name == "viscosity") {
                continue;
            }
            if name == "viscosity" {
                self.run(&ops.iter().collect::<Vec<_>>());
                let (kv, _) = self.grid_ke(&mass, &self.led.vel)?;
                l.put(k, "viscosity", kv - kn, String::new());
                kn = kv;
                continue;
            }
            kn = self.ledger_friction(l, k, ops, &mass, kn)?;
        }
        self.run(&self.segment(self.friction_at, self.phase_end("extrapolate")));
        let (ke2, v_e) = self.grid_ke(&mass, &self.led.vel2)?;
        l.put(k, "extrapolate", ke2 - kn, format!("on faces with mass{}", self.top(&mass, &v_e)));
        self.run(&self.segment(self.phase_end("extrapolate"), self.substep_ops.len()));
        let after = self.parts_now(l.np)?;
        let (s1, b1) = (pick(&after, true), pick(&after, false));
        let g = f64::from(self.p.g * self.p.dt);
        let fall: f64 = after.iter().zip(&on).filter(|(_, o)| **o).map(|(q, _)| self.mass(q) * g * f64::from(q.v[1])).sum();
        l.put(k, "gather", s1.ke + s1.aff - ke2, format!("ke {:.4e} affine {:.4e}", s1.ke, s1.aff));
        l.put(k, "move", s1.pe - s0.pe, format!("of which the new velocity's fall {fall:.4e}, the rest the correction and walls {:.4e}", s1.pe - s0.pe - fall));
        l.put(k, "band", b1.total() - b0.total(), String::new());
        l.put(k, "net", s1.total() + b1.total() - s0.total() - b0.total(), self.fastest(&after, &kind));
        Ok(())
    }

    /// The friction's warm start (begin and apply) apart from its sweeps; with `colours`, every colour of every sweep.
    fn ledger_friction(&self, l: &mut Ledger, k: u32, ops: &[Op], mass: &[f64], k0: f64) -> Result<f64, String> {
        let warm_end = 7.min(ops.len());
        self.run(&ops[..warm_end].iter().collect::<Vec<_>>());
        let (kw, _) = self.grid_ke(mass, &self.led.vel)?;
        l.put(k, "friction warm", kw - k0, "the kept impulses applied".into());
        let sweeps = &ops[warm_end..ops.len().saturating_sub(1)];
        let mut last = kw;
        let (mut up, mut up_j, mut worst) = (0u32, 0.0f64, 0.0f64);
        if l.colours {
            for op in sweeps {
                self.run(&[op]);
                let (kc, _) = self.grid_ke(mass, &self.led.vel)?;
                if kc > last {
                    up += 1;
                    up_j += kc - last;
                    worst = worst.max(kc - last);
                }
                last = kc;
            }
        } else {
            self.run(&sweeps.iter().collect::<Vec<_>>());
            last = self.grid_ke(mass, &self.led.vel)?.0;
        }
        self.run(&ops[ops.len().saturating_sub(1)..].iter().collect::<Vec<_>>());
        let note = if l.colours { format!("{up} of {} colours raised it, by {up_j:.4e} in all, {worst:.4e} at most", sweeps.len()) } else { String::new() };
        l.put(k, "friction sweeps", last - kw, note);
        Ok(last)
    }

    /// The fastest particle after the gather: speed, the affine field's speed across half a cell, where, and its cell.
    fn fastest(&self, parts: &[Part], kind: &[u32]) -> String {
        let Some(q) = parts.iter().max_by(|a, b| (a.v[0].hypot(a.v[1])).total_cmp(&b.v[0].hypot(b.v[1]))) else {
            return String::new();
        };
        let c = q.cu.iter().chain(&q.cv).map(|c| c * c).sum::<f32>().sqrt() * 0.5 * self.p.h;
        let kd = ["air", "matter", "solid"].get(kind[self.cell_of(q)] as usize).copied().unwrap_or("?");
        format!("fastest {:.2} m/s at ({:.3}, {:.3}), |C| h/2 {c:.2} m/s, its cell {kd}", q.v[0].hypot(q.v[1]), q.x[0], q.x[1])
    }
}
