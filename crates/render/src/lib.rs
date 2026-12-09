//! Draws a snapshot into an RGBA image, by phase (brief 7): liquid as a surface coloured by depth, grains as pixels
//! in their own colour, solid terrain and bodies as crisp pixels. Reads the snapshot only. Display maths need not be
//! deterministic, so this crate may use the platform's `exp`.

pub mod contiguous;
pub mod glow;
pub mod light;
pub mod optics;
pub mod overlay;

use jp_materials::{Family, Table};
use jp_sim::Snapshot;

pub const BACKGROUND: [u8; 3] = [20, 21, 24];
/// Smoothed particle density above which a pixel is liquid; one particle a pixel is 1.0.
pub const SURFACE_THRESHOLD: f32 = 0.4;

#[derive(Clone, Debug)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    /// Row 0 is the top of the picture.
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        let mut rgba = vec![255; w * h * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px[..3].copy_from_slice(&BACKGROUND);
        }
        Image { w, h, rgba }
    }
    pub(crate) fn at(&self, x: usize, y_up: usize) -> [u8; 3] {
        let i = ((self.h - 1 - y_up) * self.w + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }
    pub(crate) fn put(&mut self, x: usize, y_up: usize, c: [u8; 3]) {
        let row = self.h - 1 - y_up;
        let i = (row * self.w + x) * 4;
        self.rgba[i..i + 3].copy_from_slice(&c);
    }
    /// Copies `other` into this image with its top-left corner at (x, row).
    pub fn blit(&mut self, other: &Image, x: usize, row: usize) {
        for r in 0..other.h.min(self.h.saturating_sub(row)) {
            let n = other.w.min(self.w.saturating_sub(x)) * 4;
            let d = ((row + r) * self.w + x) * 4;
            let s = r * other.w * 4;
            self.rgba[d..d + n].copy_from_slice(&other.rgba[s..s + n]);
        }
    }
}

/// The world rectangle to draw, in pixels: x0..x0 + w, y0..y0 + h, y up.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
}

fn shade(c: [u8; 3], f: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * f).clamp(0.0, 255.0) as u8)
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).clamp(0.0, 255.0) as u8)
}

fn seeded(c: [u8; 3], spread: f32, seed: u8) -> [u8; 3] {
    shade(c, 1.0 + spread * (seed as f32 / 255.0 - 0.5) * 2.0)
}

/// A liquid pixel `depth` pixels below its surface (0 is the surface row). The GPU view draws from a table of these.
pub fn liquid_rgb(m: &jp_materials::Material, depth: usize, pixel_size_m: f32) -> [u8; 3] {
    let deep = m.deep_rgb.unwrap_or(m.colour_rgb);
    let t = 1.0 - (-m.absorption_per_m * depth as f32 * pixel_size_m).exp();
    let c = mix(m.colour_rgb, deep, t);
    if depth == 0 { mix(c, [235, 245, 250], 0.45) } else { c }
}

/// A liquid particle outside the surface: a drop.
pub fn spray_rgb(m: &jp_materials::Material) -> [u8; 3] {
    mix(m.colour_rgb, [235, 245, 250], 0.25)
}

/// A world pixel, grain or body pixel of material `m` with its seed.
pub fn pixel_rgb(m: &jp_materials::Material, seed: u8) -> [u8; 3] {
    seeded(m.colour_rgb, m.colour_spread, seed)
}

/// Wet darkening (pixel-game-4#160): about half the reflectance when the pores fill (Lekner and Dorf 1988), mostly
/// within the first few percent of water, exponential in the water content theta (the form of Lobell and Asner 2002,
/// check); `WET_THETA` is a game choice. view.wgsl `wetted` is the GPU's twin; the CPU sim holds no pore water yet.
pub const WET_DARK: f32 = 0.5;
pub const WET_THETA: f32 = 0.05;

pub fn wet(c: [u8; 3], theta: f32) -> [u8; 3] {
    let k = 1.0 - WET_DARK * (1.0 - (-theta.max(0.0) / WET_THETA).exp());
    c.map(|v| (f32::from(v) * k) as u8)
}

