//! Fixed-step sweep, contact countdown and calm ownership transfer.
use super::*;
use crate::impact::{ContactStrike, object_strike};
use crate::{Draws, Flown, Impacts, Kind};

/// Contact impulse arithmetic in f32; loss of unresolved angular/linear motion is recorded, never injected into matter.
const STOP_M_S: f32 = 0.001;

pub struct Outcome {
    pub events: Vec<Flown>,
    pub retired: bool,
    pub refused_units: u64,
    pub burnt_units: u64,
}

pub fn step(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, n: &mut Nade, gun: &Gun, dt_game: f32) -> Outcome {
    let mut out = Outcome { events: Vec::new(), retired: false, refused_units: 0, burnt_units: 0 };
    let mut p = match n.object.take() {
        Some(p) => p,
        None => match Projectile::new(m, gun, n.v[1].atan2(n.v[0])) {
            Ok(p) => {
                clear_spawn(m, n, &p);
                p
            }
            Err(_) => {
                out.retired = true;
                out.refused_units = gun.object.as_ref().map_or(0, |r| r.mass_units);
                return out;
            }
        },
    };
    let row = gun.object.as_ref().expect("projectile row");
    let previous = [n.x, n.y];
    if !p.sync(n, m) {
        out.retired = true;
        n.object = Some(p);
        return out;
    }
    let coupled = matches!(p.motion, Motion::Coupled(_));
    if coupled {
        p.travelled_m += (n.x - previous[0]).hypot(n.y - previous[1]) * m.pixel_m();
    }
    let mut dt = dt_game;
    if p.contacted && row.fuze == Fuze::Delay && n.armed {
        dt = dt.min(n.fuse_s.max(0.0));
    }
    n.age_s += dt;
    if n.armed && matches!(row.fuze, Fuze::TimedContact | Fuze::TimedLaunch) {
        n.fuse_s -= dt_game;
    }
    if coupled {
        if let Some(c) = contact::first(m, n, &p, [0.0, -m.pixel_m()], 0.0).filter(|c| c.cell.kind.solid()) {
            touch(n, &mut p, row);
            if n.armed && row.fuze == Fuze::Superquick {
                p.surface_burst_px = Some(c.at_px);
            }
        }
        countdown(n, &mut p, row, dt);
    } else {
        // Legacy RPG propulsion is replaced by axial forces in slice 1c; its single physical clock already applies here.
        let from = [n.x, n.y];
        if let Some(motor) = &gun.motor {
            out.burnt_units = fuel::consume(m, n, &mut p, motor);
            let b = crate::rocket::burn(motor, gun.mass_kg, n.age_s - dt, n.v[0].hypot(n.v[1]), dt);
            let (sin, cos) = p.angle_rad.sin_cos();
            n.v[0] += cos * b.dv;
            n.v[1] += sin * b.dv;
            let puffs = crate::rocket::exhaust(motor, b, from, from, m.pixel_m());
            if !puffs.is_empty() {
                out.events.push(Flown::Exhaust { puffs });
            }
        }
        if !gun.motor.as_ref().is_some_and(|mo| mo.holds_weight && mo.burning(n.age_s)) {
            n.v[1] -= m.gravity_m_s2() * dt;
        }
        capture::retain(m, n, &mut p, gun, dt);
        let rim = p.spin_rad_s.abs() * p.radius_m(row, gun);
        let distance = (n.v[0].hypot(n.v[1]) + rim) * dt;
        let wanted = (distance / (m.pixel_m() * 0.5)).ceil().max(1.0) as usize;
        let steps = wanted.min(SWEEP_STEPS_MAX);
        if wanted > steps {
            p.sweep_exhausted += 1;
        }
        let segment = dt / wanted as f32;
        for _ in 0..steps {
            let mut ds = segment;
            if p.contacted && row.fuze == Fuze::Delay {
                ds = ds.min(n.fuse_s.max(0.0));
            }
            let delta = n.v.map(|v| v * ds);
            let turn = p.spin_rad_s * ds;
            if let Some(c) = contact::first(m, n, &p, delta, turn) {
                let mut bored = false;
                // Poncelet and the liquid exchange give the speed after `speed * ds` of travel through the matter: in loose
                // matter the mask covers that distance on its start-of-segment velocity, not the slower one it ends on.
                let mut loose = false;
                if c.cell.kind.solid() {
                    touch(n, &mut p, row);
                    if n.armed && row.fuze == Fuze::Superquick {
                        p.surface_burst_px = Some(c.at_px);
                    }
                }
                if n.armed && n.fuse_s <= 0.0 {
                    break;
                }
                // The sweep finds the overlap at the segment's end pose, but the impulse acts on the start-of-segment
                // velocity, so the arm is turned back to the start pose. The end arm paired with the start spin leaves a
                // chord error of turn²·r/2 into the face; the start arm lifts a stopped point off by that much (#184).
                let (sin, cos) = (-turn).sin_cos();
                let arm = [cos * c.arm_m[0] - sin * c.arm_m[1], sin * c.arm_m[0] + cos * c.arm_m[1]];
                let v = [n.v[0] - p.spin_rad_s * arm[1], n.v[1] + p.spin_rad_s * arm[0]];
                let speed = v[0].hypot(v[1]);
                if speed > STOP_M_S {
                    if c.cell.kind == Kind::Liquid {
                        p.contact.wet.len_m += speed * ds;
                    }
                    let cross = (arm[0] * v[1] - arm[1] * v[0]) / speed;
                    let effective = 1.0 / (1.0 / p.mass.mass_kg as f32 + cross * cross / p.mass.inertia_kg_m2 as f32);
                    let near_surface = p.contact.wet.len_m < crate::impact::SHARE_RADIUS_LIQUID_PX * m.pixel_m();
                    let st = object_strike(
                        m,
                        im,
                        draws,
                        ContactStrike {
                            at_px: c.at_px,
                            v,
                            mass_kg: effective,
                            area_m2: contact::area_m2(&p, gun, v),
                            distance_m: speed * ds,
                            diameter_m: gun.diameter_mm * 1e-3,
                            near_surface,
                        },
                    );
                    let impulse = [effective * (st.end[2] - v[0]), effective * (st.end[3] - v[1])];
                    apply_impulse(n, &mut p, arm, impulse);
                    bored = c.cell.kind == Kind::Ground && !st.surface;
                    loose = matches!(c.cell.kind, Kind::Grains | Kind::Liquid);
                    p.contact.film_exhausted += st.film_exhausted;
                    if let Some(mut film) = st.capture {
                        film.at_px = [film.at_px[0] - n.x, film.at_px[1] - n.y];
                        p.contact.film = Some(film);
                    }
                    out.events.push(Flown::Round {
                        id: 0,
                        mass_kg: p.mass.mass_kg as f32,
                        from: c.at_px,
                        v0: speed,
                        ricochet: v[0] * st.end[2] + v[1] * st.end[3] < 0.0,
                        done: false,
                        strike: st,
                    });
                }
                // Anchored faces that survived the work are impenetrable to the mask. Loose matter is displaced by its reaction.
                let mut advance = if loose { delta } else { n.v.map(|v| v * ds) };
                let mut blocked = contact::first(m, n, &p, advance, p.spin_rad_s * ds).is_some_and(|hit| hit.cell.kind == Kind::Ground);
                // A bore keeps working the face on later segments. The surface exchange reads a smoothed normal; where that
                // calls a contact glancing or separating while a mask cell still crosses an anchored cell face, the same
                // hard-surface law resolves it against that face (#184).
                if blocked
                    && !bored
                    && let Some(x) = contact::crossing(m, n, &p, advance, p.spin_rad_s * ds)
                {
                    let u = [n.v[0] - p.spin_rad_s * x.arm_m[1], n.v[1] + p.spin_rad_s * x.arm_m[0]];
                    let speed = u[0].hypot(u[1]);
                    if speed > STOP_M_S
                        && let Some(props) = m.props(x.cell.material)
                    {
                        let cross = (x.arm_m[0] * u[1] - x.arm_m[1] * u[0]) / speed;
                        let effective = 1.0 / (1.0 / p.mass.mass_kg as f32 + cross * cross / p.mass.inertia_kg_m2 as f32);
                        let film = crate::impact::coating(m, x.at_px, x.normal);
                        let exchange = crate::impact::surface_exchange(crate::impact::SurfaceContact {
                            v: u,
                            normal: x.normal,
                            mass_kg: effective,
                            diameter_m: gun.diameter_mm * 1e-3,
                            restitution: props.restitution,
                            friction_mu: props.friction_mu,
                            coating: film.coating,
                        });
                        let end = exchange.velocity_m_s;
                        apply_impulse(n, &mut p, x.arm_m, [effective * (end[0] - u[0]), effective * (end[1] - u[1])]);
                        p.contact.film_exhausted += u32::from(film.exhausted);
                        if exchange.captured {
                            p.contact.film = Some(crate::impact::SurfaceCapture { at_px: [x.at_px[0] - n.x, x.at_px[1] - n.y], normal: x.normal });
                        }
                        out.events.push(Flown::Round {
                            id: 0,
                            mass_kg: p.mass.mass_kg as f32,
                            from: x.at_px,
                            v0: speed,
                            ricochet: u[0] * end[0] + u[1] * end[1] < 0.0,
                            done: false,
                            strike: crate::impact::Strike {
                                surface: true,
                                end: [x.at_px[0], x.at_px[1], end[0], end[1]],
                                spent_j: 0.5 * effective * (speed * speed - end[0] * end[0] - end[1] * end[1]).max(0.0),
                                ..crate::impact::Strike::default()
                            },
                        });
                        advance = n.v.map(|v| v * ds);
                        blocked = contact::first(m, n, &p, advance, p.spin_rad_s * ds).is_some_and(|hit| hit.cell.kind == Kind::Ground);
                    }
                }
                if !blocked {
                    n.x += advance[0] / m.pixel_m();
                    n.y += advance[1] / m.pixel_m();
                    p.angle_rad += p.spin_rad_s * ds;
                    p.travelled_m += advance[0].hypot(advance[1]);
                }
            } else {
                p.contact.wet = crate::impact::Wet::default();
                n.x += delta[0] / m.pixel_m();
                n.y += delta[1] / m.pixel_m();
                p.angle_rad += turn;
                p.travelled_m += delta[0].hypot(delta[1]);
            }
            countdown(n, &mut p, row, ds);
            if n.armed && n.fuse_s <= 0.0 {
                break;
            }
        }
        let speed = n.v[0].hypot(n.v[1]) + p.spin_rad_s.abs() * p.radius_m(row, gun) + m.gravity_m_s2() * dt_game;
        let touching = contact::first(m, n, &p, [0.0, 0.0], 0.0);
        // Until #209 lands, a low-St object remains in the discrete viscous evaluator, not a body in inviscid matter.
        let viscous = touching.as_ref().is_some_and(|c| {
            c.cell.kind == Kind::Liquid
                && m.props(c.cell.material).is_some_and(|props| {
                    crate::impact::wet_stokes(p.mass.mass_kg as f32, speed, gun.diameter_mm * 1e-3 * 0.5, props.viscosity_pa_s)
                        <= crate::impact::CRITICAL_STOKES
                })
        });
        if speed <= m.calm_m_s() && gun.motor.is_none() && !viscous && p.contact.film.is_none() && touching.is_none_or(|c| c.cell.kind != Kind::Ground) {
            let pose = p.pose(n, m.pixel_m());
            if let Motion::Flight(mask) = p.motion {
                p.motion = match m.body_insert(mask, pose) {
                    Ok(id) => {
                        p.handovers += 1;
                        Motion::Coupled(id)
                    }
                    Err(mask) => Motion::Flight(mask),
                };
            }
        }
    }
    heat(m, n, &mut p, row, gun, dt);
    if p.thermal.filler_k >= row.cookoff_k {
        n.armed = true;
        n.fuse_s = 0.0;
    }
    if n.age_s >= row.self_destruct_s {
        n.armed = true;
        n.fuse_s = 0.0;
    }
    let (w, h) = m.size();
    out.retired = !n.x.is_finite() || !n.y.is_finite() || w <= 0 || h <= 0;
    // GAME CHOICE: the sandbox boundary initiates a finite exiting charge; no immortal flight above the box (#174).
    if !out.retired && (n.x < 0.0 || n.y < 0.0 || n.x >= w as f32 || n.y >= h as f32) {
        n.x = n.x.clamp(0.5, w as f32 - 0.5);
        n.y = n.y.clamp(0.5, h as f32 - 0.5);
        n.armed = true;
        n.fuse_s = 0.0;
    }
    n.object = Some(p);
    out
}

