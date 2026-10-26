//! A projectile is a body decelerated by what it is in (ADR 0066). In air it has its drag; in matter the material's
//! resistance acts on the immersed part of its nose, between the surface normal and its path while it goes in, along
//! its path once it is in, and every step's loss goes to the matter round the nose ([`Handoff`]). Rounds, fragments,
//! grenades and pixels lifted out of the grid are all bodies, marched by the same law.

use crate::guns::Projectile;
use crate::handoff::{Handoff, Lifted};
use crate::ledger::add;
use crate::resist::{air_drag, bulk_step, crushed_radius, crushed_share, grow_area, stress, surface_stress, work_damage};
use crate::{Draws, Kind, Matter, Props, cell};

/// Steps a march may take on top of a half-pixel step for each half pixel of its tick's travel: the short steps of
/// going in through a surface.
const CONTACT_STEPS_MAX: u32 = 256;
/// Halvings of a step that crossed into matter, to find the surface: to 1/64 of the step.
const SURFACE_BISECT: u32 = 6;
/// Going in, a step takes the nose at most this share of its diameter deeper, so the immersion is resolved whatever
/// the pixel's size; a reversal inside the first such step is a rigid bounce.
const CONTACT_DEPTH_SHARE: f32 = 0.1;
/// Least share of the path along the normal a contact step is sized by, so a grazing step stays a few diameters long.
const CONTACT_GRAZE_MIN: f32 = 0.05;
/// Pixels either side the surface normal is taken over.
const NORMAL_RADIUS_PX: i32 = 2;
/// A lifted pixel is a cube tumbling: its drag coefficient (Hoerner, Fluid-Dynamic Drag, 3-17, about 1.05 face on).
const CUBE_CD: f32 = 1.05;
/// Sparks (drawn, never judged) a body throws stopping in or glancing off ground, their cone, rad, and speeds, m/s:
/// `SPARK_MIN_M_S` plus a draw of up to `SPARK_DRAW_M_S`.
const SPARKS_STOP: usize = 6;
const SPARKS_RICOCHET: usize = 3;
const SPARK_SPREAD_RAD: f32 = 0.8;
const SPARK_MIN_M_S: f32 = 4.0;
const SPARK_DRAW_M_S: f32 = 10.0;
/// The kind of event a march reports, the first of its six numbers.
pub const SPARK: f32 = 2.0;

/// Where a body is against the matter it is in.
#[derive(Clone, Copy, Debug, Default)]
struct Contact {
    /// The outward normal of the surface it went in through; none in air.
    normal: Option<[f32; 2]>,
    /// The nose's depth below that surface, m; past one diameter the body is in bulk.
    depth_m: f32,
    bulk: bool,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub id: i64,
    /// World pixels, y up.
    pub x: f32,
    pub y: f32,
    /// m/s.
    pub v: [f32; 2],
    pub mass_kg: f32,
    pub diameter_m: f32,
    /// The frontal disc, and the area presented now, m2.
    pub a0_m2: f32,
    pub area_m2: f32,
    pub area_cap: f32,
    pub length_m: f32,
    /// `Y_p`, Pa: past it the nose flows, its area grows and it no longer springs back off a surface.
    pub strength_pa: f32,
    pub flowed: bool,
    pub cd_air: f32,
    pub age_s: f32,
    /// A body that comes to rest and stays (a grenade); a round under `v_solver` in matter is handed to it.
    pub rests: bool,
    /// For a pixel lifted out of the grid, its material: it returns to the grid under `v_solver`.
    pub matter: Option<u16>,
    contact: Contact,
}

impl Body {
    /// A body of projectile row `p` at world pixel (x, y) moving at `v`.
    pub fn of(p: &Projectile, id: i64, (x, y): (f32, f32), v: [f32; 2]) -> Body {
        let a0 = p.area_m2();
        Body {
            id,
            x,
            y,
            v,
            mass_kg: p.mass_kg,
            diameter_m: p.diameter_m,
            a0_m2: a0,
            area_m2: a0,
            area_cap: p.area_cap,
            length_m: p.length_m,
            strength_pa: p.strength_pa,
            flowed: false,
            cd_air: p.cd_air,
            age_s: 0.0,
            rests: false,
            matter: None,
            contact: Contact::default(),
        }
    }

