//! A charge going off (pixel-game-4#113 and the first of #114): W kg of TNT equivalent releases W x 4.184 MJ, shared
//! out in a closed account. The world is a slab one pixel thick through a three-dimensional event, so each share is
//! reckoned in three dimensions and the slab takes its slice of it: for a hemisphere or sphere of radius r cut through
//! its centre, the slice s thick holds 3 s / (4 r) of the volume.
//!
//! - Bonds: `crater_share` of the energy breaks a hemisphere of ground whose volume times the ground's cratering
//!   energy a cubic metre (`crater_pa`, else `impact_pa`, ADR 0064) is that share, so the crater's radius is (3 eta E / (2 pi sigma))^(1/3): cube-root
//!   scaling in the charge, as Hopkinson-Cranz has it, and smaller in stronger ground. The crater is grown per
//!   direction (pixel-game-4#89, [`rays`]): each ray spends its share on what it passes through, so in layers it runs
//!   on through soil, stops at much stiffer ground, and hands what it did not spend to the rays still going.
//!   Loose ground and liquid inside it are thrown with the rest rather than broken.
//! - Throw: `throw_share` goes to the broken ground as speed outward, the same for every piece: v = (2 eta E / M)^(1/2)
//!   with M the three-dimensional crater's mass. The crater grows as a [`Heave`] over several ticks, moving what it
//!   takes no faster than the solver's calm speed; the throw it does not carry goes to the air.
//! - Heat: `heat_share` goes into the air as the fireball, a puff of hot gas with the detonation's soot.
//! - Air: the rest is the air shock, which this round does not yet put into the matter (the scaled-distance impulse is
//!   #114's next step); it is booked so the account closes. Rigid bodies take its push (pixel-game-4#248, [`push`]):
//!   the products' momentum, a lower bound of the blast's impulse, shared along the rays to the first body each meets.
//!   The crater's rays stop at a body as at ground nothing breaks.

use serde::Deserialize;

use crate::heave::{HEAVE_MAX_M_S, HEAVE_TICKS_MAX, HEAVE_TICKS_MIN, Heave};
use crate::{Cell, Kind, Matter, cell};

/// Pixels from the charge a crater reaches, at most: a fixed ceiling on the march, whatever the charge.
pub const CRATER_MAX_PX: i32 = 64;
/// Rays the crater is grown along (a game choice): at the ceiling's reach neighbours are six pixels apart, about the
/// grain of a crater's rim.
pub const RAYS: usize = 64;
/// A ray's step, px: half a pixel, so no pixel on its line is skipped.
const RAY_STEP_PX: f32 = 0.5;
/// Open air a ray crosses before it is out of the ground, m (a game choice: about a small charge's crater, so a
/// charge's own hole or a crack is not the open, and the rays skimming the surface from a charge seated on it reach
/// the ground and open the crater's rim). Its share goes to the rays still in the ground, so a charge at the surface
/// breaks the hemisphere of [`crater_radius_m`] and one buried breaks the sphere.
/// At a world scale k (pixel-game-4#218) it is k times as far: the palette's small charge there is k^3 the TNT and its
/// crater k times the size (`world_scale`), the same pixels.
const VENT_M: f64 = 0.1;
/// Ground at least this many times as resistant as the charge's seat turns a ray back (a game choice: at a layer of
/// much stiffer ground most of the wave reflects, as at any impedance mismatch; rock under packed soil is fourfold,
/// concrete twice and a third, packed sand over packed soil not quite once)...
const HARD_RATIO: f64 = 2.0;
/// ...once it has cracked this far into it, m: a little more than a solver cell at the coarsest pixel. k times as far
/// at a world scale k, as `VENT_M`.
const CRACK_M: f64 = 0.02;
/// The seat is looked for this many pixels round the charge.
const SEAT_PX: i32 = 2;

/// The charge's row in `data/guns.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Energy of TNT, J/kg.
    pub tnt_j_kg: f32,
    pub crater_share: f32,
    pub throw_share: f32,
    pub heat_share: f32,
    /// Soot a kilogram of charge leaves, kg.
    pub soot_kg_kg: f32,
    /// The fireball's radius per cube root of the charge, m/kg^(1/3).
    pub fireball_m_kg3: f32,
    /// The charge-slider's ends, g TNT equivalent.
    pub charge_min_g: f32,
    pub charge_max_g: f32,
    pub source: String,
}