/// Half-pixel steps a launch searches beyond the mask's own extent for a free spot.
const SPAWN_SEARCH_PX: f32 = 16.0;

/// A muzzle inside fixed ground or a wall (the viewer's floor is an 8 px wall) would start the round in rock. It
/// starts instead at the first spot along its aim, or else straight up, where its centre is in the box and its whole
/// mask is out of solid ground; where neither has one within reach it stays where it was fired (#184).
fn clear_spawn(m: &impl Matter, n: &mut Nade, p: &Projectile) {
    if contact::clear(m, n, p, [0.0, 0.0]) {
        return;
    }
    let Motion::Flight(mask) = &p.motion else { return };
    let reach = (mask.w as f32).hypot(mask.h as f32) + SPAWN_SEARCH_PX;
    let (sin, cos) = p.angle_rad.sin_cos();
    let (w, h) = m.size();
    for dir in [[cos, sin], [0.0, 1.0]] {
        for k in 1..=(reach * 2.0).ceil() as usize {
            let d = k as f32 * 0.5;
            let offset = [dir[0] * d, dir[1] * d];
            let at = [n.x + offset[0], n.y + offset[1]];
            // Cells beyond the box read as free, so a muzzle aimed into the floor would walk out through it.
            let inside = at[0] >= 0.0 && at[1] >= 0.0 && at[0] < w as f32 && at[1] < h as f32;
            if inside && contact::clear(m, n, p, offset) {
                n.x += offset[0];
                n.y += offset[1];
                return;
            }
        }
    }
}

