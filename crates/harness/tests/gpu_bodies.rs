//! ADR 0041: a solid drawn as an object on the GPU path. Wood dropped on water floats with its submerged part near
//! its density's share of water's, and stops bobbing; brick sinks to the floor; in air either falls to the floor.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live, Rows};
use jp_harness::bodies::Coupling;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_materials::MaterialId;
use jp_sim::{Command, PixelRect, Sim};

const PIXEL_M: f32 = 0.015;
const BLOCK: (i32, i32) = (40, 12);

/// The sandbox with water `fill_px` deep and a `material` block dropped from `drop_px` above the floor; the block's
/// centre of mass height in pixels every quarter second for `seconds`, and at the end the water's surface away from
/// it, pixels from the bottom; or None without a GPU.
fn run(material: &str, fill_px: i32, drop_px: i32, seconds: u32) -> Option<(Sim, Vec<f32>, f32)> {
    run_lagged(material, fill_px, drop_px, seconds, 1)
}

/// As `run`, waiting on the GPU only every `wait_every` ticks, as the browser never does: the push lands later.
fn run_lagged(material: &str, fill_px: i32, drop_px: i32, seconds: u32, wait_every: u32) -> Option<(Sim, Vec<f32>, f32)> {
    let r = run_with(Setup { material, block: BLOCK, fill_px, drop_px, seconds, wait_every, pour: &|_| None, energy: false })?;
    Some((r.sim, r.ys, r.surface))
}

struct Setup<'a> {
    material: &'a str,
    block: (i32, i32),
    fill_px: i32,
    drop_px: i32,
    seconds: u32,
    wait_every: u32,
    /// The pour at a tick, if any.
    pour: &'a dyn Fn(u32) -> Option<Rows>,
    /// Read every particle back each tick for the energies (slow).
    energy: bool,
}

struct Run {
    sim: Sim,
    ys: Vec<f32>,
    surface: f32,
    /// The fastest the body moved, m/s, and the tick it did.
    fastest: (f32, u32),
    /// With `energy`, per tick: the body's kinetic and potential energy and the matter's, J per metre of depth,
    /// heights from the floor; and the fastest particle, m/s.
    energies: Vec<Energy>,
}

#[derive(Clone, Copy, Debug)]
struct Energy {
    body_k: f64,
    body_p: f64,
    matter_k: f64,
    matter_p: f64,
    matter_v: f32,
}

/// The total at tick t: the matter at t, and the body as the next tick's record has it. The body's record is rapier's,
/// which gets tick t's push from the matter only in the next tick's coupling (waited every tick), so the body at t
/// still has the speed the solve already took from it, and the energy of an impact would count twice.
fn totals(e: &[Energy]) -> Vec<f64> {
    e.windows(2).map(|w| w[1].body_k + w[1].body_p + w[0].matter_k + w[0].matter_p).collect()
}

