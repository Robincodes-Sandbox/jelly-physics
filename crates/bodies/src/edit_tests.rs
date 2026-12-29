use super::*;

fn mask(w: i32, h: i32) -> Mask {
    let t = Table::builtin().unwrap();
    Mask::filled(w, h, t.id("steel").unwrap(), |x, y| (x + w * y) as u8)
}

#[test]
fn largest_remainders_preserve_exact_mass_and_cell_order_ties() {
    let mut m = mask(4, 1);
    m.material[1] = 0;
    m.represent(10, &[1.0, 100.0, 1.0, 1.0]).unwrap();
    assert_eq!(m.units, Some(vec![4, 0, 3, 3]));
    assert_eq!(m.total_units(), Some(10));
    let t = Table::builtin().unwrap();
    assert!((m.mass(&t, 0.015).mass_kg - 10.0 * KG_PER_UNIT).abs() < 1e-22);
    let before = m.clone();
    for weights in [vec![1.0], vec![f64::NAN; 4], vec![-1.0; 4], vec![0.0; 4]] {
        assert!(m.represent(10, &weights).is_err());
        assert_eq!(m, before);
    }
}

#[test]
fn partial_cell_drain_is_order_independent_exact_and_atomic_on_refusal() {
    let mut m = mask(4, 1);
    m.represent(101, &[1.0; 4]).unwrap();
    let before = m.clone();
    let (a, removed) = m.drained(&[2, 0, 1, 1], 40).unwrap();
    let (b, same) = m.drained(&[0, 1, 2], 40).unwrap();
    assert_eq!(a, b);
    assert_eq!(removed, same);
    assert_eq!(a.total_units().unwrap() + removed.total_units().unwrap(), 101);
    assert_eq!(removed.total_units(), Some(40));
    assert_eq!(a.units, Some(vec![0, 11, 25, 25]));
    assert_eq!(a.material[0], 0);
    assert_ne!(a.material[1], 0);
    assert!(m.drained(&[0], 27).is_err());
    assert!(m.drained(&[100], 1).is_err());
    assert_eq!(m, before);
}

#[test]
fn repeated_edits_and_splits_transfer_every_unit_seed_and_material_once() {
    let mut m = mask(7, 3);
    let weights: Vec<_> = (1..=21).map(f64::from).collect();
    m.represent(2_200_000_003, &weights).unwrap();
    let cut = [3, 10, 17];
    let edit = m.edited(&cut).unwrap();
    assert_eq!(edit.pieces.len(), 2);
    assert_eq!(edit.pieces[0].offset_px, [0, 0]);
    assert_eq!(edit.pieces[1].offset_px, [4, 0]);
    let mut transferred = edit.removed.total_units().unwrap();
    let mut visited = vec![false; m.material.len()];
    for i in cut {
        visited[i as usize] = true;
    }
    for piece in &edit.pieces {
        for &(new, old) in &piece.cells {
            assert!(!visited[old as usize]);
            visited[old as usize] = true;
            assert_eq!(piece.mask.seed[new as usize], m.seed[old as usize]);
            assert_eq!(piece.mask.material[new as usize], m.material[old as usize]);
            assert_eq!(piece.mask.units.as_ref().unwrap()[new as usize], m.units.as_ref().unwrap()[old as usize]);
        }
        let again = piece.mask.edited(&[1, 4, 7]).unwrap();
        transferred += again.removed.total_units().unwrap();
        transferred += again.pieces.iter().map(|p| p.mask.total_units().unwrap()).sum::<u64>();
    }
    assert!(visited.into_iter().all(|v| v));
    assert_eq!(transferred, m.total_units().unwrap());
    let all = m.edited(&(0..21).collect::<Vec<_>>()).unwrap();
    assert!(all.pieces.is_empty());
    assert_eq!(all.removed, m);
}

#[test]
fn pieces_are_largest_first_then_lowest_original_cell_independent_of_edit_order() {
    let m = mask(8, 2);
    let a = m.edited(&[1, 9, 4, 12]).unwrap();
    let b = m.edited(&[12, 4, 9, 1, 1]).unwrap();
    assert_eq!(a.removed, b.removed);
    assert_eq!(a.pieces.iter().map(|p| p.cells[0].1).collect::<Vec<_>>(), [5, 2, 0]);
    for (a, b) in a.pieces.iter().zip(&b.pieces) {
        assert_eq!(a.mask, b.mask);
        assert_eq!(a.offset_px, b.offset_px);
        assert_eq!(a.cells, b.cells);
    }
    let tie = mask(5, 2).edited(&[2, 7]).unwrap();
    assert_eq!(tie.pieces.iter().map(|p| p.cells[0].1).collect::<Vec<_>>(), [0, 3]);
}

