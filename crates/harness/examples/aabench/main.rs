//! `cargo run --release -p jp-harness --features gpu --example aabench [rule ...]`: the edge smoothing (ADR 0079,
//! pixel-game-4#157) measured. For each quality tier (1.5, 0.75 and 0.5 cm pixels) at 1920 x 1080, on the live GPU
//! path: per smoothing rule the draw's time (`Live::time_draw`, 200 draws a submission, best of five, also at 2560 x
//! 1440) and, per shape, how far the drawn edge is from the true one: over screen pixels within 3 px of the true edge,
//! the mean |drawn coverage - true coverage|, the coverage read from the pixel's luminance between the background and
//! the shape's colour just inside, the truth from 4 x 4 samples. Shapes (`shapes.rs`): a drawn concrete disc,
//! concrete slopes at 5 to 45 degrees (45 at four sub-pixel offsets), the flat top of a settled pool of water and a disc of water particles. Rules
//! are `off`, `epx`, `slopes`, `contours`; none named runs all. The table to `target/aabench/errors.csv`, crops of each shape per rule to
//! `target/aabench/crops-<tier>.png`.
mod shapes;

use jp_gpu::{Input, Live, Smoothing};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_render::{BACKGROUND, Image};
use jp_sim::{Command, PixelRect};
use jp_world::Spawn;
use shapes::Shape;
use std::fmt::Write as _;
use std::path::Path;

const RULES: [(Smoothing, &str); 4] =
    [(Smoothing::Off, "off"), (Smoothing::Corners, "epx"), (Smoothing::Slopes, "slopes"), (Smoothing::Contours, "contours")];
const SCREEN: (u32, u32) = (1920, 1080);
const BIG: (u32, u32) = (2560, 1440);
/// Seconds the pool settles before it is measured.
const SETTLE_S: f32 = 1.5;
/// Screen pixels from the true edge that are measured.
const BAND_PX: f32 = 3.0;
const CROP: usize = 160;

/// A capture and how the view maps onto it.
struct Frame {
    w: usize,
    rgba: Vec<u8>,
    scale: f32,
    ox: f32,
    oy: f32,
    vx0: f32,
    vy0: f32,
    vh: f32,
}

