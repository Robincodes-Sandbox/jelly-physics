//! `jp bench rigid [layout,...] [counts,...] [seconds] [--in water|sand]`: the same scene with rising counts of rigid
//! bodies, for where it goes unstable and what it costs (pixel-game-4#515). One row a run: the rigid step's ms a tick
//! (median, 95th percentile, worst), its contacts, the energy it gained (the largest rise of the bodies' kinetic plus
//! potential energy over any earlier low, as a share of what the scene could lose), the deepest overlap after the
//! first second in the solver's view and as pixel centres inside another body at the end, the top speed, when all
//! slept, and bodies lost or not finite. Dry runs are the rigid solver alone; `--in` drops them into the matter on the
//! GPU, coupled as the viewer couples them, with substeps and dispatches a tick. `--series` prints each quarter
//! second. `--seeds n` runs n different throws and prints their mean (the worst for ms, overlap depth and speed, the sum for lost,
//! and how many came to rest): a big pile is chaotic, and one throw says little. Counts rise and stop when a tick takes `STOP_MS`.

use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect, Sim};
use std::process::ExitCode;
use std::time::Instant;

const S: f32 = 0.015;
const COUNTS: [i32; 7] = [5, 10, 20, 40, 80, 160, 250];
/// `notched` is `pile` with every other row a pixel short: the same boxes to the eye, cut into slabs a pixel thick.
/// `tiny` is one to three pixels across, `thin` a line one pixel thick, `slab` a steel block on every two wood lines.
/// The last three are `drawn` shapes: `nested` drawn over one another, `embedded` drawn half inside the side walls and
/// the floor, `thrown` started at the speed limit in every direction.
const LAYOUTS: [&str; 13] = ["stack", "pile", "notched", "mixed", "ratio", "drawn", "sticks", "tiny", "thin", "slab", "nested", "embedded", "thrown"];
const STOP_MS: f64 = 60.0;

/// A small fixed generator: the same bodies every run.
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }

    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// One body to place: its material, frame and pixels.
struct Shape {
    material: &'static str,
    w: i32,
    h: i32,
    on: Vec<bool>,
}

fn block(material: &'static str, w: i32, h: i32) -> Shape {
    Shape { material, w, h, on: vec![true; (w * h) as usize] }
}

/// A shape as a hand draws one: a ragged blob or a thick curved stroke.
fn drawn(d: &mut Dice) -> Shape {
    let n = d.between(14.0, 30.0) as i32;
    let c = n as f32 / 2.0;
    let (a, b, p, q) = (d.between(0.1, 0.25), d.between(0.05, 0.15), d.between(0.0, 6.28), d.between(0.0, 6.28));
    let ring = d.unit() < 0.4;
    let on = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f32 + 0.5 - c, (i / n) as f32 + 0.5 - c);
            let t = y.atan2(x);
            let r = c * (0.72 + a * (2.0 * t + p).cos() + b * (5.0 * t + q).sin());
            let k = x.hypot(y);
            k < r && !(ring && k < r - 4.0 && !(t > 0.4 && t < 2.2)) && !(ring && t > 0.4 && t < 2.2)
        })
        .collect();
    let mut s = Shape { material: "wood", w: n, h: n, on };
    if s.on.iter().filter(|x| **x).count() < 30 {
        s = block("wood", 8, 8);
    }
    s
}

fn stick(d: &mut Dice) -> Shape {
    let n = d.between(16.0, 40.0) as i32;
    let slope = d.between(-1.0, 1.0);
    let h = (n as f32 * slope.abs()).ceil() as i32 + 3;
    let on = (0..n * h)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let at = if slope >= 0.0 { x as f32 * slope } else { (n - 1 - x) as f32 * -slope };
            y >= at as i32 && y < at as i32 + 3
        })
        .collect();
    Shape { material: "wood", w: n, h, on }
}

fn shapes(layout: &str, n: i32, seed: u64) -> Result<Vec<Shape>, String> {
    let mut d = Dice(515 + seed * 7919);
    (0..n)
        .map(|i| {
            Ok(match layout {
                "stack" => block("rock", 8, 8),
                "pile" => block("wood", 12, 12),
                "notched" => {
                    let mut s = block("wood", 12, 12);
                    (1..12).step_by(2).for_each(|y| s.on[y * 12 + 11] = false);
                    s
                }
                "mixed" => {
                    let k = 3.0 * (d.unit() * 2.5).exp();
                    block("wood", k as i32, (k * d.between(0.5, 1.5)).max(3.0) as i32)
                }
                "ratio" if i % 2 == 0 => block("wood", 8, 8),
                "ratio" => block("steel", 20, 14),
                "drawn" | "nested" | "embedded" | "thrown" => drawn(&mut d),
                "tiny" => block("wood", d.between(1.0, 4.0) as i32, d.between(1.0, 4.0) as i32),
                "slab" if i % 3 == 0 => block("steel", 30, 20),
                "thin" | "slab" => block("wood", d.between(10.0, 60.0) as i32, 1),
                "sticks" => stick(&mut d),
                _ => return Err(format!("no layout {layout}; they are {}", LAYOUTS.join(", "))),
            })
        })
        .collect()
}

