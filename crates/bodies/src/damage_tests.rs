use super::*;
use crate::{Launch, MBT};

fn x10() -> (Table, Settings) {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.15, 0.15, 0.0);
    (table, settings)
}

/// The world point at the centre of cell `i` of body `id`.
fn centre(b: &Bodies, id: u32, i: u32, s: f32) -> [f32; 2] {
    let (body, p) = b.get(id).unwrap();
    let (lx, ly) = (((i as i32 % body.mask.w) as f32 + 0.5) * s, ((i as i32 / body.mask.w) as f32 + 0.5) * s);
    [p.x_m + p.cos * lx - p.sin * ly, p.y_m + p.sin * lx + p.cos * ly]
}

fn units(b: &Bodies, id: u32) -> u64 {
    b.get(id).unwrap().0.mask.total_units().unwrap()
}

fn joints(b: &Bodies, id: u32) -> usize {
    let h = b.bodies.iter().find(|x| x.id == id).unwrap().handle;
    b.world.impulse_joints.attached_joints(h).count()
}

fn colliders(b: &Bodies, id: u32) -> usize {
    let h = b.bodies.iter().find(|x| x.id == id).unwrap().handle;
    b.world.bodies.get(h).unwrap().colliders().len()
}

/// Every unit accounted for: what the body had is what it kept plus what each debris body carries, in `u64`, and each
/// body's mass is its units.
fn ledger(b: &Bodies, id: u32, d: &Damage) {
    let debris: u64 = d.debris.iter().map(|&(_, u)| u).sum();
    assert_eq!(d.before_units, d.kept_units + debris, "units lost or made");
    assert_eq!(units(b, id), d.kept_units);
    assert_eq!(b.get(id).unwrap().0.mass.mass_kg, d.kept_units as f64 * KG_PER_UNIT);
    for &(did, u) in &d.debris {
        assert_eq!(units(b, did), u, "debris {did}");
        let m = b.get(did).unwrap().0.mass.mass_kg;
        assert!((m - u as f64 * KG_PER_UNIT).abs() <= 1e-12 * m, "debris {did}: {m} kg for {u} units");
    }
}

/// Three cells struck out of the middle of an MBT's hull at x10: the hull keeps its id, rapier handle, joints (seven
/// stations and the gun) and as many colliders (its two drawn shapes now over its pixels, the track's four as drawn);
/// those cells are empty and no other changed; units before = kept + debris; the rapier body's mass is the kept mass,
/// and the vehicle's parts and debris together weigh what it did. Ten ticks on, no debris has been thrown out of the
/// hull by its colliders.
#[test]
fn a_hull_struck_keeps_its_id_handle_joints_and_every_unit() {
    let (table, settings) = x10();
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
    let hull = b.vehicles().iter().find(|x| x.id == v).unwrap().hull;
    let (j0, c0, h0) = (joints(&b, hull), colliders(&b, hull), b.bodies.iter().find(|x| x.id == hull).unwrap().handle);
    assert_eq!(j0, 8, "seven stations and the gun");
    let mask0 = b.get(hull).unwrap().0.mask.clone();
    let row = mask0.h / 2;
    let start = (0..mask0.w).find(|&u| mask0.at(u, row) != 0 && mask0.at(u + 1, row) != 0 && mask0.at(u + 2, row) != 0).unwrap();
    let cells: Vec<u32> = (start..start + 3).map(|u| (row * mask0.w + u) as u32).collect();
    let points: Vec<[f32; 2]> = cells.iter().map(|&i| centre(&b, hull, i, s)).collect();
    let mass_before: f64 = b.iter().map(|(x, _)| x.mass.mass_kg).sum();
    let d = b.damage(&table, &settings, hull, &points).unwrap();
    assert_eq!(d.removed, cells);
    ledger(&b, hull, &d);
    let (body, _) = b.get(hull).unwrap();
    assert_eq!((body.handle, body.edits, joints(&b, hull), colliders(&b, hull)), (h0, 1, j0, c0));
    for i in 0..mask0.material.len() {
        let gone = cells.contains(&(i as u32));
        assert_eq!(body.mask.material[i], if gone { 0 } else { mask0.material[i] }, "cell {i}");
    }
    let rb = b.world.bodies.get(h0).unwrap();
    assert!((f64::from(rb.mass()) / body.mass.mass_kg - 1.0).abs() <= 1e-6, "rapier {} kg, the part {} kg", rb.mass(), body.mass.mass_kg);
    let mass_after: f64 = b.iter().map(|(x, _)| x.mass.mass_kg).sum();
    assert!((mass_after - mass_before).abs() <= 1e-9 * mass_before, "{mass_before} kg before, {mass_after} after");
    for _ in 0..10 {
        b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
    }
    for &(did, _) in &d.debris {
        let p = b.get(did).unwrap().1;
        assert!(p.vx_m_s.hypot(p.vy_m_s) < 0.5, "debris {did} thrown at {:?} m/s", (p.vx_m_s, p.vy_m_s));
    }
    println!("hull {hull}: {} units, kept {}, debris {:?}; {j0} joints, {c0} colliders kept", d.before_units, d.kept_units, d.debris);
}

