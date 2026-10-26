//! The scenarios' acts as the viewer hands them to the live path: the nozzle and the hose and the push brush as the
//! pointer's input each tick, moving along their path; erases, places and drawn strokes as edits on the tick they fall
//! on. A stroke is the viewer's draw brush: a circle `size` play pixels across stamped along the path, every pixel it
//! covers placed once at the release (`viewer.js` and `tools.js`: `along`, `brushRows`, `Stroke`, then `paint`).

use crate::plan::Act;
use jp_gpu::{Input, Live, Look};
use jp_harness::flats;
use jp_harness::scenes::WALL;
use jp_materials::{Family, MaterialId};
use jp_sim::{Command, PixelRect, Sim};

pub struct Ctx<'a> {
    pub canvas: (u32, u32),
    pub d: i32,
    pub hz: u32,
    pub look: &'a Look,
}

/// Where a moving pointer is at `t`: from `a` to `b` and back, `passes` legs evenly over [from, to).
fn along(a: [f32; 2], b: [f32; 2], passes: u32, from: f32, to: f32, t: f32) -> [f32; 2] {
    let n = passes.max(1);
    let u = ((t - from) / (to - from).max(1e-6)).clamp(0.0, 1.0) * n as f32;
    let leg = (u.floor() as u32).min(n - 1);
    let f = u - leg as f32;
    let s = if leg.is_multiple_of(2) { f } else { 1.0 - f };
    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]
}

/// The tick an instantaneous act falls on.
fn due(at: f32, hz: u32, tick: u64) -> bool {
    (at * hz as f32).round() as u64 == tick
}

/// A flat's play pixel (inside the walls) as a world pixel.
fn world(c: &Ctx, flat: u32, x: i32, y: i32) -> (i32, i32) {
    ((x + WALL) * c.d, (y + WALL) * c.d + flat as i32 * flats::STRIDE * c.d)
}

/// This tick's input and edits, `t` being the tick's start in seconds and `tick` its number from zero.
pub fn apply(acts: &[Act], t: f32, tick: u64, sim: &mut Sim, live: &mut Live, c: &Ctx) -> Result<Input, String> {
    let mut inp = Input::default();
    let id = |sim: &Sim, m: &str| sim.table.id(m).map(|m| m.0).ok_or(format!("no material {m}"));
    for a in acts {
        match a {
            Act::Pour { from, to, flat, at, end, passes, width, material, aim, pressure } if t >= *from && t < *to => {
                live.set_flat(*flat);
                inp = flats::nozzle(c.canvas, along(*at, *end, *passes, *from, *to, t), *width, id(sim, material)?, c.look);
                inp.aim_rad = *aim;
                inp.pressure_pa = *pressure;
            }
            Act::Push { from, to, flat, at, end, passes } if t >= *from && t < *to => {
                live.set_flat(*flat);
                inp = flats::nozzle(c.canvas, along(*at, *end, *passes, *from, *to, t), 0, 0, c.look);
                inp.pour = false;
                inp.push = true;
            }
            Act::Erase { at, flat, rect } if due(*at, c.hz, tick) => {
                let (x0, y0) = world(c, *flat, rect[0], rect[1]);
                let (x1, y1) = world(c, *flat, rect[2], rect[3]);
                erase(sim, live, [x0, y0, x1, y1]);
            }
            Act::Place { at, flat, rect, material } if due(*at, c.hz, tick) => {
                let (x0, y0) = world(c, *flat, rect[0], rect[1]);
                let (x1, y1) = world(c, *flat, rect[2], rect[3]);
                paint(sim, live, id(sim, material)?, [x0, y0, x1, y1]);
            }
            Act::Stroke { at, flat, path, size, material } if due(*at, c.hz, tick) => {
                let pts: Vec<(i32, i32)> = path.iter().map(|p| world(c, *flat, p[0], p[1])).collect();
                let rows = stroke(&pts, size * c.d);
                if material == "erase" {
                    rows.into_iter().for_each(|r| erase(sim, live, r));
                } else {
                    let m = id(sim, material)?;
                    rows.into_iter().for_each(|r| paint(sim, live, m, r));
                }
            }
            _ => {}
        }
    }
    Ok(inp)
}

/// The viewer's eraser over world pixels: ground and matter.
fn erase(sim: &mut Sim, live: &mut Live, [x0, y0, x1, y1]: [i32; 4]) {
    sim.edit(&Command::Erase { rect: PixelRect { x0, y0, x1, y1 } });
    ground(sim, live, [x0, y0, x1, y1]);
    live.erase(x0, y0, x1, y1);
}

/// The viewer's paint: a solid becomes fixed ground, a liquid or a grain is placed at rest over what is there.
fn paint(sim: &mut Sim, live: &mut Live, m: u16, [x0, y0, x1, y1]: [i32; 4]) {
    match sim.table.family(MaterialId(m)) {
        Some(Family::Solid) => {
            sim.edit(&Command::Fill { material: MaterialId(m), rect: PixelRect { x0, y0, x1, y1 } });
            ground(sim, live, [x0, y0, x1, y1]);
        }
        Some(Family::Liquid | Family::Granular) => live.place(x0, y0, x1, y1, m),
        _ => {}
    }
}

fn ground(sim: &Sim, live: &mut Live, [x0, y0, x1, y1]: [i32; 4]) {
    let c = jp_harness::look::ground_colours(sim, x0, y0, x1, y1);
    live.set_ground(x0, y0, (x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize, &c);
}

/// The pixels a circle brush `r` world pixels across covers along a path, as row runs (x0, y, x1, y + 1), each pixel
/// once.
fn stroke(pts: &[(i32, i32)], r: i32) -> Vec<[i32; 4]> {
    let mut stamps = vec![pts[0]];
    for w in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let (dx, dy) = ((bx - ax) as f32, (by - ay) as f32);
        let n = ((dx.hypot(dy) / (r as f32 / 2.0).max(1.0)).ceil() as i32).max(1);
        stamps.extend((1..=n).map(|i| (ax + (dx * i as f32 / n as f32).round() as i32, ay + (dy * i as f32 / n as f32).round() as i32)));
    }
    let (lx, ly) = (stamps.iter().map(|p| p.0).min().unwrap_or(0) - r, stamps.iter().map(|p| p.1).min().unwrap_or(0) - r);
    let (w, h) = ((stamps.iter().map(|p| p.0).max().unwrap_or(0) - lx + 2 * r) as usize, (stamps.iter().map(|p| p.1).max().unwrap_or(0) - ly + 2 * r) as usize);
    let mut mask = vec![false; w * h];
    let c = (r - 1) as f32 / 2.0;
    let rr = (r as f32 / 2.0).powi(2);
    for (x, y) in stamps {
        let (x0, y0) = (x - (r >> 1) - lx, y - (r >> 1) - ly);
        for j in 0..r {
            let half = (rr - (j as f32 - c).powi(2)).max(0.0).sqrt();
            let (a, b) = ((c - half).ceil() as i32, (c + half).floor() as i32);
            for i in a..=b {
                mask[(y0 + j) as usize * w + (x0 + i) as usize] = true;
            }
        }
    }
    let mut rows = Vec::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !mask[y * w + x] {
                x += 1;
                continue;
            }
            let a = x;
            while x < w && mask[y * w + x] {
                x += 1;
            }
            rows.push([lx + a as i32, ly + y as i32, lx + x as i32, ly + y as i32 + 1]);
        }
    }
    rows
}
