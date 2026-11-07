//! Simulation detail that follows the view (pixel-game-4#268, ADR 0108 draft), stage 1: the exact handover.
//!
//! One world in metres at every zoom. Matter is held in parcels: a parcel is one material in one aligned block of
//! 2^level by 2^level pixels, and carries integers only, so a handover between levels moves every conserved quantity
//! exactly: `units` (pixels of that material: mass), momentum (units times m/s in 1/`FX`), heat (units times J/kg in
//! 1/`HX`; a parcel is one material, so this is its enthalpy to the material's kilograms per pixel), moisture (1/1024
//! of a pixel of water) and the first moment (units times pixels in 1/`FX`: the centre of mass). Coarsening sums four
//! children; refining shares a parent out by units with the remainders placed deterministically, then adds the
//! sub-block offsets and the APIC gradient's momentum in diagonal pairs that cancel exactly.
//!
//! The taper: the level a block wants rises continuously with its distance from the view rectangle, from a base that
//! follows the zoom, and the fractional part is dithered per block by a fixed hash, so the fine-to-coarse boundary is a
//! band of mixed blocks, never a line. A dead band (`hysteresis`) keeps a block from flickering as the view moves.
//!
//! Behind `ZoomDetail::enabled`, default off: nothing in the solver reads parcels yet. Stage 2 puts them under the GPU
//! solver's far field (docs/plans/zoom.md).

use jp_base::rng::random_u64;
use std::collections::BTreeMap;

/// Velocity and position fixed point, as the GPU scatter's.
pub const FX: i64 = 1 << 20;
/// Enthalpy fixed point: 1/16 J/kg.
pub const HX: i64 = 16;
/// The coarsest level: a 64 px block, 4096 units of one material at most.
pub const MAX_LEVEL: u8 = 6;
/// Materials one coarse block carries; a block with more stays fine (the ceiling every loop here keeps).
pub const MAX_PER_BLOCK: usize = 4;
const PURPOSE_DITHER: u32 = 0x2680;
const PURPOSE_REMAINDER: u32 = 0x2681;

/// The switch. Off by default; `level_bias` 0 means the view runs at the play pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomDetail {
    pub enabled: bool,
    /// Pixels of distance from the view that raise the wanted level by one: the taper's length.
    pub ramp_px: f32,
    /// Half the dead band, in levels.
    pub hysteresis: f32,
}

impl Default for ZoomDetail {
    fn default() -> Self {
        ZoomDetail { enabled: false, ramp_px: 48.0, hysteresis: 0.15 }
    }
}

/// The view in play pixels and the level it runs at, continuous: 0 at the play pixel, 1 at a view twice as coarse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub base_level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parcel {
    pub level: u8,
    /// The block at its level: it covers pixels [bx << level, (bx + 1) << level).
    pub bx: i32,
    pub by: i32,
    pub material: u16,
    pub units: u32,
    pub mom_x: i64,
    pub mom_y: i64,
    pub heat: i64,
    pub moisture: u64,
    pub m1x: i64,
    pub m1y: i64,
    /// The APIC velocity gradient, m/s per play pixel in 1/`FX`: [du/dx, du/dy, dv/dx, dv/dy]. Not a conserved sum;
    /// refining turns it into the children's momentum differences.
    pub grad: [i64; 4],
}

impl Parcel {
    /// One play pixel of a material, quantised once on the way in.
    pub fn pixel(x: i32, y: i32, material: u16, v_m_s: [f32; 2], enthalpy_j_kg: f32, moisture: u64) -> Parcel {
        let q = |f: f32, s: i64| (f64::from(f) * s as f64).round() as i64;
        Parcel {
            level: 0,
            bx: x,
            by: y,
            material,
            units: 1,
            mom_x: q(v_m_s[0], FX),
            mom_y: q(v_m_s[1], FX),
            heat: q(enthalpy_j_kg, HX),
            moisture,
            m1x: (i64::from(x) * 2 + 1) * FX / 2,
            m1y: (i64::from(y) * 2 + 1) * FX / 2,
            grad: [0; 4],
        }
    }

