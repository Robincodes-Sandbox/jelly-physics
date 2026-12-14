//! A narrow passage still conducts liquid. Exclude its throat only from
//! the pressure region search, never from the terrain or particle motion.
const OPEN: u32 = u32::MAX;
pub(super) const THROAT: u32 = OPEN - 1;
const CANDIDATE: u32 = OPEN - 2;
const MAX_GAP_PX: usize = 8;

// The first flood has identified exterior air. Find short open runs between
// opposing wall pixels, then repeat the exterior flood without these runs.
// Only genuine exterior pixels participate, preserving fully sealed cavities.
pub(super) fn restrict(solid: &[u16], labels: &mut [u32], w: usize, queue: &[usize], seeds: usize, density: usize) {
    let span = MAX_GAP_PX * density;
    let mut any = false;
    for &p in queue.iter() {
        let x = p % w;
        for (stride, available) in [(1, w - 1 - x), (w, (solid.len() - 1 - p) / w)] {
            if p < stride || (stride == 1 && x == 0) || solid[p - stride] == 0 {
                continue;
            }
            for d in 1..=span.min(available) {
                let q = p + d * stride;
                if solid[q] != 0 {
                    for k in 0..d {
                        labels[p + k * stride] = THROAT;
                    }
                    any = true;
                    break;
                }
                if labels[q] < THROAT {
                    break;
                }
            }
        }
    }
    if !any {
        return;
    }
    for &p in queue.iter().skip(seeds) {
        if labels[p] == OPEN {
            labels[p] = CANDIDATE;
        }
    }
    let mut rim: Vec<usize> = queue[..seeds].iter().copied().filter(|&p| labels[p] == OPEN).collect();
    let mut head = 0;
    while let Some(&p) = rim.get(head) {
        head += 1;
        for q in neighbours(p, w, solid.len()) {
            if labels[q] == CANDIDATE {
                labels[q] = OPEN;
                rim.push(q);
            }
        }
    }
    for &p in queue.iter() {
        if labels[p] == CANDIDATE {
            labels[p] = 0;
        }
    }
}

fn neighbours(p: usize, w: usize, n: usize) -> impl Iterator<Item = usize> {
    let x = p % w;
    [p.wrapping_sub(w), p + w, if x > 0 { p - 1 } else { n }, if x + 1 < w { p + 1 } else { n }].into_iter().filter(move |&q| q < n)
}

pub(super) fn openings(interior: &[usize], labels: &[u32], w: usize) -> usize {
    interior.iter().map(|&p| neighbours(p, w, labels.len()).filter(|&q| labels[q] == THROAT).count()).sum()
}
