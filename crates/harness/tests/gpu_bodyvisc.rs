//! Bodies in the viscous solve (pixel-game-4#209): a body's faces are moving walls for the viscous liquid around it,
//! and the stress on them is part of its push. A disc settles through cold honey at the Stokes speed between two
//! walls, the same disc in water at its inertial one, a block hangs between two tar films at the film-shear speed, and
//! a disc dropped into honey adds no energy.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_materials::{MATERIALS_TOML, MaterialId, Table};
use jp_sim::{Command, PixelRect};

const PIXEL_M: f32 = 0.015;
/// The box's middle column, even so that bodies and walls fall on whole cells (a cell is 2 by 2 pixels).
const MID: i32 = WALL + SANDBOX_W / 2;

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0, y0, x1, y1 }
}

struct Pool<'a> {
    /// Material name and a viscosity to give it in place of the table's, Pa s.
    liquid: (&'a str, Option<f32>),
    /// Rock and liquid filled before the body, pixels.
    rock: Vec<PixelRect>,
    fill: Vec<PixelRect>,
    body: &'a str,
    /// Bottom left corner, size, and which pixels are in.
    at: (i32, i32),
    size: (i32, i32),
    inside: Vec<bool>,
    seconds: f32,
    energy: bool,
}

struct Trace {
    /// Per tick: the body's centre of mass, m, and its velocity, m/s, as the rigid step leaves them.
    com: Vec<[f32; 2]>,
    v: Vec<[f32; 2]>,
    spin: Vec<f32>,
    mass: f64,
    /// With `energy`, per tick: body kinetic plus potential, matter kinetic plus potential, J per metre of depth.
    energy: Vec<(f64, f64)>,
    dt: f32,
}

fn disc(a: i32) -> Vec<bool> {
    let d = 2 * a;
    (0..d * d).map(|k| ((k % d) as f32 + 0.5 - a as f32).hypot((k / d) as f32 + 0.5 - a as f32) < a as f32).collect()
}

fn table_with(name: &str, mu: Option<f32>) -> Table {
    let Some(mu) = mu else { return Table::parse(MATERIALS_TOML).unwrap() };
    let mut out = String::new();
    let mut here = false;
    for line in MATERIALS_TOML.lines() {
        if line.starts_with("name = ") {
            here = line == format!("name = \"{name}\"");
        }
        if here && line.starts_with("viscosity_pa_s") {
            out.push_str(&format!("viscosity_pa_s = {mu:?}\n"));
        } else if here && line.starts_with("viscosity_cold_pa_s") {
            // Kept above the warm value, as the table's contract asks.
            out.push_str(&format!("viscosity_cold_pa_s = {:?}\n", mu * 10.0));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Table::parse(&out).unwrap()
}

fn run(p: Pool) -> Option<Trace> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PIXEL_M).unwrap();
    sim.table = table_with(p.liquid.0, p.liquid.1);
    let (rock, liquid) = (sim.table.id("rock").unwrap(), sim.table.id(p.liquid.0).unwrap());
    let mut c = commands_at(&sc, 0);
    c.extend(p.rock.iter().map(|&r| Command::Fill { material: rock, rect: r }));
    c.extend(p.fill.iter().map(|&r| Command::Fill { material: liquid, rect: r }));
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 50_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let m: MaterialId = sim.table.id(p.body).unwrap();
    let id = sim.add_shape(m, p.at.0, p.at.1, p.size.0, p.size.1, &p.inside).unwrap();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let g = f64::from(sim.settings.gravity_m_s2);
    let table = sim.table.clone();
    let rho_of = |id: u16| f64::from(table.get(MaterialId(id)).map_or(0.0, |t| t.density_kg_m3));
    let mut coupling = Coupling::default();
    let mut t = Trace { com: Vec::new(), v: Vec::new(), spin: Vec::new(), mass: 0.0, energy: Vec::new(), dt };
    for k in 0..(p.seconds * hz as f32) as u32 {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        let Some((b, q)) = sim.bodies.get(id) else { panic!("{} gone at tick {k}", p.body) };
        let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
        let com = [q.x_m + cx * q.cos - cy * q.sin, q.y_m + cx * q.sin + cy * q.cos];
        t.com.push(com);
        t.v.push([q.vx_m_s, q.vy_m_s]);
        t.spin.push(q.spin_rad_s);
        t.mass = b.mass.mass_kg;
        if p.energy {
            live.request_particles(u64::from(k));
            live.wait().unwrap();
            let (_, parts, mats) = live.take_particles().unwrap();
            let s3 = f64::from(PIXEL_M).powi(3);
            let matter: f64 =
                parts.iter().zip(&mats).map(|(q, (id, _))| rho_of(*id) * s3 * (0.5 * f64::from(q[2] * q[2] + q[3] * q[3]) + g * f64::from(q[1]))).sum();
            let v2 = f64::from(q.vx_m_s * q.vx_m_s + q.vy_m_s * q.vy_m_s);
            let w = f64::from(q.spin_rad_s);
            let body = 0.5 * b.mass.mass_kg * v2 + 0.5 * b.mass.inertia_kg_m2 * w * w + b.mass.mass_kg * g * f64::from(com[1]);
            t.energy.push((body, matter));
        }
    }
    Some(t)
}

