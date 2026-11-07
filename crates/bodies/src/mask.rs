//! A body's pixels and what follows from them: mass, centre and inertia exactly (brief 5.5), and the rectangles its
//! contact shape is made of.

use jp_materials::{MaterialId, Table};

/// Pixels x0..x1, y0..y1, end exclusive, y up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// A body's pixels in its own frame: row 0 is the bottom, the frame's origin the bottom-left corner of pixel (0, 0).
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    /// 0 is empty.
    pub material: Vec<u16>,
    pub seed: Vec<u8>,
    /// Explicit represented mass, micrograms per cell. None preserves the original cube-volume convention.
    pub units: Option<Vec<u64>>,
}

/// Mass in kg, centre of mass in metres from the frame origin, moment of inertia about the centre in kg m^2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProps {
    pub mass_kg: f64,
    pub com_m: [f64; 2],
    pub inertia_kg_m2: f64,
}

impl Mask {
    pub fn filled(w: i32, h: i32, material: MaterialId, seed: impl Fn(i32, i32) -> u8) -> Mask {
        let n = (w.max(0) * h.max(0)) as usize;
        let mut m = Mask { w, h, material: vec![material.0; n], seed: vec![0; n], units: None };
        for y in 0..h {
            for x in 0..w {
                m.seed[(y * w + x) as usize] = seed(x, y);
            }
        }
        m
    }

    pub fn at(&self, x: i32, y: i32) -> u16 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.material[(y * self.w + x) as usize] }
    }

    pub fn pixels(&self) -> usize {
        self.material.iter().filter(|m| **m != 0).count()
    }

    /// Each pixel is a cube of side s: mass rho s^3, and its own inertia about its centre m s^2 / 6.
    pub fn mass(&self, table: &Table, s: f64) -> MassProps {
        let (mut m, mut mx, mut my) = (0.0f64, 0.0f64, 0.0f64);
        let each = |x: i32, y: i32| {
            let id = self.at(x, y);
            if id == 0 {
                return 0.0;
            }
            self.units.as_ref().map_or_else(
                || table.get(MaterialId(id)).map_or(0.0, |t| f64::from(t.density_kg_m3) * s * s * s),
                |u| u[(y * self.w + x) as usize] as f64 * super::KG_PER_UNIT,
            )
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let mi = each(x, y);
                m += mi;
                mx += mi * (f64::from(x) + 0.5) * s;
                my += mi * (f64::from(y) + 0.5) * s;
            }
        }
        if m <= 0.0 {
            return MassProps { mass_kg: 0.0, com_m: [0.0, 0.0], inertia_kg_m2: 0.0 };
        }
        let com = [mx / m, my / m];
        let mut i = 0.0f64;
        for y in 0..self.h {
            for x in 0..self.w {
                let mi = each(x, y);
                let (dx, dy) = ((f64::from(x) + 0.5) * s - com[0], (f64::from(y) + 0.5) * s - com[1]);
                i += mi * (dx * dx + dy * dy + s * s / 6.0);
            }
        }
        // A mask with units weighs its units exactly (the ledger's, ADR 0096), not their sum in floating point.
        let mass_kg = self.units.as_ref().map_or(m, |u| u.iter().sum::<u64>() as f64 * super::KG_PER_UNIT);
        MassProps { mass_kg, com_m: com, inertia_kg_m2: i }
    }
}

/// Covers the pixels where `inside` holds with rectangles: maximal runs along each row, a run merged into the
/// rectangle below when its ends match. Runs are maximal, so no top or bottom face has a seam inside it, and a body
/// sliding along a flat face meets no internal corner.
pub fn rects(x0: i32, y0: i32, x1: i32, y1: i32, inside: impl Fn(i32, i32) -> bool) -> Vec<Rect> {
    let mut done = Vec::new();
    let mut open: Vec<Rect> = Vec::new();
    for y in y0..y1 {
        let mut runs = Vec::new();
        let mut x = x0;
        while x < x1 {
            if inside(x, y) {
                let a = x;
                while x < x1 && inside(x, y) {
                    x += 1;
                }
                runs.push((a, x));
            } else {
                x += 1;
            }
        }
        let mut next = Vec::with_capacity(runs.len());
        for (a, b) in runs {
            match open.iter().position(|r| r.x0 == a && r.x1 == b) {
                Some(i) => {
                    let mut r = open.swap_remove(i);
                    r.y1 = y + 1;
                    next.push(r);
                }
                None => next.push(Rect { x0: a, y0: y, x1: b, y1: y + 1 }),
            }
        }
        done.append(&mut open);
        open = next;
    }
    done.append(&mut open);
    done.sort_by_key(|r| (r.y0, r.x0));
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_is_one_rectangle_and_an_l_is_two() {
        assert_eq!(rects(0, 0, 4, 4, |_, _| true), vec![Rect { x0: 0, y0: 0, x1: 4, y1: 4 }]);
        let l = rects(0, 0, 4, 4, |x, y| y < 1 || x < 1);
        assert_eq!(l, vec![Rect { x0: 0, y0: 0, x1: 4, y1: 1 }, Rect { x0: 0, y0: 1, x1: 1, y1: 4 }]);
        let covered: i32 = l.iter().map(|r| (r.x1 - r.x0) * (r.y1 - r.y0)).sum();
        assert_eq!(covered, 7);
    }

    #[test]
    fn mass_of_a_uniform_square_matches_the_formula() {
        let t = Table::builtin().unwrap();
        let rock = t.id("rock").unwrap();
        let s = 0.015;
        let m = Mask::filled(4, 4, rock, |_, _| 0).mass(&t, s);
        let side = 4.0 * s;
        let mass = f64::from(t.get(rock).unwrap().density_kg_m3) * side * side * s;
        assert!((m.mass_kg - mass).abs() < 1e-12 * mass);
        assert!((m.com_m[0] - side / 2.0).abs() < 1e-12 && (m.com_m[1] - side / 2.0).abs() < 1e-12);
        // A uniform square plate about its centre: m (a^2 + a^2) / 12.
        assert!((m.inertia_kg_m2 - mass * side * side / 6.0).abs() < 1e-9 * m.inertia_kg_m2);
    }
}
