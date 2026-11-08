//! Driven machines (pixel-game-4#223): a main battle tank of the real class, built from rigid bodies of this crate.
//!
//! The plane is a slice through one track. A body of pixels is one pixel deep, as the matter is (ADR 0041); a tank is
//! two tracks of width b with the hull between, so the slice carries `share = s / (2 b)` of the tank: mass, inertia,
//! engine power and recoil all take that share, here and nowhere else. The ground under the slice then feels the
//! class's bearing pressure M g / (2 b L), the matter beside it is pushed by a body as heavy for its depth as the
//! matter is, and the motion is the full tank's, since every force and every mass carry the same share.
//! (docs/plans/tank.md "Depth"; flatworld.md's convention for extensive quantities, with the depth one track's.)
//!
//! Parts: the hull with its turret, sprocket, idler and the two inclined track runs; seven road-wheel stations, each a
//! body carrying its wheel and the track shoe under it, on a spring-damper (a prismatic joint's force-based motor) to
//! the hull; the gun on a revolute joint with a position motor for elevation. The parts of one tank never touch each
//! other; two tanks do.
//!
//! Drive: the track is a conveyor. On anchored ground (rock, concrete, packed soil) each track contact of rapier is a
//! belt moving at the drive's speed along the track loop, with the manifold's friction held to the least of the
//! ground's Coulomb friction (tan of its friction angle, the ground collider's) and what the engine can give: the
//! sprocket's force is at most eta P / v and the lowest gear's pull, less the track's own rolling resistance. Off the
//! throttle the brakes hold the belt to the hull: Coulomb friction at full, so a tank stands on a slope and sleeps. On
//! loose ground the shoes are held by the matter's push alone (ADR 0041/0042), which has no shear; the tractive force
//! there is computed here, as the same Coulomb and engine law on the matter's push on each station, and its reaction
//! goes back into the grains under the shoe as a change of their velocity that carries the same momentum.

use crate::footprint::Footprint;
use crate::machine::{LAYER, Motor, Servo, axle, limits, slider};
use crate::{Bodies, Body, Mask, MassProps, Pose};

/// One contact of a vehicle part for the record: (part id, collider index on the part, world point, normal out of the
/// part, normal impulse N s).
pub type TrackContact = (u32, usize, [f32; 2], [f32; 2], f32);
use jp_base::dmath::{DEG, tan};
use jp_materials::{MaterialId, Settings, Table};
use rapier2d::prelude::*;
use std::collections::HashMap;

/// The class: a main battle tank of 55 t and 1,100 kW. Every number is the real vehicle's, for the whole tank.
/// Sources (docs/plans/tank.md "Class figures" has the links):
/// - mass 55.15 t: Leopard 2A4 combat weight (FAS, Military Analysis Network, Leopard 2; Wikipedia 55.2 t);
/// - power 1,100 kW at the crankshaft (Leopard 2's MTU MB 873, Wikipedia; M1's AGT1500 1,120 kW);
/// - track width 635 mm, track on the ground 4.95 m (Leopard 2 family figures; 2 x 0.635 x 4.95 gives 81 to 86 kPa
///   with this mass, against the 0.83 kg/cm2 = 81 kPa FAS quotes);
/// - governed road speed 68 km/h (Wikipedia, Leopard 2 propulsion), reverse 31 km/h (Leopard 2 figures);
/// - ground clearance 0.48 m (M1/M1A1, Wikipedia), height to the turret roof about 2.45 m (Leopard 2A4 2.48 m);
/// - gun elevation -9 to +20 degrees (Leopard 2, Wikipedia and FAS), a 120 mm L/44: 44 x 0.12 = 5.28 m of barrel.
///
/// ESTIMATES, labelled where they stand: driveline efficiency, the track's rolling resistance, the unsprung and gun
/// masses, the suspension's frequency and damping, the wheel's size and the drawing.
#[derive(Clone, Copy, Debug)]
pub struct TankSpec {
    pub mass_kg: f64,
    pub power_w: f64,
    /// Engine to sprocket. ESTIMATE: a hydromechanical drive with its cooling fans, 0.7 to 0.8 (Wong, Theory of Ground
    /// Vehicles, ch. 3, transmission efficiency of tracked vehicles; the fans of the MB 873 take a large part).
    pub driveline_eff: f64,
    pub track_width_m: f64,
    pub governed_m_s: f64,
    pub reverse_m_s: f64,
    /// ESTIMATE: the track's internal rolling resistance on hard ground, a fraction of the load: 0.03 to 0.05 quoted
    /// for tracked vehicles on hard surfaces (Wong, Theory of Ground Vehicles; not checked against a page).
    pub rolling: f64,
    /// ESTIMATE: the most the sprockets can pull in the lowest gear, a fraction of the weight. Tracked vehicles are geared
    /// to slip their tracks on dry ground, 0.6 to 0.8 of the weight (Wong, Theory of Ground Vehicles, tractive effort
    /// of tracked vehicles; not checked against a page); the class's 60% gradient needs at least sin 31 + 0.04 cos 31,
    /// 0.55. Below the weight, so no track climbs a vertical wall by its own pull.
    pub max_tractive: f64,
    /// ESTIMATE: road wheel pair, arm and the track's share at one station, kg.
    pub station_kg: f64,
    /// ESTIMATE: the gun's elevating mass, tube, breech and cradle, kg (an L/44 120 mm gun is about 3 t).
    pub gun_kg: f64,
    /// ESTIMATE: bounce frequency of the sprung mass, Hz, and the suspension's damping ratio (tracked vehicles ride at
    /// about 1 to 1.5 Hz; rotary dampers on some stations give a low ratio overall).
    pub bounce_hz: f64,
    pub damping_ratio: f64,
    /// Gun elevation limits, rad, and how fast the layer moves the gun, rad/s (ESTIMATE, about 20 degrees a second).
    pub elev_min: f64,
    pub elev_max: f64,
    pub elev_rate: f64,
    /// The rifle round the gun fires: 120 mm APFSDS, the projectile 4 kg (the scale doc's x10 rifle label) at the L/44's
    /// DM53 muzzle velocity, 1,670 m/s (Rheinmetall's figure as commonly quoted).
    pub round_kg: f64,
    pub muzzle_m_s: f64,
    /// The drawing's length scale (ADR 0107): 1 for the real tank, b for the toy one `at_scale(b)` makes.
    pub k: f32,
}

impl TankSpec {
    /// The tank taken by length factor `b` by the scale laws guns.rs `at_scale` uses (ADR 0107): lengths b, masses b^3,
    /// speeds and times sqrt(b) (Froude: the same motion in pixels under the same gravity), rates and frequencies
    /// 1/sqrt(b), power b^3.5 (a force b^3 at a speed sqrt(b)). Fractions and angles are kept. At b = 1, unchanged.
    pub fn at_scale(&self, b: f32) -> TankSpec {
        let (l, m, v) = (f64::from(b), f64::from(b).powi(3), f64::from(b).sqrt());
        TankSpec {
            mass_kg: self.mass_kg * m,
            power_w: self.power_w * m * v,
            track_width_m: self.track_width_m * l,
            governed_m_s: self.governed_m_s * v,
            reverse_m_s: self.reverse_m_s * v,
            station_kg: self.station_kg * m,
            gun_kg: self.gun_kg * m,
            bounce_hz: self.bounce_hz / v,
            elev_rate: self.elev_rate / v,
            round_kg: self.round_kg * m,
            muzzle_m_s: self.muzzle_m_s * v,
            k: self.k * b,
            ..*self
        }
    }
}

