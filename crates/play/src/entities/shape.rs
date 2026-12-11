//! Convex outlines shared by sandbox contacts and blob drawing.

use jp_base::dmath;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Circle,
    Cube,
    Triangle,
    Pentagon,
}

impl Shape {
    pub fn from_index(index: u8) -> Option<Self> {
        [Self::Circle, Self::Cube, Self::Triangle, Self::Pentagon].get(usize::from(index)).copied()
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    fn sides(self) -> usize {
        match self {
            Self::Circle => 0,
            Self::Cube => 4,
            Self::Triangle => 3,
            Self::Pentagon => 5,
        }
    }

    pub(super) fn area_per_r2(self) -> f32 {
        let n = self.sides() as f32;
        if n == 0.0 { core::f32::consts::PI } else { 0.5 * n * dmath::sin(core::f32::consts::TAU / n) }
    }

    pub(super) fn inertia_per_mr2(self) -> f32 {
        let n = self.sides() as f32;
        if n == 0.0 { 0.5 } else { (2.0 + dmath::cos(core::f32::consts::TAU / n)) / 6.0 }
    }

    pub fn outline(self, radius: f32, angle: f32) -> Outline {
        let sides = self.sides();
        let mut vertices = [[0.0; 2]; 5];
        let mut axes = [[0.0; 2]; 5];
        if sides != 0 {
            let turn = core::f32::consts::TAU / sides as f32;
            let start = angle + if self == Self::Cube { core::f32::consts::FRAC_PI_4 } else { core::f32::consts::FRAC_PI_2 };
            for i in 0..sides {
                let (sin, cos) = dmath::sin_cos(start + i as f32 * turn);
                vertices[i] = [radius * cos, radius * sin];
                let (sin, cos) = dmath::sin_cos(start + (i as f32 + 0.5) * turn);
                axes[i] = [cos, sin];
            }
        }
        Outline { radius, vertices, axes, sides }
    }
}

#[derive(Clone, Copy)]
pub struct Outline {
    radius: f32,
    vertices: [[f32; 2]; 5],
    axes: [[f32; 2]; 5],
    sides: usize,
}

impl Outline {
    pub(super) const PIXEL: Self = Self {
        radius: core::f32::consts::FRAC_1_SQRT_2,
        vertices: [[0.5, 0.5], [-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5], [0.0; 2]],
        axes: [[0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [1.0, 0.0], [0.0; 2]],
        sides: 4,
    };

    pub fn contains(&self, p: [f32; 2]) -> bool {
        if self.sides == 0 {
            return dot(p, p) < self.radius * self.radius;
        }
        self.axes[..self.sides].iter().zip(&self.vertices).all(|(&axis, &vertex)| dot(p, axis) <= dot(vertex, axis))
    }

    fn interval(&self, n: [f32; 2]) -> [f32; 2] {
        if self.sides == 0 {
            return [-self.radius, self.radius];
        }
        self.vertices[..self.sides].iter().map(|&p| dot(p, n)).fold([f32::INFINITY, f32::NEG_INFINITY], |[min, max], x| [min.min(x), max.max(x)])
    }

    pub(super) fn support(&self, n: [f32; 2]) -> [f32; 2] {
        if self.sides == 0 {
            return n.map(|x| x * self.radius);
        }
        let max = self.interval(n)[1];
        let mut sum = [0.0; 2];
        let mut count = 0;
        for &v in &self.vertices[..self.sides] {
            if max - dot(v, n) <= 8.0 * f32::EPSILON * self.radius {
                sum = [sum[0] + v[0], sum[1] + v[1]];
                count += 1;
            }
        }
        sum.map(|x| x / count.max(1) as f32)
    }

    fn vertex_axis(&self, point: [f32; 2]) -> Option<[f32; 2]> {
        let delta = self.vertices[..self.sides].iter().map(|v| [point[0] - v[0], point[1] - v[1]]).min_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)))?;
        let length = dmath::sqrt(dot(delta, delta));
        (length > f32::EPSILON).then(|| delta.map(|x| x / length))
    }

    /// Least translation moving the first shape away from the second. The normal points from first to second.
    pub(super) fn meeting(&self, other: &Self, delta: [f32; 2], allows: impl Fn([f32; 2]) -> bool) -> Option<([f32; 2], f32)> {
        let circle_axis = if self.sides == 0 {
            other.vertex_axis(delta.map(|x| -x))
        } else if other.sides == 0 {
            self.vertex_axis(delta)
        } else {
            None
        };
        let mut winner: Option<([f32; 2], f32)> = None;
        for mut axis in self.axes[..self.sides].iter().chain(&other.axes[..other.sides]).copied().chain(circle_axis) {
            let mut offset = dot(delta, axis);
            if offset < 0.0 {
                axis = axis.map(|x| -x);
                offset = -offset;
            }
            let [a_lo, a_hi] = self.interval(axis);
            let [b_lo, b_hi] = other.interval(axis);
            let depth = a_hi - b_lo - offset;
            if depth <= 0.0 || b_hi + offset <= a_lo {
                return None;
            }
            if winner.is_none_or(|(_, best)| depth < best) && allows(axis) {
                winner = Some((axis, depth));
            }
        }
        winner
    }
}

pub(super) fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

pub(super) fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