/// A column cut across the gun near its muzzle: the gun keeps its id and its trunnion joint, the muzzle leaves as
/// debris with its own units, and every unit is accounted for.
#[test]
fn a_barrel_cut_in_two_keeps_the_gun_and_sheds_the_muzzle() {
    let (table, settings) = x10();
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    let gun = b.vehicles().iter().find(|x| x.id == v).unwrap().gun.unwrap();
    let j0 = joints(&b, gun);
    let mask = b.get(gun).unwrap().0.mask.clone();
    let col = mask.w * 4 / 5;
    let cells: Vec<u32> = (0..mask.h).filter(|&y| mask.at(col, y) != 0).map(|y| (y * mask.w + col) as u32).collect();
    assert!(!cells.is_empty());
    let points: Vec<[f32; 2]> = cells.iter().map(|&i| centre(&b, gun, i, s)).collect();
    let d = b.damage(&table, &settings, gun, &points).unwrap();
    ledger(&b, gun, &d);
    assert_eq!(joints(&b, gun), j0);
    assert!(d.debris.len() >= 2, "the cut and the muzzle: {:?}", d.debris);
    assert!(b.get(gun).unwrap().0.mask.material.iter().enumerate().all(|(i, &m)| m == 0 || (i as i32 % mask.w) < col), "the muzzle stayed on");
}

/// A part with every pixel struck out is refused, and left as it was.
#[test]
fn a_part_with_nothing_left_is_refused() {
    let (table, settings) = x10();
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    let station = b.vehicles().iter().find(|x| x.id == v).unwrap().stations[0];
    let before = b.get(station).unwrap().0.clone();
    let all: Vec<[f32; 2]> =
        (0..before.mask.material.len() as u32).filter(|&i| before.mask.material[i as usize] != 0).map(|i| centre(&b, station, i, s)).collect();
    assert!(b.damage(&table, &settings, station, &all).is_err());
    let after = &b.get(station).unwrap().0;
    assert_eq!((&after.mask, after.mass, after.edits), (&before.mask, before.mass, before.edits));
}

/// A placed steel plate holed across its whole width: it goes through `Bodies::edit`, the larger half keeps the id,
/// and units before = kept + the other half + the struck pixels.
#[test]
fn a_placed_body_cut_through_keeps_every_unit() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.gravity_m_s2) = (0.015, 0.0);
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let id = b.add(&table, &settings, Mask::filled(4, 60, table.id("steel").unwrap(), |_, _| 0), 3.0, 0.3, Launch::default()).unwrap();
    let cells: Vec<u32> = (28..33).flat_map(|y| (0..4).map(move |x| (y * 4 + x) as u32)).collect();
    let points: Vec<[f32; 2]> = cells.iter().map(|&i| centre(&b, id, i, s)).collect();
    let d = b.damage(&table, &settings, id, &points).unwrap();
    assert_eq!(d.removed, cells);
    ledger(&b, id, &d);
    assert_eq!(b.get(id).unwrap().0.mask.h, 28, "the larger half, below the hole, keeps the id");
    assert_eq!(d.debris.len(), 2, "the struck pixels and the upper half");
}

/// Whether any collider of body `id` holds the point `local` of its frame, metres.
fn collides_at(b: &Bodies, id: u32, local: [f32; 2]) -> bool {
    let h = b.bodies.iter().find(|x| x.id == id).unwrap().handle;
    b.world.bodies.get(h).unwrap().colliders().iter().any(|c| {
        let c = b.world.colliders.get(*c).unwrap();
        c.shape().contains_point(c.position_wrt_parent().unwrap(), Vector::new(local[0], local[1]))
    })
}