    /// The centre of mass in play pixels.
    pub fn centre_px(&self) -> (f64, f64) {
        let u = f64::from(self.units) * FX as f64;
        (self.m1x as f64 / u, self.m1y as f64 / u)
    }

    pub fn velocity_m_s(&self) -> (f64, f64) {
        let u = f64::from(self.units) * FX as f64;
        (self.mom_x as f64 / u, self.mom_y as f64 / u)
    }

    fn block_centre_px(&self) -> (f32, f32) {
        let s = (1i64 << self.level) as f32;
        ((self.bx as f32 + 0.5) * s, (self.by as f32 + 0.5) * s)
    }
}

/// The conserved sums per material, compared exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub per_material: BTreeMap<u16, [i128; 7]>,
}

pub fn totals(parcels: &[Parcel]) -> Totals {
    let mut t = Totals::default();
    for p in parcels {
        let e = t.per_material.entry(p.material).or_insert([0; 7]);
        let add = [i128::from(p.units), p.mom_x.into(), p.mom_y.into(), p.heat.into(), p.moisture.into(), p.m1x.into(), p.m1y.into()];
        for (a, b) in e.iter_mut().zip(add) {
            *a += b;
        }
    }
    t
}

/// The level a block centred at (x, y) px wants, its dither drawn from the block, so it holds still as the view moves.
/// `bias` shifts the continuous level before the dither: the dead band.
pub fn wanted_level(cfg: &ZoomDetail, view: &View, x: f32, y: f32, block: (u8, i32, i32), bias: f32) -> u8 {
    let dx = (view.x0 - x).max(x - view.x1).max(0.0);
    let dy = (view.y0 - y).max(y - view.y1).max(0.0);
    let l = (view.base_level + (dx * dx + dy * dy).sqrt() / cfg.ramp_px.max(1.0) + bias).clamp(0.0, f32::from(MAX_LEVEL));
    let (lv, bx, by) = block;
    let key = (u64::from(bx as u32) << 32) | u64::from(by as u32);
    // The threshold sits inside [h, 1 - h], so the dead band never reaches past a whole level: at a whole level every
    // block is at it, whichever way it came.
    let h = cfg.hysteresis.clamp(0.0, 0.45);
    let t = h + (1.0 - 2.0 * h) * (random_u64(0, u64::from(lv), key, PURPOSE_DITHER) >> 40) as f32 / (1u64 << 24) as f32;
    let whole = l.floor();
    let level = if l - whole > t { whole + 1.0 } else { whole };
    level.min(f32::from(MAX_LEVEL)) as u8
}

/// `value * part / whole` in integers, toward minus infinity, so the shares' remainder is exact.
fn share(value: i64, part: u32, whole: u32) -> i64 {
    (i128::from(value) * i128::from(part)).div_euclid(i128::from(whole.max(1))) as i64
}

fn first_child(p: &Parcel) -> u32 {
    let key = (u64::from(p.bx as u32) << 32) | u64::from(p.by as u32);
    (random_u64(0, u64::from(p.level), key, PURPOSE_REMAINDER) % 4) as u32
}

/// Four children of `p`, the empty ones dropped: `refine_from` with the block's own first child.
pub fn refine(p: &Parcel) -> Vec<Parcel> {
    refine_from(p, first_child(p)).0
}

