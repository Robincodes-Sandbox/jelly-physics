use super::{Materials, SIDES};
use jp_bodies::{KG_PER_UNIT, Mask};
use jp_play::gelatin::{NODES, OUTLINE_POINTS, POINTS_PER_NODE, Point, RimPoint, average, contour, cross, dot, mix, sub};

type Stamp = (Mask, Vec<Option<[u8; 3]>>, Point);

pub(super) fn snapped(points: [Point; NODES]) -> [Point; NODES] {
    points.map(|p| p.map(|v| (v * 4.).round() * 0.25))
}

// The pressure reply counts active faces. A quiet pocket can stop reporting
// them while still carrying its water. Before releasing entrained mass, check
// the actual passages in the same particle snapshot used for player contact.
pub(super) fn filled_passages(mesh: &jp_play::gelatin::Membrane, sensed: &crate::strike::Sensed) -> bool {
    let mut occupied = 0;
    for j in -4..=4 {
        for i in -4..=4 {
            let [x, y] = mesh.map([i as f32 * 0.22, j as f32 * 0.22]);
            if sensed.pixel(x.floor() as i32, y.floor() as i32).is_some_and(|k| sensed.loose[k] != 0) {
                occupied += 1;
            }
        }
    }
    occupied >= 12
}

pub(super) fn bounds(points: impl IntoIterator<Item = Point>) -> [i32; 4] {
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    [lo[0].floor() as i32, lo[1].floor() as i32, hi[0].ceil() as i32, hi[1].ceil() as i32]
}

pub(super) fn contains(p: Point, rim: &[RimPoint; OUTLINE_POINTS]) -> bool {
    let mut inside = false;
    for i in 0..OUTLINE_POINTS {
        let a = rim[i].at;
        let b = rim[(i + 1) % OUTLINE_POINTS].at;
        if let Some(x) = intersection(a, b, p[1])
            && p[0] < x
        {
            inside = !inside;
        }
    }
    inside
}

fn side_of(segment: usize) -> usize {
    let node = segment / POINTS_PER_NODE;
    let part = segment % POINTS_PER_NODE;
    if node.is_multiple_of(2) && part < POINTS_PER_NODE / 2 { (node / 2 + SIDES - 1) % SIDES } else { node / 2 }
}

pub(super) fn stamps(points: [Point; NODES], wall_px: i32, mats: Materials, strain: f32) -> [Stamp; SIDES] {
    let centre = average(&points);
    let outline = contour(&points);
    let [x0, y0, x1, y1] = bounds(outline.iter().map(|p| p.at));
    let span = (x1 - x0).max(y1 - y0).max(1) as f32;
    let bevel = (0.08 * span).max(2.5 * wall_px as f32);
    let total = (f64::from(mats.kg) / KG_PER_UNIT).round() as u64;
    std::array::from_fn(|side| {
        let segments = || (0..OUTLINE_POINTS).filter(move |&i| side_of(i) == side).map(|i| [outline[i], outline[(i + 1) % OUTLINE_POINTS]]);
        let [x0, y0, x1, y1] = bounds(std::iter::once(centre).chain(segments().flat_map(|p| p.map(|q| q.at))));
        let (w, h) = ((x1 - x0).max(1), (y1 - y0).max(1));
        let len = (w * h) as usize;
        let mut material = vec![0; len];
        let mut colours = vec![None; len];
        let mut count = 0u64;
        for [a, b] in segments() {
            let ar = sub(a.at, centre);
            let br = sub(b.at, centre);
            let area = cross(ar, br);
            if area <= 0.0001 {
                continue;
            }
            let tri = [centre, a.at, b.at];
            let [_, first, _, end] = bounds(tri);
            for y in first..end {
                let py = y as f32 + 0.5;
                let Some((lo, hi)) = scanline(tri, py) else { continue };
                for x in lo.max(x0)..hi.min(x1) {
                    let k = ((y - y0) * w + x - x0) as usize;
                    if material[k] != 0 {
                        continue;
                    }
                    let d = sub([x as f32 + 0.5, py], centre);
                    let u = cross(d, br) / area;
                    let v = cross(ar, d) / area;
                    let radial = (u + v).max(0.001);
                    let along = (v / radial).clamp(0., 1.);
                    let normal = mix(a.normal, b.normal, along);
                    let dist = dot(sub(mix(ar, br, along), d), normal).max(0.);
                    material[k] = mats.backing;
                    colours[k] = Some(gel_colour(d, span, bevel, dist, normal, strain));
                    count += 1;
                }
            }
        }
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

fn intersection(a: Point, b: Point, y: f32) -> Option<f32> {
    let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
    (lo[1] <= y && y < hi[1]).then(|| lo[0] + (hi[0] - lo[0]) * ((y - lo[1]) / (hi[1] - lo[1])))
}

fn scanline([a, b, c]: [Point; 3], y: f32) -> Option<(i32, i32)> {
    let mut crossings = [(a, b), (b, c), (c, a)].into_iter().filter_map(|(p, q)| intersection(p, q, y));
    let x0 = crossings.next()?;
    let x1 = crossings.next()?;
    // A sample on a shared edge belongs to the triangle on its right only.
    let pixel = |x: f32| (x - 0.5).ceil() as i32;
    Some((pixel(x0.min(x1)), pixel(x0.max(x1))))
}

fn gel_colour(d: Point, span: f32, bevel: f32, dist: f32, normal: Point, strain: f32) -> [u8; 3] {
    let thickness = (dist / bevel).clamp(0., 1.);
    let light = dot(d, [-0.46, 0.89]) / span;
    let facing = dot(normal, [-0.46, 0.89]).clamp(-1., 1.);
    let rim = 1. - thickness;
    let fresnel = rim * rim;
    let crest = (1. - ((thickness - 0.28) / 0.24).abs()).max(0.);
    let sheen = crest * crest * (3. - 2. * crest) * facing.max(0.).powi(3);
    let bounce = 0.27 * (-facing).max(0.) * rim.powi(3);
    let gloss = ((strain - 0.15) * 2.).clamp(0., 0.26) * fresnel;
    let glint = (1. - ((thickness - 0.13) / 0.11).abs()).max(0.) * facing.max(0.).powi(4);
    let reflection = (0.11 * fresnel + 0.55 * sheen + bounce + gloss + glint).min(1.);
    [(255. * thickness) as u8, (255. * reflection) as u8, (255. * (0.65 + 0.35 * light + 0.12 * facing).clamp(0., 1.)) as u8]
}
