//! A tank's footprint on loose ground (pixel-game-4#258, ADR 0119): the track's bottom run drawn into the hull's mask
//! as one flat strip along the shoe line, so the matter bears the hull, not seven road-wheel stations.
//!
//! Why the hull: the coupled solve (ADR 0042) takes each body's velocity as an unknown over its own mass. A station is
//! a light body (the slice's share of 1.9 t of road wheel, a few kg at toy scale) on a spring to the hull, and the
//! hull's weight reaches it only through rapier's joint between substeps. The grains stop the station, by its mass,
//! and the next rigid step drives it a pixel deeper under the hull's weight: the tank fell through 0.6 m of sand in
//! 0.7 s with every station carrying a tenth to a third of its share. A plate or a skid, one body with all its mass,
//! is held within Bekker's centimetres (the bearing cases). So the strip is the hull's: the stations draw only their
//! wheels, keep their rapier shoes for rock, and droop on sand under a hull the matter carries.
//!
//! The strip has no collider: rapier never sees it, so the rigid solver's tank on rock is as it was (#223). The hull's
//! mass and inertia are taken from its drawing without the strip, so they are unchanged too; the mask's pixels share
//! the same mass.
//! POTENTIAL: could become a per-pixel surface speed for the GPU, so the grains under a moving belt see it at rest and
//! the traction comes from their own friction instead of `loose_ground`'s law.

use crate::{Bodies, Pose};

/// The strip in the hull's design frame (facing +x, metres, x from the rear plate, y up from the ground under the tank
/// at rest): from the rear station's back edge to the front station's front edge, the shoe's depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Footprint {
    pub x0: f32,
    pub x1: f32,
    pub h: f32,
    /// The hull drawing's length, m: a hull facing -x is drawn from -len to 0, so its body frame starts at -len.
    pub len: f32,
}

impl Footprint {
    /// Whether the drawing's point (x, y), x in the hull frame as drawn for `facing`, is on the strip.
    pub fn contains(&self, facing: f32, x: f32, y: f32) -> bool {
        let xf = facing.signum() * x;
        (0.0..self.h).contains(&y) && (self.x0..self.x1).contains(&xf)
    }

    /// The strip's bottom edge in the hull body's frame (its mask's bottom-left corner), m, rear end first.
    fn span(&self, facing: f32) -> [f32; 2] {
        if facing < 0.0 { [self.len - self.x0, self.len - self.x1] } else { [self.x0, self.x1] }
    }

    /// The strip's bottom edge in the world for the hull at `p`, m: its two ends.
    pub fn ends(&self, p: &Pose, facing: f32) -> [[f32; 2]; 2] {
        self.span(facing).map(|bx| [p.x_m + bx * p.cos, p.y_m + bx * p.sin])
    }

    /// The middle of its bottom edge in the world, m.
    pub fn bottom_mid(&self, p: &Pose, facing: f32) -> [f32; 2] {
        let [a, b] = self.ends(p, facing);
        [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
    }

    /// The grain layer under it that takes the track's loose-ground reaction, world m [x0, y0, x1, y1]: `layer_m` deep
    /// under the lower end, to half a pixel `s` above the higher.
    pub fn under(&self, p: &Pose, facing: f32, s: f32, layer_m: f32) -> [f32; 4] {
        let [a, b] = self.ends(p, facing);
        [a[0].min(b[0]), a[1].min(b[1]) - layer_m, a[0].max(b[0]), a[1].max(b[1]) + 0.5 * s]
    }
}

impl Bodies {
    /// What the matter sees a tank's hull as: the whole slice, hull, stations and gun, since the footprint bears it
    /// all and the parts ride on the hull. Its mass, kg, its inertia about its centre of mass, kg m2, and that centre,
    /// world m. The GPU's stopping push then holds the parts' weight and its moment too; seen as the hull alone, it held
    /// only the hull's, and the parts', reaching the hull through rapier's joints after the push was solved, drove it
    /// 2 cm/s into the sand at toy scale and then turned it nose down at 0.012 rad/s. None for any other body.
    pub fn matter_mass(&self, id: u32) -> Option<(f64, f64, [f32; 2])> {
        let parts = self.matter_parts(id)?;
        let kg: f64 = parts.iter().map(|p| p.2.mass_kg).sum();
        let c = [0, 1].map(|k| (parts.iter().map(|p| p.2.mass_kg * f64::from(p.1[k])).sum::<f64>() / kg) as f32);
        let i = parts.iter().map(|(_, q, m)| m.inertia_kg_m2 + m.mass_kg * f64::from((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2))).sum();
        Some((kg, i, c))
    }

