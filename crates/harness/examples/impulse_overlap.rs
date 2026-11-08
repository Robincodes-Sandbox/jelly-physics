//! How much of the loose-ground reactions overlap (pixel-game-4#315), on the tankfield as `?start=tankfield` builds it
//! (public/viewer/starts.js), natively on the GPU path at the viewer's world scale. `tank`: the east tank drives west
//! into the sand pit and on; `loader`: the Loader lowers its boom, drives into the pit, curls the bucket, raises it and
//! backs out; `bed`: the tank on `?start=sandbed`, off its rock pad and along 330 px of sand 20 deep. Every tick, before the tick that carries them, the edit rects' overlap (`Live::edit_overlap`): the impulse
//! rects, those with pixels an earlier rect covers, and the momentum on those pixels, which `leave_count` dropped
//! before #315. Per-tick rows to `OUT=path` (tsv), a summary on stdout.
//! `cargo run --release -p jp-harness --example impulse_overlap -- tank|loader|bed`; `SCALE=k` the world at x k (2.5);
//! `SECONDS=s` the run (16 for the tank).

use jp_gpu::{EditOverlap, Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, MBT, PixelRect};
use std::fmt::Write as _;

/// The flats' top, px above the floor, and the pit's ends (starts.js TANKFIELD).
const TOP: i32 = 34;
const PIT: (i32, i32) = (250, 330);
/// starts.js SANDBED: a rock pad to x 70 level with the sand's top, 30 px, sand to the east wall over rock at 10.
const BED: (i32, i32) = (70, 30);