pub const MBT: TankSpec = TankSpec {
    mass_kg: 55_150.0,
    power_w: 1_100_000.0,
    driveline_eff: 0.75,
    track_width_m: 0.635,
    governed_m_s: 68.0 / 3.6,
    reverse_m_s: 31.0 / 3.6,
    rolling: 0.04,
    max_tractive: 0.7,
    station_kg: 450.0,
    gun_kg: 3_300.0,
    bounce_hz: 1.2,
    damping_ratio: 0.3,
    elev_min: -9.0 * std::f64::consts::PI / 180.0,
    elev_max: 20.0 * std::f64::consts::PI / 180.0,
    elev_rate: 20.0 * std::f64::consts::PI / 180.0,
    round_kg: 4.0,
    muzzle_m_s: 1670.0,
    k: 1.0,
};

// The drawing (our own design, not any vehicle's), metres, in the hull frame: x forward from the rear plate, y up from
// the ground under the tank at rest. Seven stations at a 0.70 m pitch put 4.9 m of shoe on the ground, the class's 4.95.
const WHEEL_R: f32 = 0.35; // ESTIMATE: a 700 mm road wheel
const SHOE_H: f32 = 0.10;
/// The radius the shoe's contact shape is rounded to at each end, m: above a pixel at x10, so a one-pixel riser meets a
/// curve and the track climbs it. ESTIMATE, standing for the articulation of the links between road wheels.
const SHOE_END: f32 = 0.2;
const PITCH: f32 = 0.70;
const STATIONS: usize = 7;
const FIRST_X: f32 = 1.6;
/// The hull drawing's length, m.
const HULL_LEN: f32 = 7.8;
const CLEARANCE: f32 = 0.48;
const SPROCKET: [f32; 3] = [0.55, 0.80, 0.32];
const IDLER: [f32; 3] = [7.20, 1.05, 0.32];
// The hull and turret above the clearance are 0.75 of the first drawing's height (pixel-game-4#251: "20% shorter"), so
// the tank stands 1.96 m to the turret roof rather than 2.45 m, the same length; the corners rounded for the toy look.
const TRUNNION: [f32; 2] = [4.95, 1.71];
const BARREL_M: f32 = 5.28;
const HULL_POLY: [[f32; 2]; 10] =
    [[0.0, 0.70], [0.25, 0.55], [1.2, CLEARANCE], [6.2, CLEARANCE], [7.5, 0.80], [7.75, 1.06], [7.6, 1.30], [5.9, 1.46], [0.3, 1.46], [0.05, 1.30]];
const TURRET_POLY: [[f32; 2]; 7] = [[1.7, 1.46], [1.85, 1.80], [2.15, 1.96], [4.5, 1.96], [5.95, 1.70], [5.95, 1.58], [5.7, 1.46]];
// Suspension travel about the static position, m: droop and bump (ESTIMATE; class wheel travel is 0.35 to 0.4 m).
const DROOP: f32 = 0.12;
const BUMP: f32 = 0.30;
/// Where the inclined runs leave the end shoes, m above the ground: the hull carries the runs unsprung, so they stand
/// clear of level ground and meet only a step, a ditch's far side or the ground when the suspension bottoms.
const RUN_LOW: f32 = SHOE_H + 0.12;
/// The least speed the engine's force is taken at, m/s: below it the force is Coulomb's to give, not the power's.
pub(crate) const V_FLOOR: f64 = 0.1;
/// Grain layer under a shoe that takes a loose-ground reaction, pixels deep. ESTIMATE: the shear band under a track
/// is a few grain-scale cells; two pixels.
const LAYER_PX: f32 = 2.0;

/// The track's footprint on loose ground at length scale `k` (footprint.rs): the stations' shoes end to end.
pub(crate) fn footprint(k: f32) -> Footprint {
    Footprint { x0: (FIRST_X - PITCH / 2.0) * k, x1: (FIRST_X + PITCH * (STATIONS as f32 - 0.5)) * k, h: SHOE_H * k, len: HULL_LEN * k }
}

/// What one vehicle is made of and what it is told.
#[derive(Clone, Debug)]
pub struct Vehicle {
    pub id: u32,
    pub kind: &'static str,
    /// The tank's class; None for a host that is not driven (a placed turret, turret.rs).
    pub spec: Option<TankSpec>,
    /// How its gun is laid (pixel-game-4#243).
    pub lay: Lay,
    /// +1 facing +x, -1 facing -x.
    pub facing: f32,
    /// The slice's share of the whole tank.
    pub share: f64,
    /// The slice's weight, N.
    pub weight_n: f64,
    pub hull: u32,
    pub stations: Vec<u32>,
    pub gun: Option<u32>,
    /// The drive, -1 (full reverse) to 1, a demand for that fraction of the governed speed with the engine's full power
    /// toward it; and the layer's command, -1 (down) to 1.
    pub throttle: f32,
    pub elevate: f32,
    /// The gun's ordered elevation, rad.
    pub elevation: f32,
    pub(crate) gun_joint: Option<ImpulseJointHandle>,
    /// Ground loads last measured, N: rapier's contacts on the track, and the matter's push on the stations by body id.
    pub rock_n: f32,
    pub loose_n: Vec<(u32, f32)>,
    /// What the drive asked and gave last tick, for the record: belt speed m/s, force cap N, loose traction N.
    pub belt_m_s: f32,
    pub cap_n: f32,
    pub loose_t_n: f32,
}

/// How a host's gun is laid (pixel-game-4#243, ADR 0104): its elevation limits and how fast the layer moves it, where
/// its bore is on the gun's body, and the point it is laid toward. The same law lays a tank's gun and a placed turret's.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    /// Elevation limits, rad, from the bore level along the host's facing, and the slew rate, rad/s.
    pub elev_min: f32,
    pub elev_max: f32,
    pub elev_rate: f32,
    /// The trunnion in the gun body's frame, m: the bore runs through it along the body's x, `barrel_m` to the muzzle
    /// (toward +x facing +x, -x facing -x).
    pub trunnion: [f32; 2],
    pub barrel_m: f32,
    /// The point the gun is laid toward, world metres; None, the layer's rate (`elevate`) moves it.
    pub target: Option<[f32; 2]>,
    /// The elevation the target asks for, within the limits, rad (the ordered elevation slews to it), for the record.
    pub wanted: f32,
}

