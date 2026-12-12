use super::{Materials, SIDES};
use jp_bodies::{KG_PER_UNIT, Mask};
use jp_play::gelatin::{NODES, Point, average, cross, dot, length, sub};
use jp_world::World;

type Stamp = (Mask, Vec<Option<[u8; 3]>>, Point);

pub(super) fn snapped(points: [Point; NODES]) -> [Point; NODES] {
    points.map(|p| p.map(|v| (v * 4.).round() * 0.25))
}

pub(super) fn bounds(points: &[Point]) -> [i32; 4] {
    let mut lo = points[0];
    let mut hi = lo;
    for p in &points[1..] {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    [lo[0].floor() as i32, lo[1].floor() as i32, hi[0].ceil() as i32, hi[1].ceil() as i32]
}

pub(super) fn sector(p: Point, centre: Point, nodes: &[Point; NODES]) -> Option<usize> {
    let delta = sub(p, centre);
    (0..NODES).find(|&i| {
        let a = sub(nodes[i], centre);
        let b = sub(nodes[(i + 1) % NODES], centre);
        cross(a, delta) >= 0. && cross(delta, b) >= 0. && cross(sub(b, a), sub(p, nodes[i])) >= 0.
    })
}

pub(super) fn stamps(points: [Point; NODES], wall_px: i32, mats: Materials, ground: &World, strain: f32) -> [Stamp; SIDES] {
    let centre = average(&points);
    let edges: [Point; NODES] = std::array::from_fn(|i| sub(points[(i + 1) % NODES], points[i]));
    let lengths = edges.map(|e| length(e).max(0.01));
    let span = bounds(&points);
    let side_span = (span[2] - span[0]).max(span[3] - span[1]).max(1) as f32;
    std::array::from_fn(|side| {
        let i = side * 2;
        let [x0, y0, x1, y1] = bounds(&[centre, points[i], points[i + 1], points[(i + 2) % NODES]]);
        let (w, h) = ((x1 - x0).max(1), (y1 - y0).max(1));
        let len = (w * h) as usize;
        let mut material = vec![0; len];
        let mut colours = vec![None; len];
        let mut count = 0u64;
        for y in 0..h {
            for x in 0..w {
                let at = [x0 + x, y0 + y];
                let p = at.map(|v| v as f32 + 0.5);
                let Some(edge) = sector(p, centre, &points).filter(|e| e / 2 == side) else { continue };
                if ground.pixel(at[0], at[1]).material.0 != 0 {
                    continue;
                }
                let k = (y * w + x) as usize;
                material[k] = mats.backing;
                let dist = cross(edges[edge], sub(p, points[edge])) / lengths[edge];
                let turn = dot(sub(p, centre), [-0.34, 0.62]) / side_span;
                let highlight = 1. - (dist / (wall_px as f32 + 0.75)).clamp(0., 1.);
                let glass = (0.26 + turn).clamp(0., 0.65);
                let rgb = std::array::from_fn(|j| {
                    let core = mats.colour[j] as f32 * (0.76 + glass * 0.4) + [29., 40., 31.][j];
                    let rim = [160., 233., 178.][j] + highlight * 24. + ((strain - 0.22) * 200.).clamp(0., 52.);
                    let a = if dist < (wall_px as f32) { 0.72 + 0.28 * highlight } else { (highlight * 2.).min(0.2) };
                    (core + (rim - core) * a).clamp(0., 255.) as u8
                });
                colours[k] = Some(rgb);
                count += 1;
            }
        }
        let total = (f64::from(mats.kg) / KG_PER_UNIT).round() as u64;
        let share = total / SIDES as u64 + u64::from((side as u64) < total % SIDES as u64);
        let mut units = vec![0; len];
        if let Some(each) = share.checked_div(count) {
            let mut extra = share % count;
            for (q, m) in units.iter_mut().zip(&material) {
                if *m != 0 {
                    *q = each + u64::from(extra > 0);
                    extra = extra.saturating_sub(1);
                }
            }
        }
        let origin = [x0 as f32 * mats.pixel_m, y0 as f32 * mats.pixel_m];
        (Mask { w, h, material, seed: vec![0; len], units: Some(units) }, colours, origin)
    })
}