/// What a charge did, its shares in three dimensions (J) and what the slab saw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blast {
    pub energy_j: f64,
    pub bond_j: f64,
    pub throw_j: f64,
    pub heat_j: f64,
    pub air_j: f64,
    /// Fragment kinetic energy relative to the munition, debited from the unresolved air share by Flight.
    pub fragment_j: f64,
    /// Ground cells broken in the slab, loose pixels thrown, and the mass of both, kg.
    pub cells: u32,
    pub loose: u32,
    pub broken_kg: f64,
    /// The broken ground's speed outward, m/s.
    pub throw_m_s: f32,
    /// The fireball: x, y world pixels, radius m, soot kg and heat J for the slab's air.
    pub puff: [f32; 5],
    /// The crater's furthest reach, m (for the checks).
    pub reach_m: f32,
    /// The push the bodies met took, N s, whole objects' (a vehicle's slice takes its share), and the rays that met one.
    pub body_ns: [f32; 2],
    pub body_rays: u32,
}

/// Radius of the hemisphere `share` of `energy_j` breaks in ground of impact energy `sigma` J/m³, m; zero for ground
/// nothing breaks.
pub fn crater_radius_m(energy_j: f64, share: f32, sigma: f32) -> f64 {
    if sigma <= 0.0 {
        return 0.0;
    }
    (3.0 * f64::from(share) * energy_j / (2.0 * std::f64::consts::PI * f64::from(sigma))).cbrt()
}

/// `w_kg` of TNT equivalent going off at (x, y) world pixels in a world stepped `dt` s a tick: the account, and the
/// crater as a heave that grows over the coming ticks (pixel-game-4#89). Nothing in the world has moved yet; step the
/// heave from this tick on.
pub fn detonate(m: &impl Matter, row: &Row, (x, y): (f32, f32), w_kg: f32, dt: f32) -> (Blast, Heave) {
    let w_kg = w_kg.max(0.0);
    let e = f64::from(w_kg) * f64::from(row.tnt_j_kg);
    let s = f64::from(m.pixel_m());
    let mut b = Blast { energy_j: e, ..Blast::default() };
    let (reach, unspent) = rays(m, (x, y), f64::from(row.crater_share) * e);
    let mut heave = Heave::new((x, y), reach, 0.0, 1);
    let (cells, loose) = heave.crater(m);
    let density = |&(px, py): &(i32, i32)| m.props(cell(m, px, py).material).map_or(0.0, |p| f64::from(p.density_kg_m3));
    let n = cells.iter().map(|c| c.1.len()).sum::<usize>() + loose.len();
    b.broken_kg = (cells.iter().flat_map(|c| c.1.iter()).map(density).sum::<f64>() + loose.iter().map(density).sum::<f64>()) * s * s * s;
    b.cells = cells.len() as u32;
    b.loose = loose.len() as u32;
    let rc = f64::from(heave.reach_px()) * s;
    b.reach_m = rc as f32;
    // The three-dimensional shares; bonds and throw only where there was a crater, the bonds less what no ray could
    // spend. The crater's mass in three dimensions is its hemisphere at the mean density of what broke. The heave
    // moves it at the throw's speed or the solver's calm, whichever is less (a game choice: past calm every particle
    // costs the whole world another substep, #89).
    if n > 0 && rc > 0.0 {
        let rho = b.broken_kg / (n as f64 * s * s * s);
        b.bond_j = f64::from(row.crater_share) * e - unspent;
        let mass_3d = rho * 2.0 / 3.0 * std::f64::consts::PI * rc.powi(3);
        let full = (2.0 * f64::from(row.throw_share) * e / mass_3d).sqrt() as f32;
        // A crater mostly of loose matter (grains, liquid) throws no faster than the fast edge of its curtain, the
        // fastest twentieth of sand's ejecta (Housen and Holsapple 2011, case C4): as sqrt(g R), so the throw lands in
        // the same pixels at every world scale. The heave moves all it takes at one speed; this is the top of the range
        // the paper gives (docs/plans/ejecta.md). Broken ground is in the strength regime, whose speeds keep to m/s.
        let ground_px = cells.iter().map(|c| c.1.len()).sum::<usize>();
        let curtain = if loose.len() > ground_px { crate::ejecta::SAND.p95() * crate::ejecta::froude_m_s(m.gravity_m_s2(), rc as f32) } else { f32::INFINITY };
        let v = full.min(m.calm_m_s()).min(HEAVE_MAX_M_S).min(curtain);
        b.throw_m_s = v;
        b.throw_j = 0.5 * mass_3d * f64::from(v) * f64::from(v);
        let ticks = ((rc / (f64::from(v) * f64::from(dt.max(1e-6)))).ceil() as u32).clamp(HEAVE_TICKS_MIN, HEAVE_TICKS_MAX);
        heave = Heave::new((x, y), heave.reach, v, ticks);
    }
    b.heat_j = f64::from(row.heat_share) * e;
    b.air_j = e - b.bond_j - b.throw_j - b.heat_j;
    // The fireball's slice of the heat, and of the soot.
    let rf = f64::from(row.fireball_m_kg3) * f64::from(w_kg).cbrt();
    let slice = if rf > 0.0 { (3.0 * s / (4.0 * rf)).min(1.0) } else { 0.0 };
    b.puff = [x, y, rf as f32, (f64::from(w_kg * row.soot_kg_kg) * slice) as f32, (b.heat_j * slice) as f32];
    (b, heave)
}

