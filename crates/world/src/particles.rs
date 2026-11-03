//! Particles: the moving form of loose matter, one per pixel of matter, struct-of-arrays.

use jp_base::hash::StateHasher;
use jp_materials::MaterialId;

#[derive(Clone, Debug, Default)]
pub struct Particles {
    pub x_m: Vec<f32>,
    pub y_m: Vec<f32>,
    pub vx_m_s: Vec<f32>,
    pub vy_m_s: Vec<f32>,
    /// APIC affine rows: the gradient of u and of v, per second.
    pub cux: Vec<f32>,
    pub cuy: Vec<f32>,
    pub cvx: Vec<f32>,
    pub cvy: Vec<f32>,
    /// Elastic deformation gradient, row-major, for elastoplastic grains; identity for everything else.
    pub fe_xx: Vec<f32>,
    pub fe_xy: Vec<f32>,
    pub fe_yx: Vec<f32>,
    pub fe_yy: Vec<f32>,
    /// Log volume an elastoplastic grain gained by separating; compression spends it before any stress builds.
    pub dilation: Vec<f32>,
    pub mass_kg: Vec<f32>,
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
    pub enthalpy_j_kg: Vec<f32>,
    pub moisture: Vec<f32>,
    pub still_ticks: Vec<u16>,
    pub id: Vec<u32>,
    pub next_id: u32,
}

/// What a new particle carries in.
#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub x_m: f32,
    pub y_m: f32,
    pub vx_m_s: f32,
    pub vy_m_s: f32,
    pub mass_kg: f32,
    pub material: MaterialId,
    pub seed: u8,
    pub enthalpy_j_kg: f32,
    pub moisture: f32,
}

impl Particles {
    pub fn len(&self) -> usize {
        self.x_m.len()
    }
    pub fn is_empty(&self) -> bool {
        self.x_m.is_empty()
    }

