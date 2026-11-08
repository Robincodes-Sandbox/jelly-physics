//! Driving a machine (machine.rs, ADR 0113): the intent a player or the CPU fills, the wheels' motors under the drive
//! law, the laid arm by rate or to an angle, and welds that break under load or when the pixels under them are struck.

use crate::machine::DriveSpec;
use crate::machine_tilt::Tilt;
use crate::vehicle::V_FLOOR;
use crate::{Bodies, Pose};
use rapier2d::prelude::*;

/// What a machine is told, held until the next (#272): the actuator the controllers' one intent, jp-play `control::Intent`
/// (ADR 0111), is turned into for a machine, whether a player or the CPU drives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// The drive, -1 (full reverse) to 1 (the governed speed), along the host's facing.
    pub throttle: f32,
    /// The layer, -1 to 1: the gun or arm moved at that fraction of its slew rate.
    pub lay: f32,
    /// An ordered angle for the gun or arm, rad from its zero (the drawn pose), slewed to at its rate within its limits;
    /// it overrides `lay` and drops an aim point.
    pub lay_to: Option<f32>,
    /// The tilt (a bucket's crowd and dump, machine_tilt.rs), -1 to 1 of its rate, positive crowding back.
    pub tilt: f32,
    /// An ordered tilt, rad from the drawn pose on the part it hangs on; it overrides `tilt`.
    pub tilt_to: Option<f32>,
}

/// The wheel motor's velocity gain as a multiple of the tick rate: each solver pass closes 95% (19 / (19 + 1), the
/// acceleration-based motor's cfm 1 / (dt c)) of a wheel's speed error, so the torque cap, the drive law's, sets how
/// the wheel pulls and the gain never does.
const WHEEL_GAIN_PER_TICK: f32 = 19.0;

pub(crate) struct Wheel {
    pub part: u32,
    pub joint: ImpulseJointHandle,
    pub r_m: f32,
}

pub(crate) struct Weld {
    pub a: u32,
    pub b: u32,
    pub joint: Option<ImpulseJointHandle>,
    /// The weld's point in each part's body frame, m.
    pub anchor_a: [f32; 2],
    pub anchor_b: [f32; 2],
    /// The slice's share of the load it carries before it breaks, N.
    pub strength_n: f64,
}

/// A machine's drive and joints beside its vehicle record.
pub(crate) struct Machine {
    pub vehicle: u32,
    drive: DriveSpec,
    k: f32,
    pub wheels: Vec<Wheel>,
    pub welds: Vec<Weld>,
    pub intent: Intent,
    /// For the record: the pull the drive allowed last tick, N (the slice's), each wheel's turn on the chassis, rad/s,
    /// each weld's load, N.
    pub pull_n: f32,
    pub wheel_rad_s: Vec<f32>,
    pub weld_n: Vec<f32>,
    /// Parts whose weld broke, still in the machine's collision group until clear of it (parting.rs).
    pub parting: Vec<u32>,
    /// A tilted part (a bucket), its pins among the welds.
    pub tilt: Option<Tilt>,
}

impl Machine {
    pub(crate) fn new(vehicle: u32, drive: DriveSpec, k: f32, wheels: Vec<Wheel>, welds: Vec<Weld>, tilt: Option<Tilt>) -> Machine {
        let (nw, nj) = (wheels.len(), welds.len());
        Machine {
            vehicle,
            drive,
            k,
            wheels,
            welds,
            intent: Intent::default(),
            pull_n: 0.0,
            wheel_rad_s: vec![0.0; nw],
            weld_n: vec![0.0; nj],
            parting: Vec::new(),
            tilt,
        }
    }
}

/// A machine as the record reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineState {
    pub intent: Intent,
    pub pull_n: f32,
    pub wheel_rad_s: Vec<f32>,
    pub weld_n: Vec<f32>,
    pub welds: usize,
    pub broken: usize,
    /// The parts whose welds broke, body ids (#284: each meets its machine once clear of it, parting.rs).
    pub freed: Vec<u32>,
    /// The arm's ordered angle and its joint's angle now, rad from the drawn pose.
    pub arm: Option<(f32, f32)>,
    /// The tilt's ordered angle and its joint's angle now, rad from the drawn pose on its part, None without one or
    /// once its pins have sheared.
    pub tilt: Option<(f32, f32)>,
    /// The tilted part, a body id (the bucket), while its pins hold.
    pub tilted: Option<u32>,
    /// What the arm's and the tilt's servos give now by their law, N m (the slice's), positive raising the arm and
    /// crowding the tilt back (machine_tilt.rs `servo_torque`).
    pub arm_nm: f32,
    pub tilt_nm: f32,
}