fn run_with(set: Setup) -> Option<Run> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PIXEL_M).unwrap();
    let water = sim.table.id("water").unwrap();
    let mut c = commands_at(&sc, 0);
    if set.fill_px > 0 {
        c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + set.fill_px } });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 50_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let m: MaterialId = sim.table.id(set.material).unwrap();
    let (w, h) = set.block;
    let id = sim.add_shape(m, WALL + SANDBOX_W / 2 - w / 2, WALL + set.drop_px, w, h, &vec![true; (w * h) as usize]).unwrap();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let (mut ys, mut fastest, mut energies) = (Vec::new(), (0.0f32, 0), Vec::new());
    let g = f64::from(sim.settings.gravity_m_s2);
    let floor = f64::from(WALL as f32 * PIXEL_M);
    let table = sim.table.clone();
    let rho_of = |id: u16| f64::from(table.get(MaterialId(id)).map_or(0.0, |t| t.density_kg_m3));
    for t in 0..set.seconds * hz {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input { rows: (set.pour)(t), ..Input::default() }).unwrap();
        if (t + 1) % set.wait_every == 0 {
            live.wait().unwrap();
        }
        let Some((b, p)) = sim.bodies.get(id) else { panic!("{} gone at {:.2} s", set.material, t as f32 * dt) };
        if std::env::var("BODY_TRACE").is_ok() {
            eprintln!("t {t} y {:.1} vy {:.2} spin {:.2}", p.y_m / PIXEL_M, p.vy_m_s, p.spin_rad_s);
            for a in &coupling.applied {
                eprintln!(
                    "t {t} y {:.1} vy {:.2} | frame {} f {:.1} {:.1} wet {:.0} | back {:.1} {:.1}",
                    p.y_m / PIXEL_M,
                    p.vy_m_s,
                    a.0,
                    a.2[0],
                    a.2[1],
                    a.2[3],
                    a.3[0],
                    a.3[1]
                );
            }
        }
        if std::env::var("BODY_TRACE").is_ok() && live.vmax > 10.0 {
            eprintln!("t {t} matter vmax {:.1} substeps {}", live.vmax, live.substeps);
        }
        if set.energy {
            live.request_particles(u64::from(t));
            live.wait().unwrap();
            let (_, parts, mats) = live.take_particles().unwrap();
            let s3 = f64::from(PIXEL_M).powi(3);
            let (mut mk, mut mp, mut mv) = (0.0, 0.0, 0.0f32);
            for (q, (id, _)) in parts.iter().zip(&mats) {
                let m = rho_of(*id) * s3;
                mk += 0.5 * m * f64::from(q[2] * q[2] + q[3] * q[3]);
                mp += m * g * (f64::from(q[1]) - floor);
                mv = mv.max(q[2].hypot(q[3]));
            }
            if std::env::var("FAST_DUMP").is_ok() {
                let bx = p.x_m / PIXEL_M;
                let by = p.y_m / PIXEL_M;
                let mut fast: Vec<_> = parts.iter().filter(|q| q[2].hypot(q[3]) > 4.0).collect();
                fast.sort_by(|a, b| b[2].hypot(b[3]).total_cmp(&a[2].hypot(a[3])));
                eprintln!("t {t} plank origin px ({bx:.1}, {by:.1}) fast {} of {}", fast.len(), parts.len());
                for q in fast.iter().take(8) {
                    eprintln!("   at px ({:.1}, {:.1}) v ({:.2}, {:.2})", q[0] / PIXEL_M - bx, q[1] / PIXEL_M - WALL as f32, q[2], q[3]);
                }
            }
            let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            let y = f64::from(p.y_m + cx * p.sin + cy * p.cos) - floor;
            let v2 = f64::from(p.vx_m_s * p.vx_m_s + p.vy_m_s * p.vy_m_s);
            let w = f64::from(p.spin_rad_s);
            energies.push(Energy {
                body_k: 0.5 * b.mass.mass_kg * v2 + 0.5 * b.mass.inertia_kg_m2 * w * w,
                body_p: b.mass.mass_kg * g * y,
                matter_k: mk,
                matter_p: mp,
                matter_v: mv,
            });
        }
        let speed = p.vx_m_s.hypot(p.vy_m_s);
        if speed > fastest.0 {
            fastest = (speed, t);
        }
        if (t + 1) % (hz / 4) == 0 {
            let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            ys.push((p.y_m + cx * p.sin + cy * p.cos) / PIXEL_M);
        }
    }
    eprintln!("{}: {}", set.material, ys.iter().map(|y| format!("{y:.1}")).collect::<Vec<_>>().join(" "));
    eprintln!("fastest {:.2} m/s at {:.2} s", fastest.0, fastest.1 as f32 * dt);
    // The water's depth over the first hundred columns, a particle a pixel.
    live.request_particles(0);
    live.wait().unwrap();
    let (_, parts, _) = live.take_particles().unwrap();
    let (x0, x1) = ((WALL + 10) as f32 * PIXEL_M, (WALL + 110) as f32 * PIXEL_M);
    let n = parts.iter().filter(|p| p[0] >= x0 && p[0] < x1).count();
    let surface = WALL as f32 + n as f32 / 100.0;
    Some(Run { sim, ys, surface, fastest, energies })
}

fn spread(v: &[f32]) -> f32 {
    v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
}

#[test]
fn wood_floats_at_its_density() {
    let fill = 110;
    let Some((sim, ys, surface)) = run("wood", fill, fill + 30, 8) else { return };
    let rho = |n: &str| sim.table.get(sim.table.id(n).unwrap()).unwrap().density_kg_m3;
    let share = rho("wood") / rho("water");
    // Archimedes: the bottom sits share * h below the surface, so the centre (h/2 - share h) above it.
    eprintln!("surface {surface:.1} px, filled to {}", WALL + fill);
    let want = surface + BLOCK.1 as f32 * (0.5 - share);
    let last = &ys[ys.len() - 8..];
    let mean = last.iter().sum::<f32>() / last.len() as f32;
    eprintln!("wood centre {mean:.1} px, Archimedes {want:.1}, last two seconds spread {:.1}", spread(last));
    // Within a cell: the solver's free surface is where the pressure is zero, at the first air cell's centre, so a
    // body floats up to a cell high (1.2 px when written).
    assert!((mean - want).abs() <= 2.0, "wood centre at {mean:.1} px, want {want:.1} within a cell");
}

