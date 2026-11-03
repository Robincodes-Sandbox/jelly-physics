//! The overlays (ADR 0074), the CPU side of the GPU view's overlay.wgsl: the temperature or the pressure tinted over
//! each moving-matter pixel at four fifths, terrain and air left as drawn. The same ramps as the shader.

use crate::{BACKGROUND, Image, View};

/// The pressure ramp's top, Pa, and the suction that reads full magenta (overlay.wgsl `P_FULL`, `P_SUCK`).
const P_FULL: f32 = 3.0e4;
const P_SUCK: f32 = 2.0e3;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn ramp(stops: &[[f32; 3]], a: f32) -> [f32; 3] {
    let n = stops.len() - 1;
    let x = a.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    mix(stops[i], stops[i + 1], x - i as f32)
}

/// Temperature, C, as the GPU's temperature view colours it.
pub fn thermal_colour(t: f32) -> [f32; 3] {
    let ambient = [0.45, 0.47, 0.5];
    if t < 0.0 {
        return mix(ambient, [0.1, 0.25, 0.95], (-t / 70.0).clamp(0.0, 1.0).sqrt());
    }
    let stops = [ambient, [0.9, 0.8, 0.2], [0.95, 0.45, 0.1], [0.85, 0.1, 0.05], [1.0, 0.95, 0.85]];
    ramp(&stops, (t / 1180.0).clamp(0.0, 1.0).sqrt())
}

/// Gauge pressure, Pa: navy at the surface through teal and green to pale yellow at `P_FULL`; suction magenta.
pub fn pressure_colour(p: f32) -> [f32; 3] {
    let low = [0.1, 0.12, 0.32];
    if p < 0.0 {
        return mix(low, [0.85, 0.2, 0.75], (-p / P_SUCK).clamp(0.0, 1.0).sqrt());
    }
    ramp(&[low, [0.08, 0.5, 0.6], [0.55, 0.82, 0.3], [1.0, 0.96, 0.62]], (p / P_FULL).clamp(0.0, 1.0).sqrt())
}

/// Tints `img`, drawn over `view`, where `tint` gives a colour for the world pixel and the pixel is not background.
pub fn tint(img: &mut Image, view: View, tint: impl Fn(i32, i32) -> Option<[f32; 3]>) {
    for y in 0..img.h {
        for x in 0..img.w {
            let own = img.at(x, y);
            if own == BACKGROUND {
                continue;
            }
            if let Some(t) = tint(view.x0 + x as i32, view.y0 + y as i32) {
                let o = mix(own.map(|v| v as f32 / 255.0), t, 0.8);
                img.put(x, y, o.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_run_from_their_low_ends_to_their_tops() {
        assert_eq!(pressure_colour(0.0), [0.1, 0.12, 0.32]);
        assert_eq!(pressure_colour(1.0e6), [1.0, 0.96, 0.62]);
        assert_eq!(thermal_colour(20.0 - 20.0), [0.45, 0.47, 0.5]);
        assert!(pressure_colour(-1.0e4)[0] > 0.8);
    }

    #[test]
    fn tint_leaves_the_background() {
        let view = View { x0: 0, y0: 0, w: 2, h: 1 };
        let mut img = Image::new(2, 1);
        img.put(1, 0, [200, 200, 200]);
        tint(&mut img, view, |_, _| Some([0.0, 0.0, 0.0]));
        assert_eq!(img.at(0, 0), BACKGROUND);
        assert_eq!(img.at(1, 0), [40, 40, 40]);
    }
}
