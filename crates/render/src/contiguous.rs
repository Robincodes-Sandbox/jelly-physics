//! Contiguous matter (ADR 0073, pixel-game-4#46), as `view.wgsl`'s `seal` and `grain_drawn`: an empty pixel inside
//! a grain bed takes its nearest grain's colour, and one inside the liquid's body is liquid, so the background does
//! not show through the gaps between particles. Enclosed: looking left, right, down and up, each way meets matter
//! within `REACH` pixels. Rows count up from the bottom, as the renderer's.

pub const REACH: usize = 4;
/// How far a grain bed's empty pixel looks (`REACH_GRAIN`): a vertical void of six leaves two black at its ends at 4.
pub const REACH_GRAIN: usize = 7;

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
    /// Per particle: holds a liquid in its pores.
    pub held: &'a [bool],
}

/// As `view.wgsl`'s: a grain moving faster than this is in flight.
pub const FALL_M_S: f32 = 0.5;

/// What the way (dx, dy) from pixel i meets first, and how far. `wet` is the liquid as this pass reads it; with
/// `still_only` a grain in flight closes nothing (`seal`: a stream poured through spray would fill with liquid).
fn meets(f: &Field, i: usize, (dx, dy): (i64, i64), wet: &impl Fn(usize) -> bool, still_only: bool, reach: usize) -> (Met, usize) {
    let (w, h, wall, grain) = (f.w, f.h, f.wall, f.grain);
    let (x, y) = (i % w, i / w);
    for k in 1..=reach as i64 {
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
pub const SEAM: usize = 3;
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
            // Both answers need matter below and above, so open air stops at the first way that meets nothing.
            let d = meets(f, i, (0, -1), &wet, true, REACH);
            if d.0 == Met::Nothing {
                continue;
            }
            let u = meets(f, i, (0, 1), &wet, true, REACH);
            if u.0 == Met::Nothing {
                continue;
            }
            let [l, r] = [(-1, 0), (1, 0)].map(|way| meets(f, i, way, &wet, true, REACH));
            let all = [l, r].iter().all(|m| m.0 != Met::Nothing);
            let wet_all = [l, r, d, u].iter().any(|m| m.0 == Met::Wet);
            let wet_du = d.0 == Met::Wet || u.0 == Met::Wet;
            out[i] = (all && wet_all) || (seam(d, u) && wet_du);
        }
    }
    out
}

/// What pixel i is drawn as beyond its own particles.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fill {
    None,
    /// A grain, its particle index plus one.
    Grain(usize),
    /// The colour of this liquid pixel.
    Liquid(usize),
}