/// Dropped in, it heaves and the waves it sends out take the energy: half the swing or more goes each cycle (a
/// plate this wide and shallow, damping ratio about 0.1), so after 8 s it has stopped. WRONG since ADR 0042: the
/// heave is right (about 1 s, against 1.2 s from its buoyancy and added mass) and the energy only falls, but a
/// cycle takes only a quarter of the swing: 2.1 px in the last two seconds, the stopgaps' damping gone.
#[test]
#[ignore = "WRONG, ADR 0042 open question: a floating body's heave is underdamped"]
fn wood_stops_bobbing() {
    let fill = 110;
    let Some((_, ys, _)) = run("wood", fill, fill + 30, 8) else { return };
    let last = &ys[ys.len() - 8..];
    assert!(spread(last) <= 2.0, "still bobbing {:.1} px in the last two seconds", spread(last));
}

#[test]
fn brick_sinks_to_the_floor() {
    let fill = 110;
    let Some((_, ys, _)) = run("brick", fill, fill + 30, 8) else { return };
    let floor = WALL as f32 + BLOCK.1 as f32 / 2.0;
    let end = ys[ys.len() - 1];
    assert!((end - floor).abs() <= 2.0, "brick centre at {end:.1} px, floor rest {floor:.1}");
}

#[test]
fn wood_falls_through_air_to_the_floor() {
    let Some((_, ys, _)) = run("wood", 0, 80, 3) else { return };
    let floor = WALL as f32 + BLOCK.1 as f32 / 2.0;
    let end = ys[ys.len() - 1];
    assert!((end - floor).abs() <= 2.0, "wood centre at {end:.1} px, floor rest {floor:.1}");
}

/// The browser's case: the push lands up to three ticks late. Without each tick's push applied once, and the
/// reaction to the body's own change of speed taken back, the wood here flew out of the top of the box.
#[test]
fn wood_floats_with_the_push_three_ticks_late() {
    let fill = 110;
    let Some((sim, ys, surface)) = run_lagged("wood", fill, fill + 30, 8, 3) else { return };
    let rho = |n: &str| sim.table.get(sim.table.id(n).unwrap()).unwrap().density_kg_m3;
    let want = surface + BLOCK.1 as f32 * (0.5 - rho("wood") / rho("water"));
    let last = &ys[ys.len() - 8..];
    let mean = last.iter().sum::<f32>() / last.len() as f32;
    eprintln!("lagged: wood centre {mean:.1} px, Archimedes {want:.1}, spread {:.1}", spread(last));
    assert!((mean - want).abs() <= 2.0, "wood centre at {mean:.1} px, want {want:.1} within a cell");
    assert!(spread(last) <= 3.0, "still bobbing {:.1} px in the last two seconds, band a quarter of the block", spread(last));
}

/// A stream poured onto a floating plank pushes it down and it comes back up: it does not leave the water faster than
/// the stream arrives.
#[test]
fn wood_under_a_pour_is_pushed_not_thrown() {
    let fill = 110;
    let (x, top) = (WALL + SANDBOX_W / 2 - 10, WALL + fill + 80);
    let hz = 60;
    let pour = move |t: u32| (t >= 3 * hz && t < 5 * hz).then_some(Rows { x, y: top, width: 20, rows_per_s: 60.0 });
    let set = Setup { material: "wood", block: BLOCK, fill_px: fill, drop_px: fill + 4, seconds: 8, wait_every: 3, pour: &pour, energy: false };
    let Some(r) = run_with(set) else { return };
    let _ = r.sim;
    // The stream lands at about sqrt(2 g 80 px) = 4.9 m/s at most.
    assert!(r.fastest.0 <= 2.0, "wood reached {:.2} m/s at tick {}", r.fastest.0, r.fastest.1);
}

/// A small piece, a few pixels across: its push comes from a handful of faces.
#[test]
fn small_wood_floats_calmly() {
    let fill = 110;
    let set = Setup { material: "wood", block: (6, 4), fill_px: fill, drop_px: fill + 20, seconds: 6, wait_every: 3, pour: &|_| None, energy: false };
    let Some(r) = run_with(set) else { return };
    let last = &r.ys[r.ys.len() - 8..];
    eprintln!("small wood: surface {:.1}, spread {:.1}", r.surface, spread(last));
    assert!(spread(last) <= 2.0, "small wood still moving {:.1} px", spread(last));
}

/// A plank dropped on a thin layer of water: the water squeezed out from under it stops it, it does not throw it
/// back up. Liquid takes energy out of an impact, never gives it back.
#[test]
fn wood_lands_on_a_puddle_without_bouncing() {
    let set = Setup { material: "wood", block: BLOCK, fill_px: 4, drop_px: 60, seconds: 3, wait_every: 3, pour: &|_| None, energy: false };
    let Some(r) = run_with(set) else { return };
    // The most it rose above any height it had come down to.
    let mut low = f32::MAX;
    let rebound = r.ys.iter().fold(0.0f32, |most, &y| {
        low = low.min(y);
        most.max(y - low)
    });
    eprintln!("puddle: rebound {rebound:.1} px");
    assert!(rebound <= 3.0, "bounced {rebound:.1} px off a puddle");
}

