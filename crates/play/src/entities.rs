//! Continuous sandbox entities, stepped on the game tick against terrain cells (ADR 0125).

mod terrain;

use jp_base::dmath;
use serde::Deserialize;

use terrain::Terrain;

#[derive(Clone, Copy)]
pub enum Kind {
    Blob,
}

pub const LIMIT: usize = 8;

/// The entity's identity, pose and velocity belong to the game. The viewer stamps a contact proxy from this pose.
pub struct Entity {
    pub kind: Kind,
    pub centre_px: [f32; 2],
    pub velocity_m_s: [f32; 2],
    pub angle_rad: f32,
    pub squash: f32,
    pub grounded: bool,
    spin_rad_s: f32,
    face: f32,
    hop_in_s: f32,
}

#[derive(Deserialize)]
pub struct EntitiesSpec {
    pub blob: BlobSpec,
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

impl BlobSpec {
    fn radius_m(self, space: Space) -> f32 {
        self.radius_m * space.scale
    }

    pub fn radius_px(self, space: Space) -> f32 {
        self.radius_m(space) / space.pixel_m
    }

    pub fn mass_kg(self, space: Space) -> f32 {
        4.0 / 3.0 * core::f32::consts::PI * self.radius_m(space).powi(3) * self.density_kg_m3
    }

    pub fn max_speed(self, space: Space) -> f32 {
        self.max_speed_m_s * dmath::sqrt(space.scale)
    }
}

impl Entity {
    pub fn spawn(kind: Kind, centre_px: [f32; 2], spec: BlobSpec, space: Space, solid: impl Fn(i32, i32) -> bool) -> Option<Self> {
        let [x, y] = centre_px;
        if !x.is_finite()
            || !y.is_finite()
            || solid(x.floor() as i32, y.floor() as i32)
            || Terrain::new(spec.radius_px(space), &solid).contact(centre_px).is_some()
        {
            return None;
        }
        Some(Self {
            kind,
            centre_px,
            velocity_m_s: [0.0; 2],
            angle_rad: 0.0,
            squash: 0.0,
            grounded: false,
            spin_rad_s: 0.0,
            face: 1.0,
            hop_in_s: spec.hop_period_s,
        })
    }

    pub fn step(&mut self, spec: BlobSpec, space: Space, impulse_ns: [f32; 2], brush: Option<Brush>, solid: impl Fn(i32, i32) -> bool) {
        let terrain = Terrain::new(spec.radius_px(space), &solid);
        let dt = space.dt_s;
        self.squash *= dmath::exp(-core::f32::consts::LN_2 * dt / spec.squash_half_life_s);
        let mass = spec.mass_kg(space);
        let max_speed = spec.max_speed(space).min(terrain::SWEEP_REACH_PX * space.pixel_m / dt);
        if impulse_ns.iter().all(|v| v.is_finite()) {
            let scale = impulse_ns[0].hypot(impulse_ns[1]) / (mass * max_speed);
            for (v, j) in self.velocity_m_s.iter_mut().zip(impulse_ns) {
                *v += j / scale.max(1.0) / mass;
            }
        }
        if let Some(brush) = brush {
            self.push(brush, spec, space);
        }
        self.hop(spec, space, &terrain);
        self.velocity_m_s[1] -= space.gravity_m_s2 * dt;
        let speed = self.velocity_m_s[0].hypot(self.velocity_m_s[1]);
        if speed > max_speed {
            self.velocity_m_s = self.velocity_m_s.map(|v| v * (max_speed / speed));
        }
        terrain.advance(self, spec, space);
        self.angle_rad = (self.angle_rad + self.spin_rad_s * dt) % core::f32::consts::TAU;
    }

    fn hop(&mut self, spec: BlobSpec, space: Space, terrain: &Terrain<'_>) {
        self.hop_in_s = (self.hop_in_s - space.dt_s).max(0.0);
        if self.hop_in_s > 0.0 || space.gravity_m_s2 <= 0.0 || !self.grounded || !terrain.has_support(self.centre_px) {
            return;
        }
        let [x, y] = self.centre_px;
        let r = terrain.radius;
        if terrain.contact([x + self.face * r, y + r * 0.5]).is_some() {
            self.face = -self.face;
        }
        let radius_m = spec.radius_m(space);
        let up = dmath::sqrt(2.0 * space.gravity_m_s2 * radius_m * spec.hop_height_radii);
        let flight_s = 2.0 * up / space.gravity_m_s2;
        self.velocity_m_s[0] += self.face * radius_m * spec.hop_run_radii / flight_s;
        self.velocity_m_s[1] += up;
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
        self.squash = self.squash.max(weight * spec.squash_limit);
    }
}
