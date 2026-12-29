//! `jp bench materials [sets,...] [seconds] [--wide]`: what variety costs, apart from quantity (pixel-game-4#515). Every row is
//! the sandbox filled to the same height, so the same pixels, with the named materials in equal upright bands eight
//! pixels wide, or one band each with `--wide`; only how many and which materials changes. One row a run,
//! from the last second: particles, substeps a tick, dispatches a substep and a tick, fastest particle, and the GPU's
//! ms a tick phase by phase. The counts hold on a busy machine; the ms do not.
//! `jp bench materials spent`: the passes before and after a material is erased from water, and after lava placed cold
//! sets (ADR 0171); non-zero if a pass outlives its matter or misses it.
//! `jp bench materials ticks [name,...]`: wall ms a tick, recording and the wait for the GPU included, median and 95th
//! percentile over four seconds after one of settling in: water; water whose sand was erased; water with
//! a twentieth of sand; water, sand and honey.

use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};
use std::process::ExitCode;

const FILL_PX: i32 = 64;
const FINE_PX: i32 = 8;

/// The sets, by rising variety: within one family, then across families.
const SETS: &[(&str, &[&str])] = &[
    ("water", &["water"]),
    ("thin2", &["water", "oil"]),
    ("thin4", &["water", "oil", "brine", "mercury"]),
    ("sand", &["sand"]),
    ("grain4", &["sand", "gravel", "salt", "flour"]),
    ("honey", &["honey"]),
    ("thick4", &["honey", "tar", "lava", "oobleck"]),
    ("wet2", &["water", "sand"]),
    ("wet3", &["water", "sand", "honey"]),
    ("hot4", &["water", "sand", "honey", "lava"]),
    ("all8", &["water", "sand", "honey", "lava", "oil", "gravel", "snow", "mercury"]),
    ("speck", &["water", "water", "water", "water", "water", "water", "water", "honey"]),
];