/// As the viewer probe drew it (`tools/body-probe.mjs`): a long plank from high up onto a thin puddle.
#[test]
fn a_long_plank_from_high_up_lands_on_a_puddle() {
    let set = Setup { material: "wood", block: (100, 16), fill_px: 3, drop_px: 160, seconds: 4, wait_every: 3, pour: &|_| None, energy: false };
    let Some(r) = run_with(set) else { return };
    let mut low = f32::MAX;
    let rebound = r.ys.iter().fold(0.0f32, |most, &y| {
        low = low.min(y);
        most.max(y - low)
    });
    eprintln!("long plank: rebound {rebound:.1} px, fastest {:.2} m/s", r.fastest.0);
    assert!(r.fastest.0 <= 8.0, "{:.1} m/s, faster than its fall", r.fastest.0);
    assert!(rebound <= 3.0, "bounced {rebound:.1} px off a puddle");
}

/// Wood lying on the floor when the water comes: the contact is no seal, the water reaches under it, and it rises
/// and floats as wood dropped in does. WRONG for now: it stays at 10.6 px against 113.5. No push reaches a face on
/// the ground, and a seep (the liquid at the contact's ends reaching under, `target/wip/bodies-seep.wgsl`) averages
/// 8.1 N against the 15.9 N buoyancy under +-100 N of noise: the suction of the gap a lifting body opens, read late.
#[test]
#[ignore = "WRONG, ADR 0041 open question: a body on the ground under liquid stays down"]
fn wood_on_the_floor_rises_when_covered() {
    let fill = 110;
    let Some((sim, ys, surface)) = run("wood", fill, 0, 8) else { return };
    let rho = |n: &str| sim.table.get(sim.table.id(n).unwrap()).unwrap().density_kg_m3;
    let want = surface + BLOCK.1 as f32 * (0.5 - rho("wood") / rho("water"));
    let last = &ys[ys.len() - 8..];
    let mean = last.iter().sum::<f32>() / last.len() as f32;
    eprintln!("from the floor: centre {mean:.1} px, floating would be about {want:.1}");
    assert!((mean - want).abs() <= 2.0, "wood centre at {mean:.1} px, want {want:.1} within a cell");
}

/// With nothing poured or pushed, the energy of the matter and the body together, kinetic and potential, never
/// rises: friction, viscosity and impact may take it away, nothing gives it. Wood dropped onto water `fill_px` deep,
/// from `drop_px` above the floor; the rise past the start allowed is 2 percent of the wood's fall.
fn energy_never_rises(fill_px: i32, drop_px: i32, block: (i32, i32), seconds: u32) {
    let set = Setup { material: "wood", block, fill_px, drop_px, seconds, wait_every: 1, pour: &|_| None, energy: true };
    let Some(r) = run_with(set) else { return };
    let e = &r.energies;
    let total = totals(e);
    let start = total[0];
    let fall = e[0].body_p - e.iter().map(|x| x.body_p).fold(f64::MAX, f64::min);
    let (mut worst, mut at) = (f64::MIN, 0);
    for (t, x) in total.iter().enumerate() {
        if x - start > worst {
            (worst, at) = (x - start, t);
        }
    }
    let peak = e.iter().map(|x| x.matter_v).fold(0.0f32, f32::max);
    let impact = e.iter().map(|x| x.body_k).fold(0.0, f64::max);
    let splash = e.iter().map(|x| x.matter_k).fold(0.0, f64::max);
    eprintln!(
        "drop {drop_px}: start {start:.2} J, fall {fall:.2} J, body KE at most {impact:.2} J, matter KE at most {splash:.2} J, fastest particle {peak:.1} m/s, rise {worst:.2} J at tick {at}"
    );
    let every = std::env::var("ENERGY_TRACE").is_ok();
    for (t, x) in e.iter().enumerate().filter(|(_, x)| every || x.matter_v > 3.0).take(if every { 400 } else { 12 }) {
        eprintln!("  t {t} body k {:.2} p {:.2} matter k {:.2} p {:.2} fastest {:.1}", x.body_k, x.body_p, x.matter_k, x.matter_p, x.matter_v);
    }
    assert!(worst <= 0.02 * fall.max(1e-3), "energy rose {worst:.2} J at tick {at}, against a fall of {fall:.2} J");
}

#[test]
fn a_plank_dropped_low_onto_a_puddle_adds_no_energy() {
    energy_never_rises(3, 13, (100, 16), 2);
}

#[test]
fn a_plank_dropped_high_onto_a_puddle_adds_no_energy() {
    energy_never_rises(3, 160, (100, 16), 2);
}

#[test]
fn a_block_dropped_into_a_pool_adds_no_energy() {
    energy_never_rises(110, 140, BLOCK, 4);
}