impl Bodies {
    /// Tells host `id` (a tank, a turret or a machine) its intent. A tank takes the throttle and the lay as `steer`
    /// does; a turret only the lay; a machine all of it.
    pub fn command(&mut self, id: u32, intent: Intent) {
        let lay_to = intent.lay_to.filter(|a| a.is_finite());
        let tilt_to = intent.tilt_to.filter(|a| a.is_finite());
        let tilt = if intent.tilt.is_finite() { intent.tilt.clamp(-1.0, 1.0) } else { 0.0 };
        let intent = Intent { throttle: intent.throttle.clamp(-1.0, 1.0), lay: intent.lay.clamp(-1.0, 1.0), lay_to, tilt, tilt_to };
        if let Some(m) = self.machines.iter_mut().find(|m| m.vehicle == id) {
            m.intent = intent;
        }
        self.steer(id, intent.throttle, if lay_to.is_some() { 0.0 } else { intent.lay });
        match lay_to {
            Some(a) => {
                self.lay_to.insert(id, a);
                self.aim(id, None);
            }
            None => {
                self.lay_to.remove(&id);
            }
        }
    }

    /// The machine of vehicle `id`, for the record; None for a tank or turret.
    pub fn machine(&self, id: u32) -> Option<MachineState> {
        let m = self.machines.iter().find(|m| m.vehicle == id)?;
        let v = self.vehicles.iter().find(|v| v.id == id)?;
        let arm = v.gun.and_then(|g| {
            let (hull, arm) = (self.get(v.hull)?.1, self.get(g)?.1);
            let rel = (arm.sin * hull.cos - arm.cos * hull.sin).atan2(arm.cos * hull.cos + arm.sin * hull.sin);
            Some((v.elevation, rel * v.facing))
        });
        let f = v.facing;
        let arm_nm = match (v.gun, v.gun_joint) {
            (Some(g), Some(j)) => f * self.servo_torque(j, v.hull, g),
            _ => 0.0,
        };
        let pins = m.tilt.as_ref().and_then(|t| Some((t, m.welds.get(t.weld)?.joint?)));
        let tilt = pins.and_then(|(t, _)| Some((t.angle, f * self.relative_turn(t.a, t.b)?.0)));
        let tilt_nm = pins.map_or(0.0, |(t, j)| f * self.servo_torque(j, t.a, t.b));
        Some(MachineState {
            intent: m.intent,
            pull_n: m.pull_n,
            wheel_rad_s: m.wheel_rad_s.clone(),
            weld_n: m.weld_n.clone(),
            welds: m.welds.len(),
            broken: m.welds.iter().filter(|w| w.joint.is_none()).count(),
            freed: m.welds.iter().filter(|w| w.joint.is_none()).map(|w| w.b).collect(),
            arm,
            tilt,
            tilted: pins.map(|(t, _)| t.b),
            arm_nm,
            tilt_nm,
        })
    }

    /// Before a rigid step, ahead of the vehicles' own (`drive_vehicles`): drop machines whose vehicle is gone, turn
    /// an ordered angle into the layer's rate, set each wheel's motor from the drive law, and break overloaded welds.
    pub(crate) fn drive_machines(&mut self, dt: f32) {
        let ids: Vec<u32> = self.vehicles.iter().map(|v| v.id).collect();
        self.machines.retain(|m| ids.contains(&m.vehicle));
        self.lay_to.retain(|id, _| ids.contains(id));
        let colliders = &self.world.colliders;
        self.tyres.retain(|h, _| colliders.get(*h).is_some());
        for v in self.vehicles.iter_mut() {
            let Some(&want) = self.lay_to.get(&v.id) else { continue };
            let step = v.lay.elev_rate * dt;
            if v.lay.target.is_some() || step <= 0.0 {
                continue;
            }
            let want = want.clamp(v.lay.elev_min, v.lay.elev_max);
            v.lay.wanted = want;
            v.elevate = ((want - v.elevation) / step).clamp(-1.0, 1.0);
        }
        for mi in 0..self.machines.len() {
            self.drive_one(mi, dt);
            self.drive_tilt(mi, dt);
            self.weld_loads(mi, dt);
            self.part_ways(mi);
        }
    }