impl Frame {
    fn new(live: &Live, look: &jp_gpu::Look) -> Result<Frame, String> {
        let (w, h, rgba) = live.capture()?;
        let (vw, vh) = (look.w as f32, look.h as f32);
        let scale = (w as f32 / vw).min(h as f32 / vh);
        let (ox, oy) = (0.5 * (w as f32 - vw * scale), 0.5 * (h as f32 - vh * scale));
        Ok(Frame { w: w as usize, rgba, scale, ox, oy, vx0: look.x0 as f32, vy0: look.y0 as f32, vh })
    }
    fn world(&self, sx: f32, sy: f32) -> (f32, f32) {
        ((sx - self.ox) / self.scale + self.vx0, self.vh - (sy - self.oy) / self.scale + self.vy0)
    }
    fn screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        (self.ox + (wx - self.vx0) * self.scale, self.oy + (self.vh - (wy - self.vy0)) * self.scale)
    }
    fn lum(&self, x: usize, y: usize) -> f32 {
        let i = 4 * (y * self.w + x);
        let p = &self.rgba[i..i + 3];
        0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2])
    }
    /// The screen pixels over a world box.
    fn pixels(&self, b: (f32, f32, f32, f32)) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (ax, ay) = self.screen(b.0, b.3);
        let (bx, by) = self.screen(b.2, b.1);
        let (x0, x1) = (ax.max(0.0) as usize, (bx.ceil() as usize).min(self.w));
        let (y0, y1) = (ay.max(0.0) as usize, by.ceil() as usize);
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
    }

    /// Mean |drawn - true coverage| over the screen pixels within BAND_PX of the shape's measured edge, and their count.
    fn error(&self, s: &Shape) -> (f64, usize) {
        let bgl = 0.3 * f32::from(BACKGROUND[0]) + 0.59 * f32::from(BACKGROUND[1]) + 0.11 * f32::from(BACKGROUND[2]);
        let near = |x: usize, y: usize, lo: f32, hi: f32| {
            let (wx, wy) = self.world(x as f32 + 0.5, y as f32 + 0.5);
            let d = s.dist(wx, wy);
            s.measured(wx, wy) && d >= lo && d <= hi
        };
        // The shape's colour just inside its edge: between 2 and 3.5 world pixels in.
        let (mut m, mut mn) = (0.0f64, 0usize);
        for (x, y) in self.pixels(s.bounds()).filter(|&(x, y)| near(x, y, -3.5, -2.0)) {
            m += f64::from(self.lum(x, y));
            mn += 1;
        }
        let ml = (m / mn.max(1) as f64) as f32;
        let b = BAND_PX / self.scale;
        let (mut err, mut n) = (0.0f64, 0usize);
        for (x, y) in self.pixels(s.bounds()).filter(|&(x, y)| near(x, y, -b, b)) {
            let hit = (0..16)
                .filter(|k| {
                    let (wx, wy) = self.world(x as f32 + (k % 4) as f32 * 0.25 + 0.125, y as f32 + (k / 4) as f32 * 0.25 + 0.125);
                    s.inside(wx, wy)
                })
                .count();
            let got = ((self.lum(x, y) - bgl) / (ml - bgl)).clamp(0.0, 1.0);
            err += f64::from((got - hit as f32 / 16.0).abs());
            n += 1;
        }
        (err / n.max(1) as f64, n)
    }

    /// CROP square screen pixels about a world point.
    fn crop(&self, wx: f32, wy: f32) -> Image {
        let (sx, sy) = self.screen(wx, wy);
        let (x0, y0) = ((sx as usize).saturating_sub(CROP / 2), (sy as usize).saturating_sub(CROP / 2));
        let mut img = Image::new(CROP, CROP);
        for y in 0..CROP {
            let src = 4 * ((y0 + y) * self.w + x0);
            img.rgba[4 * y * CROP..4 * (y + 1) * CROP].copy_from_slice(&self.rgba[src..src + 4 * CROP]);
        }
        img
    }
}

/// Where each shape's crop is centred, world pixels.
fn focus(s: &Shape) -> (f32, f32) {
    match *s {
        Shape::Disc { cx, cy, r } | Shape::Blob { cx, cy, r } => (cx - 0.7 * r, cy + 0.7 * r),
        Shape::Slope { x0, x1, y0, deg, .. } => (0.5 * (x0 + x1), y0 + deg.to_radians().tan() * 0.5 * (x1 - x0)),
        Shape::Pool { x0, x1, level } => (0.5 * (x0 + x1), level),
    }
}

/// The look with water one colour at every depth, its surface row's, so coverage read from luminance measures the
/// edge and not the depth ramp.
fn flat_water(mut look: jp_gpu::Look, water: u16) -> jp_gpu::Look {
    if let Some(r) = look.ramps.get_mut(usize::from(water)) {
        let top = r.first().copied().unwrap_or([0; 3]);
        r.iter_mut().for_each(|c| *c = top);
    }
    look
}

struct Row {
    tier: &'static str,
    rule: &'static str,
    ms: f64,
    ms_big: f64,
    err: Vec<(String, f64, usize)>,
}

