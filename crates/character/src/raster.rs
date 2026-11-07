//! The silhouette (ADR 0065): each segment a round cone (two circles and their tangents), joined by a polynomial
//! smooth minimum, sampled at pixel centres on the world grid into a palette-indexed mask. The far side's limbs are
//! their own layer behind the body; a rim marks body pixels open towards the light; one pixel is the eye.

use crate::Character;
use crate::skeleton::{Pose2, Side};
use jp_base::dmath::sqrt;

/// The mask's ceiling on each side, px: 2.4 m at 1.5 cm, 4.8 m at 3 cm. A pose bigger than this is clipped and flagged.
pub const MASK_MAX_PX: i32 = 160;

/// The mask's palette indices.
pub mod code {
    pub const EMPTY: u8 = 0;
    pub const BODY: u8 = 1;
    pub const FAR: u8 = 2;
    pub const RIM: u8 = 3;
    pub const EYE: u8 = 4;
}

/// A round cone from `a` (radius `ra`) to `b` (radius `rb`), m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub ra: f32,
    pub rb: f32,
    /// Drawn behind the body, as the far side.
    pub far: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    /// The world pixel of cell (0, 0), the bottom left.
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    /// Row by row from the bottom, `w` a row; [`code`]s.
    pub cells: Vec<u8>,
    /// The shape was larger than [`MASK_MAX_PX`] and has been cut to it about its middle.
    pub clipped: bool,
}

impl Mask {
    /// The code at cell (x, y), EMPTY outside.
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { code::EMPTY } else { self.cells[(y * self.w + x) as usize] }
    }

    pub fn count(&self, c: u8) -> usize {
        self.cells.iter().filter(|&&v| v == c).count()
    }

    /// Cells drawn, any code but EMPTY.
    pub fn filled(&self) -> usize {
        self.cells.iter().filter(|&&v| v != code::EMPTY).count()
    }

    /// The rows from the lowest drawn to the highest, inclusive; 0 when empty.
    pub fn height_px(&self) -> i32 {
        let rows: Vec<i32> = (0..self.h).filter(|&y| (0..self.w).any(|x| self.at(x, y) != code::EMPTY)).collect();
        match (rows.first(), rows.last()) {
            (Some(lo), Some(hi)) => hi - lo + 1,
            _ => 0,
        }
    }
}

/// Signed distance from `p` to a round cone (Quilez, "2D distance functions", uneven capsule), m.
pub fn cone_sdf(p: [f32; 2], c: &Cone) -> f32 {
    let (px, py) = (p[0] - c.a[0], p[1] - c.a[1]);
    let (bx, by) = (c.b[0] - c.a[0], c.b[1] - c.a[1]);
    let h = bx * bx + by * by;
    if h <= 0.0 {
        return sqrt(px * px + py * py) - c.ra.max(c.rb);
    }
    let qx = ((px * by - py * bx) / h).abs();
    let qy = (px * bx + py * by) / h;
    let b = c.ra - c.rb;
    let cx = sqrt((h - b * b).max(0.0));
    let k = cx * qy - b * qx;
    let m = cx * qx + b * qy;
    let n = qx * qx + qy * qy;
    if k < 0.0 {
        sqrt(h * n) - c.ra
    } else if k > cx {
        sqrt(h * (n + 1.0 - 2.0 * qy)) - c.rb
    } else {
        m - c.ra
    }
}

