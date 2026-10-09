//! `cargo run --release -p jp-harness --features gpu --example flatscross [k] [seconds] [pour_s]`: ADR 0050 stage C's
//! measure. The viewer's island in `k` flats (2 by default) on the live GPU path. Water is poured into the front's
//! left sea for `pour_s` seconds with crossing off, so the front stands higher than the flats behind; then it settles,
//! crossing goes on and the flats level out between them. Every tenth of a second: the water in each flat, its mean
//! rise in front metres, and the volume over all flats in front particles (a back particle is `WORLD` squared of them),
//! which must not change by one. At the end the slosh between the front and the flat behind against the two-reservoir
//! shallow-water period, and the share of the step that crossed. Non-zero if the volume changed, a speed ran away, or
//! the levels did not move toward each other.
use jp_gpu::{Input, Live};
use jp_harness::flats::{self, STRIDE, WORLD};
use jp_harness::run::new_sim;
use jp_harness::scenes::SceneId;

const TICKS_A_SAMPLE: u32 = 6;
/// Words `cross.wgsl` keeps a column and a unit.
const COL_WORDS: usize = 20;
const UNIT_WORDS: usize = 16;
/// The smallest step judged, metres: the seas wander a few centimetres at rest with crossing on.
const STEP_M: f32 = 0.05;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let k: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(2).clamp(2, flats::MAX);
    let secs: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(12.0);
    let pour_s: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let water = sim.table.id("water").ok_or("no water")?;
    let d = jp_harness::scenes::sandbox_density(0.015);
    let (c, view) = flats::island(k, d, &sim.table, &sc);
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 600_000)?;
    let mut look = jp_harness::look::gpu_look(&sim, view);
    flats::look(&mut look, k, d, sc.view);
    live.show(&look);
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let at = Census { x0: view.x0, y0: view.y0, stride: STRIDE * d, k, water: water.0, s };

    // The step: the front raised with nothing crossing, then left to settle. Rises are from the island at rest.
    live.set_crossing(false);
    let rest = at.take(&live)?;
    let pour = Input { x: w as f32 * 0.15, y: h as f32 * 0.25, pour: true, width_px: 48, material: water.0, ..Input::default() };
    for t in 0..((pour_s + 3.0) * hz as f32) as u32 {
        live.tick(dt, if (t as f32) < pour_s * hz as f32 { pour } else { Input::default() })?;
    }
    let start = at.take(&live)?;
    if std::env::var_os("UNITS").is_some() {
        units(&mut live, dt)?;
    }
    let v0 = start.volume();
    let step: Vec<f32> = (0..k as usize).map(|f| start.rise(&rest, f, s)).collect();
    println!("rest water {:?}; the step from it, m: {step:?}", rest.n);
    println!("flats {k}: water {:?} particles, volume {v0} front particles; wide {:?} px", start.n, start.wide);
    live.set_crossing(std::env::var_os("OFF").is_none());
    let mut series = Vec::new();
    let mut worst = 0i64;
    for i in 1..=(secs * hz as f32) as u32 / TICKS_A_SAMPLE {
        for _ in 0..TICKS_A_SAMPLE {
            live.tick(dt, Input::default())?;
        }
        if !live.vmax.is_finite() || live.vmax > 30.0 {
            return Err(format!("vmax {} m/s: stopping", live.vmax));
        }
        let c = at.take(&live)?;
        worst = worst.max((c.volume() - v0).abs());
        let rise: Vec<f32> = (0..k as usize).map(|f| c.rise(&rest, f, s)).collect();
        let t = (i * TICKS_A_SAMPLE) as f32 * dt;
        series.push((t, rise.clone()));
        if i % 5 == 0 {
            let r: Vec<String> = rise.iter().map(|r| format!("{:+.4}", r)).collect();
            println!("{t:5.1} s water {:?} rise m [{}] volume {:+} sub {} vmax {:.2}", c.n, r.join(" "), c.volume() - v0, live.substeps, live.vmax);
            if std::env::var_os("FAST").is_some() {
                at.fastest(&live, 3)?;
            }
        }
    }
    if std::env::var_os("UNITS").is_some() {
        units(&mut live, dt)?;
    }
    for (name, ms, n) in live.profile_cross()? {
        println!("  {name:14} {ms:.3} ms {n} dispatches");
    }
    let (t_s, theory) = period(&series, &rest, s, sim.settings.gravity_m_s2, &live);
    println!("slosh front against the flat behind: period {} s measured, {theory:.2} s by two reservoirs", t_s.map_or("none".into(), |t| format!("{t:.2}")));
    let first = step[0] - step[1];
    let last = series.last().map(|e| e.1[0] - e.1[1]).unwrap_or(0.0);
    println!("step front over behind: {first:+.4} m at the start, {last:+.4} m at the end; volume off by {worst} at worst");
    if worst != 0 {
        return Err(format!("the volume changed by {worst} front particles"));
    }
    // A step under STEP_M is within the rest's wander; only a real one is judged.
    if first.abs() > STEP_M && last.abs() > 0.5 * first.abs() {
        return Err("the flats did not level toward each other".into());
    }
    Ok(())
}

