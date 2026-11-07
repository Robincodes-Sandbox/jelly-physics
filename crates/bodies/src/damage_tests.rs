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
/// stations and the gun) and drawn colliders; those cells are empty and no other changed; units before = kept +
/// debris; the rapier body's mass is the kept mass, and the vehicle's parts and debris together weigh what it did.
/// Ten ticks on, no debris has been thrown out of the hull by its colliders.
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