/// Steps a stain's weight is rounded down to (docs/adr/draft-mixture.md, "What the viewer shows"), a game choice: a
/// faint stain shows no tint at all.
pub const STAIN_STEPS: f32 = 32.0;

/// A grain holding a liquid that stains (pixel-game-4#193 M2): the dry colour drawn toward the liquid's `tint` by
/// `strength` (its `wetting.stain`, the weight at saturation) on the darkening's curve in theta, rounded down to
/// 1/STAIN_STEPS, then darkened as `wet`. A strength of 0 is `wet` exactly. view.wgsl `wetted` is the GPU's twin.
pub fn stained(c: [u8; 3], theta: f32, tint: [u8; 3], strength: f32) -> [u8; 3] {
    let near = 1.0 - (-theta.max(0.0) / WET_THETA).exp();
    let weight = (strength.clamp(0.0, 1.0) * near * STAIN_STEPS).floor() / STAIN_STEPS;
    if weight <= 0.0 {
        return wet(c, theta);
    }
    let k = 1.0 - WET_DARK * near;
    std::array::from_fn(|i| ((f32::from(c[i]) * (1.0 - weight) + f32::from(tint[i]) * weight) * k) as u8)
}

pub fn render(snap: &Snapshot, table: &Table, view: View) -> Image {
    render_with(snap, table, view, None)
}

/// `render` with liquids drawn by optical depth (`optics`) where `liquid` gives a material's optics.
pub type LiquidOptics<'a> = (optics::Optics, &'a dyn Fn(u16) -> Option<optics::Liquid>);

