//! Propellant leaves rear mask cells in integer units, shifting COM/inertia without moving the casing frame.
use super::*;

#[derive(Clone, Debug)]
pub struct Fuel {
    pub total_units: u64,
    pub burnt_units: u64,
    pub cells: Vec<u32>,
}

pub fn consume(m: &impl Matter, n: &mut Nade, p: &mut Projectile, motor: &crate::rocket::Motor) -> u64 {
    let Some(fuel) = &p.fuel else { return 0 };
    let progress = ((f64::from(n.age_s) - f64::from(motor.delay_s)) / f64::from(motor.burn_s)).clamp(0.0, 1.0);
    let target = (fuel.total_units as f64 * progress).round() as u64;
    let amount = target.saturating_sub(fuel.burnt_units);
    if amount == 0 {
        return 0;
    }
    let pose = p.pose(n, m.pixel_m());
    let Motion::Flight(mask) = &p.motion else { panic!("burning motor must own flight") };
    let (kept, removed) = mask.drained(&fuel.cells, amount).expect("fuel region validated at launch");
    assert_eq!(removed.total_units(), Some(amount));
    let mass = kept.mass(m.table(), f64::from(m.pixel_m()));
    let d = [(mass.com_m[0] - p.mass.com_m[0]) as f32, (mass.com_m[1] - p.mass.com_m[1]) as f32];
    let r = [pose.cos * d[0] - pose.sin * d[1], pose.sin * d[0] + pose.cos * d[1]];
    n.x += r[0] / m.pixel_m();
    n.y += r[1] / m.pixel_m();
    n.v[0] -= p.spin_rad_s * r[1];
    n.v[1] += p.spin_rad_s * r[0];
    p.mass = mass;
    p.remaining_units -= amount;
    p.motion = Motion::Flight(kept);
    p.fuel.as_mut().expect("motor fuel").burnt_units += amount;
    amount
}
