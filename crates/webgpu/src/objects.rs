//! Versioned object snapshots; simulation and mask ownership stay in Rust.
use crate::GpuView;
use jp_play::object::Motion;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    pub fn objects(&self) -> String {
        let samples: Vec<_> = self.play.flight.object_samples.iter().map(|r| format!(
            r#"{{"id":{},"at_px":[{},{}],"velocity_m_s":[{},{}],"angle_rad":{},"spin_rad_s":{},"mass_units":"{}","coupled":{},"age_s":{},"contact_s":{},"fuse_s":{},"filler_k":{},"sweep_exhausted":{},"handovers":{},"terminal":{},"captured":{},"shear_loss_j":{},"film_exhausted":{}}}"#,
            r.id, r.at_px[0], r.at_px[1], r.velocity_m_s[0], r.velocity_m_s[1], r.angle_rad, r.spin_rad_s,
            r.mass_units, r.coupled, r.age_s, r.contact_s, r.fuse_s, r.filler_k, r.sweep_exhausted, r.handovers, r.terminal,
            r.captured, r.shear_loss_j, r.film_exhausted
        )).collect();
        let shapes: Vec<_> = self
            .play
            .flight
            .nades
            .iter()
            .filter_map(|n| {
                let p = n.object.as_ref()?;
                let (mask, coupled) = match &p.motion {
                    Motion::Flight(mask) => (mask, false),
                    Motion::Coupled(id) => (&self.sim.bodies.get(*id)?.0.mask, true),
                };
                let pose = p.pose(n, self.sim.settings.pixel_size_m);
                let s = self.sim.settings.pixel_size_m;
                let cells: Vec<_> = mask.material.iter().map(u16::to_string).collect();
                Some(format!(
                    r#"{{"id":{},"x":{},"y":{},"angle":{},"w":{},"h":{},"cells":[{}],"coupled":{},"armed":{},"fuse":{},"full_fuse":{}}}"#,
                    n.id,
                    pose.x_m / s,
                    pose.y_m / s,
                    p.angle_rad,
                    mask.w,
                    mask.h,
                    cells.join(","),
                    coupled,
                    n.armed,
                    n.fuse_s,
                    self.play.guns[n.gun].fuse_s.unwrap_or(0.0)
                ))
            })
            .collect();
        let pending: f64 = self.sensed.replies.values().map(|r| f64::from(r.reply[0])).sum();
        format!(
            r#"{{"version":1,"source_units":"{}","owned_units":"{}","burst_outflow_units":"{}","round_retired_units":"{}","lodged_units":"{}","retired_units":"{}","burst_units":"{}","exhaust_units":"{}","refused":{},"pending_heat_j":{},"retired_heat_j":{},"rows":[{}],"shapes":[{}]}}"#,
            self.play.flight.source_units,
            self.play.flight.owned_units(),
            self.play.flight.burst_outflow_units,
            self.play.flight.round_retired_units,
            self.play.flight.lodged_units,
            self.play.flight.retired_units,
            self.play.flight.burst_units,
            self.play.flight.exhaust_units,
            self.play.flight.refused_objects,
            pending,
            self.sensed.retired_heat_j,
            samples.join(","),
            shapes.join(",")
        )
    }
}