    pub fn push(&mut self, s: Spawn) {
        self.x_m.push(s.x_m);
        self.y_m.push(s.y_m);
        self.vx_m_s.push(s.vx_m_s);
        self.vy_m_s.push(s.vy_m_s);
        self.cux.push(0.0);
        self.cuy.push(0.0);
        self.cvx.push(0.0);
        self.cvy.push(0.0);
        self.fe_xx.push(1.0);
        self.fe_xy.push(0.0);
        self.fe_yx.push(0.0);
        self.fe_yy.push(1.0);
        self.dilation.push(0.0);
        self.mass_kg.push(s.mass_kg);
        self.material.push(s.material.0);
        self.seed.push(s.seed);
        self.enthalpy_j_kg.push(s.enthalpy_j_kg);
        self.moisture.push(s.moisture);
        self.still_ticks.push(0);
        self.id.push(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
    }

    pub fn total_mass_kg(&self) -> f64 {
        self.mass_kg.iter().map(|&m| f64::from(m)).sum()
    }

    pub(crate) fn hash(&self, h: &mut StateHasher) {
        for v in [&self.x_m, &self.y_m, &self.vx_m_s, &self.vy_m_s, &self.cux, &self.cuy, &self.cvx, &self.cvy] {
            h.f32s(v);
        }
        for v in [&self.fe_xx, &self.fe_xy, &self.fe_yx, &self.fe_yy, &self.dilation] {
            h.f32s(v);
        }
        h.f32s(&self.mass_kg);
        h.u16s(&self.material);
        h.u8s(&self.seed);
        h.f32s(&self.enthalpy_j_kg);
        h.f32s(&self.moisture);
        h.u32s(&self.id);
        h.u64(u64::from(self.next_id));
        // still_ticks is hashed through its effect once settling exists; include it now so nothing escapes.
        h.u16s(&self.still_ticks);
    }
}

impl Particles {
    /// Keeps the particles for which `keep` is true, preserving their order.
    pub fn retain(&mut self, keep: impl Fn(&Particles, usize) -> bool) {
        let mask: Vec<bool> = (0..self.len()).map(|k| keep(self, k)).collect();
        fn filt<T: Copy>(v: &mut Vec<T>, mask: &[bool]) {
            let mut w = 0;
            for r in 0..v.len() {
                if mask[r] {
                    v[w] = v[r];
                    w += 1;
                }
            }
            v.truncate(w);
        }
        for v in [&mut self.x_m, &mut self.y_m, &mut self.vx_m_s, &mut self.vy_m_s, &mut self.cux, &mut self.cuy] {
            filt(v, &mask);
        }
        for v in [&mut self.cvx, &mut self.cvy, &mut self.mass_kg, &mut self.enthalpy_j_kg, &mut self.moisture] {
            filt(v, &mask);
        }
        for v in [&mut self.fe_xx, &mut self.fe_xy, &mut self.fe_yx, &mut self.fe_yy, &mut self.dilation] {
            filt(v, &mask);
        }
        filt(&mut self.material, &mask);
        filt(&mut self.seed, &mask);
        filt(&mut self.still_ticks, &mask);
        filt(&mut self.id, &mask);
    }
}

/// Every column, as one list of statements per column: `cols!(f, a, b)` calls `f!(a.col, b.col)` for each.
macro_rules! cols {
    ($f:ident, $a:expr, $b:expr) => {
        $f!($a.x_m, $b.x_m);
        $f!($a.y_m, $b.y_m);
        $f!($a.vx_m_s, $b.vx_m_s);
        $f!($a.vy_m_s, $b.vy_m_s);
        $f!($a.cux, $b.cux);
        $f!($a.cuy, $b.cuy);
        $f!($a.cvx, $b.cvx);
        $f!($a.cvy, $b.cvy);
        $f!($a.fe_xx, $b.fe_xx);
        $f!($a.fe_xy, $b.fe_xy);
        $f!($a.fe_yx, $b.fe_yx);
        $f!($a.fe_yy, $b.fe_yy);
        $f!($a.dilation, $b.dilation);
        $f!($a.mass_kg, $b.mass_kg);
        $f!($a.material, $b.material);
        $f!($a.seed, $b.seed);
        $f!($a.enthalpy_j_kg, $b.enthalpy_j_kg);
        $f!($a.moisture, $b.moisture);
        $f!($a.still_ticks, $b.still_ticks);
        $f!($a.id, $b.id);
    };
}

impl Particles {
    /// Takes out the particles where `mask` is true, in order, leaving the rest in order: the overhead band's
    /// (ADR 0078), flown apart from the grid. `merge` with the same mask puts them back where they were.
    pub fn split(&mut self, mask: &[bool]) -> Particles {
        let mut out = Particles { next_id: self.next_id, ..Particles::default() };
        fn part<T: Copy>(v: &mut Vec<T>, o: &mut Vec<T>, mask: &[bool]) {
            let mut w = 0;
            for r in 0..v.len() {
                if mask[r] {
                    o.push(v[r]);
                } else {
                    v[w] = v[r];
                    w += 1;
                }
            }
            v.truncate(w);
        }
        macro_rules! take {
            ($v:expr, $o:expr) => {
                part(&mut $v, &mut $o, mask)
            };
        }
        cols!(take, self, out);
        out
    }

    /// The inverse of `split`: `other`'s particles, in order, into the places `mask` marks.
    pub fn merge(&mut self, other: Particles, mask: &[bool]) {
        fn weave<T: Copy>(v: &mut Vec<T>, o: &[T], mask: &[bool]) {
            let kept = std::mem::take(v);
            let (mut a, mut b) = (kept.iter(), o.iter());
            v.reserve(mask.len());
            for &m in mask {
                if let Some(&x) = if m { b.next() } else { a.next() } {
                    v.push(x);
                }
            }
        }
        macro_rules! put {
            ($v:expr, $o:expr) => {
                weave(&mut $v, &$o, mask)
            };
        }
        cols!(put, self, other);
    }
}
