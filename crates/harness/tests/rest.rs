//! Hydrostatic rest: liquids stacked in density order in a walled tank stay exactly where they are. Water alone,
//! the viscous ones, and the full stack with every interface.

use jp_harness::run::new_sim;
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, PixelRect};

/// The largest particle speed in the first and in the last second.
fn speeds(layers: &[&str], seconds: u32) -> (f32, f32) {
    let (mut sim, _) = new_sim(SceneId::Sandbox, 0.1).unwrap();
    let id = |n: &str| sim.table.id(n).unwrap();
    let mut cmds = Vec::new();
    for (i, name) in layers.iter().enumerate() {
        let y = WALL + 10 * i as i32;
        cmds.push(Command::Fill { material: id(name), rect: PixelRect { x0: WALL, y0: y, x1: WALL + 160, y1: y + 10 } });
    }
    let rock = id("rock");
    cmds.push(Command::Fill { material: rock, rect: PixelRect { x0: 0, y0: 0, x1: 168, y1: WALL } });
    cmds.push(Command::Fill { material: rock, rect: PixelRect { x0: 0, y0: WALL, x1: WALL, y1: 80 } });
    cmds.push(Command::Fill { material: rock, rect: PixelRect { x0: 164, y0: WALL, x1: 168, y1: 80 } });
    sim.advance(&cmds);
    let hz = sim.settings.tick_hz;
    let (mut first, mut last) = (0.0f32, 0.0f32);
    for t in 0..seconds * hz {
        sim.advance(&[]);
        let s = sim.snapshot();
        let m = s.vx_m_s.iter().zip(&s.vy_m_s).fold(0.0f32, |m, (x, y)| m.max((x * x + y * y).sqrt()));
        if t < hz {
            first = first.max(m);
        }
        if t >= (seconds - 1) * hz {
            last = last.max(m);
        }
    }
    (first, last)
}

#[test]
fn a_still_stack_stays_still() {
    // The first tick leaves a few mm/s from the fill (the pressure solve's tolerance); it must decay, never grow.
    // Before viscosity moved ahead of gravity, lava alone spun up to 0.3 m/s.
    for layers in [&["water"; 3][..], &["lava"; 3], &["lava", "brine", "water", "crude", "oil"]] {
        let (first, last) = speeds(layers, 4);
        assert!(last < 0.005 && last < first, "{layers:?}: {first} then {last} m/s");
    }
}
