//! Dissolving's readings (ADR 0053): where the salt is, read back from the solver's states.

use crate::{GpuMatter, PART_BYTES, Part, heat};

/// The salt in the box: in grains and dissolved, kg, and the exact count of its units; the most a liquid particle
/// holds, kg a kg of its water; the densest solution, kg/m3; the mean height of the dissolved salt and of the water
/// carrying any, m; salt dissolved in the last tick, kg.
#[derive(Clone, Copy, Debug, Default)]
pub struct SaltReading {
    pub grains_kg: f64,
    pub dissolved_kg: f64,
    pub units: u64,
    pub max_kg_kg: f64,
    pub densest_kg_m3: f64,
    pub salt_y_m: f64,
    pub tick_kg: f64,
}

impl GpuMatter {
    /// The salt, if any material dissolves; waits on the device.
    pub fn salt(&self) -> Result<Option<SaltReading>, String> {
        let h = &self.heat;
        if !h.on || self.p.np == 0 || !h.solute.iter().any(|&s| s) {
            return Ok(None);
        }
        let np = u64::from(self.p.np);
        let pb = self.gpu.read(&self.parts, PART_BYTES * np)?;
        let parts: &[Part] = bytemuck::try_cast_slice(&pb).map_err(|e| format!("{e}"))?;
        let sb = self.gpu.read(&h.state, heat::STATE_BYTES * np)?;
        let states: &[heat::State] = bytemuck::try_cast_slice(&sb).map_err(|e| format!("{e}"))?;
        let unit = f64::from(h.salt_unit_kg);
        let (mut grains, mut dissolved, mut max, mut densest, mut y) = (0u64, 0u64, 0.0f64, 0.0f64, 0.0f64);
        for (p, q) in parts.iter().zip(states) {
            let m = (p.m & 0xffff) as usize;
            let units = h.units.get(m).copied().unwrap_or(0);
            if p.x[1] < 0.0 || units == 0 {
                continue;
            }
            if h.solute[m] {
                grains += u64::from(units.saturating_sub(q.w));
                continue;
            }
            dissolved += u64::from(q.s);
            if q.s > 0 {
                // The water left, as heat.wgsl's `water_left` has it to the unit, ignoring what boiled.
                max = max.max(f64::from(q.s) / f64::from(units));
                densest = densest.max((1.0 + f64::from(p.d)) * f64::from(self.rho_ref));
                y += f64::from(q.s) * f64::from(p.x[1]);
            }
        }
        Ok(Some(SaltReading {
            grains_kg: grains as f64 * unit,
            dissolved_kg: dissolved as f64 * unit,
            units: grains + dissolved,
            max_kg_kg: max,
            densest_kg_m3: densest,
            salt_y_m: if dissolved > 0 { y / dissolved as f64 } else { f64::NAN },
            tick_kg: h.dissolved_kg,
        }))
    }
}