/// The polynomial smooth minimum over `k` (Quilez); a plain minimum at k = 0.
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The cones drawn on the world grid of `pixel_m`, layered and blended over `blend_m`, with a rim where the step
/// `light` from a drawn cell is empty. Refuses a non-finite cone or pixel size.
pub fn fill(cones: &[Cone], pixel_m: f32, blend_m: f32, light: [i32; 2]) -> Result<Mask, String> {
    let ok = |v: f32| v.is_finite();
    if !(ok(pixel_m) && pixel_m > 0.0 && ok(blend_m)) || !cones.iter().all(|c| [c.a[0], c.a[1], c.b[0], c.b[1], c.ra, c.rb].into_iter().all(ok)) {
        return Err("raster: a pose, radius or pixel size is not finite".into());
    }
    let pad = blend_m.max(0.0);
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for c in cones {
        let r = c.ra.max(c.rb) + pad;
        for d in 0..2 {
            lo[d] = lo[d].min(c.a[d].min(c.b[d]) - r);
            hi[d] = hi[d].max(c.a[d].max(c.b[d]) + r);
        }
    }
    if cones.is_empty() {
        return Ok(Mask { x0: 0, y0: 0, w: 0, h: 0, cells: Vec::new(), clipped: false });
    }
    let mut clipped = false;
    let mut span = |lo: f32, hi: f32| -> (i32, i32) {
        // f32 to i32 saturates, so a figure far off still gives a bounded range
        let (a, b) = ((lo / pixel_m).floor() as i32, (hi / pixel_m).ceil() as i32);
        let n = b.saturating_sub(a);
        if n > MASK_MAX_PX {
            clipped = true;
            (a.saturating_add((n - MASK_MAX_PX) / 2), MASK_MAX_PX)
        } else {
            (a, n.max(0))
        }
    };
    let (x0, w) = span(lo[0], hi[0]);
    let (y0, h) = span(lo[1], hi[1]);
    let mut cells = vec![code::EMPTY; (w * h) as usize];
    for j in 0..h {
        for i in 0..w {
            let p = [(x0 as f32 + i as f32 + 0.5) * pixel_m, (y0 as f32 + j as f32 + 0.5) * pixel_m];
            let (mut body, mut far) = (f32::INFINITY, f32::INFINITY);
            for c in cones {
                let d = cone_sdf(p, c);
                if c.far { far = smin(far, d, blend_m) } else { body = smin(body, d, blend_m) }
            }
            cells[(j * w + i) as usize] = if body <= 0.0 {
                code::BODY
            } else if far <= 0.0 {
                code::FAR
            } else {
                code::EMPTY
            };
        }
    }
    let mut mask = Mask { x0, y0, w, h, cells, clipped };
    let lit: Vec<usize> = (0..h)
        .flat_map(|j| (0..w).map(move |i| (i, j)))
        .filter(|&(i, j)| mask.at(i, j) != code::EMPTY && mask.at(i + light[0], j + light[1]) == code::EMPTY)
        .map(|(i, j)| (j * w + i) as usize)
        .collect();
    for k in lit {
        mask.cells[k] = code::RIM;
    }
    Ok(mask)
}

/// The figure in `poses` (world, already mirrored when it faces -x) on the grid of `pixel_m`; `facing` +1 or -1 puts
/// the eye on the right side of the head.
pub fn raster(ch: &Character, poses: &[Pose2], facing: f32, pixel_m: f32) -> Result<Mask, String> {
    raster_at_least(ch, poses, facing, pixel_m, 0.0)
}

/// As [`raster`], every cone at least `min_radius_m` round: a limb thinner than about half a pixel covers no pixel
/// centre and is not drawn at all, so a small figure draws its limbs a pixel across.
pub fn raster_at_least(ch: &Character, poses: &[Pose2], facing: f32, pixel_m: f32, min_radius_m: f32) -> Result<Mask, String> {
    let sk = &ch.skeleton;
    let floor = if min_radius_m.is_finite() { min_radius_m.max(0.0) } else { 0.0 };
    if poses.len() != sk.segments.len() || !poses.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.a.is_finite()) {
        return Err("raster: the pose has the wrong length or is not finite".into());
    }
    let cones: Vec<Cone> = (0..poses.len())
        .map(|i| {
            let (a, ra, b, rb) = sk.circles(i, &poses[i]);
            Cone { a, b, ra: ra.max(floor), rb: rb.max(floor), far: sk.segments[i].side == Side::Far }
        })
        .collect();
    let mut mask = fill(&cones, pixel_m, ch.silhouette.blend_m, ch.silhouette.light)?;
    if let Some(e) = sk.index(&ch.eye.segment) {
        let p = poses[e];
        let d = p.dir();
        let f = if facing < 0.0 { -1.0 } else { 1.0 };
        let [x, y] = p.along(ch.eye.along_m);
        let (ex, ey) = (x + f * ch.eye.forward_m * d[1], y - f * ch.eye.forward_m * d[0]);
        let (i, j) = ((ex / pixel_m).floor() as i32 - mask.x0, (ey / pixel_m).floor() as i32 - mask.y0);
        if matches!(mask.at(i, j), code::BODY | code::RIM) {
            mask.cells[(j * mask.w + i) as usize] = code::EYE;
        }
    }
    Ok(mask)
}
