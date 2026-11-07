//! The even share-out of pore_share.wgsl (ADR 0109's addendum, pixel-game-4#287), line for line on the CPU: the twin
//! its tests hold to, and the CPU backport's starting point. A cell's grains each take the same level L or their cap if
//! less, L the largest with sum(min(cap, L)) <= budget; the units left over go one each to the grains with room past L,
//! first by key.

/// The most halvings a level search takes (pore_share.wgsl `MAX_HALVE`).
pub const MAX_HALVE: u32 = 32;

/// Grain `k`'s share of `budget` over a cell's grains, each (key, cap).
pub fn share(grains: &[(u32, i32)], k: usize, budget: i32) -> i32 {
    let at = |l: i32| grains.iter().fold(0i32, |a, &(_, c)| a.saturating_add(c.min(l)));
    let (key, mine) = grains[k];
    if budget <= 0 || mine <= 0 {
        return 0;
    }
    let total = grains.iter().fold(0i32, |a, &(_, c)| a.saturating_add(c));
    let top = grains.iter().map(|g| g.1).max().unwrap_or(0);
    if budget >= total {
        return mine;
    }
    let (mut lo, mut hi) = (0, top);
    for _ in 0..MAX_HALVE {
        if hi - lo <= 1 {
            break;
        }
        let mid = lo + (hi - lo) / 2;
        if at(mid) <= budget { lo = mid } else { hi = mid }
    }
    if mine <= lo {
        return mine;
    }
    let rest = budget - at(lo);
    let ahead = grains.iter().enumerate().filter(|&(j, &(kj, c))| j != k && c > lo && (kj, j) < (key, k)).count() as i32;
    lo + i32::from(ahead < rest)
}

#[cfg(test)]
mod tests {
    use super::share;

    fn all(grains: &[(u32, i32)], budget: i32) -> Vec<i32> {
        (0..grains.len()).map(|k| share(grains, k, budget)).collect()
    }

    /// A small deterministic stream for the cases.
    fn lcg(s: &mut u64) -> u32 {
        *s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (*s >> 33) as u32
    }

    #[test]
    fn a_part_filled_cell_fills_its_grains_evenly() {
        // Four dry sand grains, room 0.4 U each, given 0.6 U between them: 0.15 U each, not two full and two dry.
        let cap = (0.4 * 8_388_608.0) as i32;
        let g: Vec<_> = (0..4).map(|k| (9 - k as u32, cap)).collect();
        let budget = (0.6 * 8_388_608.0) as i32;
        let s = all(&g, budget);
        assert_eq!(s.iter().sum::<i32>(), budget);
        assert!(s.iter().max().unwrap() - s.iter().min().unwrap() <= 1, "{s:?}");
    }

    #[test]
    fn what_a_full_grain_cannot_take_goes_to_the_others() {
        let s = all(&[(1, 0), (2, 3), (3, 100), (4, 100)], 50);
        assert_eq!(s, [0, 3, 24, 23]);
        assert_eq!(all(&[(1, 5), (2, 7)], 100), [5, 7], "a budget past the caps gives every cap");
        assert_eq!(all(&[(1, 5), (2, 7)], 0), [0, 0]);
    }

    #[test]
    fn shares_are_exact_capped_level_and_order_free() {
        let mut seed = 287u64;
        for _ in 0..2000 {
            let n = 1 + (lcg(&mut seed) % 12) as usize;
            let mut g: Vec<(u32, i32)> = (0..n).map(|_| (lcg(&mut seed) % 8, (lcg(&mut seed) % 4096) as i32 * (lcg(&mut seed) % 3) as i32)).collect();
            let total: i32 = g.iter().map(|x| x.1).sum();
            let budget = (lcg(&mut seed) % (total as u32 + 2)) as i32;
            let s = all(&g, budget);
            assert_eq!(s.iter().sum::<i32>(), budget.min(total), "exact: {g:?} {budget}");
            assert!(s.iter().zip(&g).all(|(&x, &(_, c))| (0..=c).contains(&x)), "capped: {g:?} {s:?}");
            // Max-min fair: a grain short of its cap is within one unit of every other grain's share.
            let most = *s.iter().max().unwrap_or(&0);
            assert!(s.iter().zip(&g).all(|(&x, &(_, c))| x == c || most - x <= 1), "level: {g:?} {s:?}");
            // The order the list holds them in changes nothing: each share follows its grain.
            let mut keyed: Vec<_> = g.iter().copied().zip(s.iter().copied()).enumerate().collect();
            keyed.reverse();
            g = keyed.iter().map(|(_, (x, _))| *x).collect();
            let r = all(&g, budget);
            // Equal keys fall back to the position in the list (the index, on the GPU), so only distinct keys compare.
            for (i, (_, ((key, _), was))) in keyed.iter().enumerate() {
                if g.iter().filter(|x| x.0 == *key).count() == 1 {
                    assert_eq!(r[i], *was, "order: {g:?}");
                }
            }
        }
    }
}
