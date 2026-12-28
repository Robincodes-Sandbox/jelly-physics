//! Continuous sandbox entities, stepped on the game tick against terrain cells (ADR 0125).

mod contacts;
mod shape;
mod terrain;
mod thermal;

pub use contacts::{BodyStep, step_cast, step_cast_with_reactions};
pub use shape::Shape;
pub use terrain::{Reaction, RigidSurface, Surface};
pub use thermal::{Skin, SkinSpec};

use jp_base::dmath;
use serde::Deserialize;

use terrain::Terrain;

#[derive(Clone, Copy)]
pub enum Kind {
    Blob,
}

pub const LIMIT: usize = 8;

/// The entity's identity, pose and velocity belong to the game. The viewer stamps a contact proxy from this pose.
#[derive(Clone)]
pub struct Entity {
    pub kind: Kind,
    pub centre_px: [f32; 2],
    pub velocity_m_s: [f32; 2],
    pub angle_rad: f32,
    pub squash: f32,
    /// Direction out of the contact that compressed the skin.
    pub squash_normal: [f32; 2],
    pub grounded: bool,
    pub spin_rad_s: f32,
    pub swimming: bool,
    pub buried: bool,
    face: f32,
    hop_in_s: f32,
    submerged_s: f32,
}

#[derive(Deserialize)]
pub struct EntitiesSpec {
    pub blob: BlobSpec,
    pub skin: SkinSpec,
    pub personality: [Personality; 4],
    pub colours: [[u8; 3]; 6],
    pub sizes: [f32; 3],
}

#[derive(Clone, Copy, Deserialize)]
pub struct BlobSpec {
    radius_m: f32,
    density_kg_m3: f32,
    restitution: f32,
    friction: f32,
    rolling_drag_per_s: f32,
    hop_period_s: f32,
    hop_height_radii: f32,
    hop_run_radii: f32,
    push_accel_m_s2: f32,
    max_speed_m_s: f32,
    squash_half_life_s: f32,
    squash_limit: f32,
    swim_speed_m_s: f32,
    swim_accel_m_s2: f32,
    swim_min_immersion: f32,
    crouch_s: f32,
    swim_start_immersion: f32,
    swim_stop_immersion: f32,
    swim_delay_s: f32,
    #[serde(skip)]
    social: f32,
    #[serde(skip)]
    shape: Shape,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Personality {
    density_scale: f32,
    bounce_scale: f32,
    hop_height_scale: f32,
    hop_period_scale: f32,
    /// Positive seeks neighbours and negative gives them room. Zero favours its own heading.
    social: f32,
}

impl EntitiesSpec {
    pub fn builtin() -> Result<Self, toml::de::Error> {
        toml::from_str(include_str!("../../../data/entities.toml"))
    }
}

#[derive(Clone, Copy)]
pub struct Space {
    pub pixel_m: f32,
    pub scale: f32,
    pub gravity_m_s2: f32,
    pub dt_s: f32,
}

#[derive(Clone, Copy)]
pub struct Brush {
    pub centre_px: [f32; 2],
    pub radius_px: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Loads {
    pub impulse_ns: [f32; 2],
    pub angular_impulse_n_m_s: f32,
    pub brush: Option<Brush>,
    pub immersion: f32,
    pub burning: bool,
}

impl BlobSpec {
    pub fn varied(self, size: f32, personality: Personality) -> Self {
        Self {
            radius_m: self.radius_m * size,
            density_kg_m3: self.density_kg_m3 * personality.density_scale,
            restitution: (self.restitution * personality.bounce_scale).min(0.9),
            hop_height_radii: self.hop_height_radii * personality.hop_height_scale,
            hop_period_s: self.hop_period_s * personality.hop_period_scale,
            social: personality.social,
            ..self
        }
    }

    /// Relative gel pressure. Rebound and recovery rate follow the square root of stiffness.
    /// Limit the flattened radius and keep restitution below one for repeated contacts.
    pub fn pressurized(self, pressure: f32) -> Option<Self> {
        if !(0.1825..=2.5).contains(&pressure) {
            return None;
        }
        let rate = dmath::sqrt(pressure);
        Some(Self {
            restitution: (self.restitution * rate).min(0.9),
            squash_half_life_s: self.squash_half_life_s / rate,
            squash_limit: (self.squash_limit / rate).min(0.4),
            ..self
        })
    }

    pub fn with_shape(self, shape: Shape) -> Self {
        Self { shape, ..self }
    }

    pub fn shape(self) -> Shape {
        self.shape
    }

    pub fn density(self) -> f32 {
        self.density_kg_m3
    }

    pub fn bounce(self) -> f32 {
        self.restitution
    }

    pub fn social(self) -> f32 {
        self.social
    }

    pub fn hop_height(self) -> f32 {
        self.hop_height_radii
    }