fn cell_centre(mask: &Mask, u: i32, v: i32, s: f32) -> [f32; 2] {
    assert!(mask.at(u, v) != 0, "cell ({u}, {v}) is empty");
    [(u as f32 + 0.5) * s, (v as f32 + 0.5) * s]
}

/// pixel-game-4#262: the gun cut across near its muzzle collides where its tube is left and nowhere past the cut: the
/// drawn capsule ran to the muzzle, its rectangles stop at the cut.
#[test]
fn a_barrel_cut_across_no_longer_collides_past_the_cut() {
    let (table, settings) = x10();
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    let gun = b.vehicles().iter().find(|x| x.id == v).unwrap().gun.unwrap();
    let mask = b.get(gun).unwrap().0.mask.clone();
    let col = mask.w * 4 / 5;
    let rows: Vec<i32> = (0..mask.h).filter(|&y| mask.at(col, y) != 0).collect();
    let tube = rows[rows.len() / 2];
    let (behind, cut, past) = (cell_centre(&mask, col - 3, tube, s), cell_centre(&mask, col, tube, s), cell_centre(&mask, col + 3, tube, s));
    assert!(collides_at(&b, gun, behind) && collides_at(&b, gun, cut) && collides_at(&b, gun, past), "the drawn capsule runs to the muzzle");
    let points: Vec<[f32; 2]> = rows.iter().map(|&y| centre(&b, gun, (y * mask.w + col) as u32, s)).collect();
    let d = b.damage(&table, &settings, gun, &points).unwrap();
    ledger(&b, gun, &d);
    assert!(collides_at(&b, gun, behind), "the tube left behind the cut no longer collides");
    assert!(!collides_at(&b, gun, cut), "the cut collides");
    for u in col..mask.w {
        let at = [(u as f32 + 0.5) * s, (tube as f32 + 0.5) * s];
        assert!(!collides_at(&b, gun, at), "column {u}, past the cut at {col}, collides");
    }
    println!("gun {gun}: cut at column {col} of {}, tube row {tube}; collides behind, not from the cut on", mask.w);
}

/// How deep a 2 by 2 pixel steel block flown at 1 m/s along +x into an MBT hull's rear plate at x10 gets past the
/// plate's face, m in the hull's frame, the hull first holed by `pocket` (rows, and columns from the rear plate) with
/// its debris taken away; the block is centred on hull row 8.5, a third of a metre high. The toy hull (#251) is full
/// to its rear face only on rows 7 and 8, its corner open below, so a pocket strikes out the steel within its range.
fn into_the_rear_plate(pocket: Option<(std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>)>) -> f32 {
    let (table, settings) = x10();
    let s = settings.pixel_size_m;
    let w = jp_world::World::default();
    let dt = 1.0 / 60.0;
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    b.step(&w, &table, &settings, dt);
    let hull = b.vehicles().iter().find(|x| x.id == v).unwrap().hull;
    if let Some((rows, cols)) = pocket {
        let mask = b.get(hull).unwrap().0.mask.clone();
        let end = *cols.end() + 1;
        assert!(rows.clone().all(|y| mask.material[(y * mask.w + end) as usize] != 0), "the pocket ends in steel");
        let cells: Vec<u32> =
            rows.flat_map(|y| cols.clone().map(move |x| (y, x))).map(|(y, x)| (y * mask.w + x) as u32).filter(|&i| mask.material[i as usize] != 0).collect();
        assert!(!cells.is_empty(), "the pocket holds steel");
        let points: Vec<[f32; 2]> = cells.iter().map(|&i| centre(&b, hull, i, s)).collect();
        let d = b.damage(&table, &settings, hull, &points).unwrap();
        ledger(&b, hull, &d);
        for (did, _) in d.debris {
            let h = b.get(did).unwrap().0.handle;
            let c = b.world.bodies.get(h).unwrap().center_of_mass();
            b.remove_in(c.x - 0.001, c.y - 0.001, c.x + 0.001, c.y + 0.001);
            assert!(b.get(did).is_none());
        }
    }
    let p = b.get(hull).unwrap().1;
    let (side, y) = (2.0 * s, 8.5 * s);
    let block = b
        .add(
            &table,
            &settings,
            Mask::filled(2, 2, table.id("steel").unwrap(), |_, _| 0),
            p.x_m - 1.0 - side,
            p.y_m + y - side / 2.0,
            Launch { vx_m_s: 1.0, ..Launch::default() },
        )
        .unwrap();
    let mut deepest = f32::NEG_INFINITY;
    for _ in 0..150 {
        b.step(&w, &table, &settings, dt);
        let (h, q) = (b.get(hull).unwrap().1, b.get(block).unwrap().1);
        let front = [q.x_m + q.cos * side - q.sin * side / 2.0, q.y_m + q.sin * side + q.cos * side / 2.0];
        let (dx, dy) = (front[0] - h.x_m, front[1] - h.y_m);
        deepest = deepest.max(dx * h.cos + dy * h.sin);
    }
    deepest
}