    /// The bodies a tank's hull stands for in the matter, hull first, then stations and gun: each one's id, centre of
    /// mass, world m, and mass. The matter's push moves them all as one, so no joint has to carry the support to the
    /// parts: carried through rapier's joints, their lag was corrected by moving positions, not velocities, and the
    /// tank sank 6 mm/s at toy scale with the hull reading still. None for any other body.
    pub fn matter_parts(&self, id: u32) -> Option<Vec<(u32, [f32; 2], crate::MassProps)>> {
        let v = self.vehicles.iter().find(|v| v.hull == id && v.spec.is_some())?;
        let com = |id: u32| {
            let (b, p) = self.get(id)?;
            let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            Some((id, [p.x_m + cx * p.cos - cy * p.sin, p.y_m + cx * p.sin + cy * p.cos], b.mass))
        };
        Some(std::iter::once(&id).chain(&v.stations).chain(&v.gun).filter_map(|&p| com(p)).collect())
    }

    /// The middle of a tank's footprint, world m: where the matter bears it; None for a vehicle with no track.
    pub fn footprint_at(&self, vehicle: u32) -> Option<[f32; 2]> {
        let v = self.vehicles.iter().find(|v| v.id == vehicle)?;
        let fp = crate::vehicle::footprint(v.spec?.k);
        self.get(v.hull).map(|(_, p)| fp.bottom_mid(&p, v.facing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP: Footprint = Footprint { x0: 1.25, x1: 6.15, h: 0.1, len: 7.8 };

    fn pose(x: f32, y: f32, rad: f32) -> Pose {
        Pose { x_m: x, y_m: y, cos: rad.cos(), sin: rad.sin(), vx_m_s: 0.0, vy_m_s: 0.0, spin_rad_s: 0.0, sleeping: false }
    }

    #[test]
    fn the_strip_is_the_shoe_line_mirrored_with_the_drawing() {
        assert!(FP.contains(1.0, 3.0, 0.05) && FP.contains(-1.0, -3.0, 0.05));
        assert!(!FP.contains(1.0, -3.0, 0.05) && !FP.contains(1.0, 3.0, 0.1) && !FP.contains(1.0, 1.2, 0.0));
        // The same world span either way: a -x hull's body frame starts len behind its design frame's origin.
        let p = pose(10.0, 2.0, 0.0);
        let fwd = FP.ends(&p, 1.0);
        let back = FP.ends(&pose(10.0 - FP.len, 2.0, 0.0), -1.0);
        assert_eq!(fwd, [[11.25, 2.0], [16.15, 2.0]]);
        assert!((back[0][0] - (10.0 - 1.25)).abs() < 1e-5 && (back[1][0] - (10.0 - 6.15)).abs() < 1e-5);
    }

    #[test]
    fn the_layer_under_it_follows_a_tilted_hull() {
        let p = pose(0.0, 1.0, 0.1);
        let [x0, y0, x1, y1] = FP.under(&p, 1.0, 0.15, 0.3);
        let [a, b] = FP.ends(&p, 1.0);
        assert!(x0 == a[0] && x1 == b[0] && b[1] > a[1]);
        assert!((y0 - (a[1] - 0.3)).abs() < 1e-6 && (y1 - (b[1] + 0.075)).abs() < 1e-6);
        let m = FP.bottom_mid(&p, 1.0);
        assert!((m[0] - 0.5 * (a[0] + b[0])).abs() < 1e-6);
    }
}
