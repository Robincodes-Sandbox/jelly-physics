//! `cargo run --release -p jp-harness --features gpu --example aabench_stills [out-dir]`: stills of the edge smoothing
//! (pixel-game-4#157) for judging the look; the numbers are aabench's. One sandbox scene per quality tier (1.5, 0.75
//! and 0.5 cm pixels): a block of sand slumped into a heap, a block of gravel, a concrete basin of water with a splash
//! falling into it and a drawn concrete disc, settled 3 s, the splash dropped and 0.4 s more. The same frame is drawn
//! under each rule (off, epx, slopes, contours) at 1920 x 1080: `<tier>-<rule>.png`, and `<tier>-crops.png` with a
//! row per place (heap flank, gravel top, water surface, disc) and a column per rule, each crop 160 screen px shown
//! at x3. Default out-dir `target/aabench_stills`.
use jp_gpu::{Input, Live, Smoothing};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_render::Image;
use jp_sim::{Command, PixelRect};
use std::path::PathBuf;

const RULES: [(Smoothing, &str); 4] =
    [(Smoothing::Off, "off"), (Smoothing::Corners, "epx"), (Smoothing::Slopes, "slopes"), (Smoothing::Contours, "contours")];
const SCREEN: (u32, u32) = (1920, 1080);
const CROP: usize = 160;
const SETTLE_S: f32 = 3.0;
const SPLASH_S: f32 = 0.4;

/// The view's mapping onto a capture, as aabench's.
struct Map {
    scale: f32,
    ox: f32,
    oy: f32,
    vx0: f32,
    vy0: f32,
    vh: f32,
}

impl Map {
    fn screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        (self.ox + (wx - self.vx0) * self.scale, self.oy + (self.vh - (wy - self.vy0)) * self.scale)
    }
}

fn crop(rgba: &[u8], w: usize, h: usize, sx: f32, sy: f32) -> Image {
    let x0 = (sx as usize).saturating_sub(CROP / 2).min(w - CROP);
    let y0 = (sy as usize).saturating_sub(CROP / 2).min(h - CROP);
    let mut img = Image::new(CROP, CROP);
    for y in 0..CROP {
        let src = 4 * ((y0 + y) * w + x0);
        img.rgba[4 * y * CROP..4 * (y + 1) * CROP].copy_from_slice(&rgba[src..src + 4 * CROP]);
    }
    img
}

fn image(w: u32, h: u32, rgba: Vec<u8>) -> Image {
    let mut img = Image::new(w as usize, h as usize);
    img.rgba = rgba;
    img
}

/// The highest particle in x0..x1 (world px), y in world px.
fn top(parts: &[[f32; 4]], pm: f32, x0: f32, x1: f32) -> f32 {
    parts.iter().filter(|p| p[0] / pm >= x0 && p[0] / pm < x1).map(|p| p[1] / pm).fold(0.0, f32::max)
}

