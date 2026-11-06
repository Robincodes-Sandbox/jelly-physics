//! `cargo run --release -p jp-harness --example hdrstrip <lava|fire|cave|cost|calibrate> [out dir]`: HDR and auto
//! exposure (pixel-game-4#195) on the live GPU path, headless, in the sandbox at 1.5 cm, at 1225 x 672.
//!
//! - `lava`: a dark room (rock ceiling, the sun off); after a second lava pours through 3 s and settles. Every 0.1 s
//!   prints the exposure and the emission. Stills at the end, 9 s, off, ACES and AgX: taken last, since turning HDR
//!   back on snaps the exposure.
//! - `fire`: oil on the floor of the dark room, lit at half a second. Every 0.1 s as `lava`; stills at the end, 6 s.
//! - `cave`: a sunlit snow field beside a cave under rock; at 2 s the view walks into the cave over 1.5 s, holds, at
//!   9 s walks out over 1.5 s and holds. Every 0.1 s the exposure. Stills in the cave and on the snow, three ways.
//! - `cost`: the lava scene at 5 s, the view's kernels timed with HDR off and on and the meter, and the draw, seven
//!   runs each: median and range.
//! - `calibrate`: the sandbox as the viewer opens it, lit: empty, with sand and water, under snow; the metered level
//!   and the mean luma off and on.
//!
//! Stills are written to `out dir` (~/Movies/jelly-hdr).
use jp_gpu::{Exposure, Input, Live, Rows, Tonemap};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_H, SANDBOX_W, SceneId, WALL};
use jp_render::{Image, View};
use jp_sim::{Command, PixelRect, Sim};
use std::path::{Path, PathBuf};

const W: u32 = 1225;
const H: u32 = 672;
const HZ: usize = 60;

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 }
}

/// The sandbox with `fills`, settled for a tick on the CPU, and its live view.
fn scene(fills: &[(&str, PixelRect)]) -> Result<(Sim, View, Live), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let mut c = commands_at(&sc, 0);
    for (m, r) in fills {
        c.push(Command::Fill { material: sim.table.id(m).ok_or(format!("no {m}"))?, rect: *r });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(W, H, &sim.world, &sim.table, &sim.settings, 300_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    Ok((sim, sc.view, live))
}

/// Linear luminance (Rec. 709) of each emission pixel: the largest, the mean, and the pixels past white (over 1).
fn emission(live: &Live) -> Result<(f32, f32, usize), String> {
    let e = live.emission()?;
    let y: Vec<f32> = e.iter().map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).collect();
    let top = y.iter().copied().fold(0.0, f32::max);
    Ok((top, y.iter().sum::<f32>() / y.len().max(1) as f32, y.iter().filter(|&&v| v > 1.0).count()))
}

fn row(t: f32, e: &Exposure, em: (f32, f32, usize)) {
    println!(
        "{t:5.1}  ev {:+.3}  lum {:+.3}  level {:+.3}  meter emit max {:.3} mean {:.4}  buffer max {:.3} mean {:.5} over-white px {}",
        e.ev, e.lum, e.level, e.emit_max, e.emit_mean, em.0, em.1, em.2
    );
}

/// Sorted sRGB luma (0 to 255) of a capture's pixels.
fn lumas(rgba: &[u8]) -> Vec<f32> {
    let mut v: Vec<f32> = rgba.chunks(4).map(|p| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])).collect();
    v.sort_by(f32::total_cmp);
    v
}

/// Captures off, ACES and AgX in that order of the same moment, saves each as `name-<curve>.png`, prints each one's
/// luma mean, 5th and 95th percentile, the share of pixels under 8 and over 250, and the mean change from off.
fn stills(live: &mut Live, out: &Path, name: &str) -> Result<(), String> {
    let on = live.tonemap();
    let mut shots = Vec::new();
    for t in [Tonemap::Aces, Tonemap::Agx, Tonemap::Off] {
        live.set_tonemap(t);
        shots.push((t, live.capture()?));
    }
    live.set_tonemap(on);
    shots.rotate_right(1);
    let off = shots[0].1.2.clone();
    for (t, (w, h, rgba)) in &shots {
        let l = lumas(rgba);
        let n = l.len().max(1) as f32;
        let pick = |q: f32| l.get(((n - 1.0) * q) as usize).copied().unwrap_or(0.0);
        let dark = l.iter().filter(|&&v| v < 8.0).count() as f32 / n;
        let blown = l.iter().filter(|&&v| v > 250.0).count() as f32 / n;
        let change = rgba.iter().zip(&off).map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / (0.75 * rgba.len() as f32);
        let curve = format!("{t:?}").to_lowercase();
        println!(
            "still {name}-{curve}: luma mean {:.1} p5 {:.1} p95 {:.1}  under 8 {:.1}%  over 250 {:.2}%  mean change from off {change:.1}",
            l.iter().sum::<f32>() / n,
            pick(0.05),
            pick(0.95),
            100.0 * dark,
            100.0 * blown
        );
        let file = out.join(format!("{name}-{curve}.png"));
        media::png(&file, &Image { w: *w as usize, h: *h as usize, rgba: rgba.clone() }, 1)?;
    }
    Ok(())
}

