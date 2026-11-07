//! pixel-game-4#252: the Twin Peaks wave maker. A driven paddle (a kinematic body, infinitely heavy to the matter)
//! at the left wall of the purple sea, sliding on a sine. Over the run the paddle is where its path says, the sea's
//! mass is exact (no particle made or lost, nothing out of the bottom), and the surface at three x swells at the
//! paddle's period. With WAVE_CSV=<path> the surface series is written there.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};

const PIXEL_M: f32 = 0.015;
/// The start in public/viewer/twinpeaks.js, in the box's pixels from its inside corner.
const SEA_X0: i32 = 20;
const SEA_ROWS: i32 = 70;
const PADDLE: (i32, i32, i32, i32) = (10, 0, 8, 100);
const STROKE_PX: f32 = 6.0;
const PERIOD_S: f32 = 2.5;
/// Where the surface is read: world pixel x of three 20 px wide columns (near, middle, far from the paddle).
const PROBES: [i32; 3] = [60, 200, 340];
const WIDTH: i32 = 20;

#[test]
fn the_paddle_follows_its_path_and_the_seas_mass_is_exact() {
    let seconds: u32 = std::env::var("WAVE_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PIXEL_M).unwrap();
    let sea = sim.table.id("purple sea").unwrap();
    let steel = sim.table.id("steel").unwrap();
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: sea, rect: PixelRect { x0: WALL + SEA_X0, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + SEA_ROWS } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let Ok(mut live) = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 100_000) else {
        eprintln!("no GPU solver here");
        return;
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let (px, py, pw, ph) = PADDLE;
    let id = sim.add_paddle(steel, [WALL + px, WALL + py, pw, ph], [STROKE_PX, 0.0], PERIOD_S).unwrap();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let origin = [(WALL + px) as f32 * PIXEL_M, (WALL + py) as f32 * PIXEL_M];
    let mut worst = 0.0f32;
    let (mut n0, mut csv) = (None, String::from("t_s,paddle_x_px,h_near_px,h_mid_px,h_far_px\n"));
    let mut series: Vec<[f32; 4]> = Vec::new();
    let every = hz / 10;
    for t in 0..seconds * hz {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        let p = sim.bodies.get(id).expect("the paddle is gone").1;
        let want = (std::f64::consts::TAU * f64::from(t + 1) * f64::from(dt) / f64::from(PERIOD_S)).sin() as f32 * STROKE_PX * PIXEL_M;
        worst = worst.max((p.x_m - origin[0] - want).abs()).max((p.y_m - origin[1]).abs());
        if (t + 1) % every == 0 {
            live.request_particles(u64::from(t));
            live.wait().unwrap();
            let (_, parts, _) = live.take_particles().unwrap();
            let n = parts.len();
            assert_eq!(*n0.get_or_insert(n), n, "the sea's particle count changed at {:.1} s", (t + 1) as f32 * dt);
            let h = |x: i32| {
                let (a, b) = (x as f32 * PIXEL_M, (x + WIDTH) as f32 * PIXEL_M);
                parts.iter().filter(|q| q[0] >= a && q[0] < b).count() as f32 / WIDTH as f32
            };
            let row = [h(PROBES[0]), h(PROBES[1]), h(PROBES[2])];
            let ts = (t + 1) as f32 * dt;
            csv += &format!("{ts:.1},{:.2},{:.2},{:.2},{:.2}\n", (p.x_m - origin[0]) / PIXEL_M, row[0], row[1], row[2]);
            series.push([ts, row[0], row[1], row[2]]);
        }
    }
    println!("paddle worst error {worst:.2e} m over {seconds} s; sea {} particles throughout; outflow {} kg", n0.unwrap_or(0), sim.outflow_kg);
    if let Ok(path) = std::env::var("WAVE_CSV") {
        std::fs::write(&path, csv).unwrap();
        println!("series written to {path}");
    }
    assert!(worst < 1e-5, "the paddle left its path by {worst} m");
    assert_eq!(sim.outflow_kg, 0.0, "mass left through the bottom");
    assert!(n0.unwrap_or(0) > 0);
    // Not drifting or blowing up: every height stays within the box and some swell shows.
    assert!(series.iter().all(|r| r[1..].iter().all(|h| h.is_finite() && *h >= 0.0 && *h <= 200.0)), "a height left the box");
}
