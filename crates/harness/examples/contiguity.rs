//! `cargo run --release -p jp-harness --features gpu --example contiguity [scene ...]`: how much background shows
//! through matter in the live GPU picture (pixel-game-4#46). Each scene pours into the sandbox at the viewer's canvas
//! through the 64 px nozzle; at set seconds the picture is read back, sampled at each world pixel's centre, and split
//! into grain (yellow to red, r over b), liquid (b over r) and background. A material's region is its mask closed
//! by a square of radius r (holes up to 2r pixels across filled); the share of that region left background is what
//! shows through. Stills to `target/contiguity/<scene>-<s>.png`. Deterministic per device: run before and after.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, PLAY_PIXEL_M, SANDBOX_W, WALL};
use jp_render::Image;
use jp_sim::{Command, PixelRect};
use std::path::Path;

/// A scene: water `fill_px` deep, then each (material, seconds, x share) poured in turn, then rest; read at `reads`.
struct Scene {
    name: &'static str,
    fill_px: i32,
    pours: &'static [(&'static str, u32, f32)],
    rest_s: u32,
    reads: &'static [f32],
}

const SCENES: &[Scene] = &[
    Scene { name: "sand", fill_px: 0, pours: &[("sand", 3, 0.5)], rest_s: 3, reads: &[1.5, 6.0] },
    Scene { name: "water", fill_px: 0, pours: &[("water", 3, 0.5)], rest_s: 3, reads: &[1.5, 3.0, 6.0] },
    Scene { name: "sandwater", fill_px: 60, pours: &[("sand", 3, 0.5)], rest_s: 2, reads: &[1.5, 5.0] },
    Scene { name: "bed", fill_px: 0, pours: &[("sand", 2, 0.3), ("sand", 2, 0.7), ("water", 3, 0.5)], rest_s: 2, reads: &[5.5, 9.0] },
];

#[derive(Clone, Copy, PartialEq)]
enum Px {
    Bg,
    Grain,
    Liquid,
    Other,
}

fn class(c: [u8; 3], bg: [u8; 3]) -> Px {
    let near = |a: u8, b: u8| a.abs_diff(b) <= 3;
    if near(c[0], bg[0]) && near(c[1], bg[1]) && near(c[2], bg[2]) {
        return Px::Bg;
    }
    let (r, b) = (i32::from(c[0]), i32::from(c[2]));
    if r > b + 30 {
        Px::Grain
    } else if b > r + 30 {
        Px::Liquid
    } else {
        Px::Other
    }
}

/// `m` dilated then eroded by a square of radius `r`.
fn close(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let pass = |src: &[bool], want: bool| -> Vec<bool> {
        let mut out = vec![!want; w * h];
        for y in 0..h {
            for x in 0..w {
                let (y0, y1, x0, x1) = (y.saturating_sub(r), (y + r).min(h - 1), x.saturating_sub(r), (x + r).min(w - 1));
                let hit = (y0..=y1).any(|b| (x0..=x1).any(|a| src[b * w + a] == want));
                out[y * w + x] = if hit { want } else { !want };
            }
        }
        out
    };
    pass(&pass(m, true), false)
}

/// Per class and radius: (region pixels, background pixels in it).
fn holes(px: &[Px], w: usize, h: usize, k: Px, r: usize) -> (usize, usize) {
    let m: Vec<bool> = px.iter().map(|p| *p == k).collect();
    let f = close(&m, w, h, r);
    let region = f.iter().zip(px).filter(|(f, p)| **f && (**p == k || **p == Px::Bg)).count();
    let bg = f.iter().zip(px).filter(|(f, p)| **f && **p == Px::Bg).count();
    (region, bg)
}

fn main() -> Result<(), String> {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/contiguity");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (cw, ch) = (1225u32, 672u32);
    println!("scene      s     class   pixels  bg r1 %  bg r2 %  bg r3 %  region r3");
    for sc in SCENES.iter().filter(|s| names.is_empty() || names.iter().any(|n| n == s.name)) {
        let (mut sim, scene) = new_sim(SceneId::Sandbox, PLAY_PIXEL_M)?;
        let water = sim.table.id("water").ok_or("no water")?;
        let mut c = commands_at(&scene, 0);
        if sc.fill_px > 0 {
            c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + sc.fill_px } });
        }
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let look = jp_harness::look::gpu_look(&sim, scene.view);
        let bg = look.background;
        let (vw, vh) = (look.w, look.h);
        let mut live = Live::headless(cw, ch, &sim.world, &sim.table, &sim.settings, 400_000)?;
        live.show(&look);
        let hz = sim.settings.tick_hz;
        let dt = 1.0 / hz as f32;
        let mut plan: Vec<(Option<u16>, f32)> = Vec::new();
        for (name, secs, x) in sc.pours {
            let id = sim.table.id(name).ok_or(format!("no {name}"))?;
            plan.extend((0..*secs * hz).map(|_| (Some(id.0), *x)));
        }
        plan.extend((0..sc.rest_s * hz).map(|_| (None, 0.5)));
        let scale = (cw as f32 / vw as f32).min(ch as f32 / vh as f32);
        let (ox, oy) = (0.5 * (cw as f32 - vw as f32 * scale), 0.5 * (ch as f32 - vh as f32 * scale));
        for (t, (mat, x)) in plan.iter().enumerate() {
            let input = Input {
                x: cw as f32 * x,
                y: ch as f32 * 0.15,
                pour: mat.is_some(),
                width_px: 64,
                material: mat.unwrap_or(0),
                ..Input::default()
            };
            live.tick(dt, input)?;
            let s = (t + 1) as f32 / hz as f32;
            if !sc.reads.iter().any(|r| (r - s).abs() < 0.5 / hz as f32) {
                continue;
            }
            let (w, _, rgba) = live.capture()?;
            let mut img = Image::new(vw, vh);
            let mut px = vec![Px::Other; vw * vh];
            for j in 0..vh {
                for i in 0..vw {
                    let sx = (ox + (i as f32 + 0.5) * scale) as usize;
                    let sy = (oy + (j as f32 + 0.5) * scale) as usize;
                    let k = (sy * w as usize + sx) * 4;
                    let c = [rgba[k], rgba[k + 1], rgba[k + 2]];
                    img.rgba[(j * vw + i) * 4..][..3].copy_from_slice(&c);
                    px[j * vw + i] = class(c, bg);
                }
            }
            jp_harness::media::png(&out.join(format!("{}-{s:.1}.png", sc.name)), &img, 3)?;
            for (k, label) in [(Px::Grain, "grain"), (Px::Liquid, "liquid")] {
                let n = px.iter().filter(|p| **p == k).count();
                if n < 200 {
                    continue;
                }
                let share = |r| {
                    let (region, b) = holes(&px, vw, vh, k, r);
                    100.0 * b as f64 / region.max(1) as f64
                };
                let region = holes(&px, vw, vh, k, 3).0;
                println!("{:<9} {s:4.1}  {label:<7} {n:7}  {:7.2}  {:7.2}  {:7.2}  {region:9}", sc.name, share(1), share(2), share(3));
            }
        }
    }
    Ok(())
}
