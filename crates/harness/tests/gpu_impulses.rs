//! Impulse rects add (pixel-game-4#315): every edit rect a particle is in applies, in the order given, so two reactions
//! over one patch of grains give it both their momenta. Before, pour.wgsl's `leave_count` took the first rect holding
//! the particle and no other: a second reaction, or a round's push under a stain or a kick, was lost.
//!
//! A sand bed at rest; two impulse rects overlap over its middle, a third lies under a scorch rect. One tick on, the
//! grains' mean speed in each part of the bed and the bed's whole momentum are each rect's share, summed.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::look::gpu_look;
use jp_harness::twin;

/// The bed's rows and the rects' columns, px from the view's corner.
const BED: (i32, i32) = (0, 24);
const R1: (i32, i32) = (60, 100);
const R2: (i32, i32) = (80, 120);
const R3: (i32, i32) = (160, 200);
/// Each rect's change of speed, m/s, along x.
const DV: [f32; 3] = [0.4, 0.6, 0.5];

#[test]
fn overlapping_impulses_add_and_a_stain_does_not_block_one() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 200_000) else { return };
    live.show(&gpu_look(&sim, v));
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let sand = sim.table.id("sand").unwrap();
    live.place(v.x0 + 40, v.y0 + BED.0, v.x0 + 240, v.y0 + BED.1, sand.0);
    for _ in 0..hz {
        live.tick(dt, Input::default()).unwrap();
    }
    let (y0, y1) = (v.y0 + BED.0 - 4, v.y0 + BED.1 + 8);
    assert!(live.impulse(v.x0 + R1.0, y0, v.x0 + R1.1, y1, DV[0], 0.0, 0), "the first impulse is taken");
    assert!(live.impulse(v.x0 + R2.0, y0, v.x0 + R2.1, y1, DV[1], 0.0, 0), "the second is taken");
    assert!(live.scorch(v.x0 + R3.0, y0, v.x0 + R3.1, y1, 3), "the stain is taken");
    assert!(live.impulse(v.x0 + R3.0, y0, v.x0 + R3.1, y1, DV[2], 0.0, 0), "the impulse under the stain is taken");
    live.tick(dt, Input::default()).unwrap();
    let parts = live.read_particles_of().unwrap();

    // Each part of the bed by its columns: the rects' shares, the bed outside them as the control.
    let parts_in = |a: i32, b: i32| -> Vec<f32> {
        let (xa, xb) = ((v.x0 + a) as f32 * s, (v.x0 + b) as f32 * s);
        parts.iter().filter(|(q, m)| *m == sand.0 && q[0] >= xa && q[0] < xb).map(|(q, _)| q[2]).collect()
    };
    let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len().max(1) as f32;
    let regions = [
        ("rect 1 alone", parts_in(R1.0, R2.0), DV[0]),
        ("both", parts_in(R2.0, R1.1), DV[0] + DV[1]),
        ("rect 2 alone", parts_in(R1.1, R2.1), DV[1]),
        ("under the stain", parts_in(R3.0, R3.1), DV[2]),
        ("outside", parts_in(R2.1 + 10, R3.0 - 10), 0.0),
    ];
    let control = mean(&regions[4].1);
    for (name, vx, want) in &regions {
        eprintln!("{name:>16}: {:4} grains, mean vx {:+.4} m/s, want {want:+.4}", vx.len(), mean(vx) - control);
    }
    for (name, vx, want) in &regions {
        assert!(vx.len() > 100, "{name}: a bed under it, {} grains", vx.len());
        assert!((mean(vx) - control - want).abs() < 0.02, "{name}: mean vx {:+.4} m/s against {want:+.4}", mean(vx) - control);
    }
    // The whole bed's momentum along x, in grain-speeds: what each rect gives the grains in it, summed.
    let given: f32 = regions[..4].iter().map(|(_, vx, _)| vx.iter().map(|u| u - control).sum::<f32>()).sum();
    let owed: f32 = regions[..4].iter().map(|(_, vx, want)| vx.len() as f32 * want).sum();
    eprintln!("momentum given {given:.2} grain m/s of {owed:.2} owed");
    assert!((given - owed).abs() < 0.02 * owed, "the grains take every rect's momentum: {given:.2} of {owed:.2} grain m/s");
}
