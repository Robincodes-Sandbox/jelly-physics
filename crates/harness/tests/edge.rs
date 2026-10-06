//! The world's bottom edge: water drained through a hole in the floor leaves the world, and particles plus outflow
//! keep the mass it started with. Water that has come to rest is settled pixels (ADR 0019) and counts.

use jp_harness::case::measure::Points;
use jp_harness::run::new_sim;
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, PixelRect};

#[test]
fn water_through_a_hole_leaves_and_is_counted() {
    let (mut sim, _) = new_sim(SceneId::Sandbox, 0.05).unwrap();
    let water = sim.table.id("water").unwrap();
    let rock = sim.table.id("rock").unwrap();
    sim.advance(&[
        Command::Fill { material: rock, rect: PixelRect { x0: 0, y0: 0, x1: 408, y1: WALL } },
        Command::Fill { material: water, rect: PixelRect { x0: 40, y0: WALL, x1: 80, y1: WALL + 20 } },
    ]);
    let mass = |s: &jp_sim::Sim| Points::of(s).mass_kg.iter().map(|&m| f64::from(m)).sum::<f64>() + s.outflow_kg;
    let before = mass(&sim);
    sim.advance(&[Command::Erase { rect: PixelRect { x0: 50, y0: 0, x1: 70, y1: WALL } }]);
    for _ in 0..240 {
        sim.advance(&[]);
    }
    assert!(sim.outflow_kg > 0.5 * before, "drained {} of {before} kg", sim.outflow_kg);
    assert!(sim.world.particles.y_m.iter().all(|&y| y >= 0.0));
    assert!((mass(&sim) - before).abs() <= 1e-9 * before, "{} vs {before} kg", mass(&sim));
}
