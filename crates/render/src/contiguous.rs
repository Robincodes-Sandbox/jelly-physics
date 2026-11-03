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
    /// Per particle: moving faster than `FALL_M_S`.
    pub moving: &'a [bool],
}

/// As `view.wgsl`'s: a grain moving faster than this is in flight.
pub const FALL_M_S: f32 = 0.5;

/// What the way (dx, dy) from pixel i meets first, and how far. `wet` is the liquid as this pass reads it; with
/// `still_only` a grain in flight closes nothing (`seal`: a stream poured through spray would fill with liquid).
fn meets(f: &Field, i: usize, (dx, dy): (i64, i64), wet: &dyn Fn(usize) -> bool, still_only: bool) -> (Met, usize) {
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
            if still_only && f.moving[grain[d] - 1] {
                return (Met::Nothing, 0);
            }
            return (Met::Grain(grain[d]), k as usize);
        }
    }
    (Met::Nothing, 0)
}

/// A seam: below and above both meet matter with at most `SEAM` pixels between, so a pixel-high gap along a bed's top
/// under water, or between two rows of grains, closes however long it runs.
pub const SEAM: usize = 2;
fn seam(d: (Met, usize), u: (Met, usize)) -> bool {
    d.0 != Met::Nothing && u.0 != Met::Nothing && d.1 + u.1 <= SEAM + 1
}

/// The liquid's body: every dense pixel, and an empty one enclosed with the liquid among what it meets, or in a seam
/// with the liquid above or below.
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
            let [l, r, d, u] = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|way| meets(f, i, way, &wet, true));
            let all = [l, r, d, u].iter().all(|m| m.0 != Met::Nothing);
            let wet_all = [l, r, d, u].iter().any(|m| m.0 == Met::Wet);
            let wet_du = d.0 == Met::Wet || u.0 == Met::Wet;
            out[i] = (all && wet_all) || (seam(d, u) && wet_du);
        }
    }
    out
}

/// The grain drawn at pixel i, as its particle index plus one, or 0: its own, or the nearest met when none of the
/// ways meets the liquid's body and the pixel is enclosed with two ways at least meeting grains, or in a seam with a
/// grain above or below, and the grains met are all moving or all not (ways looked along below first, then left,
/// right, up).
pub fn grain_drawn(f: &Field, i: usize, liquid: &[bool]) -> usize {
    let grain = f.grain;
    if grain[i] != 0 || f.wall[i] {
        return grain[i];
    }
    let wet = |d: usize| liquid[d] && grain[d] == 0;
    let (mut best, mut near, mut grains) = (0, usize::MAX, 0);
    let (mut falls, mut rests) = (false, false);
    let hits = [(0, -1), (-1, 0), (1, 0), (0, 1)].map(|way| meets(f, i, way, &wet, false));
    for &(m, k) in &hits {
        match m {
            Met::Wet => return 0,
            Met::Grain(g) => {
                grains += 1;
                if f.moving[g - 1] {
                    falls = true;
                } else {
                    rests = true;
                }
                if k < near {
                    near = k;
                    best = g;
                }
            }
            Met::Nothing | Met::Wall => {}
        }
    }
    // Never between a moving grain and one at rest, where a stream or a splash meets its heap.
    if falls && rests {
        return 0;
    }
    let all = hits.iter().all(|m| m.0 != Met::Nothing);
    let du_grain = matches!(hits[0].0, Met::Grain(_)) || matches!(hits[3].0, Met::Grain(_));
    if (all && grains >= 2) || (seam(hits[0], hits[3]) && du_grain) { best } else { 0 }
}