/// Four children of `p`, the empty ones dropped. Units go a quarter each, the remainder to the children from `first`
/// round; every other sum is shared by units with its remainder on the last child that has any. Returns the child the
/// next parcel of the same block starts its remainder at, so the parcels of one block, refined in turn, leave their
/// children's totals within one unit of each other: a block that held at most a pixel's worth per pixel still does.
pub fn refine_from(p: &Parcel, first: u32) -> (Vec<Parcel>, u32) {
    if p.level == 0 {
        return (vec![*p], first);
    }
    let (q, r) = (p.units / 4, p.units % 4);
    let first = first % 4;
    let units: [u32; 4] = std::array::from_fn(|c| q + u32::from((c as u32 + 4 - first) % 4 < r));
    let mut kids: [Parcel; 4] = std::array::from_fn(|c| Parcel {
        level: p.level - 1,
        bx: p.bx * 2 + (c as i32 & 1),
        by: p.by * 2 + (c as i32 >> 1),
        units: units[c],
        mom_x: share(p.mom_x, units[c], p.units),
        mom_y: share(p.mom_y, units[c], p.units),
        heat: share(p.heat, units[c], p.units),
        moisture: share(p.moisture as i64, units[c], p.units) as u64,
        m1x: share(p.m1x, units[c], p.units),
        m1y: share(p.m1y, units[c], p.units),
        ..*p
    });
    let last = (0..4).rev().find(|&c| units[c] > 0).unwrap_or(0);
    let sum = |f: fn(&Parcel) -> i64| kids.iter().map(f).sum::<i64>();
    let rest = [p.mom_x - sum(|k| k.mom_x), p.mom_y - sum(|k| k.mom_y), p.heat - sum(|k| k.heat), p.m1x - sum(|k| k.m1x), p.m1y - sum(|k| k.m1y)];
    let moist = p.moisture - kids.iter().map(|k| k.moisture).sum::<u64>();
    let k = &mut kids[last];
    (k.mom_x, k.mom_y, k.heat, k.m1x, k.m1y, k.moisture) =
        (k.mom_x + rest[0], k.mom_y + rest[1], k.heat + rest[2], k.m1x + rest[3], k.m1y + rest[4], k.moisture + moist);
    // The diagonal pairs (0, 3) and (1, 2) sit at -d and +d from the centre, d a quarter of the block. A pair moves
    // the same `w` units each way, so the first moment and the gradient's momentum cancel within the pair.
    let quarter = (1i64 << p.level) * FX / 4;
    let g = p.grad;
    for (a, b, d) in [(0usize, 3usize, [-1i64, -1i64]), (1, 2, [1, -1])] {
        let w = i64::from(kids[a].units.min(kids[b].units));
        let (ox, oy) = (w * d[0] * quarter, w * d[1] * quarter);
        let gx = (i128::from(w) * i128::from(g[0] * d[0] * quarter + g[1] * d[1] * quarter) / i128::from(FX)) as i64;
        let gy = (i128::from(w) * i128::from(g[2] * d[0] * quarter + g[3] * d[1] * quarter) / i128::from(FX)) as i64;
        kids[a].m1x += ox;
        kids[a].m1y += oy;
        kids[b].m1x -= ox;
        kids[b].m1y -= oy;
        kids[a].mom_x += gx;
        kids[a].mom_y += gy;
        kids[b].mom_x -= gx;
        kids[b].mom_y -= gy;
    }
    (kids.into_iter().filter(|k| k.units > 0).collect(), (first + r) % 4)
}

