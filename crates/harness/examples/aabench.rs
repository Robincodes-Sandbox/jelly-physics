//! `cargo run --release -p jp-harness --features gpu --example aabench`: the edge smoothing (ADR 0079) measured. For
//! each quality tier (1.5, 0.75 and 0.5 cm pixels) at 1920 x 1080 and 2560 x 1440: the draw's time without and with
//! it (`Live::time_draw`), and how far the drawn edge of a concrete disc is from the true circle: per screen pixel
//! within 3 px of the circle, |drawn coverage - true coverage|, the coverage read from the pixel's colour between
//! the background and the disc's mean colour, the truth from 4 x 4 samples. Writes the low tier's crops, plain and
//! smoothed, to `target/aabench/disc.png`.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_render::{BACKGROUND, Image};
use jp_sim::{Command, PixelRect};
use std::path::Path;

fn main() -> Result<(), String> {
    let out = Path::new("target/aabench");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut crops = Vec::new();
    for (tier, pm) in [("low", 0.015f32), ("high", 0.0075), ("ultra", 0.005)] {
        for (cw, ch) in [(1920u32, 1080u32), (2560, 1440)] {
            let (mut sim, sc) = new_sim(SceneId::Sandbox, pm)?;
            let k = 0.015 / pm;
            let r = 40.0 * k;
            let (cx, cy) = ((WALL as f32 + SANDBOX_W as f32 * k * 0.5).round(), WALL as f32 + 80.0 * k);
            let concrete = sim.table.id("concrete").ok_or("no concrete")?;
            let mut c = commands_at(&sc, 0);
            for y in (cy - r) as i32..=(cy + r) as i32 {
                let dy = y as f32 + 0.5 - cy;
                if dy.abs() >= r {
                    continue;
                }
                let dx = (r * r - dy * dy).sqrt();
                let (x0, x1) = ((cx - dx).round() as i32, (cx + dx).round() as i32);
                c.push(Command::Fill { material: concrete, rect: PixelRect { x0, y0: y, x1, y1: y + 1 } });
            }
            sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
            let look = jp_harness::look::gpu_look(&sim, sc.view);
            let mut live = Live::headless(cw, ch, &sim.world, &sim.table, &sim.settings, 100_000)?;
            live.show(&look);
            live.tick(1.0 / 120.0, Input::default())?;
            let (vw, vh) = (look.w as f32, look.h as f32);
            let scale = (cw as f32 / vw).min(ch as f32 / vh);
            let (ox, oy) = (0.5 * (cw as f32 - vw * scale), 0.5 * (ch as f32 - vh * scale));
            // World pixel (wx, wy), y up from the view's bottom, to the screen and back.
            let (vx0, vy0) = (look.x0 as f32, look.y0 as f32);
            let inside = |sx: f32, sy: f32| {
                let wx = (sx - ox) / scale + vx0;
                let wy = vh - (sy - oy) / scale + vy0;
                (wx - cx).powi(2) + (wy - cy).powi(2) < r * r
            };
            let mut row = Vec::new();
            for aa in [false, true] {
                live.set_smoothing(aa);
                let ms = live.time_draw(200)?;
                let (w, h, rgba) = live.capture()?;
                let lum = |i: usize| 0.3 * f32::from(rgba[i]) + 0.59 * f32::from(rgba[i + 1]) + 0.11 * f32::from(rgba[i + 2]);
                let bgl = 0.3 * f32::from(BACKGROUND[0]) + 0.59 * f32::from(BACKGROUND[1]) + 0.11 * f32::from(BACKGROUND[2]);
                let (pcx, pcy) = (ox + (cx - vx0) * scale, oy + (vh - (cy - vy0)) * scale);
                let rs = r * scale;
                // The disc's mean colour, from its middle.
                let mut m = (0.0, 0);
                for y in (pcy - 0.5 * rs) as usize..(pcy + 0.5 * rs) as usize {
                    for x in (pcx - 0.5 * rs) as usize..(pcx + 0.5 * rs) as usize {
                        m = (m.0 + lum(4 * (y * w as usize + x)), m.1 + 1);
                    }
                }
                let ml = m.0 / m.1 as f32;
                let (mut err, mut n) = (0.0f64, 0usize);
                for y in (pcy - rs - 4.0) as usize..(pcy + rs + 4.0) as usize {
                    for x in (pcx - rs - 4.0) as usize..(pcx + rs + 4.0) as usize {
                        let d = ((x as f32 + 0.5 - pcx).powi(2) + (y as f32 + 0.5 - pcy).powi(2)).sqrt();
                        if (d - rs).abs() > 3.0 {
                            continue;
                        }
                        let truth = (0..16).filter(|s| inside(x as f32 + (s % 4) as f32 * 0.25 + 0.125, y as f32 + (s / 4) as f32 * 0.25 + 0.125)).count()
                            as f32
                            / 16.0;
                        let got = ((lum(4 * (y * w as usize + x)) - bgl) / (ml - bgl)).clamp(0.0, 1.0);
                        err += f64::from((got - truth).abs());
                        n += 1;
                    }
                }
                println!(
                    "{tier:5} {cw}x{ch} scale {scale:.2} smoothing {:3}  draw {ms:.4} ms  edge error {:.4} over {n} px",
                    if aa { "on" } else { "off" },
                    err / n as f64
                );
                if tier == "low" && cw == 1920 {
                    let (x0, y0, s) = ((pcx - rs * 0.9) as usize, (pcy - rs * 1.1) as usize, (rs * 0.9) as usize);
                    let mut crop = Image::new(s, s);
                    for y in 0..s {
                        let src = 4 * ((y0 + y) * w as usize + x0);
                        crop.rgba[4 * y * s..4 * (y + 1) * s].copy_from_slice(&rgba[src..src + 4 * s]);
                    }
                    let _ = h;
                    row.push(crop);
                }
            }
            if !row.is_empty() {
                crops = row;
            }
        }
    }
    let refs: Vec<&Image> = crops.iter().collect();
    media::png(&out.join("disc.png"), &media::stack(&refs, 6), 2)
}