    /// A pixel the hand-off lifted out of a grid of `pixel_m` pixels: a rigid cube of its mass.
    pub fn lifted(l: &Lifted, id: i64, pixel_m: f32) -> Body {
        let a = pixel_m * pixel_m;
        Body {
            id,
            x: l.x,
            y: l.y,
            v: l.v,
            mass_kg: l.mass_kg,
            diameter_m: pixel_m,
            a0_m2: a,
            area_m2: a,
            area_cap: 1.0,
            length_m: pixel_m,
            strength_pa: f32::INFINITY,
            flowed: false,
            cd_air: CUBE_CD,
            age_s: 0.0,
            rests: false,
            matter: Some(l.material),
            contact: Contact::default(),
        }
    }

    /// The same body, coming to rest where it stops and staying (a grenade).
    pub fn resting(self) -> Body {
        Body { rests: true, ..self }
    }

    pub fn speed(&self) -> f32 {
        self.v[0].hypot(self.v[1])
    }

    pub fn momentum(&self) -> [f32; 2] {
        [self.mass_kg * self.v[0], self.mass_kg * self.v[1]]
    }
}

/// One march's answer: where the body ends and its velocity, and the sparks it threw, for the page.
#[derive(Clone, Debug, Default)]
pub struct Strike {
    pub end: [f32; 4],
    /// Six numbers a spark: [`SPARK`], x, y in world pixels, vx, vy in m/s, 0.
    pub events: Vec<f32>,
    /// It turned back out of a surface it was going into.
    pub ricochet: bool,
    /// It came to rest in matter, or was handed to it.
    pub stopped: bool,
    /// It left the world.
    pub left: bool,
}