pub fn render_with(snap: &Snapshot, table: &Table, view: View, by_optics: Option<LiquidOptics>) -> Image {
    let mut img = Image::new(view.w, view.h);
    let (w, h) = (view.w, view.h);
    let inside = |x: f32, y: f32| -> Option<(usize, usize)> {
        let (fx, fy) = ((x - view.x0 as f32).floor(), (y - view.y0 as f32).floor());
        (fx >= 0.0 && fy >= 0.0 && (fx as usize) < w && (fy as usize) < h).then_some((fx as usize, fy as usize))
    };

    // Liquid: splat, smooth over about one matter cell, threshold to a surface, colour by depth below it.
    // Settled liquid pixels (ADR 0019) splat as particles at their centres, so a sleeping pool looks like a waking one.
    let cs = snap.chunk_size;
    let is_liquid = |m: u16| table.family(jp_materials::MaterialId(m)) == Some(Family::Liquid);
    let settled_liquid = snap.chunks.iter().flat_map(|c| {
        c.material
            .iter()
            .enumerate()
            .filter(|(_, m)| is_liquid(**m))
            .map(move |(i, &m)| ((c.key.x * cs + i as i32 % cs) as f32 + 0.5, (c.key.y * cs + i as i32 / cs) as f32 + 0.5, m))
    });
    let moving_liquid = (0..snap.px.len()).filter(|&k| is_liquid(snap.material[k])).map(|k| (snap.px[k], snap.py[k], snap.material[k]));
    let mut density = vec![0.0f32; w * h];
    let mut liquid_mat = vec![0u16; w * h];
    for (px, py, m) in moving_liquid.chain(settled_liquid) {
        let (x, y) = (px - view.x0 as f32 - 0.5, py - view.y0 as f32 - 0.5);
        let (ix, iy) = (x.floor(), y.floor());
        let (fx, fy) = (x - ix, y - iy);
        for (dx, dy, wt) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (a, b) = (ix as i64 + dx, iy as i64 + dy);
            if wt > 0.0 && a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h {
                let i = b as usize * w + a as usize;
                density[i] += wt;
                liquid_mat[i] = m;
            }
        }
    }
    let mut smooth = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (a, b) = (x as i64 + dx, y as i64 + dy);
                    if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h {
                        s += density[b as usize * w + a as usize];
                    }
                }
            }
            smooth[y * w + x] = s / 9.0;
        }
    }
    // What `contiguous` reads (ADR 0073): the fixed pixels (world pixels other than liquid, and bodies), each pixel's
    // grain (the last drawn, index plus one) and the liquid's body, sealed.
    let bodies = body_pixels(snap, table, &inside);
    let mut wall = vec![false; w * h];
    for c in &snap.chunks {
        for (i, &m) in c.material.iter().enumerate() {
            if m == 0 || is_liquid(m) {
                continue;
            }
            let (x, y) = ((c.key.x * cs + i as i32 % cs) as f32 + 0.5, (c.key.y * cs + i as i32 / cs) as f32 + 0.5);
            if let Some((x, y)) = inside(x, y) {
                wall[y * w + x] = true;
            }
        }
    }
    for &(x, y, _) in &bodies {
        wall[y * w + x] = true;
    }
    let mut grain = vec![0usize; w * h];
    for k in 0..snap.px.len() {
        if table.family(jp_materials::MaterialId(snap.material[k])) != Some(Family::Granular) {
            continue;
        }
        if let Some((x, y)) = inside(snap.px[k], snap.py[k])
            && !wall[y * w + x]
        {
            grain[y * w + x] = k + 1;
        }
    }
    let dense: Vec<bool> = smooth.iter().map(|&s| s >= SURFACE_THRESHOLD).collect();
    let moving: Vec<bool> = snap.vx_m_s.iter().zip(&snap.vy_m_s).map(|(&vx, &vy)| vx.hypot(vy) > contiguous::FALL_M_S).collect();
    let held: Vec<bool> = (0..snap.px.len()).map(|k| snap.moisture.get(k).is_some_and(|&t| t > 0.0)).collect();
    let field = contiguous::Field { w, h, wall: &wall, grain: &grain, moving: &moving, held: &held };
    let liquid = contiguous::seal(&field, &dense);
    let tops: Vec<usize> = (0..w).map(|x| (0..h).rev().find(|&y| liquid[y * w + x]).map_or(0, |y| y + 1)).collect();
    for x in 0..w {
        let mut depth = contiguous::trough(&tops, x);
        let mut mat = 0u16;
        for y in (0..h).rev() {
            let i = y * w + x;
            if !liquid[i] {
                // A gap (gas, air) carries the depth across; only fixed ground restarts it (view.wgsl, #188). A grain
                // under the liquid's material adds a pixel (#216).
                if wall[i] {
                    depth = 0;
                } else if mat != 0 && grain[i] != 0 {
                    depth += 1;
                }
                continue;
            }
            if liquid_mat[i] != 0 {
                mat = liquid_mat[i];
            }
            if mat == 0 {
                mat = contiguous::splat_near(w, h, x, y, &liquid_mat);
            }
            let Some(m) = table.get(jp_materials::MaterialId(mat)) else { continue };
            img.put(x, y, liquid_rgb(m, depth, snap.pixel_size_m));
            depth += 1;
        }
    }

    if let Some((o, liquid)) = by_optics {
        let mut mat = liquid_mat.clone();
        for x in 0..w {
            let mut carry = 0u16;
            for y in (0..h).rev() {
                let i = y * w + x;
                if smooth[i] < SURFACE_THRESHOLD {
                    carry = 0;
                } else if mat[i] != 0 {
                    carry = mat[i];
                } else {
                    mat[i] = carry;
                }
            }
        }
        let mut opaque = vec![false; w * h];
        for c in &snap.chunks {
            for (i, &m) in c.material.iter().enumerate() {
                if m == 0 || is_liquid(m) {
                    continue;
                }
                let (x, y) = (c.key.x * cs + i as i32 % cs - view.x0, c.key.y * cs + i as i32 / cs - view.y0);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    opaque[y as usize * w + x as usize] = true;
                }
            }
        }
        let base = |m: u16| table.get(jp_materials::MaterialId(m)).map(|r| r.colour_rgb);
        let f = optics::Field { w, h, smooth: &smooth, mat: &mat, opaque: &opaque };
        optics::shade(&mut img, &f, snap.pixel_size_m, o, &base, liquid);
    }

    // Spray: a liquid particle outside the surface is a drop, one pixel in the surface colour.
    for k in 0..snap.px.len() {
        let id = jp_materials::MaterialId(snap.material[k]);
        let Some(m) = table.get(id) else { continue };
        if m.family != Family::Liquid {
            continue;
        }
        if let Some((x, y)) = inside(snap.px[k], snap.py[k])
            && !liquid[y * w + x]
        {
            img.put(x, y, spray_rgb(m));
        }
    }

    // Grains: one pixel each, in their own colour, so colour travels with the grain; an empty pixel inside a bed takes
    // its nearest grain's or liquid's (`contiguous`).
    for i in 0..w * h {
        let k = match contiguous::filled(&field, i, &liquid) {
            contiguous::Fill::None => continue,
            contiguous::Fill::Liquid(d) => {
                let c = img.at(d % w, d / w);
                img.put(i % w, i / w, c);
                continue;
            }
            contiguous::Fill::Grain(g) => g - 1,
        };
        let Some(m) = table.get(jp_materials::MaterialId(snap.material[k])) else { continue };
        let theta = snap.moisture.get(k).copied().unwrap_or(0.0);
        img.put(i % w, i / w, wet(seeded(m.colour_rgb, m.colour_spread, snap.seed[k]), theta));
    }

    for (x, y, c) in bodies {
        img.put(x, y, c);
    }

    // World pixels: terrain, and settled grains, which look as they did moving. Settled liquid is drawn above.
    for c in &snap.chunks {
        for i in 0..c.material.len() {
            let Some(m) = table.get(jp_materials::MaterialId(c.material[i])) else { continue };
            if m.family == Family::Liquid {
                continue;
            }
            let x = (c.key.x * cs + i as i32 % cs) as f32 + 0.5;
            let y = (c.key.y * cs + i as i32 / cs) as f32 + 0.5;
            if let Some((x, y)) = inside(x, y) {
                img.put(x, y, seeded(m.colour_rgb, m.colour_spread, c.seed[i]));
            }
        }
    }
    img
}