/// The elevation that lays a bore through `trunnion` (world m) on `target`, for a host whose hull is at `hull_rad` and
/// faces `facing`, within `lim` (rad); out of them, the nearer limit the long way round or the short.
pub fn elevation_to(trunnion: [f32; 2], target: [f32; 2], hull_rad: f32, facing: f32, lim: (f32, f32)) -> f32 {
    use std::f32::consts::{PI, TAU};
    let phi = (target[1] - trunnion[1]).atan2(target[0] - trunnion[0]);
    // Facing -x the gun's frame is mirrored: its bore points along -x of the body, so elevation e aims at a + pi - e.
    let e = if facing > 0.0 { phi - hull_rad } else { hull_rad + PI - phi };
    let wrap = |a: f32| a - TAU * ((a + PI) / TAU).floor();
    let e = wrap(e);
    if (lim.0..=lim.1).contains(&e) {
        return e;
    }
    let (d0, d1) = (wrap(e - lim.0).abs(), wrap(e - lim.1).abs());
    if d0 <= d1 { lim.0 } else { lim.1 }
}

/// What the belt hook needs per track collider.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Belt {
    facing: f32,
    speed_m_s: f32,
    /// On a straight run (a shoe, an inclined run), which way its surface moves when driving forward, in the
    /// collider's own frame; None on the sprocket and idler, where the loop wraps and the normal decides.
    axis: Option<[f32; 2]>,
    /// On a station, the hull's forward axis in the shoe's frame: a contact on the shoe's end faces, along that axis,
    /// is a wall met head on, which the runs, idler and hull take; it is dropped here.
    guard: Option<[f32; 2]>,
    /// Friction coefficient the engine allows: the manifold's friction is the least of this and the ground's.
    cap: f32,
}

/// A reaction for the matter: grains in x0..x1 by y0..y1, metres, take dv m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reaction {
    pub rect_m: [f32; 4],
    pub dv_m_s: [f32; 2],
}

/// A part's drawing: which material is at a point of its frame (0 none), and its frame's extent.
pub(crate) struct Drawing<'a> {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub at: &'a dyn Fn(f32, f32) -> u16,
}

pub(crate) fn in_poly(p: &[[f32; 2]], x: f32, y: f32) -> bool {
    let mut inside = false;
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + n - 1) % n]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

pub(crate) fn in_disc(c: [f32; 3], x: f32, y: f32) -> bool {
    (x - c[0]).hypot(y - c[1]) <= c[2]
}

/// Distance from (x, y) to the segment a b.
fn to_segment(a: [f32; 2], b: [f32; 2], x: f32, y: f32) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a[0] - t * dx).hypot(y - a[1] - t * dy)
}

impl Drawing<'_> {
    /// The mask at pixel size s: each pixel takes the material at its centre.
    fn mask(&self, s: f32) -> Mask {
        let (w, h) = (((self.x1 - self.x0) / s).ceil().max(1.0) as i32, ((self.y1 - self.y0) / s).ceil().max(1.0) as i32);
        let mut m = Mask::filled(w, h, MaterialId(0), |x, y| (x.wrapping_mul(31) ^ y.wrapping_mul(17)) as u8);
        for v in 0..h {
            for u in 0..w {
                let (x, y) = (self.x0 + (u as f32 + 0.5) * s, self.y0 + (v as f32 + 0.5) * s);
                m.material[(v * w + u) as usize] = (self.at)(x, y);
            }
        }
        m
    }

    /// Centroid and second moment about it of the drawn area, per unit area, on a 1 cm grid: the part's mass is
    /// spread evenly over its drawing, at any pixel size.
    pub(crate) fn moments(&self) -> ([f64; 2], f64) {
        let d = 0.01f32;
        let (mut a, mut sx, mut sy, mut sxx) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (nx, ny) = (((self.x1 - self.x0) / d) as i32, ((self.y1 - self.y0) / d) as i32);
        for j in 0..ny {
            for i in 0..nx {
                let (x, y) = (self.x0 + (i as f32 + 0.5) * d, self.y0 + (j as f32 + 0.5) * d);
                if (self.at)(x, y) != 0 {
                    let (x, y) = (f64::from(x), f64::from(y));
                    a += 1.0;
                    sx += x;
                    sy += y;
                    sxx += x * x + y * y;
                }
            }
        }
        let c = [sx / a, sy / a];
        (c, sxx / a - c[0] * c[0] - c[1] * c[1])
    }
}

pub(crate) fn groups(vehicle: u32) -> InteractionGroups {
    let bit = Group::from_bits_truncate(1 << (vehicle % 31 + 1));
    InteractionGroups::new(bit, Group::ALL ^ bit, InteractionTestMode::And)
}

