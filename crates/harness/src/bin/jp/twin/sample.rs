//! One sample of a path's particles: the surface per pixel column, the velocity field on an 8 px grid, the energies.

use super::setups::Geo;
use jp_world::Particles;

pub const BIN_PX: usize = 8;
const MIN_BIN_PARTICLES: u32 = 8;
/// A top particle further than this above the next is a droplet, not the surface.
const DROPLET_PX: f32 = 3.0;

pub struct Sample {
    pub t_s: f64,
    pub ke_j: f64,
    pub pe_j: f64,
    pub vmax_m_s: f64,
    pub v99_m_s: f64,
    /// Particles per occupied pixel.
    pub density_px: f64,
    /// Particles in the columns over the sum of their tops: 1 is rest density.
    pub compression: f64,
    pub level_px: f64,
    pub n: usize,
    /// Top of each column's water in px above the floor, 0 when the column has fewer than two particles.
    pub h_top: Vec<f32>,
    /// Particles in each column.
    pub h_mass: Vec<f32>,
    pub bins: (usize, usize),
    /// Mean velocity per 8 px bin, row-major from the floor, NaN where fewer than 8 particles.
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    /// Every water particle's position in px from the first column and the floor, in the particle array's order.
    pub xp: Vec<f32>,
    pub yp: Vec<f32>,
}

/// The column's top: its highest particle plus half a pixel, unless that one floats more than 3 px clear of the next.
fn top(t1: f32, t2: f32) -> f32 {
    (if t1 - t2 > DROPLET_PX { t2 } else { t1 }) + 0.5
}

pub fn take(p: &Particles, water: u16, geo: &Geo, g_m_s2: f32, t_s: f64) -> Sample {
    let s = geo.pixel_m;
    let cols = geo.cols;
    let mut count = vec![0u32; cols];
    let mut t1 = vec![f32::MIN; cols];
    let mut t2 = vec![f32::MIN; cols];
    let (bw, bh) = (cols.div_ceil(BIN_PX), geo.rows.div_ceil(BIN_PX));
    let (mut sx, mut sy, mut sn) = (vec![0f64; bw * bh], vec![0f64; bw * bh], vec![0u32; bw * bh]);
    let (mut ke, mut pe) = (0f64, 0f64);
    let mut speeds = Vec::with_capacity(p.len());
    let mut keys = Vec::with_capacity(p.len());
    let (mut xs, mut ys) = (Vec::with_capacity(p.len()), Vec::with_capacity(p.len()));
    for i in 0..p.len() {
        if p.material[i] != water {
            continue;
        }
        let (xp, yp) = (p.x_m[i] / s - geo.x0_px as f32, p.y_m[i] / s - geo.floor_px as f32);
        xs.push(xp);
        ys.push(yp);
        let m = f64::from(p.mass_kg[i]);
        let (vx, vy) = (p.vx_m_s[i], p.vy_m_s[i]);
        let v2 = f64::from(vx * vx + vy * vy);
        ke += 0.5 * m * v2;
        pe += m * f64::from(g_m_s2) * f64::from(yp * s);
        speeds.push(v2.sqrt());
        keys.push((i64::from(xp.floor() as i32) << 32) | i64::from(yp.floor() as i32 & 0x7fff_ffff));
        if xp < 0.0 || yp < 0.0 || xp >= cols as f32 {
            continue;
        }
        let c = xp as usize;
        count[c] += 1;
        if yp > t1[c] {
            t2[c] = t1[c];
            t1[c] = yp;
        } else if yp > t2[c] {
            t2[c] = yp;
        }
        let (bx, by) = (c / BIN_PX, yp as usize / BIN_PX);
        if by < bh {
            sx[by * bw + bx] += f64::from(vx);
            sy[by * bw + bx] += f64::from(vy);
            sn[by * bw + bx] += 1;
        }
    }
    let h_top: Vec<f32> = (0..cols).map(|c| if count[c] >= 2 { top(t1[c], t2[c]) } else { 0.0 }).collect();
    let wet: Vec<usize> = (0..cols).filter(|&c| count[c] >= 2).collect();
    let tops: f64 = wet.iter().map(|&c| f64::from(h_top[c])).sum();
    let mass: f64 = wet.iter().map(|&c| f64::from(count[c])).sum();
    keys.sort_unstable();
    keys.dedup();
    speeds.sort_by(f64::total_cmp);
    let q = |f: f64| speeds.get(((speeds.len().max(1) - 1) as f64 * f) as usize).copied().unwrap_or(0.0);
    let mean = |v: &[f64], n: &[u32]| -> Vec<f32> {
        v.iter().zip(n).map(|(&a, &k)| if k >= MIN_BIN_PARTICLES { (a / f64::from(k)) as f32 } else { f32::NAN }).collect()
    };
    Sample {
        t_s,
        ke_j: ke,
        pe_j: pe,
        vmax_m_s: speeds.last().copied().unwrap_or(0.0),
        v99_m_s: q(0.99),
        density_px: speeds.len() as f64 / keys.len().max(1) as f64,
        compression: if tops > 0.0 { mass / tops } else { f64::NAN },
        level_px: if wet.is_empty() { 0.0 } else { tops / wet.len() as f64 },
        n: speeds.len(),
        h_top,
        h_mass: count.iter().map(|&c| c as f32).collect(),
        bins: (bw, bh),
        vx: mean(&sx, &sn),
        vy: mean(&sy, &sn),
        xp: xs,
        yp: ys,
    }
}
