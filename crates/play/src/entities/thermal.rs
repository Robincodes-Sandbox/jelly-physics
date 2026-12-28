//! A finite combustible skin on the blob. Exchange remains separate from the core's mass and motion.

use super::{BlobSpec, Space};
use serde::Deserialize;

const AMBIENT_K: f32 = 293.15;
const KELVIN_PER_CELSIUS_ZERO: f32 = 273.15;

#[derive(Clone, Copy, Deserialize)]
pub struct SkinSpec {
    thickness_m: f32,
    specific_heat_j_kg_k: f32,
    contact_w_m2_k: f32,
    ignition_c: f32,
    quench_c: f32,
    air_min_share: f32,
    fuel_s: f32,
}

#[derive(Clone)]
pub struct Skin {
    pub temperature_k: f32,
    pub burning: bool,
    pub fuel_s: f32,
}

impl SkinSpec {
    pub fn surface_m2(self, blob: BlobSpec, space: Space) -> f32 {
        core::f32::consts::TAU * blob.radius_m(space) * space.pixel_m
    }

    pub fn capacity_j_k(self, blob: BlobSpec, space: Space) -> f32 {
        let skin_mass = self.surface_m2(blob, space) * self.thickness_m * space.scale * blob.density_kg_m3;
        skin_mass * self.specific_heat_j_kg_k
    }

    pub fn conductance_w_k(self, blob: BlobSpec, space: Space) -> f32 {
        self.surface_m2(blob, space) * self.contact_w_m2_k / space.scale
    }
}

impl Skin {
    pub fn new(spec: SkinSpec) -> Self {
        Self { temperature_k: AMBIENT_K, burning: false, fuel_s: spec.fuel_s }
    }

    pub fn fuel_used(&self, spec: SkinSpec) -> f32 {
        1.0 - self.fuel_s / spec.fuel_s
    }

    pub fn exchange(&mut self, heat_j: f32, capacity_j_k: f32) {
        if heat_j.is_finite() {
            self.temperature_k = (self.temperature_k + heat_j / capacity_j_k).max(0.0);
        }
    }

    pub fn ignite(&mut self, spec: SkinSpec, immersion: f32) {
        if immersion <= 1.0 - spec.air_min_share && self.fuel_s > 0.0 {
            self.temperature_k = self.temperature_k.max(spec.ignition_c + KELVIN_PER_CELSIUS_ZERO);
            self.burning = true;
        }
    }

    pub fn step(&mut self, spec: SkinSpec, immersion: f32, dt_s: f32) {
        let air = 1.0 - immersion;
        let threshold = if self.burning { spec.quench_c } else { spec.ignition_c } + KELVIN_PER_CELSIUS_ZERO;
        self.burning = air >= spec.air_min_share && self.fuel_s > 0.0 && self.temperature_k >= threshold;
        if self.burning {
            self.fuel_s = (self.fuel_s - air * dt_s).max(0.0);
            // Reaction heat holds the burning coating at least at its ignition point until its fuel runs out.
            self.temperature_k = self.temperature_k.max(spec.ignition_c + KELVIN_PER_CELSIUS_ZERO);
        }
    }
}
