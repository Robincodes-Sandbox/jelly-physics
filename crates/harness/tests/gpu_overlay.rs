//! ADR 0074: the overlays on the GPU's picture. A settled pool drawn with the pressure overlay is navy at its surface
//! and greener and paler with depth, as hydrostatic pressure grows; the air above it is the same pixel for pixel
//! with the overlay on as off; the temperature overlay over an all-ambient pool is its grey. With `FRAMES=<dir>`
//! the three pictures are written there to judge the look.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live, Overlay};
use jp_harness::look::gpu_look;
use jp_harness::twin;
use jp_render::Image;

fn shot(live: &mut Live, o: Overlay) -> (usize, usize, Vec<u8>) {
    live.set_overlay(o);
    let (w, h, rgba) = live.capture().unwrap();
    (w as usize, h as usize, rgba)
}

/// Mean colour over screen rows r0..r1 of columns c0..c1.
fn mean(img: &(usize, usize, Vec<u8>), c0: usize, c1: usize, r0: usize, r1: usize) -> [f32; 3] {
    let mut s = [0.0f32; 3];
    for r in r0..r1 {
        for c in c0..c1 {
            let i = (r * img.0 + c) * 4;
            (0..3).for_each(|k| s[k] += f32::from(img.2[i + k]));
        }
    }
    s.map(|v| v / ((r1 - r0) * (c1 - c0)) as f32)
}

#[test]
fn pressure_overlay_grows_with_depth_and_leaves_the_air() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    live.show(&gpu_look(&sim, v));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    // A pool 1.5 m deep at 1.5 cm a pixel: about 15 kPa at its floor.
    let (x0, x1) = (v.x0 + 20, v.x0 + v.w as i32 - 20);
    let (y0, y1) = (v.y0 + 10, v.y0 + 110);
    live.place(x0, y0, x1, y1, 0);
    for _ in 0..(3 * sim.settings.tick_hz) {
        live.tick(dt, Input::default()).unwrap();
    }
    // capture() encodes a fresh view. Hold the same tick across all modes
    // so a travelling drop cannot move between the two samples (#417).
    live.wait().unwrap();
    let plain = shot(&mut live, Overlay::None);
    let press = shot(&mut live, Overlay::Pressure);
    let temp = shot(&mut live, Overlay::Temperature);
    let restored = shot(&mut live, Overlay::None);
    assert_eq!(plain.2, restored.2, "overlay changed the underlying picture");
    if let Ok(dir) = std::env::var("FRAMES") {
        for (name, img) in [("none", &plain), ("pressure", &press), ("temperature", &temp)] {
            let im = Image { w: img.0, h: img.1, rgba: img.2.clone() };
            jp_harness::media::png(&std::path::Path::new(&dir).join(format!("overlay-{name}.png")), &im, 2).unwrap();
        }
    }
    // Screen rows from the top, so a higher world row is a lower screen row: the pool settles a little below y1.
    let row = |y: i32| (v.y0 + v.h as i32 - 1 - y) as usize;
    let (c0, c1) = ((x0 - v.x0 + 40) as usize, (x1 - v.x0 - 40) as usize);
    let deep = mean(&press, c0, c1, row(y0 + 15), row(y0 + 5));
    let shallow = mean(&press, c0, c1, row(y1 - 30), row(y1 - 40));
    let luma = |c: [f32; 3]| 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2];
    println!("pressure overlay: deep {deep:?} shallow {shallow:?}");
    assert!(luma(deep) > luma(shallow) + 30.0, "deep {deep:?} not brighter than shallow {shallow:?}");
    // The air well above the pool: untouched by either overlay.
    let (a0, a1) = (row(y1 + 60), row(y1 + 30));
    for o in [&press, &temp] {
        assert_eq!(&o.2[a0 * o.0 * 4..a1 * o.0 * 4], &plain.2[a0 * plain.0 * 4..a1 * plain.0 * 4], "the overlay drew on the air");
    }
    // Ambient water in the temperature overlay: near its grey (0.45, 0.47, 0.5) at four fifths.
    let t = mean(&temp, c0, c1, row(y0 + 40), row(y0 + 30));
    println!("temperature overlay, ambient pool: {t:?}");
    assert!((t[0] - t[2]).abs() < 40.0 && t[1] > 70.0, "ambient pool not grey: {t:?}");
}
