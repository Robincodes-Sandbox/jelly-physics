//! The shapes aabench measures, in world pixels (y up from the view's floor of the world, not the view): what is
//! truly inside, the signed distance to the true edge (negative inside), and where the edge is measured.

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Drawn concrete, pixels whose centre is inside the circle.
    Disc { cx: f32, cy: f32, r: f32 },
    /// Drawn concrete between x0 and x1 above yb, under the line from (x0, y0) at `deg` degrees; measured along the
    /// line only, 4 px clear of the sides.
    Slope { x0: f32, x1: f32, yb: f32, y0: f32, deg: f32 },
    /// Water particles settled across the tank; measured on the middle 60 % of its flat top.
    Pool { x0: f32, x1: f32, level: f32 },
    /// Water particles on a rotated lattice, one per square pixel, inside the circle of their area.
    Blob { cx: f32, cy: f32, r: f32 },
}

impl Shape {
    pub fn name(&self) -> String {
        match self {
            Shape::Disc { .. } => "disc".into(),
            Shape::Slope { deg, .. } => format!("{deg:.0}deg"),
            Shape::Pool { .. } => "pool".into(),
            Shape::Blob { .. } => "blob".into(),
        }
    }

    fn line(x0: f32, y0: f32, deg: f32, x: f32) -> f32 {
        y0 + deg.to_radians().tan() * (x - x0)
    }

    pub fn inside(&self, x: f32, y: f32) -> bool {
        self.dist(x, y) < 0.0
            && match *self {
                Shape::Slope { x0, x1, yb, .. } => x >= x0 && x < x1 && y >= yb,
                _ => true,
            }
    }

    /// Signed distance to the measured edge, world pixels.
    pub fn dist(&self, x: f32, y: f32) -> f32 {
        match *self {
            Shape::Disc { cx, cy, r } | Shape::Blob { cx, cy, r } => ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r,
            Shape::Slope { x0, y0, deg, .. } => (y - Shape::line(x0, y0, deg, x)) * deg.to_radians().cos(),
            Shape::Pool { level, .. } => y - level,
        }
    }

    /// Whether the edge at (x, y) is one this shape measures.
    pub fn measured(&self, x: f32, y: f32) -> bool {
        match *self {
            Shape::Slope { x0, x1, yb, .. } => x >= x0 + 4.0 && x <= x1 - 4.0 && y > yb + 4.0,
            Shape::Pool { x0, x1, .. } => {
                let w = x1 - x0;
                x >= x0 + 0.2 * w && x <= x1 - 0.2 * w
            }
            _ => true,
        }
    }

    /// The bounding box in world pixels, a margin of 4 included: (x0, y0, x1, y1).
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        match *self {
            Shape::Disc { cx, cy, r } | Shape::Blob { cx, cy, r } => (cx - r - 4.0, cy - r - 4.0, cx + r + 4.0, cy + r + 4.0),
            Shape::Slope { x0, x1, yb, y0, deg } => (x0, yb, x1, Shape::line(x0, y0, deg, x1) + 4.0),
            Shape::Pool { x0, x1, level } => (x0, level - 6.0, x1, level + 6.0),
        }
    }

    /// The drawn pixels of a concrete shape: (x0, x1, y) runs, a pixel in when its centre is inside.
    pub fn runs(&self) -> Vec<(i32, i32, i32)> {
        let (bx0, by0, bx1, by1) = self.bounds();
        let mut out = Vec::new();
        for y in by0.floor() as i32..=by1.ceil() as i32 {
            let mut run: Option<i32> = None;
            for x in bx0.floor() as i32..=bx1.ceil() as i32 + 1 {
                let i = self.inside(x as f32 + 0.5, y as f32 + 0.5);
                match (i, run) {
                    (true, None) => run = Some(x),
                    (false, Some(a)) => {
                        out.push((a, x, y));
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        out
    }
}

/// Positions, world pixels, of `Blob` water particles: a lattice of unit cells turned 0.3 rad and offset, so no
/// particle lines up with the pixels, inside radius r of (cx, cy). The true radius is the one their area gives.
pub fn blob(cx: f32, cy: f32, r: f32) -> (Vec<(f32, f32)>, Shape) {
    let (s, c) = 0.3f32.sin_cos();
    let n = r.ceil() as i32 + 2;
    let mut out = Vec::new();
    for v in -n..=n {
        for u in -n..=n {
            let (a, b) = (u as f32 + 0.31, v as f32 + 0.17);
            let (x, y) = (c * a - s * b, s * a + c * b);
            if x * x + y * y < r * r {
                out.push((cx + x, cy + y));
            }
        }
    }
    let rt = (out.len() as f32 / std::f32::consts::PI).sqrt();
    (out, Shape::Blob { cx, cy, r: rt })
}