/// As `view.wgsl`'s `filled` (ADR 0073, amended for pixel-game-4#49): its own grain, or for an empty pixel that is not
/// the liquid's body, enclosed (each way meets a grain, the liquid or a wall) or in a seam, the nearest grain or liquid
/// pixel met, ties to the liquid, then below, left, right, up; in a seam alone only below and above count. Never
/// between a moving grain and a resting one by a seam alone.
pub fn filled(f: &Field, i: usize, liquid: &[bool]) -> Fill {
    let grain = f.grain;
    if grain[i] != 0 {
        return Fill::Grain(grain[i]);
    }
    if f.wall[i] {
        return Fill::None;
    }
    if liquid[i] {
        return match pore(f, i, liquid) {
            0 => Fill::None,
            g => Fill::Grain(g),
        };
    }
    let wet = |d: usize| liquid[d] && grain[d] == 0;
    let look = |way| meets(f, i, way, &wet, false, REACH_GRAIN);
    let dn = look((0, -1));
    if dn.0 == Met::Nothing {
        return Fill::None;
    }
    let up = look((0, 1));
    if up.0 == Met::Nothing {
        return Fill::None;
    }
    let hits = [dn, look((-1, 0)), look((1, 0)), up];
    let all = hits.iter().all(|m| m.0 != Met::Nothing);
    if !all && !seam(dn, up) {
        return Fill::None;
    }
    let (w, (x, y)) = (f.w as i64, ((i % f.w) as i64, (i / f.w) as i64));
    let (mut best, mut near) = (Fill::None, usize::MAX);
    let (mut falls, mut rests) = (false, false);
    for (n, (&(m, k), (dx, dy))) in hits.iter().zip([(0, -1), (-1, 0), (1, 0), (0, 1)]).enumerate() {
        if !all && n != 0 && n != 3 {
            continue;
        }
        let this = match m {
            Met::Grain(g) => {
                if f.moving[g - 1] {
                    falls = true;
                } else {
                    rests = true;
                }
                Fill::Grain(g)
            }
            Met::Wet => Fill::Liquid(((y + dy * k as i64) * w + x + dx * k as i64) as usize),
            Met::Nothing | Met::Wall => continue,
        };
        let wet_tie = k == near && matches!(this, Fill::Liquid(_)) && !matches!(best, Fill::Liquid(_));
        if k < near || wet_tie {
            (best, near) = (this, k);
        }
    }
    if falls && rests && !all {
        return Fill::None;
    }
    // The liquid met is in a bed's pores: the empty pixel takes the grain that pixel is drawn as.
    if let Fill::Liquid(d) = best {
        let g = pore(f, d, liquid);
        if g != 0 {
            return Fill::Grain(g);
        }
    }
    best
}

/// As `view.wgsl`'s `pore` (pixel-game-4#216): a pixel of the liquid's body with no grain on it, where every way meets
/// a wall or a grain at rest within `REACH_GRAIN`, past the liquid and empty pixels, at least one a grain, is water in a
/// bed's pores, drawn as the nearest grain met (ties below, left, right, up) when that grain holds a liquid. Its
/// particle index plus one, or 0.
pub fn pore(f: &Field, i: usize, liquid: &[bool]) -> usize {
    if !liquid[i] || f.wall[i] || f.grain[i] != 0 {
        return 0;
    }
    let mut best = (0, usize::MAX);
    for way in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
        let (m, k) = meets(f, i, way, &|_| false, true, REACH_GRAIN);
        if m == Met::Nothing {
            return 0;
        }
        if let Met::Grain(g) = m
            && k < best.1
        {
            best = (g, k);
        }
    }
    if best.0 != 0 && f.held[best.0 - 1] { best.0 } else { 0 }
}

/// As `view.wgsl`'s `splat_near`: the liquid material splatted within 2 pixels of (x, y), nearest ring first, in the
/// shader's order, or 0.
pub fn splat_near(w: usize, h: usize, x: usize, y: usize, mat: &[u16]) -> u16 {
    for r in 1..=REACH as i64 + 1 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let (a, b) = (x as i64 + dx, y as i64 + dy);
                if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 {
                    continue;
                }
                let m = mat[b as usize * w + a as usize];
                if m != 0 {
                    return m;
                }
            }
        }
    }
    0
}

/// As `view.wgsl`'s `trough` (pixel-game-4#216): a dip in the liquid's surface no wider than twice `TROUGH_REACH` is
/// lit from the lower of its rims. `tops` is each column's highest liquid row plus one (0 for none); the depth column
/// `x` starts with, at most `TROUGH_MAX`.
pub const TROUGH_REACH: usize = 7;
pub const TROUGH_MAX: usize = 14;
pub fn trough(tops: &[usize], x: usize) -> usize {
    let own = tops[x];
    if own == 0 {
        return 0;
    }
    let l = (1..=TROUGH_REACH).filter_map(|d| x.checked_sub(d)).map(|i| tops[i]).max().unwrap_or(0);
    let r = (1..=TROUGH_REACH).map(|d| x + d).filter(|&i| i < tops.len()).map(|i| tops[i]).max().unwrap_or(0);
    l.min(r).saturating_sub(own).min(TROUGH_MAX)
}
