//! `cargo run --release -p jp-harness --features gpu --example flatsdrop`: ADR 0050's back flats are worlds at
//! `flats::WORLD` times the scale, with gravity divided by it. A block of water is dropped in the air of each of
//! three island flats on the live GPU path; its mean fall speed each 0.05 s against g t (front) and g t / WORLD
//! (behind), which is what makes a back flat, drawn that much larger, fall as it should.
use jp_gpu::{Input, Live};
use jp_harness::flats::{self, STRIDE, WORLD};
use jp_harness::run::new_sim;
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, PixelRect};

const K: u32 = 3;
/// The block's bottom, in each flat's own play pixels, well above the sea.
const DROP_Y: i32 = 150;

fn main() -> Result<(), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let water = sim.table.id("water").ok_or("no water")?;
    let (mut c, view) = flats::island(K, 1, &sim.table, &sc);
    for f in 0..K as i32 {
        let up = f * STRIDE;
        c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL + 40, y0: DROP_Y + up, x1: WALL + 52, y1: DROP_Y + 12 + up } });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 0)?;
    let mut look = jp_harness::look::gpu_look(&sim, view);
    flats::look(&mut look, K, 1, sc.view);
    live.show(&look);
    let (s, g) = (sim.settings.pixel_size_m, sim.settings.gravity_m_s2);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let every = (0.05 / dt).round() as u32;
    let mut worst = 0.0f32;
    println!("  t s   flat  v m/s   expected   off");
    for n in 1..=8 {
        for _ in 0..every {
            live.tick(dt, Input::default())?;
        }
        let t = (n * every) as f32 * dt;
        let parts = live.read_particles()?;
        for f in 0..K as i32 {
            let lo = ((f * STRIDE + DROP_Y - 60) as f32) * s;
            let hi = ((f * STRIDE + DROP_Y + 20) as f32) * s;
            let x1 = ((WALL + 70) as f32) * s;
            let v: Vec<f32> = parts.iter().filter(|p| p[1] >= lo && p[1] < hi && p[0] < x1).map(|p| p[3]).collect();
            if v.is_empty() {
                continue;
            }
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            let expect = -g * t / if f == 0 { 1.0 } else { WORLD as f32 };
            let off = (mean - expect).abs() / expect.abs();
            worst = worst.max(off);
            println!("{t:5.2} {f:5} {mean:7.3} {expect:9.3} {:5.1} %  ({} particles)", 100.0 * off, v.len());
        }
    }
    println!("worst {:.1} %", 100.0 * worst);
    if worst > 0.05 {
        return Err("a flat falls off its gravity by more than 5 %".into());
    }
    Ok(())
}