fn touch(n: &mut Nade, p: &mut Projectile, row: &Row) {
    p.contacted = true;
    if !n.armed && p.travelled_m >= row.arming_m {
        n.armed = true;
        p.contact_s = 0.0;
        if row.fuze == Fuze::Delay {
            n.fuse_s = row.delay_s;
        }
        if row.fuze == Fuze::Superquick {
            n.fuse_s = 0.0;
        }
    }
}

fn countdown(n: &mut Nade, p: &mut Projectile, row: &Row, dt: f32) {
    if p.contacted {
        p.contact_s += dt;
        if n.armed && row.fuze == Fuze::Delay {
            n.fuse_s -= dt;
        }
    }
}

/// Work at the contact point bounds an impulse, including its rotational work; restitution cannot add energy.
fn apply_impulse(n: &mut Nade, p: &mut Projectile, r: [f32; 2], j: [f32; 2]) {
    let inv_mass = 1.0 / p.mass.mass_kg as f32;
    let inv_i = 1.0 / p.mass.inertia_kg_m2 as f32;
    let angular = r[0] * j[1] - r[1] * j[0];
    let work = j[0] * n.v[0] + j[1] * n.v[1] + angular * p.spin_rad_s;
    let quadratic = inv_mass * (j[0] * j[0] + j[1] * j[1]) + inv_i * angular * angular;
    let scale = if quadratic > 0.0 { (-2.0 * work / quadratic).clamp(0.0, 1.0) } else { 0.0 };
    n.v[0] += scale * j[0] * inv_mass;
    n.v[1] += scale * j[1] * inv_mass;
    p.spin_rad_s += scale * angular * inv_i;
}