impl Bodies {
    /// A part: a body with the drawing's mask, the given mass in the slice, and its own colliders (positions in the
    /// drawing's frame), at the hull frame's (x, y) with `facing`. The body's frame is the mask's bottom-left corner.
    pub(crate) fn add_part(&mut self, d: &Drawing, s: f32, mass: MassProps, shapes: Vec<ColliderBuilder>, at: [f32; 2]) -> (u32, RigidBodyHandle) {
        let mask = d.mask(s);
        // Mass props were given in the drawing's frame; the body's frame starts at (x0, y0).
        let com = [mass.com_m[0] - f64::from(d.x0), mass.com_m[1] - f64::from(d.y0)];
        let mass = MassProps { com_m: com, ..mass };
        let props = MassProperties::new(Vector::new(com[0] as f32, com[1] as f32), mass.mass_kg as f32, mass.inertia_kg_m2 as f32);
        let rb = RigidBodyBuilder::dynamic().translation(Vector::new(at[0] + d.x0, at[1] + d.y0)).additional_mass_properties(props);
        let handle = self.world.insert_body(rb);
        for c in shapes {
            let mut c = c.build();
            // A collider taken in by a body keeps its own pose as its pose on the body.
            c.set_translation(c.translation() - Vector::new(d.x0, d.y0));
            // The part's mass is all in `mass`, the slice's: rapier's default 1 kg/m2 on the colliders added 14.7 kg
            // to the tank, and the matter's push (`kick`) is made as a force over `mass`.
            c.set_density(0.0);
            self.world.insert_collider(c, Some(handle));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.index.insert(handle, self.bodies.len());
        self.fresh.push(handle);
        self.bodies.push(Body { id, mask, mass, edits: 0, handle, path: None });
        (id, handle)
    }

    /// Adds a tank of `spec` with the middle of its tracks on the ground at (x_m, ground_y_m), facing +x or -x.
    /// Returns the vehicle's id. The drawing is laid out facing +x and mirrored for -x.
    pub fn add_tank(&mut self, table: &Table, settings: &Settings, spec: TankSpec, x_m: f32, ground_y_m: f32, facing: f32) -> Option<u32> {
        let s = settings.pixel_size_m;
        // The drawing at the spec's length scale (ADR 0107): every length below is the design's times kl.
        let kl = spec.k;
        let (wheel_r, shoe_h, shoe_end, pitch, first_x) = (WHEEL_R * kl, SHOE_H * kl, SHOE_END * kl, PITCH * kl, FIRST_X * kl);
        let (droop, bump, run_low, barrel_m) = (DROOP * kl, BUMP * kl, RUN_LOW * kl, BARREL_M * kl);
        let (sprocket, idler, trunnion) = (SPROCKET.map(|q| q * kl), IDLER.map(|q| q * kl), TRUNNION.map(|q| q * kl));
        let (hull_poly, turret_poly) = (HULL_POLY.map(|q| [q[0] * kl, q[1] * kl]), TURRET_POLY.map(|q| [q[0] * kl, q[1] * kl]));
        let steel = table.id("steel")?.0;
        let dark = table.id("basalt").map_or(steel, |m| m.0);
        let share = f64::from(s) / (2.0 * spec.track_width_m);
        let f = if facing < 0.0 { -1.0f32 } else { 1.0 };
        let vid = self.vehicles.iter().map(|v| v.id + 1).max().unwrap_or(0);
        let g = groups(vid);
        let mid = first_x + pitch * (STATIONS as f32 - 1.0) / 2.0;
        // The hull frame's origin in the world; mirrored drawings flip about the frame's x = 0.
        let origin = [x_m - f * mid, ground_y_m + 0.02 * kl];
        let mx = |x: f32| f * x;
        let mirror = |p: &[[f32; 2]]| -> Vec<[f32; 2]> {
            let mut v: Vec<[f32; 2]> = p.iter().map(|q| [mx(q[0]), q[1]]).collect();
            if f < 0.0 {
                v.reverse();
            }
            v
        };
        let hull_poly = mirror(&hull_poly);
        let turret_poly = mirror(&turret_poly);
        let (spr, idl) = ([mx(sprocket[0]), sprocket[1], sprocket[2]], [mx(idler[0]), idler[1], idler[2]]);
        let first = first_x - pitch / 2.0;
        let last = first_x + pitch * (STATIONS as f32 - 1.0) + pitch / 2.0;
        let (rear_run, front_run) = (
            ([mx(first), run_low], [mx(sprocket[0] - 0.05 * kl), sprocket[1] - sprocket[2] + 0.05 * kl]),
            ([mx(last), run_low], [mx(idler[0] + 0.05 * kl), idler[1] - idler[2] + 0.05 * kl]),
        );
        let top_run = (wheel_r * 2.0 + shoe_h + 0.05 * kl, wheel_r * 2.0 + shoe_h + 0.2 * kl);
        let body_at = |x: f32, y: f32| -> u16 {
            if in_disc(spr, x, y)
                || in_disc(idl, x, y)
                || to_segment(rear_run.0, rear_run.1, x, y) < shoe_h
                || to_segment(front_run.0, front_run.1, x, y) < shoe_h
            {
                return dark;
            }
            let xf = f * x;
            if y >= top_run.0 && y < top_run.1 && xf > sprocket[0] && xf < idler[0] {
                return dark;
            }
            // Hull and turret steel throughout: a look must not change the physics (ADR 0107), and the bodies carry
            // only a material per pixel, so the toy look is in the shapes, not a second colour.
            if y >= top_run.1 && (in_poly(&turret_poly, x, y) || in_poly(&hull_poly, x, y)) {
                return steel;
            }
            0
        };
        // The matter bears the hull on the track's footprint (#258); its mass is taken over the drawing without it.
        // So are the wheels' lower parts, drawn at rest: a station's own pixels start `low` up its frame, two pixels
        // over the footprint at full droop, so no grid cell (2 px) under the hull is a light station's.
        let fp = footprint(kl);
        let low = 2.0 * s + droop;
        let wheel_on = |i: usize| [mx(first_x + pitch * i as f32), shoe_h + wheel_r, wheel_r];
        let rest_wheel = |x: f32, y: f32| y < low && (0..STATIONS).any(|i| in_disc(wheel_on(i), x, y));
        let hull_at = |x: f32, y: f32| -> u16 { if fp.contains(f, x, y) || rest_wheel(x, y) { dark } else { body_at(x, y) } };
        let (hx0, hx1) = if f > 0.0 { (0.0, HULL_LEN * kl) } else { (-HULL_LEN * kl, 0.0) };
        let hull_d = Drawing { x0: hx0, y0: 0.0, x1: hx1, y1: 2.5 * kl, at: &hull_at };
        let unsprung = spec.station_kg * STATIONS as f64;
        let hull_kg = (spec.mass_kg - unsprung - spec.gun_kg) * share;
        let (c, j) = Drawing { at: &body_at, ..hull_d }.moments();
        let hull_mass = MassProps { mass_kg: hull_kg, com_m: c, inertia_kg_m2: hull_kg * j };
        let belt = |b: ColliderBuilder| {
            b.friction(10.0)
                .friction_combine_rule(CoefficientCombineRule::Min)
                .restitution(0.0)
                .collision_groups(g)
                .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
        };
        let v = |p: [f32; 2]| Vector::new(p[0], p[1]);
        let pts = |p: &[[f32; 2]]| p.iter().map(|q| v(*q)).collect::<Vec<_>>();
        let mut hull_shapes = vec![
            ColliderBuilder::convex_hull(&pts(&hull_poly))?.friction(tan(33.0 * DEG)).collision_groups(g),
            ColliderBuilder::convex_hull(&pts(&turret_poly))?.friction(tan(33.0 * DEG)).collision_groups(g),
        ];
        let belts_at = hull_shapes.len();
        let unit = |a: [f32; 2], b: [f32; 2]| {
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let l = x.hypot(y);
            [x / l, y / l]
        };
        // Clockwise for +x (mirrored for -x): up the rear run to the sprocket, down the front run from the idler.
        let mut axes = vec![None, None, Some(unit(rear_run.0, rear_run.1)), Some(unit(front_run.1, front_run.0))];
        hull_shapes.push(belt(ColliderBuilder::ball(spr[2]).translation(Vector::new(spr[0], spr[1]))));
        hull_shapes.push(belt(ColliderBuilder::ball(idl[2]).translation(Vector::new(idl[0], idl[1]))));
        hull_shapes.push(belt(ColliderBuilder::capsule_from_endpoints(v(rear_run.0), v(rear_run.1), shoe_h / 2.0)));
        hull_shapes.push(belt(ColliderBuilder::capsule_from_endpoints(v(front_run.0), v(front_run.1), shoe_h / 2.0)));
        let (hull, hull_h) = self.add_part(&hull_d, s, hull_mass, hull_shapes, origin);
        let hull_colliders: Vec<ColliderHandle> = self.world.bodies.get(hull_h).map(|rb| rb.colliders().to_vec()).unwrap_or_default();
        let mut belts: Vec<ColliderHandle> = hull_colliders.into_iter().skip(belts_at).collect();
        axes.truncate(belts.len());
        let mut guards = vec![None; belts.len()];

        // Stations: the wheel and its shoe; the joint holds the shoe parallel to the hull and springs it along the hull's
        // up axis. At rest under the sprung weight the spring sits at q = 0: its target is the static deflection below.
        let m_st = spec.station_kg * share;
        let sprung = (spec.mass_kg - unsprung) * share / STATIONS as f64;
        let (k, damp) = Servo { hz: spec.bounce_hz, damping_ratio: spec.damping_ratio }.gains(sprung);
        let sag = (sprung * f64::from(settings.gravity_m_s2) / k) as f32;
        let mut stations = Vec::new();
        for i in 0..STATIONS {
            let cx = first_x + pitch * i as f32;
            let wheel = [0.0, shoe_h + wheel_r, wheel_r];
            let at = |x: f32, y: f32| -> u16 { if y < shoe_h || in_disc(wheel, x, y) { dark } else { 0 } };
            let wheel_at = |x: f32, y: f32| -> u16 { if y >= low && in_disc(wheel, x, y) { dark } else { 0 } };
            let d = Drawing { x0: -pitch / 2.0, y0: 0.0, x1: pitch / 2.0, y1: shoe_h + 2.0 * wheel_r, at: &at };
            let (c, j) = d.moments();
            let d = Drawing { at: &wheel_at, ..d };
            let mass = MassProps { mass_kg: m_st, com_m: c, inertia_kg_m2: m_st * j };
            // The shoe's contact shape: flat underneath, its ends rounded to shoe_end. At this pixel a grade is a stair of
            // pixel-high risers, and a square-ended shoe meets each one head on; the track's own links ride up them.
            let shoe = belt(ColliderBuilder::capsule_x(pitch / 2.0 - shoe_end, shoe_end).translation(Vector::new(0.0, shoe_end)));
            let (id, h) = self.add_part(&d, s, mass, vec![shoe], [origin[0] + mx(cx), origin[1]]);
            if let Some(rb) = self.world.bodies.get(h) {
                belts.extend(rb.colliders().iter().copied());
                // The bottom run goes backwards under the hull.
                axes.push(Some([-f, 0.0]));
                guards.push(Some([1.0, 0.0]));
            }
            let spring = Motor::Position { target: -sag, stiffness: k as f32, damping: damp as f32, max: None };
            let joint = slider([0.0, 1.0], [mx(cx) - hx0, 0.0], [pitch / 2.0, 0.0], [-droop, bump], spring);
            self.world.insert_impulse_joint(hull_h, h, joint);
            stations.push(id);
        }

        // The gun: tube and breech on the trunnion, the mantlet with them. Its mass is centred a little ahead of the
        // trunnion (ESTIMATE: a balanced gun, the tube's weight ahead nearly matched by the breech behind).
        let gun_kg = spec.gun_kg * share;
        let tube_r = 0.07 * kl;
        let at = |x: f32, y: f32| -> u16 {
            let xf = f * x;
            // Drawn chunkier than its collider (the toy look): a tube 0.22 m across with a muzzle block 0.36 m across.
            let tube = (0.0..barrel_m).contains(&xf) && y.abs() <= (0.11 * kl).max(s / 2.0);
            let muzzle = (barrel_m - 0.5 * kl..barrel_m).contains(&xf) && y.abs() < 0.18 * kl;
            if tube || muzzle || ((-0.2 * kl..1.05 * kl).contains(&xf) && y.abs() < 0.24 * kl) { steel } else { 0 }
        };
        let (gx0, gx1) = if f > 0.0 { (-0.2 * kl, barrel_m) } else { (-barrel_m, 0.2 * kl) };
        let gun_d = Drawing { x0: gx0, y0: -0.25 * kl, x1: gx1, y1: 0.25 * kl, at: &at };
        let gun_com = [f64::from(mx(0.5 * kl)), 0.0];
        // Tube (40%, ESTIMATE) as a rod from 0 to L, breech and cradle (60%) a block about the trunnion.
        let (tube, rest) = (0.4 * gun_kg, 0.6 * gun_kg);
        let l = f64::from(barrel_m);
        let i_tube = tube * (l * l / 12.0 + (l / 2.0 - 0.5 * f64::from(kl)).powi(2));
        let i_rest = rest * ((1.2 * f64::from(kl)).powi(2) / 12.0 + (0.5 * f64::from(kl)).powi(2));
        let gun_mass = MassProps { mass_kg: gun_kg, com_m: gun_com, inertia_kg_m2: i_tube + i_rest };
        let gun_shape = ColliderBuilder::capsule_from_endpoints(Vector::new(mx(1.2 * kl), 0.0), Vector::new(mx(barrel_m), 0.0), tube_r)
            .friction(tan(31.0 * DEG))
            .collision_groups(g);
        let (gun, gun_h) = self.add_part(&gun_d, s, gun_mass, vec![gun_shape], [origin[0] + mx(trunnion[0]), origin[1] + trunnion[1]]);
        // Elevation motor: stiff enough to hold the gun's weight about the trunnion within a fraction of a degree.
        let i_gun = gun_mass.inertia_kg_m2 + gun_kg * 0.25 * f64::from(kl * kl);
        let (gk, gc) = LAYER.gains(i_gun);
        let lim = limits(spec.elev_min as f32, spec.elev_max as f32, f);
        let elevate = Motor::Position { target: 0.0, stiffness: gk as f32, damping: gc as f32, max: None };
        let joint = axle([mx(trunnion[0]) - hx0, trunnion[1]], [-gx0, 0.25 * kl], Some(lim), Some(elevate));
        let gun_joint = self.world.insert_impulse_joint(hull_h, gun_h, joint);
        let _ = gun_h;

        // Predictive contacts a tick ahead at the governed speed: a 53 kg station meeting a wall unseen until it is
        // 10 cm in is pushed out at the solver's corrective speed, and its joint hands that to the hull, a rebound from
        // a wall the tank should have stopped against.
        let ahead = 1.5 * spec.governed_m_s as f32 / settings.tick_hz as f32;
        for b in self.bodies.iter().rev().take(STATIONS + 2) {
            if let Some(rb) = self.world.bodies.get_mut(b.handle) {
                rb.set_soft_ccd_prediction(ahead);
            }
        }
        for ((h, axis), guard) in belts.into_iter().zip(axes).zip(guards) {
            self.belts.insert(h, Belt { facing: f, speed_m_s: 0.0, axis, guard, cap: f32::INFINITY });
        }
        self.vehicles.push(Vehicle {
            id: vid,
            kind: "Tank",
            spec: Some(spec),
            lay: Lay {
                elev_min: spec.elev_min as f32,
                elev_max: spec.elev_max as f32,
                elev_rate: spec.elev_rate as f32,
                trunnion: [-gx0, 0.25 * kl],
                barrel_m,
                target: None,
                wanted: 0.0,
            },
            facing: f,
            share,
            weight_n: spec.mass_kg * share * f64::from(settings.gravity_m_s2),
            hull,
            stations,
            gun: Some(gun),
            throttle: 0.0,
            elevate: 0.0,
            elevation: 0.0,
            gun_joint: Some(gun_joint),
            rock_n: 0.0,
            loose_n: Vec::new(),
            belt_m_s: 0.0,
            cap_n: 0.0,
            loose_t_n: 0.0,
        });
        Some(vid)
    }

    pub fn vehicles(&self) -> &[Vehicle] {
        &self.vehicles
    }

    /// The driver's and layer's commands, each -1 to 1, held until changed. Laying by rate drops any aim point.
    pub fn steer(&mut self, vehicle: u32, throttle: f32, elevate: f32) {
        if let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vehicle) {
            v.throttle = if v.spec.is_some() { throttle.clamp(-1.0, 1.0) } else { 0.0 };
            v.elevate = elevate.clamp(-1.0, 1.0);
            if elevate != 0.0 {
                v.lay.target = None;
            }
            if let Some(rb) = self.bodies.iter().find(|b| b.id == v.hull).and_then(|b| self.world.bodies.get_mut(b.handle))
                && (throttle != 0.0 || elevate != 0.0)
            {
                rb.wake_up(true);
            }
        }
    }