/// What a pixel costs a ray, J/m³: nothing for the open, its cratering energy for ground and loose ground, and for a
/// liquid at least the kinetic energy a cubic metre of it takes at the heave's top speed. `None` for what nothing
/// breaks.
pub(crate) fn resistance(m: &impl Matter, c: Cell) -> Option<f64> {
    let p = m.props(c.material);
    match c.kind {
        Kind::Empty => Some(0.0),
        Kind::Ground | Kind::Grains => p.filter(|p| p.impact_pa > 0.0).map(|p| f64::from(if p.crater_pa > 0.0 { p.crater_pa } else { p.impact_pa })),
        Kind::Liquid => p.map(|p| f64::from(p.impact_pa).max(0.5 * f64::from(p.density_kg_m3) * f64::from(HEAVE_MAX_M_S).powi(2))),
    }
}

/// Rounds of hand-over at most: what the rays turned back still carry is shared among those that ran out of energy,
/// which march on with it; a few rounds leave less than a step's cost.
const HANDOVER_ROUNDS: usize = 8;

/// One ray's march so far.
#[derive(Clone, Copy, Default)]
struct Ray {
    /// Steps taken, energy left (J), open air crossed since the ground (m), where it met hard ground (m), reach (px).
    k: usize,
    energy: f64,
    open_m: f64,
    hard_from: Option<f64>,
    reach: f32,
    /// Turned back for good (vented, hard or unbreakable ground, the world's edge), not merely out of energy.
    blocked: bool,
}

/// The crater's reach along each of the [`RAYS`], px, and the energy no ray could spend, J. Each ray starts with its
/// share of `energy_j` and spends, a step at a time, the resistance of what it passes through times the cone it sweeps
/// in three dimensions, (4 pi / RAYS) (r2³ - r1³) / 3. A ray is turned back at what nothing breaks, past the world's
/// edge, [`VENT_M`] out into the open, or [`CRACK_M`] into ground [`HARD_RATIO`] times as resistant as the charge's
/// seat; what it still carries goes, in rounds, to the rays that ran out of energy, which march on with it (a stiff
/// layer reflects the blast back into the soft one). Every ray is marched in index order, so it is deterministic.
pub fn rays(m: &impl Matter, (x, y): (f32, f32), energy_j: f64) -> (Vec<f32>, f64) {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    // The seat: the softest breakable ground or loose ground the charge touches, but for the debris of ground it
    // touches: a round's own chips back in its bore are not a softer bed, the charge sits in what it broke
    // (pixel-game-4#281: concrete's gravel in an rpg's bore made the concrete hard and the burst broke nothing).
    let touched: Vec<Cell> = (-SEAT_PX..=SEAT_PX)
        .flat_map(|dy| (-SEAT_PX..=SEAT_PX).map(move |dx| (cx + dx, cy + dy)))
        .filter(|&(px, py)| inside(m, px, py))
        .map(|(px, py)| cell(m, px, py))
        .filter(|c| matches!(c.kind, Kind::Ground | Kind::Grains))
        .collect();
    let debris =
        |c: &Cell| c.kind == Kind::Grains && touched.iter().any(|g| g.kind == Kind::Ground && m.props(g.material).and_then(|p| p.debris) == Some(c.material));
    let seat = touched.iter().filter(|c| !debris(c)).filter_map(|&c| resistance(m, c)).reduce(f64::min);
    let mut rays = vec![Ray { energy: energy_j / RAYS as f64, ..Ray::default() }; RAYS];
    let mut pool = 0.0;
    for _ in 0..HANDOVER_ROUNDS {
        let out: Vec<usize> = (0..RAYS).filter(|&i| !rays[i].blocked).collect();
        if !out.is_empty() {
            for &i in &out {
                rays[i].energy += pool / out.len() as f64;
            }
            pool = 0.0;
        }
        for (i, ray) in rays.iter_mut().enumerate().filter(|(_, r)| !r.blocked) {
            march(m, (x, y), i, ray, seat);
            pool += ray.energy;
            ray.energy = 0.0;
        }
        if out.is_empty() || rays.iter().all(|r| r.blocked) {
            break;
        }
    }
    (rays.iter().map(|r| r.reach).collect(), pool)
}