    pub fn radius_m(self, space: Space) -> f32 {
        self.radius_m * space.scale
    }

    pub fn radius_px(self, space: Space) -> f32 {
        self.radius_m(space) / space.pixel_m
    }

    /// The solver exchanges momentum per slice one simulation pixel thick.
    pub fn mass_kg(self, space: Space) -> f32 {
        self.shape.area_per_r2() * self.radius_m(space).powi(2) * space.pixel_m * self.density_kg_m3
    }

    pub fn inertia_kg_m2(self, space: Space) -> f32 {
        self.mass_kg(space) * self.radius_m(space).powi(2) * self.shape.inertia_per_mr2()
    }

    fn hop_speed(self, space: Space) -> f32 {
        dmath::sqrt(2.0 * space.gravity_m_s2 * self.radius_m(space) * self.hop_height_radii)
    }

    pub fn max_speed(self, space: Space) -> f32 {
        self.max_speed_m_s * dmath::sqrt(space.scale)
    }
}

impl Entity {
    pub fn spawn(kind: Kind, centre_px: [f32; 2], spec: BlobSpec, space: Space, surface: impl Fn(i32, i32) -> Option<Surface>) -> Option<Self> {
        let [x, y] = centre_px;
        if !x.is_finite()
            || !y.is_finite()
            || surface(x.floor() as i32, y.floor() as i32).is_some()
            || Terrain::new(spec, space, 0.0, &surface).contact(centre_px).is_some()
        {
            return None;
        }
        Some(Self {
            kind,
            centre_px,
            velocity_m_s: [0.0; 2],
            angle_rad: 0.0,
            squash: 0.0,
            squash_normal: [0.0, 1.0],
            grounded: false,
            spin_rad_s: 0.0,
            swimming: false,
            buried: false,
            face: 1.0,
            hop_in_s: spec.hop_period_s,
            submerged_s: 0.0,
        })
    }

    pub fn step(&mut self, spec: BlobSpec, space: Space, loads: Loads, surface: impl Fn(i32, i32) -> Option<Surface>) {
        step_cast(&mut [Some(BodyStep { entity: self, spec, loads })], space, surface);
    }

    fn prepare(&mut self, spec: BlobSpec, space: Space, loads: Loads, terrain: &Terrain<'_>) {
        let dt = space.dt_s;
        self.hop_in_s = (self.hop_in_s - dt).max(0.0);
        self.squash *= dmath::exp(-core::f32::consts::LN_2 * dt / spec.squash_half_life_s);
        let mass = spec.mass_kg(space);
        let impulse_ns = loads.impulse_ns;
        let max_speed = spec.max_speed(space).min(terrain::SWEEP_REACH_PX * space.pixel_m / dt);
        if impulse_ns.iter().all(|v| v.is_finite()) {
            let scale = impulse_ns[0].hypot(impulse_ns[1]) / (mass * max_speed);
            for (v, j) in self.velocity_m_s.iter_mut().zip(impulse_ns) {
                *v += j / scale.max(1.0) / mass;
            }
        }
        let spin_limit = max_speed / spec.radius_m(space);
        if loads.angular_impulse_n_m_s.is_finite() {
            self.spin_rad_s = (self.spin_rad_s + loads.angular_impulse_n_m_s / spec.inertia_kg_m2(space)).clamp(-spin_limit, spin_limit);
        }
        if let Some(brush) = loads.brush {
            self.push(brush, spec, space);
        }
        let force_x = impulse_ns[0] / mass;
        if force_x.abs() > 2.0 * space.gravity_m_s2 * dt {
            self.face = force_x.signum();
            self.hop_in_s = self.hop_in_s.min(spec.hop_period_s / 4.0);
        }
        if loads.burning {
            self.hop_in_s = self.hop_in_s.min(spec.hop_period_s / 3.0);
        }
        // Wait through a passing wave before starting a stroke. A wet blob on the bed can push off right away.
        if loads.immersion >= spec.swim_start_immersion {
            self.submerged_s = (self.submerged_s + dt).min(spec.swim_delay_s);
        } else {
            self.submerged_s = 0.0;
        }
        self.swimming = (self.swimming && loads.immersion >= spec.swim_stop_immersion)
            || (self.grounded && loads.immersion >= spec.swim_min_immersion)
            || (self.submerged_s >= spec.swim_delay_s && loads.immersion >= spec.swim_start_immersion);
        if self.swimming {
            self.swim(spec, space, terrain, loads.immersion);
        } else {
            self.hop(spec, space, terrain);
        }
        self.velocity_m_s[1] -= space.gravity_m_s2 * dt;
        self.bound_speed(max_speed);
        self.grounded = false;
    }

    fn bound_speed(&mut self, max_speed: f32) {
        let speed = self.velocity_m_s[0].hypot(self.velocity_m_s[1]);
        if speed > max_speed {
            self.velocity_m_s = self.velocity_m_s.map(|v| v * (max_speed / speed));
        }
    }