    /// Lays vehicle `vehicle`'s gun toward the world point `target`, m, at its slew rate within its limits, held until
    /// changed; None leaves the gun where it is, for the layer's rate.
    pub fn aim(&mut self, vehicle: u32, target: Option<[f32; 2]>) {
        let Some(v) = self.vehicles.iter_mut().find(|v| v.id == vehicle) else { return };
        v.lay.target = target.filter(|t| t[0].is_finite() && t[1].is_finite());
        if target.is_some() {
            v.elevate = 0.0;
        }
        let gun = v.gun;
        if let Some(rb) = self.bodies.iter().find(|b| Some(b.id) == gun).and_then(|b| self.world.bodies.get_mut(b.handle)) {
            rb.wake_up(true);
        }
    }

    /// Removes a vehicle and all its parts.
    pub fn remove_vehicle(&mut self, vehicle: u32) {
        let Some(i) = self.vehicles.iter().position(|v| v.id == vehicle) else { return };
        let v = self.vehicles.remove(i);
        let parts: Vec<u32> = std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun).collect();
        let world = &mut self.world;
        let belts = &mut self.belts;
        self.bodies.retain(|b| {
            let gone = parts.contains(&b.id);
            if gone {
                if let Some(rb) = world.bodies.get(b.handle) {
                    for c in rb.colliders() {
                        belts.remove(c);
                    }
                }
                world.remove_body(b.handle);
            }
            !gone
        });
        self.reindex();
    }

    /// Where the gun's muzzle is and which way it points, and the gun's own velocity there; None without a gun.
    pub fn muzzle(&self, vehicle: u32) -> Option<([f32; 2], [f32; 2], [f32; 2])> {
        let v = self.vehicles.iter().find(|v| v.id == vehicle)?;
        let gun = v.gun?;
        let (_, p) = self.get(gun)?;
        let local = [v.lay.trunnion[0] + v.facing * v.lay.barrel_m, v.lay.trunnion[1]];
        let (at, vel) = self.point_motion(gun, local)?;
        Some((at, [v.facing * p.cos, v.facing * p.sin], vel))
    }

    /// Fires the gun with the class's own round: the hull's slice takes the round's momentum backwards. Returns the
    /// muzzle, the direction, and the round's mass and speed.
    pub fn fire(&mut self, vehicle: u32) -> Option<([f32; 2], [f32; 2], f32, f32)> {
        let (at, dir, _) = self.muzzle(vehicle)?;
        let spec = self.vehicles.iter().find(|v| v.id == vehicle)?.spec?;
        self.recoil(vehicle, dir, (spec.round_kg * spec.muzzle_m_s) as f32).then_some((at, dir, spec.round_kg as f32, spec.muzzle_m_s as f32))
    }

    /// A round of momentum `round_ns` (the whole round's, m v) leaving along `dir`: the slice's share of it backwards
    /// as an impulse on the gun at the trunnion (the recoil system hands it to the hull through the trunnion and motor).
    pub fn recoil(&mut self, vehicle: u32, dir: [f32; 2], round_ns: f32) -> bool {
        self.recoil_ns(vehicle, [dir[0] * round_ns, dir[1] * round_ns])
    }

    /// What left the muzzle carried momentum `p_ns` (the whole of it, every pellet's m v summed): the slice's share of it
    /// backwards as an impulse on the gun at the trunnion, so the host and what it fired carry no momentum between them.
    pub fn recoil_ns(&mut self, vehicle: u32, p_ns: [f32; 2]) -> bool {
        let Some(v) = self.vehicles.iter().find(|v| v.id == vehicle) else { return false };
        let (Some(gun), share) = (v.gun, v.share as f32) else { return false };
        let Some(rb) = self.bodies.iter().find(|b| b.id == gun).and_then(|b| self.world.bodies.get_mut(b.handle)) else { return false };
        rb.apply_impulse(Vector::new(-p_ns[0] * share, -p_ns[1] * share), true);
        true
    }

    /// The matter's push on each station this tick, N, as the GPU measured it (body id, force): the traction on
    /// loose ground follows from it. Returns the reactions for the grains under the shoes.
    pub fn loose_ground(&mut self, pushes: &[(u32, [f32; 2])], dt: f32, s: f32, grain_kg_m3: f32) -> Vec<Reaction> {
        let mut out = Vec::new();
        let poses: HashMap<u32, Pose> = self.iter().map(|(b, p)| (b.id, p)).collect();
        for vi in 0..self.vehicles.len() {
            let v = &self.vehicles[vi];
            let Some(hull) = poses.get(&v.hull).copied() else { continue };
            let fwd = [v.facing * hull.cos, v.facing * hull.sin];
            let up = [-hull.sin, hull.cos];
            let mut loads = Vec::new();
            // The hull on its footprint (#258), and any station whose wheel the grains reach and rapier does not.
            for &st in std::iter::once(&v.hull).chain(&v.stations) {
                let Some(f) = pushes.iter().find(|p| p.0 == st).map(|p| p.1) else { continue };
                let n = f[0] * up[0] + f[1] * up[1];
                if n > 0.0 && (st == v.hull || !self.touches_ground(st)) {
                    loads.push((st, n));
                }
            }
            let v = &mut self.vehicles[vi];
            v.loose_n = loads.clone();
            v.loose_t_n = 0.0;
            let total: f32 = loads.iter().map(|l| l.1).sum();
            if total <= 0.0 {
                continue;
            }
            let (target, cap) = drive_law(v, hull.vx_m_s.hypot(hull.vy_m_s), total + v.rock_n);
            let Some(spec) = v.spec else { continue };
            let mass = (spec.mass_kg * v.share) as f32;
            let vf = hull.vx_m_s * fwd[0] + hull.vy_m_s * fwd[1];
            // Deadbeat: the force that would bring the slice to the belt's speed this tick, shared by the loads.
            let need = mass * (target - vf) / dt * total / (total + v.rock_n);
            // ESTIMATE: loose ground's Coulomb friction is sand's, tan 33 degrees (the GPU's push carries no material).
            let mu = tan(33.0 * DEG);
            for (st, n) in loads {
                let t = (need * n / total).clamp(-mu.min(cap) * n, mu.min(cap) * n);
                v.loose_t_n += t;
                let Some(p) = poses.get(&st) else { continue };
                let force = [fwd[0] * t, fwd[1] * t];
                // Under the footprint, or under the wheel: a station's frame origin is its mask's bottom-left corner.
                let pitch = PITCH * spec.k;
                let [x0, y0, x1, y1] = if st == v.hull {
                    footprint(spec.k).under(p, v.facing, s, LAYER_PX * s)
                } else {
                    [p.x_m.min(p.x_m + pitch * p.cos), p.y_m - LAYER_PX * s, p.x_m.max(p.x_m + pitch * p.cos), p.y_m + pitch * p.sin.max(0.0) + s * 0.5]
                };
                let layer_kg = grain_kg_m3 * (x1 - x0) * (y1 - y0) * s;
                out.push(Reaction { rect_m: [x0, y0, x1, y1], dv_m_s: [-force[0] * dt / layer_kg, -force[1] * dt / layer_kg] });
                self.pending.push((st, force));
            }
        }
        out
    }

    /// For the record: each contact of a vehicle's parts as (part id, collider index on the part, world point, normal
    /// out of the part, normal impulse N s), and each station's height above the hull frame, m.
    pub fn track_contacts(&self, vehicle: u32) -> (Vec<TrackContact>, Vec<f32>) {
        let mut out = Vec::new();
        let mut heights = Vec::new();
        let Some(v) = self.vehicles.iter().find(|v| v.id == vehicle) else { return (out, heights) };
        let hull = self.get(v.hull).map(|(_, p)| p);
        for id in std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun) {
            let Some((b, p)) = self.get(id) else { continue };
            if let (Some(h), true) = (hull, v.stations.contains(&id)) {
                heights.push(-(p.x_m - h.x_m) * h.sin + (p.y_m - h.y_m) * h.cos);
            }
            let Some(rb) = self.world.bodies.get(b.handle) else { continue };
            for (ci, c) in rb.colliders().iter().enumerate() {
                for pair in self.world.narrow_phase.contact_pairs_with(*c) {
                    let first = pair.collider1 == *c;
                    for m in &pair.manifolds {
                        let n = if first { m.data.normal } else { -m.data.normal };
                        for pt in &m.points {
                            let local = if first { pt.local_p1 } else { pt.local_p2 };
                            let w = rb.position() * local;
                            out.push((id, ci, [w.x, w.y], [n.x, n.y], pt.data.impulse));
                        }
                    }
                }
            }
        }
        (out, heights)
    }

    /// Whether a part has a rapier contact with anything outside its vehicle.
    fn touches_ground(&self, part: u32) -> bool {
        let Some(b) = self.bodies.iter().find(|b| b.id == part) else { return false };
        let Some(rb) = self.world.bodies.get(b.handle) else { return false };
        rb.colliders().iter().any(|c| self.world.narrow_phase.contact_pairs_with(*c).any(|p| p.has_any_active_contact()))
    }

    /// Before a rigid step: drop vehicles whose hull is gone, set the belts from each drive, push the loose-ground
    /// traction, and move each gun's ordered elevation.
    pub(crate) fn drive_vehicles(&mut self, dt: f32) {
        let alive: Vec<u32> = self.vehicles.iter().filter(|v| !self.bodies.iter().any(|b| b.id == v.hull)).map(|v| v.id).collect();
        for id in alive {
            self.remove_vehicle(id);
        }
        for (id, f) in std::mem::take(&mut self.pending) {
            let Some(b) = self.bodies.iter().find(|b| b.id == id) else { continue };
            if let Some(rb) = self.world.bodies.get_mut(b.handle) {
                rb.add_force(Vector::new(f[0], f[1]), true);
                self.forced.push(b.handle);
            }
        }
        let poses: HashMap<u32, Pose> = self.iter().map(|(b, p)| (b.id, p)).collect();
        for vi in 0..self.vehicles.len() {
            let v = &self.vehicles[vi];
            let Some(hull) = poses.get(&v.hull).copied() else { continue };
            let parts: Vec<u32> = std::iter::once(v.hull).chain(v.stations.iter().copied()).collect();
            // Where the trunnion is now, for laying on a point.
            let gun_at = v.gun.and_then(|g| poses.get(&g)).map(|p| {
                let t = v.lay.trunnion;
                [p.x_m + t[0] * p.cos - t[1] * p.sin, p.y_m + t[0] * p.sin + t[1] * p.cos]
            });
            // Rapier's normal load on the track last step, N.
            let mut rock = 0.0f32;
            for b in self.bodies.iter().filter(|b| parts.contains(&b.id)) {
                let Some(rb) = self.world.bodies.get(b.handle) else { continue };
                for c in rb.colliders().iter().filter(|c| self.belts.contains_key(c)) {
                    for pair in self.world.narrow_phase.contact_pairs_with(*c) {
                        rock += pair.manifolds.iter().flat_map(|m| m.points.iter()).map(|p| p.data.impulse).sum::<f32>();
                    }
                }
            }
            let rock = rock / dt;
            let loose: f32 = v.loose_n.iter().map(|l| l.1).sum();
            let v = &mut self.vehicles[vi];
            v.rock_n = rock;
            let (target, cap) = drive_law(v, hull.vx_m_s.hypot(hull.vy_m_s), rock + loose);
            v.belt_m_s = target;
            v.cap_n = if cap.is_finite() { cap * (rock + loose) } else { f32::INFINITY };
            let lay = v.lay;
            let step = lay.elev_rate * dt;
            v.elevation = match (lay.target, gun_at) {
                (Some(t), Some(trunnion)) => {
                    let want = elevation_to(trunnion, t, hull.sin.atan2(hull.cos), v.facing, (lay.elev_min, lay.elev_max));
                    v.lay.wanted = want;
                    v.elevation + (want - v.elevation).clamp(-step, step)
                }
                _ => v.elevation + v.elevate * step,
            }
            .clamp(lay.elev_min, lay.elev_max);
            let (elev, facing, joint) = (v.elevation, v.facing, v.gun_joint);
            for b in self.bodies.iter().filter(|b| parts.contains(&b.id)) {
                let Some(rb) = self.world.bodies.get(b.handle) else { continue };
                for c in rb.colliders() {
                    if let Some(belt) = self.belts.get_mut(c) {
                        belt.speed_m_s = target;
                        belt.cap = cap;
                    }
                }
            }
            if let Some(j) = joint.and_then(|j| self.world.impulse_joints.get_mut(j, true))
                && let Some(m) = j.data.motor(JointAxis::AngX)
            {
                let (stiff, damp) = (m.stiffness, m.damping);
                j.data.set_motor_position(JointAxis::AngX, elev * facing, stiff, damp);
            }
        }
    }
}