/// The least-squares slope of the centre's height over ticks from..to, m/s.
fn sink_speed(t: &Trace, from: f32, to: f32) -> f32 {
    let (a, b) = ((from / t.dt) as usize, ((to / t.dt) as usize).min(t.com.len()));
    let n = (b - a) as f64;
    let xs: Vec<f64> = (a..b).map(|k| k as f64 * f64::from(t.dt)).collect();
    let ys: Vec<f64> = (a..b).map(|k| f64::from(t.com[k][1])).collect();
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let sxx: f64 = xs.iter().map(|x| (x - mx) * (x - mx)).sum();
    (-(sxy / sxx)) as f32
}

fn heights(t: &Trace) -> String {
    t.com.iter().step_by(15).map(|c| format!("{:.2}", c[1] / PIXEL_M)).collect::<Vec<_>>().join(" ")
}

/// Faxén's drag on a cylinder of radius a moving midway between two walls 2l apart, in Stokes flow, per unit length
/// (Happel and Brenner, Low Reynolds Number Hydrodynamics, 1965, section 7-5): F = 4 pi mu U / D(a / l), with
/// D(x) = ln(1 / x) - 0.9157 + 1.7244 x^2 - 1.7302 x^4 + 2.4056 x^6 - 4.5913 x^8. Unbounded 2D Stokes flow has no
/// steady drag (Stokes' paradox), so the walls are what make the law.
fn faxen(x: f64) -> f64 {
    -x.ln() - 0.9157 + 1.7244 * x.powi(2) - 1.7302 * x.powi(4) + 2.4056 * x.powi(6) - 4.5913 * x.powi(8)
}