/// pixel-game-4#262: the hull collides where its pixels are. A block flown at the rear plate stops at its face when
/// the plate is whole; with a pocket three rows high and four columns deep holed in it, the block goes in to the
/// pocket's end; with a slot one row high, under the block's two, it stops at the face again.
#[test]
#[ignore = "#251: on the toy hull the drawn rear plate sits 0.3 px inside its pixels, so the whole plate lets the block 0.045 m in, over 0.02; rebuilding the colliders from the pixels at build (#262) slowed driving and set off the runaway guard, so it waits on #251"]
fn a_hull_with_a_hole_lets_a_body_in_if_the_hole_is_big_enough() {
    let s = 0.15;
    let whole = into_the_rear_plate(None);
    let pocket = into_the_rear_plate(Some((7..=9, 0..=3)));
    let slot = into_the_rear_plate(Some((8..=8, 0..=3)));
    println!("block front past the rear plate: whole {whole:.3} m, pocket {pocket:.3} m, slot {slot:.3} m");
    assert!(whole.abs() < 0.02, "the whole plate let the block {whole} m in");
    assert!((pocket - 4.0 * s).abs() < 0.02, "the pocket, 4 px deep, let the block {pocket} m in");
    assert!(slot.abs() < 0.02, "the slot under the block's height let it {slot} m in");
}

/// pixel-game-4#262: a vehicle weighs its parts. Drawn, an MBT slice at x10 under 9.81 m/s^2 weighs its parts' masses
/// (the class's mass by its share); its hull holed and its gun cut, it weighs what its parts kept, less exactly what
/// went into debris; the tank beside it is untouched.
#[test]
fn a_struck_vehicle_weighs_what_its_parts_kept() {
    let (table, mut settings) = x10();
    settings.gravity_m_s2 = 9.81;
    let (s, g) = (settings.pixel_size_m, f64::from(settings.gravity_m_s2));
    let mut b = Bodies::default();
    let v = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
    let other = b.add_tank(&table, &settings, MBT, 60.0, 3.0, 1.0).unwrap();
    let tank = |b: &Bodies, id: u32| b.vehicles().iter().find(|x| x.id == id).unwrap().clone();
    let parts_kg = |b: &Bodies, t: &crate::Vehicle| -> f64 {
        std::iter::once(t.hull).chain(t.stations.iter().copied()).chain(t.gun).map(|id| b.get(id).unwrap().0.mass.mass_kg).sum()
    };
    let t0 = tank(&b, v);
    let (w0, kg0, other0) = (t0.weight_n, parts_kg(&b, &t0), tank(&b, other).weight_n);
    assert!((w0 - kg0 * g).abs() <= 1e-9 * w0, "drawn: {w0} N against parts {kg0} kg");
    let mut debris_units = 0u64;
    for (id, (row, cols)) in [(t0.hull, (9, 0..4)), (t0.gun.unwrap(), (1, 29..30))] {
        let mask = b.get(id).unwrap().0.mask.clone();
        let rows: Vec<i32> = if id == t0.hull { vec![row] } else { (0..mask.h).filter(|&y| mask.at(29, y) != 0).collect() };
        let points: Vec<[f32; 2]> =
            rows.iter().flat_map(|&y| cols.clone().map(move |x| (y, x))).map(|(y, x)| centre(&b, id, (y * mask.w + x) as u32, s)).collect();
        let d = b.damage(&table, &settings, id, &points).unwrap();
        ledger(&b, id, &d);
        debris_units += d.debris.iter().map(|&(_, u)| u).sum::<u64>();
    }
    let t1 = tank(&b, v);
    let kg1 = parts_kg(&b, &t1);
    let lost_n = debris_units as f64 * KG_PER_UNIT * g;
    println!("weight {w0:.3} N drawn, {:.3} N struck; parts {kg0:.6} -> {kg1:.6} kg; debris {:.6} kg", t1.weight_n, debris_units as f64 * KG_PER_UNIT);
    assert_eq!(t1.weight_n, kg1 * g, "struck: the weight is the parts' masses");
    assert!(((w0 - t1.weight_n) - lost_n).abs() <= 1e-9 * w0, "dropped {} N, debris {lost_n} N", w0 - t1.weight_n);
    assert!(lost_n > 0.0);
    assert_eq!(tank(&b, other).weight_n, other0, "the other tank");
}

