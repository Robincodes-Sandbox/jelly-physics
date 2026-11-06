use super::*;
use jp_bodies::Launch;
use jp_materials::{Settings, Table};

fn sim() -> Sim {
    Sim::new(Table::builtin().unwrap(), Settings::builtin().unwrap(), 123)
}

// The pre-ADR-0096 layout, deliberately independent of the current body writer.
fn legacy_save(s: &Sim) -> Vec<u8> {
    let mut w = Writer::default();
    w.0.extend_from_slice(MAGIC);
    w.u32(1);
    w.u32(crate::PHYSICS_VERSION);
    w.u32(3);
    w.str("legacy");
    w.f32(s.settings.pixel_size_m);
    w.u64(s.tick);
    w.u64(s.seed);
    w.f64(s.outflow_kg);
    w.u32(s.table.len() as u32);
    for id in 1..=s.table.len() {
        w.str(&s.table.get(jp_materials::MaterialId(id as u16)).unwrap().name);
    }
    s.world.write(&mut w);
    s.matter.write_warm(&mut w);
    w.u32(s.bodies.next_id());
    w.u32(s.bodies.len() as u32);
    for (b, p) in s.bodies.iter() {
        assert!(b.mask.units.is_none());
        w.u32(b.id);
        w.i32(b.mask.w);
        w.i32(b.mask.h);
        w.u16s(&b.mask.material);
        w.u8s(&b.mask.seed);
        for x in [p.x_m, p.y_m, p.cos, p.sin, p.vx_m_s, p.vy_m_s, p.spin_rad_s] {
            w.f32(x);
        }
        w.u8(u8::from(p.sleeping));
    }
    crate::command::write_running(s, &mut w);
    w.0
}

fn assert_bodies_equal(a: &Sim, b: &Sim) {
    assert_eq!(a.bodies.next_id(), b.bodies.next_id());
    assert_eq!(a.bodies.len(), b.bodies.len());
    for ((a, p), (b, q)) in a.bodies.iter().zip(b.bodies.iter()) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.mask, b.mask);
        assert_eq!(a.mass, b.mass);
        assert_eq!(p, q);
    }
    assert_eq!((a.tick, a.seed, a.outflow_kg), (b.tick, b.seed, b.outflow_kg));
}

#[test]
fn format_one_restores_legacy_cube_mass_and_upgrades_to_two() {
    let mut a = sim();
    a.tick = 42;
    a.outflow_kg = 0.125;
    let mask = Mask::filled(4, 3, a.table.id("wood").unwrap(), |x, y| (x + 4 * y) as u8);
    a.bodies.add(&a.table, &a.settings, mask, 1.0, 2.0, Launch { vx_m_s: 0.3, vy_m_s: -0.5, spin_rad_s: 0.7 }).unwrap();
    a.bodies.set_next_id(20);
    let bytes = legacy_save(&a);
    let mut b = sim();
    assert_eq!(b.restore(&bytes).unwrap().format, 1);
    assert_bodies_equal(&a, &b);
    let upgraded = b.save(3, "legacy");
    let mut c = sim();
    assert_eq!(c.restore(&upgraded).unwrap().format, 2);
    assert_bodies_equal(&a, &c);
    assert_eq!(c.save(3, "legacy"), upgraded);
}

#[test]
fn format_two_round_trips_split_units_legacy_masks_and_continued_handles() {
    let mut a = sim();
    let mut mask = Mask::filled(7, 3, a.table.id("steel").unwrap(), |x, y| (x + 7 * y) as u8);
    mask.represent(2_200_000_003, &(1..=21).map(f64::from).collect::<Vec<_>>()).unwrap();
    let id = a.bodies.add(&a.table, &a.settings, mask, 1.0, 2.0, Launch { vx_m_s: 0.3, vy_m_s: -0.5, spin_rad_s: 0.7 }).unwrap();
    let edit = a.bodies.edit(&a.table, &a.settings, id, &[3, 10, 17]).unwrap();
    let legacy = Mask::filled(2, 2, a.table.id("wood").unwrap(), |_, _| 9);
    a.bodies.add(&a.table, &a.settings, legacy.clone(), 2.0, 3.0, Launch::default()).unwrap();
    a.bodies.set_next_id(40);
    let bytes = a.save(3, "represented");
    let mut b = sim();
    assert_eq!(b.restore(&bytes).unwrap().format, 2);
    assert_bodies_equal(&a, &b);
    assert_eq!(b.save(3, "represented"), bytes);
    let units: u64 = b.bodies.iter().filter_map(|(b, _)| b.mask.total_units()).sum();
    assert_eq!(units + edit.removed.total_units().unwrap(), 2_200_000_003);
    assert_eq!(b.bodies.add(&b.table, &b.settings, legacy, 3.0, 3.0, Launch::default()), Some(40));
}

#[test]
fn unknown_save_formats_are_refused() {
    let bytes = sim().save(3, "version");
    for version in [0u32, SAVE_FORMAT + 1, u32::MAX] {
        let mut invalid = bytes.clone();
        invalid[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(sim().restore(&invalid).unwrap_err().contains("save format"));
    }
}