/// Each body's pixels in the view, with their colours. Each screen pixel maps back into the body's frame and takes the
/// mask pixel it lands in, so a turned body stays crisp and has no holes.
fn body_pixels(snap: &Snapshot, table: &Table, inside: &dyn Fn(f32, f32) -> Option<(usize, usize)>) -> Vec<(usize, usize, [u8; 3])> {
    let mut out = Vec::new();
    for b in &snap.bodies {
        let corners = [(0.0, 0.0), (b.w as f32, 0.0), (0.0, b.h as f32), (b.w as f32, b.h as f32)]
            .map(|(u, v)| (b.x_px + u * b.cos - v * b.sin, b.y_px + u * b.sin + v * b.cos));
        let lo = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::INFINITY, f32::min).floor() as i32;
        let hi = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
        for y in lo(|c| c.1)..hi(|c| c.1) {
            for x in lo(|c| c.0)..hi(|c| c.0) {
                let (dx, dy) = (x as f32 + 0.5 - b.x_px, y as f32 + 0.5 - b.y_px);
                let (u, v) = ((dx * b.cos + dy * b.sin).floor() as i32, (-dx * b.sin + dy * b.cos).floor() as i32);
                if u < 0 || v < 0 || u >= b.w || v >= b.h {
                    continue;
                }
                let i = (v * b.w + u) as usize;
                let Some(m) = table.get(jp_materials::MaterialId(b.material[i])) else { continue };
                if let Some((x, y)) = inside(x as f32 + 0.5, y as f32 + 0.5) {
                    out.push((x, y, seeded(m.colour_rgb, m.colour_spread, b.seed[i])));
                }
            }
        }
    }
    out
}