/// The dark room: rock walls, a rock ceiling with a gap, lava from above the gap.
fn lava_room() -> Result<(Sim, View, Live), String> {
    let mid = SANDBOX_W / 2;
    let (sim, view, mut live) = scene(&[
        ("rock", rect(0, 150, mid - 14, 162)),
        ("rock", rect(mid + 14, 150, SANDBOX_W, 162)),
        ("rock", rect(40, 0, 70, 40)),
        ("rock", rect(SANDBOX_W - 90, 0, SANDBOX_W - 50, 60)),
    ])?;
    live.set_lighting(false);
    live.set_tonemap(Tonemap::Agx);
    Ok((sim, view, live))
}

fn lava_pour(sim: &Sim, t: f32) -> Input {
    let pouring = (1.0..4.0).contains(&t);
    let lava = sim.table.id("lava").map_or(0, |m| m.0);
    let rows = pouring.then_some(Rows { x: WALL + SANDBOX_W / 2 - 8, y: WALL + 145, width: 16, rows_per_s: 60.0 });
    Input { rows, material: lava, ..Input::default() }
}

fn lava(out: &Path) -> Result<(), String> {
    let (sim, _, mut live) = lava_room()?;
    let dt = 1.0 / HZ as f32;
    println!("lava pour in a dark room: sun off, pour 1 to 4 s, AgX; every 0.1 s");
    for k in 0..90 {
        for _ in 0..HZ / 10 {
            live.tick(dt, lava_pour(&sim, k as f32 / 10.0))?;
        }
        let t = (k + 1) as f32 / 10.0;
        let e = live.meter()?;
        row(t, &e, emission(&live)?);
        if k + 1 == 90 {
            stills(&mut live, out, "lava")?;
        }
    }
    Ok(())
}

/// Oil on the floor of the dark room, lit across its middle from 0.5 to 1 s, then left to burn.
fn fire(out: &Path) -> Result<(), String> {
    let mid = SANDBOX_W / 2;
    let (_, _, mut live) = scene(&[
        ("rock", rect(0, 150, mid - 14, 162)),
        ("rock", rect(mid + 14, 150, SANDBOX_W, 162)),
        ("oil", rect(mid - 70, 0, mid + 70, 8)),
    ])?;
    live.set_lighting(false);
    live.set_tonemap(Tonemap::Agx);
    let dt = 1.0 / HZ as f32;
    println!("oil fire in a dark room: sun off, lit 0.5 to 1 s, AgX; every 0.1 s");
    for k in 0..60 {
        for _ in 0..HZ / 10 {
            if (5..10).contains(&k) {
                live.light(W as f32 / 2.0, H as f32 - 30.0, 60);
            }
            live.tick(dt, Input::default())?;
        }
        let e = live.meter()?;
        row((k + 1) as f32 / 10.0, &e, emission(&live)?);
        if k + 1 == 60 {
            stills(&mut live, out, "fire")?;
        }
    }
    Ok(())
}

fn cave_view(x0: i32) -> View {
    View { x0, y0: 0, w: 204, h: 112 }
}

