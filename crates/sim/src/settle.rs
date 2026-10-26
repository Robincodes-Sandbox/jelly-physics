//! Settle and wake (ADR 0019). Matter at rest is world; matter in motion is particles. The solver decides what moves:
//! a tile of particles all still for `settle_s` becomes settled world pixels, and a settled pixel near a fast particle
//! or a changed pixel becomes a particle again. Nothing here depends on the material, so every family settles alike.
//!
//! Still is not enough where the rest is unstable: a denser layer on a lighter liquid stands still until a
//! Rayleigh-Taylor wave grows out of noise, which can take longer than `settle_s`. So a column of loose matter that
//! holds a liquid under anything denser is not at rest: none of it settles, and a settled pixel in such a pair wakes.

use crate::{PixelRect, Sim};
use jp_materials::{Family, MaterialId};
use jp_world::{CHUNK_SIZE, FLAG_SETTLED, Pixel, Spawn};

/// Where a loser of its own pixel looks next: the ring at one pixel, then at two, downward first, then sideways,
/// then up, so settling fills holes before it builds on top. Past the ring, straight up its column within a tile.
const RING: [(i32, i32); 24] = [
    (0, -1),
    (-1, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
    (0, -2),
    (-1, -2),
    (1, -2),
    (-2, -2),
    (2, -2),
    (-2, -1),
    (2, -1),
    (-2, 0),
    (2, 0),
    (-2, 1),
    (2, 1),
    (-1, 2),
    (1, 2),
    (-2, 2),
    (2, 2),
    (0, 2),
];

/// Settled pixels within `margin_px` of a fast particle or of a pixel a command changed become particles at their
/// centres, at rest. Runs after the commands, before any solver.
pub(crate) fn wake(sim: &mut Sim, changed: &[PixelRect]) {
    let st = &sim.settings.settle;
    let s = sim.settings.pixel_size_m;
    let m = st.margin_px;
    let fast = st.wake_px_s * s;
    let p = &sim.world.particles;
    // Every source as a pixel rectangle grown by the margin, end exclusive.
    let mut zones: Vec<[i32; 4]> = changed.iter().map(|r| [r.x0 - m, r.y0 - m, r.x1 + m, r.y1 + m]).collect();
    for k in 0..p.len() {
        let (x, y) = ((p.x_m[k] / s).floor() as i32, (p.y_m[k] / s).floor() as i32);
        if p.vx_m_s[k] * p.vx_m_s[k] + p.vy_m_s[k] * p.vy_m_s[k] > fast * fast {
            zones.push([x - m, y - m, x + m + 1, y + m + 1]);
            continue;
        }
        // A slow particle on a settled lighter liquid, or a slow liquid under settled denser matter: the pair is not at
        // rest, so the settled pixel wakes. A fast particle's margin already covers both.
        let a = MaterialId(p.material[k]);
        let (below, above) = (sim.world.pixel(x, y - 1), sim.world.pixel(x, y + 1));
        if below.flags & FLAG_SETTLED != 0 && inverted(sim, a, below.material) {
            zones.push([x, y - 1, x + 1, y]);
        }
        if above.flags & FLAG_SETTLED != 0 && inverted(sim, above.material, a) {
            zones.push([x, y + 1, x + 1, y + 2]);
        }
    }
    if zones.is_empty() {
        return;
    }
    let x0 = zones.iter().map(|z| z[0]).min().unwrap_or(0);
    let y0 = zones.iter().map(|z| z[1]).min().unwrap_or(0);
    let x1 = zones.iter().map(|z| z[2]).max().unwrap_or(0);
    let y1 = zones.iter().map(|z| z[3]).max().unwrap_or(0);
    // The union of the zones over their box: a 2D difference array, summed once.
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut cover = vec![0i32; (w + 1) * (h + 1)];
    for z in &zones {
        let (a, b, c, d) = ((z[0] - x0) as usize, (z[1] - y0) as usize, (z[2] - x0) as usize, (z[3] - y0) as usize);
        cover[b * (w + 1) + a] += 1;
        cover[b * (w + 1) + c] -= 1;
        cover[d * (w + 1) + a] -= 1;
        cover[d * (w + 1) + c] += 1;
    }
    for y in 0..=h {
        for x in 1..=w {
            cover[y * (w + 1) + x] += cover[y * (w + 1) + x - 1];
        }
    }
    for y in 1..=h {
        for x in 0..=w {
            cover[y * (w + 1) + x] += cover[(y - 1) * (w + 1) + x];
        }
    }
    let mut woken: Vec<(i32, i32, Pixel)> = Vec::new();
    for (k, c) in sim.world.chunks() {
        let (cx, cy) = (k.x * CHUNK_SIZE, k.y * CHUNK_SIZE);
        let (ax, ex) = (cx.max(x0), (cx + CHUNK_SIZE).min(x1));
        let (ay, ey) = (cy.max(y0), (cy + CHUNK_SIZE).min(y1));
        for y in ay..ey {
            for x in ax..ex {
                let i = ((y - cy) * CHUNK_SIZE + (x - cx)) as usize;
                if c.flags[i] & FLAG_SETTLED != 0 && cover[(y - y0) as usize * (w + 1) + (x - x0) as usize] > 0 {
                    woken.push((
                        x,
                        y,
                        Pixel {
                            material: MaterialId(c.material[i]),
                            seed: c.seed[i],
                            enthalpy_j_kg: c.enthalpy_j_kg[i],
                            moisture: c.moisture[i],
                            flags: c.flags[i],
                        },
                    ));
                }
            }
        }
    }
    for (x, y, px) in woken {
        let Some(mat) = sim.table.get(px.material) else { continue };
        let mass_kg = mat.pixel_mass_kg(s);
        sim.world.set_pixel(x, y, Pixel::default());
        sim.world.particles.push(Spawn {
            x_m: (x as f32 + 0.5) * s,
            y_m: (y as f32 + 0.5) * s,
            vx_m_s: 0.0,
            vy_m_s: 0.0,
            mass_kg,
            material: px.material,
            seed: px.seed,
            enthalpy_j_kg: px.enthalpy_j_kg,
            moisture: px.moisture,
        });
    }
}

/// Denser matter directly on a lighter liquid: at rest only until the interface moves.
fn inverted(sim: &Sim, upper: MaterialId, lower: MaterialId) -> bool {
    match (sim.table.get(upper), sim.table.get(lower)) {
        (Some(u), Some(l)) => l.family == Family::Liquid && u.density_kg_m3 > l.density_kg_m3,
        _ => false,
    }
}

/// Of the columns `cols` (sorted), the runs of loose matter, `(x, y0, y1)` inclusive, that hold a liquid under anything
/// denser. A run is matter connected vertically, through particles and settled pixels; terrain and empty pixels end
/// it. `pts` is every particle's pixel and material.
fn unstable(sim: &Sim, pts: &[(i32, i32, u16)], cols: &[i32]) -> Vec<(i32, i32, i32)> {
    // Particles in those columns by (x, y, index): a pixel's occupant is its last particle in index order.
    let mut here: Vec<(i32, i32, usize)> = pts.iter().enumerate().filter(|(_, q)| cols.binary_search(&q.0).is_ok()).map(|(k, q)| (q.0, q.1, k)).collect();
    here.sort_unstable();
    let mut out = Vec::new();
    let mut a = 0;
    while a < here.len() {
        let x = here[a].0;
        let b = a + here[a..].iter().take_while(|q| q.0 == x).count();
        let col = &here[a..b];
        let at = |y: i32| {
            let j = col.partition_point(|q| q.1 <= y);
            if j > 0 && col[j - 1].1 == y {
                return Some(MaterialId(pts[col[j - 1].2].2));
            }
            let px = sim.world.pixel(x, y);
            (px.flags & FLAG_SETTLED != 0).then_some(px.material)
        };
        let mut done = i32::MIN;
        for q in col {
            if q.1 <= done {
                continue;
            }
            let (mut y0, mut y1) = (q.1, q.1);
            while at(y0 - 1).is_some() {
                y0 -= 1;
            }
            while at(y1 + 1).is_some() {
                y1 += 1;
            }
            done = y1;
            // Down from the top: a liquid lighter than the densest matter above it.
            let mut above = 0.0f32;
            let mut bad = false;
            for y in (y0..=y1).rev() {
                let Some(m) = at(y).and_then(|id| sim.table.get(id)) else { continue };
                bad |= m.family == Family::Liquid && m.density_kg_m3 < above;
                above = above.max(m.density_kg_m3);
            }
            if bad {
                out.push((x, y0, y1));
            }
        }
        a = b;
    }
    out
}

/// Counts still ticks, then settles every tile whose particles have all been still for `settle_s`. Runs last.
pub(crate) fn settle(sim: &mut Sim) {
    let st = &sim.settings.settle;
    let s = sim.settings.pixel_size_m;
    let still = st.still_px_s * s;
    let need = (st.settle_s * sim.settings.tick_hz as f32).ceil().max(1.0) as u16;
    let tile = st.tile_px.max(1);
    let p = &mut sim.world.particles;
    let mut any = false;
    for k in 0..p.len() {
        let v2 = p.vx_m_s[k] * p.vx_m_s[k] + p.vy_m_s[k] * p.vy_m_s[k];
        p.still_ticks[k] = if v2 < still * still { p.still_ticks[k].saturating_add(1) } else { 0 };
        any |= p.still_ticks[k] >= need;
    }
    if !any {
        return;
    }
    let p = &sim.world.particles;
    let pts: Vec<(i32, i32, u16)> = (0..p.len()).map(|k| ((p.x_m[k] / s).floor() as i32, (p.y_m[k] / s).floor() as i32, p.material[k])).collect();
    // Tiles over the particles' box, dense: a tile is ready when every particle in it has been still long enough.
    let tx0 = pts.iter().map(|q| q.0.div_euclid(tile)).min().unwrap_or(0);
    let ty0 = pts.iter().map(|q| q.1.div_euclid(tile)).min().unwrap_or(0);
    let tw = (pts.iter().map(|q| q.0.div_euclid(tile)).max().unwrap_or(0) - tx0 + 1) as usize;
    let th = (pts.iter().map(|q| q.1.div_euclid(tile)).max().unwrap_or(0) - ty0 + 1) as usize;
    let ti = |x: i32, y: i32| {
        let (tx, ty) = (x.div_euclid(tile) - tx0, y.div_euclid(tile) - ty0);
        (tx >= 0 && ty >= 0 && (tx as usize) < tw && (ty as usize) < th).then(|| ty as usize * tw + tx as usize)
    };
    let mut ready = vec![true; tw * th];
    for (k, q) in pts.iter().enumerate() {
        if let Some(i) = ti(q.0, q.1) {
            ready[i] &= p.still_ticks[k] >= need;
        }
    }
    let is_ready = |k: usize| ti(pts[k].0, pts[k].1).is_some_and(|i| ready[i]);
    let mut cols: Vec<i32> = (0..pts.len()).filter(|&k| is_ready(k)).map(|k| pts[k].0).collect();
    if cols.is_empty() {
        return;
    }
    cols.sort_unstable();
    cols.dedup();
    // Columns holding a liquid under denser matter stay awake, whatever their speed.
    for (x, y0, y1) in unstable(sim, &pts, &cols) {
        for y in (y0..=y1).step_by(tile as usize).chain([y1]) {
            if let Some(i) = ti(x, y) {
                ready[i] = false;
            }
        }
    }
    let is_ready = |k: usize| ti(pts[k].0, pts[k].1).is_some_and(|i| ready[i]);
    let mut cand: Vec<usize> = (0..pts.len()).filter(|&k| is_ready(k)).collect();
    if cand.is_empty() {
        return;
    }
    // Pixels held by particles that stay awake: settling there would bury them in a fixed pixel. A bitmap over the
    // tiles' box, which holds every particle.
    let (px0, py0, pw, ph) = (tx0 * tile, ty0 * tile, tw * tile as usize, th * tile as usize);
    let pi = |x: i32, y: i32| {
        let (dx, dy) = (x - px0, y - py0);
        (dx >= 0 && dy >= 0 && (dx as usize) < pw && (dy as usize) < ph).then(|| dy as usize * pw + dx as usize)
    };
    let mut awake = vec![false; pw * ph];
    for k in (0..pts.len()).filter(|&k| !is_ready(k)) {
        if let Some(i) = pi(pts[k].0, pts[k].1) {
            awake[i] = true;
        }
    }
    let off = |k: usize| {
        let (dx, dy) = (p.x_m[k] / s - pts[k].0 as f32 - 0.5, p.y_m[k] / s - pts[k].1 as f32 - 0.5);
        dx * dx + dy * dy
    };
    cand.sort_by(|&a, &b| (pts[a].1, pts[a].0).cmp(&(pts[b].1, pts[b].0)).then(off(a).total_cmp(&off(b))).then(p.id[a].cmp(&p.id[b])));
    let world = &mut sim.world;
    let free = |world: &jp_world::World, x: i32, y: i32| world.material_at(x, y) == MaterialId::EMPTY && !pi(x, y).is_some_and(|i| awake[i]);
    let mut gone = vec![false; world.particles.len()];
    let mut losers = Vec::new();
    let mut place = |world: &mut jp_world::World, k: usize, x: i32, y: i32| {
        let q = &world.particles;
        let px =
            Pixel { material: MaterialId(q.material[k]), seed: q.seed[k], enthalpy_j_kg: q.enthalpy_j_kg[k], moisture: q.moisture[k], flags: FLAG_SETTLED };
        world.set_pixel(x, y, px);
        gone[k] = true;
    };
    for &k in &cand {
        let (x, y, _) = pts[k];
        if free(world, x, y) {
            place(world, k, x, y);
        } else {
            losers.push(k);
        }
    }
    for &k in &losers {
        let (x, y, _) = pts[k];
        if let Some(&(dx, dy)) = RING.iter().find(|&&(dx, dy)| free(world, x + dx, y + dy)) {
            place(world, k, x + dx, y + dy);
        } else if let Some(up) = (3..=tile).find(|&dy| free(world, x, y + dy)) {
            // Packed in: the grain goes to the first free pixel up its column, as an overfull column would push it.
            place(world, k, x, y + up);
        }
    }
    world.particles.retain(|_, k| !gone[k]);
}