/// The tankfield's rock top at column x, px (starts.js TANKFIELD's profile and PIT_FLOOR).
fn rock(x: i32, bed: bool) -> i32 {
    if bed {
        return if x < BED.0 { BED.1 } else { 10 };
    }
    let pit = |x: i32| (TOP - ((x - PIT.0) as f32 * 0.25).round() as i32).max(18);
    match x {
        _ if x < 70 => 10,
        _ if x < 110 => 16,
        _ if x < 170 => 16 + ((x - 110) as f32 * 0.3).round() as i32,
        200..218 => 16,
        250..330 => pit(x),
        _ => TOP,
    }
}

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() -> Result<(), String> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "tank".into());
    let bed = mode == "bed";
    let k: f32 = env("SCALE", 2.5);
    let s = 0.015 * k;
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, s, s)?;
    let (rock_id, sand) = (sim.table.id("rock").ok_or("rock")?, sim.table.id("sand").ok_or("sand")?);
    let grain_kg = sim.table.get(sand).map_or(1600.0, |r| r.density_kg_m3) * s * s * s;
    let mut c = commands_at(&sc, 0);
    // One fill per run of columns of equal height, as starts.js `ground` makes them.
    let mut a = 0;
    for x in 1..=400 {
        if x == 400 || rock(x, bed) != rock(a, bed) {
            c.push(Command::Fill { material: rock_id, rect: PixelRect { x0: WALL + a, y0: WALL, x1: WALL + x, y1: WALL + rock(a, bed) } });
            a = x;
        }
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return Ok(());
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    if bed {
        live.place(WALL + BED.0, WALL + 10, WALL + 400, WALL + BED.1, sand.0);
    }
    for x in PIT.0..PIT.1 {
        if !bed {
            live.place(WALL + x, WALL + rock(x, bed), WALL + x + 1, WALL + TOP, sand.0);
        }
    }
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    for _ in 0..hz {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default())?;
        live.wait()?;
    }
    let toy = jp_play::toy_factor(jp_play::world_scale_of(sim.settings.play_pixel_m));
    let surface = (WALL + if bed { BED.1 } else { TOP }) as f32 * s;
    let tank = mode == "tank" || bed;
    let vid = if tank {
        sim.bodies.add_tank(&sim.table, &sim.settings, MBT.at_scale(toy), (WALL + if bed { 30 } else { 363 }) as f32 * s, surface, if bed { 1.0 } else { -1.0 }).ok_or("no tank")?
    } else {
        let spec = jp_play::machines::machine("Loader")?.at_scale(toy);
        sim.bodies.add_machine(&sim.table, &sim.settings, &spec, (WALL + 232) as f32 * s, surface, 1.0)?
    };
    let hull = sim.bodies.vehicles().iter().find(|v| v.id == vid).map(|v| v.hull).ok_or("no hull")?;
    let seconds: f32 = env("SECONDS", if tank { 16.0 } else { 30.0 });
    let mut rows = String::from("t_s\tphase\tx_px\timpulses\toverlapping\tgiven_ns\toverlap_ns\tunder_impulse_ns\n");
    let (mut sum, mut ticks_with, mut worst) = (EditOverlap::default(), 0u32, (0.0f32, 0.0f32));
    let (mut phase, mut since) = (0u32, 0.0f32);
    let x_px = |sim: &jp_sim::Sim| sim.bodies.get(hull).map_or(f32::NAN, |(_, p)| p.x_m / s - WALL as f32);
    let x_start = x_px(&sim);
    for t in 0..(seconds * hz as f32) as u32 {
        since += dt;
        let x = x_px(&sim);
        if tank {
            // Two seconds standing on the flat, then forward at half throttle: west into the pit, or east along the bed.
            sim.bodies.steer(vid, if t >= 2 * hz { 0.5 } else { 0.0 }, 0.0);
            phase = u32::from(t >= 2 * hz);
        } else {
            // tanksand_scoop's dig: (throttle, boom, bucket) in degrees, and when the phase ends.
            let (thr, boom, tilt, next) = match phase {
                0 => (0.0, 20.0, 0.0, since >= 2.0),
                1 => (0.0, -30.0, 25.0, since >= 3.0),
                2 => (1.0, -30.0, 25.0, x > x_start + 40.0 || since >= 10.0),
                3 => (0.0, -30.0, 70.0, since >= 1.5),
                4 => (0.0, 20.0, 70.0, since >= 3.0),
                5 => (-0.5, -10.0, 70.0, x < x_start - 10.0 || since >= 10.0),
                _ => (0.0, -10.0, 70.0, false),
            };
            sim.bodies.command(vid, jp_bodies::Intent { throttle: thr, lay_to: Some(f32::to_radians(boom)), tilt_to: Some(f32::to_radians(tilt)), ..Default::default() });
            if next {
                phase += 1;
                since = 0.0;
            }
        }
        coupling.tick(&mut sim, &mut live, dt);
        let o = live.edit_overlap();
        sum.impulses += o.impulses;
        sum.overlapping += o.overlapping;
        sum.px_dv += o.px_dv;
        sum.overlap_px_dv += o.overlap_px_dv;
        sum.under_impulse_px_dv += o.under_impulse_px_dv;
        ticks_with += u32::from(o.overlapping > 0);
        if o.px_dv > 0.0 && o.overlap_px_dv / o.px_dv > worst.0 {
            worst = (o.overlap_px_dv / o.px_dv, t as f32 * dt);
        }
        let ns = |v: f32| v * grain_kg;
        let _ = writeln!(
            rows,
            "{:.4}\t{phase}\t{x:.1}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}",
            t as f32 * dt,
            o.impulses,
            o.overlapping,
            ns(o.px_dv),
            ns(o.overlap_px_dv),
            ns(o.under_impulse_px_dv)
        );
        live.tick(dt, Input::default())?;
        // As the viewer's frames do, the readback of the push lands before the next step.
        live.wait()?;
    }
    if let Ok(path) = std::env::var("OUT") {
        std::fs::write(&path, rows).map_err(|e| format!("{path}: {e}"))?;
    }
    let n = (seconds * hz as f32) as u32;
    let share = if sum.px_dv > 0.0 { sum.overlap_px_dv / sum.px_dv } else { 0.0 };
    println!(
        "{mode} x{k}: {n} ticks, {} with an overlap; impulse rects {} ({} overlapping); momentum given {:.1} N s, on overlapped pixels {:.1} N s ({:.1}%), of it under another impulse {:.1} N s; worst tick {:.1}% at {:.2} s; bearing_lock {}",
        ticks_with,
        sum.impulses,
        sum.overlapping,
        sum.px_dv * grain_kg,
        sum.overlap_px_dv * grain_kg,
        100.0 * share,
        sum.under_impulse_px_dv * grain_kg,
        100.0 * worst.0,
        worst.1,
        sim.settings.matter.bearing_lock,
    );
    Ok(())
}