fn main() -> Result<(), String> {
    let out = std::env::args().nth(1).map_or_else(|| PathBuf::from("target/aabench_stills"), PathBuf::from);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    for (tier, pm) in [("low", 0.015f32), ("high", 0.0075), ("ultra", 0.005)] {
        let k = 0.015 / pm;
        let w0 = WALL as f32 * k;
        let at = |x: f32| (w0 + x * k).round() as i32;
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| PixelRect { x0: at(x0), y0: at(y0), x1: at(x1), y1: at(y1) };
        let (mut sim, sc) = new_sim(SceneId::Sandbox, pm)?;
        let id = |n: &str| sim.table.id(n).ok_or(format!("no {n}"));
        let (sand, gravel, concrete, water) = (id("sand")?, id("gravel")?, id("concrete")?, id("water")?);
        let mut c = commands_at(&sc, 0);
        c.push(Command::Fill { material: sand, rect: rect(20.0, 0.0, 100.0, 60.0) });
        c.push(Command::Fill { material: gravel, rect: rect(140.0, 0.0, 220.0, 40.0) });
        c.push(Command::Fill { material: concrete, rect: rect(242.0, 0.0, 250.0, 70.0) });
        c.push(Command::Fill { material: water, rect: rect(250.0, 0.0, 396.0, 46.0) });
        let (cx, cy, r) = (w0 + 150.0 * k, w0 + 170.0 * k, 30.0 * k);
        for y in (cy - r).floor() as i32..(cy + r).ceil() as i32 {
            let dy = y as f32 + 0.5 - cy;
            if dy.abs() >= r {
                continue;
            }
            let dx = (r * r - dy * dy).sqrt();
            let (x0, x1) = ((cx - dx - 0.5).ceil() as i32, (cx + dx - 0.5).floor() as i32 + 1);
            c.push(Command::Fill { material: concrete, rect: PixelRect { x0, y0: y, x1, y1: y + 1 } });
        }
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let look = jp_harness::look::gpu_look(&sim, sc.view);
        let mut live = Live::headless(SCREEN.0, SCREEN.1, &sim.world, &sim.table, &sim.settings, 0)?;
        live.show(&look);
        let hz = sim.settings.tick_hz as f32;
        for _ in 0..(SETTLE_S * hz) as u32 {
            live.tick(1.0 / hz, Input::default())?;
        }
        let s = rect(300.0, 110.0, 330.0, 130.0);
        live.place(s.x0, s.y0, s.x1, s.y1, water.0);
        for _ in 0..(SPLASH_S * hz) as u32 {
            live.tick(1.0 / hz, Input::default())?;
        }
        live.wait()?;
        let parts = live.read_particles()?;
        let (vw, vh) = (look.w as f32, look.h as f32);
        let scale = (SCREEN.0 as f32 / vw).min(SCREEN.1 as f32 / vh);
        let map = Map {
            scale,
            ox: 0.5 * (SCREEN.0 as f32 - vw * scale),
            oy: 0.5 * (SCREEN.1 as f32 - vh * scale),
            vx0: look.x0 as f32,
            vy0: look.y0 as f32,
            vh,
        };
        // The sand heap's right flank, where it stands at half its peak short of the gravel; the gravel's top middle;
        // the water's surface left of the splash; the disc's upper left.
        let peak = top(&parts, pm, w0, w0 + 110.0 * k);
        let flank = (0..110)
            .rev()
            .map(|i| w0 + i as f32 * k)
            .find(|&x| top(&parts, pm, x, x + k) > w0 + 0.5 * (peak - w0))
            .unwrap_or(w0 + 60.0 * k);
        let places = [
            (flank, w0 + 0.5 * (peak - w0)),
            (w0 + 180.0 * k, top(&parts, pm, w0 + 175.0 * k, w0 + 185.0 * k)),
            (w0 + 270.0 * k, top(&parts, pm, w0 + 268.0 * k, w0 + 272.0 * k)),
            (cx - 0.7 * r, cy + 0.7 * r),
        ];
        let mut sheet = Image::new(RULES.len() * (CROP + 4), places.len() * (CROP + 4));
        for (i, &(rule, name)) in RULES.iter().enumerate() {
            live.set_smoothing_rule(rule);
            let (w, h, rgba) = live.capture()?;
            for (j, &(wx, wy)) in places.iter().enumerate() {
                let (sx, sy) = map.screen(wx, wy);
                sheet.blit(&crop(&rgba, w as usize, h as usize, sx, sy), i * (CROP + 4), j * (CROP + 4));
            }
            jp_harness::media::png(&out.join(format!("{tier}-{name}.png")), &image(w, h, rgba), 1)?;
        }
        jp_harness::media::png(&out.join(format!("{tier}-crops.png")), &sheet, 3)?;
        println!("{tier}: heap peak {:.1} px, flank at x {:.1}", peak - w0, flank - w0);
    }
    Ok(())
}
