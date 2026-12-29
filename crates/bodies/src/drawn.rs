//! What a drawn shape needs before it is a body (pixel-game-4#513).

use crate::Mask;

/// The largest 4-connected piece of `on` (rows of `w`), cropped: its corner, size and cells. None under `LEAST_PX`.
pub fn largest_piece(on: &[bool], w: i32, h: i32) -> Option<(i32, i32, i32, i32, Vec<bool>)> {
    const LEAST_PX: usize = 9;
    let mut seen = vec![false; on.len()];
    let mut best: Vec<usize> = Vec::new();
    for start in 0..on.len() {
        if !on[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut piece = vec![start];
        let mut at = 0;
        while at < piece.len() {
            let i = piece[at];
            let (x, y) = (i as i32 % w, i as i32 / w);
            at += 1;
            for (u, v) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let k = (v * w + u) as usize;
                if (0..w).contains(&u) && (0..h).contains(&v) && on[k] && !seen[k] {
                    seen[k] = true;
                    piece.push(k);
                }
            }
        }
        if piece.len() > best.len() {
            best = piece;
        }
    }
    if best.len() < LEAST_PX {
        return None;
    }
    let (mut l, mut b, mut r, mut t) = (w, h, 0, 0);
    for &i in &best {
        let (x, y) = (i as i32 % w, i as i32 / w);
        (l, b, r, t) = (l.min(x), b.min(y), r.max(x + 1), t.max(y + 1));
    }
    let mut cells = vec![false; ((r - l) * (t - b)) as usize];
    for i in best {
        cells[((i as i32 / w - b) * (r - l) + i as i32 % w - l) as usize] = true;
    }
    Some((l, b, r - l, t - b, cells))
}

/// The middle of a mask's cells, in cells from its corner.
pub fn mask_centre(m: &Mask) -> (f32, f32) {
    let (mut n, mut u, mut v) = (0.0f32, 0.0f32, 0.0f32);
    for (i, _) in m.material.iter().enumerate().filter(|(_, mat)| **mat != 0) {
        n += 1.0;
        u += (i as i32 % m.w) as f32 + 0.5;
        v += (i as i32 / m.w) as f32 + 0.5;
    }
    (u / n.max(1.0), v / n.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_materials::MaterialId;

    fn on(rows: &[&str]) -> Vec<bool> {
        rows.iter().flat_map(|r| r.chars().map(|c| c == '#')).collect()
    }

    #[test]
    fn keeps_the_largest_piece_and_crops_to_it() {
        let m = on(&["##....", "##..##", "....##", "...###", "...###"]);
        let (l, b, w, h, cells) = largest_piece(&m, 6, 5).unwrap();
        assert_eq!((l, b, w, h), (3, 1, 3, 4));
        assert_eq!(cells, on(&[".##", ".##", "###", "###"]));
    }

    #[test]
    fn corners_do_not_join_and_crumbs_are_nothing() {
        assert!(largest_piece(&on(&["##..", "##..", "..##", "..##"]), 4, 4).is_none());
        assert!(largest_piece(&[false; 16], 4, 4).is_none());
        assert_eq!(largest_piece(&[true; 9], 3, 3).unwrap().4.len(), 9);
    }

    #[test]
    fn the_centre_is_of_the_cells_not_the_box() {
        let mut m = Mask::filled(4, 2, MaterialId(1), |_, _| 0);
        m.material[2] = 0;
        m.material[3] = 0;
        let (u, v) = mask_centre(&m);
        assert!((u - 5.0 / 3.0).abs() < 1e-4 && (v - 7.0 / 6.0).abs() < 1e-4, "{u} {v}");
    }
}
