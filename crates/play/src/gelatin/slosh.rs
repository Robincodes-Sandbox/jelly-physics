//! The damped internal flow of the sealed chamber (ADR 0130).
use super::{OUTLINE_POINTS, Point, RimPoint};
use jp_base::dmath;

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
pub struct LiquidFlow {
    pub x_px: f32,
    pub top_px: f32,
    pub half_width_px: f32,
    pub slope: f32,
    pub bow_px: f32,
}

impl Slosh {
    /// The chamber's acceleration, spin and liquid's kinematic viscosity drive and damp the internal motion.
    pub fn step(&mut self, dt: f32, gravity: f32, span_m: f32, viscosity_m2_s: f32, acceleration: Point, spin_rad_s: f32) {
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
        let omega_sq = (apparent_g * k).clamp(0.4, 180.);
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

    /// The renderer uses the outline for coverage and deforms only the texture with this flow.
    pub fn flow(self, outline: &[RimPoint; OUTLINE_POINTS]) -> LiquidFlow {
        let (mut x0, mut x1, mut top_px) = (f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for p in outline {
            x0 = x0.min(p.at[0]);
            x1 = x1.max(p.at[0]);
            top_px = top_px.max(p.at[1]);
        }
        let half_width_px = ((x1 - x0) * 0.5).max(0.5);
        LiquidFlow {
            x_px: (x0 + x1) * 0.5,
            top_px,
            half_width_px,
            slope: self.slope,
            bow_px: half_width_px * (0.05 * self.rate).clamp(-0.19, 0.19),
        }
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
