//! What `inspect` reads off the particles: per flat and material statistics, column tops, and four maps of a flat.

use jp_render::Image;
use std::collections::BTreeMap;

/// A flat's grid in world pixels: `w` across, `h` (the stride) up, the box `box_h` of that; the pixel in metres and the
/// view's origin, for the terrain.
pub struct Geo {
    pub k: u32,
    pub d: i32,
    pub w: usize,
    pub h: usize,
    pub box_h: i32,
    pub pixel_m: f32,
    pub view_x0: i32,
    pub view_y0: i32,
}

const WALL: i32 = jp_harness::scenes::WALL;
const SANDBOX_W: i32 = jp_harness::scenes::SANDBOX_W;
const SANDBOX_H: i32 = jp_harness::scenes::SANDBOX_H;
/// The block an arrow stands for, and its longest, in pixels.
const BLOCK: usize = 8;
const ARROW: f32 = 7.0;
/// Below this a particle counts as still: settle.still_px_s at the play pixel, in m/s.
const STILL: f32 = 0.03;
/// The sea's level in each flat's own rows above its floor, front and behind (`flats::SEA`, `BACK_SEA`).
const LEVEL: [i32; 2] = [40, 46];

#[derive(Default)]
pub struct Stat {
    pub count: u32,
    pub sx: f64,
    pub sy: f64,
    pub sv: f64,
    pub ke: f64,
    pub vmax: f32,
    pub p50: f32,
    pub p99: f32,
    pub asleep: u32,
    pub top: f32,
    pub outside: u32,
    speeds: Vec<f32>,
}

/// A particle's flat, its pixel within the flat (x, y up from the flat's base), and its speed.
fn place(g: &Geo, k: u32, p: &[f32; 4]) -> (u32, f32, f32, f32) {
    let (x, y) = (p[0] / g.pixel_m, p[1] / g.pixel_m);
    // A band's lowest rows are its floor, which holds none of its own matter; what sits there is the band below's,
    // pinned at the top of its air (spray from the hose reaches it), so the boundary is the floor's top.
    let f = (((y - (WALL * g.d) as f32) / g.h as f32).floor().max(0.0) as u32).min(k - 1);
    (f, x, y - (f as usize * g.h) as f32, (p[2] * p[2] + p[3] * p[3]).sqrt())
}

fn inside(g: &Geo, x: f32, y: f32) -> bool {
    let (lo, hi_x) = ((WALL * g.d) as f32, ((WALL + SANDBOX_W) * g.d) as f32);
    x >= lo && x < hi_x && y >= lo && y < ((WALL + SANDBOX_H) * g.d) as f32
}

pub fn stats(g: &Geo, k: u32, parts: &[([f32; 4], u16)], asleep: &[bool]) -> BTreeMap<(u32, u16), Stat> {
    let mut out: BTreeMap<(u32, u16), Stat> = BTreeMap::new();
    for (i, (p, m)) in parts.iter().enumerate() {
        let (f, x, y, v) = place(g, k, p);
        let s = out.entry((f, *m)).or_default();
        s.count += 1;
        s.sx += f64::from(x);
        s.sy += f64::from(y - (WALL * g.d) as f32);
        s.sv += f64::from(v);
        s.ke += 0.5 * f64::from(v * v);
        s.vmax = s.vmax.max(if v.is_finite() { v } else { f32::INFINITY });
        s.asleep += u32::from(asleep.get(i).copied().unwrap_or(false));
        s.top = s.top.max(y - (WALL * g.d) as f32);
        s.outside += u32::from(!inside(g, x, y));
        s.speeds.push(v);
    }
    for s in out.values_mut() {
        s.speeds.sort_by(f32::total_cmp);
        let at = |q: f32| s.speeds.get(((s.speeds.len() - 1) as f32 * q) as usize).copied().unwrap_or(0.0);
        (s.p50, s.p99) = (at(0.5), at(0.99));
    }
    out
}

/// Per column of flat `f`: the top of the soil, of the other grains and of the liquids, in rows above the floor, the
/// highest row with matter of the class in it and in the row below (so one drop of spray is not a surface); -1 for none.
pub fn tops(g: &Geo, f: u32, parts: &[([f32; 4], u16)], grains: &[bool], liquids: &[bool], soil: u16) -> Vec<[i32; 3]> {
    let mut occ = vec![[false; 3]; g.w * g.h];
    for (p, m) in parts {
        let (pf, x, y, _) = place(g, g.k, p);
        if pf != f || x < 0.0 || y < 0.0 || x >= g.w as f32 || y >= g.h as f32 {
            continue;
        }
        let class = if *m == soil {
            0
        } else if grains.get(usize::from(*m)).copied().unwrap_or(false) {
            1
        } else if liquids.get(usize::from(*m)).copied().unwrap_or(false) {
            2
        } else {
            continue;
        };
        occ[y as usize * g.w + x as usize][class] = true;
    }
    (0..g.w)
        .map(|c| {
            let mut t = [-1; 3];
            for (k, top) in t.iter_mut().enumerate() {
                for r in (1..g.h).rev() {
                    if occ[r * g.w + c][k] && occ[(r - 1) * g.w + c][k] {
                        *top = r as i32 - WALL * g.d;
                        break;
                    }
                }
            }
            t
        })
        .collect()
}

