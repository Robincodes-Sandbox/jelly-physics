//! Contiguous matter (ADR 0073, pixel-game-4#46), as `view.wgsl`'s `seal` and `grain_drawn`: an empty pixel inside
//! a grain bed takes its nearest grain's colour, and one inside the liquid's body is liquid, so the background does
//! not show through the gaps between particles. Enclosed: looking left, right, down and up, each way meets matter
//! within `REACH` pixels. Rows count up from the bottom, as the renderer's.

pub const REACH: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum Met {
    Nothing,
    Wall,
    Grain(usize),
    Wet,
}

/// The view's fixed pixels and each pixel's grain (particle index plus one, 0 for none).
pub struct Field<'a> {
    pub w: usize,
    pub h: usize,
    pub wall: &'a [bool],
    pub grain: &'a [usize],
}

/// What the way (dx, dy) from pixel i meets first, and how far. `wet` is the liquid as this pass reads it.
fn meets(f: &Field, i: usize, (dx, dy): (i64, i64), wet: &dyn Fn(usize) -> bool) -> (Met, usize) {
    let (w, h, wall, grain) = (f.w, f.h, f.wall, f.grain);
    let (x, y) = (i % w, i / w);
    for k in 1..=REACH as i64 {
        let (a, b) = (x as i64 + dx * k, y as i64 + dy * k);
        if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 {
            return (Met::Nothing, 0);
        }
        let d = b as usize * w + a as usize;
        if wall[d] {
            return (Met::Wall, k as usize);
        }
        if wet(d) {
            return (Met::Wet, k as usize);
        }
        if grain[d] != 0 {
            return (Met::Grain(grain[d]), k as usize);
        }
    }
    (Met::Nothing, 0)
}

/// The liquid's body: every dense pixel, and an empty one enclosed with the liquid among what it meets.
pub fn seal(f: &Field, dense: &[bool]) -> Vec<bool> {
    let (w, h, wall, grain) = (f.w, f.h, f.wall, f.grain);
    let wet = |d: usize| dense[d];
    let mut out = dense.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if dense[i] || wall[i] || grain[i] != 0 {
                continue;
            }
            let mut any_wet = false;
            let mut all = true;
            for way in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                match meets(f, i, way, &wet).0 {
                    Met::Nothing => {
                        all = false;
                        break;
                    }
                    Met::Wet => any_wet = true,
                    _ => {}
                }
            }
            out[i] = all && any_wet;
        }
    }
    out
}

/// The grain drawn at pixel i, as its particle index plus one, or 0: its own, or the nearest met when the pixel is
/// enclosed with two ways at least meeting grains and none the liquid's body (below first, then left, right, up).
pub fn grain_drawn(f: &Field, i: usize, liquid: &[bool]) -> usize {
    let grain = f.grain;
    if grain[i] != 0 || f.wall[i] {
        return grain[i];
    }
    let wet = |d: usize| liquid[d] && grain[d] == 0;
    let (mut best, mut near, mut grains) = (0, usize::MAX, 0);
    for way in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
        match meets(f, i, way, &wet) {
            (Met::Nothing, _) | (Met::Wet, _) => return 0,
            (Met::Grain(g), k) => {
                grains += 1;
                if k < near {
                    near = k;
                    best = g;
                }
            }
            (Met::Wall, _) => {}
        }
    }
    if grains >= 2 { best } else { 0 }
}