/// Places the shapes: stacks of ten touching, anything else in rows over the middle of the sandbox, left to fall.
fn place(sim: &mut Sim, layout: &str, shapes: &[Shape], floor: i32, seed: u64) -> Result<(), String> {
    let mut d = Dice(99 + seed * 7919);
    let (mut x, mut y, mut row) = (WALL + 100, floor + 10, 0);
    for (i, s) in shapes.iter().enumerate() {
        let m = sim.table.id(s.material).ok_or(format!("no {}", s.material))?;
        let (px, py) = if layout == "stack" {
            (WALL + 20 + (i as i32 / 10) * 14, WALL + (i as i32 % 10) * 8)
        } else if layout == "nested" {
            (WALL + 60 + (i as i32 % 20) * 14, floor + 10 + (i as i32 / 20) * 14)
        } else if layout == "embedded" {
            let along = i as i32 / 3 * 14;
            [(WALL - s.w / 2, floor + 20 + along % 180), (WALL + SANDBOX_W - s.w / 2, floor + 20 + along % 180), (WALL + 40 + along % 320, floor - s.h / 2)][i % 3]
        } else {
            if x + s.w > WALL + SANDBOX_W - 100 {
                (x, y, row) = (WALL + 100 + d.between(0.0, 8.0) as i32, y + row + 2, 0);
            }
            let at = (x, y);
            x += s.w + d.between(2.0, 6.0) as i32;
            row = row.max(s.h);
            at
        };
        let id = sim.add_shape(m, px, py, s.w, s.h, &s.on).ok_or("a body would not place")?;
        if layout == "thrown" {
            let a = d.between(0.0, std::f32::consts::TAU);
            sim.bodies.kick(id, [18.0 * a.cos(), 18.0 * a.sin()], 0.0, 0.0, 1.0 / sim.settings.tick_hz as f32);
        }
    }
    Ok(())
}

/// The bodies' energy above the floor, J, their top speed at the rim, m/s, and whether every number is finite.
fn energy(sim: &Sim) -> (f64, f32, bool) {
    let g = f64::from(sim.settings.gravity_m_s2);
    let (mut e, mut top, mut ok) = (0.0, 0.0f32, true);
    for (b, p) in sim.bodies.iter() {
        let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
        let y = f64::from(p.y_m + cx * p.sin + cy * p.cos) - f64::from(WALL as f32 * S);
        let v = p.vx_m_s.hypot(p.vy_m_s);
        let w = f64::from(p.spin_rad_s);
        e += b.mass.mass_kg * (g * y + 0.5 * f64::from(v).powi(2)) + 0.5 * b.mass.inertia_kg_m2 * w * w;
        top = top.max(v + p.spin_rad_s.abs() * 0.5 * (b.mask.w.max(b.mask.h) as f32) * S);
        ok &= [p.x_m, p.y_m, v, p.spin_rad_s].iter().all(|x| x.is_finite());
    }
    (e, top, ok)
}

/// Pixel centres of one body that lie inside another, over all pairs: the overlap the eye sees.
fn overlap_px(sim: &Sim) -> usize {
    let all: Vec<_> = sim.bodies.iter().collect();
    let mut n = 0;
    for (i, (a, p)) in all.iter().enumerate() {
        for (j, (b, q)) in all.iter().enumerate() {
            let r = |w: i32, h: i32| (w as f32).hypot(h as f32) * S;
            if i == j || (p.x_m - q.x_m).hypot(p.y_m - q.y_m) > r(a.mask.w, a.mask.h) + r(b.mask.w, b.mask.h) {
                continue;
            }
            for v in 0..a.mask.h {
                for u in 0..a.mask.w {
                    if a.mask.at(u, v) == 0 {
                        continue;
                    }
                    let (lx, ly) = ((u as f32 + 0.5) * S, (v as f32 + 0.5) * S);
                    let (dx, dy) = (p.x_m + lx * p.cos - ly * p.sin - q.x_m, p.y_m + lx * p.sin + ly * p.cos - q.y_m);
                    let (x, y) = ((dx * q.cos + dy * q.sin) / S, (-dx * q.sin + dy * q.cos) / S);
                    n += usize::from(b.mask.at(x.floor() as i32, y.floor() as i32) != 0);
                }
            }
        }
    }
    n
}

