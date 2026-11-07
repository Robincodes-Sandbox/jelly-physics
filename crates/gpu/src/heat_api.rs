//! Public matter heat adapters, kept below the heat pass.
use super::*;

/// The heat and the air read from the solver, and its tools.
impl crate::GpuMatter {
    /// Kilograms a mass unit of vapour is, the grain `State::w` and `boiled_kg` count in (pixel-game-4#198's mass check).
    pub fn mass_unit_kg(&self) -> f32 {
        self.heat.air.scale.unit_kg
    }

    /// The air's totals (ADR 0052); waits on the device.
    pub fn air(&self) -> Result<air::AirReading, String> {
        self.heat.air.read(&self.gpu, self.heat.heat_unit, self.heat.air_c())
    }

    /// The air cell by cell (ADR 0052), for measuring and drawing its look; waits on the device.
    pub fn air_field(&self) -> Result<air::AirField, String> {
        self.heat.air.field(&self.gpu, self.heat.heat_unit, self.heat.air_c(), self.p.s)
    }

    /// The heat tool for the next tick (ADR 0048): centre x, y and radius m, `sign` 1 heating and -1 cooling.
    pub fn warm(&mut self, x_m: f32, y_m: f32, radius_m: f32, sign: f32) {
        self.heat.warm(x_m, y_m, radius_m, sign);
    }

    /// The tool's fluxes as shares of the high one, then the default's index (heat.rs `tool_levels`).
    pub fn tool_levels(&self) -> [f32; 5] {
        self.heat.tool_levels()
    }

    /// An igniter's pilot flame for the next tick (#154): the air within `radius_m` of (x, y) m held at its temperature.
    pub fn pilot(&mut self, x_m: f32, y_m: f32, radius_m: f32) {
        self.heat.pilot(x_m, y_m, radius_m);
    }

    /// The fire brush for the next tick (ADR 0074): fire pixels lit within `radius_m` of (x, y) m.
    pub fn light(&mut self, x_m: f32, y_m: f32, radius_m: f32) {
        self.heat.light(x_m, y_m, radius_m);
    }

    /// A laser ray's stop on loose matter for the next tick (heat.rs `Heat::beam`).
    pub fn beam(&mut self, x_m: f32, y_m: f32, u: [f32; 2], heat_j: f32) {
        self.heat.beam(x_m, y_m, u, heat_j);
    }

    /// The laser's heat the matter took since the last call, J; the tally restarts.
    pub fn take_beam_j(&mut self) -> f64 {
        std::mem::take(&mut self.heat.beam_j)
    }

    /// Fire and smoke pixels alive at the last tick (ADR 0074).
    pub fn gas_px(&self) -> [u32; 2] {
        self.heat.gas_px
    }

    /// Whether there is air over the matter (ADR 0052).
    pub fn air_on(&self) -> bool {
        self.heat.on && self.heat.air.scale.on
    }

    /// Heat the matter gave up in the last tick, J (ADR 0045): to the air, to the surroundings, and as latent heat, less
    /// what the heat tool put in.
    pub fn heat_to_air_j(&self) -> f64 {
        self.heat.to_air_j
    }

    /// Off-slice pool fuel kg, extra thermal J, and total thermal input J to air this tick (#154).
    pub fn column_sources(&self) -> [f64; 3] {
        self.heat.column_sources
    }

    /// Vapour boiled off the matter in the last tick, kg: fuel, steam (ADR 0052).
    pub fn boiled_kg(&self) -> [f64; 2] {
        self.heat.boiled_kg
    }

    /// Heat the temperature guard took since the last read, J: hot end removed (positive), cold end added (negative)
    /// (ADR 0087).
    pub fn heat_clamp_j(&self) -> [f64; 2] {
        self.heat.clamp_j
    }

    /// Energy the change of form's mass bookkeeping moved since the last read, J (pixel-game-4#149).
    pub fn heat_mass_j(&self) -> f64 {
        self.heat.mass_j
    }

    /// Reads the heat pass's tallies of the last tick (`heat_to_air_j`, `boiled_kg`, `heat_clamp_j`); waits on the
    /// device. The stepping path does this each tick; the live path only when asked.
    pub fn collect_heat(&mut self) -> Result<(), String> {
        self.heat.collect(&self.gpu)
    }

    /// Drops the particles that boiled away (heat.wgsl puts them below the box, ADR 0052) from the solver and from
    /// `world`, whose particles were just read back; the rest keep the units they have already boiled. The live view
    /// does this on the GPU (`live/pour.rs`); this is the harness's, a readback a tick.
    pub fn drop_gone(&mut self, world: &mut World) -> Result<(), String> {
        let np = (self.p.np as usize).min(world.particles.len());
        // Below the world, or past the overhead band's ceiling (ADR 0078), where g2p leaves it at rest.
        let ceil = self.p.ceil;
        let stays = |y: f32| (0.0..=ceil).contains(&y);
        if world.particles.y_m.iter().take(np).all(|&y| stays(y)) {
            return Ok(());
        }
        let bytes = self.gpu.read(&self.heat.state, STATE_BYTES * np as u64)?;
        let states: &[State] = bytemuck::try_cast_slice(&bytes).map_err(|e| format!("{e}"))?;
        let kept: Vec<State> = states.iter().zip(&world.particles.y_m).filter(|(_, y)| stays(**y)).map(|(q, _)| *q).collect();
        world.particles.retain(|p, k| stays(p.y_m[k]));
        self.upload(world)?;
        self.heat.upload(&self.gpu.queue, &kept);
        Ok(())
    }
}