pub(crate) fn run(a: &[String]) -> Result<ExitCode, String> {
    let plain: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    let seconds: u32 = plain.get(1).map_or(Ok(4), |x| x.parse()).map_err(|e| format!("{e}"))?;
    if plain.first().is_some_and(|p| *p == "spent") {
        return spent();
    }
    if plain.first().is_some_and(|p| *p == "ticks") {
        return ticks(plain.get(1).map(|p| p.as_str()));
    }
    let wide = a.iter().any(|x| x == "--wide");
    for (name, set) in SETS {
        if plain.first().is_some_and(|p| *p != "all" && !p.split(',').any(|x| x == *name)) {
            continue;
        }
        measure(name, set, seconds, wide)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn measure(name: &str, set: &[&str], seconds: u32, wide: bool) -> Result<(), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let mut c = commands_at(&sc, 0);
    let band = if wide { SANDBOX_W / set.len() as i32 } else { FINE_PX };
    for k in 0..SANDBOX_W / band {
        let id = set[k as usize % set.len()];
        let material = sim.table.id(id).ok_or(format!("no {id}"))?;
        c.push(Command::Fill { material, rect: PixelRect { x0: WALL + k * band, y0: WALL, x1: WALL + (k + 1) * band, y1: WALL + FILL_PX } });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 100_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let (mut subs, mut top) = (0, 0.0f32);
    for t in 0..seconds * hz {
        live.tick(1.0 / hz as f32, Input::default())?;
        live.wait()?;
        if live.substeps > 40 {
            println!("{name}: stopped at tick {t}, {} substeps", live.substeps);
            return Ok(());
        }
        if t >= (seconds - 1) * hz {
            (subs, top) = (subs + live.substeps, top.max(live.vmax));
        }
    }
    let sub = f64::from(subs) / f64::from(hz);
    let each = live.matter.dispatches_per_substep();
    print!("{name:<7} {:>2} mat  {:>6} parts  {sub:>5.2} sub  {each:>4} disp/sub  {:>6.0} disp/tick  top {top:>5.2} m/s ", set.len(), live.particles(), sub * each as f64);
    let names = live.matter.phase_names();
    let mut best = live.matter.profile()?;
    for _ in 0..4 {
        for (b, n) in best.iter_mut().zip(live.matter.profile()?).take(names.len()) {
            b.1 = b.1.min(n.1);
        }
    }
    let mut total = 0.0;
    for (k, n) in names.iter().enumerate() {
        let ms = best.get(k).map_or(0.0, |b| b.1) * sub;
        total += ms;
        if ms >= 0.05 {
            print!(" {n} {ms:.2}");
        }
    }
    let heat = live.matter.profile_heat()?;
    let once: f64 = heat.iter().take_while(|e| e.0 == "heat" || e.0 == "air").map(|e| e.1).sum();
    println!(" | heat+air {once:.2} | {:.2} ms", total + once);
    Ok(())
}

/// Water with a corner of something else, which is then erased; and cold lava alone, which sets to a grain.
fn spent() -> Result<ExitCode, String> {
    let mut good = true;
    for (id, cold) in [("sand", false), ("honey", false), ("lava", true)] {
        let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
        let water = sim.table.id("water").ok_or("no water")?;
        let other = sim.table.id(id).ok_or(format!("no {id}"))?;
        let mut c = commands_at(&sc, 0);
        let fill = |material, x0, x1| Command::Fill { material, rect: PixelRect { x0: WALL + x0, y0: WALL, x1: WALL + x1, y1: WALL + 32 } };
        if !cold {
            c.push(fill(water, 40, SANDBOX_W));
            c.push(fill(other, 0, 40));
        }
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 100_000)?;
        live.show(&jp_harness::look::gpu_look(&sim, sc.view));
        let dt = 1.0 / sim.settings.tick_hz as f32;
        if cold {
            for k in 0..400 {
                live.place_moving_temp((WALL + 100 + k % 20) as f32 + 0.5, (WALL + k / 20) as f32 + 0.5, 0.0, 0.0, other.0, 20.0);
            }
        }
        let run = |live: &mut Live, ticks: u32| -> Result<(), String> {
            for _ in 0..ticks {
                live.tick(dt, Input::default())?;
                live.wait()?;
            }
            Ok(())
        };
        run(&mut live, 5)?;
        let (before, at) = (live.passes_on(), live.matter.dispatches_per_substep());
        if !cold {
            live.erase_material(0, 0, SANDBOX_W + 2 * WALL, 400, other.0);
        }
        run(&mut live, 60)?;
        let (after, then) = (live.passes_on(), live.matter.dispatches_per_substep());
        let ok = if cold { after.0 } else { (before.0 || before.1) && after == (false, false) };
        good &= ok;
        println!("{id:<6} (grains, viscous) {before:?} {at} disp/sub, a second later {after:?} {then}  {} parts  {}", live.particles(), if ok { "ok" } else { "WRONG" });
    }
    Ok(if good { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// One band of sand in twenty: a pinch of grains in a sandbox of water.
const FEW: &[&str] = &[
    "water", "water", "water", "water", "water", "water", "water", "water", "water", "water", "sand", "water", "water", "water", "water", "water",
    "water", "water", "water", "water",
];

fn ticks(only: Option<&str>) -> Result<ExitCode, String> {
    for (name, set, erase) in [("water", &["water"][..], None), ("sand gone", &["water", "sand"][..], Some("sand")), ("few grains", FEW, None), ("all three", &["water", "sand", "honey"][..], None)] {
        if only.is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
        let mut c = commands_at(&sc, 0);
        for k in 0..SANDBOX_W / FINE_PX {
            let id = set[k as usize % set.len()];
            let material = sim.table.id(id).ok_or(format!("no {id}"))?;
            c.push(Command::Fill { material, rect: PixelRect { x0: WALL + k * FINE_PX, y0: WALL, x1: WALL + (k + 1) * FINE_PX, y1: WALL + FILL_PX } });
        }
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 100_000)?;
        live.show(&jp_harness::look::gpu_look(&sim, sc.view));
        let hz = sim.settings.tick_hz;
        let (mut ms, mut subs) = (Vec::new(), 0);
        for t in 0..5 * hz {
            if t == 10
                && let Some(id) = erase.and_then(|e| sim.table.id(e))
            {
                live.erase_material(0, 0, SANDBOX_W + 2 * WALL, 400, id.0);
            }
            let from = std::time::Instant::now();
            live.tick(1.0 / hz as f32, Input::default())?;
            live.wait()?;
            if live.substeps > 40 {
                return Err(format!("{name}: stopped at tick {t}, {} substeps", live.substeps));
            }
            if t >= hz {
                ms.push(from.elapsed().as_secs_f64() * 1e3);
                subs += live.substeps;
            }
        }
        ms.sort_by(f64::total_cmp);
        let at = |q: f64| ms.get(((ms.len() - 1) as f64 * q) as usize).copied().unwrap_or(f64::NAN);
        println!(
            "{name:<10} {:>6} parts  {:>5.2} sub  {:>4} disp/sub  ms a tick: middle {:.2}  p95 {:.2}  worst {:.2}",
            live.particles(), f64::from(subs) / ms.len() as f64, live.matter.dispatches_per_substep(), at(0.5), at(0.95), at(1.0)
        );
    }
    Ok(ExitCode::SUCCESS)
}