/// The matter's side of a coupled run, or nothing in a dry one.
type Matter = Option<(jp_gpu::Live, jp_harness::bodies::Coupling)>;

fn matter(sim: &Sim, view: jp_render::View) -> Result<Matter, String> {
    let mut live = jp_gpu::Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 100_000)?;
    live.show(&jp_harness::look::gpu_look(sim, view));
    Ok(Some((live, Default::default())))
}

/// One tick; the rigid step's ms, with its stamps when coupled, the substeps and the dispatches.
fn tick(sim: &mut Sim, m: &mut Matter, dt: f32) -> Result<(f64, u32, f64), String> {
    let t = Instant::now();
    let Some((live, coupling)) = m else {
        dry(sim, dt);
        return Ok((t.elapsed().as_secs_f64() * 1e3, 0, 0.0));
    };
    coupling.tick(sim, live, dt);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    live.tick(dt, jp_gpu::Input::default())?;
    live.wait()?;
    Ok((ms, live.substeps, f64::from(live.substeps) * live.matter.dispatches_per_substep() as f64))
}

fn dry(sim: &mut Sim, dt: f32) {
    sim.bodies.step(&sim.world, &sim.table, &sim.settings, dt);
    sim.bodies.limit_rim_speed(S, 18.0);
}

struct Options<'a> {
    seconds: u32,
    fill: Option<&'a str>,
    series: bool,
    seeds: u64,
}

/// What one run measured, for the mean over seeds.
struct Row {
    p95: f64,
    worst: f64,
    gain: f64,
    body_px: f32,
    inside: usize,
    top: f32,
    rested: Option<f32>,
    lost: i32,
    fine: bool,
}

fn measure(layout: &str, n: i32, o: &Options, seed: u64) -> Result<Row, String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, S)?;
    let mut c = commands_at(&sc, 0);
    let depth = if o.fill == Some("sand") { 50 } else { 90 };
    if let Some(f) = o.fill {
        let material = sim.table.id(f).ok_or(format!("no {f}"))?;
        c.push(Command::Fill { material, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + depth } });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut m = if o.fill.is_some() { matter(&sim, sc.view)? } else { None };
    let list = shapes(layout, n, seed)?;
    place(&mut sim, layout, &list, WALL + if o.fill.is_some() { depth } else { 0 }, seed)?;
    let rects: usize = sim.bodies.iter().map(|(b, _)| sim.bodies.rects_of(b.id)).sum();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let e0 = energy(&sim).0;
    let (mut low, mut gain, mut top, mut ok) = (e0, 0.0f64, 0.0f32, true);
    let (mut deep_body, mut deep_ground, mut manifolds) = (0.0f32, 0.0f32, 0);
    let (mut ms, mut subs, mut disp) = (Vec::new(), 0u32, 0.0);
    let mut rest = None;
    for t in 0..o.seconds * hz {
        let (took, sub, d) = tick(&mut sim, &mut m, dt)?;
        ms.push(took);
        (subs, disp) = (subs + sub, disp + d);
        let (e, v, fine) = energy(&sim);
        ok &= fine;
        gain = gain.max(e - low);
        low = low.min(e);
        let k = sim.bodies.contacts();
        manifolds = manifolds.max(k.manifolds);
        if t >= hz {
            (deep_body, deep_ground, top) = (deep_body.max(k.body_m), deep_ground.max(k.ground_m), top.max(v));
        }
        let awake = sim.bodies.iter().filter(|(_, p)| !p.sleeping).count();
        rest = if awake == 0 { rest.or(Some(t)) } else { None };
        if o.series && t % (hz / 4) == 0 {
            println!("  {:>5.2} s  awake {awake:>3}  energy {e:>9.2} J  top {v:>6.2} m/s  overlap {:.2} px  {took:.2} ms", t as f32 * dt, k.body_m / S);
        }
        if took > STOP_MS * 4.0 {
            println!("  stopped at tick {t}: {took:.0} ms");
            break;
        }
    }
    let ticks = ms.len() as f64;
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| ms[((ms.len() - 1) as f64 * q) as usize];
    let (inside, lost, share) = (overlap_px(&sim), n - sim.bodies.len() as i32, 100.0 * gain / (e0 - low).max(1e-9));
    if o.seeds == 1 {
        println!(
            "{layout:<7}{n:>4}{rects:>6}{manifolds:>7}{:>8.3}{:>8.3}{:>8.2}{:>9.2}{:>8.2}{:>8.2}{:>7}{:>7.2}{:>8}{:>6}{:>5}{:>6.1}{:>7.0}",
            at(0.5),
            at(0.95),
            at(1.0),
            share,
            deep_body / S,
            deep_ground / S,
            inside,
            top,
            rest.map_or("never".into(), |t| format!("{:.1}", t as f32 * dt)),
            lost,
            if ok { "yes" } else { "NO" },
            f64::from(subs) / ticks,
            disp / ticks,
        );
    }
    Ok(Row { p95: at(0.95), worst: at(1.0), gain: share, body_px: deep_body / S, inside, top, rested: rest.map(|t| t as f32 * dt), lost, fine: ok })
}

