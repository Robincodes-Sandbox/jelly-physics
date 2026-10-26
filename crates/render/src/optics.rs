//! Liquids by optical depth, a look under trial (filmstrip first): each colour channel is absorbed by Beer-Lambert,
//! exp(-a d), along the path light takes to the pixel, so honey goes gold, amber, red, black as it thickens, while tar
//! is black from its first pixel and shows only its gloss. Two paths: straight down from the surface, or from the
//! nearest open air (light scattered in from every face). Gloss is a highlight on the faces turned to a light from
//! the upper left.

use crate::Image;
use crate::glow::{to_linear, to_srgb};

/// How a liquid takes light.
#[derive(Clone, Copy, Debug)]
pub struct Liquid {
    /// Absorption coefficient per channel, red, green, blue, 1/m.
    pub absorb_per_m: [f32; 3],
    /// Highlight strength on a face turned to the light, 0 to 1.
    pub gloss: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    /// Down the column from the surface.
    Above,
    /// From the nearest open air, in any direction.
    Nearest,
}

#[derive(Clone, Copy, Debug)]
pub struct Optics {
    pub path: Path,
    pub gloss: bool,
}

/// What `shade` reads, all w by h with y up: smoothed liquid density, the liquid's material per pixel (0 none), and
/// whether a pixel is opaque (terrain).
pub struct Field<'a> {
    pub w: usize,
    pub h: usize,
    pub smooth: &'a [f32],
    pub mat: &'a [u16],
    pub opaque: &'a [bool],
}

const SURFACE: f32 = crate::SURFACE_THRESHOLD;
// Sweeps of the optical-depth transform; paths around one corner settle in two.
const SWEEPS: usize = 3;
// The light's direction, from the upper left, and the highlight's sharpness.
const LIGHT: [f32; 2] = [-0.45, 0.89];
const SHARPNESS: i32 = 6;

/// Colours every liquid pixel of `f` into `img`: `base` is each material's colour at no depth and `liquid` its
/// optics. Pixels whose material has no optics are left alone.
pub fn shade(img: &mut Image, f: &Field, px_m: f32, o: Optics, base: &dyn Fn(u16) -> Option<[u8; 3]>, liquid: &dyn Fn(u16) -> Option<Liquid>) {
    let (w, h) = (f.w, f.h);
    let wet = |x: usize, y: usize| f.smooth[y * w + x] >= SURFACE;
    let absorb = |i: usize| -> [f32; 3] {
        if f.smooth[i] < SURFACE {
            return [0.0; 3];
        }
        liquid(f.mat[i]).map_or([1e9; 3], |l| l.absorb_per_m.map(|a| a * px_m))
    };
    let mut tau = vec![[f32::INFINITY; 3]; w * h];
    #[allow(clippy::needless_range_loop, reason = "i reads two fields of f beside tau")]
    for i in 0..w * h {
        if f.smooth[i] < SURFACE && !f.opaque[i] {
            tau[i] = [0.0; 3];
        }
    }
    let relax = |tau: &mut Vec<[f32; 3]>, i: usize, j: usize, step: f32| {
        if f.opaque[i] || f.smooth[i] < SURFACE {
            return;
        }
        let (a, b) = (absorb(i), absorb(j));
        let mut t = tau[i];
        for c in 0..3 {
            t[c] = t[c].min(tau[j][c] + 0.5 * (a[c] + b[c]) * step);
        }
        tau[i] = t;
    };
    match o.path {
        Path::Above => {
            for x in 0..w {
                let top = (h - 1) * w + x;
                if !f.opaque[top] && wet(x, h - 1) {
                    tau[top] = absorb(top).map(|a| 0.5 * a);
                }
                for y in (0..h - 1).rev() {
                    relax(&mut tau, y * w + x, (y + 1) * w + x, 1.0);
                }
            }
        }
        Path::Nearest => {
            let d = std::f32::consts::SQRT_2;
            // Air above the box is open: light enters the top row.
            for x in 0..w {
                let top = (h - 1) * w + x;
                if !f.opaque[top] && wet(x, h - 1) {
                    tau[top] = absorb(top).map(|a| 0.5 * a);
                }
            }
            for _ in 0..SWEEPS {
                for y in (0..h).rev() {
                    for x in 0..w {
                        let i = y * w + x;
                        if x > 0 {
                            relax(&mut tau, i, i - 1, 1.0)
                        }
                        if y + 1 < h {
                            relax(&mut tau, i, i + w, 1.0);
                            if x > 0 {
                                relax(&mut tau, i, i + w - 1, d)
                            }
                            if x + 1 < w {
                                relax(&mut tau, i, i + w + 1, d)
                            }
                        }
                    }
                }
                for y in 0..h {
                    for x in (0..w).rev() {
                        let i = y * w + x;
                        if x + 1 < w {
                            relax(&mut tau, i, i + 1, 1.0)
                        }
                        if y > 0 {
                            relax(&mut tau, i, i - w, 1.0);
                            if x > 0 {
                                relax(&mut tau, i, i - w - 1, d)
                            }
                            if x + 1 < w {
                                relax(&mut tau, i, i - w + 1, d)
                            }
                        }
                    }
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !wet(x, y) || f.opaque[i] {
                continue;
            }
            let (Some(l), Some(c)) = (liquid(f.mat[i]), base(f.mat[i])) else { continue };
            let mut lin = [0, 1, 2].map(|k| to_linear(c[k]) * (-tau[i][k]).exp());
            if o.gloss {
                let s = |x: i64, y: i64| -> f32 {
                    if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                        return 0.0;
                    }
                    f.smooth[y as usize * w + x as usize]
                };
                let (xi, yi) = (x as i64, y as i64);
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let (u, v) = (xi + dx, yi + dy);
                    u >= 0 && v >= 0 && u < w as i64 && v < h as i64 && s(u, v) < SURFACE && !f.opaque[v as usize * w + u as usize]
                });
                if open {
                    // The outward normal, down the density's gradient.
                    let (gx, gy) = (s(xi - 1, yi) - s(xi + 1, yi), s(xi, yi - 1) - s(xi, yi + 1));
                    let n = (gx * gx + gy * gy).sqrt().max(1e-6);
                    let facing = ((gx * LIGHT[0] + gy * LIGHT[1]) / n).max(0.0);
                    let hl = l.gloss * facing.powi(SHARPNESS);
                    lin = lin.map(|v| v + hl);
                }
            }
            img.put(x, y, lin.map(to_srgb));
        }
    }
}