/// Where the flats are, to count the water in each.
struct Census {
    x0: i32,
    y0: i32,
    stride: i32,
    k: u32,
    water: u16,
    s: f32,
}

/// Columns counted, wider than any look's.
const COLUMNS: usize = 4096;

/// The water in each flat; per flat and column, the matter in it and whether any of it is water; the columns of each
/// flat with water.
struct Count {
    n: Vec<i64>,
    all: Vec<Vec<i32>>,
    wet: Vec<Vec<bool>>,
    wide: Vec<usize>,
}

impl Census {
    /// The `n` fastest particles: flat, column, row above its floor, material, speed in its flat's m/s.
    fn fastest(&self, live: &Live, n: usize) -> Result<(), String> {
        let mut all: Vec<([f32; 4], u16)> = live.read_particles_of()?;
        all.sort_by(|a, b| b.0[2].hypot(b.0[3]).total_cmp(&a.0[2].hypot(a.0[3])));
        for (p, m) in all.iter().take(n) {
            let (px, py) = ((p[0] / self.s).floor() as i32 - self.x0, (p[1] / self.s).floor() as i32 - self.y0);
            let f = py.div_euclid(self.stride);
            println!("      fast: flat {f} col {px} row {} mat {m} v ({:+.2}, {:+.2})", py - f * self.stride, p[2], p[3]);
        }
        Ok(())
    }

    fn take(&self, live: &Live) -> Result<Count, String> {
        let k = self.k as usize;
        let mut n = vec![0i64; k];
        let mut all = vec![vec![0i32; COLUMNS]; k];
        let mut wet = vec![vec![false; COLUMNS]; k];
        for (p, m) in live.read_particles_of()? {
            let (px, py) = ((p[0] / self.s).floor() as i32 - self.x0, (p[1] / self.s).floor() as i32 - self.y0);
            let f = py.div_euclid(self.stride);
            if !(0..self.k as i32).contains(&f) || !(0..COLUMNS as i32).contains(&px) {
                continue;
            }
            let (f, x) = (f as usize, px as usize);
            all[f][x] += 1;
            if m == self.water {
                n[f] += 1;
                wet[f][x] = true;
            }
        }
        let wide = wet.iter().map(|w| w.iter().filter(|&&w| w).count()).collect();
        Ok(Count { n, all, wet, wide })
    }
}

impl Count {
    /// In front particles: a back flat's particle is `WORLD` squared of them.
    fn volume(&self) -> i64 {
        self.n.iter().enumerate().map(|(f, &n)| if f == 0 { n } else { n * i64::from(WORLD * WORLD) }).sum()
    }