fn main() -> Result<(), String> {
    let pick: Vec<String> = std::env::args().skip(1).collect();
    let rules: Vec<(Smoothing, &str)> = RULES.into_iter().filter(|r| pick.is_empty() || pick.iter().any(|p| p == r.1)).collect();
    let out = Path::new("target/aabench");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut rows: Vec<Row> = Vec::new();
    for (tier, pm) in [("low", 0.015f32), ("high", 0.0075), ("ultra", 0.005)] {
        let k = 0.015 / pm;
        let (wall, tank) = (WALL as f32 * k, SANDBOX_W as f32 * k);
        // World A: concrete slopes and a disc, over a pool of water left to settle.
        let (mut sim, sc) = new_sim(SceneId::Sandbox, pm)?;
        let concrete = sim.table.id("concrete").ok_or("no concrete")?;
        let water = sim.table.id("water").ok_or("no water")?;
        let mut shapes: Vec<Shape> = [5.0f32, 10.0, 15.0, 20.0, 30.0, 45.0]
            .iter()
            .enumerate()
            .map(|(i, &deg)| {
                let x0 = (wall + (10.0 + 64.0 * i as f32) * k).round();
                Shape::Slope { x0, x1: x0 + (56.0 * k).round(), yb: wall + 50.0 * k, y0: wall + 56.3 * k, deg }
            })
            .collect();
        // At 45 degrees the edge sits at one sub-pixel offset all along, so three more at other offsets, one row up.
        for j in 0..3 {
            let x0 = (wall + (160.0 + 64.0 * j as f32) * k).round();
            let y0 = wall + 136.3 * k + 0.25 * (j + 1) as f32;
            shapes.push(Shape::Slope { x0, x1: x0 + (56.0 * k).round(), yb: wall + 130.0 * k, y0, deg: 45.0 });
        }
        shapes.push(Shape::Disc { cx: (wall + 100.0 * k).round(), cy: wall + 165.0 * k, r: 40.0 * k });
        let mut c = commands_at(&sc, 0);
        for s in &shapes {
            for (x0, x1, y) in s.runs() {
                c.push(Command::Fill { material: concrete, rect: PixelRect { x0, y0: y, x1, y1: y + 1 } });
            }
        }
        let fill = (24.0 * k) as i32;
        let (px0, px1) = (wall as i32, (wall + tank) as i32);
        c.push(Command::Fill { material: water, rect: PixelRect { x0: px0, y0: wall as i32, x1: px1, y1: wall as i32 + fill } });
        sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let look = flat_water(jp_harness::look::gpu_look(&sim, sc.view), water.0);
        let mut live = Live::headless(SCREEN.0, SCREEN.1, &sim.world, &sim.table, &sim.settings, 0)?;
        live.show(&look);
        let hz = sim.settings.tick_hz;
        for _ in 0..(SETTLE_S * hz as f32) as u32 {
            live.tick(1.0 / hz as f32, Input::default())?;
        }
        live.wait()?;
        // The pool's true level: its particles' area at the density they settled to, over the tank's width.
        let parts = live.read_particles()?;
        let (w, h0) = (px1 - px0, wall);
        let xs = |p: &[f32; 4]| p[0] / pm;
        let ys = |p: &[f32; 4]| p[1] / pm;
        let pool: Vec<&[f32; 4]> = parts.iter().filter(|p| ys(p) < h0 + 2.0 * fill as f32).collect();
        let (bx0, bx1) = (px0 as f32 + 0.2 * w as f32, px1 as f32 - 0.2 * w as f32);
        let (by0, by1) = (h0 + 3.0 * k, h0 + 0.5 * fill as f32);
        let bulk = pool.iter().filter(|p| xs(p) >= bx0 && xs(p) < bx1 && ys(p) >= by0 && ys(p) < by1).count();
        let rho = bulk as f32 / ((bx1 - bx0) * (by1 - by0));
        let level = h0 + pool.len() as f32 / (w as f32 * rho);
        println!("{tier}: pool of {} particles, bulk {rho:.3} a pixel, level {level:.2} px", pool.len());
        shapes.push(Shape::Pool { x0: px0 as f32, x1: px1 as f32, level });
        // World B: a disc of water particles, drawn before it moves.
        let (mut sim_b, sc_b) = new_sim(SceneId::Sandbox, pm)?;
        let (pts, blob) = shapes::blob(wall + 300.0 * k + 0.37, wall + 140.0 * k + 0.61, 30.0 * k);
        let m = sim_b.table.get(water).ok_or("no water")?;
        let (mass, h) = (m.pixel_mass_kg(pm), m.spawn_enthalpy_j_kg());
        for (i, &(x, y)) in pts.iter().enumerate() {
            sim_b.world.particles.push(Spawn {
                x_m: x * pm,
                y_m: y * pm,
                vx_m_s: 0.0,
                vy_m_s: 0.0,
                mass_kg: mass,
                material: water,
                seed: (i * 37) as u8,
                enthalpy_j_kg: h,
                moisture: 0.0,
            });
        }
        let look_b = flat_water(jp_harness::look::gpu_look(&sim_b, sc_b.view), water.0);
        let mut live_b = Live::headless(SCREEN.0, SCREEN.1, &sim_b.world, &sim_b.table, &sim_b.settings, 0)?;
        live_b.show(&look_b);
        let mut crops: Vec<Vec<Image>> = Vec::new();
        for &(rule, name) in &rules {
            live.resize(BIG.0, BIG.1);
            live.set_smoothing_rule(rule);
            let ms_big = live.time_draw(200)?;
            live.resize(SCREEN.0, SCREEN.1);
            let ms = live.time_draw(200)?;
            let fa = Frame::new(&live, &look)?;
            live_b.set_smoothing_rule(rule);
            let fb = Frame::new(&live_b, &look_b)?;
            let mut err = Vec::new();
            let mut col = Vec::new();
            for s in shapes.iter().chain([&blob]) {
                let f = if matches!(s, Shape::Blob { .. }) { &fb } else { &fa };
                let (e, n) = f.error(s);
                // Shapes of one name are one measurement, weighted by their pixels; the first one's crop shown.
                match err.iter_mut().find(|r: &&mut (String, f64, usize)| r.0 == s.name()) {
                    Some(r) => {
                        r.1 = (r.1 * r.2 as f64 + e * n as f64) / (r.2 + n).max(1) as f64;
                        r.2 += n;
                    }
                    None => {
                        err.push((s.name(), e, n));
                        let (cx, cy) = focus(s);
                        col.push(f.crop(cx, cy));
                    }
                }
            }
            crops.push(col);
            rows.push(Row { tier, rule: name, ms, ms_big, err });
        }
        // Rows of shapes, a column per rule.
        let (nr, ns) = (crops.len(), crops.first().map_or(0, Vec::len));
        let mut sheet = Image::new(nr * (CROP + 4), ns * (CROP + 4));
        for (i, col) in crops.iter().enumerate() {
            for (j, im) in col.iter().enumerate() {
                sheet.blit(im, i * (CROP + 4), j * (CROP + 4));
            }
        }
        jp_harness::media::png(&out.join(format!("crops-{tier}.png")), &sheet, 1)?;
    }
    let names: Vec<String> = rows.first().map(|r| r.err.iter().map(|e| e.0.clone()).collect()).unwrap_or_default();
    let mut csv = format!("tier,rule,draw_ms,draw_ms_2560,{}\n", names.join(","));
    println!("{:5} {:6} {:>7} {:>7} {}", "tier", "rule", "ms", "ms2560", names.iter().map(|n| format!("{n:>6}")).collect::<String>());
    for r in &rows {
        let es: Vec<String> = r.err.iter().map(|e| format!("{:.3}", e.1)).collect();
        println!("{:5} {:6} {:7.3} {:7.3} {}", r.tier, r.rule, r.ms, r.ms_big, es.iter().map(|e| format!("{e:>6}")).collect::<String>());
        let _ = writeln!(csv, "{},{},{:.4},{:.4},{}", r.tier, r.rule, r.ms, r.ms_big, es.join(","));
    }
    let counts: Vec<String> = rows.first().map(|r| r.err.iter().map(|e| format!("{} {}", e.0, e.2)).collect()).unwrap_or_default();
    println!("pixels measured at low: {}", counts.join(", "));
    std::fs::write(out.join("errors.csv"), csv).map_err(|e| e.to_string())
}
