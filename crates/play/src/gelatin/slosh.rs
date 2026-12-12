//! A standing gravity wave in the sealed chamber, with a volume-preserving free surface (ADR 0130).
use super::{OUTLINE_POINTS, Point, RimPoint};
use jp_base::dmath;

const COLUMNS: usize = 24;
const LEVEL_STEPS: usize = 12;
const MAX_TILT: f32 = 0.92;
const MAX_RATE: f32 = 7.0;
const WALL_DAMPING_PER_S: f32 = 0.8;
const ACCEL_FILTER_S: f32 = 0.085;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slosh {
    slope: f32,
    rate: f32,
    acceleration: Point,
}

#[derive(Clone, Copy)]
pub struct LiquidSurface {
    pub x_px: f32,
    pub level_px: f32,
    pub half_width_px: f32,
    pub slope: f32,
    pub bow_px: f32,
}

impl LiquidSurface {
    pub fn at(self, x: f32) -> f32 {
        let u = ((x - self.x_px) / self.half_width_px).clamp(-1., 1.);
        self.level_px + self.slope * self.half_width_px * u * (1.14 - 0.14 * u * u) + self.bow_px * (u * u - 1. / 3.)
    }
}

impl Slosh {
    /// The chamber's acceleration, spin and liquid's kinematic viscosity drive and damp its first mode.
    pub fn step(&mut self, dt: f32, gravity: f32, span_m: f32, fill: f32, viscosity_m2_s: f32, acceleration: Point, spin_rad_s: f32) {
        let g = gravity.max(0.1);
        let follow = dt / (dt + ACCEL_FILTER_S);
        for (a, new) in self.acceleration.iter_mut().zip(acceleration) {
            if new.is_finite() {
                *a += (new.clamp(-3. * g, 3. * g) - *a) * follow;
            }
        }
        let apparent_g = (g + self.acceleration[1]).clamp(0.25 * g, 2.5 * g);
        let span = span_m.max(0.04);
        let k = std::f32::consts::PI / span;
        // Wave dispersion in a finite-depth chamber: omega² = g k tanh(k h).
        let kh = k * span * fill;
        let depth_factor = (kh * (27. + kh * kh) / (27. + 9. * kh * kh)).min(1.);
        let omega_sq = (apparent_g * k * depth_factor).clamp(0.4, 180.);
        let omega = dmath::sqrt(omega_sq);
        let viscosity = viscosity_m2_s.max(0.);
        let damping = (WALL_DAMPING_PER_S + 2. * viscosity * k * k + 7. * dmath::sqrt(viscosity * omega) / span).min(90.);
        let roll = (0.21 * spin_rad_s / omega).clamp(-0.32, 0.32);
        let target = (-self.acceleration[0] / apparent_g + roll).clamp(-MAX_TILT, MAX_TILT);
        self.rate = ((self.rate + dt * omega_sq * (target - self.slope)) / (1. + dt * damping + dt * dt * omega_sq)).clamp(-MAX_RATE, MAX_RATE);
        let slope = self.slope + dt * self.rate;
        self.slope = slope.clamp(-MAX_TILT, MAX_TILT);
        if slope != self.slope {
            self.rate = 0.;
        }
    }

    /// Places the surface so its area below the wave stays constant as the chamber turns and deforms.
    pub fn surface(self, outline: &[RimPoint; OUTLINE_POINTS], fraction: f32) -> LiquidSurface {
        let (mut x0, mut x1, mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
        for p in outline {
            x0 = x0.min(p.at[0]);
            x1 = x1.max(p.at[0]);
            y0 = y0.min(p.at[1]);
            y1 = y1.max(p.at[1]);
        }
        let half_width_px = ((x1 - x0) * 0.5).max(0.5);
        let mut surface = LiquidSurface {
            x_px: (x0 + x1) * 0.5,
            level_px: y1 + 1.,
            half_width_px,
            slope: self.slope,
            bow_px: half_width_px * (0.05 * self.rate).clamp(-0.19, 0.19),
        };
        if fraction >= 1. {
            surface.slope = 0.;
            surface.bow_px = 0.;
            return surface;
        }
        surface.level_px = 0.;
        let columns: [(f32, f32); COLUMNS] = std::array::from_fn(|c| {
            let x = x0 + (c as f32 + 0.5) * (x1 - x0) / COLUMNS as f32;
            let mut low = f32::INFINITY;
            let mut high = f32::NEG_INFINITY;
            for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                let [u, v] = a.at;
                let [p, q] = b.at;
                if (u <= x && x < p) || (p <= x && x < u) {
                    let y = v + (q - v) * (x - u) / (p - u);
                    low = low.min(y);
                    high = high.max(y);
                }
            }
            if low <= high { (low - surface.at(x), high - low) } else { (0., 0.) }
        });
        let target = fraction.clamp(0., 1.) * columns.iter().map(|&(_, height)| height).sum::<f32>();
        let mut lo = y0 - 2. * half_width_px;
        let mut hi = y1 + 2. * half_width_px;
        for _ in 0..LEVEL_STEPS {
            let at = (lo + hi) * 0.5;
            let wet = columns.iter().map(|&(bed, height)| (at - bed).clamp(0., height)).sum::<f32>();
            if wet < target {
                lo = at;
            } else {
                hi = at;
            }
        }
        surface.level_px = (lo + hi) * 0.5;
        surface
    }

    pub fn record(self) -> [f32; 4] {
        [self.slope, self.rate, self.acceleration[0], self.acceleration[1]]
    }

    pub fn restore([slope, rate, x, y]: [f32; 4]) -> Self {
        if [slope, rate, x, y].iter().all(|v| v.is_finite()) && x.abs().max(y.abs()) < 1000. {
            Self { slope: slope.clamp(-MAX_TILT, MAX_TILT), rate: rate.clamp(-MAX_RATE, MAX_RATE), acceleration: [x, y] }
        } else {
            Self::default()
        }
    }
}
