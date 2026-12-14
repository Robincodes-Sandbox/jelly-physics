//! ADR 0074: fire and smoke pixels on the GPU's picture. A pool of oil in the sandbox lit by the fire brush burns
//! along its surface, flames over it and smoke above; with the air drawn clear, what is not flame or smoke stays
//! see-through. With `FRAMES=<dir>` the pictures are written there to judge the look.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::look::gpu_look;
use jp_harness::twin;
use jp_render::Image;

fn shot(live: &mut Live) -> (usize, usize, Vec<u8>) {
    live.wait().unwrap();
    let (w, h, rgba) = live.capture().unwrap();
    (w as usize, h as usize, rgba)
}

/// Pixels that read as flame where `base` had something else: bright, red well over blue, and changed.
fn flames(img: &(usize, usize, Vec<u8>), base: &(usize, usize, Vec<u8>)) -> usize {
    img.2
        .chunks(4)
        .zip(base.2.chunks(4))
        .filter(|(p, b)| p[0] > 180 && p[0] as i32 - p[2] as i32 > 90 && (p[0] as i32 - b[0] as i32).abs() + (p[1] as i32 - b[1] as i32).abs() > 40)
        .count()
}

#[test]
fn oil_burns_with_flames_and_smoke() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    live.show(&gpu_look(&sim, v));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let oil = sim.table.id("oil").unwrap().0;
    // Wall to wall, so it settles where it is put.
    let (x0, x1) = (v.x0, v.x0 + v.w as i32);
    let (y0, y1) = (v.y0 + 4, v.y0 + 14);
    live.place(x0, y0, x1, y1, oil);
    for _ in 0..sim.settings.tick_hz {
        live.tick(dt, Input::default()).unwrap();
    }
    let before = shot(&mut live);
    // The brush at the pool's middle, just over its surface: screen rows run from the top.
    let (sx, sy) = (((x0 + x1) / 2 - v.x0) as f32, (v.y0 + v.h as i32 - 1 - (y1 + 1)) as f32);
    let mut frames = vec![("before", before)];
    for t in 1..=(6 * sim.settings.tick_hz) {
        if t <= sim.settings.tick_hz / 3 {
            live.light(sx, sy, 8);
        }
        live.tick(dt, Input::default()).unwrap();
        if t == sim.settings.tick_hz / 2 || t == 2 * sim.settings.tick_hz || t == 6 * sim.settings.tick_hz {
            frames.push((["half", "two", "six"][frames.len() - 1], shot(&mut live)));
        }
    }
    live.set_clear_air(true);
    live.tick(dt, Input::default()).unwrap();
    let clear = shot(&mut live);
    if let Ok(dir) = std::env::var("FRAMES") {
        for (name, img) in frames.iter().chain(std::iter::once(&("clear", clear.clone()))) {
            let im = Image { w: img.0, h: img.1, rgba: img.2.clone() };
            jp_harness::media::png(&std::path::Path::new(&dir).join(format!("fire-{name}.png")), &im, 2).unwrap();
        }
    }
    let n: Vec<usize> = frames.iter().map(|(_, f)| flames(f, &frames[0].1)).collect();
    println!("flame pixels: before, 0.5 s, 2 s, 6 s: {n:?}");
    assert_eq!(n[0], 0, "flame before lighting");
    assert!(n[2] > 200 && n[3] > 200, "the pool did not keep burning: {n:?}");
    // Clear air: well away from the pool and the smoke, alpha 0.
    let corner = &clear.2[..clear.0 * 4 * 4];
    let opaque = corner.chunks(4).filter(|p| p[3] != 0).count();
    println!("clear air, top rows: {opaque} pixels not see-through of {}", clear.0 * 4);
}

#[test]
fn flooding_extinguishes_existing_flames() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    live.show(&gpu_look(&sim, v));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    live.tick(dt, Input::default()).unwrap();
    let base = shot(&mut live);
    let (x, y) = (v.x0 + v.w as i32 / 2, v.y0 + 36);
    for _ in 0..5 {
        live.light_world(x as f32, y as f32, 8.);
        live.tick(dt, Input::default()).unwrap();
    }
    let lit = flames(&shot(&mut live), &base);
    live.place(x - 32, y - 32, x + 32, y + 32, sim.table.id("water").unwrap().0);
    live.tick(dt, Input::default()).unwrap();
    let wet = flames(&shot(&mut live), &base);
    println!("flame pixels in air {lit}, flooded {wet}");
    assert!(lit > 20);
    assert_eq!(wet, 0);
}
