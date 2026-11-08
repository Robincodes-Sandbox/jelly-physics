//! How the tick's edit rects overlap (pixel-game-4#315): for each impulse rect, the pixels an earlier rect of the same
//! tick also covers. Before #315 `leave_count` applied only the first rect holding a particle, so those pixels lost the
//! impulse; since, every rect applies and this is the reading of how much matter takes more than one. Read before the
//! tick that carries them.

use super::Live;

/// The overlap among one tick's edit rects, as pixels times speeds: a pixel's grain is `rho s^3` kg, so these times
/// that are momenta, N s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EditOverlap {
    /// Impulse rects this tick.
    pub impulses: u32,
    /// Those with a pixel some earlier rect covers.
    pub overlapping: u32,
    /// The impulse rects' pixels times their change of speed, px m/s.
    pub px_dv: f32,
    /// The part of `px_dv` on pixels an earlier rect covers, of any kind: lost before #315.
    pub overlap_px_dv: f32,
    /// The part of `overlap_px_dv` under an earlier impulse rect alone (two reactions over one patch).
    pub under_impulse_px_dv: f32,
}

impl Live {
    /// The overlap among the edit rects queued for the next tick.
    pub fn edit_overlap(&self) -> EditOverlap {
        overlap(&self.erase, self.matter.p.s)
    }
}

/// Rects in metres on `s` m pixels, each with its kick word (z 3 an impulse), in the order the shader takes them; a
/// pixel is in a rect when its centre is, as a particle there is.
fn overlap(rects: &[([f32; 4], [f32; 4])], s: f32) -> EditOverlap {
    let px = |r: &[f32; 4]| r.map(|m| (m / s).round() as i64);
    let rp: Vec<[i64; 4]> = rects.iter().map(|(r, _)| px(r)).collect();
    let mut out = EditOverlap::default();
    for (j, (_, k)) in rects.iter().enumerate() {
        if k[2] != 3.0 {
            continue;
        }
        let dv = k[0].hypot(k[1]);
        let r = rp[j];
        let area = (r[2] - r[0]).max(0) * (r[3] - r[1]).max(0);
        out.impulses += 1;
        out.px_dv += area as f32 * dv;
        let (mut any, mut imp) = (0i64, 0i64);
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                let held = |i: &usize| rp[*i][0] <= x && x < rp[*i][2] && rp[*i][1] <= y && y < rp[*i][3];
                if (0..j).any(|i| held(&i)) {
                    any += 1;
                    if (0..j).filter(|&i| rects[i].1[2] == 3.0).any(|i| held(&i)) {
                        imp += 1;
                    }
                }
            }
        }
        out.overlapping += u32::from(any > 0);
        out.overlap_px_dv += any as f32 * dv;
        out.under_impulse_px_dv += imp as f32 * dv;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_counts_the_pixels_an_earlier_rect_covers() {
        let s = 0.5;
        let r = |x0: f32, x1: f32| [x0 * s, 0.0, x1 * s, 2.0 * s];
        let rects = vec![
            (r(0.0, 4.0), [1.0, 0.0, 3.0, 0.0]),
            (r(2.0, 6.0), [0.0, 2.0, 3.0, 0.0]),
            (r(10.0, 12.0), [0.0, 0.0, 2.0, 1.0]),
            (r(11.0, 13.0), [3.0, 4.0, 3.0, 0.0]),
        ];
        let o = overlap(&rects, s);
        assert_eq!((o.impulses, o.overlapping), (3, 2));
        assert_eq!(o.px_dv, 8.0 + 16.0 + 20.0);
        // The second over the first's last two columns (4 px at 2 m/s), the fourth's first column under the stain.
        assert_eq!(o.overlap_px_dv, 8.0 + 10.0);
        assert_eq!(o.under_impulse_px_dv, 8.0);
    }
}
