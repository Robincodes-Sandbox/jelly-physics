//! ADR 0007: commands apply before the solvers in the same tick.

use jp_materials::{Settings, Table};
use jp_sim::{Command, PixelRect, Sim};

#[test]
fn a_fill_is_stepped_in_the_tick_it_arrives() {
    let table = Table::builtin().unwrap();
    let settings = Settings::builtin().unwrap();
    let water = table.id("water").unwrap();
    let mut sim = Sim::new(table, settings, 1);
    sim.advance(&[Command::Fill { material: water, rect: PixelRect { x0: 0, y0: 100, x1: 4, y1: 104 } }]);
    let p = &sim.world.particles;
    assert_eq!(p.vy_m_s.len(), 16);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let g = sim.settings.gravity_m_s2;
    for vy in &p.vy_m_s {
        // Free fall over one tick, whatever the substeps.
        assert!((vy + g * dt).abs() < 1e-3 * g * dt, "vy {vy}, expected {}", -g * dt);
    }
}