fn mean(layout: &str, n: i32, rows: &[Row]) {
    let k = rows.len() as f64;
    let sum = |f: &dyn Fn(&Row) -> f64| rows.iter().map(f).sum::<f64>();
    let max = |f: &dyn Fn(&Row) -> f64| rows.iter().map(f).fold(0.0, f64::max);
    let rested: Vec<f32> = rows.iter().filter_map(|r| r.rested).collect();
    println!(
        "{layout:<8}{n:>4}  p95 {:>6.2} ms  worst {:>6.2}  gain {:>5.2} (most {:>5.2}) %  overlap {:>5.2} px  px in {:>5.0}  top {:>5.1} m/s  at rest {}/{} by {:.1} s  lost {}  {}",
        sum(&|r| r.p95) / k,
        max(&|r| r.worst),
        sum(&|r| r.gain) / k,
        max(&|r| r.gain),
        max(&|r| f64::from(r.body_px)),
        sum(&|r| r.inside as f64) / k,
        max(&|r| f64::from(r.top)),
        rested.len(),
        rows.len(),
        rested.iter().copied().fold(0.0, f32::max),
        rows.iter().map(|r| r.lost).sum::<i32>(),
        if rows.iter().all(|r| r.fine) { "finite" } else { "NOT FINITE" },
    );
}

pub(crate) fn run(a: &[String]) -> Result<ExitCode, String> {
    let at = a.iter().position(|x| x == "--in");
    let fill = at.and_then(|i| a.get(i + 1)).map(String::as_str);
    let many = a.iter().position(|x| x == "--seeds");
    let seeds = many.and_then(|i| a.get(i + 1)).map_or(Ok(1), |x| x.parse()).map_err(|e| format!("{e}"))?;
    let plain: Vec<&String> = a.iter().enumerate().filter(|(i, x)| !x.starts_with("--") && Some(*i) != at.map(|k| k + 1) && Some(*i) != many.map(|k| k + 1)).map(|(_, x)| x).collect();
    let layouts: Vec<&str> = plain.first().map_or(LAYOUTS.to_vec(), |l| l.split(',').collect());
    let counts: Vec<i32> = match plain.get(1) {
        Some(c) => c.split(',').map(|x| x.parse().map_err(|e| format!("{e}"))).collect::<Result<_, String>>()?,
        None => COUNTS.to_vec(),
    };
    let seconds = plain.get(2).map_or(Ok(12), |x| x.parse()).map_err(|e| format!("{e}"))?;
    let o = Options { seconds, fill, series: a.iter().any(|x| x == "--series"), seeds };
    println!("in {} for {seconds} s", fill.unwrap_or("air"));
    println!(
        "{:<7}{:>4}{:>6}{:>7}{:>8}{:>8}{:>8}{:>9}{:>8}{:>8}{:>7}{:>7}{:>8}{:>6}{:>5}{:>6}{:>7}",
        "layout", "n", "rects", "manif", "ms p50", "p95", "worst", "gain %", "body px", "grnd px", "px in", "m/s", "rest s", "lost", "fin", "sub", "disp"
    );
    for l in layouts {
        for &n in &counts {
            let rows = (0..o.seeds).map(|k| measure(l, n, &o, k)).collect::<Result<Vec<_>, _>>()?;
            if o.seeds > 1 {
                mean(l, n, &rows);
            }
            if rows.iter().any(|r| r.p95 > STOP_MS) {
                println!("{l}: stopped after {n}, a tick over {STOP_MS} ms");
                break;
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
