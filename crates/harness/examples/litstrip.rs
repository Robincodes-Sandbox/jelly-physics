//! `cargo run --release -p jp-harness --features gpu --example litstrip [seconds]`: the sun (ADR 0076) on the live
//! GPU path, headless, in the sandbox at 1.5 cm. Four setups, the ticket's (pixel-game-4#56): a concrete bowl of
//! water, soil poured over water, a bed of soil under brine, and a concrete block over sand casting its shadow. Each
//! runs `seconds` (3) and is captured unlit and lit at the same tick; unlit on the left, lit on the right. Prints, per
//! setup, the pixels the lit picture has as background that the unlit one does not (holes lighting made: 0) and the
//! mean brightness of matter both ways; and the same holes count lit under the temperature and pressure overlays. Writes `target/litstrip/strip.png` and each setup's pair.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_render::{BACKGROUND, Image};
use jp_sim::{Command, PixelRect};
use std::path::Path;

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 }
}

fn setup(name: &str) -> Vec<(&'static str, PixelRect)> {
    let mid = SANDBOX_W / 2;
    match name {
        "bowl" => vec![
            ("concrete", rect(mid - 110, 0, mid + 110, 14)),
            ("concrete", rect(mid - 110, 14, mid - 96, 120)),
            ("concrete", rect(mid + 96, 14, mid + 110, 120)),
            ("water", rect(mid - 96, 14, mid + 96, 110)),
        ],
        "soil-water" => vec![("water", rect(0, 0, SANDBOX_W, 70)), ("soil", rect(mid - 80, 110, mid + 80, 150))],
        "brine-soil" => vec![("soil", rect(0, 0, SANDBOX_W, 35)), ("brine", rect(0, 35, SANDBOX_W, 95))],
        _ => vec![("sand", rect(0, 0, SANDBOX_W, 30)), ("water", rect(0, 30, mid - 40, 60)), ("concrete", rect(mid + 20, 110, mid + 90, 150))],
    }
}

fn hcat(a: &Image, b: &Image, gap: usize) -> Image {
    let mut out = Image::new(a.w + gap + b.w, a.h.max(b.h));
    for (img, x0) in [(a, 0), (b, a.w + gap)] {
        for y in 0..img.h {
            let row = &img.rgba[y * img.w * 4..(y + 1) * img.w * 4];
            out.rgba[(y * out.w + x0) * 4..][..row.len()].copy_from_slice(row);
        }
    }
    out
}

fn main() -> Result<(), String> {
    let secs: f32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let out = Path::new("target/litstrip");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for name in ["bowl", "soil-water", "brine-soil", "shadow"] {
        let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
        let mut c = commands_at(&sc, 0);
        for (m, r) in setup(name) {
            c.push(Command::Fill { material: sim.table.id(m).ok_or(format!("no {m}"))?, rect: r });
        }
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let (w, h) = (1225u32, 672u32);
        let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 300_000)?;
        live.show(&jp_harness::look::gpu_look(&sim, sc.view));
        let hz = sim.settings.tick_hz;
        for _ in 0..(secs * hz as f32) as usize {
            live.tick(1.0 / hz as f32, Input::default())?;
        }
        let (cw, ch, plain) = live.capture()?;
        live.set_lighting(true);
        let (_, _, lit) = live.capture()?;
        // Lit with each overlay (ADR 0074): still no background where there was matter.
        let mut over = [0usize; 2];
        for (k, o) in [jp_gpu::Overlay::Temperature, jp_gpu::Overlay::Pressure].into_iter().enumerate() {
            live.set_overlay(o);
            let (_, _, t) = live.capture()?;
            over[k] = t.chunks(4).zip(plain.chunks(4)).filter(|(q, p)| q[..3] == BACKGROUND && p[..3] != BACKGROUND).count();
        }
        live.set_overlay(jp_gpu::Overlay::None);
        let (mut holes, mut n, mut sum) = (0usize, 0usize, [0f64; 2]);
        for (p, q) in plain.chunks(4).zip(lit.chunks(4)) {
            let bg = |x: &[u8]| x[..3] == BACKGROUND;
            if bg(q) && !bg(p) {
                holes += 1;
            }
            if !bg(p) {
                n += 1;
                sum[0] += p[..3].iter().map(|&v| f64::from(v)).sum::<f64>() / 3.0;
                sum[1] += q[..3].iter().map(|&v| f64::from(v)).sum::<f64>() / 3.0;
            }
        }
        println!("{name:11} holes from lighting {holes}, with overlays {over:?}  matter mean unlit {:.1} lit {:.1}", sum[0] / n as f64, sum[1] / n as f64);
        let pair = hcat(&Image { w: cw as usize, h: ch as usize, rgba: plain }, &Image { w: cw as usize, h: ch as usize, rgba: lit }, 8);
        media::png(&out.join(format!("{name}.png")), &pair, 1)?;
        rows.push(pair);
    }
    let refs: Vec<&Image> = rows.iter().collect();
    media::png(&out.join("strip.png"), &media::stack(&refs, 8), 1)
}