/// The sum of same-material parcels into their parent block, one level up. The gradient is the units-weighted mean
/// of the children's plus the least-squares fit of their velocities about the centre of mass, the APIC transfer.
pub fn coarsen(kids: &[Parcel]) -> Option<Parcel> {
    let first = kids.first()?;
    let mut p = Parcel {
        level: first.level + 1,
        bx: first.bx.div_euclid(2),
        by: first.by.div_euclid(2),
        units: 0,
        mom_x: 0,
        mom_y: 0,
        heat: 0,
        moisture: 0,
        m1x: 0,
        m1y: 0,
        grad: [0; 4],
        ..*first
    };
    for k in kids {
        p.units += k.units;
        p.mom_x += k.mom_x;
        p.mom_y += k.mom_y;
        p.heat += k.heat;
        p.moisture += k.moisture;
        p.m1x += k.m1x;
        p.m1y += k.m1y;
    }
    let (cx, cy) = p.centre_px();
    let (vx, vy) = p.velocity_m_s();
    let (mut b, mut d, mut c) = ([0.0f64; 4], [0.0f64; 3], [0.0f64; 4]);
    for k in kids {
        let u = f64::from(k.units);
        let ((x, y), (u_x, u_y)) = (k.centre_px(), k.velocity_m_s());
        let (rx, ry, wx, wy) = (x - cx, y - cy, u_x - vx, u_y - vy);
        b = [b[0] + u * wx * rx, b[1] + u * wx * ry, b[2] + u * wy * rx, b[3] + u * wy * ry];
        d = [d[0] + u * rx * rx, d[1] + u * rx * ry, d[2] + u * ry * ry];
        for (ci, gi) in c.iter_mut().zip(k.grad) {
            *ci += u * gi as f64;
        }
    }
    let det = d[0] * d[2] - d[1] * d[1];
    let fit = if det > 1e-9 {
        [(b[0] * d[2] - b[1] * d[1]) / det, (b[1] * d[0] - b[0] * d[1]) / det, (b[2] * d[2] - b[3] * d[1]) / det, (b[3] * d[0] - b[2] * d[1]) / det]
    } else {
        [0.0; 4]
    };
    let u = f64::from(p.units.max(1));
    p.grad = std::array::from_fn(|i| (c[i] / u + fit[i] * FX as f64).round() as i64);
    Some(p)
}

/// One handover: every parcel refined while finer is wanted, then every block coarsened while coarser is wanted and it
/// holds at most `MAX_PER_BLOCK` materials. Both passes are bounded by `MAX_LEVEL`. Deterministic: parcels are kept
/// sorted by (level, block, material).
pub fn handover(cfg: &ZoomDetail, view: &View, parcels: Vec<Parcel>) -> Vec<Parcel> {
    let h = cfg.hysteresis;
    let mut out: Vec<Parcel> = Vec::with_capacity(parcels.len());
    let mut todo = parcels;
    for _ in 0..=MAX_LEVEL {
        let mut next = Vec::new();
        todo.sort_by_key(|p| (p.level, p.by, p.bx, p.material));
        let (mut block, mut first) = (None, 0);
        for p in todo {
            let (x, y) = p.block_centre_px();
            if p.level > 0 && wanted_level(cfg, view, x, y, (p.level, p.bx, p.by), h) < p.level {
                if block != Some((p.level, p.bx, p.by)) {
                    (block, first) = (Some((p.level, p.bx, p.by)), first_child(&p));
                }
                let (kids, after) = refine_from(&p, first);
                next.extend(kids);
                first = after;
            } else {
                out.push(p);
            }
        }
        if next.is_empty() {
            break;
        }
        todo = next;
    }
    for level in 0..MAX_LEVEL {
        let mut groups: BTreeMap<(i32, i32), Vec<Parcel>> = BTreeMap::new();
        let mut keep = Vec::with_capacity(out.len());
        for p in out {
            if p.level == level {
                groups.entry((p.bx.div_euclid(2), p.by.div_euclid(2))).or_default().push(p);
            } else {
                keep.push(p);
            }
        }
        for ((bx, by), kids) in groups {
            let s = (1i64 << (level + 1)) as f32;
            let (x, y) = ((bx as f32 + 0.5) * s, (by as f32 + 0.5) * s);
            let mut by_material: BTreeMap<u16, Vec<Parcel>> = BTreeMap::new();
            for k in &kids {
                by_material.entry(k.material).or_default().push(*k);
            }
            if by_material.len() <= MAX_PER_BLOCK && wanted_level(cfg, view, x, y, (level + 1, bx, by), -h) > level {
                keep.extend(by_material.values().filter_map(|g| coarsen(g)));
            } else {
                keep.extend(kids);
            }
        }
        out = keep;
    }
    out.sort_by_key(|p| (p.level, p.by, p.bx, p.material));
    out
}

#[cfg(test)]
#[path = "zoom_tests.rs"]
mod tests;
