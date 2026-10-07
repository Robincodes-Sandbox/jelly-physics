//! Black-body glow (ADR 0045): the colour of hot matter's own light, from Planck's law integrated against the CIE 1931
//! colour matching functions and taken to linear sRGB. Built on the CPU as a table; the GPU view uploads the same
//! table. A look choice, so its two numbers are parameters until Robin has picked from a filmstrip.

use crate::{Image, View};

/// Below this nothing glows to the eye in the dark: the Draper point.
pub const DRAPER_C: f32 = 525.0;
const KELVIN: f64 = 273.15;
/// Second radiation constant hc/k, m K.
const C2: f64 = 1.438_776_9e-2;

/// How bright glow is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Glow {
    /// The temperature drawn at full brightness, C.
    pub full_c: f32,
    /// Brightness is luminance relative to `full_c` to this power: 1 is physical, smaller lifts the dim reds.
    pub power: f32,
}

// The CIE 1931 2 degree matching functions as piecewise Gaussians (Wyman, Sloan and Shirley 2013, table 1).
fn lobe(l: f64, mu: f64, s1: f64, s2: f64) -> f64 {
    let s = if l < mu { s1 } else { s2 };
    (-0.5 * ((l - mu) / s).powi(2)).exp()
}

fn xyz_of(t_c: f32) -> [f64; 3] {
    let t = f64::from(t_c) + KELVIN;
    let mut xyz = [0.0; 3];
    for k in 0..=80 {
        let nm = 380.0 + 5.0 * f64::from(k);
        let l = nm * 1e-9;
        let b = 1.0 / (l.powi(5) * ((C2 / (l * t)).exp() - 1.0));
        let x = 1.056 * lobe(nm, 599.8, 37.9, 31.0) + 0.362 * lobe(nm, 442.0, 16.0, 26.7) - 0.065 * lobe(nm, 501.1, 20.4, 26.2);
        let y = 0.821 * lobe(nm, 568.8, 46.9, 40.5) + 0.286 * lobe(nm, 530.9, 16.3, 31.1);
        let z = 1.217 * lobe(nm, 437.0, 11.8, 36.0) + 0.681 * lobe(nm, 459.0, 26.0, 13.8);
        xyz[0] += b * x;
        xyz[1] += b * y;
        xyz[2] += b * z;
    }
    xyz
}

/// The glow of matter at `t_c`, linear sRGB, each channel 0 to 1: black below the Draper point.
pub fn rgb(t_c: f32, g: Glow) -> [f32; 3] {
    if t_c < DRAPER_C {
        return [0.0; 3];
    }
    let [x, y, z] = xyz_of(t_c);
    let full = xyz_of(g.full_c.max(DRAPER_C))[1];
    let lin = [3.2406 * x - 1.5372 * y - 0.4986 * z, -0.9689 * x + 1.8758 * y + 0.0415 * z, 0.0557 * x - 0.2040 * y + 1.0570 * z]
        .map(|c| c.max(0.0));
    let top = lin.iter().copied().fold(1e-30, f64::max);
    let bright = (y / full).powf(f64::from(g.power)).min(1.0);
    lin.map(|c| (c / top * bright) as f32)
}

/// `n` entries from the Draper point to `hi_c`, for a shader to read by temperature.
pub fn table(g: Glow, hi_c: f32, n: usize) -> Vec<[f32; 3]> {
    (0..n).map(|i| rgb(DRAPER_C + (hi_c - DRAPER_C) * i as f32 / (n.max(2) - 1) as f32, g)).collect()
}

pub(crate) fn to_linear(c: u8) -> f32 {
    let v = f32::from(c) / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

pub(crate) fn to_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

/// Particles for the overlay, positions in pixels.
pub struct Hot<'a> {
    pub x: &'a [f32],
    pub y: &'a [f32],
    pub t_c: &'a [f32],
    /// Whether a particle's own colour is replaced by `crust` before its glow is added.
    pub crusted: &'a [bool],
}

/// Adds each drawn pixel's glow to `img`: the mean temperature of the particles in the pixel and its neighbours.
/// With `crust`, a pixel mostly of `crusted` particles is drawn in that colour under its glow, so cold lava is rock.
pub fn overlay(img: &mut Image, view: View, p: &Hot, g: Glow, crust: Option<[u8; 3]>) {
    let (w, h) = (view.w, view.h);
    let mut sum = vec![[0.0f32; 3]; w * h];
    for k in 0..p.x.len() {
        let (fx, fy) = ((p.x[k] - view.x0 as f32).floor(), (p.y[k] - view.y0 as f32).floor());
        if fx < 0.0 || fy < 0.0 || fx as usize >= w || fy as usize >= h {
            continue;
        }
        let s = &mut sum[fy as usize * w + fx as usize];
        *s = [s[0] + p.t_c[k], s[1] + 1.0, s[2] + f32::from(u8::from(p.crusted[k]))];
    }
    for yu in 0..h {
        for x in 0..w {
            let row = h - 1 - yu;
            let i = (row * w + x) * 4;
            if img.rgba[i..i + 3] == crate::BACKGROUND {
                continue;
            }
            let mut a = [0.0f32; 3];
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (u, v) = (x as i64 + dx, yu as i64 + dy);
                    if u >= 0 && v >= 0 && (u as usize) < w && (v as usize) < h {
                        let s = sum[v as usize * w + u as usize];
                        a = [a[0] + s[0], a[1] + s[1], a[2] + s[2]];
                    }
                }
            }
            if a[1] == 0.0 {
                continue;
            }
            let mut base = [0, 1, 2].map(|c| to_linear(img.rgba[i + c]));
            if let Some(c) = crust
                && a[2] * 2.0 > a[1]
            {
                base = c.map(to_linear);
            }
            let e = rgb(a[0] / a[1], g);
            for c in 0..3 {
                img.rgba[i + c] = to_srgb(base[c] + e[c]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Glow = Glow { full_c: 1150.0, power: 1.0 };

    #[test]
    fn dark_below_draper_and_brighter_and_yellower_hotter() {
        assert_eq!(rgb(500.0, G), [0.0; 3]);
        let (warm, hot) = (rgb(700.0, G), rgb(1150.0, G));
        assert!(warm[0] < hot[0] || (warm[0] - hot[0]).abs() < 1e-6);
        // Red dominates; green rises with temperature.
        assert!(hot[0] >= hot[1] && hot[1] > hot[2]);
        assert!(hot[1] / hot[0] > warm[1] / warm[0].max(1e-9));
        assert!((hot[0] - 1.0).abs() < 1e-5, "full brightness at full_c: {hot:?}");
    }

    #[test]
    fn physical_luminance_falls_steeply() {
        // Wien: at 800 C against 1150 C the visible output is down by two orders or more.
        let r = rgb(800.0, G)[0];
        assert!(r > 0.0 && r < 0.05, "{r}");
    }
}