    fn finish(&mut self, spec: BlobSpec, space: Space, terrain: &Terrain<'_>) {
        self.grounded |= self.velocity_m_s[1] <= 0.0 && terrain.support(self.centre_px).is_some();
        if self.grounded {
            let drag = dmath::exp(-spec.rolling_drag_per_s * space.dt_s);
            self.velocity_m_s[0] *= drag;
            self.spin_rad_s *= drag;
        }
        let spin_limit = spec.max_speed(space) / spec.radius_m(space);
        self.spin_rad_s = self.spin_rad_s.clamp(-spin_limit, spin_limit);
        if spec.shape == Shape::Circle {
            self.angle_rad = (self.angle_rad + self.spin_rad_s * space.dt_s) % core::f32::consts::TAU;
        }
    }

    fn swim(&mut self, spec: BlobSpec, space: Space, terrain: &Terrain<'_>, immersion: f32) {
        // Steer toward the surface. When the route is obstructed, search above and to either side first.
        let [x, y] = self.centre_px;
        let r = terrain.radius;
        let directions = [[0.0, 1.0], [self.face * 0.8, 0.6], [-self.face * 0.8, 0.6], [self.face, 0.0], [-self.face, 0.0]];
        let Some(dir) = directions.into_iter().find(|[dx, dy]| terrain.contact([x + dx * r, y + dy * r]).is_none()) else { return };
        if dir[0] != 0.0 {
            self.face = dir[0].signum();
        }
        // A blob pressed against the bed can push off it before it has water under its skin.
        self.hop_in_s = self.hop_in_s.min(spec.hop_period_s / 3.0);
        if self.grounded && dir[1] > 0.5 && self.hop_in_s == 0.0 && terrain.support(self.centre_px).is_some() {
            self.velocity_m_s[1] += spec.hop_speed(space);
            self.hop_in_s = spec.hop_period_s / 3.0;
            self.grounded = false;
        }
        let speed = spec.swim_speed_m_s * dmath::sqrt(space.scale);
        let desired = [dir[0] * speed - self.velocity_m_s[0], dir[1] * speed - self.velocity_m_s[1]];
        let change = (spec.swim_accel_m_s2 * immersion * space.dt_s / desired[0].hypot(desired[1]).max(f32::EPSILON)).min(1.0);
        for (v, dv) in self.velocity_m_s.iter_mut().zip(desired) {
            *v += change * dv;
        }
    }

    fn compress(&mut self, amount: f32, normal: [f32; 2]) {
        if amount >= self.squash {
            self.squash = amount;
            self.squash_normal = normal;
        }
    }

    fn hop(&mut self, spec: BlobSpec, space: Space, terrain: &Terrain<'_>) {
        if space.gravity_m_s2 <= 0.0 || !self.grounded || self.hop_in_s > spec.crouch_s {
            return;
        }
        let Some(support) = terrain.support(self.centre_px) else { return };
        let [nx, ny] = support.normal;
        if self.hop_in_s > 0.0 {
            let compression = 1.0 - self.hop_in_s / spec.crouch_s;
            self.compress(compression * spec.squash_limit * 0.8, support.normal);
            return;
        }
        let [x, y] = self.centre_px;
        let r = terrain.radius;
        if terrain.contact([x + self.face * r, y + r * 0.5]).is_some() {
            self.face = -self.face;
        }
        // A yielding bed absorbs some of the take-off work. Even loose snow can support a small push.
        let up = spec.hop_speed(space) * (0.55 + 0.45 * dmath::sqrt(support.surface.bounce));
        let flight_s = 2.0 * up / space.gravity_m_s2;
        let roll = self.face * spec.radius_m(space) * spec.hop_run_radii / flight_s;
        self.velocity_m_s[0] += nx * up + ny * roll;
        self.velocity_m_s[1] += ny * up - nx * roll;
        self.hop_in_s = spec.hop_period_s;
        self.grounded = false;
    }

    fn push(&mut self, brush: Brush, spec: BlobSpec, space: Space) {
        let [x, y] = self.centre_px;
        let d = [x - brush.centre_px[0], y - brush.centre_px[1]];
        let range = brush.radius_px + spec.radius_px(space);
        let distance = d[0].hypot(d[1]);
        if !distance.is_finite() || distance >= range {
            return;
        }
        let dir = if distance < f32::EPSILON { [0.0, 1.0] } else { d.map(|p| p / distance) };
        let weight = 1.0 - distance / range;
        for (v, n) in self.velocity_m_s.iter_mut().zip(dir) {
            *v += n * weight * spec.push_accel_m_s2 * space.dt_s;
        }
        self.compress(weight * spec.squash_limit, dir);
    }
}
