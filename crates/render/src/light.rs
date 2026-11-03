//! The CPU's sun (ADR 0076), simpler than `sun.wgsl`: light from the top right at 45 degrees, its transmittance
//! summed over the matter it passes, one optical depth for every kind of matter; the ambient floor and the lit edge as
//! on the GPU; no bounce and no shimmer (docs/backport.md).

use crate::{BACKGROUND, Image};

/// Optical depth a pixel of matter, the same for all of it here.
const K: f32 = 0.08;
/// Matter a ray meets on entering, up to this many pixels, is the view's own wall and casts no shadow.
const WALL: usize = 12;
/// `sun.wgsl`'s AMBIENT and RIM.
pub const AMBIENT: f32 = 0.55;
pub const RIM: f32 = 0.18;

fn air(px: &[u8]) -> bool {
    px[3] == 0 || px[..3] == BACKGROUND
}

/// Lights `img` in place; the air is left as it is and no matter comes out the background's colour.
pub fn shade(img: &mut Image) {
    let (w, h) = (img.w, img.h);
    if w == 0 || h == 0 {
        return;
    }
    let mut sun = vec![1.0f32; w * h];
    // Each ray from the top row and then down the right column, towards the bottom left.
    for r in 0..w + h - 1 {
        let (x0, y0) = if r < w { (r, 0) } else { (w - 1, r - w + 1) };
        let (mut tau, mut lead) = (0.0f32, true);
        for i in 0..(x0 + 1).min(h - y0) {
            let c = (y0 + i) * w + x0 - i;
            let solid = !air(&img.rgba[4 * c..4 * c + 4]);
            if lead && solid && i < WALL {
                continue;
            }
            lead = false;
            let k = if solid { K } else { 0.0 };
            sun[c] = (-(tau + 0.5 * k)).exp();
            tau += k;
        }
    }
    let lit: Vec<bool> = (0..w * h).map(|c| air(&img.rgba[4 * c..4 * c + 4])).collect();
    for y in 0..h {
        for x in 0..w {
            let c = y * w + x;
            if lit[c] {
                continue;
            }
            let mut f = AMBIENT + (1.0 - AMBIENT) * sun[c];
            if x + 1 < w && y > 0 && lit[c - w + 1] {
                f += RIM * sun[c];
            }
            let px = &mut img.rgba[4 * c..4 * c + 3];
            for v in px.iter_mut() {
                *v = (f32::from(*v) * f + 0.5).min(255.0) as u8;
            }
            if *px == BACKGROUND {
                px[0] += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_shadows_below_left_and_air_is_untouched() {
        let mut img = Image::new(40, 40);
        let grey = [150u8, 150, 150, 255];
        // A block in the middle and a floor along the bottom.
        for y in 0..40 {
            for x in 0..40 {
                if (15..25).contains(&x) && (10..20).contains(&y) || y >= 36 {
                    img.rgba[4 * (y * 40 + x)..4 * (y * 40 + x) + 4].copy_from_slice(&grey);
                }
            }
        }
        let before = img.rgba.clone();
        shade(&mut img);
        let at = |x: usize, y: usize| img.rgba[4 * (y * 40 + x)];
        // Air as it was.
        assert_eq!(&img.rgba[0..4], &before[0..4]);
        // The floor in the block's shadow (down and left of it) is darker than the floor in the open.
        assert!(at(4, 36) < at(35, 36), "{} {}", at(4, 36), at(35, 36));
        // Deep in the block it never drops below the ambient floor.
        assert!(f32::from(at(16, 19)) >= 150.0 * AMBIENT - 1.0);
    }
}