/// The drive law: the belt's speed and the friction coefficient the engine allows over a load of `load_n`, for a hull
/// moving `speed` m/s. On the throttle: eta P / max(speed, V_FLOOR), at most the lowest gear's pull, less rolling
/// resistance, over the load; the power is taken over the hull's whole speed, since a track pulling the tank up a face
/// does work too. Off the throttle: the brakes hold the belt to the hull, no cap past Coulomb's.
fn drive_law(v: &Vehicle, speed: f32, load_n: f32) -> (f32, f32) {
    let Some(sp) = v.spec else { return (0.0, f32::INFINITY) };
    if v.throttle == 0.0 {
        return (0.0, f32::INFINITY);
    }
    let target = if v.throttle > 0.0 { v.throttle * sp.governed_m_s as f32 } else { v.throttle * sp.reverse_m_s as f32 };
    if load_n <= 0.0 {
        return (target, 0.0);
    }
    // The throttle asks for a speed; the transmission gives the engine's full power toward it, as a driver crawling up
    // a step does in a low gear.
    let engine = (sp.driveline_eff * sp.power_w * v.share / f64::from(speed).max(V_FLOOR * f64::from(sp.k).sqrt())).min(sp.max_tractive * v.weight_n);
    let net = (engine - sp.rolling * f64::from(load_n)).max(0.0);
    (target, (net / f64::from(load_n)) as f32)
}

