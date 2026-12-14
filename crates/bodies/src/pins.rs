//! Pins join a mask pixel to the background, with no invisible solid support (ADR 0135).
use crate::{Bodies, Piece, machine::axle};
use rapier2d::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum JointMode {
    Fixed = 1,
    Pivot,
    Motor,
    Hammer,
    Scoop,
}

#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub mode: JointMode,
    pub local_m: [f32; 2],
    pub at_m: [f32; 2],
    pub zero: f32,
    pub drive: f32,
    pub strength: f32,
    pub heat: f32,
    pub burnt: bool,
    pub load: f32,
    pub torque_nm: f32,
    pub stroke_s: f32,
    pub strain: f32,
}

pub(crate) struct Binding {
    pin: Pin,
    anchor: Option<RigidBodyHandle>,
}
const STALL_S: f32 = 2.5;
const COOL_S: f32 = 6.;

impl Bodies {
    pub fn pins(&self) -> impl Iterator<Item = (u32, Pin)> + '_ {
        self.pins.iter().map(|(&id, b)| (id, b.pin))
    }
    pub fn pinned_fixed(&self, id: u32) -> bool {
        self.pins.get(&id).is_some_and(|b| b.pin.mode == JointMode::Fixed)
    }
    pub fn pivot_m(&self, id: u32) -> Option<[f32; 2]> {
        // Only a passive hinge has no prescribed drive impulse. Powered
        // joints keep the existing contact predictor for their stroke.
        self.pins.get(&id).filter(|b| b.pin.mode == JointMode::Pivot).map(|b| b.pin.at_m)
    }
    pub fn pin_mut(&mut self, id: u32) -> Option<&mut Pin> {
        self.pins.get_mut(&id).map(|b| &mut b.pin)
    }
    pub fn unpin(&mut self, id: u32) -> Option<Pin> {
        let b = self.pins.remove(&id)?;
        if let Some(h) = b.anchor {
            self.world.remove_body(h);
        }
        if let Some(body) = self.bodies.iter().find(|b| b.id == id)
            && let Some(rb) = self.world.bodies.get_mut(body.handle)
        {
            if b.pin.mode == JointMode::Fixed {
                rb.set_body_type(RigidBodyType::Dynamic, true);
            }
            rb.wake_up(true);
        }
        Some(b.pin)
    }
    pub(crate) fn prune_pins(&mut self) {
        if self.pins.is_empty() {
            return;
        }
        self.pins.retain(|&id, b| {
            if self.bodies.iter().any(|q| q.id == id) {
                return true;
            }
            if let Some(h) = b.anchor {
                self.world.remove_body(h);
            }
            false
        });
    }
    pub fn pin(&mut self, id: u32, local_m: [f32; 2], mode: JointMode, s: f32) -> Option<()> {
        let p = self.get(id)?.1;
        let [x, y] = local_m;
        let at_m = [p.x_m + x * p.cos - y * p.sin, p.y_m + x * p.sin + y * p.cos];
        self.bind_pin(
            id,
            Pin {
                local_m,
                at_m,
                zero: p.sin.atan2(p.cos),
                mode,
                drive: 1.,
                strength: 1.,
                heat: 0.,
                burnt: false,
                load: 0.,
                torque_nm: 0.,
                stroke_s: 0.,
                strain: 0.,
            },
            s,
        )
    }

    pub fn bind_pin(&mut self, id: u32, pin: Pin, s: f32) -> Option<()> {
        let (b, p) = self.get(id)?;
        let [x, y] = pin.local_m;
        if b.driven() || self.host_of(id).is_some() || b.mask.at((x / s).floor() as i32, (y / s).floor() as i32) == 0 {
            return None;
        }
        if ![x, y, pin.at_m[0], pin.at_m[1], pin.zero, pin.drive, pin.strength, pin.heat, pin.stroke_s, pin.strain].iter().all(|f| f.is_finite()) {
            return None;
        }
        let err = (pin.at_m[0] - p.x_m - x * p.cos + y * p.sin).hypot(pin.at_m[1] - p.y_m - x * p.sin - y * p.cos);
        if err > 4. * s || !(0.2..=3.).contains(&pin.strength) || pin.drive.abs() > 1. {
            return None;
        }
        let handle = b.handle;
        self.unpin(id);
        let anchor = if pin.mode == JointMode::Fixed {
            let rb = self.world.bodies.get_mut(handle)?;
            rb.set_linvel(Vector::new(0., 0.), true);
            rb.set_angvel(0., true);
            rb.set_body_type(RigidBodyType::Fixed, true);
            None
        } else {
            let h = self.world.insert_body(RigidBodyBuilder::fixed().translation(Vector::new(pin.at_m[0], pin.at_m[1])).rotation(p.sin.atan2(p.cos)));
            self.world.insert_impulse_joint(h, handle, axle([0.; 2], pin.local_m, None, None));
            Some(h)
        };
        self.pins.insert(id, Binding { pin, anchor });
        Some(())
    }

    pub(crate) fn reattach(&mut self, mut pin: Pin, pieces: &[(u32, Piece)], s: f32) {
        for (id, piece) in pieces {
            let [u, v] = piece.offset_px;
            let x = pin.local_m[0] - s * u as f32;
            let y = pin.local_m[1] - s * v as f32;
            if piece.mask.at((x / s).floor() as i32, (y / s).floor() as i32) != 0 {
                pin.local_m = [x, y];
                self.bind_pin(*id, pin, s);
                return;
            }
        }
    }

    /// A finite torque about a real revolute joint. The solver supplies reaction from
    /// gravity, contacts and the matter pressure solve. Resisted current heats the drive.
    pub(crate) fn drive_pins(&mut self, dt: f32, s: f32, g: f32) {
        for (&id, binding) in &mut self.pins {
            let q = &mut binding.pin;
            if matches!(q.mode, JointMode::Fixed | JointMode::Pivot) {
                continue;
            }
            let Some(b) = self.bodies.iter().find(|b| b.id == id) else { continue };
            let Some(rb) = self.world.bodies.get_mut(b.handle) else { continue };
            let [x, y] = q.local_m;
            let [dx, dy] = [b.mask.w as f32 * s, b.mask.h as f32 * s];
            let radius = x.max(dx - x).hypot(y.max(dy - y)).max(s);
            let kg = b.mass.mass_kg as f32;
            let arm = (x - b.mass.com_m[0] as f32).hypot(y - b.mass.com_m[1] as f32);
            let inertia = b.mass.inertia_kg_m2 as f32 + kg * arm * arm;
            let spin = rb.angvel();
            let speed = (g.abs() / radius).sqrt().min(6. / radius);
            let mut target = q.drive * speed * 1.5;
            let mut torque_limit = kg * g.abs() * radius * 1.18 * q.strength;
            let scoop = q.mode == JointMode::Scoop;
            if scoop {
                // Raise the loaded cup, arrest the arm, then return under power for another load.
                let angle = rb.rotation().angle() - q.zero;
                let error = if q.stroke_s > 0. { -1.13 - angle } else { -angle };
                let slew = if q.stroke_s > 0. { 3.1 } else { 0.68 };
                target = (error * 30.).clamp(-slew * speed, slew * speed) * q.drive.abs();
                target = target.clamp(-13. / radius, 13. / radius);
                torque_limit *= 4.5;
                q.stroke_s = (q.stroke_s - dt).max(0.);
            }
            let on = !q.burnt && q.drive != 0.;
            let requested = inertia * (target - spin) * if scoop { 29. } else { 13. };
            let torque = if on { requested.clamp(-torque_limit, torque_limit) } else { 0. };
            q.torque_nm = torque;
            q.load = torque.abs() / torque_limit.max(1e-8);
            let stalled = (1. - spin.abs() / speed.max(0.01)).clamp(0., 1.);
            q.heat = (q.heat + dt * (q.load * q.load * (0.1 + stalled) / STALL_S - q.heat / COOL_S)).clamp(0., 1.);
            q.burnt |= q.heat >= 1.;
            if torque != 0. {
                rb.add_torque(torque, true);
                self.forced.push(b.handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Launch, Mask};
    use jp_materials::{Settings, Table};
    #[test]
    fn only_the_pinned_fragment_stays_up() {
        let mut bodies = Bodies::default();
        let table = Table::builtin().unwrap();
        let settings = Settings::builtin().unwrap();
        let s = settings.pixel_size_m;
        let mask = Mask { w: 30, h: 4, material: vec![table.id("wood").unwrap().0; 120], seed: vec![2; 120], units: None };
        let id = bodies.add(&table, &settings, mask, 0.5, 1., Launch::default()).unwrap();
        bodies.pin(id, [27.5 * s, 1.5 * s], JointMode::Fixed, s).unwrap();
        let edit = bodies.edit(&table, &settings, id, &[24, 54, 84, 114]).unwrap();
        assert_eq!(edit.pieces.len(), 2);
        let (pinned, pin) = bodies.pins().next().unwrap();
        assert_eq!(bodies.get(pinned).unwrap().0.mask.w, 5);
        assert!((pin.local_m[0] / s - 2.5).abs() < 0.001);
        bodies.edit(&table, &settings, pinned, &[7]).unwrap();
        assert_eq!(bodies.pins().count(), 0);
    }
}