    fn drive_one(&mut self, mi: usize, dt: f32) {
        let m = &self.machines[mi];
        let Some(v) = self.vehicles.iter().find(|v| v.id == m.vehicle) else { return };
        let Some(hull) = self.get(v.hull).map(|(_, p): (_, Pose)| p) else { return };
        let (f, weight, share, d, t) = (v.facing, v.weight_n, v.share, m.drive, m.intent.throttle);
        let n = m.wheels.len().max(1) as f32;
        let speed = f64::from(hull.vx_m_s.hypot(hull.vy_m_s));
        // The drive law of the tank on wheels: the engine's power toward the throttle's speed, at most the lowest
        // gear's pull, less the tyres' rolling resistance; off the throttle the brakes, to the wheels' turn on the chassis.
        let (target_m_s, pull) = if t != 0.0 {
            let target = if t > 0.0 { f64::from(t) * d.governed_m_s } else { f64::from(t) * d.reverse_m_s };
            let engine = (d.driveline_eff * d.power_w * share / speed.max(V_FLOOR * f64::from(self.machines[mi].k).sqrt())).min(d.max_tractive * weight);
            (target as f32, (engine - d.rolling * weight).max(0.0) as f32)
        } else {
            (0.0, (d.brake * weight) as f32)
        };
        let gain = WHEEL_GAIN_PER_TICK / dt;
        let hull_w = self.bodies.iter().find(|b| b.id == v.hull).and_then(|b| self.world.bodies.get(b.handle)).map_or(0.0, |rb| rb.angvel());
        // The wheels' loads last step, N, on rock and on loose ground (loose.rs): the driveline sends the pull where the
        // grip is, as locked axles do, so a wheel lifted light on a climb spins less of it away. All in the air, evenly.
        let loose = |id: u32| v.loose_n.iter().find(|l| l.0 == id).map_or(0.0, |l| l.1);
        let loads: Vec<f32> = self.machines[mi].wheels.iter().map(|w| self.wheel_load(w.part) + loose(w.part)).collect();
        let total: f32 = loads.iter().sum();
        let mut turns = Vec::with_capacity(self.machines[mi].wheels.len());
        for (w, load) in self.machines[mi].wheels.iter().zip(&loads) {
            // Rolling forward along +x turns a wheel clockwise, negative about z.
            let omega = -f * target_m_s / w.r_m;
            let part = if total > 0.0 { load / total } else { 1.0 / n };
            if let Some(j) = self.world.impulse_joints.get_mut(w.joint, t != 0.0) {
                j.data.set_motor_velocity(JointAxis::AngX, omega, gain);
                j.data.set_motor_max_force(JointAxis::AngX, pull * w.r_m * part);
            }
            let ww = self.bodies.iter().find(|b| b.id == w.part).and_then(|b| self.world.bodies.get(b.handle)).map_or(0.0, |rb| rb.angvel());
            turns.push(ww - hull_w);
        }
        let m = &mut self.machines[mi];
        m.pull_n = if t != 0.0 { pull } else { 0.0 };
        m.wheel_rad_s = turns;
    }

    /// The normal load on part `id`'s colliders last step, N.
    pub(crate) fn wheel_load(&self, id: u32) -> f32 {
        let Some(rb) = self.bodies.iter().find(|b| b.id == id).and_then(|b| self.world.bodies.get(b.handle)) else { return 0.0 };
        let impulse: f32 = rb
            .colliders()
            .iter()
            .flat_map(|c| self.world.narrow_phase.contact_pairs_with(*c))
            .flat_map(|pair| pair.manifolds.iter().flat_map(|m| m.points.iter()))
            .map(|p| p.data.impulse)
            .sum();
        let dt = self.world.integration_parameters.dt;
        if dt > 0.0 { impulse / dt } else { 0.0 }
    }

    /// Each weld's load last step, N, from its joint's impulse; past its strength the weld breaks.
    fn weld_loads(&mut self, mi: usize, dt: f32) {
        let mut broken = Vec::new();
        let mut loads = Vec::with_capacity(self.machines[mi].welds.len());
        // The solver's iterations are its substeps (lib.rs step), and a joint keeps the impulse of the last one.
        let substep = dt / self.world.integration_parameters.num_solver_iterations.max(1) as f32;
        for (wi, w) in self.machines[mi].welds.iter().enumerate() {
            let load = w.joint.and_then(|h| self.world.impulse_joints.get(h)).map_or(0.0, |j| j.impulses.x.hypot(j.impulses.y) / substep);
            loads.push(load);
            if f64::from(load) > w.strength_n {
                broken.push(wi);
            }
        }
        self.machines[mi].weld_n = loads;
        for wi in broken {
            self.break_weld(mi, wi);
        }
    }

    /// Breaks weld `wi` of machine `mi`: its joint goes, and the part hung on it leaves the vehicle's parts (still
    /// passing through them, as its debris does).
    pub(crate) fn break_weld(&mut self, mi: usize, wi: usize) {
        let Some(w) = self.machines.get_mut(mi).and_then(|m| m.welds.get_mut(wi)) else { return };
        let Some(h) = w.joint.take() else { return };
        let b = w.b;
        self.world.remove_impulse_joint(h);
        let vid = self.machines[mi].vehicle;
        if let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vid) {
            v.stations.retain(|s| *s != b);
        }
        self.machines[mi].parting.push(b);
    }

    /// After damage to part `id`: a weld of it whose anchor has no pixel of the part left within a pixel breaks.
    pub(crate) fn welds_struck(&mut self, id: u32, s: f32) {
        let mut gone = Vec::new();
        for (mi, m) in self.machines.iter().enumerate() {
            for (wi, w) in m.welds.iter().enumerate().filter(|(_, w)| w.joint.is_some()) {
                let anchor = if w.a == id {
                    w.anchor_a
                } else if w.b == id {
                    w.anchor_b
                } else {
                    continue;
                };
                let Some(b) = self.bodies.iter().find(|b| b.id == id) else { continue };
                let (u, v) = ((anchor[0] / s).floor() as i32, (anchor[1] / s).floor() as i32);
                let held = (-1..=1).any(|du| (-1..=1).any(|dv| b.mask.at(u + du, v + dv) != 0));
                if !held {
                    gone.push((mi, wi));
                }
            }
        }
        for (mi, wi) in gone {
            self.break_weld(mi, wi);
        }
    }
}