/// A brick disc 8 px in radius between rock walls 48 px apart, through honey at twice its 0 C viscosity, 146 Pa s,
/// from 150 px above the floor in honey 190 deep. Weight less buoyancy, (rho_b - rho) g pi a^2, balances Faxén's
/// drag: U = (rho_b - rho) g a^2 D / (4 mu) = 480 * 9.81 * 0.12^2 * 0.3557 / 584 = 0.041 m/s, Reynolds number
/// rho U 2a / mu = 0.10 and the inertial (Oseen) length mu / (rho U) = 2.5 m against the walls' 0.36 m apart, so
/// Stokes flow. In 2D the flow settles only as momentum reaches the walls: the channel's slowest mode decays at
/// pi^2 nu / (2 l)^2 = 1.9 a second, so the speed is taken from 3 to 6 s. Band: 20 percent. The disc is 4 cells in
/// radius as stair steps, but at a / l = 1/3 U goes as a^0.08 for fixed walls, so its radius hardly matters; the walls
/// lie on cell faces, so l is exact; what is left is the flow in the 8 cells between disc and wall, first order at the
/// steps, one cell in eight.
///
/// WRONG: 0.065 m/s, 1.58 times the law; at 73 Pa s it sinks at 0.073 (0.89 of its 0.083, 4 to 8 s), so the speed
/// hardly follows the viscosity. The viscous traction the body rows book is small and downward (-1 to -6 N against
/// a 12.6 N weight, the pressure carrying the rest), where Stokes flow puts about half the drag in shear, upward. The
/// liquid along the disc's sides moves down faster than the disc; docs/plans/bodyvisc.md has the series.
#[test]
#[ignore = "WRONG, bodyvisc open question: the disc's speed in honey hardly follows the viscosity"]
fn a_disc_settles_through_cold_honey_at_the_stokes_speed() {
    let (a, l, mu) = (8, 24, 146.0f32);
    let pool = Pool {
        liquid: ("honey", Some(mu)),
        rock: vec![rect(WALL, WALL, MID - l, WALL + 200), rect(MID + l, WALL, WALL + SANDBOX_W, WALL + 200)],
        fill: vec![rect(MID - l, WALL, MID + l, WALL + 190)],
        body: "brick",
        at: (MID - a, WALL + 150 - a),
        size: (2 * a, 2 * a),
        inside: disc(a),
        seconds: 6.0,
        energy: false,
    };
    let Some(t) = run(pool) else { return };
    let rho = 1420.0;
    let (rb, g, r) = (1900.0, 9.81, f64::from(a as f32 * PIXEL_M));
    let law = (rb - rho) * g * r * r * faxen(f64::from(a as f32 / l as f32)) / (4.0 * f64::from(mu));
    let u = sink_speed(&t, 3.0, 6.0);
    let re = rho * f64::from(u) * 2.0 * r / f64::from(mu);
    eprintln!("cold honey: heights {}", heights(&t));
    eprintln!("cold honey: sinks {u:.4} m/s from 3 to 6 s, Faxén {law:.4}, ratio {:.2}, Re {re:.2}", f64::from(u) / law);
    assert!((f64::from(u) / law - 1.0).abs() <= 0.2, "sank at {u:.4} m/s, Faxén's law {law:.4}");
}

/// The same disc in water, in the open box: inertial, terminal U = sqrt(pi (rho_b - rho) g a / (rho Cd)) with a
/// cylinder's Cd about 1.2 at Re 1e4 to 1e5 (Roshko 1961) is 1.67 m/s, and it only nears it in the 150 px it has.
/// Water is below viscosity_min_pa_s, so the viscous rows never run: the check is the fastest sink against 1.595 m/s.
/// That was 1.462 (1.432 on the wisp branch's base) while bodies.wgsl `push` stacked the particles it moved onto pixel
/// centres (pixel-game-4#247), hundreds of them as point masses beside the disc; spread, it sinks nearer the terminal
/// speed. One thing does move it, the rigid step now making the push over its substeps as gravity is made
/// (`Bodies::kick`), which takes out a lift of up to g dt (n - 1) / 2n = 0.0715 m/s (n = 8 substeps at 60 Hz): that
/// is the band.
#[test]
fn a_disc_sinks_through_water_as_before() {
    let a = 8;
    let pool = Pool {
        liquid: ("water", None),
        rock: vec![],
        fill: vec![rect(WALL, WALL, WALL + SANDBOX_W, WALL + 160)],
        body: "brick",
        at: (MID - a, WALL + 150 - a),
        size: (2 * a, 2 * a),
        inside: disc(a),
        seconds: 2.0,
        energy: false,
    };
    let Some(t) = run(pool) else { return };
    let fastest = t.v.iter().map(|v| -v[1]).fold(0.0f32, f32::max);
    eprintln!("water: heights {}", heights(&t));
    eprintln!("water: fastest sink {fastest:.3} m/s, reference 1.595, inertial terminal 1.67");
    assert!((fastest - 1.595).abs() <= 0.0715, "fastest sink {fastest:.3} m/s against 1.595");
}