    /// Flat f's sea's mean rise since `start` in front metres: the matter over the columns that held water then, so
    /// soil slumping into the sea raises it as water does.
    fn rise(&self, start: &Count, f: usize, s: f32) -> f32 {
        let px = if f == 0 { 1.0 } else { WORLD as f32 };
        let d: i64 = (0..COLUMNS).filter(|&x| start.wet[f][x]).map(|x| i64::from(self.all[f][x] - start.all[f][x])).sum();
        d as f32 / start.wide[f].max(1) as f32 * px * s
    }
}

/// The measured period of the front's rise less the next flat's, from its upward zero crossings, and the two-reservoir
/// period: reservoirs as wide as each sea and the flats' spacing deep, joined over the front's sea, the depth of the
/// side that drains.
fn period(series: &[(f32, Vec<f32>)], start: &Count, s: f32, g: f32, live: &Live) -> (Option<f32>, f32) {
    let diff: Vec<(f32, f32)> = series.iter().map(|(t, r)| (*t, r[0] - r[1])).collect();
    let mut ups = Vec::new();
    for w in diff.windows(2) {
        let ((t0, a), (t1, b)) = (w[0], w[1]);
        if a < 0.0 && b >= 0.0 {
            ups.push(t0 + (t1 - t0) * (-a) / (b - a).max(1e-9));
        }
    }
    let measured = (ups.len() >= 2).then(|| (ups[ups.len() - 1] - ups[0]) / (ups.len() - 1) as f32);
    let dz = live.flat_spacing_m();
    let lf = start.wide[0] as f32 * s;
    let lb = start.wide[1] as f32 * s * WORLD as f32;
    let depth = |f: usize| start.n[f] as f32 / start.wide[f].max(1) as f32 * s * if f == 0 { 1.0 } else { WORLD as f32 };
    let w = |h: f32| (g * h / (dz * dz) * (1.0 + lf.min(lb) / lb)).sqrt();
    let half = |h: f32| std::f32::consts::PI / w(h).max(1e-6);
    (measured, half(depth(0)) + half(depth(1)))
}

/// The crossing's columns and units after one tick with it on, every fourth unit.
fn units(live: &mut Live, dt: f32) -> Result<(), String> {
    live.set_crossing(true);
    live.tick(dt, Input::default())?;
    live.set_crossing(false);
    let (pair, col, units) = live.crossing()?;
    let wd = col.len() / (2 * COL_WORDS);
    println!("pair {pair}, {wd} columns; units with flow: per column liquid, surface, top liquid row, head | q acc want | levels over the sea, front px");
    let side = |x: i64, off: usize| -> String {
        if !(0..wd as i64).contains(&x) {
            return "-".into();
        }
        let c = COL_WORDS * (off + x as usize);
        format!("{}/{}/{}/{}", col[c + 1], col[c + 3], col[c + 2] >> 8, col[c + 12])
    };
    for u in 0..wd {
        let q = f32::from_bits(units[UNIT_WORDS * u]);
        if q == 0.0 && (std::env::var_os("ALL").is_none() || u % 8 != 0) {
            continue;
        }
        let x0 = 2 * u as i64 - (wd / 2) as i64;
        let (x0, n) = if pair == 0 { (x0, 2) } else { (u as i64, 1) };
        let a: Vec<String> = (0..n).map(|k| side(x0 + k, 0)).collect();
        let acc = f32::from_bits(units[UNIT_WORDS * u + 1]);
        let (ea, eb) = (f32::from_bits(units[UNIT_WORDS * u + 5]), f32::from_bits(units[UNIT_WORDS * u + 6]));
        println!("{u:4} a {} | b {} | {q:+.4} {acc:+.3} {} | ea {ea:+.1} eb {eb:+.1}", a.join(" "), side(u as i64, wd), units[UNIT_WORDS * u + 2] as i32);
    }
    Ok(())
}