/// The rapier hooks for a step: the ground's seams, then the belts.
pub(crate) struct Hooks<'a> {
    pub seams: crate::seams::Seams<'a>,
    pub belts: &'a HashMap<ColliderHandle, Belt>,
    pub tyres: &'a HashMap<ColliderHandle, f32>,
}

impl Hooks<'_> {
    fn ground(&self, x_m: f32, y_m: f32) -> bool {
        let s = self.seams.pixel_m;
        let p = self.seams.world.pixel((x_m / s).floor() as i32, (y_m / s).floor() as i32);
        p.material.0 != 0 && p.flags & jp_world::FLAG_ANCHORED != 0
    }

    /// A rounded track part on a seam meets the corner of the next ground rectangle, and the normal there leans along
    /// the floor: on a flat floor the solver then pushes the track up and back off a corner that is not there. When
    /// the pixel beside the corner, along the face, is ground too, the corner is inside a face and the normal is the
    /// face's. A corner with air beside it is a real edge, a step's lip, and keeps its leaning normal.
    fn flatten_corner(&self, c: &mut ContactModificationContext, track_first: bool) {
        let ground = if track_first { c.collider2 } else { c.collider1 };
        let Some(co) = c.colliders.get(ground) else { return };
        if co.parent().is_some() {
            return;
        }
        let sub = if track_first { c.manifold.subshape2 } else { c.manifold.subshape1 };
        let Some((pose, shape)) = co.shape().as_compound().and_then(|k| k.shapes().get(sub as usize)) else { return };
        let Some(cuboid) = shape.as_cuboid() else { return };
        let (centre, half) = (co.translation() + pose.translation, cuboid.half_extents);
        // Out of the ground.
        let g = if track_first { -*c.normal } else { *c.normal };
        if g.x.abs() < 1e-3 || g.y.abs() < 1e-3 {
            return;
        }
        let h = self.seams.pixel_m / 2.0;
        let corner = Vector::new(centre.x + half.x.copysign(g.x), centre.y + half.y.copysign(g.y));
        let face = if g.y.abs() >= g.x.abs() {
            // Top or bottom face: the pixel across the side, in the face's row.
            self.ground(corner.x + h.copysign(g.x), corner.y - h.copysign(g.y)).then(|| Vector::new(0.0, g.y.signum()))
        } else {
            self.ground(corner.x - h.copysign(g.x), corner.y + h.copysign(g.y)).then(|| Vector::new(g.x.signum(), 0.0))
        };
        if let Some(f) = face {
            *c.normal = if track_first { -f } else { f };
        }
    }
}