/// A brick 20 px wide and 40 high hanging in a slot between rock walls, a tar film 4 px (2 cells, h = 0.06 m) thick
/// on each side, in air. Film shear on both sides holds its weight: with the films' own weight, Couette plus
/// Poiseuille, m g = 2 A (mu V / h - rho_t g h / 2), A = 40 px by the pixel's depth, so
/// V = h / mu (rho_b w g / 2 + rho_t g h / 2) = 0.06 / 1e5 * (2796 + 303) = 1.86e-3 m/s. On master the faces beside
/// the body hold zero, so the film cannot shear and the projection stops the body instead: 2.2e-4 m/s. Band: 20
/// percent, the films' ends over their length (2 cells in 20) and the films draining.
///
/// WRONG at the table's 16 sweeps: 5.5e-3 m/s, 2.95 times the law. At 32 it slides at 1.89e-3 (1.02), at 64 and 128
/// 1.77e-3 (0.95). This is ADR 0047's finding 3, the sweeps not converging at tar's k nu of about 900: each substep
/// leaves a fixed share of gravity's kick.
#[test]
#[ignore = "WRONG, ADR 0047 Next: the viscous sweeps do not converge at tar's stiffness"]
fn a_block_between_tar_films_slides_at_the_film_shear_speed() {
    let (w, h, gap, y0) = (20, 40, 4, WALL + 60);
    let (x0, x1) = (MID - w / 2, MID + w / 2);
    let pool = Pool {
        liquid: ("tar", None),
        rock: vec![rect(WALL, WALL, x0 - gap, WALL + 120), rect(x1 + gap, WALL, WALL + SANDBOX_W, WALL + 120)],
        fill: vec![rect(x0 - gap, y0, x0, y0 + h), rect(x1, y0, x1 + gap, y0 + h)],
        body: "brick",
        at: (x0, y0),
        size: (w, h),
        inside: vec![true; (w * h) as usize],
        seconds: 4.0,
        energy: false,
    };
    let Some(t) = run(pool) else { return };
    let (mu, rt, rb, g) = (1e5, 1030.0, 1900.0, 9.81);
    let (hf, wb) = (f64::from(gap as f32 * PIXEL_M), f64::from(w as f32 * PIXEL_M));
    let law = hf / mu * (rb * wb * g / 2.0 + rt * g * hf / 2.0);
    let u = sink_speed(&t, 1.0, 4.0);
    eprintln!("tar slot: heights {}", heights(&t));
    eprintln!("tar slot: slides {u:.2e} m/s from 1 to 4 s, film shear {law:.2e}, ratio {:.2}", f64::from(u) / law);
    assert!((f64::from(u) / law - 1.0).abs() <= 0.2, "slid at {u:.2e} m/s, film shear {law:.2e}");
}

/// The disc dropped into honey at its table viscosity from 40 px above a pool 100 deep: the energy of matter and
/// body together never rises by more than 2 percent of the disc's fall, as gpu_bodies.rs asks of water.
#[test]
fn a_disc_dropped_into_honey_adds_no_energy() {
    let a = 8;
    let pool = Pool {
        liquid: ("honey", None),
        rock: vec![],
        fill: vec![rect(WALL, WALL, WALL + SANDBOX_W, WALL + 100)],
        body: "brick",
        at: (MID - a, WALL + 140 - a),
        size: (2 * a, 2 * a),
        inside: disc(a),
        seconds: 3.0,
        energy: true,
    };
    let Some(t) = run(pool) else { return };
    // The body's record is the rigid step's, a tick behind the matter's push (gpu_bodies.rs `totals`).
    let total: Vec<f64> = t.energy.windows(2).map(|w| w[1].0 + w[0].1).collect();
    let start = total[0];
    let g = 9.81;
    let low = t.com.iter().map(|c| c[1]).fold(f32::MAX, f32::min);
    let fall = t.mass * g * f64::from(t.com[0][1] - low);
    let (worst, at) = total.iter().enumerate().fold((f64::MIN, 0), |(w, a), (k, x)| if x - start > w { (x - start, k) } else { (w, a) });
    eprintln!("honey drop: heights {}", heights(&t));
    eprintln!("honey drop: start {start:.2} J, fall {fall:.2} J, rise {worst:.3} J at tick {at}, end {:.2}", total[total.len() - 1] - start);
    assert!(worst <= 0.02 * fall.max(1e-3), "energy rose {worst:.3} J at tick {at}, against a fall of {fall:.2} J");
}