fn heat(m: &mut impl Matter, n: &Nade, p: &mut Projectile, row: &Row, gun: &Gun, dt: f32) {
    let cc = p.mass.mass_kg as f32 * row.casing_share * row.casing_cp_j_kg_k;
    let cf = p.mass.mass_kg as f32 * (1.0 - row.casing_share) * row.filler_cp_j_kg_k;
    let d = gun.diameter_mm * 1e-3;
    let conductance = row.conductivity_w_m_k * std::f32::consts::PI * d * row.length_m / (d * 0.5);
    p.thermal.wait_s += dt;
    let reply = m.thermal_exchange(ThermalRequest {
        id: n.id,
        at_m: [n.x * m.pixel_m(), n.y * m.pixel_m()],
        axis: [p.angle_rad.cos(), p.angle_rad.sin()],
        half_size_m: [(row.length_m + m.pixel_m()) * 0.5, (d + m.pixel_m()) * 0.5],
        casing_k: p.thermal.casing_k,
        capacity_j_k: cc,
        conductance_dt_j_k: conductance * p.thermal.wait_s,
        surface_area_dt_m2_s: (std::f32::consts::PI * d * row.length_m + std::f32::consts::FRAC_PI_2 * d * d) * p.thermal.wait_s,
    });
    p.thermal.casing_k += reply.received_j / cc;
    p.thermal.heat_j += f64::from(reply.received_j);
    if reply.has_wind {
        p.thermal.wind_m_s = reply.wind_m_s;
    }
    if reply.submitted {
        p.thermal.wait_s = 0.0;
    }
    let q = (p.thermal.casing_k - p.thermal.filler_k) * (conductance * dt).min(cc * cf / (cc + cf));
    p.thermal.casing_k -= q / cc;
    p.thermal.filler_k += q / cf;
}