/// Ray `i` marched on until it is turned back or cannot pay its next step.
fn march(m: &impl Matter, (x, y): (f32, f32), i: usize, ray: &mut Ray, seat: Option<f64>) {
    let (s, k) = (f64::from(m.pixel_m()), f64::from(m.world_scale()));
    let cone = 4.0 * std::f64::consts::PI / RAYS as f64 / 3.0;
    let step_m = f64::from(RAY_STEP_PX) * s;
    let a = i as f32 / RAYS as f32 * std::f32::consts::TAU;
    let steps = (CRATER_MAX_PX as f32 / RAY_STEP_PX) as usize;
    while ray.k < steps {
        let (r1, r2) = (ray.k as f64 * step_m, (ray.k + 1) as f64 * step_m);
        let r_px = (ray.k + 1) as f32 * RAY_STEP_PX;
        let (px, py) = ((x + a.cos() * r_px).floor() as i32, (y + a.sin() * r_px).floor() as i32);
        let c = cell(m, px, py);
        match resistance(m, c) {
            _ if !inside(m, px, py) => ray.blocked = true,
            _ if m.body_hit(px as f32 + 0.5, py as f32 + 0.5).is_some() => ray.blocked = true,
            None => ray.blocked = true,
            Some(_) if c.kind == Kind::Empty => {
                ray.open_m += step_m;
                ray.blocked = ray.open_m > VENT_M * k;
            }
            Some(sigma) => {
                ray.open_m = 0.0;
                let hard = c.kind == Kind::Ground && seat.is_some_and(|seat| sigma >= HARD_RATIO * seat);
                if hard && r2 - *ray.hard_from.get_or_insert(r1) > CRACK_M * k {
                    ray.blocked = true;
                } else {
                    let cost = sigma * cone * (r2.powi(3) - r1.powi(3));
                    if cost > ray.energy {
                        return;
                    }
                    ray.energy -= cost;
                    ray.reach = r_px;
                }
            }
        }
        if ray.blocked {
            return;
        }
        ray.k += 1;
    }
    ray.blocked = true;
}

/// How far the push's rays look for a body, px: four crater reaches, a fixed ceiling on the march. Past it the share a
/// ray hands a body has fallen to a few percent of what it hands one beside the charge.
pub const PUSH_MAX_PX: f32 = 4.0 * CRATER_MAX_PX as f32;

/// The air share's push on the bodies round a charge of `w_kg` going off at (x, y), world pixels (pixel-game-4#248).
/// The products, `w_kg` of gas carrying `air_j` outward, have radial momentum `P0 = (2 w E_air)^(1/2)` summed over the
/// sphere; sweeping up the air they slow but keep it (the momentum-conserving snowplow), so `P0` is the least the
/// blast can push with: the air's own pressure impulse and a reflection off the face add to it. Each of the [`RAYS`],
/// marched in half-pixel steps through the open, carries the lune of the sphere `2 pi / RAYS` wide in the plane; at
/// the first body pixel, `r` out, an object `D` deep across the plane (a vehicle's track pair, `s / share`; any other
/// body its pixel) stands in `sin(atan(D / 2r))` of that lune, and takes that share of `P0 / RAYS` along the ray at
/// that point. A ray ends at matter (the ground's share is #114's step), the world's edge or [`PUSH_MAX_PX`].
pub fn push(m: &mut impl Matter, at: (f32, f32), w_kg: f32, air_j: f64, out: &mut Blast) {
    push_with(m, at, w_kg, air_j, out, |m, id, at, p| if m.body_impulse(id, at, p) { 1.0 } else { 0.0 });
}