impl Strike {
    /// End then events, as the page reads it.
    pub fn floats(&self) -> Vec<f32> {
        let mut out = self.end.to_vec();
        out.extend_from_slice(&self.events);
        out
    }
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// Marches body `b` through the matter for `dt` seconds in steps of at most half a pixel, handing every loss to `h`.
pub fn march(b: &mut Body, m: &impl Matter, h: &mut Handoff, draws: &mut Draws, dt: f32) -> Strike {
    let s = m.pixel_m();
    let half = 0.5 * s;
    let (w, hh) = m.size();
    let vmax = m.v_solver();
    let mut out = Strike::default();
    let mut t = dt;
    let mut steps = 0u32;
    let cap = (b.speed() * dt / half).ceil().min(1.0e6) as u32 + CONTACT_STEPS_MAX;
    while t > 0.0 {
        let v = b.speed();
        if !(v.is_finite() && v > 0.0 && b.mass_kg > 0.0) {
            break;
        }
        if b.matter.is_some() && v <= vmax {
            break;
        }
        if steps >= cap {
            h.ledger.march_capped += 1;
            break;
        }
        steps += 1;
        let d = [b.v[0] / v, b.v[1] / v];
        let mut ds = (v * t).min(half);
        if let Some(n) = b.contact.normal
            && !b.contact.bulk
        {
            ds = ds.min(CONTACT_DEPTH_SHARE * b.diameter_m / (-dot(d, n)).abs().max(CONTACT_GRAZE_MIN));
        }
        let (nx, ny) = (b.x + d[0] * ds / s, b.y + d[1] * ds / s);
        if nx < 0.0 || ny < 0.0 || nx >= w as f32 || ny >= hh as f32 {
            (b.x, b.y) = (nx, ny);
            out.left = true;
            break;
        }
        let at = (nx.floor() as i32, ny.floor() as i32);
        let c = m.at(at.0, at.1);
        let props = if c.kind == Kind::Empty { None } else { m.props(c.material) };
        let Some(p) = props else {
            // Air: drag over the step's time.
            (b.x, b.y) = (nx, ny);
            b.contact = Contact::default();
            let dts = ds / v;
            t -= dts;
            let v1 = air_drag(v, b.cd_air, b.area_m2, b.mass_kg, dts);
            add(&mut h.ledger.to_air, [b.mass_kg * (v - v1) * d[0], b.mass_kg * (v - v1) * d[1]]);
            b.v = [d[0] * v1, d[1] * v1];
            continue;
        };
        let Some(n) = b.contact.normal else {
            // Going in: the surface by halving the step, then the entry splash in what is loose.
            let (mut lo, mut hi) = (0.0f32, ds);
            for _ in 0..SURFACE_BISECT {
                let mid = 0.5 * (lo + hi);
                let q = cell(m, (b.x + d[0] * mid / s).floor() as i32, (b.y + d[1] * mid / s).floor() as i32);
                if q.kind == Kind::Empty { lo = mid } else { hi = mid }
            }
            b.x += d[0] * lo / s;
            b.y += d[1] * lo / s;
            t -= lo / v;
            let n = normal(m, at, d);
            b.contact = Contact { normal: Some(n), depth_m: 0.0, bulk: false };
            if matches!(c.kind, Kind::Grains | Kind::Liquid) {
                h.splash(m, at, n, v, 0.5 * b.diameter_m);
            }
            continue;
        };
        // Going in, the share of the nose immersed at the middle of this step; loose grains have no strength at their
        // surface (resist::surface_stress).
        let inward = -dot(d, n);
        let depth_mid = b.contact.depth_m + 0.5 * ds * inward;
        let f = (depth_mid / b.diameter_m).clamp(0.0, 1.0);
        let sigma = if !b.contact.bulk && c.kind == Kind::Grains { surface_stress(&p, v) } else { stress(&p, v) };
        if sigma > b.strength_pa {
            b.flowed = true;
        }
        b.area_m2 = grow_area(b.area_m2, b.a0_m2, b.area_cap, ds, b.length_m, sigma, b.strength_pa);
        let v_before = b.v;
        let mut gone;
        let mut bounced = false;
        if b.contact.bulk {
            let (v1, g) = bulk_step(&p, b.area_m2, b.mass_kg, v, ds);
            gone = g;
            t -= if v1 > 0.0 { 2.0 * g / (v + v1) } else { t };
            b.v = [d[0] * v1, d[1] * v1];
        } else {
            gone = ds;
            t -= ds / v;
            if depth_mid > 0.0 {
                let rigid = depth_mid <= CONTACT_DEPTH_SHARE * b.diameter_m;
                b.v = contact(b, &p, n, d, f, sigma, ds / v, rigid);
                // Turned inside the first step: it bounced off the surface and never went in. It leaves from
                // where it met the surface along its new path, and is in air again; with no rebound left (a nose
                // that has flowed) it slides along the surface, held to it by whatever presses it there.
                bounced = rigid && b.contact.depth_m <= 0.0 && dot(b.v, n) >= 0.0 && dot(v_before, n) < 0.0;
            }
            if bounced {
                b.x += b.v[0] * ds / v / s;
                b.y += b.v[1] * ds / v / s;
                gone = 0.0;
                b.contact = Contact::default();
            } else {
                b.contact.depth_m += ds * inward;
            }
            if b.contact.depth_m >= b.diameter_m {
                b.contact.bulk = true;
            }
            if bounced || (dot(b.v, n) > 0.0 && dot(v_before, n) <= 0.0) {
                out.ricochet = true;
                if c.kind == Kind::Ground {
                    sparks(&mut out.events, draws, (b.x, b.y), n, SPARKS_RICOCHET);
                }
            }
        }
        b.x += d[0] * gone / s;
        b.y += d[1] * gone / s;
        let lost = [b.mass_kg * (v_before[0] - b.v[0]), b.mass_kg * (v_before[1] - b.v[1])];
        let de = 0.5 * b.mass_kg * (dot(v_before, v_before) - dot(b.v, b.v));
        h.give(m, at, lost);
        h.lost(de);
        if c.kind == Kind::Ground {
            damage(b, m, h, at, &p, sigma, gone, de, d);
        }
        let v1 = b.speed();
        if v1 == 0.0 || (!b.rests && b.matter.is_none() && v1 < vmax) {
            // At rest, or slow enough for the matter to carry: what it still has goes to the matter.
            h.give(m, at, b.momentum());
            h.lost(0.5 * b.mass_kg * v1 * v1);
            b.v = [0.0, 0.0];
            out.stopped = true;
            if c.kind == Kind::Ground {
                sparks(&mut out.events, draws, (b.x, b.y), n, SPARKS_STOP);
            }
            break;
        }
    }
    out.end = [b.x, b.y, b.v[0], b.v[1]];
    out
}

/// One step going in through a surface of outward normal `n` with a share `f` of the nose immersed: the resistance
/// `f A sigma` between the normal and the path, its tangent limited by Coulomb friction. Only the material's inertial
/// term (`C rho v^2 / 2`) pushes a body back out; where even the first step would turn it (`rigid`), it bounces with
/// the restitution, none once the nose has flowed. Returns the velocity after it, never faster than before.
#[allow(clippy::too_many_arguments)]
fn contact(b: &Body, p: &Props, n: [f32; 2], d: [f32; 2], f: f32, sigma: f32, dts: f32, rigid: bool) -> [f32; 2] {
    let v = b.v;
    let speed = b.speed();
    let dir = [(1.0 - f) * n[0] - f * d[0], (1.0 - f) * n[1] - f * d[1]];
    let len = dir[0].hypot(dir[1]).max(1e-12);
    let j = f * b.area_m2 * sigma * dts / len;
    let mut jn = j * dot(dir, n);
    let vn_in = (-dot(v, n)).max(0.0);
    let pn_in = b.mass_kg * vn_in;
    // A bounce needs something to turn: a body already stopped along the normal is pushed out as any other.
    let rigid = rigid && pn_in > 0.0;
    if jn > pn_in {
        if rigid {
            let e = if b.flowed { 0.0 } else { p.restitution.clamp(0.0, 1.0) };
            jn = (1.0 + e) * pn_in;
        } else {
            let inertial = 0.5 * p.resist_drag * p.density_kg_m3 * speed * speed;
            jn = pn_in + (jn - pn_in) * (inertial / sigma.max(1e-12)).min(1.0);
        }
    }
    let vt = [v[0] + vn_in * n[0], v[1] + vn_in * n[1]];
    let vt_len = vt[0].hypot(vt[1]);
    let mu = p.friction_angle_deg.to_radians().tan().max(0.0);
    let jt_drag = if rigid { f32::INFINITY } else { (j * f * dot([-d[0], -d[1]], [-vt[0], -vt[1]]) / vt_len.max(1e-12)).max(0.0) };
    let jt = jt_drag.min(mu * jn.max(0.0)).min(b.mass_kg * vt_len);
    let t = if vt_len > 0.0 { [vt[0] / vt_len, vt[1] / vt_len] } else { [0.0, 0.0] };
    let mut out = [v[0] + (jn * n[0] - jt * t[0]) / b.mass_kg, v[1] + (jn * n[1] - jt * t[1]) / b.mass_kg];
    let s1 = out[0].hypot(out[1]);
    if s1 > speed {
        out = [out[0] * speed / s1, out[1] * speed / s1];
    }
    out
}

/// Damage to the ground round the nose from one step of `gone` metres: by the crushed radius where the material is
/// brittle, by the work `de` spent in the nose's pixel where it is ductile.
#[allow(clippy::too_many_arguments)]
fn damage(b: &Body, m: &impl Matter, h: &mut Handoff, at: (i32, i32), p: &Props, sigma: f32, gone: f32, de: f32, d: [f32; 2]) {
    let s = m.pixel_m();
    if p.toughness_j_m3 > 0.0 {
        h.damage(m, at, work_damage(p, de, s));
    }
    let rc = crushed_radius(p, (b.area_m2 / core::f32::consts::PI).sqrt(), sigma);
    if rc <= 0.0 {
        return;
    }
    for j in -1..=1 {
        for i in -1..=1 {
            let q = (at.0 + i, at.1 + j);
            let r = [(q.0 as f32 + 0.5 - b.x) * s, (q.1 as f32 + 0.5 - b.y) * s];
            if dot(r, d).abs() > 0.5 * s {
                continue;
            }
            let across = (r[0] * d[1] - r[1] * d[0]).abs();
            h.damage(m, q, crushed_share(across, rc, s) * gone / s);
        }
    }
}

/// The surface's outward normal at (x, y) from the empty pixels around it, else back along the path.
fn normal(m: &impl Matter, (x, y): (i32, i32), d: [f32; 2]) -> [f32; 2] {
    let (mut nx, mut ny) = (0.0f32, 0.0f32);
    for j in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
        for i in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
            if cell(m, x + i, y + j).kind == Kind::Empty {
                nx += i as f32;
                ny += j as f32;
            }
        }
    }
    let n = nx.hypot(ny);
    if n > 0.0 && (nx * d[0] + ny * d[1]) < 0.0 { [nx / n, ny / n] } else { [-d[0], -d[1]] }
}

fn sparks(events: &mut Vec<f32>, draws: &mut Draws, (x, y): (f32, f32), n: [f32; 2], k: usize) {
    for _ in 0..k {
        let a = (draws.unit() - 0.5) * 2.0 * SPARK_SPREAD_RAD;
        let v = SPARK_MIN_M_S + SPARK_DRAW_M_S * draws.unit();
        events.extend_from_slice(&[SPARK, x, y, (n[0] * a.cos() - n[1] * a.sin()) * v, (n[0] * a.sin() + n[1] * a.cos()) * v, 0.0]);
    }
}