/// Each material's colour as the look draws it: a grain's middle seed, a liquid's surface, else its spray.
pub fn colours(look: &jp_gpu::Look, table: &jp_materials::Table) -> Vec<[u8; 3]> {
    (0..table.len().max(64))
        .map(|m| {
            look.grains
                .get(m)
                .and_then(|g| g.get(128))
                .or_else(|| look.ramps.get(m).and_then(|r| r.first()))
                .or_else(|| look.spray.get(m))
                .copied()
                .unwrap_or([200, 200, 200])
        })
        .collect()
}

fn ramp(v: f32) -> [u8; 3] {
    // 0.01 to 10 m/s, logarithmic: black, purple, red, yellow, white.
    const STOPS: [[f32; 3]; 5] = [[20.0, 10.0, 40.0], [110.0, 30.0, 140.0], [220.0, 50.0, 40.0], [250.0, 200.0, 40.0], [255.0, 255.0, 240.0]];
    let t = ((v.max(1e-4).log10() + 2.0) / 3.0).clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    let u = t - i as f32;
    let mut out = [0u8; 3];
    for c in 0..3 {
        out[c] = (STOPS[i][c] * (1.0 - u) + STOPS[i + 1][c] * u) as u8;
    }
    out
}

/// Flat `f`'s four maps side by side: material, speed with arrows, particles a pixel, sleep.
pub fn panels(g: &Geo, f: u32, parts: &[([f32; 4], u16)], asleep: &[bool], colours: &[[u8; 3]], look: &jp_gpu::Look) -> Image {
    const GAP: usize = 2;
    let (w, h) = (g.w, g.h);
    let mut img = Image::new(4 * w + 3 * GAP, h);
    let put = |img: &mut Image, panel: usize, x: usize, y: usize, c: [u8; 3]| {
        if x < w && y < h {
            let i = (y * img.w + panel * (w + GAP) + x) * 4;
            img.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    // Background: the terrain dimmed, empty space near black, the sea's starting level dotted.
    let up = f as i32 * g.h as i32;
    for y in 0..h {
        for x in 0..w {
            let (vx, vy) = (x as i32 - g.view_x0, y as i32 + up - g.view_y0);
            let t = (vx >= 0 && vy >= 0 && (vx as usize) < look.w && (vy as usize) < look.h)
                .then(|| look.terrain.get(vy as usize * look.w + vx as usize).copied().flatten())
                .flatten();
            let level = (LEVEL[usize::from(f > 0)] + WALL) * g.d;
            let c = match t {
                Some(c) => [c[0] / 2, c[1] / 2, c[2] / 2],
                None if y as i32 == level && x % 4 == 0 => [0, 90, 110],
                None if y as i32 == g.box_h => [60, 60, 60],
                None => [12, 12, 16],
            };
            for p in 0..4 {
                put(&mut img, p, x, h - 1 - y, c);
            }
        }
    }
    let mut count = vec![0u8; w * h];
    let mut fast = vec![0f32; w * h];
    let mut block = vec![[0f32; 3]; w.div_ceil(BLOCK) * h.div_ceil(BLOCK)];
    let bw = w.div_ceil(BLOCK);
    for (i, (p, m)) in parts.iter().enumerate() {
        let (pf, x, y, v) = place(g, g.k, p);
        if pf != f || x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
            continue;
        }
        let (x, y) = (x as usize, y as usize);
        let at = y * w + x;
        count[at] = count[at].saturating_add(1);
        fast[at] = fast[at].max(v);
        let b = &mut block[(y / BLOCK) * bw + x / BLOCK];
        b[0] += p[2] / g.pixel_m;
        b[1] += p[3] / g.pixel_m;
        b[2] += 1.0;
        put(&mut img, 0, x, h - 1 - y, colours.get(usize::from(*m)).copied().unwrap_or([255, 0, 255]));
        let s = if asleep.get(i).copied().unwrap_or(false) {
            [60, 110, 230]
        } else if v < STILL {
            [150, 150, 150]
        } else {
            [240, 140, 40]
        };
        put(&mut img, 3, x, h - 1 - y, s);
    }
    for y in 0..h {
        for x in 0..w {
            let n = count[y * w + x];
            if n == 0 {
                continue;
            }
            put(&mut img, 1, x, h - 1 - y, ramp(fast[y * w + x]));
            let c = match n {
                1 => [40, 70, 160],
                2 => [60, 160, 80],
                3 => [220, 200, 60],
                _ => [230, 60, 50],
            };
            put(&mut img, 2, x, h - 1 - y, c);
        }
    }
    // Arrows: each block's mean velocity, logarithmic in length, 100 px/s the longest.
    for (bi, b) in block.iter().enumerate() {
        if b[2] < 4.0 {
            continue;
        }
        let (vx, vy) = (b[0] / b[2], b[1] / b[2]);
        let s = (vx * vx + vy * vy).sqrt();
        if s < 1.0 {
            continue;
        }
        let len = ARROW * ((1.0 + s).log10() / 101f32.log10()).min(1.0);
        let (cx, cy) = (((bi % bw) * BLOCK + BLOCK / 2) as f32, ((bi / bw) * BLOCK + BLOCK / 2) as f32);
        let steps = (len.ceil() as usize).max(1) * 2;
        for k in 0..=steps {
            let u = k as f32 / steps as f32 * len / s;
            let (x, y) = (cx + vx * u, cy + vy * u);
            if x >= 0.0 && y >= 0.0 {
                put(&mut img, 1, x as usize, h.saturating_sub(1 + y as usize), if k == steps { [255, 60, 60] } else { [235, 235, 235] });
            }
        }
    }
    img
}

pub fn image(w: u32, h: u32, rgba: Vec<u8>) -> Image {
    Image { w: w as usize, h: h as usize, rgba }
}