/// As `push`, with the body solver returning the fraction of each ray's impulse it can accept.
pub fn push_with<M: Matter>(
    m: &mut M,
    (x, y): (f32, f32),
    w_kg: f32,
    air_j: f64,
    out: &mut Blast,
    mut impulse: impl FnMut(&mut M, u32, (f32, f32), [f32; 2]) -> f32,
) {
    if !(w_kg > 0.0 && air_j > 0.0) {
        return;
    }
    let p0 = (2.0 * f64::from(w_kg) * air_j).sqrt();
    let s = m.pixel_m();
    let steps = (PUSH_MAX_PX / RAY_STEP_PX) as usize;
    for i in 0..RAYS {
        let a = i as f32 / RAYS as f32 * std::f32::consts::TAU;
        let (dx, dy) = (a.cos(), a.sin());
        for k in 1..=steps {
            let r_px = k as f32 * RAY_STEP_PX;
            let (px, py) = (x + dx * r_px, y + dy * r_px);
            let (cx, cy) = (px.floor() as i32, py.floor() as i32);
            if !inside(m, cx, cy) || m.at(cx, cy).kind != Kind::Empty {
                break;
            }
            let Some(hit) = m.body_hit(px, py) else { continue };
            let depth_m = f64::from(s / m.body_share(hit.id));
            let half = depth_m / (2.0 * f64::from(r_px * s));
            // In the plane the lune is a band `r` dTheta wide across the ray; the body stands in what its silhouette
            // covers of it and is pushed at that part's centre. Taken at the ray's own point instead, a chip a pixel
            // across took a whole band four times its width, off its centre, and spun to thousands of rad/s.
            let (t, b) = ([-dy, dx], -dy * x + dx * y);
            let hw = r_px * std::f32::consts::PI / RAYS as f32;
            let (lo, hi) = across(m, hit.id, t).map_or((b - hw, b + hw), |(e0, e1)| (e0.max(b - hw), e1.min(b + hw)));
            if hi <= lo {
                break;
            }
            let covered = f64::from((hi - lo) / (2.0 * hw));
            let at = (px + t[0] * (0.5 * (lo + hi) - b), py + t[1] * (0.5 * (lo + hi) - b));
            let p = p0 / RAYS as f64 * covered * half / (1.0 + half * half).sqrt();
            let p_ns = [(p * f64::from(dx)) as f32, (p * f64::from(dy)) as f32];
            let taken = impulse(m, hit.id, at, p_ns);
            if taken > 0.0 {
                out.body_ns = [out.body_ns[0] + p_ns[0] * taken, out.body_ns[1] + p_ns[1] * taken];
                out.body_rays += 1;
            }
            break;
        }
    }
}

/// Body `id`'s silhouette across a ray, world pixels along `t` (a unit vector): the least and most of its pixels'
/// squares, or None where the shell gives no mask.
fn across(m: &impl Matter, id: u32, t: [f32; 2]) -> Option<(f32, f32)> {
    let (mask, (_, p)) = (m.body_mask(id)?, m.body_state(id)?);
    let s = m.pixel_m();
    let (ox, oy) = (p.x_m / s, p.y_m / s);
    let (au, av) = (p.cos * t[0] + p.sin * t[1], -p.sin * t[0] + p.cos * t[1]);
    let r = 0.5 * (au.abs() + av.abs());
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for (i, &mat) in mask.material.iter().enumerate() {
        if mat == 0 {
            continue;
        }
        let (u, v) = ((i as i32 % mask.w) as f32 + 0.5, (i as i32 / mask.w) as f32 + 0.5);
        let c = ox * t[0] + oy * t[1] + u * au + v * av;
        (lo, hi) = (lo.min(c - r), hi.max(c + r));
    }
    (lo <= hi).then_some((lo, hi))
}

pub(crate) fn inside(m: &impl Matter, x: i32, y: i32) -> bool {
    let (w, h) = m.size();
    x >= 0 && y >= 0 && x < w && y < h
}
