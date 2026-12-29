//! BRIEF 5.8, pixel-game-4#224: held ground cut off from every root falls; what still reaches a root stays.

use jp_materials::{MaterialId, Settings, Table};
use jp_sim::{Command, PixelRect, Sim};
use std::collections::BTreeMap;

fn sim() -> Sim {
    Sim::new(Table::builtin().unwrap(), Settings::builtin().unwrap(), 7)
}

fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
    PixelRect { x0, y0, x1, y1 }
}

fn fill(sim: &mut Sim, name: &str, rect: PixelRect) {
    let material = sim.table.id(name).unwrap();
    sim.edit(&Command::Fill { material, rect });
}

/// Takes `rect` out of the ground, as a cut does, and detaches what it cut off.
fn cut(sim: &mut Sim, rect: PixelRect) -> jp_sim::Detached {
    sim.edit(&Command::Erase { rect });
    sim.detach(&[rect])
}

/// Fixed ground pixels by material.
fn ground(sim: &Sim) -> BTreeMap<u16, u32> {
    let mut n = BTreeMap::new();
    for (_, c) in sim.world.chunks() {
        for (m, f) in c.material.iter().zip(&c.flags) {
            if *m != 0 && f & jp_world::FLAG_ANCHORED != 0 {
                *n.entry(*m).or_insert(0) += 1;
            }
        }
    }
    n
}

/// Body pixels by material.
fn body_px(sim: &Sim) -> BTreeMap<u16, u32> {
    let mut n = BTreeMap::new();
    for (b, _) in sim.bodies.iter() {
        for m in b.mask.material.iter().filter(|m| **m != 0) {
            *n.entry(*m).or_insert(0) += 1;
        }
    }
    n
}

/// A pier of root rock 10 wide and 30 tall at x 0..10, and a held rock bar 60 long and 6 thick out from it.
fn cantilever(sim: &mut Sim) {
    fill(sim, "rock", r(0, 0, 10, 30));
    fill(sim, "rock", r(10, 24, 70, 30));
    sim.hold(r(10, 24, 70, 30));
}

#[test]
fn a_cut_through_a_held_bar_drops_the_piece_beyond_it() {
    let mut sim = sim();
    cantilever(&mut sim);
    let before = ground(&sim);
    let d = cut(&mut sim, r(40, 24, 42, 30));
    // The bar beyond the cut, x 42..70 by 6 rows, falls as one body; the stub on the pier stays.
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.pixels, 28 * 6);
    assert_eq!(d.body_px, 28 * 6);
    assert_eq!(d.rects, vec![r(42, 24, 70, 30)]);
    assert!(sim.world.material_at(39, 27) != MaterialId::EMPTY);
    assert_eq!(sim.world.material_at(50, 27), MaterialId::EMPTY);
    let rock = sim.table.id("rock").unwrap().0;
    assert_eq!(ground(&sim)[&rock] + 2 * 6 + d.body_px, before[&rock]);
}

#[test]
fn a_cut_between_two_roots_leaves_both_halves() {
    let mut sim = sim();
    fill(&mut sim, "rock", r(0, 0, 10, 30));
    fill(&mut sim, "rock", r(70, 0, 80, 30));
    fill(&mut sim, "rock", r(10, 24, 70, 30));
    sim.hold(r(10, 24, 70, 30));
    // A blast 20 wide through the middle: each half still reaches its pier.
    let d = cut(&mut sim, r(30, 18, 50, 36));
    assert!(d.bodies.is_empty() && d.loose.is_empty() && d.pixels == 0, "{d:?}");
    assert!(sim.world.material_at(29, 27) != MaterialId::EMPTY && sim.world.material_at(50, 27) != MaterialId::EMPTY);
    // A cut nearer the right pier then takes the piece 50..55 off it, which no longer reaches the left one.
    let d = cut(&mut sim, r(55, 24, 57, 30));
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.pixels, 5 * 6);
}

#[test]
fn a_piece_cut_from_both_sides_falls() {
    let mut sim = sim();
    fill(&mut sim, "rock", r(0, 0, 10, 30));
    fill(&mut sim, "rock", r(70, 0, 80, 30));
    fill(&mut sim, "rock", r(10, 24, 70, 30));
    sim.hold(r(10, 24, 70, 30));
    assert_eq!(cut(&mut sim, r(20, 24, 22, 30)).pixels, 0);
    let d = cut(&mut sim, r(50, 24, 52, 30));
    // 22..50 by 6 has lost both piers.
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.pixels, 28 * 6);
}

#[test]
fn a_blast_through_the_middle_of_a_platform_with_two_anchors_leaves_both_halves() {
    let mut sim = sim();
    // A floating platform 80 long and 8 thick, its roots at 15..25 and 55..65, the rest held.
    fill(&mut sim, "concrete", r(0, 100, 80, 108));
    for (x0, x1) in [(0, 15), (25, 55), (65, 80)] {
        sim.hold(r(x0, 100, x1, 108));
    }
    let d = cut(&mut sim, r(32, 96, 48, 112));
    assert_eq!(d.pixels, 0, "{d:?}");
    // An edge hit beyond the outer anchor takes the end off.
    let d = cut(&mut sim, r(68, 100, 70, 108));
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.pixels, 10 * 8);
}

#[test]
fn sand_over_a_hole_loosens_into_sand() {
    let mut sim = sim();
    // A root slab, packed sand 4 thick on it, and a held rock lump under the sand where the slab is cut away.
    fill(&mut sim, "rock", r(0, 0, 60, 10));
    fill(&mut sim, "packed sand", r(0, 10, 60, 14));
    sim.hold(r(0, 10, 60, 14));
    let d = cut(&mut sim, r(20, 0, 30, 10));
    // The sand over the hole, 10 columns of 4, has nothing under it.
    assert!(d.bodies.is_empty());
    assert_eq!(d.loose.len(), 40);
    let sand = sim.table.id("sand").unwrap();
    assert!(d.loose.iter().all(|l| l.material == sand));
}