fn cave(out: &Path) -> Result<(), String> {
    let (sim, _, mut live) = scene(&[
        ("snow", rect(0, 0, 196, 56)),
        ("ice", rect(60, 56, 120, 64)),
        ("rock", rect(200, 70, SANDBOX_W, SANDBOX_H)),
        ("rock", rect(200, 0, SANDBOX_W, 6)),
        ("gravel", rect(260, 6, 330, 12)),
    ])?;
    live.set_lighting(true);
    live.set_tonemap(Tonemap::Agx);
    let far = (SANDBOX_W + 2 * WALL) - 204;
    let at = |t: f32| -> i32 {
        let s = if t < 2.0 {
            0.0
        } else if t < 3.5 {
            (t - 2.0) / 1.5
        } else if t < 9.0 {
            1.0
        } else if t < 10.5 {
            1.0 - (t - 9.0) / 1.5
        } else {
            0.0
        };
        (s * far as f32).round() as i32
    };
    let dt = 1.0 / HZ as f32;
    let mut x0 = at(0.0);
    live.show(&jp_harness::look::gpu_look(&sim, cave_view(x0)));
    println!("bright snow into a cave: sun on, walk in 2 to 3.5 s, out 9 to 10.5 s, AgX; every 0.1 s");
    for k in 0..140 {
        let t = k as f32 / 10.0;
        if at(t) != x0 {
            x0 = at(t);
            live.show(&jp_harness::look::gpu_look(&sim, cave_view(x0)));
        }
        for _ in 0..HZ / 10 {
            live.tick(dt, Input::default())?;
        }
        let e = live.meter()?;
        print!("x0 {x0:3} ");
        row(t + 0.1, &e, emission(&live)?);
        if k + 1 == 19 {
            stills(&mut live, out, "snow")?;
        }
        if k + 1 == 89 {
            stills(&mut live, out, "cave")?;
        }
    }
    Ok(())
}

fn spread(v: &mut [f64]) -> String {
    v.sort_by(f64::total_cmp);
    format!("median {:.3} ms (range {:.3} to {:.3}, n {})", v[v.len() / 2], v[0], v[v.len() - 1], v.len())
}

fn cost() -> Result<(), String> {
    let (sim, _, mut live) = lava_room()?;
    let dt = 1.0 / HZ as f32;
    for k in 0..300 {
        live.tick(dt, lava_pour(&sim, k as f32 / HZ as f32))?;
    }
    let phase = |p: &[(String, f64, usize)], name: &str| p.iter().find(|e| e.0 == name).map_or(0.0, |e| e.1);
    let (mut v_off, mut v_on, mut meter, mut d_off, mut d_on) = (vec![], vec![], vec![], vec![], vec![]);
    for _ in 0..7 {
        live.set_tonemap(Tonemap::Off);
        v_off.push(phase(&live.profile_view()?, "view"));
        d_off.push(live.time_draw(50)?);
        live.set_tonemap(Tonemap::Agx);
        let p = live.profile_view()?;
        v_on.push(phase(&p, "view"));
        meter.push(phase(&p, "hdr"));
        d_on.push(live.time_draw(50)?);
    }
    println!("lava room at 5 s, 1225 x 672, GPU shared with other jobs, so noisy:");
    println!("view kernels, HDR off: {}", spread(&mut v_off));
    println!("view kernels, HDR on (emission writes): {}", spread(&mut v_on));
    println!("meter: {}", spread(&mut meter));
    println!("draw (wall time over 50), HDR off: {}", spread(&mut d_off));
    println!("draw (wall time over 50), HDR on: {}", spread(&mut d_on));
    Ok(())
}

fn calibrate(out: &Path) -> Result<(), String> {
    let setups: [(&str, Vec<(&str, PixelRect)>); 3] = [
        ("empty", vec![]),
        ("sand-water", vec![("sand", rect(0, 0, SANDBOX_W / 2, 40)), ("water", rect(SANDBOX_W / 2, 0, SANDBOX_W, 30))]),
        ("snow", vec![("snow", rect(0, 0, SANDBOX_W, 60))]),
    ];
    for (name, fills) in setups {
        let (_, _, mut live) = scene(&fills)?;
        live.set_lighting(true);
        live.set_tonemap(Tonemap::Agx);
        for _ in 0..30 {
            live.tick(1.0 / HZ as f32, Input::default())?;
        }
        let e = live.meter()?;
        println!("{name}: level {:+.3} ev {:+.3}", e.level, e.ev);
        stills(&mut live, out, &format!("calibrate-{name}"))?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(2).map_or_else(|| PathBuf::from("target/hdrstrip"), PathBuf::from);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    match a.get(1).map_or("lava", String::as_str) {
        "lava" => lava(&out),
        "cave" => cave(&out),
        "fire" => fire(&out),
        "cost" => cost(),
        "calibrate" => calibrate(&out),
        s => Err(format!("{s}: lava, fire, cave, cost or calibrate")),
    }
}
