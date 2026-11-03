//! ADR 0021: the CPU reference gives the same bits on one thread and on many. Each world is big enough that every
//! parallel path runs: the dam break at scale 5 puts the pressure solve over its threshold, the sandbox pours put
//! grains through the friction wavefront and the banded scatter.

use jp_harness::run::{self, commands_at};
use jp_harness::scenes::{self, SceneId, WALL};
use jp_sim::{Command, Sim};

fn dam(k: f32) -> (Sim, scenes::Scene) {
    let sz = |x: i32| (x as f32 * k).round() as i32;
    let d = scenes::DAM;
    let g = scenes::DamGeometry { column_w: sz(d.column_w), column_h: sz(d.column_h), tank_w: sz(d.tank_w), tank_h: sz(d.tank_h) };
    let (sim, _) = run::new_sim(SceneId::DamBreak, 0.1).unwrap();
    let sc = scenes::dam(&sim.table, g);
    (sim, sc)
}

fn sandbox() -> (Sim, scenes::Scene) {
    let (mut sim, sc) = run::new_sim(SceneId::Sandbox, 0.015).unwrap();
    let mut c = commands_at(&sc, 0);
    for (i, name) in ["sand", "gravel", "water"].iter().enumerate() {
        let material = sim.table.id(name).unwrap();
        c.push(Command::Pour { material, x: 40 + i as i32 * 70, y: WALL + 200, width: 40, rows_per_s: 30.0, duration_ticks: 600 });
    }
    sim.advance(&c);
    (sim, sc)
}

fn hashes(threads: usize, make: fn() -> (Sim, scenes::Scene), ticks: u64) -> Vec<u64> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
    pool.install(|| {
        let (mut sim, sc) = make();
        (1..=ticks)
            .map(|t| {
                sim.advance(&commands_at(&sc, t));
                sim.hash()
            })
            .collect()
    })
}

fn same_on_one_and_many(name: &str, make: fn() -> (Sim, scenes::Scene), ticks: u64) {
    let one = hashes(1, make, ticks);
    for n in [3, 8] {
        let many = hashes(n, make, ticks);
        if let Some(t) = one.iter().zip(&many).position(|(a, b)| a != b) {
            panic!("{name}: 1 and {n} threads part at tick {}", t + 1);
        }
    }
}

#[test]
fn the_dam_break_at_scale_is_the_same_on_one_thread_and_many() {
    same_on_one_and_many("dam x5", || dam(5.0), 20);
}

#[test]
fn sandbox_pours_are_the_same_on_one_thread_and_many() {
    same_on_one_and_many("sandbox pours", sandbox, 300);
}