#[test]
fn rock_hung_under_packed_sand_falls_and_takes_the_sand_over_it() {
    let mut sim = sim();
    // A root pier, a held rock lump joined to its side, packed sand over both.
    fill(&mut sim, "rock", r(0, 0, 10, 20));
    fill(&mut sim, "rock", r(10, 14, 20, 20));
    sim.hold(r(10, 14, 20, 20));
    fill(&mut sim, "packed sand", r(0, 20, 20, 22));
    sim.hold(r(0, 20, 20, 22));
    // Cut between pier and lump: sand holds nothing up from above, so the lump falls, and the sand over it and over
    // the cut has nothing under it.
    let d = cut(&mut sim, r(10, 14, 11, 20));
    assert_eq!(d.bodies.len(), 1);
    assert_eq!(d.body_px, 9 * 6);
    assert_eq!(d.loose.len(), 10 * 2);
    assert!(sim.world.material_at(5, 21) != MaterialId::EMPTY);
}

#[test]
fn the_mass_ledger_holds_across_a_fall() {
    let mut sim = sim();
    cantilever(&mut sim);
    fill(&mut sim, "packed sand", r(10, 30, 70, 33));
    sim.hold(r(10, 30, 70, 33));
    let s3 = f64::from(sim.settings.pixel_size_m).powi(3);
    let kg = |sim: &Sim, n: &BTreeMap<u16, u32>| {
        n.iter().map(|(m, c)| f64::from(sim.table.get(MaterialId(*m)).unwrap().density_kg_m3) * s3 * f64::from(*c)).sum::<f64>()
    };
    let before = ground(&sim);
    let d = cut(&mut sim, r(40, 24, 42, 33));
    let after = ground(&sim);
    // Pixels: every ground pixel is still ground, cut, in a body, or a grain loosened from it.
    let cut_px = 2 * 9;
    let mut back = after.clone();
    for (m, n) in body_px(&sim) {
        *back.entry(m).or_insert(0) += n;
    }
    for l in &d.loose {
        *back.entry(l.from.0).or_insert(0) += 1;
    }
    let total = |n: &BTreeMap<u16, u32>| n.values().sum::<u32>();
    assert_eq!(total(&back) + cut_px, total(&before));
    assert_eq!(d.body_px, 28 * 6);
    assert_eq!(d.loose.len(), 28 * 3);
    // Mass: the body is its pixels' rho s^3 exactly; the ground it left is that much less.
    let in_bodies: f64 = sim.bodies.iter().map(|(b, _)| b.mass.mass_kg).sum();
    assert!((in_bodies - kg(&sim, &body_px(&sim))).abs() <= 1e-12 * in_bodies);
    assert!(
        (d.ground_kg
            - (d.body_kg
                + kg(
                    &sim,
                    &d.loose.iter().fold(BTreeMap::new(), |mut n, l| {
                        *n.entry(l.from.0).or_insert(0) += 1;
                        n
                    })
                )))
        .abs()
            <= 1e-9 * d.ground_kg
    );
    // Falling: the body keeps its mass while it drops; nothing leaves the world.
    let y0 = sim.bodies.iter().next().unwrap().1.y_m;
    for _ in 0..30 {
        sim.advance(&[]);
    }
    let (b, p) = sim.bodies.iter().next().unwrap();
    assert!(p.y_m < y0 - 0.01, "the piece fell: {y0} to {}", p.y_m);
    assert_eq!(b.mass.mass_kg, in_bodies);
    assert_eq!(sim.outflow_kg, 0.0);
}

#[test]
fn an_unheld_world_never_detaches() {
    // Ground filled as before is all root: no cut drops anything, so existing worlds are unchanged.
    let mut sim = sim();
    fill(&mut sim, "rock", r(0, 0, 10, 30));
    fill(&mut sim, "rock", r(10, 24, 70, 30));
    let d = cut(&mut sim, r(40, 24, 42, 30));
    assert_eq!(d.pixels, 0);
}

#[test]
fn a_search_past_its_limit_leaves_the_ground_where_it_is() {
    let mut sim = sim();
    sim.settings.hold.search_max_px = 50;
    cantilever(&mut sim);
    let d = cut(&mut sim, r(40, 24, 42, 30));
    assert_eq!(d.pixels, 0);
    assert!(d.undecided > 0);
}

/// With as many bodies as the world holds, a piece cut off stays as ground, none of it lost, and falls at a later cut.
#[test]
fn a_piece_cut_off_with_no_room_for_a_body_stays() {
    let mut sim = sim();
    cantilever(&mut sim);
    let steel = sim.table.id("steel").unwrap().0;
    let plate = jp_bodies::Mask { w: 2, h: 2, material: vec![steel; 4], seed: vec![0; 4], units: None };
    for k in 0..jp_bodies::BODIES_MAX {
        sim.bodies.add(&sim.table, &sim.settings, plate.clone(), 2.0 + k as f32, 1.0, jp_bodies::Launch::default()).unwrap();
    }
    let before = ground(&sim).values().sum::<u32>();
    let d = cut(&mut sim, r(30, 24, 31, 30));
    assert_eq!((d.pixels, d.bodies.len(), d.rects.len()), (0, 0, 0));
    assert_eq!(ground(&sim).values().sum::<u32>(), before - 6);
    let first = sim.bodies.iter().next().unwrap().0.id;
    sim.bodies.remove(first);
    assert_eq!(cut(&mut sim, r(31, 24, 32, 30)).bodies.len(), 1);
}