#[test]
fn body_split_keeps_handles_and_rigid_point_motion_and_total_momentum() {
    let (t, s) = (Table::builtin().unwrap(), Settings::builtin().unwrap());
    let mut bodies = Bodies::default();
    let mut m = mask(7, 3);
    m.represent(2_200_000_003, &(1..=21).map(f64::from).collect::<Vec<_>>()).unwrap();
    let id = 42;
    let p = Pose { x_m: 1.0, y_m: 2.0, cos: 0.8, sin: 0.6, vx_m_s: 1.2, vy_m_s: -0.4, spin_rad_s: 2.0, sleeping: false };
    bodies.restore(&t, &s, id, m.clone(), p).unwrap();
    let old_mass = bodies.get(id).unwrap().0.mass;
    let cut = [3, 10, 17];
    let edit = bodies.edit(&t, &s, id, &cut).unwrap();
    assert_eq!(edit.pieces.iter().map(|p| p.0).collect::<Vec<_>>(), [42, 43]);
    assert_eq!(bodies.next_id(), 44);
    let mut momentum = [0.0; 2];
    let mut angular = 0.0;
    let mut units = edit.removed.total_units().unwrap();
    // Treat removed cells as detached debris with the original rigid point velocity.
    let parts: Vec<_> = edit
        .pieces
        .iter()
        .map(|(id, piece)| {
            let (b, pose) = bodies.get(*id).unwrap();
            units += b.mask.total_units().unwrap();
            assert_eq!(pose.spin_rad_s, p.spin_rad_s);
            (piece.mask.clone(), piece.offset_px, Some(pose))
        })
        .chain(std::iter::once((edit.removed.clone(), [0, 0], None)))
        .collect();
    for (mask, offset, pose) in parts {
        let mass = mask.mass(&t, f64::from(s.pixel_size_m));
        let d = [
            f64::from(offset[0]) * f64::from(s.pixel_size_m) + mass.com_m[0] - old_mass.com_m[0],
            f64::from(offset[1]) * f64::from(s.pixel_size_m) + mass.com_m[1] - old_mass.com_m[1],
        ];
        let r = [f64::from(p.cos) * d[0] - f64::from(p.sin) * d[1], f64::from(p.sin) * d[0] + f64::from(p.cos) * d[1]];
        let v = [f64::from(p.vx_m_s) - f64::from(p.spin_rad_s) * r[1], f64::from(p.vy_m_s) + f64::from(p.spin_rad_s) * r[0]];
        if let Some(pose) = pose {
            assert!((f64::from(pose.vx_m_s) - v[0]).abs() < 1e-6);
            assert!((f64::from(pose.vy_m_s) - v[1]).abs() < 1e-6);
        }
        for axis in 0..2 {
            momentum[axis] += mass.mass_kg * v[axis];
        }
        angular += mass.inertia_kg_m2 * f64::from(p.spin_rad_s) + mass.mass_kg * (r[0] * v[1] - r[1] * v[0]);
    }
    assert_eq!(units, m.total_units().unwrap());
    assert!((momentum[0] - old_mass.mass_kg * f64::from(p.vx_m_s)).abs() < 1e-12);
    assert!((momentum[1] - old_mass.mass_kg * f64::from(p.vy_m_s)).abs() < 1e-12);
    assert!((angular - old_mass.inertia_kg_m2 * f64::from(p.spin_rad_s)).abs() < 1e-8);
    let before: Vec<_> = bodies.iter().map(|(b, p)| (b.mask.clone(), p)).collect();
    assert!(bodies.edit(&t, &s, id, &[100]).is_err());
    assert_eq!(before, bodies.iter().map(|(b, p)| (b.mask.clone(), p)).collect::<Vec<_>>());
}

#[test]
fn split_capacity_is_an_error_and_diagonal_cells_are_not_connected() {
    let mut m = mask(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            if (x + y) % 2 != 0 {
                m.material[(y * 32 + x) as usize] = 0;
            }
        }
    }
    assert!(m.edited(&[]).is_err());
    let mut m = mask(2, 2);
    m.material = vec![m.material[0], 0, 0, m.material[0]];
    assert_eq!(m.edited(&[]).unwrap().pieces.len(), 2);
}

#[test]
fn malformed_mask_layout_is_rejected_before_an_edit_can_index_it() {
    let mut m = mask(2, 2);
    m.seed.pop();
    assert!(m.edited(&[]).is_err());
    m.seed.push(0);
    m.units = Some(vec![1; 3]);
    assert!(m.edited(&[]).is_err());
    m.units = None;
    m.w = 3;
    assert!(m.edited(&[]).is_err());
}

/// A split past the most a world holds is refused whole: past it a body has no picture and matter goes through it.
#[test]
fn a_split_with_no_room_leaves_the_body_whole() {
    let (t, s) = (Table::builtin().unwrap(), Settings::builtin().unwrap());
    let mut bodies = Bodies::default();
    for k in 0..crate::BODIES_MAX {
        bodies.add(&t, &s, mask(7, 3), k as f32, 1.0, crate::Launch::default()).unwrap();
    }
    let id = bodies.iter().next().unwrap().0.id;
    let whole = bodies.get(id).unwrap().0.mask.clone();
    assert!(bodies.edit(&t, &s, id, &[3, 10, 17]).is_err());
    assert_eq!((bodies.len(), &bodies.get(id).unwrap().0.mask), (crate::BODIES_MAX, &whole));
    // Worn at an edge it is still one piece, so there is room.
    assert_eq!(bodies.edit(&t, &s, id, &[0]).unwrap().pieces.len(), 1);
    let other = bodies.iter().map(|(b, _)| b.id).find(|b| *b != id).unwrap();
    bodies.take(other).unwrap();
    assert_eq!(bodies.edit(&t, &s, id, &[3, 10, 17]).unwrap().pieces.len(), 2);
    assert_eq!(bodies.len(), crate::BODIES_MAX);
}