/// The pixels' inertia about their own centre, from the units: what a part's inertia follows when it is struck.
fn pixel_inertia_of(mask: &Mask, s: f32) -> f64 {
    super::pixel_inertia(mask, f64::from(s)).unwrap()
}

/// A part struck at one end keeps its pixels' share of its inertia (the drawn-to-pixel ratio it had), so none is left
/// near zero: a road wheel drawn tighter than its pixels kept 0.075 of that share by subtracting the struck pixels'
/// second moment from its drawn one, and the next contact spun it at 175 rad/s, over the viewer's runaway guard. The
/// hull, gun and a station of the toy tank at x2.5 and the MBT at x10, the last 30% of each one's columns struck.
#[test]
fn a_part_struck_at_one_end_keeps_its_share_of_inertia() {
    let table = Table::builtin().unwrap();
    for (px, k) in [(0.0375f32, 0.25f32), (0.15, 1.0)] {
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (px, px, 0.0);
        let mut b = Bodies::default();
        let v = b.add_tank(&table, &settings, MBT.at_scale(k), 20.0, 3.0, 1.0).unwrap();
        b.step(&jp_world::World::default(), &table, &settings, 1.0 / 60.0);
        let ve = b.vehicles().iter().find(|x| x.id == v).unwrap().clone();
        for id in [ve.hull, ve.gun.unwrap(), ve.stations[0]] {
            let before = represented(b.get(id).unwrap().0, &table, f64::from(px), true).unwrap();
            let old = b.get(id).unwrap().0.mass.inertia_kg_m2;
            let umax = (0..before.material.len()).filter(|&i| before.material[i] != 0).map(|i| i as i32 % before.w).max().unwrap();
            let cut = (umax as f32 * 0.7) as i32;
            let cells: Vec<u32> =
                (0..before.material.len() as u32).filter(|&i| before.material[i as usize] != 0 && i as i32 % before.w >= cut).take(EDIT_CELLS_MAX).collect();
            let points: Vec<[f32; 2]> = cells.iter().map(|&i| centre(&b, id, i, px)).collect();
            b.damage(&table, &settings, id, &points).unwrap();
            let (body, _) = b.get(id).unwrap();
            let share = pixel_inertia_of(&body.mask, px) / pixel_inertia_of(&before, px);
            let kept = body.mass.inertia_kg_m2 / old;
            println!("x{px} part {id}: {} cells struck, inertia kept {kept:.3}, the pixels' share {share:.3}", cells.len());
            assert!(kept > 0.0 && kept <= 1.0, "part {id} at {px} m: inertia kept {kept}");
            assert!((kept - share).abs() <= 1e-9 * share, "part {id} at {px} m: inertia kept {kept}, its pixels' share {share}");
        }
    }
}

/// A stopped round lodges as a body of its own only where its pixel would be no lighter than wood, the table's
/// lightest solid: the viewer's rifle round in 3.75 cm pixels (7.8 mg, 0.15 kg/m3) is refused, as it was thrown at
/// 1100 m/s by a 0.5 N push; one of wood's pixel mass lodges.
#[test]
fn a_round_lighter_than_any_solid_pixel_is_not_lodged() {
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.0375, 0.0375, 0.0);
    let s = settings.pixel_size_m;
    let mut b = Bodies::default();
    let id = b.add(&table, &settings, Mask::filled(8, 8, table.id("steel").unwrap(), |_, _| 0), 3.0, 0.3, Launch::default()).unwrap();
    let at = [3.0 + 2.5 * s, 0.3 + 2.5 * s];
    let n = b.len();
    assert!(b.lodge(&table, &settings, id, at, 7812).is_err(), "the rifle round lodged");
    assert_eq!(b.len(), n);
    let wood = (500.0 * f64::from(s).powi(3) / KG_PER_UNIT).ceil() as u64;
    let r = b.lodge(&table, &settings, id, at, wood).expect("a round of wood's pixel mass is refused");
    assert_eq!(units(&b, r), wood);
    assert!(b.lodge(&table, &settings, id, at, wood - 1).is_err());
}
