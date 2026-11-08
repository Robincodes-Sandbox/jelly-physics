//! The figure at a toy factor (ADR 0107): drawn with the vehicles, its real size at x10 and below it smaller by
//! `b = k / 10`, taken by the laws the tank's spec and the guns use: lengths b, masses b³, speeds and times √b, forces
//! b³, torques b⁴. Gravity and the materials are the world's, so a smaller figure walks, jumps and falls as the
//! adult would filmed at that scale: the jump's apex is b of the adult's, its time √b.
//!
//! The player's input timings (coyote, buffer) are the player's, not the figure's, and keep their length.

use crate::Character;

impl Character {
    /// The figure at factor `b`, 0 to 1 (1 the adult). Errs for a factor that is not finite and above zero.
    pub fn at_scale(&self, b: f32) -> Result<Character, String> {
        if !(b.is_finite() && b > 0.0) {
            return Err(format!("character: scale {b} must be finite and above zero"));
        }
        if b == 1.0 {
            return Ok(self.clone());
        }
        let (len, mass, time) = (b, b * b * b, b.sqrt());
        let (speed, force, torque) = (time, mass, mass * b);
        let mut c = self.clone();
        let sk = &mut c.skeleton;
        sk.height_m *= len;
        for s in &mut sk.segments {
            s.length_m *= len;
            s.radius_m = s.radius_m.map(|r| r * len);
            s.mass_kg *= mass;
        }
        for j in sk.joints.iter_mut().flatten() {
            j.torque_n_m *= torque;
        }
        c.eye.along_m *= len;
        c.eye.forward_m *= len;
        c.silhouette.blend_m *= len;
        let p = &mut c.controller;
        for v in [&mut p.width_m, &mut p.height_m, &mut p.crouch_height_m, &mut p.step_m, &mut p.slope_window_m] {
            *v *= len;
        }
        for v in [&mut p.walk_m_s, &mut p.run_m_s, &mut p.crouch_m_s] {
            *v *= speed;
        }
        p.drive_n *= force;
        p.leg_n *= force;
        p.drive_tau_s *= time;
        p.push_s *= time;
        let f = &mut c.figure;
        for v in [&mut f.stride_m, &mut f.lift_m, &mut f.step_reach_m] {
            *v *= len;
        }
        for v in [&mut f.still_m_s, &mut f.knock_max_m_s, &mut f.down_still_m_s, &mut f.hurt_m_s, &mut f.lethal_m_s] {
            *v *= speed;
        }
        for v in [&mut f.gait_tau_s, &mut f.down_still_s, &mut f.getup_s, &mut f.push_tau_s] {
            *v *= time;
        }
        f.aim_slew_rad_s /= time;
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use crate::Character;

    #[test]
    fn a_quarter_scale_figure_keeps_its_proportions_and_takes_mass_by_the_cube() {
        let adult = Character::builtin().expect("builtin");
        let toy = adult.at_scale(0.25).expect("scaled");
        assert!((toy.skeleton.height_m - 0.4375).abs() < 1e-5);
        let ratio = toy.skeleton.mass_kg() / adult.skeleton.mass_kg();
        assert!((ratio - 0.25f32.powi(3)).abs() < 1e-6, "mass ratio {ratio}");
        // The jump's speed J / m goes by sqrt b, its apex v^2 / 2g by b.
        let v = |c: &Character| c.controller.leg_n * c.controller.push_s / c.skeleton.mass_kg();
        assert!((v(&toy) / v(&adult) - 0.5).abs() < 1e-4);
        // The walk's Froude number v^2 / g L is kept.
        let fr = |c: &Character| c.controller.walk_m_s.powi(2) / c.skeleton.height_m;
        assert!((fr(&toy) / fr(&adult) - 1.0).abs() < 1e-4);
        assert_eq!(toy.controller.coyote_s, adult.controller.coyote_s);
    }

    #[test]
    fn a_factor_that_is_not_finite_and_positive_is_refused() {
        let adult = Character::builtin().expect("builtin");
        assert!(adult.at_scale(0.0).is_err());
        assert!(adult.at_scale(f32::NAN).is_err());
    }
}