impl PhysicsHooks for Hooks<'_> {
    fn modify_solver_contacts(&self, c: &mut ContactModificationContext) {
        self.seams.modify_solver_contacts(c);
        if let Some((r, first)) = self.tyres.get(&c.collider1).map(|r| (*r, true)).or_else(|| self.tyres.get(&c.collider2).map(|r| (*r, false))) {
            return crate::machine_tyre::ride(self.seams.world, self.seams.pixel_m, c, first, r);
        }
        let (belt, first) = match (self.belts.get(&c.collider1), self.belts.get(&c.collider2)) {
            (Some(b), None) => (*b, true),
            (None, Some(b)) => (*b, false),
            _ => return,
        };
        self.flatten_corner(c, first);
        // The normal points from collider 1 to 2: out of the track when the track is first.
        let out = if first { *c.normal } else { -*c.normal };
        // Driving forward turns the loop clockwise for a tank facing +x. Round the sprocket and idler the surface at
        // outward normal n moves along (n.y, -n.x). On a straight run it moves along the run, whatever the normal: a
        // contact on a ground corner tilts the normal, and the run's speed taken along that tilt would lift the tank.
        let track = c.colliders.get(if first { c.collider1 } else { c.collider2 });
        // A station's shoe meeting a wall head on: the run ahead of it, the idler and the hull take that wall. A station
        // is 1/120 of the hull, and a head-on contact on it, handed to the hull through the joint, came back as a
        // rebound faster than the tank arrived.
        if let (Some(g), Some(co)) = (belt.guard, track)
            && (co.rotation() * Vector::new(g[0], g[1])).dot(out).abs() > 0.7
        {
            c.solver_contacts.clear();
            return;
        }
        let tangent = Vector::new(out.y, -out.x);
        let along = match (belt.axis, track) {
            (Some(a), Some(co)) => {
                let a = co.rotation() * Vector::new(a[0], a[1]);
                a.dot(tangent) * belt.speed_m_s
            }
            _ => belt.facing * belt.speed_m_s,
        };
        let surface = tangent * along;
        let tv = if first { surface } else { -surface };
        *c.friction = c.friction.min(belt.cap);
        for sc in c.solver_contacts.iter_mut() {
            sc.tangent_velocity = tv;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rigid solver's mass and inertia of every part are the slice's (pixel-game-4#223): no collider adds its
    /// own, so the tank weighs 55.15 t x share and a push made as a force over `mass` (`kick`) makes the change asked.
    #[test]
    fn the_rigid_solver_carries_exactly_the_slices_mass() {
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m) = (0.15, 0.15);
        let mut b = Bodies::default();
        let v = b.add_tank(&table, &settings, MBT, 10.0, 3.0, 1.0).unwrap();
        b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
        let share = b.vehicles().iter().find(|x| x.id == v).unwrap().share;
        let mut sum = 0.0;
        for body in &b.bodies {
            let rb = b.world.bodies.get(body.handle).unwrap();
            assert!((f64::from(rb.mass()) - body.mass.mass_kg).abs() < 1e-6 * body.mass.mass_kg, "part {}", body.id);
            let i = f64::from(rb.mass_properties().local_mprops.principal_inertia());
            assert!((i - body.mass.inertia_kg_m2).abs() < 1e-5 * body.mass.inertia_kg_m2, "part {} inertia", body.id);
            sum += body.mass.mass_kg;
        }
        assert!((sum - MBT.mass_kg * share).abs() < 1e-6, "slice {sum} kg");
    }
}
